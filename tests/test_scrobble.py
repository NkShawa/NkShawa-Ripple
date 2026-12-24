"""Exercise both scrobbling protocols with synthetic metadata and no live accounts."""
import copy
import hashlib
import json
import os
from pathlib import Path
import runpy
import tempfile
import time
import unittest
from unittest.mock import Mock, patch

import requests

ROOT = Path(__file__).resolve().parents[1]
WORKER = runpy.run_path(str(ROOT / "scrobble.py"))
Scrobbler = WORKER["Scrobbler"]
g = Scrobbler.run.__globals__


class ScrobblingTest(unittest.TestCase):
    def setUp(self):
        self.saved = None
        self.events = []
        self.service = self.worker()
        self.track = dict(artist="Example Artist", title="Тестова пісня", album="Studio",
                          started=int(time.time()), duration=184, id="do not share")
        self.lb_token = "fixture-value-" * 3
        self.account = dict(key="a"*32, secret="b"*32, session="sample-session", name="Test")
        self.submit("status")

    def worker(self):
        def storage(data=None):
            if data is None:
                return copy.deepcopy(self.saved)
            self.saved = copy.deepcopy(data)
        return Scrobbler(storage, lambda **kw: self.events.append(kw))

    def submit(self, action, **params):
        self.service.run(dict(action=action, generation=self.service.version, **params))
        return self.events[-1]

    def test_signed_desktop_flow_has_no_password_or_secrets_in_events(self):
        opened = Mock()
        with patch.object(os, "startfile", opened, create=True), patch.dict(g, request=Mock(side_effect=[
                {"token": "sample-auth-token"}, g["ServiceError"]("approve"),
                {"session": {"key": "sample-session", "name": "Test"}}])):
            self.assertTrue(self.submit("fm-connect", key=self.account["key"],
                                        secret=self.account["secret"])["authorizing"])
            self.assertTrue(opened.call_args.args[0].startswith("https://www.last.fm/api/auth/?"))
            self.assertNotIn(self.account["secret"], opened.call_args.args[0])
            self.assertTrue(self.submit("confirm")["authorizing"])
            self.assertEqual(self.submit("confirm")["fm"], "Test")
            body = g["request"].call_args.kwargs["data"]
            plain = "api_key" + self.account["key"] + "methodauth.getSessiontokensample-auth-token"
            expected = hashlib.md5((plain + self.account["secret"]).encode(), usedforsecurity=False)
            self.assertEqual(body["api_sig"], expected.hexdigest())
        self.assertEqual(self.saved["fm"], self.account)
        for value in ("sample-session", "sample-auth-token", self.account["secret"], self.account["key"]):
            self.assertNotIn(value, json.dumps(self.events))

    def test_now_and_listen_send_only_expected_fields(self):
        self.service.update("fm", self.account)
        with patch.dict(g, request=Mock(side_effect=[{"valid": True, "user_name": "Listen"},
                {}, {"status": "ok"}, {"scrobbles": {"@attr": {"accepted": 1}}}, {"status": "ok"}])):
            self.assertEqual(self.submit("lb-connect", secret=self.lb_token)["lb"], "Listen")
            self.submit("now", track=self.track)
            self.assertFalse(self.saved["queue"])
            self.assertEqual(self.submit("listen", track=self.track)["status"], "Synced")
            calls = g["request"].call_args_list
            self.assertEqual(len(calls), 5)
            self.assertEqual(calls[0].kwargs["headers"]["Authorization"], "Token " + self.lb_token)
            self.assertNotIn(self.lb_token, calls[0].args[1])
            self.assertEqual(calls[1].kwargs["data"]["method"], "track.updateNowPlaying")
            self.assertNotIn("timestamp", calls[1].kwargs["data"])
            self.assertEqual(calls[2].kwargs["json"]["listen_type"], "playing_now")
            self.assertNotIn("listened_at", calls[2].kwargs["json"]["payload"][0])
            body = calls[3].kwargs["data"]
            self.assertEqual(body["method"], "track.scrobble")
            self.assertEqual(body["timestamp[0]"], self.track["started"])
            self.assertEqual(body["track[0]"], self.track["title"])
            final = calls[4].kwargs["json"]
            self.assertEqual(final["listen_type"], "single")
            self.assertEqual(final["payload"][0]["track_metadata"]["artist_name"], "Example Artist")
            self.assertEqual(final["payload"][0]["track_metadata"]["additional_info"]["duration_ms"], 184000)
            self.assertNotIn("do not share", str(calls))
        self.assertNotIn(self.lb_token, str(self.events))

    def test_missing_metadata_short_tracks_and_private_session(self):
        self.service.update("fm", self.account)
        with patch.dict(g, deliver=Mock()):
            for t in (None, {}, self.track | dict(artist=""), self.track | dict(duration=30)):
                self.submit("listen", track=t)
            self.submit("private")
            self.submit("now", track=self.track)
            self.submit("listen", track=self.track)
            self.submit("public")
            self.assertFalse(self.submit("toggle")["enabled"])
            self.submit("listen", track=self.track)
            self.assertFalse(self.saved["queue"])
            g["deliver"].assert_not_called()

    def test_transient_queue_survives_restart_without_resending_success(self):
        self.service.update("fm", self.account)
        self.service.update("lb", dict(name="Example", token=self.lb_token))
        with patch.dict(g, deliver=Mock(side_effect=[requests.Timeout(), None])):
            self.assertEqual(self.submit("listen", track=self.track)["pending"], 1)
        self.assertEqual(self.saved["queue"][0]["to"], "fm")
        self.service = self.worker()
        with patch.dict(g, deliver=Mock()):
            self.assertEqual(self.submit("status")["pending"], 0)
            self.submit("retry")
            g["deliver"].assert_called_once()
            self.assertEqual(g["deliver"].call_args.args[0], "fm")
        self.assertEqual(self.saved["queue"], [])

    def test_disconnect_drops_queue_and_stale_generation(self):
        self.service.update("fm", self.account)
        version = self.service.version
        with patch.dict(g, deliver=Mock(side_effect=requests.Timeout())):
            self.assertEqual(self.submit("listen", track=self.track)["pending"], 1)
            self.submit("listen", track=self.track)
            self.assertEqual(self.submit("fm-off")["pending"], 0)
            self.assertNotIn("fm", self.saved)
            self.service.update("fm", self.account)
            self.service.run(dict(action="listen", generation=version, track=self.track))
            g["deliver"].assert_called_once()

    def test_rejected_scrobble_is_not_retried(self):
        self.service.update("fm", self.account)
        with patch.dict(g, request=Mock(return_value={"scrobbles": {"@attr": {"accepted": "0"}}})):
            result = self.submit("listen", track=self.track)
            self.assertEqual(result["status"], "Service rejected a listen")
            self.assertFalse(result["pending"])
            self.submit("retry")
            g["request"].assert_called_once()

    def test_invalid_token_never_saved(self):
        with patch.dict(g, request=Mock(return_value={"valid": False})):
            self.assertEqual(self.submit("lb-connect", secret=self.lb_token)["lb"], "")
        self.assertIsNone(self.saved)

    @unittest.skipUnless(os.name == "nt", "Windows profile protection")
    def test_dpapi_roundtrip_separate_from_google(self):
        with tempfile.TemporaryDirectory() as tmp, patch.dict(os.environ, LOCALAPPDATA=tmp):
            service = runpy.run_path(str(ROOT / "bridge.py"))
            try:
                service["store"]({"sample": "sentinel"})
                service["store"](self.account, scrobble=True)
                self.assertEqual(service["store"](scrobble=True), self.account)
                self.assertEqual(service["store"](), {"sample": "sentinel"})
                self.assertNotIn(b"sample-session", (service["BASE"] / "listening.bin").read_bytes())
            finally:
                service["db"].close()


if __name__ == "__main__":
    unittest.main()
