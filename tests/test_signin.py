"""Offline contract tests for the service sign-in flow."""
import base64
import importlib.util
import json
from pathlib import Path
import unittest
from unittest.mock import patch

spec = importlib.util.spec_from_file_location("services", Path(__file__).resolve().parents[1] / "services.py")
s = importlib.util.module_from_spec(spec)
spec.loader.exec_module(s)


def sample(exp):
    def part(data):
        return base64.urlsafe_b64encode(json.dumps(data).encode()).decode().rstrip("=")
    return part({"alg":"ES256"})+"."+part({"exp":exp})+".test"


@patch.dict(s.os.environ, NKSHAWA_APPLE_TOKEN_URL="https://issuer.example/apple-token",
            NKSHAWA_APPLE_MUSIC_TOKEN="")
class SignIn(unittest.TestCase):
    def setUp(self):
        s._issuer_cache = None

    @patch.object(s.requests, "get")
    def test_rotation_and_separation(self, get):
        response = get.return_value.__enter__.return_value
        response.status_code = 200
        response.raw.read.side_effect = [json.dumps({"token": sample(exp)}).encode() for exp in (4600, 8000)]
        with patch.object(s.time, "time", return_value=1000):
            self.assertEqual(s.developer_token(), sample(4600))
            self.assertEqual(s.developer_token(), sample(4600))
        get.assert_called_once_with("https://issuer.example/apple-token", timeout=(5,8), allow_redirects=False, stream=True)
        with patch.object(s.time, "time", return_value=4500), patch.object(s,"request") as call:
            s.page(s.AM, "/me/library/playlists", {}, {"user":"test-user","developer":"old"})
            self.assertEqual(call.call_args.kwargs["headers"], {"Authorization":"Bearer "+sample(8000), "Music-User-Token":"test-user"})
        self.assertEqual(get.call_count, 2)
        self.assertNotIn("test-user", str(get.call_args_list))

    @patch.object(s.requests, "get")
    def test_invalid_issuer(self, get):
        for url in ("http://issuer.example/","https://user@issuer.example/","https://issuer.example/?token=value"):
            with patch.dict(s.os.environ, NKSHAWA_APPLE_TOKEN_URL=url), self.assertRaises(s.Problem):
                s.developer_token()
        get.assert_not_called()

    @patch.object(s.requests, "get")
    def test_rejects_redirect_expired_or_malformed(self, get):
        response = get.return_value.__enter__.return_value
        for code,raw in ((302,b""),(200,b"{}"),(200,b"x"*16385),(200,json.dumps({"token":sample(100)}).encode())):
            response.status_code=code
            response.raw.read.return_value=raw
            with self.assertRaises(s.Problem):
                s.developer_token()

    def test_login_completion_even_when_busy(self):
        with patch.object(s,"accounts"), patch.object(s,"show"), patch.object(s,"emit") as emit, patch.object(s.threading,"Thread") as thread:
            s.BUSY.add(s.AM)
            try:
                s.handle(dict(service=s.AM,cmd="hub-login",key="",id=1))
                thread.call_args.kwargs["target"]()
                emit.assert_called_with(login_finished=s.AM)
            finally:
                s.BUSY.discard(s.AM)
