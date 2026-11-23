"""Write KeyGlass lessons: short "how do I..." paths built ONLY from commands that already have a
checked explanation in packs/explain/<app>.json. GPT-5.6 Luna writes. An explicit independent
checker validates each lesson; without one, lessons are saved as ai-unreviewed.

  python tools/lesson_author.py --app autocad [--count 10] [--dry-run]
Output: packs/lessons/<app>.json (lessons marked "reviewed" or hand_edited are kept).
"""
import argparse, concurrent.futures as cf, json, os, re, sys, time

sys.path.insert(0, os.path.dirname(os.path.abspath(__file__)))
from doc_author import ROOT, api_key, atomic_json, chat  # noqa: E402

APPS = {
    "autocad": ("AutoCAD LT", "2D drafting: floor plans, site plans, details, layouts for printing"),
    "rhino": ("Rhino 8", "3D modelling: simple forms, surfaces, solids, architectural massing"),
    "photoshop": ("Adobe Photoshop", "photo editing: retouching, cutting things out, adjusting colour, simple layouts"),
}

WRITER_MODEL = "openai/gpt-5.6-luna"
CHECKER_MODEL = None

WRITER = """You write LESSONS for KeyGlass, a shortcut guide for complete beginners ("For Dummies", but modern and calm).
A lesson is a short real task ("Draw a simple floor plan", "Cut someone out of a photo") done in a few steps.
Program: {app} - used for {use}.
You get the ONLY commands you may use: id, title, what it does. Every step must use exactly one of these ids.
Write {count} lessons a beginner would actually want, from very first steps to a few next steps. Rules:
- 3 to 7 steps. Order must work in the real program. One command per step; a command may repeat.
- title: verb first, at most 45 characters. goal: one sentence, what you have at the end.
- say: at most 25 plain words, what to do in THIS task with that command (no option names you weren't given).
- level: "first steps" or "next steps".
- Never invent commands, menus, panels or options. If a task needs a command that isn't listed, pick another task.
Reply with JSON only: {{"lessons":[{{"id","title","goal","level","steps":[{{"command","say"}}]}}]}}
"""

FIXER = """You fix one beginner LESSON for {app} after a reviewer found a problem. Use ONLY the command ids given
(you may add, drop, reorder or repeat steps; 3 to 7 steps; each say at most 25 plain words; keep title verb-first).
If the task can't be done well with these commands, make the lesson smaller and honest (change title and goal to match).
Reply JSON only: {{"lesson": {{"id","title","goal","level","steps":[{{"command","say"}}]}}}}
"""

CHECKER = """You check a beginner LESSON for {app} against the explanations of the commands it uses (given).
Answer JSON only: {{"ok": true|false, "issue": "short reason or empty"}}.
ok=false if: the steps can't be done in this order, a step claims something the command explanation doesn't support,
the lesson needs a missing step to work, or the title/goal promises more than the steps deliver. Small wording is fine.
"""


def slug(s):
    return re.sub(r"[^a-z0-9]+", "-", s.lower()).strip("-")[:48]


def validate(lessons, entries):
    good, bad = [], []
    for l in lessons:
        steps = [s for s in (l.get("steps") or []) if isinstance(s, dict)]
        unknown = [s.get("command") for s in steps if s.get("command") not in entries]
        if not l.get("title") or not l.get("goal") or not 3 <= len(steps) <= 8 or unknown or any(not str(s.get("say", "")).strip() for s in steps):
            bad.append((l.get("title"), unknown or "shape")); continue
        good.append({"id": slug(l["title"]), "title": l["title"].strip()[:60], "goal": l["goal"].strip(),
                     "level": l.get("level") if l.get("level") in ("first steps", "next steps") else "first steps",
                     "steps": [{"command": s["command"], "say": str(s["say"]).strip()} for s in steps]})
    return good, bad


