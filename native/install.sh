#!/usr/bin/env bash
# Run from a source checkout. Does not edit the QuickShell configuration or enable tracking.
set -euo pipefail
cd "$(dirname "$0")"
if ! command -v cargo >/dev/null && [[ -x "$HOME/.cargo/bin/cargo" ]]; then
    export PATH="$HOME/.cargo/bin:$PATH"
fi
cargo build --release --locked --target-dir target --jobs "${CARGO_BUILD_JOBS:-4}"
data="${XDG_DATA_HOME:-$HOME/.local/share}"
install -Dm755 target/release/screen-time "$HOME/.local/bin/screentime-gpui"
install -Dm644 screentime-gpui.svg "$data/icons/hicolor/scalable/apps/screentime-gpui.svg"
install -Dm644 screentime-gpui.desktop "$data/applications/screentime-gpui.desktop"
mkdir -p "$data/screentime-py"
touch "$data/screentime-py/.native-install"
echo "Open Screen Time (GPUI) from your launcher, or run $HOME/.local/bin/screentime-gpui"
