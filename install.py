"""Install the native Screen Time card for Omarchy or the optional QuickShell version."""
import argparse
import json
import os
from pathlib import Path
import shutil
import subprocess
import sys
import time

PLUGIN = "community.screen-time"
SOURCE = "https://github.com/devmobasa/omarchy-screen-time"
FILES = ("shell.qml", "ScreenTime.qml", "ScreenTimeDetails.qml", "AppCatalog.js", "DockLookup.qml", "activity.py",
         "screen_time.py", "site_identity.py", "brand-names.json")
MARKER = ".screentime-py"


def ensure_tracker():
    def status():
        plugins = json.loads(subprocess.check_output(["omarchy", "plugin", "list", "--json"]))
        return next((p for p in plugins if p["id"] == PLUGIN), None)

    current = status()
    if current is None:
        subprocess.run(["omarchy", "plugin", "add", SOURCE, "--enable"], check=True)
    elif not current["enabled"]:
        subprocess.run(["omarchy", "plugin", "enable", PLUGIN], check=True)
    else:
        return
    if not (status() or {}).get("enabled"):
        raise SystemExit("Screen Time is still disabled. Check omarchy plugin list and retry.")


def install(target, *, tracker, start):
    source = Path(__file__).resolve().parent / "widgets"
    if target.is_symlink() or (target.exists() and not (target / MARKER).is_file()):
        raise SystemExit(f"Existing directory is unmanaged. Leaving it untouched at {target}")
    if any((target / name).is_symlink() for name in (*FILES, MARKER)):
        raise SystemExit("Refusing to replace a symbolic link.")
    if tracker:
        print("Checking the Omarchy plugin that records local app IDs and focus intervals.", flush=True)
        ensure_tracker()
    target.mkdir(parents=True, exist_ok=True)
    (target / MARKER).touch()
    for name in FILES:
        shutil.copyfile(source / name, target / name)
    print(f"Installed Screen Time in {target}")
    if start:
        subprocess.run(["qs", "-d", "-n", "-p", str(target)], check=True)


def uninstall(target):
    marker = target / MARKER
    if target.is_symlink() or not marker.is_file():
        raise SystemExit(f"No managed installation at {target}")
    for name in FILES:
        (target / name).unlink(missing_ok=True)
    marker.unlink()
    try:
        target.rmdir()
    except OSError:
        print(f"Kept remaining files in {target}")
    print("Removed the widget. The app tracker, Chrome helper and history are separate.")


def native_paths():
    data = Path(os.getenv("XDG_DATA_HOME") or Path.home() / ".local/share")
    return (Path.home() / ".local/bin/screentime-gpui",
            data / "applications/screentime-gpui.desktop",
            data / "icons/hicolor/scalable/apps/screentime-gpui.svg",
            data / "screentime-py/.native-install")


def install_native(*, tracker, start):
    source = Path(__file__).resolve().parent / "native"
    subprocess.run(["bash", str(source / "install.sh")], check=True)
    if tracker:
        ensure_tracker()
    if start:
        binary = native_paths()[0]
        child = subprocess.Popen([str(binary), "--widget"], start_new_session=True,
                                 stdin=subprocess.DEVNULL, stdout=subprocess.DEVNULL)
        time.sleep(0.5)
        if child.poll() not in (None, 0):
            raise SystemExit("Could not launch the native card. Check Wayland and Vulkan support.")


def uninstall_native():
    paths = native_paths()
    if not paths[-1].is_file() or paths[-1].is_symlink():
        raise SystemExit("No managed native installation found.")
    for path in paths:
        path.unlink(missing_ok=True)
    print("Removed the native app and launcher. Tracking and saved history are unchanged.")


def main(argv=None):
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("--quickshell", action="store_true", help="select the Python and QuickShell version")
    parser.add_argument("--widget-only", action="store_true", help="leave the app tracker unchanged")
    parser.add_argument("--no-start", action="store_true", help="install without launching")
    parser.add_argument("--uninstall", action="store_true", help="remove the selected installation only")
    args = parser.parse_args(argv)
    if sys.platform != "linux" or sys.version_info < (3, 10):
        parser.error("The desktop installer requires Linux and Python 3.10 or later.")
    os.umask(0o077)
    config = Path(os.getenv("XDG_CONFIG_HOME") or Path.home() / ".config")
    target = config / "quickshell" / "screentime-py"
    if args.uninstall:
        if args.quickshell:
            uninstall(target)
        else:
            uninstall_native()
        return
    if args.quickshell and not args.no_start and not shutil.which("qs"):
        parser.error("Install QuickShell first.")
    if not args.widget_only and not shutil.which("omarchy"):
        parser.error("Omarchy is required for tracking. Use --widget-only to skip the tracker.")
    if args.quickshell:
        install(target, tracker=not args.widget_only, start=not args.no_start)
    else:
        if not args.no_start and not os.getenv("WAYLAND_DISPLAY"):
            parser.error("Start from a Wayland session or add --no-start.")
        install_native(tracker=not args.widget_only, start=not args.no_start)


if __name__ == "__main__":
    main()
