# NkShawa Ripple 9.1.0 for Linux x86_64

Download [NkShawa.AppImage](https://github.com/NkShawa/NkShawa-Ripple/releases/latest/download/NkShawa.AppImage) into a writable folder on an Ubuntu 24.04 desktop. The AppImage includes the Python runtime.

```sh
chmod +x NkShawa.AppImage
./NkShawa.AppImage
```

If FUSE is unavailable, use `./NkShawa.AppImage --appimage-extract-and-run`. Install libsecret-tools for account storage. System graphics and audio libraries are required. To update in place, keep the AppImage in a writable directory. Older builds need this manual installation once.

## Differences from Windows

- The Linux preview has no Windows SMTC or built-in WinRT radio playback. Standard playback controls are in the app.
- Profile files live under `$XDG_DATA_HOME/NkShawa/Native8` or `~/.local/share/NkShawa/Native8`. Sign-in requires an unlocked desktop Secret Service keyring. Guest mode can run without it. For browser sign-in install a desktop Chromium or Google Chrome. The experimental Spotify and Apple Music integrations require developer configuration.
- This AppImage targets Ubuntu 24.04. Other distributions, ARM devices, real account sign-in and physical audio devices have not been tested.

## Build

Install stable Rust, gcc, pkg-config, libasound2-dev, libxkbcommon-dev, libxkbcommon-x11-dev, libwayland-dev, libfontconfig1-dev and python3-venv. Run `cargo build --release --locked` followed by `bash scripts/linux/package.sh`. The workflow tests the extracted package under Xvfb.

## Українською

Завантаж NkShawa.AppImage до теки з правом запису, дозволь запуск файлу як програми й відкрий його. Для збереження акаунтів потрібні libsecret-tools і розблокована системна в’язка ключів. Радіо через WinRT доступне лише у Windows.
