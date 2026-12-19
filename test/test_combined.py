import json
import tempfile
import unittest
from datetime import datetime
from pathlib import Path

from widgets.activity import allocate_day, build_report, midnight
from widgets.screen_time import summary


class CombinedTest(unittest.TestCase):
    def allocate(self, apps, sites):
        original = apps.copy(), sites.copy()
        native, assigned = allocate_day(apps, sites)
        self.assertEqual((apps, sites), original)
        self.assertEqual(sum(native.values()) + sum(assigned.values()), sum(apps.values()))
        self.assertTrue(all(ms > 0 for ms in [*native.values(), *assigned.values()]))
        return native, assigned

    def test_report_with_in_memory_windows_events(self):
        now = datetime(2026, 12, 7, 12)
        start = midnight(now.date()) + 60000
        rows = [(start, start + 15000, "chrome.exe"),
                (start + 15000, start + 20000, "Editor")]
        report = build_report(
            now, lambda d: rows if d == now.date() else [],
            lambda d: {"example.org": 13000} if d == now.date() else {})
        self.assertEqual(report["weekly"], 20)
        self.assertEqual([r["seconds"] for r in report["topActivity"]], [13, 5, 2])
        self.assertTrue(report["details"][6]["title"].endswith(" 7"))

    def test_obsidian_uses_one_desktop_id(self):
        now = datetime(2026, 1, 7, 12)
        start = midnight(now.date())
        ids = ["md.obsidian.Obsidian", "Md.obsidian.Obsidian.desktop", "obsidian"]
        rows = [(start + i * 1000, start + (i + 1) * 1000, app)
                for i, app in enumerate(ids)]
        report = build_report(now, lambda d: rows if d == now.date() else [], lambda d: {})
        for period in report["details"][-2:]:
            self.assertEqual(period["activity"], [
                {"id": "obsidian", "name": "Obsidian", "kind": "app", "seconds": 3}
            ])
        self.assertEqual(report["apps"], [{"name": "Obsidian", "seconds": 3}])

    def test_partial_chrome_and_aliases(self):
        native, assigned = self.allocate(
            {"Google-Chrome.desktop": 45000, "com.google.Chrome": 15000, "editor": 2000},
            {"www.youtube.com": 20000, "youtu.be": 5000, "music.youtube.com": 15000})
        self.assertEqual(native, {"google-chrome": 20000, "editor": 2000})
        self.assertEqual(assigned, {"youtube.com": 25000, "music.youtube.com": 15000})

    def test_caps_with_exact_ms_and_no_empty_chrome_row(self):
        sites = {"a.test": 5000, "b.test": 3000, "c.test": 2000}
        self.assertEqual(self.allocate({"chrome": 7}, sites),
                         ({}, {"a.test": 4, "b.test": 2, "c.test": 1}))
        self.assertEqual(self.allocate({"google-chrome-stable": 10000}, sites), ({}, sites))

    def test_no_browser_or_no_extension(self):
        apps = {"chromedriver": 10, "chromium": 20, "firefox": 30, "chrome-unrelated": 50}
        self.assertEqual(self.allocate(apps, {"a.test": 70}), (apps, {}))
        self.assertEqual(self.allocate({}, {"a.test": 100}), ({}, {}))
        self.assertEqual(self.allocate({"google-chrome": 90}, {}), ({"google-chrome": 90}, {}))

    def test_web_app_offsets_only_its_own_domain(self):
        apps = {"chrome-www.a.test__-Default": 8000, "chrome-b.test__-Profile_1": 4000,
                "google-chrome": 10000, "chrome-untracked.test__-Default": 5000}
        native, sites = self.allocate(apps, {"a.test": 6000, "b.test": 5000, "c.test": 6000})
        self.assertEqual(native, {"google-chrome": 3000, "chrome-untracked.test__-Default": 5000})
        self.assertEqual(sites, {"a.test": 8000, "b.test": 5000, "c.test": 6000})

    def test_daily_limits_before_weekly_sum_and_snapshot(self):
        with tempfile.TemporaryDirectory() as temp:
            root = Path(temp)
            apps = root / "omarchy/screen-time"
            web = root / "screentime-py/websites"
            apps.mkdir(parents=True)
            web.mkdir(parents=True)
            now = datetime(2026, 12, 17, 12)
            for day, browser_ms, site_ms in [(16, 10000, 60000), (17, 50000, 20000)]:
                date = now.date().replace(day=day)
                start = midnight(date) + 3600000
                end = start + browser_ms
                spans = [["google-chrome", start, end], ["editor", end, end + 5000]]
                (apps / f"{date}.json").write_text(json.dumps(dict(date=str(date), spans=spans)))
                (web / f"{date}.json").write_text(json.dumps({"www.youtube.com": site_ms}))
            (web.parent / "before-tracking.json").write_text(json.dumps(
                dict(day=str(now.date()), hours=[60] + [0] * 23)))
            report = summary(root, now)
            yesterday, today, week = report["details"][-3:]
            self.assertEqual(report["today"], 115)
            self.assertEqual(report["weekly"], 130)
            self.assertEqual(report["topActivity"], today["activity"])
            self.assertEqual([r["name"] for r in today["activity"]],
                             ["Chrome · Other", "YouTube", "Editor"])
            self.assertEqual(week["web"], 80)  # raw counters are unchanged
            self.assertEqual({(r["kind"], r["id"]): r["seconds"] for r in week["activity"]},
                             {("site", "youtube.com"): 30, ("app", "google-chrome"): 30,
                              ("app", "editor"): 10})
            for period in (yesterday, today, week):
                self.assertEqual(sum(r["seconds"] for r in period["activity"]), period["focused"])
