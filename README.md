# screentime-py

A compact desktop widget for Omarchy and QuickShell. Switch between three views without opening a dashboard.

- **Today** shows active time by local hour and highlights the current hour.
- **Apps** shows today's three most used apps. Each bar represents its share of all tracked app time.
- **Week** shows the last seven calendar days, including today.

<img src="widgets/preview.png" width="368" alt="Today, Apps and Week views with sample data">

## Run on Omarchy

The widget reads local data from [Omarchy Screen Time](https://github.com/devmobasa/omarchy-screen-time), an MIT-licensed service. If you already have `community.screen-time` enabled, skip the install step. Enabling this plugin starts per-app tracking on your computer.

```sh
omarchy plugin add https://github.com/devmobasa/omarchy-screen-time --enable
```

From the repository root, run the widget with QuickShell and Python 3.9 or newer. It uses only the Python standard library and runs separately from the original system information script.

```sh
qs -n -p "$PWD/widgets"
```

To embed the widget in an existing QuickShell desktop, copy `widgets/ScreenTime.qml` and `widgets/screen_time.py` into the directory containing your `shell.qml`. Place `ScreenTime {}` in the desired layout. It has a natural size of 368 × 148. If embedded, you can skip the standalone launcher.

## What gets saved

The plugin records focused app IDs and start and end times in daily JSON files under `$XDG_STATE_HOME/omarchy/screen-time/` (default `~/.local/state/omarchy/screen-time/`). It ignores idle time after two minutes without input. The desktop widget reads these files every 30 seconds and when you select a tab. It makes no network requests and writes no app history. Switching to Apps makes recent app names visible on the desktop.

The chart uses saved intervals, so the most recent activity may take a moment to appear. Days without records show zero. Local dates follow your system time zone. The repeated hour when daylight saving time ends is combined into one bar.

If replacing a daily activity counter, you can preserve a snapshot taken **before** starting per-app tracking. Put `before-tracking.json` under `$XDG_STATE_HOME/screentime-py/` with a `day` field in YYYY-MM-DD format and `hours` containing 24 integer counts in seconds. Those seconds appear only in Today and Week. Do not use overlapping data.

To stop tracking, run `omarchy plugin disable community.screen-time`. This leaves previously saved files in place. To stop a standalone widget, use Ctrl+C in its terminal.

## Check the setup

```sh
omarchy-shell community.screen-time status
python3 widgets/screen_time.py
python3 -m unittest -v test.test_widgets
```

The first two commands print personal usage details locally. Keep their output private. The tests and preview use synthetic data.
