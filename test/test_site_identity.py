import base64
import sqlite3
import tempfile
import unittest
from collections import Counter
from pathlib import Path

from widgets.activity import ranked_sites
from widgets.site_identity import chrome_icons, display_name, installed_apps


class SiteIdentityTest(unittest.TestCase):
    def test_brands_and_fallback(self):
        for host, expected in [
            ("www.github.com", "GitHub"), ("mail.google.com", "Gmail"),
            ("calendar.google.com", "Google Calendar"), ("bitwarden.com", "Bitwarden"),
            ("soundcloud.com", "SoundCloud"), ("my-new-app.co.uk", "My New App"),
            ("docs.example.com", "Example · Docs"), ("127.0.0.1", "127.0.0.1"),
            ("localhost", "localhost"), ("xn--bcher-kva.org", "xn--bcher-kva.org"),
        ]:
            with self.subTest(host=host):
                self.assertEqual(display_name(host, {}), expected)

    def test_grouping_preserves_domains_and_totals(self):
        counts = Counter({"www.github.com": 2200, "github.com": 1300,
                          "docs.github.com": 3200, "github.com.example.org": 700})
        rows = ranked_sites(counts)
        self.assertEqual(rows[0]["name"], "GitHub")
        self.assertEqual(set(rows[0]["domains"]), {"github.com", "www.github.com"})
        self.assertEqual(rows[0]["seconds"], 3.5)
        self.assertEqual(rows[1]["name"], "GitHub Docs")
        self.assertNotEqual(rows[2]["name"], "GitHub")
        self.assertAlmostEqual(sum(r["seconds"] for r in rows), 7.4)

    def test_installed_app_labels(self):
        with tempfile.TemporaryDirectory() as temp:
            folder = Path(temp)
            (folder / "app.desktop").write_text(
                "[Desktop Entry]\nName=MyApp\nExec=omarchy-launch-webapp https://app.example.org/\n"
                "Icon=myapp\n[Desktop Action New]\nName=New\n")
            (folder / "unsafe.desktop").write_text(
                "[Desktop Entry]\nName=Test\nExec=chrome --app=https://test.example.org\n"
                "Icon=https://example.org/pixel.png\n")
            apps = installed_apps([folder])
            self.assertEqual(display_name("app.example.org", apps), "MyApp")
            self.assertEqual(apps["app.example.org"]["icon"], "myapp")
            self.assertEqual(apps["test.example.org"]["icon"], "")

    def test_read_only_icon_lookup(self):
        with tempfile.TemporaryDirectory() as temp:
            dbpath = Path(temp) / "Favicons"
            groups = {"example.org": ["www.example.org"], "bad": ["bad.example.org"]}
            self.assertEqual(chrome_icons(dbpath, groups), {})
            # A transparent pixel, independent of any installed or bundled logo.
            png = base64.b64decode(
                "iVBORw0KGgoAAAANSUhEUgAAAAEAAAABCAQAAAC1HAwCAAAAC0lEQVR42mNk"
                "+A8AAQUBAScY42YAAAAASUVORK5CYII=")
            db = sqlite3.connect(dbpath)
            db.executescript("""
                CREATE TABLE icon_mapping (page_url TEXT, icon_id INTEGER);
                CREATE TABLE favicon_bitmaps
                    (icon_id INTEGER, width INTEGER, height INTEGER, image_data BLOB, last_updated INTEGER);
                INSERT INTO icon_mapping VALUES ('https://www.example.org.fake.com/', 1),
                    ('https://www.example.org2/', 1), ('https://bad.example.org/', 2);
            """)
            db.execute("INSERT INTO favicon_bitmaps VALUES (1,96,96,?,1)", (png,))
            db.execute("INSERT INTO favicon_bitmaps VALUES (2,96,96,?,1)", (b"not png"*15,))
            db.commit()
            self.assertEqual(chrome_icons(dbpath, groups), {})
            db.execute("INSERT INTO icon_mapping VALUES ('https://www.example.org/private?x=1',1)")
            db.commit()
            db.close()
            before = dbpath.read_bytes()
            icons = chrome_icons(dbpath, groups)
            self.assertEqual(icons, {"example.org": "data:image/png;base64," +
                                     base64.b64encode(png).decode()})
            self.assertEqual(dbpath.read_bytes(), before)
            dbpath.write_bytes(b"malformed")
            self.assertEqual(chrome_icons(dbpath, groups), {})


if __name__ == "__main__":
    unittest.main()
