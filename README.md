# screentime-py

A compact desktop widget for Omarchy and QuickShell. Switch between three views without opening a dashboard.

- **Today** shows active time by local hour and highlights the current hour.
- **Top** ranks today's three most used apps and websites together. Each bar shows a share of today's total.
- **Week** shows the last seven calendar days, including today.

<img src="widgets/preview.png" width="368" alt="Today, Top and Week views with sample data">

Click the title or body to open the full breakdown. Pick a day or the last seven days, then search the combined list by app name or domain. Press Esc or click outside to close. The compact tabs still work independently.

<img src="widgets/breakdown.png" width="460" alt="Combined app and website breakdown with sample data">

## Run on Omarchy

The widget reads local data from [Omarchy Screen Time](https://github.com/devmobasa/omarchy-screen-time), an MIT-licensed service. If you already have `community.screen-time` enabled, skip the install step. Enabling this plugin starts per-app tracking on your computer.

```sh
omarchy plugin add https://github.com/devmobasa/omarchy-screen-time --enable
```

From the repository root, run the widget with QuickShell and Python 3.9 or newer. It uses only the Python standard library and runs separately from the original system information script.

```sh
qs -n -p "$PWD/widgets"
```

To embed the widget in an existing QuickShell desktop, copy `widgets/ScreenTime.qml`, `widgets/ScreenTimeDetails.qml`, `widgets/screen_time.py`, `widgets/site_identity.py`, `widgets/brand-names.json` and `widgets/youtube-music.png` into the directory containing your `shell.qml`. Place `ScreenTime {}` in the desired layout. It has a natural size of 368 × 148. If embedded, you can skip the standalone launcher.

## How Chrome time is counted

The desktop timer sets the total. If it records 60 minutes of Chrome and the extension records 40 minutes of YouTube, you’ll see 40 minutes of YouTube and 20 minutes of **Chrome · Other**. When no site time is available, the full browser time appears as Google Chrome.

The split is an estimate because the extension saves daily totals only. The widget first matches Chrome web app windows by hostname, counting their focused time once. If the remaining website time exceeds that day’s Chrome time, the widget scales it down proportionally. Sites may take a refresh to appear while the timers catch up. The weekly view adds the seven daily breakdowns so excess site time never spills into another day.

## Website names and icons

Every site gets an automatic label. Hover over a row to see its original hostnames or search by hostname or label. Common products like Gmail and Google Maps have distinct names. The widget also checks installed web apps and a local index of brand spellings. It turns unfamiliar domains into readable labels and keeps IP addresses and internationalized domains identifiable.

For the sites in the last seven days, the widget looks up small PNGs in the default Google Chrome profile's local `Favicons` database. It opens the cache read-only, selects only images for tracked hosts and passes them to QuickShell in memory. It does not open Chrome’s History database or contact a favicon service. Missing icons fall back to installed web-app icons and then initials. If the cache is busy or unavailable, a later refresh retries automatically.

The report combines `www` and bare domains while keeping product subdomains distinct. It groups desktop, mobile, short and embedded YouTube links under **YouTube**. **YT Music** has its own time and [icon](https://music.youtube.com/img/favicon_96.png). Search by app name or original hostname. The grouping leaves the saved per-host data unchanged.

The offline spelling index is derived from [Simple Icons metadata](https://github.com/simple-icons/simple-icons/blob/develop/data/simple-icons.json) ([CC0](https://github.com/simple-icons/simple-icons/blob/develop/LICENSE.md)). To rebuild it, run `python3 tools/update_brands.py /path/to/simple-icons.json`.

## Optional website tracking in Google Chrome on Linux

1. Run `python3 install_websites.py` from the project root. It installs a local Python helper, registers it for the bundled extension ID, and prints the extension directory.
2. Go to `chrome://extensions`, enable Developer mode and click **Load unpacked**. Select the printed directory, normally `~/.config/screentime-py/extension`. See [Chrome’s instructions](https://developer.chrome.com/docs/extensions/get-started/tutorial/hello-world#load-unpacked).
3. Focus a normal HTTP or HTTPS tab for a minute. Click the Screen Time widget and look for the site in the combined list. The data begins when the extension is enabled. A redirection or tab switch closes the previous interval. An exclamation mark on the extension icon indicates the helper could not be reached.

The extension uses tabs permission to identify the focused website. It removes paths, queries, credentials and ports before sending the hostname and interval to the local helper with [Chrome native messaging](https://developer.chrome.com/docs/extensions/develop/concepts/native-messaging). It has no content scripts or remote service. Incognito and browser-internal pages are excluded. It pauses on loss of browser focus, lock or two minutes without input, and drops gaps longer than 65 seconds. Closing Chrome can lose the last partial interval.

The helper saves only hostname totals in milliseconds per local day under `$XDG_STATE_HOME/screentime-py/websites/`. Hostnames include subdomains and may include internal network names. If StayFocusd is installed in the default Chrome profile, Dashboard and Profile shortcuts open its own pages. Its data and account are separate.

To stop website collection, disable or remove **Screen Time · Website usage** on the extensions page. The saved totals stay on this computer. For updates run the installer again, then reload the extension in Chrome.

## What gets saved

The plugin records focused app IDs and start and end times in daily JSON files under `$XDG_STATE_HOME/omarchy/screen-time/` (default `~/.local/state/omarchy/screen-time/`). It ignores idle time after two minutes without input. The desktop widget reads these files every 30 seconds and when you select a tab. It makes no network requests and writes no app history. Switching to Top makes recent app and website names visible on the desktop.

The chart uses saved intervals, so the most recent activity may take a moment to appear. Days without records show zero. Local dates follow your system time zone. The repeated hour when daylight saving time ends is combined into one bar.

If replacing a daily activity counter, you can preserve a snapshot taken **before** starting per-app tracking. Put `before-tracking.json` under `$XDG_STATE_HOME/screentime-py/` with a `day` field in YYYY-MM-DD format and `hours` containing 24 integer counts in seconds. Those seconds contribute to totals and stay unassigned in the breakdown. Do not use overlapping data.

To stop tracking, run `omarchy plugin disable community.screen-time`. This leaves previously saved files in place. To stop a standalone widget, use Ctrl+C in its terminal.

## Check the setup

```sh
omarchy-shell community.screen-time status
python3 widgets/screen_time.py
python3 -m unittest -v test.test_widgets test.test_combined test.test_websites test.test_site_identity
node test/worker.test.js
```

The first two commands print personal usage details locally. Keep their output private. The tests and preview use synthetic data.
