"""Exercise the real updater with temporary, synthetic payloads and no network."""
import hashlib
import io
import json
import os
from pathlib import Path
import subprocess
import sys
import tempfile
import unittest
from unittest.mock import patch
import zipfile

from src import release_check as updates


class BundleRecovery(unittest.TestCase):
    def test_live_tag_cannot_hide_a_native_release(self):
        name = "NkShawa-Setup.exe" if os.name == "nt" else "NkShawa.AppImage"
        def asset(a):
            return dict(name=a, digest="sha256:" + "5"*64, size=22,
                        browser_download_url=f"https://github.com/{updates.REPO}/releases/download/v10.1.0/{a}")
        info = dict(tag_name="v10.1.0", assets=[asset(updates.LIVE_ASSET), asset(name)])
        with patch.object(updates.urllib.request, "urlopen", return_value=io.BytesIO(json.dumps(info).encode())):
            version, kind, target = updates.latest_live_or_native("10.0.0")
            self.assertEqual((version, kind, target[0]), ("10.1.0", "native", name))

    def test_live_bundle_restores_old_scripts_and_version_when_commit_fails(self):
        with tempfile.TemporaryDirectory() as tmp:
            base = Path(tmp)
            path = base / "payload.zip"
            script = base / "bridge.py"
            script.write_bytes(b"old")
            version = base / "live_version.txt"
            version.write_bytes(b"10.0.0")
            with zipfile.ZipFile(path, "w") as z:
                z.writestr("bridge.py", b"new")
                z.writestr("locales/uk.json", b"{}")
            real = os.replace
            def fail_at_end(source, target):
                if target == version:
                    self.assertEqual(script.read_bytes(), b"new")
                    raise PermissionError("locked marker")
                return real(source, target)
            with patch.object(os, "replace", side_effect=fail_at_end), self.assertRaises(PermissionError):
                updates.apply_live_bundle(path, base, base, "10.0.1")
            self.assertEqual(script.read_bytes(), b"old")
            self.assertFalse((base / "locales/uk.json").exists())
            self.assertEqual(version.read_bytes(), b"10.0.0")

    def test_cannot_apply_ambiguous_windows_paths(self):
        for name in ("runtime/packages/./alias.py", "runtime/packages/foo:alt", "locales/foo. "):
            with self.subTest(name=name), tempfile.TemporaryDirectory() as tmp:
                root = Path(tmp)
                z = root / "patch.zip"
                with zipfile.ZipFile(z, "w") as bundle:
                    bundle.writestr("bridge.py", "changed")
                    bundle.writestr(name, "not a package")
                with self.assertRaises(ValueError):
                    updates.apply_live_bundle(z, root)
                self.assertFalse((root / "bridge.py").exists())

    def test_appimage_rollback_if_supervisor_fails_to_launch(self):
        with tempfile.TemporaryDirectory() as tmp:
            root = Path(tmp).resolve()
            exe, new = root / "Player.AppImage", root / "next"
            head = bytes(8) + b"AI\x02"
            exe.write_bytes(head + b"old")
            new.write_bytes(head + b"new")
            target = ("NkShawa.AppImage", "", hashlib.sha256(new.read_bytes()).hexdigest(), new.stat().st_size)
            with patch.object(subprocess, "Popen", side_effect=OSError("no shell")), self.assertRaises(OSError):
                updates.restart_image(new, target, exe, 100, {}, {}, root, "10.0.1")
            self.assertEqual(exe.read_bytes(), head + b"old")


