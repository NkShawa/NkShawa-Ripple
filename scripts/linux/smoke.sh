#!/usr/bin/env bash
set -euo pipefail
artifact_dir=$(dirname "$(realpath "$1")")
stage=$(mktemp -d)
tar -xzf "$1" -C "$stage"
cd "$stage"/NkShawa-Ripple-*-linux-x86_64
export HOME="$stage/home" XDG_DATA_HOME="$stage/data" LOCALAPPDATA="$stage/data"
mkdir -p "$HOME" "$LOCALAPPDATA"
ldd ./NkShawa
# Exercise the packaged worker on a temporary bus without using a real desktop.
timeout 20s dbus-run-session -- ./runtime/python -I -B -X utf8 -c '
import json, subprocess
with subprocess.Popen(["./runtime/python","-I","-B","-X","utf8","runtime/linux_mpris.py"],
                      stdin=subprocess.PIPE,stdout=subprocess.PIPE,text=True) as child:
    try:
        event=json.loads(child.stdout.readline())
        assert event.get("mpris"),event
        base=["gdbus","call","--session","--dest","org.mpris.MediaPlayer2.nkshawa",
              "--object-path","/org/mpris/MediaPlayer2","--method"]
        result=subprocess.check_output(base+["org.freedesktop.DBus.Properties.Get",
                                       "org.mpris.MediaPlayer2","Identity"],text=True)
        assert "NkShawa" in result,result
    finally:
        child.stdin.close()
        child.wait(timeout=5)
'

./runtime/python -I -B -X utf8 -c 'import requests,ytmusicapi,yt_dlp,yt_dlp_ejs,mutagen,linux_vault,cryptography;print("Python dependencies OK")'
./runtime/python -I -B -X utf8 bridge.py </dev/null > "$stage/bridge.log"
grep -E '"op": *"ready"' "$stage/bridge.log"
echo '{"cmd":"hub-refresh","service":"Spotify","id":2}' | ./runtime/python -I -B -X utf8 services.py | grep spotify
# Exercise the Linux profile code without a real account or a desktop keyring.
./runtime/python -I -B -X utf8 -c '
from pathlib import Path
import runpy
from unittest.mock import patch
from subprocess import CompletedProcess
from cryptography.fernet import Fernet
from linux_vault import protect
key = Fernet.generate_key()
app = runpy.run_path("bridge.py")
with patch("linux_vault.subprocess.run", return_value=CompletedProcess([], 0, key, b"")):
    with app["profile_writer"]():
        app["store"]({"test": "profile-sample"})
    assert app["store"]() == {"test": "profile-sample"}
    path=app["BASE"] / "google.bin"
    assert b"profile-sample" not in path.read_bytes()
    path.unlink()
    assert protect(protect(b"test", True), False) == b"test"
app["db"].close()
'
export SLINT_BACKEND=winit-software
xvfb-run -a bash -ec '
    ./NkShawa &
    pid=$!
    trap "kill $pid || true" EXIT
    for i in {1..70}; do
        kill -0 "$pid"
        id=$(xdotool search --onlyvisible --name NkShawa | head -1)
        if [ -n "$id" ]; then break; fi
        sleep 0.5
    done
    test -n "$id"
    xdotool getwindowname "$id"
    xdotool windowsize "$id" 1152 720
    sleep 3
    kill -0 "$pid"
    pgrep -P "$pid" -af bridge.py
    timeout 5 ./NkShawa
    kill -0 "$pid"
    import -window "$id" "$HOME/linux-window.png"
'
cp "$HOME/linux-window.png" "$artifact_dir/linux-window.png"
