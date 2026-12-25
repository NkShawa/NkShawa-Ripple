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
