"""Check stable NkShawa builds and atomically stage a verified archive."""
import hashlib
import json
import os
import pathlib
import re
import sys
import tempfile
import urllib.request

REPO = "NkShawa/NkShawa-Ripple"
MAX_SIZE = 1024 ** 3

def version(tag):
    if not re.fullmatch(r"v?\d{1,6}\.\d{1,6}\.\d{1,6}", tag):
        raise ValueError("version")
    return tuple(map(int, tag.lstrip("v").split(".")))

def candidate(info, current, suffix):
    tag = info["tag_name"]
    if info.get("draft") or info.get("prerelease") or version(tag) <= version(current):
        return None
    name = "NkShawa-Ripple-" + tag.lstrip("v") + "-" + suffix
    expected = f"https://github.com/{REPO}/releases/download/{tag}/{name}"
    for asset in info["assets"]:
        if asset["name"] == name and asset["browser_download_url"] == expected:
            digest = asset.get("digest") or ""
            if re.fullmatch("sha256:[a-f0-9]{64}", digest) and 0 < asset["size"] <= MAX_SIZE:
                return name, expected, digest[7:], asset["size"]
    raise ValueError("no verified package")

def stage(folder, target, stream):
    name, _, digest, size = target
    folder.mkdir(parents=True, exist_ok=True)
    checksum = hashlib.sha256()
    with tempfile.NamedTemporaryFile(dir=folder, delete=False) as part:
        try:
            while block := stream.read(262144):
                size -= len(block)
                if size < 0:
                    raise ValueError("size")
                checksum.update(block)
                part.write(block)
            if size or checksum.hexdigest() != digest:
                raise ValueError("integrity")
            part.close()
            os.replace(part.name, folder / name)
        finally:
            part.close()
            pathlib.Path(part.name).unlink(missing_ok=True)

def digest_file(f):
    check = hashlib.sha256()
    while block := f.read(262144):
        check.update(block)
    return check.hexdigest()

def main():
    folder = pathlib.Path(os.environ["LOCALAPPDATA"]) / "NkShawa/Native8/Updates"
    url = f"https://api.github.com/repos/{REPO}/releases/latest"
    with urllib.request.urlopen(url, timeout=10) as response:
        info = json.loads(response.read(2000000))
    suffix = "windows-x64.zip" if os.name == "nt" else "linux-x86_64.tar.gz"
    target = candidate(info, sys.argv[1], suffix)
    if not target:
        print("current")
        return
    path = folder / target[0]
    if path.is_file() and path.stat().st_size == target[3]:
        with path.open("rb") as f:
            if digest_file(f) == target[2]:
                print("ready")
                return
    with urllib.request.urlopen(target[1], timeout=30) as response:
        stage(folder, target, response)
    print("ready")

if __name__ == "__main__":
    main()
