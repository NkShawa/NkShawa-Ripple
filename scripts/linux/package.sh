#!/usr/bin/env bash
set -euo pipefail
cd "$(dirname "$0")/../.."
version=$(python3 -c 'import tomllib; print(tomllib.load(open("Cargo.toml","rb"))["package"]["version"])')
name="NkShawa-Ripple-$version-linux-x86_64"
stage=$(mktemp -d)
root="$stage/$name"
mkdir -p "$root/runtime" "$root/licenses" "$root/docs" dist
install -m755 target/release/NkShawa "$root/NkShawa"
install -m755 scripts/linux/python "$root/runtime/python"
install -m644 scripts/linux/linux_vault.py "$root/runtime/"
install -m755 scripts/linux/linux_mpris.py "$root/runtime/"
install -m644 scripts/linux/nkshawa.desktop "$root/nkshawa.desktop"
install -m644 LICENSE bridge.py scrobble.py services.py studio_tools.py requirements.txt docs/LINUX.md "$root/"
install -m644 docs/service-signin.md "$root/docs/"
install -m644 assets/flags/LICENSE.txt "$root/licenses/flag-icons.txt"
install -m644 assets/icon.png "$root/NkShawa.png"
python3 -m venv "$stage/build"
"$stage/build/bin/python" -m pip install --only-binary=:all: --platform any --python-version 3.12 \
    --implementation py --abi none --no-compile --no-deps --target "$root/runtime/vendor" -r requirements.txt
# Only the Python modules are used. Generated CLI scripts contain build-host paths.
python3 - "$root/runtime/vendor" <<'PY'
from pathlib import Path
import sys
folder = Path(sys.argv[1])
for entry in (folder/'bin').glob('*'):
    entry.unlink()
for pattern in ('*.so', '*.exe', '*.dll', '*.pyc', 'direct_url.json'):
    assert not list(folder.rglob(pattern)), pattern
PY
tar -C "$stage" -czf "dist/$name.tar.gz" "$name"
(cd dist && sha256sum "$name.tar.gz" > "$name.tar.gz.sha256")
