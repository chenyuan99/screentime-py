"""Register this widget's helper for the current Google Chrome user on Linux."""
import argparse
import base64
import hashlib
import json
import os
import shutil
from pathlib import Path

from website_host import HOST, save


def extension_id(manifest):
    digest = hashlib.sha256(base64.b64decode(manifest["key"])).hexdigest()
    return "".join(chr(97 + int(x, 16)) for x in digest[:32])


def install(uninstall=False):
    os.umask(0o077)
    here = Path(__file__).resolve().parent
    config = Path(os.getenv("XDG_CONFIG_HOME") or Path.home() / ".config")
    directory = config / "screentime-py"
    extension = directory / "extension"
    script = directory / "website_host.py"
    hosts = config / "google-chrome" / "NativeMessagingHosts"
    manifest = hosts / f"{HOST}.json"
    if directory.is_symlink() or extension.is_symlink() or any(
            file.is_symlink() for file in (script, extension / "manifest.json", extension / "worker.js")):
        raise SystemExit("Refusing to replace a symbolic link.")
    if manifest.exists() and json.loads(manifest.read_bytes()).get("path") != str(script):
        raise SystemExit("Another copy of the Chrome helper is registered here.")
    if uninstall:
        if not manifest.is_file():
            raise SystemExit("No registered Screen Time helper found.")
        for path in (manifest, script, extension / "manifest.json", extension / "worker.js"):
            path.unlink(missing_ok=True)
        for folder in (extension, directory):
            try:
                folder.rmdir()
            except OSError:
                pass  # Keep unrelated files and nonempty directories.
        print("Removed the Chrome helper and extension files. Website history is unchanged.")
        return
    extension.mkdir(parents=True, exist_ok=True)
    for name in ("manifest.json", "worker.js"):
        shutil.copyfile(here / "extension" / name, extension / name)
    identifier = extension_id(json.loads((extension / "manifest.json").read_text()))
    shutil.copyfile(here / script.name, script)
    script.chmod(0o700)
    hosts.mkdir(parents=True, exist_ok=True)
    save(manifest, {
        "name": HOST, "description": "Local website time for Screen Time",
        "path": str(script), "type": "stdio",
        "allowed_origins": [f"chrome-extension://{identifier}/"],
    })
    print(f"Chrome > Extensions > Developer mode > Load unpacked\n{extension}")


if __name__ == "__main__":
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("--uninstall", action="store_true", help="remove the helper after removing the extension")
    install(parser.parse_args().uninstall)
