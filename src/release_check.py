"""Check stable NkShawa builds and install a verified native package."""
import hashlib
import json
import os
import pathlib
import re
import sys
import subprocess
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
    name = suffix if suffix in ("NkShawa-Setup.exe", "NkShawa.AppImage") else (
        "NkShawa-Ripple-" + tag.lstrip("v") + "-" + suffix)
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

def latest(current):
    url = f"https://api.github.com/repos/{REPO}/releases/latest"
    request = urllib.request.Request(url, headers={"User-Agent": "NkShawa/" + current})
    with urllib.request.urlopen(request, timeout=12) as response:
        info = json.loads(response.read(2000000))
    name = "NkShawa-Setup.exe" if os.name == "nt" else "NkShawa.AppImage"
    return info["tag_name"].lstrip("v"), candidate(info, current, name)


def verified(path, target):
    if path.is_symlink() or not path.is_file() or path.stat().st_size != target[3]:
        return False
    with path.open("rb") as stream:
        return digest_file(stream) == target[2]


def replace_image(path, target, current):
    # Stage on the destination filesystem. The running AppImage stays mounted.
    if not current.is_absolute() or not current.is_file() or current.is_symlink():
        raise ValueError("AppImage location")
    with current.open("rb") as old:
        if old.read(11)[8:] != b"AI\x02":
            raise ValueError("not a type 2 AppImage")
    with tempfile.TemporaryDirectory(dir=current.parent) as tmp:
        new = pathlib.Path(tmp) / target[0]
        with path.open("rb") as stream:
            stage(new.parent, target, stream)
        with new.open("r+b") as f:
            if f.read(11)[8:] != b"AI\x02":
                raise ValueError("invalid AppImage")
            os.fsync(f.fileno())
        new.chmod(0o755)
        os.replace(new, current)


def main():
    current, action, expected, pin, parent = sys.argv[1:6]
    folder = pathlib.Path(os.environ["LOCALAPPDATA"]) / "NkShawa/Native8/Updates"
    if action in ("check", "download"):
        number, target = latest(current)
        if not target:
            print("current")
            return
        if action == "check":
            if os.name != "nt" and not os.environ.get("APPIMAGE"):
                print("portable", number)
            else:
                print("available", number, target[2])
            return
        if (expected, pin) != (number, target[2]):
            raise ValueError("release changed")
        path = folder / number / target[0]
        if not verified(path, target):
            with urllib.request.urlopen(target[1], timeout=40) as stream:
                stage(path.parent, target, stream)
        print("ready")
        return

    if action != "apply" or version(expected) <= version(current) or not re.fullmatch("[a-f0-9]{64}", pin):
        raise ValueError("invalid request")
    name = "NkShawa-Setup.exe" if os.name == "nt" else "NkShawa.AppImage"
    path = folder / expected / name
    target = (name, "", pin, path.stat().st_size)
    if not verified(path, target) or not 0 < target[3] <= MAX_SIZE:
        raise ValueError("integrity")
    quiet = dict(stdin=subprocess.DEVNULL, stdout=subprocess.DEVNULL, stderr=subprocess.DEVNULL)
    if os.name == "nt":
        # The regular installer also handles portable-to-installed migration.
        subprocess.Popen([str(path), "/NORESTART"], cwd=path.parent, **quiet)
    else:
        image = pathlib.Path(os.environ["APPIMAGE"])
        pid = int(parent)
        if pid < 2:
            raise ValueError("parent")
        env = dict(os.environ)
        for key in ("APPIMAGE", "APPDIR", "ARGV0", "OWD", "LD_LIBRARY_PATH"):
            env.pop(key, None)
        replace_image(path, target, image)
        # Wait for the old single-instance lock to be released before relaunching.
        subprocess.Popen(["/bin/sh", "-c",
                          'while kill -0 "$1" 2>/dev/null; do sleep 0.2; done; exec "$2"',
                          "nkshawa", str(pid), str(image)], cwd=image.parent, env=env,
                         start_new_session=True, **quiet)
    print("started")


if __name__ == "__main__":
    main()
