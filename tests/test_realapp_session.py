"""Offline regression tests for the guided, observe-only real-app harness."""
import importlib.util
import os
from pathlib import Path
import subprocess
import sys
import tempfile
import unittest
from unittest.mock import patch

SCRIPT = Path(__file__).with_name('realapp_session.py')
spec = importlib.util.spec_from_file_location('realapp_session', SCRIPT)
session = importlib.util.module_from_spec(spec)
spec.loader.exec_module(session)


class RealAppSessionTests(unittest.TestCase):
    def setUp(self):
        os.environ['KEYGLASS_WARMUP'] = '0'  # no warm-up wait in offline tests
        scratch = Path.home() / 'AppData' / 'Local' / 'hermes' / 'cache' / 'scratch'
        scratch.mkdir(parents=True, exist_ok=True)
        self.tmp = tempfile.TemporaryDirectory(dir=scratch)
        self.addCleanup(self.tmp.cleanup)
        root = Path(self.tmp.name)
        self.appdata = root / 'roaming'
        settings = self.appdata / 'KeyGlass' / 'settings.json'
        settings.parent.mkdir(parents=True)
        self.original = '{"track_usage": false, "first_run_done": false, "other": 7}\n'
        settings.write_text(self.original, encoding='utf-8')
        self.settings = settings
        self.log = root / 'keyglass.log'
        self.log.write_text('old log must survive\n', encoding='utf-8')
        self.out = root / 'realapp-result.json'
        self.out.write_text('old result must survive\n', encoding='utf-8')
        self.progress = self.appdata / 'KeyGlass' / 'progress.json'
        self.env = patch.dict(os.environ, {'APPDATA': str(self.appdata), 'LOCALAPPDATA': str(root)})
        self.env.start()
        self.addCleanup(self.env.stop)
        self.globals = patch.multiple(session, LOG=str(self.log), OUT=str(self.out), PROGRESS=self.progress, results=[], create=True)
        self.globals.start()
        self.addCleanup(self.globals.stop)

    @staticmethod
    def tasklist(stdout, returncode=0):
        return subprocess.CompletedProcess(['tasklist'], returncode, stdout, '')

    def test_existing_keyglass_is_not_killed_and_files_are_not_touched(self):
        """A pre-existing user's process must block the session before any write."""
        listing = '"Image Name","PID","Session Name","Session#","Mem Usage"\n"keyglass.exe","54680","Console","1","45,748 K"\n'
        with patch.object(session.sys, 'argv', ['realapp_session.py', 'autocad']), \
             patch.object(session.subprocess, 'run', return_value=self.tasklist(listing)), \
             patch.object(session.subprocess, 'Popen', side_effect=AssertionError('launched KeyGlass')):
            with self.assertRaises(SystemExit):
                session.main()
        self.assertEqual(self.settings.read_text(encoding='utf-8'), self.original)
        self.assertEqual(self.log.read_text(encoding='utf-8'), 'old log must survive\n')
        self.assertEqual(self.out.read_text(encoding='utf-8'), 'old result must survive\n')

    def test_failed_process_query_refuses_session_without_writes(self):
        """A failed tasklist query cannot be mistaken for 'no instance'."""
        with patch.object(session.sys, 'argv', ['realapp_session.py', 'autocad']), \
             patch.object(session.subprocess, 'run', return_value=self.tasklist('', 1)), \
             patch.object(session.subprocess, 'Popen', side_effect=AssertionError('launched KeyGlass')):
            with self.assertRaises(SystemExit):
                session.main()
        self.assertEqual(self.settings.read_text(encoding='utf-8'), self.original)
        self.assertEqual(self.log.read_text(encoding='utf-8'), 'old log must survive\n')

    def test_empty_process_query_is_not_assumed_safe(self):
        """Blank tasklist output cannot establish the desktop is free of KeyGlass."""
        with patch.object(session.sys, 'argv', ['realapp_session.py', 'autocad']), \
             patch.object(session.subprocess, 'run', return_value=self.tasklist('')), \
             patch.object(session.subprocess, 'Popen', side_effect=AssertionError('launched KeyGlass')):
            with self.assertRaises(SystemExit):
                session.main()
        self.assertEqual(self.settings.read_text(encoding='utf-8'), self.original)
        self.assertEqual(self.log.read_text(encoding='utf-8'), 'old log must survive\n')

    def test_failed_launch_restores_settings_and_preserves_old_log(self):
        """A launch exception must not leave usage opt-in enabled or erase evidence."""
        listing = 'INFO: No tasks are running which match the specified criteria.\n'
        with patch.object(session.sys, 'argv', ['realapp_session.py', 'autocad']), \
             patch.object(session.subprocess, 'run', return_value=self.tasklist(listing)), \
             patch.object(session.subprocess, 'Popen', side_effect=OSError('launch refused')):
            with self.assertRaises(OSError):
                session.main()
        self.assertEqual(self.settings.read_text(encoding='utf-8'), self.original)
        self.assertEqual(self.log.read_text(encoding='utf-8'), 'old log must survive\n')

    def test_successful_session_stops_only_its_child_and_restores_settings(self):
        """Normal quit must release our child and restore the exact opt-in bytes."""
        class Child:
            pid = 4242
            alive = True
            def poll(self):
                return None if self.alive else 0
            def terminate(self):
                self.alive = False
            def wait(self, timeout):
                if self.alive:
                    raise AssertionError('child was not terminated')
                return 0
        child = Child()
        during_launch = []
        def start_test_app(*args, **kwargs):
            during_launch.append(self.settings.read_text(encoding='utf-8'))
            return child
        listing = 'INFO: No tasks are running which match the specified criteria.\n'
        with patch.object(session.sys, 'argv', ['realapp_session.py', 'autocad']), \
             patch.object(session.subprocess, 'run', return_value=self.tasklist(listing)), \
             patch.object(session.subprocess, 'Popen', side_effect=start_test_app), \
             patch('builtins.input', side_effect=KeyboardInterrupt):
            session.main()
        self.assertFalse(child.alive)
        self.assertIn('"track_usage": true', during_launch[0])
        self.assertEqual(self.settings.read_text(encoding='utf-8'), self.original)
        self.assertEqual(self.log.read_text(encoding='utf-8'), 'old log must survive\n')
        self.assertIn('"focus_identities_seen": []', self.out.read_text(encoding='utf-8'))

    def test_unfinished_alias_is_inconclusive_not_passed_or_failed(self):
        """A buffered letter alone cannot establish counting or privacy rejection."""
        for expect in (True, False):
            with self.subTest(expect=expect):
                status, evidence = session.counted(expect)(['[keyglass] debug: typed buffer len=1'])
                self.assertIsNone(status)
                self.assertIn('typed buffer len=1', str(evidence))
        status, _ = session.counted(False)(['[keyglass] debug: other key'])
        self.assertIsNone(status)
        status, _ = session.counted(False)(['[keyglass] typed alias len=1 counted=false class=Edit id=LayerName'])
        self.assertIs(status, True)
        status, _ = session.counted(False)(['[keyglass] typed alias len=1 counted=true class=Edit id=LayerName'])
        self.assertIs(status, False)

    def test_step_records_inconclusive_when_only_buffered_input_seen(self):
        """The saved artifact must not label incomplete evidence a product failure."""
        with patch.object(session, 'log', side_effect=['', '[keyglass] debug: typed buffer len=1\n']), \
             patch('builtins.input', return_value=''), patch.object(session.time, 'sleep'):
            session.step('autocad', 'alias in drawing', 'type L Enter', session.counted(True))
        self.assertEqual(session.results[0]['result'], 'inconclusive')
        self.assertIn('inconclusive', self.out.read_text(encoding='utf-8'))

    def test_alias_log_needs_a_decision_and_focus_class(self):
        self.assertIsNone(session.counted(True)(['[keyglass] typed alias len=1 counted=true'])[0])
        self.assertIsNone(session.counted(False)(['[keyglass] typed alias len=1 class=Edit id=LayerName'])[0])

    def test_usage_count_reads_exact_app_and_trigger_without_writing_progress(self):
        self.assertEqual(session.usage_count('autocad', 'L'), 0)
        self.progress.write_text('{"apps":{"autocad":{"items":{"L":{"uses":3}}},"rhino":{"items":{"L":{"uses":7}}}}}', encoding='utf-8')
        self.assertEqual(session.usage_count('autocad', 'L'), 3)
        self.assertEqual(session.usage_count('rhino', 'L'), 7)
        self.assertEqual(session.usage_count('autocad', 'CO'), 0)
        self.progress.write_text('{', encoding='utf-8')
        self.assertIsNone(session.usage_count('autocad', 'L'))

    def test_step_requires_usage_delta_in_addition_to_log_decision(self):
        alias = '[keyglass] typed alias len=1 counted=true owned=false text_entry=false caret=false class=AcadFrame id=\n'
        with patch.object(session, 'log', side_effect=['', alias, '', alias]), \
             patch.object(session, 'usage_count', side_effect=[3, 4, 4, 4]), \
             patch.object(session.time, 'sleep'), \
             patch('builtins.input', return_value=''):
            session.step('autocad', 'drawing', 'type L Enter', session.counted(True), 'L', 1)
            session.step('autocad', 'drawing', 'type L Enter', session.counted(True), 'L', 1)
        self.assertEqual([r['result'] for r in session.results], ['pass', 'fail'])
        self.assertEqual([r['usage_delta'] for r in session.results], [1, 0])

    def test_process_guard_waits_for_the_user_to_quit_keyglass(self):
        """A user's own KeyGlass may be quit by hand; the guard waits instead of killing it."""
        class Clock:
            t = 0.0
            def monotonic(self):
                return self.t
            def sleep(self, seconds):
                self.t += seconds
        clock = Clock()
        listing = '"Image Name","PID","Session Name","Session#","Mem Usage"\n"keyglass.exe","54680","Console","1","46,000 K"\n'
        empty = 'INFO: No tasks are running which match the specified criteria.\n'
        calls = []
        def look(*args, **kwargs):
            calls.append(args[0])
            self.assertNotIn('taskkill', ' '.join(args[0]).casefold(), 'the guard must never kill a process')
            return self.tasklist(listing if len(calls) < 3 else empty)
        with patch.object(session.subprocess, 'run', side_effect=look), \
             patch.object(session.time, 'monotonic', clock.monotonic), \
             patch.object(session.time, 'sleep', clock.sleep):
            session.ensure_no_keyglass(wait_seconds=300)
        self.assertEqual(len(calls), 3)
        self.assertGreater(clock.t, 0)

    def test_letters_typed_into_the_console_are_not_recorded_as_a_step(self):
        """Typing into this window instead of the app must not become evidence."""
        with patch.object(session, 'usage_count', return_value=3), \
             patch.object(session, 'log', return_value=''), \
             patch.object(session, 'save'), \
             patch('builtins.input', side_effect=['L', '']) as ask:
            session.step('autocad', 'x', 'do it in the app', lambda lines: (True, ['judged']))
        self.assertEqual(ask.call_count, 2)
        self.assertEqual([r['result'] for r in session.results], ['pass'])

    def test_redo_repeats_the_step_without_recording_it(self):
        with patch.object(session, 'usage_count', return_value=3), \
             patch.object(session, 'log', return_value=''), \
             patch.object(session, 'save'), \
             patch('builtins.input', side_effect=['r', '']) as ask:
            session.step('autocad', 'x', 'do it in the app', lambda lines: (True, ['judged']))
        self.assertEqual(ask.call_count, 2)
        self.assertEqual(len(session.results), 1)

    def test_process_guard_still_refuses_after_the_wait_expires(self):
        """Waiting must end in a refusal, never in a forced shutdown."""
        class Clock:
            t = 0.0
            def monotonic(self):
                return self.t
            def sleep(self, seconds):
                self.t += seconds
        clock = Clock()
        listing = '"Image Name","PID","Session Name","Session#","Mem Usage"\n"keyglass.exe","54680","Console","1","46,000 K"\n'
        with patch.object(session.subprocess, 'run', return_value=self.tasklist(listing)) as run, \
             patch.object(session.time, 'monotonic', clock.monotonic), \
             patch.object(session.time, 'sleep', clock.sleep):
            with self.assertRaises(SystemExit) as caught:
                session.ensure_no_keyglass(wait_seconds=6)
        self.assertIn('Quit it from the tray', str(caught.exception))
        self.assertNotIn('taskkill', ' '.join(str(c) for c in run.call_args_list).casefold())


if __name__ == '__main__':
    unittest.main()
