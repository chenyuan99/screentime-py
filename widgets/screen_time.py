"""Read local community.screen-time spans for the QuickShell desktop cards."""

import json
import os
import shutil
from datetime import datetime
from pathlib import Path

if __package__:
    from .activity import build_report
    from .site_identity import chrome_icons, installed_apps
else:
    from activity import build_report
    from site_identity import chrome_icons, installed_apps


def read_json(path):
    try:
        with path.open("rb") as source:
            data = source.read(8 * 1024 * 1024 + 1)
        if len(data) <= 8 * 1024 * 1024:
            value = json.loads(data)
            if isinstance(value, dict):
                return value
    except FileNotFoundError:
        return {}
    except (ValueError, OSError, RecursionError):
        pass
    raise ValueError("Unreadable screen-time history")


def spans(directory, day):
    record = read_json(directory / f"{day}.json")
    if not record:
        return
    rows = record.get("spans")
    if record.get("date") != str(day) or not isinstance(rows, list):
        raise ValueError("Invalid screen-time history")
    for row in rows[:20000]:
        if not isinstance(row, list) or len(row) != 3:
            continue
        app, start, end = row
        if (isinstance(app, str) and app.strip() and type(start) is int
                and type(end) is int and 0 < start < end):
            yield start, end, app.strip()[:256]


def stayfocusd(config):
    # Detect the installed extension package only. Never read browsing data.
    directory = config / "google-chrome" / "Default" / "Extensions" / "laankejkbhbdhmipfmgcngdelahlfoji"
    return bool(shutil.which("google-chrome-stable") and any(directory.glob("*/options.html")))


def summary(state, now, installed=None):
    directory = state / "omarchy" / "screen-time"
    root = state / "screentime-py"
    websites = root / "websites"
    report = build_report(
        now,
        lambda day: spans(directory, day),
        lambda day: read_json(websites / f"{day}.json"),
        read_json(root / "before-tracking.json"),
        installed,
    )
    report["connected"] = (websites / ".connected").is_file()
    report["available"] = (directory / f"{now.date()}.json").is_file()
    return report


if __name__ == "__main__":
    state = Path(os.getenv("XDG_STATE_HOME") or Path.home() / ".local/state")
    try:
        config = Path(os.getenv("XDG_CONFIG_HOME") or Path.home() / ".config")
        data = Path(os.getenv("XDG_DATA_HOME") or Path.home() / ".local/share")
        installed = installed_apps([Path("/usr/share/omarchy/applications"), data / "applications"])
        report = summary(state, datetime.now(), installed)
        groups = {row["id"]: row["domains"] for row in report["details"][7]["sites"]}
        report["websiteIcons"] = chrome_icons(config / "google-chrome/Default/Favicons", groups)
        report["webAppIcons"] = {key: installed[key]["icon"] for key in groups
                                 if key in installed and installed[key]["icon"]}
        report["stayfocusd"] = stayfocusd(config)
        # Prefer the standard red play mark over a recolored theme icon.
        for size in ("256x256", "48x48"):
            icon = Path("/usr/share/icons/hicolor") / size / "apps/youtube.png"
            if icon.is_file():
                report["youtubeIcon"] = icon.as_uri()
                break
        print(json.dumps(report))
    except ValueError:
        print(json.dumps({"error": "Cannot read screen-time history"}))
