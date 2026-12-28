"""Package one Windows build with a clean embedded Python runtime."""
import argparse
import hashlib
import importlib.metadata
import re
import tomllib
import zipfile
from pathlib import Path

ROOT = Path(__file__).resolve().parents[1]


def normalize(name):
    return re.sub(r"[-_.]+", "_", name.lower())


def runtime_files(runtime):
    """Take Python modules recorded by the pinned distributions, never a user profile."""
    packages = runtime / "packages"
    for file in ("python.exe", "python315._pth", "python315.zip", "python315.dll", "LICENSE.txt"):
        if not (runtime / file).is_file():
            raise SystemExit(f"Missing embedded runtime file: {file}")
    lines = (runtime / "python315._pth").read_text(encoding="utf-8-sig").splitlines()
    paths = [line.strip() for line in lines if line.strip() and not line.strip().startswith("#")]
    if paths != ["python315.zip", ".", "packages"]:
        raise SystemExit("Expected python315.zip, . and packages in python315._pth")
    for file in sorted(runtime.iterdir()):
        if file.is_file() and (file.suffix.lower() in {".dll", ".pyd"} or file.name in {
            "python.exe", "pythonw.exe", "python315._pth", "python315.zip", "LICENSE.txt",
            "python.cat", "build-details.json",
        }):
            yield file
    expected = {}
    for line in (ROOT / "requirements.txt").read_text(encoding="utf-8-sig").splitlines():
        if line.strip() and not line.startswith("#"):
            name, version = line.strip().split("==")
            expected[normalize(name)] = version
    found = set()
    for dist in importlib.metadata.distributions(path=[str(packages)]):
        name = normalize(dist.metadata["Name"])
        if name not in expected or expected[name] != dist.version or name in found:
            raise SystemExit(f"Unexpected runtime package: {name} {dist.version}")
        found.add(name)
        if not dist.files:
            raise SystemExit(f"No package file list for {name}")
        for entry in dist.files:
            file = Path(dist.locate_file(entry)).resolve()
            if not file.is_relative_to(packages) or not file.is_file():
                continue
            subpath = file.relative_to(packages)
            if not (subpath.parts[0] == name or subpath.parts[0].endswith(".dist-info")):
                continue
            if file.suffix in (".pyc", ".pyo") or file.name == "direct_url.json":
                continue
            yield file
    if found != set(expected):
        raise SystemExit(f"Missing packages: {sorted(set(expected) - found)}")


def main():
    cli = argparse.ArgumentParser(description=__doc__)
    cli.add_argument("--exe", required=True, type=Path, help="Release build without the lab feature")
    cli.add_argument("--runtime", required=True, type=Path, help="Clean embedded Python 3.15 x64 directory")
    cli.add_argument("--out", type=Path, default=ROOT / "dist")
    cli.add_argument("--preview", action="store_true",
                     help="Package a private test build with an isolated profile launcher")
    cli.add_argument("--ffmpeg-dir", type=Path, help="Bundle an existing ffmpeg.exe with its FFmpeg-license.txt")
    args = cli.parse_args()
    version = tomllib.loads((ROOT / "Cargo.toml").read_text(encoding="utf-8-sig"))["package"]["version"]
    args.out.mkdir(parents=True, exist_ok=True)
    channel = "-preview" if args.preview else ""
    archive = args.out / f"NkShawa-Ripple-{version}{channel}-windows-x64.zip"
    runtime = args.runtime.resolve()
    entries = {"NkShawa-Ripple.exe": args.exe, "bridge.py": ROOT / "bridge.py",
               "scrobble.py": ROOT / "scrobble.py",
               "studio_tools.py": ROOT / "studio_tools.py",
               "services.py": ROOT / "services.py",
               "licenses/flag-icons.txt": ROOT / "assets/flags/LICENSE.txt",
               "docs/service-signin.md": ROOT / "docs/service-signin.md",
               "Guide.md": ROOT / "Guide.md", "docs/uk/Guide.md": ROOT / "docs/uk/Guide.md",
               "requirements.txt": ROOT / "requirements.txt"}
    entries["LICENSE"] = ROOT / "LICENSE"
    if args.ffmpeg_dir:
        for name in ("ffmpeg.exe", "FFmpeg-license.txt"):
            source = args.ffmpeg_dir / name
            if not source.is_file():
                raise SystemExit(f"Missing FFmpeg component: {name}")
            entries[name] = source
    if args.preview:
        entries["Preview.cmd"] = ROOT / "scripts/Preview.cmd"
        entries["PREVIEW-10.md"] = ROOT / "PREVIEW-10.md"
    # Keep relative language links usable when reading the extracted guides offline.
    for button in ("en", "en-active", "uk", "uk-active"):
        path = f"docs/buttons/{button}.svg"
        entries[path] = ROOT / path
    for file in runtime_files(runtime):
        if not file.resolve().is_relative_to(runtime):
            raise SystemExit("Invalid runtime path")
        entries["runtime/" + file.relative_to(runtime).as_posix()] = file
    with zipfile.ZipFile(archive, "w", compression=zipfile.ZIP_DEFLATED, compresslevel=6) as output:
        for name, file in sorted(entries.items()):
            output.write(file, "NkShawa-Ripple/" + name)
    with zipfile.ZipFile(archive) as result:
        if result.testzip() is not None:
            raise SystemExit("Corrupt archive")
    with archive.open("rb") as f:
        digest = hashlib.file_digest(f, "sha256").hexdigest()
    checksum = f"{digest}  {archive.name}\n"
    (args.out / ("SHA256SUMS-preview.txt" if args.preview else "SHA256SUMS.txt")).write_text(checksum, encoding="ascii", newline="\n")
    print(checksum, end="")


if __name__ == "__main__":
    main()
