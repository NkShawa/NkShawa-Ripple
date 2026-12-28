import os
import hashlib
import io
from pathlib import Path
import tempfile
import unittest
from src.release_check import candidate, stage, REPO

class ReleaseTests(unittest.TestCase):
    def setUp(self):
        self.name="NkShawa-Ripple-9.10.0-windows-x64.zip"
        self.asset=dict(name=self.name, size=3, digest="sha256:"+hashlib.sha256(b"abc").hexdigest(),
            browser_download_url=f"https://github.com/{REPO}/releases/download/v9.10.0/{self.name}")
        self.info=dict(assets=[self.asset],tag_name="v9.10.0")
    def target(self):
        return candidate(self.info,"9.9.0","windows-x64.zip")
    def test_origin_and_version(self):
        self.assertEqual(self.target()[0],self.name)
        self.assertIsNone(candidate(self.info,"9.10.0","windows-x64.zip"))
        self.asset["browser_download_url"]="https://example.org/"
        with self.assertRaises(ValueError): self.target()
    def test_partial_and_modified_never_replace_valid_archive(self):
        with tempfile.TemporaryDirectory() as d:
            folder=Path(d)
            stage(folder,self.target(),io.BytesIO(b"abc"))
            for body in (b"x",b"abcd",b"xyz"):
                with self.assertRaises(ValueError):stage(folder,self.target(),io.BytesIO(body))
                self.assertEqual((folder/self.name).read_bytes(),b"abc")
                self.assertEqual(len(list(folder.iterdir())),1)

class NativeUpdates(unittest.TestCase):
    def test_single_file_assets(self):
        for name in ("NkShawa-Setup.exe","NkShawa.AppImage"):
            asset=dict(name=name,size=12,digest="sha256:"+"a"*64,
                       browser_download_url=f"https://github.com/{REPO}/releases/download/v9.2.0/{name}")
            info=dict(tag_name="v9.2.0",assets=[asset])
            self.assertEqual(candidate(info,"9.1.0",name)[0],name)
            for key in ("draft","prerelease"):
                self.assertIsNone(candidate(dict(info,**{key:True}),"9.1.0",name))
            for invalid in (dict(size=0),dict(digest=""),dict(browser_download_url="http://example.org")):
                with self.assertRaises(ValueError):
                    candidate(dict(info,assets=[dict(asset,**invalid)]),"9.1.0",name)

    def test_linux_atomic_replacement(self):
        from src.release_check import replace_image
        header=bytes(8)+b"AI\x02"
        with tempfile.TemporaryDirectory() as d:
            current=Path(d)/"Player with spaces.AppImage"
            update=Path(d)/"update"
            current.write_bytes(header+b"old")
            good=header+b"new"
            target=("NkShawa.AppImage","",hashlib.sha256(good).hexdigest(),len(good))
            update.write_bytes(header+b"bad")
            with self.assertRaises(ValueError):
                replace_image(update,target,current)
            self.assertEqual(current.read_bytes(),header+b"old")
            update.write_bytes(good)
            replace_image(update,target,current)
            self.assertEqual(current.read_bytes(),good)

    def test_prompt_pins_version_and_hash(self):
        from src import release_check as u
        from unittest.mock import patch
        for remote,digest in (("9.3.0","a"*64),("9.2.0","b"*64)):
            with patch.object(u.sys,"argv",["-c","9.1.0","download","9.2.0","a"*64,"123"]), \
                    patch.dict(u.os.environ,LOCALAPPDATA="."), \
                    patch.object(u,"latest",return_value=(remote,("NkShawa.AppImage","",digest,100))), \
                    patch.object(u.urllib.request,"urlopen") as fetch:
                with self.assertRaises(ValueError):
                    u.main()
                fetch.assert_not_called()

    def test_modified_installer_never_starts(self):
        from src import release_check as u
        from unittest.mock import patch
        with tempfile.TemporaryDirectory() as d:
            folder=Path(d)/"NkShawa/Native8/Updates/9.2.0"
            folder.mkdir(parents=True)
            for name in ("NkShawa-Setup.exe","NkShawa.AppImage"):
                (folder/name).write_bytes(b"modified")
            with patch.dict(u.os.environ,LOCALAPPDATA=d), \
                    patch.object(u.sys,"argv",["-c","9.1.0","apply","9.2.0","a"*64,"123"]), \
                    patch.object(u.subprocess,"Popen") as launch:
                with self.assertRaises(ValueError):
                    u.main()
                launch.assert_not_called()


