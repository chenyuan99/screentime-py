"""Regenerate the offline name index from a Simple Icons data/simple-icons.json file."""
import json
import re
import sys
from pathlib import Path

# Only names, never brand URLs or SVGs. Skip names that could distort short
# ordinary words (for example, a one-letter language or a symbol-heavy logo).
titles = json.loads(Path(sys.argv[1]).read_text())
names = {}
for entry in titles:
    name = entry["title"]
    if not re.fullmatch(r"[A-Za-z0-9][A-Za-z0-9 .&'!-]{2,40}", name):
        continue
    key = re.sub("[^a-z0-9]", "", name.lower())
    if len(key) >= 3 and name != key.capitalize():
        names[key] = name
target = Path(__file__).resolve().parents[1] / "widgets" / "brand-names.json"
target.write_text(json.dumps(names, sort_keys=True, indent=2) + "\n")
