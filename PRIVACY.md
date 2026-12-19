# Privacy and local storage

The standalone installer enables a separate Omarchy app tracker unless you use `--widget-only`. The optional Chrome extension requires a separate installation. The widget and extension send no activity to an external service. The desktop card can reveal app and site names in a screenshot or screen share.

## What each component sees

- **Omarchy Screen Time** records a focused app ID with start and end times. It ignores idle periods after two minutes. Some app IDs can contain hostnames. Incognito can still contribute to overall Chrome focus time.
- **Screen Time · Website usage** looks at the active tab in the focused Chrome window. It accepts HTTP and HTTPS, skips incognito and internal pages, and discards paths, queries, credentials and ports. A hostname can include a private network name or a subdomain that identifies a person or organization.
- **The native helper** receives a hostname, elapsed milliseconds and an end timestamp. It splits intervals across local midnight and saves daily totals per hostname. The extension skips gaps over 65 seconds. Closing Chrome may lose the last interval.
- **The widget** reads the last week of activity and cached icons for recorded hosts. Both interfaces use local launcher metadata for app labels, aliases and icons. Neither runs launcher commands to identify apps. The QuickShell version also reads installed web app labels. It opens the Default profile’s Favicons database read-only. It never queries Chrome’s History database. Both versions keep the retrieved icons in memory.
- **Optional dock lookup** uses a local socket at `$XDG_RUNTIME_DIR/screentime-dock-v1.sock` in the current user’s QuickShell session. On refresh, the GPUI interface sends app IDs for the past week to the host and receives launcher names and icon candidates. Some web app IDs contain hostnames. The request excludes website rows, durations and timestamps. The host keeps no lookup log.

## Chrome permissions

| Permission | Purpose |
| --- | --- |
| tabs | Read the focused tab URL to extract its hostname. No page scripts are injected. |
| idle | Pause when the session locks or after two minutes without input. |
| alarms | Check focus about every 30 seconds. |
| storage | Keep the previous hostname and timestamp in Chrome session memory between events. |
| nativeMessaging | Send intervals to the local helper registered for this extension ID. |

## Delete saved data

Stop the collectors first using the [removal instructions](README.md#update-or-remove). Close the widget to clear the on-screen report. In your file manager, open the state directory, normally `~/.local/state` or the value of `XDG_STATE_HOME`. Move only the files you want to erase to Trash, then empty those items when ready.

| Relative path | Contents |
| --- | --- |
| `omarchy/screen-time/YYYY-MM-DD.json` | App focus spans shared with the Omarchy tracker |
| `screentime-py/websites/YYYY-MM-DD.json` | Daily website totals |
| `screentime-py/before-tracking.json` | Optional hourly snapshot from before tracking began |

The seven-day view does not erase older files. To clear all website state after uninstalling the helper, remove the entire `screentime-py/websites` directory, including the connection marker. The widget leaves Chrome’s own cache and any system backups alone.

**Keep diagnostics private.** `screentime-gpui --report`, `python3 widgets/screen_time.py` and `omarchy-shell community.screen-time status` can display your usage. Use invented data for bug reports.
