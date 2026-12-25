"""Offline unittest suite for services.plan_sync(lists, links)."""
from pathlib import Path
import importlib.util
import unittest

spec = importlib.util.spec_from_file_location("services", Path(__file__).resolve().parents[1] / "services.py")
s = importlib.util.module_from_spec(spec)
spec.loader.exec_module(s)


class PlanSyncTests(unittest.TestCase):
    def test_preserves_lists_order_and_handles_renamed_playlists(self):
        lists = [
            {"key": "pl-b", "name": "Renamed B"},
            {"key": "pl-a", "name": "Original A"},
            {"key": "pl-c", "name": "Renamed C (2026)"},
        ]
        links = {
            "pl-a": {"label": "Original A", "fingerprint": "fp-a"},
            "pl-c": {"label": "Old Name C", "fingerprint": "fp-c"},
            "pl-b": {"label": "Old Name B", "fingerprint": "fp-b"},
        }
        self.assertEqual(s.plan_sync(lists, links), ["pl-b", "pl-a", "pl-c"])

    def test_skips_missing_from_links_and_removed_from_lists(self):
        lists = [
            {"key": "pl-new", "name": "Not Linked Yet"},
            {"key": "pl-keep", "name": "Synced"},
        ]
        links = {
            "pl-deleted": {"label": "Deleted Remotely", "fingerprint": "fp-del"},
            "pl-keep": {"label": "Synced", "fingerprint": "fp-keep"},
        }
        self.assertEqual(s.plan_sync(lists, links), ["pl-keep"])

    def test_skips_incomplete_links_and_empty_keys(self):
        lists = [
            {"key": "", "name": "Empty Key"},
            {"name": "Missing Key"},
            {"key": "no-label", "name": "A"},
            {"key": "blank-label", "name": "B"},
            {"key": "no-fp", "name": "C"},
            {"key": "blank-fp", "name": "D"},
            {"key": "none-link", "name": "E"},
            {"key": "valid", "name": "Valid"},
        ]
        links = {
            "": {"label": "Empty", "fingerprint": "fp-0"},
            "no-label": {"fingerprint": "fp-1"},
            "blank-label": {"label": "   ", "fingerprint": "fp-2"},
            "no-fp": {"label": "Has Label"},
            "blank-fp": {"label": "Has Label", "fingerprint": ""},
            "none-link": None,
            "valid": {"label": "Valid", "fingerprint": "fp-ok"},
        }
        self.assertEqual(s.plan_sync(lists, links), ["valid"])

    def test_deduplicates_preserving_first_occurrence(self):
        lists = [
            {"key": "pl-1", "name": "First"},
            {"key": "pl-2", "name": "Second"},
            {"key": "pl-1", "name": "First Duplicate"},
            {"key": "pl-3", "name": "Third"},
            {"key": "pl-2", "name": "Second Duplicate"},
        ]
        links = {
            "pl-1": {"label": "One", "fingerprint": "fp-1"},
            "pl-2": {"label": "Two", "fingerprint": "fp-2"},
            "pl-3": {"label": "Three", "fingerprint": "fp-3"},
        }
        self.assertEqual(s.plan_sync(lists, links), ["pl-1", "pl-2", "pl-3"])

    def test_empty_inputs(self):
        self.assertEqual(s.plan_sync([], {}), [])
        self.assertEqual(s.plan_sync([{"key": "pl-1", "name": "A"}], {}), [])
        self.assertEqual(s.plan_sync([], {"pl-1": {"label": "A", "fingerprint": "fp"}}), [])


if __name__ == "__main__":
    unittest.main()
