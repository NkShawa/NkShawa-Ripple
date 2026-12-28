"""Run the Windows Slint debug probe three times without account, audio or network."""
import argparse
import json
import os
from pathlib import Path
import re
import statistics
import subprocess
import tempfile


def measure(exe, wide):
    with tempfile.TemporaryDirectory(prefix="nk-bench-") as d:
        fixture = {"queue": [{"id": str(i), "art": "", "title": "Test"} for i in range(40)]}
        (Path(d) / "state.json").write_text(json.dumps(fixture), encoding="utf-8")
        env = {k:v for k,v in os.environ.items() if not k.startswith(("NS_", "NKSHAWA_", "NK_"))}
        env.update(TEMP=d, TMP=d, TMPDIR=d, LOCALAPPDATA=d, XDG_DATA_HOME=d,
                   XDG_CONFIG_HOME=d, XDG_CACHE_HOME=d, NS_AURORA="1", NS_ISLAND_DEMO="1",
                   NS_PREVIEW_SPACES="1", NS_GLASS_PROBE=d, SLINT_BACKEND="winit-femtovg")
        if wide:
            env["NS_WIDE_SHOT"] = "1"
        info = subprocess.STARTUPINFO()
        info.dwFlags |= subprocess.STARTF_USESHOWWINDOW
        info.wShowWindow = subprocess.SW_HIDE
        result = subprocess.run([exe], cwd=d, env=env, startupinfo=info, timeout=90,
                                capture_output=True, check=True)
        output = result.stdout.decode("utf-8", errors="replace")
        for line in output.splitlines():
            if line.startswith(("idle_frames", "lens ", "rows ", "hover ", "scroll ", "swap ")):
                print(line, flush=True)
        assert "lens true" in output and "rows 40 scroll_peak 720" in output, output
        pattern = r"(hover|scroll|swap) frames=\d+ fps=([\d.]+) p95=(\d+)ms work=([\d.]+)ms"
        metrics = {key: (float(fps), int(p95), float(work))
                   for key, fps, p95, work in re.findall(pattern, output)}
        assert len(metrics) == 3
        return metrics


if __name__ == "__main__":
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("exe", type=Path)
    parser.add_argument("--wide", action="store_true")
    args = parser.parse_args()
    runs = [measure(args.exe.resolve(strict=True), args.wide) for _ in range(3)]
    for scenario in runs[0]:
        print(scenario, "median fps, p95 ms, work ms:",
              [statistics.median(col) for col in zip(*(run[scenario] for run in runs))])
