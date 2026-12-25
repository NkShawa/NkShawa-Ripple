<p align="center">
  <a href="BUILD.md" title="English"><img alt="English" src="buttons/en-active.svg" width="101" height="32"></a>
  <a href="uk/BUILD.md" title="Українська"><img alt="Українська" src="buttons/uk.svg" width="126" height="32"></a>
  <a href="ru/BUILD.md" title="Русский"><img alt="Русский" src="buttons/ru.svg" width="103" height="32"></a>
  <a href="pl/BUILD.md" title="Polski"><img alt="Polski" src="buttons/pl.svg" width="86" height="32"></a>
  <a href="de/BUILD.md" title="Deutsch"><img alt="Deutsch" src="buttons/de.svg" width="103" height="32"></a>
  <br>
  <a href="fr/BUILD.md" title="Français"><img alt="Français" src="buttons/fr.svg" width="106" height="32"></a>
  <a href="es/BUILD.md" title="Español"><img alt="Español" src="buttons/es.svg" width="101" height="32"></a>
  <a href="be/BUILD.md" title="Беларуская"><img alt="Беларуская" src="buttons/be.svg" width="132" height="32"></a>
  <a href="crh/BUILD.md" title="Qırımtatarca"><img alt="Qırımtatarca" src="buttons/crh.svg" width="137" height="32"></a>
  <a href="tt/BUILD.md" title="Татарча"><img alt="Татарча" src="buttons/tt.svg" width="111" height="32"></a>
</p>
<p align="center">
  <a href="../README.md">Home</a> ·
  <a href="../Guide.md">User guide</a> ·
  <a href="../CHANGELOG.md">Changelog</a> ·
  <a href="LANGUAGES.md">Languages</a>
</p>

# Build NkShawa Ripple for Windows x64

The repository includes the Slint interface, Rust player, Python catalog worker, assets and tests. To run the app without building it, download the [Windows release](https://github.com/NkShawa/NkShawa-Ripple/releases/latest).

## 1. Prepare the tools

- Install Git, PowerShell and stable 64-bit Rust with Cargo.
- For MSVC, install Visual Studio Build Tools with the C++ components and Windows SDK. For GNU, put MinGW-w64, GCC, `windres` and `ar` on PATH. Version 8.1.2 was built with Rust 1.100.0 for `x86_64-pc-windows-gnu`.
- For a fresh runtime, use CPython 3.15 x64, pip and the matching Windows embeddable package. The release uses CPython 3.15.2. If you have the release archive, copy its entire `runtime` folder and skip step 3.

## 2. Build the executable

Run these commands in PowerShell.

```powershell
git clone https://github.com/NkShawa/NkShawa-Ripple.git
Set-Location NkShawa-Ripple
cargo build --release --locked
```

By default, Cargo writes `target\release\NkShawa.exe`. The build script compiles the Slint interface and embeds the dictionaries, flags, application icon and Windows manifest. Keep local toolchain paths out of version control.

## 3. Prepare the catalog runtime

Extract a clean copy of CPython Embedded into `runtime` at the project root. Verify that `runtime\python.exe` is directly inside that folder. In the following commands, `py -3.15` runs the full Python installation with pip.

```powershell
@('python315.zip', '.', 'packages') | Set-Content -Encoding ascii runtime\python315._pth
py -3.15 -m pip install --no-compile --no-deps --target runtime\packages -r requirements.txt
.\runtime\python.exe -I -B -X utf8 -c "import requests, mutagen, ytmusicapi, yt_dlp"
```

Use a clean directory for each new runtime to avoid mixing package versions. The pinned dependencies match the portable release. FFmpeg and Deno are separate optional executables. Place ffmpeg.exe beside the player for local Opus decoding and video backgrounds. See [service configuration](service-signin.md) for the optional account integrations.

## 4. Run tests and package the build

```powershell
cargo test --release --locked
.\runtime\python.exe -I -B -X utf8 -m unittest discover -s tests -v
.\runtime\python.exe -I -B -X utf8 scripts\package.py --exe target\release\NkShawa.exe --runtime runtime
Get-FileHash -Algorithm SHA256 dist\*.zip
Get-Content dist\SHA256SUMS.txt
```

`scripts/package.py` checks the runtime layout and package versions, creates a ZIP and verifies its integrity. It reads the release version from `Cargo.toml`. If you set `CARGO_TARGET_DIR`, pass the actual executable path to `--exe`.

The Python tests use temporary profiles and simulated catalog responses. They cover likes and unlikes, delayed confirmation, account changes, locked session files and network failures without writing to a real account. Station tests cover exact matches, prefixes, stale results, caching, address filtering and separation of station metadata from music. Rust tests check dictionary keys, placeholders and flag assets for all [interface languages](LANGUAGES.md).

Three Rust tests are skipped by default.

| Test | How to run it |
| --- | --- |
| `silent_local_station` | Run `cargo test --release --locked silent_local_station -- --ignored` with a Windows media device. The test uses silence from a loopback server. |
| `silent_transport` | Set `NK_TEST_FILE` to one of your own audio files longer than eight seconds. |
| `desktop_ready` | Start Discord Desktop first. |

The optional `lab` feature enables UI checks and blocks real rating changes. Leave it off for release builds.

## 5. Verify the portable ZIP

1. Compare the SHA-256 with `SHA256SUMS.txt` and extract the ZIP into a new directory.
2. Check for `NkShawa-Ripple.exe`, `bridge.py`, `scrobble.py`, `requirements.txt`, `Guide.md`, `docs/uk/Guide.md`, `docs/buttons/`, `licenses/flag-icons.txt` and `runtime`.
3. Open the player, song menu, Studio and settings. After restarting, use **Check connection** in the account menu to verify sign-in.
4. Keep `%LOCALAPPDATA%\NkShawa`, personal music, browser profiles and Studio project files out of the archive.

<a id="demucs"></a>
## Optional Hybrid Demucs setup

This module creates an instrumental from your own recording. The rest of the player works without it. Use a compatible Python 3.11 or later environment with `av`, `numpy`, `torch` and `torchaudio` that provides `torchaudio.models.hdemucs_high`.

- Install the environment at `studio-runtime\Scripts\python.exe` relative to the app, or set `NKSHAWA_STUDIO_PYTHON` to the full path of its `python.exe` before launching.
- Place the compatible `hdemucs_high_trained.pt` file next to the app. The expected SHA-256 in [src/separate.py](../src/separate.py) is `a004b2790d73ffeaa535db458a1a79b539dfdbafBccc31f275d07e632ebd7816`.
- The ZIP excludes the model and its additional dependencies.

## How the player communicates with the catalog

Rust starts `runtime\python.exe -I -B -X utf8 bridge.py` as a child process. Each line on the standard streams contains one UTF-8 JSON object. The catalog worker runs separately from the UI.

The `ratings` operation returns video IDs, and `rating` changes the rating of one video. Requests use one ordered queue. The app checks the track ID, request number and session revision on each reply. It reads the list again after a rating change and only retries reads. Windows stores profile data separately from the application folder.
