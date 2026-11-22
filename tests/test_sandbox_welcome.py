"""Regression tests for e2e first-run settings isolation."""
import json
import os
import sys
import tempfile
import unittest

sys.path.insert(0, os.path.dirname(__file__))
import e2e


class WelcomeSuppressionTests(unittest.TestCase):
    def setUp(self):
        self._original_settings_path = e2e.SETTINGS
        self.temp = tempfile.TemporaryDirectory()
        e2e.SETTINGS = os.path.join(self.temp.name, "settings.json")

    def tearDown(self):
        e2e.SETTINGS = self._original_settings_path
        self.temp.cleanup()

    def test_runner_suppresses_welcome_during_run_and_restores_settings(self):
        original = '{"first_run_done": false, "track_usage": true}'
        with open(e2e.SETTINGS, "w", encoding="utf-8") as f:
            f.write(original)
        observed = []

        def read_during_run():
            with open(e2e.SETTINGS, encoding="utf-8") as f:
                observed.append(json.load(f))

        e2e.run_with_welcome_suppressed(read_during_run)

        self.assertEqual(len(observed), 1)
        self.assertTrue(observed[0]["first_run_done"])
        self.assertTrue(observed[0]["track_usage"])
        with open(e2e.SETTINGS, encoding="utf-8") as f:
            self.assertEqual(f.read(), original)

    def test_runner_removes_temporary_settings_when_none_existed(self):
        e2e.run_with_welcome_suppressed(lambda: self.assertTrue(os.path.exists(e2e.SETTINGS)))
        self.assertFalse(os.path.exists(e2e.SETTINGS))


if __name__ == "__main__":
    unittest.main()
