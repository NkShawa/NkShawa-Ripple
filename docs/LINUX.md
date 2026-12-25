# NkShawa Ripple 9.0.0 for Linux x86_64

This preview targets Ubuntu 24.04 on a 64-bit Intel or AMD desktop. Use an X11 or Wayland session. The archive includes the native Rust and Slint executable and the Python modules. It uses the system Python 3.12 interpreter.

## Install

Download the Linux archive and the adjacent .sha256 file from [GitHub Releases](https://github.com/NkShawa/NkShawa-Ripple/releases/tag/v9.0.0). From your download directory run

```sh
sha256sum -c NkShawa-Ripple-9.0.0-linux-x86_64.tar.gz.sha256
tar -xzf NkShawa-Ripple-9.0.0-linux-x86_64.tar.gz
sudo apt install python3 python3-cryptography libasound2t64 libxkbcommon0 libxkbcommon-x11-0 libwayland-client0 libx11-6 libxcursor1 libxi6 libxrandr2 libegl1 libgl1 libfontconfig1 xdg-utils zenity libsecret-tools
cd NkShawa-Ripple-9.0.0-linux-x86_64
./NkShawa
```

Keep the extracted folder together. Run the player as your desktop user. If the graphics driver cannot initialize, try `SLINT_BACKEND=winit-software ./NkShawa`. FFmpeg is optional for local Opus files and background video.

## Differences from Windows

- The Linux preview has no Windows tray, global media keys, SMTC or built-in WinRT radio playback. Standard playback controls are in the app.
- Profile files live under `$XDG_DATA_HOME/NkShawa/Native8` or `~/.local/share/NkShawa/Native8`. Sign-in requires an unlocked desktop Secret Service keyring. Guest mode can run without it. For browser sign-in install a desktop Chromium or Google Chrome. The experimental Spotify and Apple Music integrations require developer configuration.
- This archive targets Ubuntu 24.04. Other distributions, ARM devices, real account sign-in and physical audio devices have not been tested.

## Build

Install stable Rust, gcc, pkg-config, libasound2-dev, libxkbcommon-dev, libxkbcommon-x11-dev, libwayland-dev, libfontconfig1-dev and python3-venv. Run `cargo build --release --locked` followed by `bash scripts/linux/package.sh`. The workflow tests the extracted package under Xvfb.

## Українською

Архів призначено для Ubuntu 24.04 x86_64 з Python 3.12. Завантаж файли `.tar.gz` і `.sha256` з одного релізу, виконай команди з розділу Install та запускай `./NkShawa` від звичайного користувача. Додаткові модулі Python вже в архіві.

Якщо драйвер відеокарти заважає запуску, спробуй `SLINT_BACKEND=winit-software ./NkShawa`. Для збереження сеансів потрібна розблокована системна в’язка ключів Secret Service. У цій збірці недоступні трей Windows, системна картка SMTC, глобальні медіаклавіші й вбудоване відтворення радіо через WinRT. Звичайні кнопки плеєра працюють у вікні програми.
