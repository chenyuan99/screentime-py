"""Differential tests and timing. Never reads or changes the user's activity."""
import argparse
import inspect
import json
import os
from pathlib import Path
import statistics
import subprocess
import sys
import tempfile
import time
from datetime import datetime, timedelta

HERE = Path(__file__).resolve().parent
ROOT = HERE.parent
sys.path.insert(0, str(ROOT))
from widgets.screen_time import summary

APP = "omarchy/screen-time"
WEB = "screentime-py/websites"


def write(root, name, data):
    target = root / name
    target.parent.mkdir(exist_ok=True, parents=True)
    target.write_text(json.dumps(data))


def fixture(root, now, count=240):
    apps = ["google-chrome", "blender", "google-chrome", "code", "org.gnome.Calendar",
            "chrome-chatgpt.com__-Default", "google-chrome", "firefox", "terminal", "chrome.exe"]
    hosts = ["www.youtube.com", "music.youtube.com", "chatgpt.com", "youtu.be", "github.com",
             "docs.github.com", "mail.google.com", "open.spotify.com", "www.github.com", "news.ycombinator.com"]
    for i in range(7):
        d = now.date() - timedelta(days=i)
        start = int(datetime.combine(d, datetime.min.time()).timestamp()) * 1000
        rows = []
        for j in range(count):
            t = start + (j * 72_000_000 // count)
            length = (25 + (j * 19 + i * 11) % 92) * 72000 // count
            rows.append([apps[j % len(apps)], t, t + length])
        write(root, f"{APP}/{d}.json", {"date": str(d), "spans": rows})
        write(root, f"{WEB}/{d}.json", {h: (5000000 if i % 2 else 1750000) // (j+1)
                                        for j, h in enumerate(hosts)})
    write(root, "screentime-py/before-tracking.json",
          {"day": str(now.date()-timedelta(days=6)), "hours": [60] + [0] * 23})


def projection(report):
    def ms(value):
        return round(1000*value)
    days = []
    for d, day in zip(report["details"], report["week"] + [{"day": "7 days"}]):
        rows = [dict(id=r["id"], name=r["name"], ms=ms(r["seconds"]), site="domains" in r,
                     domains=sorted(r.get("domains", []))) for r in d["activity"]]
        days.append(dict(title=d["title"], day=day["day"], total=ms(d["total"]),
                         earlier=ms(d["total"]-d["focused"]), activity=rows))
    return dict(hours=list(map(ms, report["hours"])), days=days, hour=report["hour"])


def check(expected, actual):
    for report in (expected, actual):
        for day in report["days"]:
            rows = day["activity"]
            assert sum(r["ms"] for r in rows) + day["earlier"] == day["total"]
            assert rows == sorted(rows, key=lambda r: -r["ms"])
            rows.sort(key=lambda r: (r["site"], r["id"]))  # tied rows may differ
    assert expected == actual, "Report mismatch, aborting benchmark"


def measure(binary, root, now, n, check_only):
    stamp = str(int(now.timestamp()*1000))
    env = dict(os.environ, XDG_STATE_HOME=str(root), LC_ALL="C", PYTHONUTF8="1")
    # Import only the widget dependencies in a fresh interpreter, not this harness.
    emit = ("import json, os, sys\nfrom datetime import datetime\nfrom pathlib import Path\n"
            "from widgets.screen_time import summary\n" + inspect.getsource(projection) +
            "\ndata = summary(Path(os.environ['XDG_STATE_HOME']), datetime.fromtimestamp(int(sys.argv[1])/1000))\n"
            "print(json.dumps(projection(data), separators=(',', ':'), ensure_ascii=False))")
    commands = {"Python": [sys.executable, "-c", emit, stamp],
                "Rust": [str(binary), "--report", stamp]}

    def run(lang):
        return subprocess.check_output(commands[lang], env=env, cwd=ROOT)

    check(json.loads(run("Python")), json.loads(run("Rust")))
    if check_only:
        return
    times = {k: [] for k in commands}
    for i in range(n):
        for lang in (list(commands) if i%2 == 0 else list(reversed(commands))):
            start = time.perf_counter_ns()
            run(lang)
            times[lang].append(time.perf_counter_ns()-start)
    stats("Process + report + JSON", times)

    def warm(lang):
        if lang == "Rust":
            return list(map(int, subprocess.check_output(
                [binary, "--bench", stamp, str(n)], env=env).splitlines()))
        summary(root, now)
        readings = []
        for _ in range(n):
            start = time.perf_counter_ns()
            summary(root, now)
            readings.append(time.perf_counter_ns()-start)
        return readings

    stats("In-process report", {lang: warm(lang) for lang in commands})


def stats(label, times):
    print(label)
    for name, values in times.items():
        median = statistics.median(values)/1e6
        p95 = statistics.quantiles(values, n=100, method="inclusive")[94]/1e6
        print(f"  {name:8s} median {median:8.3f} ms   p95 {p95:8.3f} ms")


def parity(binary):
    for iso in ["2026-03-08T04:00", "2026-11-01T04:00", "2026-12-17T12:17"]:
        now = datetime.fromisoformat(iso)
        with tempfile.TemporaryDirectory() as temp:
            root = Path(temp)
            measure(binary, root, now, 0, True)
            d = now.date()
            t = int(datetime.combine(d, datetime.min.time()).timestamp())*1000
            prev = d-timedelta(days=1)
            write(root, f"{APP}/{prev}.json", {"date": str(prev), "spans": [["editor",t-5000,t+5000]]})
            write(root, f"{APP}/{d}.json", {"date": str(d), "spans": [
                ["editor", t, t+100], ["google-chrome", t+5000, t+5007],
                ["Chrome.exe", t+5100, t+2_000_000], ["ignored", t-2, t-5],
                ["editor", t+2_000_000, t+86_400_000]]})
            write(root, f"{WEB}/{d}.json", {"a.test": 5523435, "b.test": 3200000, "c.test": 2111111})
            measure(binary, root, now, 0, True)
    print("Empty, midnight, overlap, clock changes, clipping and Chrome allocation checks passed")


if __name__ == "__main__":
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("--binary", type=Path, default=HERE / "target/release/screen-time")
    parser.add_argument("--iterations", type=int, default=31)
    parser.add_argument("--check", action="store_true")
    args = parser.parse_args()
    if args.iterations < 3:
        parser.error("Use at least three iterations")
    binary = args.binary.resolve()
    parity(binary)
    for count in (240, 2400):
        with tempfile.TemporaryDirectory() as tmp:
            now = datetime(2026, 12, 17, 18, 30)
            fixture(Path(tmp), now, count)
            print(f"Seven days, {count*7:,} input spans, {args.iterations} samples" if not args.check
                  else f"Checking {count*7:,} spans")
            measure(binary, Path(tmp), now, args.iterations, args.check)
