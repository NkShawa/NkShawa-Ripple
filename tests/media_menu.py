"""Right-click, album navigation and local-only Download smoke checks for a Preview build."""
import argparse
import json
import os
from pathlib import Path
from queue import Queue
import subprocess
import sys
from threading import Thread
import wave


def isolated(root):
    root.mkdir(parents=True, exist_ok=False)
    env = {k: v for k, v in os.environ.items() if not k.startswith(("NS_", "NKSHAWA_"))}
    env.update(TEMP=str(root), TMP=str(root), TMPDIR=str(root), LOCALAPPDATA=str(root),
               XDG_DATA_HOME=str(root), XDG_CONFIG_HOME=str(root), XDG_CACHE_HOME=str(root))
    return env


def transfers(root, worker):
    env = isolated(root)
    paths = []
    for i in (1, 2):
        path = root / f"Пісня {i}.wav"
        with wave.open(str(path), 'wb') as out:
            out.setparams((1, 2, 8000, 0, 'NONE', 'not compressed'))
            out.writeframes(bytes(i * 1600))
        paths.append(path)
    before = [p.read_bytes() for p in paths]
    process = subprocess.Popen([sys.executable, "-I", "-B", "-X", "utf8", str(worker)], env=env,
                               cwd=worker.parent, stdin=subprocess.PIPE, stdout=subprocess.PIPE,
                               creationflags=getattr(subprocess, "CREATE_NO_WINDOW", 0))
    replies = Queue()

    def read():
        for line in process.stdout:
            replies.put(json.loads(line))

    Thread(target=read, daemon=True).start()
    try:
        for index, files in enumerate(([paths[0]], paths + paths), 1):
            data = dict(cmd="hub-audio", service="Apple Music", id=2, files=list(map(str, files)))
            process.stdin.write(json.dumps(data).encode() + b"\n")
            process.stdin.flush()
            while True:
                event = replies.get(timeout=10)
                assert not event.get("message"), event
                job = next((j for j in event.get("jobs", []) if j["id"] == index), None)
                if job and job["state"] not in ("Queued", "Downloading"):
                    assert job["state"] == "Completed" and job["progress"] == 1, job
                    break
            saved = root / "NkShawa/Native8/Studio/Downloads/Offline"
            copies = sorted(p.read_bytes() for p in saved.glob("*.wav"))
            assert copies == sorted(before[:1] if index == 1 else before[:1] + before)
            assert not list(saved.glob("*.part"))
            assert [p.read_bytes() for p in paths] == before
    finally:
        process.stdin.close()
        process.wait(timeout=10)
    print("Audio copies verified: single, batch, duplicates, collisions, originals and partials")


def ui(exe, root, renderer):
    env = isolated(root)
    tracks = [dict(id=f"test{i:07}", title=f"Test song {i}", artist="NK Test", art="",
                   kind="song", duration=183) for i in range(40)]
    tracks[3].update(kind="album", title="Test album")
    (root / "state.json").write_text(json.dumps(dict(language="uk", queue=tracks)), encoding="utf-8")
    samples = ["test.wav", "album-5.wav", "album-6.wav"]
    for i, name in enumerate(samples, 1):
        with wave.open(str(root / name), 'wb') as out:
            out.setparams((1, 2, 8000, 0, 'NONE', 'not compressed'))
            out.writeframes(bytes(1600 * i))
    env.update(NS_AURORA="1", NS_PREVIEW_SPACES="1", NS_ISLAND_DEMO="1", NS_MENU_PROBE="1",
               NS_FLOW_PROBE="1", NS_GLASS_PROBE=str(root), SLINT_BACKEND=f"winit-{renderer}")
    info = None
    if os.name == "nt":
        info = subprocess.STARTUPINFO()
        info.dwFlags |= subprocess.STARTF_USESHOWWINDOW
        info.wShowWindow = subprocess.SW_HIDE
    with (root / "run.out").open("wb") as out, (root / "run.err").open("wb") as err:
        result = subprocess.run([str(exe)], env=env, cwd=root, stdout=out, stderr=err,
                                startupinfo=info, timeout=80)
    log = (root / "run.out").read_text(encoding="utf8")
    assert result.returncode == 0, root / "run.err"
    assert "menu checks passed" in log, log
    assert "menu event actions-row" in log and "row song" in log, log
    assert "row album" in log and "queue song" in log and "page mylist" in log, log
    saved, = root.glob("ns-preview-*/NkShawa/Native8/Studio/Downloads/Offline/test.wav")
    assert sorted(p.name for p in saved.parent.iterdir()) == sorted(samples)
    for name in samples:
        assert (saved.parent / name).read_bytes() == (root / name).read_bytes()
    exported = root / "Downloads/NkShawa"
    found = sorted(exported.rglob("*.mp3"))
    assert len(found) == 3 and {p.stem for p in found} == {Path(s).stem for s in samples}, found
    assert not list(exported.rglob("*.part"))
    for file in found:
        decoder = exe.parent / "ffmpeg.exe" if os.name == "nt" else "ffmpeg"
        subprocess.run([str(decoder), "-v", "error", "-xerror", "-nostdin", "-f", "mp3", "-i", str(file),
                        "-f", "null", "-"], check=True, timeout=10, creationflags=getattr(subprocess, "CREATE_NO_WINDOW", 0))
    print("MP3 decode and partial album export passed")
    print("Passed", renderer, "menu, direct open, explicit browse, stale responses and queue guards")


if __name__ == "__main__":
    ap = argparse.ArgumentParser(description=__doc__)
    ap.add_argument("--exe", type=Path)
    ap.add_argument("--output", type=Path, required=True)
    ap.add_argument("--renderer", choices=["software","femtovg"], default="femtovg")
    args = ap.parse_args()
    if args.exe:
        ui(args.exe.resolve(strict=True), args.output.resolve(), args.renderer)
    else:
        transfers(args.output.resolve(), Path(__file__).resolve().parents[1] / "services.py")