@unittest.skipUnless(os.name == "nt", "Windows restart")
class WindowsRestartTests(unittest.TestCase):
    def test_wait_verify_replace_and_reopen(self):
        import os, subprocess, sys, time
        from unittest.mock import patch
        from src import release_check as u
        compiler = Path(os.environ["SystemRoot"]) / "Microsoft.NET/Framework64/v4.0.30319/csc.exe"
        if not compiler.exists():
            self.skipTest("C# test compiler unavailable")
        with tempfile.TemporaryDirectory(prefix="Оновлення ") as tmp:
            folder = Path(tmp)
            setup = folder / "Setup.exe"
            player = folder / "NkShawa-Ripple.exe"
            (folder / "unins000.exe").touch()
            source = folder / "probe.cs"
            source.write_text("""
using System;
using System.IO;
class Probe {
    static int Main(string[] args) {
        if(args.Length == 0) { File.WriteAllText("opened", "ok"); return 0; }
        File.WriteAllLines("options", args);
        if (File.Exists("fail")) return 1;
        File.Copy("Setup.exe", "NkShawa-Ripple.exe", true);
        return 0;
    }
}""")
            subprocess.run([compiler, "/nologo", "/target:winexe", "/out:"+str(setup), source], check=True)
            pin = hashlib.sha256(setup.read_bytes()).hexdigest()
            for mode in ("success", "tamper", "fail"):
                parent = subprocess.Popen([sys.executable, "-c", "input()"], stdin=subprocess.PIPE)
                with parent, patch.dict(os.environ, LOCALAPPDATA=tmp), patch.object(sys, "executable", str(folder/"runtime/python.exe")):
                    if mode == "fail":
                        (folder/"fail").touch()
                    child = u.windows_restart(setup, parent.pid, pin, dict(stdout=subprocess.PIPE, stderr=subprocess.PIPE))
                    if mode == "tamper":
                        setup.write_bytes(b"changed")
                    time.sleep(0.7)
                    self.assertFalse((folder/"options").exists())
                    parent.communicate(b"exit\n")
                    _, err = child.communicate(timeout=20)
                    self.assertEqual(child.returncode, 0, err)
                    for _ in range(100):
                        if (folder/"opened").exists():
                            break
                        time.sleep(0.05)
                    self.assertTrue((folder/"opened").exists(), (mode, err, list(folder.iterdir()), [f.read_bytes() for f in folder.glob("*.error")]))
                    (folder/"opened").unlink()
                    if mode != "tamper":
                        args = (folder/"options").read_text().splitlines()
                        self.assertIn("/VERYSILENT",args)
                        self.assertIn("/DIR="+str(folder),args)
                        (folder/"options").unlink()
                    else:
                        self.assertFalse((folder/"options").exists())
                        setup.write_bytes(player.read_bytes())
                    if mode != "success":
                        self.assertTrue((folder/"Setup.exe.error").exists())
                        (folder/"Setup.exe.error").unlink()
            # The probe writes "opened" just before returning. Windows can still
            # hold its executable mapped while TemporaryDirectory starts cleanup.
            for attempt in range(100):
                try:
                    player.unlink()
                    break
                except PermissionError:
                    if attempt == 99:
                        raise
                    time.sleep(0.05)


class LiveHotUpdateTests(unittest.TestCase):
    def test_live_bundle_applies_atomically_and_blocks_unsafe_entries(self):
        import zipfile
        from src.release_check import apply_live_bundle, candidate, LIVE_ASSET
        asset = dict(
            name=LIVE_ASSET,
            size=64,
            digest="sha256:" + "c" * 64,
            browser_download_url=f"https://github.com/{REPO}/releases/download/v9.3.1/{LIVE_ASSET}",
        )
        info = dict(tag_name="v9.3.1", assets=[asset])
        self.assertEqual(candidate(info, "9.3.0", LIVE_ASSET)[0], LIVE_ASSET)

        with tempfile.TemporaryDirectory() as d:
            root = Path(d) / "app"
            state = Path(d) / "state"
            root.mkdir()
            (root / "bridge.py").write_text("OLD = 1\n", encoding="utf-8")

            good_zip = Path(d) / "good.zip"
            with zipfile.ZipFile(good_zip, "w") as zf:
                zf.writestr("bridge.py", "NEW = 2\n")
                zf.writestr("runtime/packages/yt_dlp/version.py", "__version__ = '2026.12.26'\n")

            apply_live_bundle(good_zip, root, state_dir=state, tag="v9.3.1")
            self.assertEqual((root / "bridge.py").read_text(encoding="utf-8"), "NEW = 2\n")
            self.assertTrue((root / "runtime/packages/yt_dlp/version.py").is_file())
            self.assertEqual((state / "live_version.txt").read_text(encoding="utf-8"), "9.3.1")

            for bad_entry in ("../escape.py", "NkShawa-Ripple.exe", "runtime/python315.dll", "evil.ps1"):
                bad_zip = Path(d) / "bad.zip"
                with zipfile.ZipFile(bad_zip, "w") as zf:
                    zf.writestr(bad_entry, "bad")
                with self.assertRaises(ValueError):
                    apply_live_bundle(bad_zip, root)
                self.assertEqual((root / "bridge.py").read_text(encoding="utf-8"), "NEW = 2\n")
