# Screen Time · Rust + GPUI

The native Wayland dashboard and card are the default on Omarchy. The Python and QuickShell implementation remains available and uses the same local history.

## Build and run

Use a recent stable Rust toolchain, a C/C++ build environment, pkg-config, SQLite, Wayland, xkbcommon, fontconfig and a working Vulkan driver. The desktop card also needs a compositor with the Wayland layer-shell protocol. This build targets Omarchy on Linux. Windows desktop support is still planned.

From this directory, build and open the dashboard.

```sh
cargo build --locked --release
./target/release/screen-time
```

- **Dashboard** — Click a day or **7 days**. Type to filter by label, app ID or domain. Use the arrow keys to change days. Esc clears the filter or closes the window.
- **Desktop card** — Run `./target/release/screen-time --widget`. A 368 × 148 card opens on the upper left behind normal windows. Select Today, Top or Week. Click the heading or body to open the dashboard. Right-click the card to dismiss it.
- **Launcher** — Run `bash install.sh` to install **Screen Time (GPUI)** for your user. Ensure `~/.local/bin` is on your session PATH. This leaves desktop autostart, tracking and QuickShell settings alone.
- **Remove** — Close the app and run `python3 ../install.py --uninstall`. This keeps the tracker and saved history.

## Place the native card in a QuickShell column

From the repository root run `python3 install.py --no-start --widget-only` if the tracker is already enabled. Close any standalone card and copy both [ScreenTimeSlot.qml](ScreenTimeSlot.qml) and [DockLookup.qml](../widgets/DockLookup.qml) next to your host’s `shell.qml`. The following example assumes a top-right, bottom-layer PanelWindow named `root` with exclusion mode Ignore. Its column starts at the top, scales from its top-right corner and uses `root.zoom` (use 1 if unscaled).

The optional lookup imports Omarchy’s installed `/usr/share/omarchy/shell/plugins/dock/DockModel.js` to match terminal apps, web apps and icon names. It skips pinned browser and terminal grouping so each app keeps its own time. This module is internal to Omarchy. If an update moves it, QuickShell may log an import warning. Unmatched apps and standalone sessions use local desktop entries. To disable the bridge, remove the DockLookup loader from the slot and reload your host.

Replace the old ScreenTime item in that column with this slot.

```qml
ScreenTimeSlot {
    id: nativeTime
    topMargin: root.margins.top
    rightMargin: root.margins.right
    zoom: root.zoom
}
```

The native surface occupies the reserved 368 × 148 area. Exclude that rectangle from the host PanelWindow’s input mask so clicks reach GPUI. If your panel already has a mask, merge the subtraction into it.

```qml
mask: Region {
    width: root.width
    height: root.height
    Region {
        intersection: Intersection.Subtract
        y: nativeTime.offsetY
        width: root.width
        height: Math.round(nativeTime.height * root.zoom)
    }
}
```

Restart the host. It launches and stops the card with its own process using `setpriv` from util-linux. The slot supplies the top and right offsets in logical pixels and the scale to `--widget --slot TOP RIGHT SCALE`. Layout changes restart the native card. Right-click dismissal is disabled for a managed card. Only one native card runs per user. Do not add a second startup command.

## Data and limits

The background reader refreshes every 30 seconds. Set up the [app tracker and optional Chrome extension](../README.md#install) if the charts are empty. See the [privacy guide](../PRIVACY.md). The `--report` flag prints private activity as JSON, including hostnames.

The Rust engine reads a week of app spans and domain totals from `XDG_STATE_HOME`. It preserves pre-tracking minutes separately, clips overlap and future spans, and allocates Chrome time by local day before summing the week. The standalone binary includes the offline brand index and a snapshot of the Python product labels in `src/products.json`. The UI matches app IDs against local XDG and Omarchy launchers after allocating website time. The fallback uses desktop IDs, startup classes, names and executable aliases. The Top card loads just its visible app icons. The breakdown resolves local PNG and SVG app icons and checks the default Chrome profile’s read-only favicon cache for sites in the top 160 weekly entries. Presentation changes leave the portable report and stored spans unchanged. If StayFocusd is installed in that profile, the header links to its dashboard and profile. Installed web-app label overrides remain a QuickShell feature.

## Local benchmark

One Intel Iris Xe laptop running Omarchy and Hyprland at 60 Hz, Python 3.15.3, Rust 1.100.1, GPUI 0.3.0, release profile. The two report engines agreed on hourly totals, ranked row times, aliases, earlier minutes and daily and weekly totals for both generated workloads. The fixtures also cover overlap, midnight, clock changes and Chrome allocation. Equal-duration ties may appear in a different order.

| Report workload | Python median / p95 | Rust median / p95 | Median speedup |
| --- | ---: | ---: | ---: |
| 1,680 spans, new process and JSON | 27.72 / 38.24 ms | 3.91 / 4.47 ms | 7.1× |
| 1,680 spans, in-process refresh | 1.74 / 1.84 ms | 0.54 / 0.59 ms | 3.2× |
| 16,800 spans, new process and JSON | 41.93 / 48.80 ms | 8.40 / 10.86 ms | 5.0× |
| 16,800 spans, in-process refresh | 13.50 / 16.47 ms | 4.05 / 4.63 ms | 3.3× |

The report benchmark uses 51 samples per engine per workload, seven dates, a fixed clock and warm file caches. It alternates the order of the new processes and requests a common JSON representation. Python projects its richer report to that format. In-process runs time each implementation’s own report builder, including file reads. Neither report benchmark loads icons or draws a UI. These results include differences in data structures and parsing, so the speedup cannot be attributed to GPU rendering.

| Standalone desktop card | QuickShell + Python | GPUI + Rust |
| --- | ---: | ---: |
| Launch to first buffer after data-ready marker, median | 190.0 ms | 90.9 ms |
| Proportional memory at 1 second, median | 74.9 MiB | 60.7 MiB |
| Wayland buffer interval, median / p95 | 16.66 / 17.01 ms | 16.67 / 17.14 ms |
| Buffer submissions per second | 60.0 | 60.0 |

The card test runs five rounds per implementation, alternating launch order. It temporarily places each card on the overlay layer, cycles the three tabs with data in memory, discards ten warm-up intervals and measures the next 80 per run. It uses Wayland client trace timestamps for buffer attachments. These measure submissions, not monitor scan-out or GPU execution time. Startup includes initialization with warm caches and trace overhead. PSS comes from the main process’s Linux smaps_rollup during redraws. An embedded card shares QuickShell with other desktop components, so removing it may free much less memory. No battery or idle-power measurements were made.

## Reproduce

```sh
cargo test --locked --release
cargo build --locked --release
TZ=America/New_York python3 benchmark.py --iterations 51
python3 bench_cards.py --rounds 5
```

The scripts create temporary synthetic history. The second briefly shows both cards and requires QuickShell, a Wayland session and a libwayland build that logs UTC timestamps. The native card only requests frames when there is work. As it cannot take keyboard focus, it skips GPUI’s inactive-window rate cap while retaining thermal and power-saving limits.

To test only the Rust report engine without desktop libraries, use `cargo build --locked --no-default-features` and `TZ=America/New_York python3 benchmark.py --check --binary target/debug/screen-time`.
