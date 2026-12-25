#!/usr/bin/env bash
set -euo pipefail
base=https://github.com/NkShawa/NkShawa-Ripple/releases/download/v9.0.0
curl -fsSL --retry 3 "$base/NkShawa-Ripple-9.0.0-linux-x86_64.tar.gz" -o linux.tar.gz
echo "3b9b66c453097eb53e551095ddaa6448a670563e06e42ea07d4fe21864cc7c6e  linux.tar.gz" | sha256sum -c -
curl -fsSL --retry 3 -H 'Accept: application/octet-stream' https://api.github.com/repos/AppImage/type2-runtime/releases/assets/657374641 -o runtime.bin
echo "617aa77314d57c8b8e4fae9c3f0b35af7b30d5529cb69e98f64f92510ed98a46  runtime.bin" | sha256sum -c -
mkdir -p AppDir/usr/bin AppDir/usr/lib out
tar -xzf linux.tar.gz --strip-components=1 -C AppDir
cp scripts/linux/nkshawa.desktop AppDir/nkshawa.desktop
mv AppDir/NkShawa.png AppDir/nkshawa.png
ln -s nkshawa.png AppDir/.DirIcon
# Keep the helper interpreter and its modules together, even on non-Python desktops.
cp -L /usr/bin/python3.12 AppDir/usr/bin/
cp -a /usr/lib/python3.12 AppDir/usr/lib/
cp -a /usr/lib/python3/dist-packages/{cryptography,cffi*,_cffi_backend*.so} AppDir/runtime/vendor/ 2>/dev/null || test -d AppDir/runtime/vendor/cryptography
mkdir -p AppDir/licenses
for pkg in python3.12 python3-cryptography python3-cffi-backend; do
  cp -L "/usr/share/doc/$pkg/copyright" "AppDir/licenses/$pkg.txt"
done
mv AppDir/runtime/python AppDir/runtime/worker.py
cat > AppDir/runtime/python <<'PY'
#!/bin/sh
dir=$(dirname "$(readlink -f "$0")")
exec "$dir/../usr/bin/python3.12" -I -B "$dir/worker.py" "$@"
PY
cat > AppDir/AppRun <<'RUN'
#!/bin/sh
set -eu
cd "$(dirname "$(readlink -f "$0")")"
exec ./NkShawa "$@"
RUN
chmod +x AppDir/{AppRun,NkShawa,runtime/python}
mksquashfs AppDir squash.img -root-owned -noappend -comp zstd -no-progress
cat runtime.bin squash.img > out/NkShawa.AppImage
chmod +x out/NkShawa.AppImage
export HOME="$RUNNER_TEMP/profile" XDG_DATA_HOME="$RUNNER_TEMP/data" LOCALAPPDATA="$RUNNER_TEMP/data" SLINT_BACKEND=winit-software
mkdir -p "$HOME" "$LOCALAPPDATA"
out/NkShawa.AppImage --appimage-extract >/dev/null
squashfs-root/runtime/python -I -B -X utf8 -c 'import sys, requests, ytmusicapi, mutagen, linux_vault, yt_dlp; from cryptography.fernet import Fernet; print(sys.prefix); assert "squashfs-root" in sys.prefix'
xvfb-run -a bash -ec '
  out/NkShawa.AppImage --appimage-extract-and-run &
  pid=$!
  trap "kill $pid || true" EXIT
  timeout 35 xdotool search --sync --onlyvisible --name "NkShawa"
  kill -0 "$pid"
'
sha256sum out/*