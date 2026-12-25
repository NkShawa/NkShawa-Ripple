"""Offline unit tests for scripts/linux/linux_mpris.py."""

from __future__ import annotations

import importlib.util
import tempfile
import unittest
from pathlib import Path

ROOT = Path(__file__).resolve().parent.parent
SCRIPT = ROOT / "scripts" / "linux" / "linux_mpris.py"
spec = importlib.util.spec_from_file_location("linux_mpris", SCRIPT)
assert spec and spec.loader
mpris = importlib.util.module_from_spec(spec)
spec.loader.exec_module(mpris)


class LinuxMprisTests(unittest.TestCase):
    def test_build_metadata_with_existing_cover(self) -> None:
        with tempfile.TemporaryDirectory() as tmp:
            cover = Path(tmp) / "cover.png"
            cover.write_bytes(b"png")
            meta = mpris.build_mpris_metadata({
                "epoch": 5,
                "title": "Track",
                "artist": "Band",
                "album": "LP",
                "duration": 123.5,
                "cover_path": str(cover),
            })
            self.assertEqual(meta["mpris:trackid"], "/org/nkshawa/Ripple/track/5")
            self.assertEqual(meta["xesam:title"], "Track")
            self.assertEqual(meta["xesam:artist"], ["Band"])
            self.assertEqual(meta["xesam:album"], "LP")
            self.assertEqual(meta["mpris:length"], 123_500_000)
            self.assertTrue(meta["mpris:artUrl"].startswith("file://"))

    def test_build_metadata_empty_when_epoch_zero(self) -> None:
        self.assertEqual(mpris.build_mpris_metadata({"epoch": 0, "title": "X"}), {})

    def test_compute_seek_target_clamps(self) -> None:
        self.assertAlmostEqual(mpris.compute_seek_target(10.0, 60.0, 5_000_000), 15.0)
        self.assertAlmostEqual(mpris.compute_seek_target(10.0, 60.0, -30_000_000), 0.0)
        self.assertAlmostEqual(mpris.compute_seek_target(55.0, 60.0, 20_000_000), 60.0)

    def test_state_and_method_dispatch(self) -> None:
        st = mpris.DesktopState()
        self.assertEqual(
            st.apply_message({
                "op": "state",
                "epoch": 9,
                "title": "Hello",
                "artist": "World",
                "album": "Single",
                "playing": True,
                "next": True,
                "position": 20.0,
                "duration": 100.0,
                "rate": 1.25,
                "volume": 0.7,
            }),
            "state",
        )
        events = []
        mpris.handle_mpris_method(st, "PlayPause", (), events.append)
        mpris.handle_mpris_method(st, "Seek", (5_000_000,), events.append)
        mpris.handle_mpris_method(
            st, "SetPosition", ("/org/nkshawa/Ripple/track/9", 42_000_000), events.append
        )
        # Wrong trackid should be ignored
        mpris.handle_mpris_method(
            st, "SetPosition", ("/org/nkshawa/Ripple/track/999", 10_000_000), events.append
        )
        mpris.handle_mpris_method(st, "Raise", (), events.append)
        self.assertEqual(events[0], {"op": "media-command", "epoch": 9, "action": "pause"})
        self.assertEqual(events[1], {"op": "media-command", "epoch": 9, "action": "seek", "time": 25.0})
        self.assertEqual(events[2], {"op": "media-command", "epoch": 9, "action": "seek", "time": 42.0})
        self.assertEqual(events[3], {"op": "tray-cmd", "action": "show"})
        self.assertEqual(len(events), 4)

    def test_tray_menu_action_lookup(self) -> None:
        self.assertEqual(mpris.menu_action_for_id(1), "show")
        self.assertEqual(mpris.menu_action_for_id(3), "play")
        self.assertEqual(mpris.menu_action_for_id(7), "quit")
        self.assertIsNone(mpris.menu_action_for_id(99))


if __name__ == "__main__":
    unittest.main()
