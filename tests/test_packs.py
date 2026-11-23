import json
import shutil
import sys
import tempfile
import unittest
from pathlib import Path

ROOT = Path(__file__).resolve().parents[1]
sys.path.insert(0, str(ROOT / "tools"))
import check_packs  # noqa: E402


def _fixture(root, pack, registry=None, funclib_packs=("demo.json",)):
    packs = root / "packs"
    packs.mkdir(parents=True, exist_ok=True)
    registry = registry if registry is not None else {"schema": 1, "apps": [
        {"key": "demo", "name": "Demo", "exes": ["demo.exe"], "sources": ["pack"]}]}
    (packs / "apps.json").write_text(json.dumps(registry), encoding="utf-8")
    (packs / "demo.json").write_text(json.dumps(pack), encoding="utf-8")
    src = root / "src-tauri" / "src"
    src.mkdir(parents=True, exist_ok=True)
    includes = "\n".join(f'const X: &str = include_str!("../../packs/{n}");' for n in funclib_packs)
    (src / "funclib.rs").write_text(includes, encoding="utf-8")


def _pack(**over):
    p = {"schema": 1, "id": "demo", "app": "demo", "name": "Demo pack", "version": "0.1.0",
         "author": "D.EF", "bindings": [
             {"kind": "shortcut", "trigger": "Ctrl+S", "command": "Save", "description": "Save"}]}
    p.update(over)
    return p


class CheckPacks(unittest.TestCase):
    def setUp(self):
        self.dir = Path(tempfile.mkdtemp())
        self.addCleanup(shutil.rmtree, self.dir, ignore_errors=True)

    def errors(self):
        return [m for s, m in check_packs.check(self.dir) if s == "error"]

    def test_valid_pack_passes(self):
        _fixture(self.dir, _pack())
        self.assertEqual(self.errors(), [])

    def test_pack_not_listed_in_funclib_never_loads(self):
        _fixture(self.dir, _pack(), funclib_packs=())
        self.assertTrue(any("never loads" in e for e in self.errors()), self.errors())

    def test_pack_for_unregistered_app(self):
        _fixture(self.dir, _pack(app="ghost"))
        self.assertTrue(any("not registered" in e for e in self.errors()), self.errors())

    def test_registry_claims_pack_that_does_not_exist(self):
        registry = {"schema": 1, "apps": [
            {"key": "demo", "name": "Demo", "exes": ["demo.exe"], "sources": ["pack"]},
            {"key": "vscode", "name": "VS Code", "exes": ["code.exe"], "sources": ["pack"]}]}
        _fixture(self.dir, _pack(), registry=registry)
        self.assertTrue(any("vscode" in e and "no pack covers" in e for e in self.errors()), self.errors())

    def test_duplicate_trigger_makes_one_unreachable(self):
        bindings = [{"kind": "shortcut", "trigger": "Ctrl+S", "command": "A", "description": "a"},
                    {"kind": "shortcut", "trigger": "ctrl+s", "command": "B", "description": "b"}]
        _fixture(self.dir, _pack(bindings=bindings))
        self.assertTrue(any("duplicate" in e for e in self.errors()), self.errors())

    def test_bad_shortcut_shapes(self):
        # Bare keys such as V, F3, ESC are valid; only malformed shapes fail.
        for trigger in ["Ctrl+", "Ctrl+Ctrl+S", "S+Ctrl", "Ctrl+Shift+", "Ctrl++S"]:
            with self.subTest(trigger=trigger):
                _fixture(self.dir, _pack(bindings=[
                    {"kind": "shortcut", "trigger": trigger, "command": "X", "description": "x"}]))
                self.assertTrue(self.errors(), f"{trigger!r} should fail")

    def test_bare_key_shortcuts_are_valid(self):
        for trigger in ["V", "F3", "ESC", "["]:
            with self.subTest(trigger=trigger):
                _fixture(self.dir, _pack(bindings=[
                    {"kind": "shortcut", "trigger": trigger, "command": "X", "description": "x"}]))
                self.assertEqual(self.errors(), [], f"{trigger!r} should pass")

    def test_alias_with_modifier_is_rejected(self):
        _fixture(self.dir, _pack(bindings=[
            {"kind": "alias", "trigger": "Ctrl+L", "command": "Line", "description": "x"}]))
        self.assertTrue(any("contains '+'" in e for e in self.errors()), self.errors())

    def test_windows_fallback_key_is_allowed_unregistered(self):
        registry = {"schema": 1, "apps": [
            {"key": "demo", "name": "Demo", "exes": ["demo.exe"], "sources": ["uia"]}]}
        _fixture(self.dir, _pack(app="windows", id="windows-common"), registry=registry)
        self.assertEqual(self.errors(), [])

    def test_repo_packs_are_clean(self):
        self.assertEqual([m for s, m in check_packs.check(ROOT) if s == "error"], [])


if __name__ == "__main__":
    unittest.main()
