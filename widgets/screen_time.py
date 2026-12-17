"""Read local community.screen-time spans for the QuickShell desktop cards."""

import json
import os
from collections import Counter
from datetime import datetime, time, timedelta
from pathlib import Path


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


def summary(state, now):
    directory = state / "omarchy" / "screen-time"
    days = [now.date() - timedelta(days=i) for i in range(6, -1, -1)]
    hours = [0] * 24
    week = [0] * 7
    apps = Counter()
    now_ms = int(now.timestamp() * 1000)
    # The tracker can finish the midnight span in the previous date's file.
    carry = list(spans(directory, days[0] - timedelta(days=1)))
    for index, day in enumerate(days):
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
            if index != 6:
                continue
            apps[app] += end - start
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

    return {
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
        print(json.dumps(summary(state, datetime.now())))
    except ValueError:
        print(json.dumps({"error": "Cannot read screen-time history"}))
