"""Sandbox upgrade integration. Requires a local debug ZIP, 9.2 payload,
and the Inno Setup compiler. No uninstall entry, desktop icon or public install.
"""
import argparse
import hashlib
import json
import os
from pathlib import Path
import shutil
import subprocess
import sys
import tempfile
import time
from unittest.mock import patch
import zipfile

ROOT = Path(__file__).resolve().parents[1]
sys.path.insert(0, str(ROOT))
from src import release_check as updates


def digest(p):
    with p.open("rb") as f:
        return updates.digest_file(f)


def exercise(compiler, old, package):
    assert os.name == "nt" and compiler.is_file()
    with tempfile.TemporaryDirectory(prefix="Orbit upgrade ") as tmp:
        work = Path(tmp)
        dest = work / "Player Тест"
        dest.mkdir()
        exe = dest / "NkShawa-Ripple.exe"
        for f in ("NkShawa-Ripple.exe", "bridge.py", "services.py", "studio_tools.py", "scrobble.py"):
            assert (old / f).is_file() and not (old / f).is_symlink()
            shutil.copyfile(old / f, dest / f)
        shutil.copytree(old / "runtime", dest / "runtime")
        (dest / "unins000.exe").touch()
        before = digest(exe)
        print("Baseline EXE", before)
        with zipfile.ZipFile(package) as archive:
            assert all(n.startswith("NkShawa-Ripple/") and ".." not in Path(n).parts for n in archive.namelist())
            archive.extractall(work / "payload")
        payload = work / "payload/NkShawa-Ripple"
        (work / "scripts").mkdir()
        shutil.copyfile(ROOT / "LICENSE", work / "LICENSE")
        (work / "assets").mkdir()
        shutil.copyfile(ROOT / "assets/icon.ico", work / "assets/icon.ico")
        script = (ROOT / "scripts/setup.iss").read_text(encoding="utf-8").split("[Tasks]")[0]
        # Only use the [Files] payload from production. Do not register an
        # uninstall entry, touch shortcuts or launch on behalf of setup.
        files = (ROOT / "scripts/setup.iss").read_text(encoding="utf-8").split("[Files]\n")[1].split("[Icons]")[0]
        script = script.replace("AppId=NkShawa.Ripple", "AppId=NkShawa.TestOrbit\nUsePreviousAppDir=no\nUninstallable=no\nCreateUninstallRegKey=no")
        script = script.replace("CloseApplications=yes", "CloseApplications=no")
        script = script.replace(r"{localappdata}\Programs\NkShawa Ripple", str(dest))
        assert "UsePreviousAppDir=no" in script and "Uninstallable=no" in script
        assert "{localappdata}" not in script and "CloseApplications=no" in script
        settings = work / "scripts/test.iss"
        settings.write_text(script + "\n[Files]\n" + files, encoding="utf-8-sig")
        subprocess.run([compiler, "/Q", settings], cwd=work, timeout=160, check=True)
        setup = work / "out/NkShawa-Setup.exe"
        print("Isolated installer built", setup.stat().st_size, flush=True)
        data = work / "NkShawa/Native8"
        data.mkdir(parents=True)
        (work / ".nk-smoke").touch()
        state = dict(queue=[dict(kind="song", id=str(i), artist="Test", title="Track "+str(i)) for i in range(10)],
                     language="uk", welcomed=True, volume=0.65, order=[2,0,1,3],
                     layout={"modes":[1,0,0,1,1,1,2],"hidden":[False,False,True,False]},
                     bookmarks={"test-mix":782.0}, lyric_ms={"test-song":-250})
        (data / "state.json").write_text(json.dumps(state))
        cfg = {k:v for k,v in os.environ.items() if not k.startswith(("NK_", "NKSHAWA_", "NS_"))}
        cfg.update(TEMP=tmp,TMP=tmp,TMPDIR=tmp,LOCALAPPDATA=tmp,NS_ACCOUNT_CHECK="1",
                   NKSHAWA_PROFILE_ID="main", NS_AURORA="1", SLINT_BACKEND="winit-femtovg")
        with patch.dict(os.environ, cfg, clear=True), patch.object(sys, "executable", str(dest / "runtime/python.exe")):
            supervisor=updates.windows_restart(setup, 2100000000, digest(setup),
                    dict(stdin=subprocess.DEVNULL, stdout=subprocess.DEVNULL, stderr=subprocess.DEVNULL), "10.0.0")
            assert supervisor.wait(timeout=180) == 0
        err = Path(str(setup) + ".error")
        assert not err.exists(), err.read_text(encoding="utf-16") if err.exists() else None
        assert digest(exe) == digest(payload / exe.name) != before
        updates_dir = data / "Updates"
        signals = list(updates_dir.glob("boot-*.ok"))
        assert len(signals)==1 and signals[0].read_text()=="10.0.0"
        with zipfile.ZipFile(updates_dir / "previous-windows.zip") as z:
            assert hashlib.sha256(z.read(exe.name)).hexdigest() == before
            assert any(f.startswith("runtime") for f in z.namelist())
            assert not any(Path(n).name in ("state.json","google.bin") for n in z.namelist())
        for _ in range(300):
            if (work / "settings.png").is_file():
                break
            time.sleep(.2)
        assert (work / "settings.png").is_file()
        for _ in range(60):
            try:
                with exe.open("r+b"):
                    break
            except PermissionError:
                time.sleep(.25)
        time.sleep(1)
        saved = json.loads((data / "state.json").read_text(encoding="utf8"))
        for key in state.keys() - {"queue"}:
            assert saved[key]==state[key], key
        assert [t["id"] for t in saved["queue"]]==[t["id"] for t in state["queue"]]
        print("Updated EXE, runtime backup, startup confirmation, queue and profile checks passed")


if __name__=="__main__":
    parser = argparse.ArgumentParser()
    parser.add_argument("compiler", type=Path)
    parser.add_argument("old", type=Path)
    parser.add_argument("preview_zip", type=Path)
    args = parser.parse_args()
    exercise(args.compiler.resolve(strict=True),args.old.resolve(strict=True),args.preview_zip.resolve(strict=True))
