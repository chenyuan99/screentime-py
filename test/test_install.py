from pathlib import Path
import tempfile
import unittest
from unittest.mock import patch

from install import FILES, PLUGIN, SOURCE, ensure_tracker, install, uninstall


class InstallTest(unittest.TestCase):
    def setUp(self):
        temp = tempfile.TemporaryDirectory()
        self.addCleanup(temp.cleanup)
        self.target = Path(temp.name) / "quickshell/screentime-py"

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
