"""Exercise ListenBrainz with synthetic metadata and no live accounts."""
import copy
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
        self.account = dict(name="Test", token=self.lb_token)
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

    def test_retired_provider_never_sends(self):
        self.saved = {"enabled":True,"queue":[{"to":"fm","item":self.track}],"fm":{}}
        self.service = self.worker()
        with patch.dict(g,deliver=Mock()):
            self.assertEqual(self.submit("retry")["pending"],0)
            g["deliver"].assert_not_called()

    def test_now_and_listen_send_only_expected_fields(self):
        with patch.dict(g, request=Mock(side_effect=[{"valid": True, "user_name":"Listen"}, {"status":"ok"}, {"status":"ok"}])):
            self.assertEqual(self.submit("lb-connect", secret=self.lb_token)["lb"], "Listen")
            self.submit("now", track=self.track)
            self.assertFalse(self.saved["queue"])
            self.assertEqual(self.submit("listen", track=self.track)["status"], "Synced")
            calls = g["request"].call_args_list
            self.assertEqual(len(calls), 3)
            self.assertEqual(calls[0].kwargs["headers"]["Authorization"], "Token " + self.lb_token)
            self.assertNotIn(self.lb_token, calls[0].args[1])
            self.assertEqual(calls[1].kwargs["json"]["listen_type"],"playing_now")
            self.assertNotIn("listened_at",calls[1].kwargs["json"]["payload"][0])
            final = calls[2].kwargs["json"]
            self.assertEqual(final["listen_type"], "single")
            self.assertEqual(final["payload"][0]["track_metadata"]["artist_name"], "Example Artist")
            self.assertEqual(final["payload"][0]["track_metadata"]["additional_info"]["duration_ms"], 184000)
            self.assertNotIn("do not share", str(calls))
        self.assertNotIn(self.lb_token, str(self.events))

    def test_missing_metadata_short_tracks_and_private_session(self):
        self.service.update("lb", self.account)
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
        self.service.update("lb", self.account)
        with patch.dict(g, deliver=Mock(side_effect=[requests.Timeout(), None])):
            self.assertEqual(self.submit("listen", track=self.track)["pending"], 1)
        self.assertEqual(self.saved["queue"][0]["to"], "lb")
        self.service = self.worker()
        with patch.dict(g, deliver=Mock()):
            self.assertEqual(self.submit("status")["pending"], 0)
            self.submit("retry")
            g["deliver"].assert_called_once()
            self.assertEqual(g["deliver"].call_args.args[0], "lb")
        self.assertEqual(self.saved["queue"], [])

    def test_disconnect_drops_queue_and_stale_generation(self):
        self.service.update("lb", self.account)
        version = self.service.version
        with patch.dict(g, deliver=Mock(side_effect=requests.Timeout())):
            self.assertEqual(self.submit("listen", track=self.track)["pending"], 1)
            self.submit("listen", track=self.track)
            self.assertEqual(self.submit("lb-off")["pending"], 0)
            self.assertNotIn("lb", self.saved)
            self.service.update("lb", self.account)
            self.service.run(dict(action="listen", generation=version, track=self.track))
            g["deliver"].assert_called_once()

    def test_rejected_scrobble_is_not_retried(self):
        self.service.update("lb", self.account)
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

    def test_lastfm_connect_and_scrobble(self):
        key = "a" * 32
        secret = "b" * 32
        responses = [
            {"token": "tok12345678"},
            {"session": {"key": "sess987654", "name": "LastUser"}},
            {"nowplaying": {}},
            {"scrobbles": {"@attr": {"accepted": "1"}}},
        ]
        with patch.dict(g, request=Mock(side_effect=responses), open_url=Mock()):
            res = self.submit("fm-connect", key=key, secret=secret)
            self.assertTrue(res["linking"])
            res = self.submit("confirm")
            self.assertEqual(res["fm"], "LastUser")
            self.assertFalse(res["linking"])
            self.submit("now", track=self.track)
            res = self.submit("listen", track=self.track)
            self.assertEqual(res["status"], "Synced")
            self.assertEqual(res["pending"], 0)
            self.assertEqual(g["request"].call_count, 4)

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
