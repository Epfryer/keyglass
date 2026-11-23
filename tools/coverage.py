"""How much of the sourcing backlog actually ships.

packs/targets.json is the backlog: every app worth a pack, with vendor, category,
executable names and priority. The registry (packs/apps.json) says which of them
KeyGlass can recognise, and the bundled packs say which ones have content. This
reports the gap, so "200 apps" is a number with evidence behind it instead of a plan.

    python tools/coverage.py            # summary + next work
    python tools/coverage.py --pending   # every app still without a pack
"""
import json
import sys
from collections import Counter, defaultdict
from pathlib import Path

CATEGORIES = {"cad-bim", "3d", "graphics", "video", "audio", "dev",
              "office", "comms", "web", "os", "media", "utility",
              "construction", "structural"}


def load(root):
    root = Path(root)
    targets = json.loads((root / "packs" / "targets.json").read_text(encoding="utf-8"))["targets"]
    registry = json.loads((root / "packs" / "apps.json").read_text(encoding="utf-8"))["apps"]
    packed = set()
    pack_files = {}
    for path in sorted((root / "packs").glob("*.json")):
        if path.name in ("apps.json", "targets.json"):
            continue
        pack = json.loads(path.read_text(encoding="utf-8"))
        apps = pack.get("apps") or [pack.get("app")]
        for app in [a for a in apps if a]:
            packed.add(app)
        pack_files[path.name] = len(pack.get("bindings") or [])
    return targets, {a["key"] for a in registry}, packed, pack_files


def problems(targets):
    """Return (severity, message). 'error' breaks the backlog, 'warn' is a known trap.

    A shared exe is a warning, not an error: AutoCAD's verticals all run acad.exe and
    that is a fact about Autodesk, not a typo. It still has to be recorded, because the
    registry resolves an exe to exactly one app key and everything else becomes AutoCAD.
    """
    out = []
    seen = Counter(t["key"] for t in targets)
    for key, n in seen.items():
        if n > 1:
            out.append(("error", f"duplicate key {key!r} ({n} entries)"))
    for t in targets:
        if t.get("category") not in CATEGORIES:
            out.append(("error", f"{t.get('key')}: category {t.get('category')!r} not in {sorted(CATEGORIES)}"))
        if t.get("priority") not in (1, 2, 3):
            out.append(("error", f"{t.get('key')}: priority {t.get('priority')!r} must be 1, 2 or 3"))
        for exe in t.get("exes", []):
            if exe != exe.lower() or exe.strip() != exe:
                out.append(("error", f"{t.get('key')}: exe {exe!r} should be lowercase and trimmed"))
    owners = defaultdict(list)
    for t in targets:
        for exe in t.get("exes", []):
            owners[exe.strip().lower()].append(t["key"])
    for exe, keys in sorted(owners.items()):
        if len(keys) > 1:
            out.append(("warn", f"exe {exe!r} is claimed by {', '.join(sorted(keys))} — the registry can only resolve one, so this needs a product check at match time"))
    return out


def report(targets, registered, packed, pack_files):
    total = len(targets)
    have_pack = [t for t in targets if t["key"] in packed]
    recognised = [t for t in targets if t["key"] in registered]
    pending = [t for t in targets if t["key"] not in packed]
    lines = [
        f"targets      {total}",
        f"recognised   {len(recognised)}  (exe is mapped to an app key)",
        f"with pack    {len(have_pack)}  ({len(pack_files)} pack files, "
        f"{sum(pack_files.values())} bindings)",
        f"pending      {len(pending)}",
        "",
        "by vendor (packed / targets)",
    ]
    by_vendor = defaultdict(lambda: [0, 0])
    for t in targets:
        by_vendor[t["vendor"]][1] += 1
        if t["key"] in packed:
            by_vendor[t["vendor"]][0] += 1
    for vendor, (done, n) in sorted(by_vendor.items(), key=lambda kv: (-kv[1][1], kv[0])):
        if n >= 3:
            lines.append(f"  {vendor:<22} {done:>3} / {n}")
    lines += ["", "by category (packed / targets)"]
    by_cat = defaultdict(lambda: [0, 0])
    for t in targets:
        by_cat[t["category"]][1] += 1
        if t["key"] in packed:
            by_cat[t["category"]][0] += 1
    for cat, (done, n) in sorted(by_cat.items(), key=lambda kv: (-kv[1][1], kv[0])):
        lines.append(f"  {cat:<22} {done:>3} / {n}")
    return "\n".join(lines), pending


def main(argv):
    root = Path(argv[0]) if argv else Path(".")
    targets, registered, packed, pack_files = load(root)
    issues = problems(targets)
    text, pending = report(targets, registered, packed, pack_files)
    print(text)
    if "--pending" in argv or "-p" in argv:
        print("\npending:")
        for t in sorted(pending, key=lambda t: (t["priority"], t["vendor"], t["name"])):
            exes = ", ".join(t["exes"]) or "exe unknown"
            print(f"  p{t['priority']} {t['key']:<22} {t['vendor']:<20} {exes}")
    else:
        nextup = sorted(pending, key=lambda t: (t["priority"], t["vendor"], t["name"]))[:12]
        print("\nnext to source:")
        for t in nextup:
            print(f"  p{t['priority']} {t['key']:<22} {t['vendor']:<16} {t['category']}")
    errors = [m for s, m in issues if s == "error"]
    warns = [m for s, m in issues if s == "warn"]
    if errors:
        print("\nerrors:")
        for m in errors:
            print(f"  ! {m}")
    if warns:
        print("\nshared exes (needs a product check at match time):")
        for m in warns:
            print(f"  ~ {m}")
    return 1 if errors else 0


if __name__ == "__main__":
    sys.exit(main(sys.argv[1:]))
