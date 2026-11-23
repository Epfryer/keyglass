import sys
import unittest
from pathlib import Path

ROOT = Path(__file__).resolve().parents[1]
sys.path.insert(0, str(ROOT / "tools"))
import coverage  # noqa: E402


def target(**over):
    t = {"key": "demo", "name": "Demo", "vendor": "Demo Inc", "category": "graphics",
         "exes": ["demo.exe"], "priority": 1}
    t.update(over)
    return t


class Problems(unittest.TestCase):
    def errors(self, targets):
        return [m for s, m in coverage.problems(targets) if s == "error"]

    def warns(self, targets):
        return [m for s, m in coverage.problems(targets) if s == "warn"]

    def test_clean_list_has_no_issues(self):
        self.assertEqual(coverage.problems([target()]), [])

    def test_duplicate_key_is_an_error(self):
        self.assertTrue(any("duplicate key" in e for e in self.errors([target(), target()])))

    def test_unknown_category_is_an_error(self):
        self.assertTrue(any("category" in e for e in self.errors([target(category="misc")])))

    def test_bad_priority_is_an_error(self):
        self.assertTrue(any("priority" in e for e in self.errors([target(priority=0)])))

    def test_exe_must_be_lowercase(self):
        self.assertTrue(any("lowercase" in e for e in self.errors([target(exes=["Demo.exe"])])))

    def test_shared_exe_warns_but_does_not_fail(self):
        # AutoCAD's verticals genuinely all run acad.exe; that is a warning to record,
        # not a typo to reject.
        targets = [target(key="autocad", exes=["acad.exe"]), target(key="civil3d", exes=["acad.exe"])]
        self.assertEqual(self.errors(targets), [])
        self.assertTrue(any("acad.exe" in w and "civil3d" in w for w in self.warns(targets)))

    def test_empty_exes_is_allowed_for_unresolved_targets(self):
        self.assertEqual(self.errors([target(exes=[])]), [])


class Backlog(unittest.TestCase):
    def test_repo_backlog_is_structurally_clean(self):
        targets, _, _, _ = coverage.load(ROOT)
        self.assertEqual([m for s, m in coverage.problems(targets) if s == "error"], [])

    def test_backlog_exceeds_two_hundred_apps(self):
        targets, _, _, _ = coverage.load(ROOT)
        self.assertGreaterEqual(len(targets), 200)

    def test_every_packed_app_is_a_target(self):
        targets, _, packed, _ = coverage.load(ROOT)
        keys = {t["key"] for t in targets}
        self.assertEqual(sorted(packed - keys - {"windows"}), [],
                         "a bundled pack covers an app missing from the backlog")

    def test_adobe_and_autodesk_both_have_breadth(self):
        targets, _, _, _ = coverage.load(ROOT)
        vendors = {}
        for t in targets:
            vendors[t["vendor"]] = vendors.get(t["vendor"], 0) + 1
        self.assertGreaterEqual(vendors.get("Adobe", 0), 20, "Adobe suite is under-populated in the backlog")
        self.assertGreaterEqual(vendors.get("Autodesk", 0), 20, "Autodesk suite is under-populated in the backlog")


if __name__ == "__main__":
    unittest.main()
