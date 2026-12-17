import json
import os
import struct
import subprocess
import sys
import tempfile
import unittest
from datetime import datetime
from pathlib import Path

from install_websites import extension_id
from website_host import HOST, record
from widgets.screen_time import summary

ROOT = Path(__file__).resolve().parents[1]


class WebsiteTest(unittest.TestCase):
    def setUp(self):
        temp = tempfile.TemporaryDirectory()
        self.addCleanup(temp.cleanup)
        self.base = Path(temp.name)
        self.folder = self.base / "screentime-py" / "websites"
        self.now = datetime(2026, 12, 17, 0, 0, 5)
        self.end = int(self.now.timestamp() * 1000)

    def test_cross_midnight_and_app_totals(self):
        record(self.folder, dict(domain="example.org", ms=12000, end=self.end), self.end)
        record(self.folder, dict(domain="docs.example.org", ms=1000, end=self.end+1000), self.end+1000)
        data = summary(self.base, datetime(2026, 12, 17, 0, 1))
        self.assertEqual(data["weekly"], 0)
        self.assertEqual(data["details"][5]["web"], 7)
        self.assertEqual(data["details"][6]["web"], 6)
        self.assertEqual(data["details"][7]["web"], 13)
        self.assertEqual(data["details"][7]["sites"][0]["seconds"], 12)
        self.assertEqual(json.loads((self.folder / "2026-12-16.json").read_text()),
                         {"example.org": 7000})

    def test_youtube_and_music_are_separate_display_apps(self):
        self.folder.mkdir(parents=True)
        original = {"www.youtube.com": 6000, "m.youtube.com": 3000,
                    "music.youtube.com": 8000, "youtu.be": 500,
                    "notyoutube.com": 100, "youtube.com.example.org": 25}
        path = self.folder / "2026-12-17.json"
        path.write_text(json.dumps(original))
        data = summary(self.base, self.now)
        for period in data["details"][6:]:
            video, music, other, spoof = period["sites"]
            self.assertEqual((video["name"], video["seconds"]), ("YouTube", 9.5))
            self.assertIn("youtu.be", video["domains"])
            self.assertEqual((music["name"], music["id"]), ("YT Music", "music.youtube.com"))
            self.assertEqual(music["seconds"], 8)
            self.assertEqual(other["id"], "notyoutube.com")
            self.assertNotEqual(other["name"], "YouTube")
            self.assertEqual(spoof["id"], "youtube.com.example.org")
            self.assertNotEqual(spoof["name"], "YouTube")
            self.assertAlmostEqual(sum(r["seconds"] for r in period["sites"]), period["web"])
        self.assertEqual(json.loads(path.read_text()), original)

    def test_reject_urls_titles_and_long_gaps(self):
        for domain in ["", "../key", "foo.com?q=abc", "John Doe",
                       "https://example.com", "user@example.com", "<img>", "a..b"]:
            with self.assertRaises(ValueError):
                record(self.folder, dict(domain=domain, ms=1000, end=self.end), self.end)
        for ms in [True, -1, 0, 65001]:
            with self.assertRaises(ValueError):
                record(self.folder, dict(domain="foo.net", ms=ms, end=self.end), self.end)
        self.assertFalse(self.folder.exists())

    def test_installed_helper_wire_protocol(self):
        env = dict(os.environ, XDG_CONFIG_HOME=str(self.base), XDG_STATE_HOME=str(self.base))
        subprocess.run([sys.executable, str(ROOT / "install_websites.py")], env=env,
                       capture_output=True, check=True)
        path = self.base / "google-chrome" / "NativeMessagingHosts" / f"{HOST}.json"
        manifest = json.loads(path.read_text())
        package = json.loads((ROOT / "extension/manifest.json").read_text())
        self.assertEqual(manifest["allowed_origins"],
                         [f"chrome-extension://{extension_id(package)}/"])
        self.assertEqual(package["incognito"], "not_allowed")
        for msg, ok in [({"ping": True}, True), ({"domain": "bad/path"}, False)]:
            payload = json.dumps(msg).encode()
            result = subprocess.run([manifest["path"]], env=env, check=True,
                                    input=struct.pack("=I", len(payload))+payload, capture_output=True)
            self.assertEqual(struct.unpack("=I", result.stdout[:4])[0], len(result.stdout)-4)
            self.assertEqual(json.loads(result.stdout[4:]), {"ok": ok})
        self.assertTrue((self.folder / ".connected").exists())
        subprocess.run([sys.executable, str(ROOT / "install_websites.py"), "--uninstall"], env=env,
                       capture_output=True, check=True)
        self.assertFalse(path.exists())
        self.assertFalse(Path(manifest["path"]).exists())
        self.assertTrue((self.folder / ".connected").exists())


if __name__ == "__main__":
    unittest.main()
