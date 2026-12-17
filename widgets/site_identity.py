"""Resolve website labels and local Chrome icons without making network requests."""
import base64
import ipaddress
import json
import re
import shlex
import sqlite3
import struct
from contextlib import closing
from functools import lru_cache
from pathlib import Path
from urllib.parse import urlsplit


# Services whose brand differs from their hostname, including subproducts.
PRODUCTS = {
    "chatgpt.com": "ChatGPT", "chat.openai.com": "ChatGPT", "openai.com": "OpenAI",
    "platform.openai.com": "OpenAI Platform", "claude.ai": "Claude", "x.com": "X",
    "mail.google.com": "Gmail", "meet.google.com": "Google Meet",
    "docs.google.com": "Google Docs", "drive.google.com": "Google Drive",
    "calendar.google.com": "Google Calendar", "maps.google.com": "Google Maps",
    "gemini.google.com": "Gemini", "photos.google.com": "Google Photos",
    "contacts.google.com": "Google Contacts", "accounts.google.com": "Google Account",
    "translate.google.com": "Google Translate", "news.google.com": "Google News",
    "play.google.com": "Google Play", "keep.google.com": "Google Keep",
    "sheets.google.com": "Google Sheets", "slides.google.com": "Google Slides",
    "notebooklm.google.com": "NotebookLM", "console.cloud.google.com": "Google Cloud",
    "chromewebstore.google.com": "Chrome Web Store", "studio.youtube.com": "YouTube Studio",
    "tv.youtube.com": "YouTube TV", "web.whatsapp.com": "WhatsApp",
    "web.telegram.org": "Telegram", "outlook.live.com": "Outlook",
    "outlook.office.com": "Outlook", "teams.microsoft.com": "Microsoft Teams",
    "office.com": "Microsoft 365", "onedrive.live.com": "OneDrive",
    "news.ycombinator.com": "Hacker News", "open.spotify.com": "Spotify",
    "music.apple.com": "Apple Music", "tv.apple.com": "Apple TV",
    "bsky.app": "Bluesky", "nytimes.com": "The New York Times",
    "wsj.com": "The Wall Street Journal", "bbc.co.uk": "BBC", "bbc.com": "BBC",
    "docs.python.org": "Python Docs", "duckduckgo.com": "DuckDuckGo",
    "app.slack.com": "Slack", "app.zoom.us": "Zoom", "en.wikipedia.org": "Wikipedia",
    "mail.yahoo.com": "Yahoo Mail", "app.asana.com": "Asana",
    "facebook.com": "Facebook", "messenger.com": "Messenger", "google.com": "Google",
    "github.com": "GitHub", "accounts.microsoft.com": "Microsoft Account",
    "mail.proton.me": "Proton Mail", "aws.amazon.com": "AWS", "console.aws.amazon.com": "AWS Console",
    "chat.deepseek.com": "DeepSeek", "gmail.com": "Gmail", "docs.github.com": "GitHub Docs",
}
SPELLING = {
    "linkedin": "LinkedIn", "microsoft": "Microsoft", "amazon": "Amazon",
    "icloud": "iCloud", "yahoo": "Yahoo", "tiktok": "TikTok", "imdb": "IMDb",
    "ebay": "eBay", "deepseek": "DeepSeek", "reddit": "Reddit", "paypal": "PayPal",
    "youtube": "YouTube", "github": "GitHub", "gitlab": "GitLab",
    "instagram": "Instagram", "stackoverflow": "Stack Overflow", "pypi": "PyPI",
    "hbo": "HBO", "cnn": "CNN", "cnbc": "CNBC", "espn": "ESPN", "vt": "VT",
    "omarchy": "Omarchy", "chatgpt": "ChatGPT", "openai": "OpenAI",
}
HOST_RE = re.compile(r"[a-z0-9-]+(?:\.[a-z0-9-]+)*")


@lru_cache(maxsize=1)
def brand_index():
    try:
        return json.loads(Path(__file__).with_name("brand-names.json").read_text(encoding="utf-8"))
    except (OSError, ValueError):
        return {}


def friendly(part):
    key = part.replace("-", "")
    known = SPELLING.get(key) or brand_index().get(key)
    if known:
        return known
    return " ".join(word.capitalize() for word in part.split("-") if word) or part


