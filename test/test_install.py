from pathlib import Path
import tempfile
import unittest
from unittest.mock import patch

from install import FILES, PLUGIN, SOURCE, ensure_tracker, install, main, uninstall


class InstallTest(unittest.TestCase):
    def setUp(self):
        temp = tempfile.TemporaryDirectory()
        self.addCleanup(temp.cleanup)
        self.target = Path(temp.name) / "quickshell/screentime-py"

    @patch("install.os.umask")
    @patch("install.install")
    @patch("install.install_native")
    def test_native_default_and_explicit_quickshell(self, native, legacy, umask):
        main(["--widget-only", "--no-start"])
        native.assert_called_once_with(tracker=False, start=False)
        legacy.assert_not_called()
        main(["--widget-only", "--no-start", "--quickshell"])
        legacy.assert_called_once()
        self.assertEqual(native.call_count, 1)

    @patch("install.os.umask")
    def test_native_removal_needs_marker(self, umask):
        paths = [self.target.parent / f for f in ("binary", "desktop", "icon", "marker")]
        paths[0].parent.mkdir()
        paths[0].write_text("unmanaged")
        with patch("install.native_paths", return_value=paths):
            with self.assertRaises(SystemExit):
                main(["--uninstall"])
            self.assertTrue(paths[0].exists())
            for path in paths:
                path.touch()
            other = paths[0].parent / "history"
            other.touch()
            main(["--uninstall"])
            self.assertFalse(any(p.exists() for p in paths))
            self.assertTrue(other.exists())

    def test_widget_only_update_and_uninstall(self):
        with patch("install.subprocess.run") as run, patch("install.ensure_tracker") as tracker:
            install(self.target, tracker=False, start=False)
            self.assertTrue(all((self.target / f).is_file() for f in FILES))
            extra = self.target / "notes"
            extra.write_text("keep")
            install(self.target, tracker=False, start=False)
            uninstall(self.target)
            self.assertEqual(list(self.target.iterdir()), [extra])
            run.assert_not_called()
            tracker.assert_not_called()

    def test_preserve_unmanaged_config(self):
        self.target.mkdir(parents=True)
        shell = self.target / "shell.qml"
        shell.write_text("mine")
        with self.assertRaises(SystemExit):
            install(self.target, tracker=False, start=False)
        with self.assertRaises(SystemExit):
            uninstall(self.target)
        self.assertEqual(shell.read_text(), "mine")

    @patch("install.subprocess.run")
    @patch("install.subprocess.check_output")
    def test_tracker_setup(self, listing, run):
        enabled = '[{"id":"community.screen-time","enabled":true}]'
        disabled = '[{"id":"community.screen-time","enabled":false}]'
        listing.side_effect = [enabled, disabled, enabled, '[]', enabled]
        ensure_tracker()
        run.assert_not_called()
        ensure_tracker()
        run.assert_called_once_with(["omarchy", "plugin", "enable", PLUGIN], check=True)
        ensure_tracker()
        run.assert_called_with(["omarchy", "plugin", "add", SOURCE, "--enable"], check=True)