@unittest.skipUnless(os.name == "nt", "Windows supervisor")
class WindowsRollback(unittest.TestCase):
    def test_failed_install_and_early_crash_restore_exe_runtime_and_scripts(self):
        compiler = Path(os.environ["SystemRoot"]) / "Microsoft.NET/Framework64/v4.0.30319/csc.exe"
        if not compiler.is_file():
            self.skipTest("C# test compiler unavailable")
        with tempfile.TemporaryDirectory(prefix="Модель оновлення ") as tmp:
            base = Path(tmp)
            app = base / "Test Player"
            app.mkdir()
            (app / "unins000.exe").touch()
            player = app / "NkShawa-Ripple.exe"
            data = base / "NkShawa/Native8"
            data.mkdir(parents=True)
            (data / "state.json").write_bytes(b"unchanged user state")
            source = base / "test.cs"
            setup = base / "test.exe"
            source.write_text('''
using System;
using System.IO;
class Probe {
    static int Main(string[] args) {
        string root = Environment.GetEnvironmentVariable("NK_DESTINATION");
        if (args.Length > 0) {
            File.Copy("test.exe", Path.Combine(root, "NkShawa-Ripple.exe"), true);
            File.WriteAllText(Path.Combine(root, "bridge.py"), "new");
            File.WriteAllText(Path.Combine(root, "runtime", "core"), "new");
            File.WriteAllText(Path.Combine(root, "runtime", "added"), "new");
            return File.Exists("setup-fail") ? 1 : 0;
        }
        if (File.Exists("old-player") && string.IsNullOrEmpty(Environment.GetEnvironmentVariable("NK_BOOT_ID"))) {
            File.WriteAllText("old-player-2", "restarted");
            return 0;
        }
        if (File.Exists("crash")) return 8;
        string token = Environment.GetEnvironmentVariable("NK_BOOT_ID");
        string data = Environment.GetEnvironmentVariable("LOCALAPPDATA");
        File.WriteAllText(Path.Combine(data, "NkShawa", "Native8", "Updates", "boot-" + token + ".ok"), "10.0.1");
        return 0;
    }
}
''')
            subprocess.run([compiler, "/nologo", "/target:winexe", "/out:"+str(setup), source], check=True)
            pin = hashlib.sha256(setup.read_bytes()).hexdigest()
            (app / "runtime").mkdir()
            (app / "old-player").touch()
            for mode in ("setup-fail", "crash", "success"):
                with self.subTest(mode=mode):
                    before = setup.read_bytes() + b"old-app"
                    player.write_bytes(before)
                    (app / "bridge.py").write_bytes(b"old")
                    (app / "runtime/core").write_bytes(b"old")
                    (app / "old-player-2").unlink(missing_ok=True)
                    (base / "test.exe.error").unlink(missing_ok=True)
                    (base / "setup-fail").unlink(missing_ok=True)
                    (app / "crash").unlink(missing_ok=True)
                    if mode == "setup-fail":
                        (base / mode).touch()
                    elif mode == "crash":
                        (app / mode).touch()
                    with patch.dict(os.environ, LOCALAPPDATA=tmp), patch.object(sys, "executable", str(app/"runtime/python.exe")):
                        child = updates.windows_restart(setup, 2100000000, pin,
                            dict(stdin=subprocess.DEVNULL, stdout=subprocess.PIPE, stderr=subprocess.PIPE), "10.0.1")
                        _, err = child.communicate(timeout=35)
                        self.assertEqual(child.returncode, 0, err)
                    ok = mode == "success"
                    report = base / "test.exe.error"
                    self.assertEqual(report.exists(), not ok, report.read_bytes() if report.is_file() else None)
                    self.assertEqual((app / "old-player-2").exists(), not ok)
                    self.assertEqual(player.read_bytes(), setup.read_bytes() if ok else before)
                    self.assertEqual((app / "runtime/core").read_bytes(), b"new" if ok else b"old")
                    self.assertEqual((app / "runtime/added").exists(), ok)
                    self.assertEqual((app / "bridge.py").read_bytes(), b"new" if ok else b"old")
                    self.assertEqual((data / "state.json").read_bytes(), b"unchanged user state")
                    with zipfile.ZipFile(data / "Updates/previous-windows.zip") as z:
                        self.assertEqual(z.read("NkShawa-Ripple.exe"), before)
                        self.assertNotIn("state.json", z.namelist())