def display_name(host, installed):
    """Keep distinct products and subdomains distinguishable."""
    key = host.removeprefix("www.")
    name = PRODUCTS.get(key) or installed.get(key, {}).get("name")
    if name:
        return name
    if not HOST_RE.fullmatch(key) or "xn--" in key or "." not in key:
        return host
    try:
        ipaddress.ip_address(key)
        return host
    except ValueError:
        pass
    parts = key.split(".")
    # Common country-code namespaces, e.g. bbc.co.uk and university.edu.au.
    suffix = 2 if (len(parts) >= 3 and len(parts[-1]) == 2
                   and parts[-2] in {"ac", "co", "com", "edu", "gov", "net", "org"}) else 1
    base = friendly(parts[-1-suffix])
    sub = parts[:-1-suffix]
    if not sub:
        return base
    return base + " · " + " / ".join(friendly(p) for p in sub)


def installed_apps(directories):
    """Read local web-app labels. Do not execute desktop entries."""
    apps = {}
    for folder in directories:
        for path in sorted(folder.glob("*.desktop")):
            try:
                if path.stat().st_size > 65536:
                    continue
                values = {}
                for line in path.read_text(encoding="utf-8").splitlines():
                    if line.startswith("[") and line != "[Desktop Entry]":
                        break
                    k, _, value = line.partition("=")
                    if k in ("Name", "Exec", "Icon"):
                        values[k] = value
                cmd = shlex.split(values.get("Exec", ""))
                if not cmd:
                    continue
                url = next((arg[6:] for arg in cmd if arg.startswith("--app=")), "")
                if Path(cmd[0]).name == "omarchy-launch-webapp" and len(cmd) > 1:
                    url = cmd[1]
                parsed = urlsplit(url)
                if parsed.scheme not in ("https", "http") or not parsed.hostname:
                    continue
                name = values.get("Name", "").strip()
                icon = values.get("Icon", "")
                if name and len(name) < 80:
                    apps[parsed.hostname.removeprefix("www.")] = {
                        "name": name, "icon": icon if re.fullmatch(r"[\w.-]{1,100}", icon) else ""}
            except (ValueError, OSError):
                continue
    return apps


def cached_png(db, host):
    # Indexed, exact-origin range. Return bitmap data only, never a page URL.
    if not HOST_RE.fullmatch(host):
        return None
    for scheme in ("https://", "http://"):
        origin = scheme + host
        candidates = db.execute("""
            SELECT b.image_data FROM favicon_bitmaps AS b
            WHERE b.icon_id IN (
                SELECT DISTINCT icon_id FROM icon_mapping
                WHERE page_url >= ? AND page_url < ? LIMIT 32
            ) AND b.width BETWEEN 12 AND 256 AND b.height BETWEEN 12 AND 256
              AND length(b.image_data) BETWEEN 33 AND 65536
            ORDER BY (b.width >= 32) DESC, b.last_updated DESC, abs(b.width - 32)
            LIMIT 4
        """, (origin + "/", origin + "0"))
        for (data,) in candidates:
            if (isinstance(data, bytes) and data.startswith(b"\x89PNG\r\n\x1a\n\0\0\0\rIHDR")
                    and all(1 <= d <= 256 for d in struct.unpack(">II", data[16:24]))):
                return data
    return None


def chrome_icons(database, groups):
    """Fetch only cached icons for hosts in the selected week's usage."""
    if not database.is_file():
        return {}
    icons = {}
    remaining = 3 * 1024 * 1024
    try:
        # Chrome can hold an exclusive lock. A short-lived read-only connection
        # never updates its journal. Discard results if Chrome changed the file.
        stamp = database.stat().st_mtime_ns
        with closing(sqlite3.connect(database.as_uri() + "?mode=ro&immutable=1",
                                     uri=True, timeout=0.05)) as db:
            db.execute("PRAGMA trusted_schema=OFF")
            for key, hosts in groups.items():
                for host in hosts:
                    data = cached_png(db, host)
                    if data:
                        if len(data) <= remaining:
                            icons[key] = "data:image/png;base64," + base64.b64encode(data).decode()
                            remaining -= len(data)
                        break
        if database.stat().st_mtime_ns != stamp:
            return {}
    except (sqlite3.Error, OSError, ValueError):
        return {}
    return icons
