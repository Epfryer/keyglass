"""Validate bundled shortcut packs before they ship.

Packs are compiled into the binary with include_str!, so the failure modes are silent:
a pack that is not listed in funclib.rs never loads, a pack for an unregistered app never
matches a window, and a duplicate trigger makes one shortcut unreachable. Nothing warns
you at runtime, and the guide just looks thin.

    python tools/check_packs.py          # exit 1 on any error
"""
import json
import re
import sys
from pathlib import Path

WINDOWS_KEY = "windows"  # virtual key: cross-app fallback pack, not a real app
MODIFIERS = {"ctrl", "alt", "shift", "win", "windows", "meta"}
KINDS = {"shortcut", "alias"}
# Data files that live beside the packs but are not packs themselves.
DATA_FILES = {"apps.json", "targets.json"}
BUNDLED = re.compile(r'include_str!\(\s*"[^"]*packs/([^"/]+\.json)"\s*\)')


def _load(path):
    with path.open(encoding="utf-8") as f:
        return json.load(f)


def _shortcut_problems(trigger):
    problems = []
    tokens = [t.strip() for t in trigger.split("+")]
    if any(not t for t in tokens):
        problems.append(f"empty token in {trigger!r}")
    seen = set()
    for t in tokens:
        low = t.lower()
        if low in seen:
            problems.append(f"repeated token {t!r} in {trigger!r}")
        seen.add(low)
    # Bare keys are legitimate: Photoshop tools are V/B/M, AutoCAD has F3/ESC.
    for t in tokens[:-1]:
        if t.lower() not in MODIFIERS:
            problems.append(f"{t!r} is not a modifier in {trigger!r}")
    if tokens and tokens[-1].lower() in MODIFIERS:
        problems.append(f"{trigger!r} ends in a modifier, no key")
    return problems


def check(root="."):
    """Return a list of (severity, message). severity is 'error' or 'warn'."""
    root = Path(root)
    packs_dir = root / "packs"
    out = []

    registry_path = packs_dir / "apps.json"
    if not registry_path.exists():
        return [("error", "packs/apps.json is missing")]
    registered = {a["key"] for a in _load(registry_path).get("apps", [])}
    claimed_pack = {a["key"] for a in _load(registry_path).get("apps", []) if "pack" in a.get("sources", [])}

    funclib = root / "src-tauri" / "src" / "funclib.rs"
    included = set(BUNDLED.findall(funclib.read_text(encoding="utf-8"))) if funclib.exists() else set()
    on_disk = {p.name for p in packs_dir.glob("*.json") if p.name not in DATA_FILES}
    if funclib.exists():
        for name in sorted(on_disk - included):
            out.append(("error", f"packs/{name} is not listed in funclib.rs include_str!, so it never loads"))
        for name in sorted(included - on_disk):
            out.append(("error", f"funclib.rs includes packs/{name}, which does not exist"))

    covered = set()
    for path in sorted(packs_dir.glob("*.json")):
        if path.name in DATA_FILES:
            continue
        name = f"packs/{path.name}"
        try:
            pack = _load(path)
        except ValueError as e:
            out.append(("error", f"{name}: invalid JSON ({e})"))
            continue

        for field in ("schema", "id", "name", "version", "author", "bindings"):
            if field not in pack:
                out.append(("error", f"{name}: missing {field!r}"))
        if pack.get("schema") not in (1, 2):
            out.append(("error", f"{name}: schema {pack.get('schema')!r}, expected 1 or 2"))

        apps = pack.get("apps") or [pack.get("app")]
        if not any(apps):
            out.append(("error", f"{name}: no app/apps"))
        for app in [a for a in apps if a]:
            if app != WINDOWS_KEY and app not in registered:
                out.append(("error", f"{name}: app {app!r} is not registered in apps.json"))
            if app != WINDOWS_KEY:
                covered.add(app)

        bindings = pack.get("bindings") or []
        if not bindings:
            out.append(("error", f"{name}: no bindings"))
        seen = set()
        for i, b in enumerate(bindings):
            where = f"{name}[{i}]"
            kind = b.get("kind")
            trigger = (b.get("trigger") or "").strip()
            if kind not in KINDS:
                out.append(("error", f"{where}: kind {kind!r} not in {sorted(KINDS)}"))
            if not trigger:
                out.append(("error", f"{where}: empty trigger"))
            if not (b.get("command") or "").strip():
                out.append(("error", f"{where}: empty command"))
            if not (b.get("description") or "").strip():
                out.append(("warn", f"{where}: no description, the guide will look bare"))
            key = (kind, trigger.lower())
            if key in seen:
                out.append(("error", f"{where}: duplicate {kind} {trigger!r} — the later binding is unreachable"))
            seen.add(key)
            if kind == "shortcut" and trigger:
                for p in _shortcut_problems(trigger):
                    out.append(("error", f"{where}: {p}"))
            if kind == "alias":
                if "+" in trigger:
                    out.append(("error", f"{where}: alias {trigger!r} contains '+'"))
                if len(trigger) > 12:
                    out.append(("warn", f"{where}: alias {trigger!r} is longer than 12 characters"))

    for app in sorted(claimed_pack - covered):
        out.append(("error", f"apps.json says {app!r} has a pack source, but no pack covers it"))
    return out


def main(argv):
    errors = [m for s, m in check(argv[1] if len(argv) > 1 else ".") if s == "error"]
    for msg in errors:
        print(f"error: {msg}")
    print(f"{'FAIL' if errors else 'OK'} — {len(errors)} error(s)")
    return 1 if errors else 0


if __name__ == "__main__":
    sys.exit(main(sys.argv))
