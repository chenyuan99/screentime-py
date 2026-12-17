"""Read local community.screen-time spans for the QuickShell desktop cards."""

import json
import os
import re
import shutil
from collections import Counter
from datetime import datetime, time, timedelta
from pathlib import Path

if __package__:
    from .site_identity import chrome_icons, display_name, installed_apps
else:
    from site_identity import chrome_icons, display_name, installed_apps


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


def midnight(day):
    # Convert each local midnight separately for 23- and 25-hour days.
    return int(datetime.combine(day, time.min).timestamp()) * 1000


def label(app):
    name = app.removesuffix(".desktop")
    if name.startswith(("org.", "com.", "io.", "net.")):
        name = name.split(".")[-1] or name
    name = " ".join(name.split()) or app
    return (name[:1].upper() + name[1:])[:80]


def ranked(counts):
    return [{"id": key, "name": label(key), "seconds": ms / 1000}
            for key, ms in counts.most_common()]


# Group alternate addresses for the same app only in the display layer.
SITE_APPS = {
    "youtube.com": ("YouTube", ("www.youtube.com", "m.youtube.com", "youtu.be",
                                "www.youtu.be", "youtube-nocookie.com", "www.youtube-nocookie.com")),
    "music.youtube.com": ("YT Music", ()),
}


SITE_ALIASES = {alias: host for host, (_, aliases) in SITE_APPS.items() for alias in aliases}
CHROME_IDS = {"google-chrome", "google-chrome-stable", "com.google.chrome", "chrome"}
WEB_APP = re.compile(r"chrome-([a-z0-9.-]+)__.*-(?:default|profile[ _]\d+)")


def site_key(host):
    if host in SITE_ALIASES:
        return SITE_ALIASES[host]
    return host.removeprefix("www.") if host.count(".") >= 2 else host


def ranked_sites(counts, installed=None):
    groups = {}
    for host in counts:
        groups.setdefault(site_key(host), []).append(host)
    rows = []
    for key, domains in groups.items():
        ms = sum(counts[d] for d in domains)
        name = SITE_APPS[key][0] if key in SITE_APPS else display_name(key, installed or {})
        rows.append({"id": key, "name": name, "domains": domains, "seconds": ms / 1000})
    return sorted(rows, key=lambda row: row["seconds"], reverse=True)


def allocate_day(apps, sites):
    """Replace Chrome time with site rows, preserving the desktop total in ms."""
    remaining = Counter()
    for host, ms in sites.items():
        remaining[site_key(host)] += ms
    native, assigned = Counter(), Counter()
    chrome = 0
    for app, ms in apps.items():
        key = app.lower().removesuffix(".desktop")
        if key in CHROME_IDS:
            chrome += ms
            continue
        # Chrome --app windows can be timed by both trackers. Count the
        # desktop span once and only offset the corresponding site's timer.
        match = WEB_APP.fullmatch(key)
        if match and (host := site_key(match[1])) in remaining:
            assigned[host] += ms
            remaining[host] = max(0, remaining[host] - ms)
        else:
            native[app] += ms

    requested = sum(remaining.values())
    if requested <= chrome:
        assigned.update(remaining)
        if chrome > requested:
            native["google-chrome"] = chrome - requested
    elif chrome:
        # Only daily domain totals are available. Scale to the browser
        # budget, distributing leftover milliseconds by largest remainder.
        fractions = {}
        spare = chrome
        for host, ms in remaining.items():
            share, fractions[host] = divmod(ms * chrome, requested)
            assigned[host] += share
            spare -= share
        for host in sorted(fractions, key=fractions.get, reverse=True)[:spare]:
            assigned[host] += 1
    return native, +assigned


def stayfocusd(config):
    # Detect the installed extension package only. Never read browsing data.
    directory = config / "google-chrome" / "Default" / "Extensions" / "laankejkbhbdhmipfmgcngdelahlfoji"
    return bool(shutil.which("google-chrome-stable") and any(directory.glob("*/options.html")))


