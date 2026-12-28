"""Run both Slint debug probes with synthetic data and verify their snapshots.

From the project directory run
    python tests/flow_ux.py target/debug/NkShawa.exe
"""
import argparse
import json
import os
from pathlib import Path
import re
import subprocess
import tempfile


def run(executable, path, ux, renderer="femtovg"):
    path.mkdir()
    fixture = {"queue": [{"id": str(i), "art": "", "title": "Test"} for i in range(40)]}
    (path / "state.json").write_text(json.dumps(fixture), encoding="utf-8")
    env = {k: v for k, v in os.environ.items() if not k.startswith(("NS_", "NKSHAWA_"))}
    env.update(TEMP=str(path), TMP=str(path), TMPDIR=str(path), LOCALAPPDATA=str(path),
               XDG_DATA_HOME=str(path), XDG_CONFIG_HOME=str(path), XDG_CACHE_HOME=str(path),
               NS_AURORA="1", NS_ISLAND_DEMO="1", NS_PREVIEW_SPACES="1",
               NS_FLOW_PROBE="1", NS_GLASS_PROBE=str(path), SLINT_BACKEND=f"winit-{renderer}")
    if ux:
        env["NS_UX_PROBE"] = "1"
    info = None
    if os.name == "nt":
        info = subprocess.STARTUPINFO()
        info.dwFlags |= subprocess.STARTF_USESHOWWINDOW
        info.wShowWindow = subprocess.SW_HIDE
    with (path / "run.out").open("wb") as out, (path / "run.err").open("wb") as err:
        result = subprocess.run([str(executable)], cwd=path, env=env, startupinfo=info,
                                stdout=out, stderr=err, timeout=150)
    if result.returncode:
        raise RuntimeError(f"Probe exited with {result.returncode}. See {path / 'run.err'}")
    check(path, ux)


def check(path, ux):
    log = (path / "run.out").read_text(encoding="utf-8")
    steps = {}
    overlay = ""
    for line in log.splitlines():
        if line.startswith("overlays "):
            overlay = line
        if line.startswith("audit "):
            step = int(line.split()[1])
            steps[step] = dict(re.findall(r"(\w+)=(\w+)", overlay + " " + line))
            overlay = ""
    expected = list(range(29, 60) if ux else range(56))
    assert list(steps) == expected, (path, list(steps))
    for index in expected:
        image = path / f"flow-{index}.png"
        assert image.is_file() and image.stat().st_size > 1000, image

    def expect(index, **properties):
        for name, value in properties.items():
            assert steps[index].get(name) == str(value).lower(), (index, name, value, steps[index])

    if ux:
        assert "undo replacement + clear: passed" in log
        assert "grabbed 0 " in log and "grip from=0 to=2" in log and "released -1" in log
        for i, layer in [(30, "friends"), (32, "wave"), (34, "recap"), (37, "nerds"),
                         (41, "filters"), (45, "editing"), (49, "drawer"), (55, "filters")]:
            expect(i, **{layer: True})
            expect(i + 1, **{layer: False})
            assert steps[i]["page"] == steps[i + 1]["page"], (i, layer)
        expect(38, settings=True)
        expect(39, settings=False)
        assert "action lens-suggest 0" in log, "Ctrl+F did not focus search"
        assert log.count("action undo-queue 0") == 1, "Ctrl+Z did not restore queue exactly once"
        expect(56, page=0)
    else:
        for i in (1, 13, 26, 28):
            expect(i, drawer=True)
            expect(i + 1, drawer=False)
        expect(3, profile=True, tab=2)
        expect(5, profile=True, tab=0)
        expect(16, profile=True)
        expect(19, settings=True)
        expect(29, profile=True, tab=2)
        for step in (31, 32, 33, 34, 37, 40, 42, 43, 44, 45):
            expect(step, profile=True, tab=3)
        for step in (30, 35, 38, 41, 46):
            expect(step, profile=False)
        expect(47, page=0, profile=False)
        for i in range(48, 56):
            expect(i, page=1, profile=False)
        gaps = {int(i): (float(y), int(changed), int(size)) for i, y, changed, size in
                re.findall(r"home-gap (\d+) scroll=([\d.]+) changed=(\d+) pixels=(\d+)", log)}
        for i, offset in [(49, 62), (50, 120), (51, 415), (53, 62), (54, 280), (55, 0)]:
            y, changed, size = gaps[i]
            assert abs(y - offset) < 1, (i, y, offset)
            assert changed * 100 < size, ("Home content leaked into the tab gap", i, changed, size)
        assert "invite-visible true\naudit 33 " in log
        assert "invite-visible false\naudit 34 " in log
    print(f"{path.name} passed {len(expected)} steps")


if __name__ == "__main__":
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("debug_exe", type=Path)
    parser.add_argument("--output", type=Path)
    parser.add_argument("--renderer", choices=("femtovg", "software"), default="femtovg")
    args = parser.parse_args()
    root = args.output or Path(tempfile.mkdtemp(prefix="nk-ux-"))
    root = root.resolve()
    root.mkdir(parents=True, exist_ok=True)
    print("Reports and screenshots in", root, flush=True)
    for name in ("ux", "flow"):
        run(args.debug_exe.resolve(strict=True), root / name, name == "ux", args.renderer)
