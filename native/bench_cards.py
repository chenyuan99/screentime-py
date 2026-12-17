"""Wayland only. Briefly displays two non-interactive cards with synthetic data."""
import argparse
from datetime import datetime
import os
from pathlib import Path
import re
import shutil
import statistics
import subprocess
import tempfile
import time

from benchmark import fixture, ROOT, HERE

# Run a new tab each frame, without waiting for disk or a user gesture.
# Both use the existing card UI. No instrumentation is installed into user configs.
QT_FRAMES = """
    property int measuredFrames: 0
    FrameAnimation {
        running: card.ready
        onTriggered: {
            if (card.measuredFrames === 0) console.log("DATA_READY")
            card.page = card.measuredFrames % 3
            if (++card.measuredFrames > 101) {
                console.log("FRAMES_DONE")
                Qt.quit()
            }
        }
    }
"""

def setup(tmp):
    fixture(tmp, datetime.now())
    (tmp / '.synthetic').touch()
    config = tmp / "card"
    shutil.copytree(ROOT / "widgets", config, ignore=shutil.ignore_patterns("__pycache__"))
    shell = config / "shell.qml"
    shell.write_text(shell.read_text().replace("right: true", "left: true")
                     .replace("right: 22", "left: 22").replace("WlrLayer.Bottom", "WlrLayer.Overlay")
                     .replace('"screentime-py"', '"screentime-frame-test"'))
    card = config / "ScreenTime.qml"
    card.write_text(card.read_text().replace("    id: card", "    id: card\n"+QT_FRAMES, 1))
    return config


# Measure client buffer attachment, not monitor scan-out. Use protocol timestamps
# for pacing so the benchmark does not count stdout buffering as rendering work.
ATTACH = re.compile(rb"\[(\d+):(\d+):(\d+\.\d+)\].*-> wl_surface[#@](\d+)\.attach\(wl_buffer")
def measure(cmd, tmp):
    env = dict(os.environ, XDG_STATE_HOME=str(tmp), XDG_CONFIG_HOME=str(tmp/"config"),
               XDG_DATA_HOME=str(tmp/"data"), WAYLAND_DEBUG="client")
    log = tmp / "session.log"
    start_ms = (time.time() % 86400) * 1000
    with log.open("wb") as output, subprocess.Popen(cmd, env=env, stdout=output, stderr=output) as proc:
        try:
            time.sleep(1)
            smaps = Path(f"/proc/{proc.pid}/smaps_rollup")
            if not smaps.exists():
                raise RuntimeError("Widget closed before sampling memory")
            pss = int(re.search(r"^Pss:\s+(\d+)", smaps.read_text(), re.M)[1])/1024
            proc.wait(timeout=12)
        finally:
            if proc.poll() is None:
                proc.kill()
    lines = log.read_bytes()
    if proc.returncode or b"FRAMES_DONE" not in lines or b"DATA_READY" not in lines:
        raise RuntimeError("Card could not render the frame sequence")
    sequence = lines.split(b"DATA_READY", 1)[1].split(b"FRAMES_DONE", 1)[0]
    stamps = {}
    for h, m, s, surface in ATTACH.findall(sequence):
        stamps.setdefault(surface, []).append((int(h)*3600+int(m)*60+float(s))*1000)
    frames = max(stamps.values(), key=len, default=[])
    if len(frames)<91:
        raise RuntimeError(f"Expected at least 91 tab frames, saw {len(frames)}. Check Wayland trace format.")
    intervals = [b-a for a,b in zip(frames[10:90],frames[11:91])]
    initial = (frames[0] - start_ms) % 86400000
    if initial > 10000:
        raise RuntimeError("Expected UTC wall-clock timestamps in libwayland trace")
    return pss, intervals, initial


if __name__ == "__main__":
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("--rounds", type=int, default=3)
    args = parser.parse_args()
    with tempfile.TemporaryDirectory() as folder:
        tmp = Path(folder)
        config = setup(tmp)
        commands = {"QuickShell": ["qs", "-n", "-p", str(config), "--no-color"],
                    "GPUI": [HERE/"target/release/screen-time", "--frames"]}
        results = {k: [] for k in commands}
        for n in range(args.rounds):
            for name in (list(commands) if n%2==0 else list(reversed(commands))):
                results[name].append(measure(commands[name], tmp))
        for name, runs in results.items():
            pss = statistics.median(run[0] for run in runs)
            startup = statistics.median(run[2] for run in runs)
            gaps = [ms for _,values,_ in runs for ms in values]
            p95 = statistics.quantiles(gaps, n=100, method="inclusive")[94]
            print(f"{name}: {len(gaps)} frames, median {statistics.median(gaps):.2f} ms, "
                  f"p95 {p95:.2f} ms, {1000/statistics.mean(gaps):.1f} submissions/s, "
                  f"{pss:.1f} MiB PSS, {startup:.1f} ms to first post-ready buffer")
