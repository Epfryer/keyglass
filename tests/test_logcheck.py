import unittest
from logcheck import unexpected_js_or_panics

class LogCheck(unittest.TestCase):
    def test_intentional_ui_debug_lines_are_not_errors(self):
        text='\n'.join('[keyglass] js: '+s for s in ['dropdown open rows=3 filters=16','flash S layer=Ctrl','lesson step 1 rectangle keys=none','learning strip shown=false streak=- nudge=-','guide open: focus on #search'])
        self.assertEqual(unexpected_js_or_panics(text), [])
    def test_real_errors_and_unknown_js_lines_are_not_suppressed(self):
        for line in ['[keyglass] js: Error: broken','[keyglass] js: unhandled: rejected','[keyglass] PANIC: failed','[keyglass] js: unexpected message']:
            self.assertEqual(unexpected_js_or_panics(line), [line])
if __name__=='__main__':unittest.main()
