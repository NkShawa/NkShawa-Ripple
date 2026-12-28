"""Exercise a real debug client's recovery using a local stand-in worker.
Run with a Windows Preview ZIP that contains Preview.cmd and the Python runtime.
"""
import argparse
import json
import os
from pathlib import Path
import subprocess
import tempfile
import zipfile

STUB = r'''
import json
import os
import sys
from pathlib import Path

root = Path(os.environ["TEMP"])
log = root / "worker.log"
def event(s):
    with log.open("a", encoding="utf-8") as f:
        print(s, file=f)
def emit(**fields):
    print(json.dumps(fields), flush=True)

if not log.exists():
    event("first worker crashed")
    sys.exit(3)

event("service started")
emit(op="ready", auth=True, account="Test", revision=7)
tried = False
for line in sys.stdin:
    r = json.loads(line)
    op = r.get("op", "")
    event(op)
    if op == "ratings":
        emit(op=op, ids=[], revision=7)
    elif op == "library" and r.get("seq")==2:
        assert r.get("revision") == 7
        if not tried:
            tried = True
            event("offline")
            emit(op="error", task=op, seq=2, revision=7, reauth=False, msg="offline")
        else:
            assert r.get("refresh") is True
            event("restored")
            emit(op=op, seq=2, revision=7, rows=[dict(id="saved",kind="playlist",title="Test")])
            emit(op=op, seq=2, revision=6, rows=[])
    elif op not in ("cover", "audio_quality"):
        emit(op=op, revision=7, seq=r.get("seq",0), rows=[])
'''


def smoke(package):
    with tempfile.TemporaryDirectory(prefix="orbit-reconnect-") as tmp:
        root = Path(tmp)
        with zipfile.ZipFile(package) as archive:
            assert all(p.startswith("NkShawa-Ripple/") and ".." not in Path(p).parts for p in archive.namelist())
            archive.extractall(root)
        app = root / "NkShawa-Ripple"
        (app / "bridge.py").write_text(STUB, encoding="utf-8")
        (root / ".nk-smoke").touch()
        data = root / "NkShawa/Native8"
        data.mkdir(parents=True)
        (data / "state.json").write_text(json.dumps({"welcomed": True, "language": "uk"}))
        env = {k:v for k,v in os.environ.items() if not k.startswith(("NS_","NKSHAWA_","NK_"))}
        env.update(TEMP=tmp, TMP=tmp, TMPDIR=tmp, LOCALAPPDATA=tmp,
                   NKSHAWA_PROFILE_ID="main", NS_ACCOUNT_CHECK="1", SLINT_BACKEND="winit-femtovg")
        info = subprocess.STARTUPINFO()
        info.dwFlags |= subprocess.STARTF_USESHOWWINDOW
        info.wShowWindow = subprocess.SW_HIDE
        result = subprocess.run([app / "NkShawa-Ripple.exe"], cwd=app, env=env, startupinfo=info,
                                timeout=85, capture_output=True)
        events = (root / "worker.log").read_text(encoding="utf-8").splitlines()
        print(events)
        session = next((line for line in result.stdout.splitlines() if line.startswith(b"session ready=")), b"")
        print(session)
        assert result.returncode == 0 and b"settings open=true finished" in result.stdout
        assert b"ready=true logged_in=true reconnect=false pins=1 " in session
        assert events[0]=="first worker crashed" and events.count("service started")==1
        assert events.count("offline")==events.count("restored")==1
        assert not set(events).intersection({"login","logout","rating","follow_artist","login_cookie"})
        print("worker restart, read retry and stale response checks passed")


if __name__ == "__main__":
    parser = argparse.ArgumentParser()
    parser.add_argument("preview_zip", type=Path)
    smoke(parser.parse_args().preview_zip)
