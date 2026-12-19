# Contributing

Use synthetic app IDs and example domains in tests, issues and screenshots. Avoid attaching personal history, browser databases, logs or complete widget output.

## Run the checks

The default desktop uses Rust and GPUI. See [native checks and benchmark instructions](native/README.md#reproduce). The QuickShell version uses the Python standard library. From the repository root on Linux, run the Python tests and the Chrome worker integration test with Node.js.

```sh
python3 -m unittest discover -s test
node test/worker.test.js
node test/app_catalog.test.js
```

CI also supports `python -m pytest -q` with pytest installed. The tests use temporary directories. Check the visual result with `qs -n -p "$PWD/widgets"` on Omarchy. Use temporary XDG config, data and state directories for screenshots.

## Windows roadmap

The first release supports Omarchy on Linux. The native engine lives in [native/src/lib.rs](native/src/lib.rs). The portable Python [report engine](widgets/activity.py) accepts a local time and two provider functions.

- `read_spans(date)` returns (start epoch ms, end epoch ms, app ID) tuples for sessions started on a local date. The engine requests one extra day to handle midnight.
- `read_sites(date)` returns a mapping from hostname to focused milliseconds for that date. Return an empty mapping when browser tracking is disabled.

The Linux adapter in [screen_time.py](widgets/screen_time.py) reads Omarchy files and adds local icon and installation details. The reporting tests run on Windows and Linux, including a synthetic chrome.exe example. On Windows, run `py -m unittest test.test_combined test.test_widgets test.test_site_identity` with UTF-8 mode enabled.

Future work includes a Windows foreground-app collector that respects idle and lock states, a Windows user-data directory and native messaging registration, and a Windows desktop interface. Keep those platform details out of the report engine. Preserve local storage, optional site tracking and the rule that a day's ranked activity must equal recorded app focus time.

## Updating the brand index

Run `python3 tools/update_brands.py /path/to/simple-icons.json` using the Simple Icons source linked in the README. Review spelling changes and run the site identity tests before submitting.
