#!/usr/bin/python3
"""A one-message Chrome host. Store only per-host totals in daily files."""
import fcntl
import ipaddress
import json
import os
import re
import struct
import sys
import tempfile
import time
from datetime import datetime, timedelta
from pathlib import Path

HOST = "org.screentime_py.websites"


def valid_domain(value):
    if not isinstance(value, str) or not 1 <= len(value) <= 253:
        return False
    if value.startswith("[") and value.endswith("]") and "%" not in value:
        try:
            ipaddress.IPv6Address(value[1:-1])
            return True
        except ValueError:
            return False
    return all(re.fullmatch(r"[a-z0-9](?:[a-z0-9-]{0,61}[a-z0-9])?", part)
               for part in value.split("."))


def save(path, values):
    with tempfile.NamedTemporaryFile("w", dir=path.parent, delete=False) as file:
        json.dump(values, file, separators=(",", ":"))
    os.replace(file.name, path)


def record(folder, message, now):
    if not isinstance(message, dict):
        raise ValueError
    ping = message == {"ping": True}
    domain, ms, end = (message.get(k) for k in ("domain", "ms", "end"))
    if not ping and not (
        valid_domain(domain) and type(ms) is int and 0 < ms <= 65000
        and type(end) is int and abs(now - end) <= 90000
    ):
        raise ValueError
    folder.mkdir(mode=0o700, parents=True, exist_ok=True)
    with (folder / ".lock").open("a") as lock:
        fcntl.flock(lock, fcntl.LOCK_EX)
        if not ping:
            start = end - ms
            while start < end:
                day = datetime.fromtimestamp(start / 1000).date()
                tomorrow = datetime.combine(day + timedelta(days=1), datetime.min.time())
                stop = min(end, int(tomorrow.timestamp() * 1000))
                path = folder / f"{day}.json"
                totals = json.loads(path.read_bytes()) if path.exists() else {}
                if not isinstance(totals, dict) or stop <= start:
                    raise ValueError
                totals[domain] = totals.get(domain, 0) + stop - start
                save(path, totals)
                start = stop
        (folder / ".connected").touch(mode=0o600)


def handle(stream, folder):
    size, = struct.unpack("=I", stream.read(4))
    if not 0 < size <= 1024:
        raise ValueError
    raw = stream.read(size)
    if len(raw) != size:
        raise ValueError
    record(folder, json.loads(raw), int(time.time() * 1000))


if __name__ == "__main__":
    os.umask(0o077)
    state = Path(os.environ.get("XDG_STATE_HOME") or Path.home() / ".local/state")
    try:
        handle(sys.stdin.buffer, state / "screentime-py" / "websites")
        reply = b'{"ok":true}'
    except (ValueError, TypeError, OSError, struct.error, RecursionError):
        reply = b'{"ok":false}'
    sys.stdout.buffer.write(struct.pack("=I", len(reply)) + reply)
