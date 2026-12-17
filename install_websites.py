"""Register this widget's helper for the current Google Chrome user on Linux."""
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


def install():
    os.umask(0o077)
    here = Path(__file__).resolve().parent
    config = Path(os.getenv("XDG_CONFIG_HOME") or Path.home() / ".config")
    directory = config / "screentime-py"
    extension = directory / "extension"
    extension.mkdir(parents=True, exist_ok=True)
    for name in ("manifest.json", "worker.js"):
        shutil.copyfile(here / "extension" / name, extension / name)
    identifier = extension_id(json.loads((extension / "manifest.json").read_text()))
    script = directory / "website_host.py"
    shutil.copyfile(here / script.name, script)
    script.chmod(0o700)
    hosts = config / "google-chrome" / "NativeMessagingHosts"
    hosts.mkdir(parents=True, exist_ok=True)
    save(hosts / f"{HOST}.json", {
        "name": HOST, "description": "Local website time for Screen Time",
        "path": str(script), "type": "stdio",
        "allowed_origins": [f"chrome-extension://{identifier}/"],
    })
    print(f"Chrome > Extensions > Developer mode > Load unpacked\n{extension}")


if __name__ == "__main__":
    install()
