"""Check stable NkShawa builds and install a verified native package."""
import contextlib
import shutil
import hashlib
import json
import os
import pathlib
import re
import sys
import subprocess
import tempfile
import urllib.request
import zipfile

REPO = "NkShawa/NkShawa-Ripple"
MAX_SIZE = 1024 ** 3
LIVE_ASSET = "NkShawa-Live.zip"
LIVE_ALLOWED_FILES = {"bridge.py", "services.py", "scrobble.py", "studio_tools.py", "live_manifest.json"}
LIVE_ALLOWED_PREFIXES = ("runtime/packages/", "locales/")

def version(tag):
    if not re.fullmatch(r"v?\d{1,6}\.\d{1,6}\.\d{1,6}", tag):
        raise ValueError("version")
    return tuple(map(int, tag.lstrip("v").split(".")))

def candidate(info, current, suffix):
    tag = info["tag_name"]
    if info.get("draft") or info.get("prerelease") or version(tag) <= version(current):
        return None
    name = suffix if suffix in ("NkShawa-Setup.exe", "NkShawa.AppImage", LIVE_ASSET) else (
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


# A system process can wait without locking the installed Python runtime.
# Keep paths out of the PowerShell source and check the digest again after exit.
WINDOWS_RESTART = r"""
$ErrorActionPreference = 'Stop'
$setup = $env:NK_INSTALLER
$folder = [IO.Path]::GetFullPath($env:NK_DESTINATION)
$player = Join-Path $folder 'NkShawa-Ripple.exe'
$parent = Get-Process -Id ([int]$env:NK_PARENT) -ErrorAction SilentlyContinue
if ($parent -and !$parent.WaitForExit(60000)) { exit 2 }
$archive = $null
$installing = $false
$old = $env:NK_ORIGINAL
$nonce = [guid]::NewGuid().ToString('N')
$updates = Join-Path $env:LOCALAPPDATA 'NkShawa\Native8\Updates'
$signal = Join-Path $updates ('boot-' + $nonce + '.ok')
$backup = Join-Path $updates 'previous-windows.zip'
$created = Join-Path $updates ('rollback-' + $nonce + '.zip')
$pathPrefix = $folder.TrimEnd('\') + '\'
# Only package-owned files, never the data directory or browser sessions.
$files = @('NkShawa-Ripple.exe','bridge.py','services.py','studio_tools.py','scrobble.py')
$trees = @('runtime','locales')
function Save-NkProgramFile([string]$name) {
    $file = Get-Item -LiteralPath $name -Force
    if (($file.Attributes -band [IO.FileAttributes]::ReparsePoint) -or !$file.FullName.StartsWith($pathPrefix,[StringComparison]::OrdinalIgnoreCase)) { throw 'Unsupported package link' }
    if ($file.PSIsContainer) {
        foreach ($child in (Get-ChildItem -LiteralPath $file.FullName -Force)) {
            Save-NkProgramFile $child.FullName
        }
    } else {
        $rel = $file.FullName.Substring($pathPrefix.Length)
        [void][IO.Compression.ZipFileExtensions]::CreateEntryFromFile($archive,$file.FullName,$rel,[IO.Compression.CompressionLevel]::Fastest)
    }
}
try {
    $stream = [IO.File]::OpenRead($setup)
    $sha = [Security.Cryptography.SHA256]::Create()
    $digest = [BitConverter]::ToString($sha.ComputeHash($stream)).Replace('-', '')
    if ($digest -ne $env:NK_DIGEST) { throw 'Installer checksum mismatch' }
    [void][IO.Directory]::CreateDirectory($updates)
    if ([IO.File]::Exists($player)) {
        Add-Type -AssemblyName System.IO.Compression
        Add-Type -AssemblyName System.IO.Compression.FileSystem
        $archive = [IO.Compression.ZipFile]::Open($created,[IO.Compression.ZipArchiveMode]::Create)
        try {
            foreach ($name in ($files + $trees)) {
                $path = Join-Path $folder $name
                if (Test-Path -LiteralPath $path) { Save-NkProgramFile $path }
            }
        } finally { $archive.Dispose(); $archive = $null }
        if ([IO.File]::Exists($backup)) { [IO.File]::Replace($created,$backup,[System.Management.Automation.Language.NullString]::Value) }
        else { [IO.File]::Move($created,$backup) }
        $archive = [IO.Compression.ZipFile]::OpenRead($backup)
        if (!$archive.GetEntry('NkShawa-Ripple.exe')) { throw 'Incomplete rollback package' }
    }
    $options = '/VERYSILENT /SUPPRESSMSGBOXES /NORESTART /NOCLOSEAPPLICATIONS /DIR="' + $folder + '" /LOG="' + $setup + '.log"'
    $installing = $true
    $install = Start-Process -FilePath $setup -ArgumentList $options -WindowStyle Hidden -Wait -PassThru
    if ($install.ExitCode -ne 0) { throw "Setup exit code $($install.ExitCode)" }
    if (![IO.File]::Exists($player)) { throw 'Player missing after update' }
    $env:NK_BOOT_ID = $nonce
    $child = Start-Process -FilePath $player -WorkingDirectory $folder -PassThru
    if ($env:NK_EXPECTED) {
        for ($i=0; $i -lt 300; $i++) {
            if ([IO.File]::Exists($signal) -and [IO.File]::ReadAllText($signal) -eq $env:NK_EXPECTED) { exit 0 }
            if ($child.WaitForExit(100)) {
                if ([IO.File]::Exists($signal) -and [IO.File]::ReadAllText($signal) -eq $env:NK_EXPECTED) { exit 0 }
                throw 'Updated player exited before startup confirmation'
            }
        }
        # A slow or hung process may still own the installation. Never kill it.
        'Startup unconfirmed, previous package retained' | Set-Content -LiteralPath ($setup + '.error')
    }
} catch {
    $_.Exception.Message | Set-Content -LiteralPath ($setup + '.error')
    $env:NK_BOOT_ID = $null
    if ($installing -and $archive) {
        # Unpack completely before replacing the failed build. This archive
        # stays open for the entire install, and cannot be swapped on disk.
        $stage = Join-Path $folder ('.restore-' + $nonce)
        [void][IO.Directory]::CreateDirectory($stage)
        [IO.Compression.ZipFileExtensions]::ExtractToDirectory($archive,$stage)
        foreach ($name in ($trees + $files)) {
            $saved = Join-Path $stage $name
            $target = Join-Path $folder $name
            if (![IO.Path]::GetFullPath($target).StartsWith($pathPrefix,[StringComparison]::OrdinalIgnoreCase)) { throw 'Invalid rollback path' }
            if ([IO.Directory]::Exists($saved)) {
                if ([IO.Directory]::Exists($target)) {
                    [IO.Directory]::Move($target,(Join-Path $stage ('failed-' + $name)))
                }
                [IO.Directory]::Move($saved,$target)
            } elseif ([IO.File]::Exists($saved)) {
                if ([IO.File]::Exists($target)) { [IO.File]::Replace($saved,$target,(Join-Path $stage ('failed-' + $name))) }
                else { [IO.File]::Move($saved,$target) }
            }
        }
    }
    if ([IO.File]::Exists($old)) {
        Start-Process -FilePath $old -WorkingDirectory (Split-Path -LiteralPath $old)
    }
} finally {
    if ($archive) { $archive.Dispose() }
    if ($stream) { $stream.Dispose() }
    if ($sha) { $sha.Dispose() }
}
"""


def windows_restart(path, parent, pin, quiet, expected=""):
    pid = int(parent)
    if pid < 2:
        raise ValueError("parent")
    root = pathlib.Path(sys.executable).parent.parent
    # Portable copies migrate to the per-user program directory.
    destination = root if (root / "unins000.exe").is_file() else (
        pathlib.Path(os.environ["LOCALAPPDATA"]) / "Programs/NkShawa Ripple")
    shell = pathlib.Path(os.environ["SystemRoot"]) / "System32/WindowsPowerShell/v1.0/powershell.exe"
    env = dict(os.environ, PSModulePath=str(shell.parent / "Modules"), NK_PARENT=str(pid), NK_INSTALLER=str(path), NK_DIGEST=pin,
               NK_DESTINATION=str(destination), NK_EXPECTED=expected, NK_ORIGINAL=str(root / "NkShawa-Ripple.exe"))
    return subprocess.Popen([str(shell), "-NoProfile", "-NonInteractive", "-Command", WINDOWS_RESTART],
                            cwd=path.parent, env=env, creationflags=subprocess.CREATE_NO_WINDOW, **quiet)


def _allowed_live_entry(rel):
    if not rel or ":" in rel or rel.startswith("/") or "\\" in rel or ".." in rel.split("/"):
        return False
    lower = rel.lower()
    if lower.endswith((".exe", ".dll", ".so", ".dylib", ".bat", ".cmd", ".ps1", ".vbs")):
        return False
    if rel in LIVE_ALLOWED_FILES:
        return True
    return any(rel.startswith(prefix) and len(rel) > len(prefix) for prefix in LIVE_ALLOWED_PREFIXES)


def apply_live_bundle(zip_path, root, state_dir=None, tag=""):
    """Stage a verified bundle and roll back a failed commit, including its version marker."""
    root = pathlib.Path(root).resolve()
    if not zip_path.is_file() or zip_path.is_symlink():
        raise ValueError("invalid live archive")
    staged_ops = []
    with zipfile.ZipFile(zip_path, "r") as zf:
        infos = [i for i in zf.infolist() if not i.is_dir()]
        if not infos or len(infos) > 2048:
            raise ValueError("invalid live bundle entries")
        total_bytes = 0
        for info in infos:
            rel = info.filename
            if any(part in {"", ".", ".."} or part.rstrip(" .") != part for part in rel.split("/")):
                raise ValueError("invalid live path")
            mode = (info.external_attr >> 16) & 0o170000
            if mode == 0o120000 or not _allowed_live_entry(rel):
                raise ValueError(f"disallowed live entry: {rel}")
            total_bytes += info.file_size
            if info.file_size < 0 or total_bytes > 128 * 1024 * 1024:
                raise ValueError("live bundle too large")
            original = root / rel
            dest = original.resolve()
            if original != dest or root not in dest.parents:
                raise ValueError("path traversal")
            staged_ops.append((info, dest))

        # Extract and verify every CRC before touching any installed file.
        # Each temporary directory lives on its destination's volume.
        if len({os.path.normcase(str(dest)) for _, dest in staged_ops}) != len(staged_ops):
            raise ValueError("duplicate live entry")
        if state_dir is not None and tag:
            version(tag)
            sd = pathlib.Path(state_dir)
            sd.mkdir(parents=True, exist_ok=True)
            staged_ops.append((None, sd / "live_version.txt"))
        with contextlib.ExitStack() as stack:
            replacements = []
            for info, dest in staged_ops:
                dest.parent.mkdir(parents=True, exist_ok=True)
                if dest.exists() and not dest.is_file():
                    raise ValueError("invalid target")
                work = pathlib.Path(stack.enter_context(tempfile.TemporaryDirectory(dir=dest.parent)))
                tmp = work / "new"
                with tmp.open("xb") as out:
                    if info is None:
                        out.write(tag.lstrip("v").encode("ascii"))
                    else:
                        with zf.open(info) as src:
                            shutil.copyfileobj(src, out)
                    out.flush()
                    os.fsync(out.fileno())
                old = work / "old" if dest.exists() else None
                if old is not None:
                    shutil.copy2(dest, old)
                replacements.append((tmp, dest, old))
            applied = []
            try:
                for tmp, dest, old in replacements:
                    os.replace(tmp, dest)
                    applied.append((dest, old))
            except OSError:
                for dest, old in reversed(applied):
                    if old is None:
                        dest.unlink(missing_ok=True)
                    else:
                        os.replace(old, dest)
                raise


def effective_current(current, folder):
    live_ver_file = folder.parent / "Live" / "live_version.txt"
    if live_ver_file.is_file():
        try:
            lv = live_ver_file.read_text(encoding="utf-8").strip()
            if version(lv) > version(current):
                return lv
        except Exception:
            pass
    return current


def latest_live_or_native(current):
    url = f"https://api.github.com/repos/{REPO}/releases/latest"
    request = urllib.request.Request(url, headers={"User-Agent": "NkShawa/" + current})
    with urllib.request.urlopen(request, timeout=12) as response:
        info = json.loads(response.read(2000000))
    tag = info["tag_name"].lstrip("v")
    # A live patch only replaces scripts. It cannot satisfy a native
    # update, even if both packages have the same release number.
    name = "NkShawa-Setup.exe" if os.name == "nt" else "NkShawa.AppImage"
    if any(asset["name"] == name for asset in info["assets"]):
        return tag, "native", candidate(info, current, name)
    return tag, "live", candidate(info, current, LIVE_ASSET)


# The image continues to run from its old mount until it exits. The launcher
# owns a rollback copy on the installation volume and never kills a slow app.
LINUX_RESTART = r"""
while kill -0 "$1" 2>/dev/null; do sleep 0.2; done
"$2" &
child=$!
i=0
while [ "$i" -lt 150 ]; do
    if [ -f "$4" ] && [ "$(cat "$4")" = "$5" ]; then exit 0; fi
    if ! kill -0 "$child" 2>/dev/null; then
        wait "$child"
        if [ -f "$4" ] && [ "$(cat "$4")" = "$5" ]; then exit 0; fi
        if [ -f "$3" ] && [ ! -L "$3" ] && [ "$2" -ef "$6" ]; then
            mv -f -- "$3" "$2" || exit 1
            unset NK_BOOT_ID
            exec "$2"
        fi
        exit 1
    fi
    i=$((i+1))
    sleep 0.2
done
"""


def restart_image(path, target, image, pid, env, quiet, folder, expected):
    # Restore the original inode if launching the supervisor fails.
    if not image.is_absolute() or image.is_symlink() or not image.is_file():
        raise ValueError("invalid image path")
    nonce = os.urandom(16).hex()
    env["NK_BOOT_ID"] = nonce
    backup = image.with_name(image.name + ".previous")
    signal = folder / ("boot-" + nonce + ".ok")
    installed = image.with_name("." + image.name + ".pending")
    with tempfile.TemporaryDirectory(dir=image.parent) as tmp:
        prior = pathlib.Path(tmp) / "prior"
        os.link(image, prior)
        replace_image(path, target, image)
        try:
            os.replace(prior, backup)
            pending = pathlib.Path(tmp) / "installed"
            os.link(image, pending)
            os.replace(pending, installed)
            subprocess.Popen(["/bin/sh", "-c", LINUX_RESTART, "nkshawa", str(pid), str(image),
                              str(backup), str(signal), expected, str(installed)],
                             cwd=image.parent, env=env, start_new_session=True, **quiet)
        except OSError:
            os.replace(prior if prior.exists() else backup, image)
            raise


def main():
    current, action, expected, pin, parent = sys.argv[1:6]
    folder = pathlib.Path(os.environ["LOCALAPPDATA"]) / "NkShawa/Native8/Updates"
    if action in ("live-check", "live-download"):
        number, kind, target = latest_live_or_native(current)
        if not target or (kind == "live" and version(number) <= version(effective_current(current, folder))):
            print("current")
            return
        root = pathlib.Path(sys.executable).parent.parent
        can_live = os.name == "nt" and not os.environ.get("APPIMAGE")
        if action == "live-check":
            if kind == "live" and can_live:
                print("live", number, target[2])
            elif os.name != "nt" and not os.environ.get("APPIMAGE"):
                print("portable", number)
            else:
                print("available", number, target[2])
            return
        if not can_live:
            raise PermissionError("live update is not supported on read-only Linux bundles")
        if kind != "live" or (expected, pin) != (number, target[2]):
            raise ValueError("release changed")
        path = folder / number / target[0]
        if not verified(path, target):
            with urllib.request.urlopen(target[1], timeout=40) as stream:
                stage(path.parent, target, stream)
        apply_live_bundle(path, root, state_dir=folder.parent / "Live", tag=number)
        print("hot-applied", number)
        return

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
        windows_restart(path, parent, pin, quiet, expected)
    else:
        image = pathlib.Path(os.environ["APPIMAGE"])
        pid = int(parent)
        if pid < 2:
            raise ValueError("parent")
        env = dict(os.environ)
        for key in ("APPIMAGE", "APPDIR", "ARGV0", "OWD", "LD_LIBRARY_PATH"):
            env.pop(key, None)
        restart_image(path, target, image, pid, env, quiet, folder, expected)
    print("started")


if __name__ == "__main__":
    main()
