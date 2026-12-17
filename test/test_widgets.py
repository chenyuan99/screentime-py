import json
import os
import tempfile
import time
import unittest
from datetime import datetime
from pathlib import Path
from unittest.mock import patch

from widgets.screen_time import summary


class ScreenTimeTest(unittest.TestCase):
    def setUp(self):
        directory = tempfile.TemporaryDirectory()
        self.addCleanup(directory.cleanup)
        self.state = Path(directory.name)
        self.data = self.state / "omarchy" / "screen-time"
        self.data.mkdir(parents=True)
        self.now = datetime(2026, 1, 7, 13, 0)

    def write(self, day, *rows):
        (self.data / f"{day}.json").write_text(json.dumps({
            "date": day, "spans": rows,
        }))

    @staticmethod
    def ms(value):
        return int(datetime.fromisoformat(value).timestamp() * 1000)

    def test_missing_tracker(self):
        report = summary(self.state, self.now)
        self.assertFalse(report["available"])
        self.assertEqual(report["apps"], [])
        self.assertEqual(report["hours"], [0] * 24)
        self.assertEqual(len(report["week"]), 7)

    def test_midnight_and_hour_boundary(self):
        start = self.ms("2026-01-06 23:55")
        self.write("2026-01-06", ["editor", start, start + 4200000])
        report = summary(self.state, self.now)
        self.assertEqual(report["hours"][:2], [3600, 300])
        self.assertEqual(report["today"], 3900)
        self.assertEqual(report["weekly"], 4200)
        self.assertEqual(report["apps"], [{"name": "Editor", "seconds": 3900}])

    def test_overlap_future_and_corrupt_rows(self):
        n = self.ms("2026-01-07 13:00")
        self.write("2026-01-07", ["z", n-500, n+600], ["a", n-1000, n-300],
                   ["a", n-1000, n-300], [None, 1, n], [], ["x", "1", 3])
        result = summary(self.state, self.now)
        self.assertEqual(result["today"], 1)
        self.assertEqual(result["apps"][0], {"name": "A", "seconds": .7})
        self.assertEqual(sum(result["hours"]), result["today"])

    def test_old_minutes_are_never_assigned_to_apps(self):
        directory = self.state / "screentime-py"
        directory.mkdir()
        (directory / "before-tracking.json").write_text(json.dumps({
            "day": "2026-01-07", "hours": [600] + [0]*23,
        }))
        report = summary(self.state, self.now)
        self.assertEqual(report["today"], 600)
        self.assertEqual(report["focused"], 0)
        self.assertEqual(report["apps"], [])
        self.assertEqual(summary(self.state, datetime(2026, 1, 14))["weekly"], 0)

    def test_top_three_and_plain_text(self):
        n = self.ms("2026-01-07 13:00")
        self.write("2026-01-07", ['<img src="x">', n-12000, n-7000],
                   ["com.example.Editor.desktop", n-7000, n-3000],
                   ["y", n-3000, n-1000], ["z", n-1000, n])
        report = summary(self.state, self.now)
        self.assertEqual([r["name"] for r in report["apps"]],
                         ['<img src="x">', "Editor", "Y"])
        self.assertEqual(report["focused"], 12)
        self.assertEqual(len(report["details"][6]["apps"]), 4)
        self.assertEqual(report["details"][7]["apps"][-1]["id"], "z")
        self.assertEqual(report["details"][6]["apps"][0]["name"], '<img src="x">')
        qml = (Path(__file__).parents[1] / "widgets/ScreenTime.qml").read_text()
        self.assertIn("textFormat: Text.PlainText", qml)
        self.assertIn("text: entry.modelData.name", qml)

    def test_invalid_json_is_reported(self):
        (self.data / "2026-01-07.json").write_text("{")
        with self.assertRaises(ValueError):
            summary(self.state, self.now)

    @unittest.skipUnless(hasattr(time, "tzset"), "requires POSIX time zones")
    def test_daylight_saving(self):
        try:
            with patch.dict(os.environ, TZ="America/New_York"):
                time.tzset()
                for day, seconds in [("2026-03-08", 7200), ("2026-11-01", 14400)]:
                    start = self.ms(day + " 00:00")
                    stop = self.ms(day + " 03:00")
                    self.write(day, ["editor", start, stop])
                    report = summary(self.state, datetime.fromisoformat(day + " 04:00"))
                    self.assertEqual(report["today"], seconds)
                    self.assertEqual(sum(report["hours"]), seconds)
        finally:
            time.tzset()


if __name__ == "__main__":
    unittest.main()
