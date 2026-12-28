"""Compare Windows preview executables in alternating order, without network or a real profile.

Run idle_cost.py path/to/before.exe path/to/after.exe. Each needs its sibling runtime.
Tracks the main process only. The hidden startup flag is a request. This is not a tray test.
"""
import argparse
import ctypes
import json
import os
from pathlib import Path
import re
import shutil
import statistics
import subprocess
import tempfile
import time

STUB = """
import json, sys
def send(**data):
    print(json.dumps(dict(revision=7, **data)), flush=True)
send(op='ready', auth=True, account='Test')
for line in sys.stdin:
    request = json.loads(line)
    op = request.get('op', '')
    if op == 'ratings':
        send(op=op, ids=[])
    elif op not in ('cover', 'audio_quality'):
        send(op=op, seq=request.get('seq', 0), rows=[])
"""


def counters(process):
    handle = ctypes.c_void_p(int(process._handle))
    ticks = [ctypes.c_uint64() for _ in range(4)]
    cycles = ctypes.c_uint64()
    api = ctypes.windll.kernel32
    if not api.GetProcessTimes(handle, *(ctypes.byref(t) for t in ticks)):
        raise ctypes.WinError()
    if not api.QueryProcessCycleTime(handle, ctypes.byref(cycles)):
        raise ctypes.WinError()
    return time.monotonic(), (ticks[2].value + ticks[3].value) / 10000, cycles.value / 1e6


def private_mb(process):
    # PROCESS_MEMORY_COUNTERS_EX. The last field measures private commit.
    class Memory(ctypes.Structure):
        _fields_ = [("cb", ctypes.c_uint32), ("faults", ctypes.c_uint32),
                    ("values", ctypes.c_size_t * 9)]
    mem = Memory()
    mem.cb = ctypes.sizeof(mem)
    if not ctypes.windll.psapi.GetProcessMemoryInfo(
            ctypes.c_void_p(int(process._handle)), ctypes.byref(mem), mem.cb):
        raise ctypes.WinError()
    return round(mem.values[-1] / (1024 * 1024), 1)


def sample(exe, count):
    with tempfile.TemporaryDirectory(prefix="nk-idle-") as d:
        root = Path(d)
        app = root / "program"
        app.mkdir()
        shutil.copyfile(exe, app / "NkShawa-Ripple.exe")
        shutil.copytree(exe.parent / "runtime", app / "runtime")
        (app / "bridge.py").write_text(STUB, encoding="utf-8")
        (root / ".nk-smoke").touch()
        data = root / "NkShawa/Native8"
        data.mkdir(parents=True)
        queue = [dict(id=str(i), title=f"Track {i}", kind="song", artist="Test") for i in range(count)]
        (data / "state.json").write_text(json.dumps({"welcomed": True, "language": "uk", "queue": queue}))
        env = {k:v for k,v in os.environ.items() if not k.startswith(("NS_", "NKSHAWA_", "NK_"))}
        env.update(TEMP=d, TMP=d, TMPDIR=d, LOCALAPPDATA=d, NKSHAWA_PROFILE_ID="main",
                   NS_ACCOUNT_CHECK="1", NS_AURORA="1", NS_FRAME_TIMES="1", SLINT_BACKEND="winit-femtovg")
        info = subprocess.STARTUPINFO()
        info.dwFlags |= subprocess.STARTF_USESHOWWINDOW
        info.wShowWindow = subprocess.SW_HIDE
        log = root / "trace.log"
        started = time.monotonic()
        with log.open("w+b") as trace, subprocess.Popen(
                [app / "NkShawa-Ripple.exe"], env=env, cwd=app, startupinfo=info,
                stdin=subprocess.DEVNULL, stdout=subprocess.PIPE, stderr=trace) as proc:
            try:
                with log.open("rb") as peek:
                    buf = b""
                    while b"frame_us " not in buf:
                        if time.monotonic() - started > 4.9 or proc.poll() is not None:
                            raise RuntimeError("No first frame within 4.9 seconds")
                        time.sleep(0.005)
                        buf += peek.read()
                first_ms = round(1000 * (time.monotonic() - started))
                time.sleep(max(0, 5 - (time.monotonic() - started)))
                assert proc.poll() is None
                t0, cpu0, cycles0 = counters(proc)
                time.sleep(15)
                t1, cpu1, cycles1 = counters(proc)
                memory = private_mb(proc)
                assert proc.poll() is None
                report, _ = proc.communicate(timeout=60)
                assert proc.returncode == 0 and b"settings open=true finished" in report
                assert b"session ready=true logged_in=true reconnect=false pins=0 " in report, report
                assert f" queue={count} busy=false".encode() in report, report
            finally:
                if proc.poll() is None:
                    proc.kill()
                    proc.wait()
            trace.seek(0)
            stamps = re.findall(rb"frame_us (\d+)", trace.read())
            assert stamps, "No frame timing available"
            # Use the app's timing origin, a little after the process launch.
            frames = sum(5_000_000 <= int(stamp) < 20_000_000 for stamp in stamps)
        return {"first_ms": first_ms, "private_MiB_at_20s": memory,
                "CPU_ms/s": round((cpu1-cpu0)/(t1-t0), 2),
                "Mcycles/s": round((cycles1-cycles0)/(t1-t0), 2), "frames_15s": frames}


if __name__ == "__main__":
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("exe", type=Path, nargs="+")
    parser.add_argument("--queue", type=int, default=0)
    args = parser.parse_args()
    executables = [p.resolve(strict=True) for p in args.exe]
    assert executables
    results = {exe: [] for exe in executables}
    for i in range(3):
        for exe in executables[::(-1 if i % 2 else 1)]:
            result = sample(exe, args.queue)
            results[exe].append(result)
            print(exe.name, i + 1, result, flush=True)
    for exe, rows in results.items():
        print(exe.name, "median", {k: statistics.median(r[k] for r in rows) for k in rows[0]})