def main(argv=None):
    ap = argparse.ArgumentParser()
    ap.add_argument("--app", required=True, choices=sorted(APPS))
    ap.add_argument("--count", type=int, default=10)
    ap.add_argument("--writer", default=WRITER_MODEL)
    ap.add_argument("--checker", default=CHECKER_MODEL, help="independent checker model; omit to leave generated lessons ai-unreviewed")
    ap.add_argument("--dry-run", action="store_true")
    ap.add_argument("--add", action="store_true", help="keep checked lessons and write new, different ones")
    a = ap.parse_args(argv)
    name, use = APPS[a.app]
    with open(os.path.join(ROOT, "packs", "explain", f"{a.app}.json"), encoding="utf-8") as f:
        E = json.load(f)["entries"]
    ok = {k: e for k, e in E.items() if e.get("status") in ("ai-checked", "reviewed") and e.get("plain")}
    menu = [{"id": k, "title": e["title"], "does": e["plain"]} for k, e in sorted(ok.items())]
    out_p = os.path.join(ROOT, "packs", "lessons", f"{a.app}.json")
    old = json.load(open(out_p, encoding="utf-8")) if os.path.exists(out_p) else {"schema": 1, "app": a.app, "lessons": []}
    keep = [l for l in old["lessons"] if l.get("status") == "reviewed" or l.get("hand_edited") or (a.add and l.get("status") == "ai-checked")]
    print(f"{a.app}: {len(menu)} checked commands to build from; keeping {len(keep)} reviewed lessons")
    if a.dry_run:
        return 0
    key, t0 = api_key(), time.time()
    got, cost = chat(key, a.writer, WRITER.format(app=name, use=use, count=a.count), json.dumps({"commands": menu, "already_written_do_not_repeat": [l["title"] for l in keep]}, ensure_ascii=False), timeout=400, field="lessons")
    raw = got if isinstance(got, list) else []
    good, bad = validate(raw, ok)
    print(f"writer: {len(raw)} lessons, {len(good)} valid; rejected {bad}; ${cost:.3f}")

    def check(l):
        ctx = {s["command"]: {"title": ok[s["command"]]["title"], "does": ok[s["command"]]["plain"], "steps": ok[s["command"]].get("steps", [])} for s in l["steps"]}
        r, c = chat(key, a.checker, CHECKER.format(app=name), json.dumps({"lesson": l, "commands": ctx}, ensure_ascii=False), field=None)
        return l, (r if isinstance(r, dict) else {"ok": False, "issue": "checker gave no answer"}), c

    def fix(item):
        l, r = item
        ctx = {k: {"title": ok[k]["title"], "does": ok[k]["plain"]} for k in ok if k in {s["command"] for s in l["steps"]} or len(ok) <= 120}
        if len(ctx) < 40:  # give the fixer the whole command list when it's affordable, else the lesson's own + all titles
            ctx = {m["id"]: {"title": m["title"], "does": m["does"]} for m in menu}
        f, c = chat(key, a.writer, FIXER.format(app=name), json.dumps({"lesson": l, "problem": r.get("issue"), "commands": ctx}, ensure_ascii=False), field="lesson")
        fixed, _ = validate([f] if isinstance(f, dict) else [], ok)
        if not fixed:
            return l, r, c
        l2, r2, c2 = check(fixed[0])
        return (l2, r2, c + c2) if r2.get("ok") else (l, r, c + c2)

    ccost, lessons = 0.0, list(keep)
    have = {l["id"] for l in keep}
    if a.checker:
        with cf.ThreadPoolExecutor(3) as ex:
            first = list(ex.map(check, good))
            ccost += sum(c for _, _, c in first)
            passed = [(l, r) for l, r, _ in first if r.get("ok")]
            repaired = list(ex.map(fix, [(l, r) for l, r, _ in first if not r.get("ok")]))
            ccost += sum(c for _, _, c in repaired)
            print(f"check: {len(passed)} passed first time; repair fixed {sum(r.get('ok', False) for _, r, _ in repaired)} of {len(repaired)}")
            for l, r in passed + [(l, r) for l, r, _ in repaired]:
                if l["id"] in have: continue
                l["status"] = "ai-checked" if r.get("ok") else "ai-unreviewed"
                if not r.get("ok"): l["issue"] = str(r.get("issue") or "")[:200]
                lessons.append(l); have.add(l["id"])
    else:
        print("checker skipped: pass --checker <independent-model>; generated lessons will remain ai-unreviewed")
        for l in good:
            if l["id"] in have: continue
            l["status"] = "ai-unreviewed"
            l["issue"] = "No independent checker supplied."
            lessons.append(l); have.add(l["id"])
    os.makedirs(os.path.dirname(out_p), exist_ok=True)
    atomic_json(out_p, {"schema": 1, "app": a.app, "writer": a.writer, "checker": a.checker, "lessons": lessons})
    n_ok = sum(l.get("status") in ("ai-checked", "reviewed") for l in lessons)
    print(f"saved {len(lessons)} lessons ({n_ok} passed the check) to {os.path.relpath(out_p, ROOT)}; total ${cost + ccost:.3f}; {round(time.time() - t0)} s")
    return 0


if __name__ == "__main__":
    sys.exit(main())
