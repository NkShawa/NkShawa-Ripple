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