def summary(state, now, installed=None):
    directory = state / "omarchy" / "screen-time"
    days = [now.date() - timedelta(days=i) for i in range(6, -1, -1)]
    hours = [0] * 24
    week = [0] * 7
    app_days, web_days = [], []
    websites = state / "screentime-py" / "websites"
    now_ms = int(now.timestamp() * 1000)
    # The tracker can finish the midnight span in the previous date's file.
    carry = list(spans(directory, days[0] - timedelta(days=1)))
    for index, day in enumerate(days):
        apps = Counter()
        app_days.append(apps)
        totals = read_json(websites / f"{day}.json")
        web_days.append(Counter({key: value for key, value in totals.items()
                                 if 0 < len(key) <= 253 and type(value) is int and value > 0}))
        lo = midnight(day)
        hi = min(midnight(day + timedelta(days=1)), now_ms)
        cursor = lo
        rows = list(spans(directory, day))
        for start, end, app in sorted(carry + rows):
            start, end = max(cursor, start), min(hi, end)
            if start >= end:
                continue
            cursor = end  # overlapping records must not count twice
            week[index] += end - start
            apps[app] += end - start
            if index != 6:
                continue
            while start < end:
                local = datetime.fromtimestamp(start / 1000)
                elapsed = (local.minute * 60 + local.second) * 1000 + start % 1000
                stop = min(start + 3600000 - elapsed, end)
                hours[local.hour] += stop - start
                start = stop
        carry = rows

    # Optional one-time snapshot taken strictly before enabling the tracker.
    old = read_json(state / "screentime-py" / "before-tracking.json")
    values = old.get("hours")
    if (isinstance(values, list) and len(values) == 24
            and all(type(v) is int and 0 <= v <= 7200 for v in values)):
        for index, day in enumerate(days):
            if old.get("day") == str(day):
                week[index] += sum(values) * 1000
                if index == 6:
                    hours = [v + s * 1000 for v, s in zip(hours, values)]

    def breakdown(apps, sites, native, assigned, total, title):
        site_rows = ranked_sites(sites, installed)
        activity = [dict(row, kind="app") for row in ranked(native)]
        for row in activity:
            if row["id"] == "google-chrome":
                row["name"] = "Chrome · Other" if assigned else "Google Chrome"
        activity.extend(dict(row, kind="site", seconds=assigned[row["id"]] / 1000)
                        for row in site_rows if assigned[row["id"]])
        activity.sort(key=lambda row: row["seconds"], reverse=True)
        return {"title": title, "apps": ranked(apps), "sites": site_rows, "activity": activity,
                "total": total / 1000, "focused": sum(apps.values()) / 1000,
                "web": sum(sites.values()) / 1000}

    # Reconcile first so yesterday's excess cannot take time from today.
    daily = [allocate_day(a, s) for a, s in zip(app_days, web_days)]
    details = [breakdown(a, s, native, assigned, t, d.strftime("%a, %b %-d"))
               for a, s, (native, assigned), t, d in zip(app_days, web_days, daily, week, days)]
    native_days, site_days = zip(*daily)
    details.append(breakdown(sum(app_days, Counter()), sum(web_days, Counter()),
                             sum(native_days, Counter()), sum(site_days, Counter()),
                             sum(week), "Last 7 days"))
    return {
        "details": details,
        "topActivity": details[6]["activity"][:3],
        "connected": (websites / ".connected").is_file(),
        "hour": now.hour,
        "hours": [v / 1000 for v in hours],
        "week": [{"day": day.strftime("%a"), "seconds": ms / 1000}
                 for day, ms in zip(days, week)],
        "today": week[-1] / 1000,
        "weekly": sum(week) / 1000,
        "focused": sum(apps.values()) / 1000,
        "apps": [{"name": label(app), "seconds": ms / 1000}
                 for app, ms in apps.most_common(3)],
        "available": (directory / f"{now.date()}.json").is_file(),
    }


if __name__ == "__main__":
    state = Path(os.getenv("XDG_STATE_HOME") or Path.home() / ".local/state")
    try:
        config = Path(os.getenv("XDG_CONFIG_HOME") or Path.home() / ".config")
        data = Path(os.getenv("XDG_DATA_HOME") or Path.home() / ".local/share")
        installed = installed_apps([Path("/usr/share/omarchy/applications"), data / "applications"])
        report = summary(state, datetime.now(), installed)
        groups = {row["id"]: row["domains"] for row in report["details"][7]["sites"]
                  if row["id"] not in SITE_APPS}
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
