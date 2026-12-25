"""Seal profile files with a random key kept by the desktop Secret Service."""
import fcntl
import os
from pathlib import Path
import subprocess


def protect(data, encrypt):
    try:
        from cryptography.fernet import Fernet, InvalidToken
    except ImportError as exc:
        raise OSError("Install python3-cryptography to access saved sessions") from exc
    base = Path(os.environ["LOCALAPPDATA"]) / "NkShawa" / "Native8"
    attrs = ["application", "NkShawa-Ripple", "profile", str(base.resolve())]
    with (base / "keyring.lock").open("a+b") as lock:
        fcntl.flock(lock, fcntl.LOCK_EX)
        try:
            result = subprocess.run(["secret-tool", "lookup", *attrs], capture_output=True,
                                    timeout=45, check=False)
            key = result.stdout.strip()
            if not key and encrypt and result.returncode == 1 and not result.stderr:
                key = Fernet.generate_key()
                subprocess.run(["secret-tool", "store", "--label=NkShawa Ripple", *attrs],
                               input=key, check=True, capture_output=True, timeout=45)
            if not key or result.stderr:
                raise OSError("Unlock the desktop keyring to use NkShawa accounts")
            cipher = Fernet(key)
            return cipher.encrypt(data) if encrypt else cipher.decrypt(data)
        except (subprocess.SubprocessError, InvalidToken) as exc:
            raise OSError("Desktop keyring unavailable") from exc
