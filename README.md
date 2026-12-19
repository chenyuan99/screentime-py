# Screen Time for Omarchy

[![Tests](https://github.com/chenyuan99/screentime-py/actions/workflows/python-app.yml/badge.svg)](https://github.com/chenyuan99/screentime-py/actions/workflows/python-app.yml)
[![License](https://img.shields.io/badge/license-Apache%202.0-blue)](LICENSE)
[![Python](https://img.shields.io/badge/Python-3.10%2B-blue)](CONTRIBUTING.md)

See where your time goes. This Rust + GPUI desktop widget ranks apps and websites together, counts Chrome time once and keeps your activity on your computer.

| Desktop widget | Click for a searchable breakdown |
|:---:|:---:|
| <img src="widgets/preview.png" width="320" alt="Today, Top and Week views with sample activity"> | <img src="widgets/breakdown.png" width="410" alt="Combined list with Blender, YouTube and Chrome time"> |

The screenshots show the QuickShell version using sample data. Both versions share the same history.

**Today** shows active time by hour. **Top** ranks your three most used apps and sites today. **Week** covers seven calendar days. Click the title or body to pick a day, search by name or domain, or scroll through all activity. In the native dashboard, type to search and use the arrow keys to move between days. Esc clears the search or closes the window.

**App names and icons** come from local desktop launchers. The QuickShell widget and [QuickShell-managed GPUI card](native/README.md#place-the-native-card-in-a-quickshell-column) reuse the installed Omarchy dock’s matching rules when available. The GPUI dashboard shares the same lookup while the card host is running. The Top card and breakdown combine matching window IDs into a single app row on refresh. Newly installed apps can be recognized without changing saved activity. For missing or ambiguous metadata, Screen Time keeps the recorded label and uses a local fallback icon or initial.

**[Rust + GPUI](native/README.md) is the default** on the main branch. The original QuickShell widget remains available with `--quickshell`. [Compare startup, memory and refresh times](native/README.md#local-benchmark).

## Install

Use Omarchy 4 with its plugin commands, Wayland layer-shell, a Vulkan driver, Git and Python 3.10 or newer for the installer. The native build requires current stable Rust with Cargo, C/C++ build tools, pkg-config and development files for SQLite, Wayland, xkbcommon and fontconfig. The first build takes several minutes. **Windows desktop support is planned.**

The installer enables [Omarchy Screen Time](https://github.com/devmobasa/omarchy-screen-time) for local app tracking, installs the standalone widget for your user and opens it. Review the plugin prompt if it appears. Website tracking is optional and off by default.

```sh
git clone https://github.com/chenyuan99/screentime-py.git
cd screentime-py
python3 install.py
```

- Use `python3 install.py --widget-only` to leave the tracker alone. Without a tracker, the charts stay empty.
- Open **Screen Time (GPUI)** from the launcher for the full dashboard. Keep `~/.local/bin` on your session PATH.
- Add `--no-start` to install without launching. Start the standalone card with `~/.local/bin/screentime-gpui --widget`. The installer leaves startup settings alone.
- For a card managed by an existing desktop column, follow the [QuickShell integration guide](native/README.md#place-the-native-card-in-a-quickshell-column). The host handles startup and placement.
- Prefer the Python and QuickShell version? Run `python3 install.py --quickshell`. It requires `qs` and skips the Rust build. To try it directly from the checkout, run `qs -n -p "$PWD/widgets"`.

When migrating, stop the old standalone card or replace the embedded `ScreenTime {}` in your layout. Your existing app tracker, website helper and history work with either version.

## Add websites in Google Chrome on Linux

1. From this checkout, run `python3 install_websites.py`. It registers a local native messaging helper and prints the extension directory.
2. Open `chrome://extensions`, enable **Developer mode**, select **Load unpacked** and choose that directory, usually `~/.config/screentime-py/extension`.
3. Spend a minute in a focused HTTP or HTTPS tab and click the widget. The widget refreshes every 30 seconds. A **!** on the extension means it could not reach the helper. Rerun the installer and reload the extension.

Chrome 120 or newer is required. See [privacy and permissions](PRIVACY.md) before enabling website tracking. The desktop tracker must also be running for sites to appear.

## How time is counted

If Chrome has 60 minutes of focus and YouTube accounts for 40 minutes, the list shows **YouTube 40 min** and **Chrome · Other 20 min**. With no matching site activity you see Google Chrome.

The desktop sets the total. The extension stores daily hostname totals, so the split is an estimate. The report first matches standalone Chrome web apps by hostname. It then scales any excess site time to fit that day's remaining Chrome time. The weekly view adds the seven daily results. Local dates follow your system time zone.

The widget groups bare and www domains, combines common YouTube aliases and keeps YT Music separate. It uses offline brand names and icons cached in Chrome’s Default profile. Missing icons fall back to a letter or music note. StayFocusd shortcuts appear when the extension is detected in that profile. The widget does not import StayFocusd data.

## Update or remove

Close the dashboard and right-click the standalone GPUI card to dismiss it. For a host-managed card, stop the host before updating or remove its slot before uninstalling. Run `git pull --ff-only` and repeat your install command to update. Reload the optional extension in Chrome after updating it.

To remove the native widget, run `python3 install.py --uninstall`. For the older standalone QuickShell version, use these commands instead.

```sh
qs kill -p "${XDG_CONFIG_HOME:-$HOME/.config}/quickshell/screentime-py"
python3 install.py --quickshell --uninstall
```

**Removing the widget leaves tracking and history in place.** To stop app collection, run `omarchy plugin disable community.screen-time`. To remove the plugin entirely, use `omarchy plugin remove community.screen-time`. This affects other widgets that share it. For websites, remove **Screen Time · Website usage** from Chrome first, then run `python3 install_websites.py --uninstall`. See [deleting saved data](PRIVACY.md#delete-saved-data).

## Project

[Contributing and Windows roadmap](CONTRIBUTING.md) · [Release notes](CHANGELOG.md) · [Apache 2.0](LICENSE)

The app tracker is a separate [Omarchy community plugin](https://github.com/devmobasa/omarchy-screen-time). The offline brand spelling list is derived from [Simple Icons metadata](https://github.com/simple-icons/simple-icons/blob/develop/data/simple-icons.json) ([CC0](https://github.com/simple-icons/simple-icons/blob/develop/LICENSE.md)). Product names and logos in the sample screenshots identify the respective products. The widget uses local icons at runtime.
