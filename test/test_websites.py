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


if __name__ == "__main__":
    unittest.main()
