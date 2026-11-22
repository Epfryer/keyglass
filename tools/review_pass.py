"""Second-AI review of explanations and lessons that are still "ai-unreviewed".

usage:
  python tools/review_pass.py [--reviewer openai/gpt-5.6-terra] [--dry-run] [--max-calls 80] [--max-cost 2]
  python tools/review_pass.py --apply-only        (reuse the saved verdicts, no API calls)

A reviewer model from a DIFFERENT family than the writer (openai/gpt-5.6-luna) and the first checker
(anthropic/claude-haiku-5.5) reads each item next to its official source and says agree | disagree.
  agree    -> status "ai-checked" + "review": "second-model <model> <date>" (lessons: shown in the app)
  disagree -> left "ai-unreviewed" and listed in docs/review-disagreements.md for a human.
Sources: Rhino = docs.mcneel.com (cache packs/explain/sources/rhino-docs.json + live pages for each command
word), Photoshop = archived Adobe pages (sources/photoshop-*.json), Windows = Microsoft's shortcut page.
Key: OPENROUTER_API_KEY env or Hermes .env (via doc_author.api_key). Never printed.
Raw verdicts are saved to the Hermes scratch dir (not the repo) so --apply-only can rebuild the outputs.
"""
import argparse, concurrent.futures as cf, datetime, json, os, re, sys, urllib.request

HERE = os.path.dirname(os.path.abspath(__file__))
sys.path.insert(0, HERE)
import doc_author as da  # noqa: E402

ROOT = da.ROOT
TODAY = "2026-11-22"
MS_URL = "https://support.microsoft.com/en-us/windows/keyboard-shortcuts-in-windows-dcc61a57-8ff0-cffe-9796-cb9706c75eec"
PACKS = {"photoshop": "photoshop-default", "rhino": "rhino-default", "windows": "windows-common", "autocad": "autocad-default"}
APP_NAMES = {"photoshop": "Adobe Photoshop (Windows)", "rhino": "Rhino 8 (Windows)", "windows": "Windows 11 (works in most apps)",
             "autocad": "AutoCAD LT"}
SCRATCH = os.environ.get("TMPDIR") or os.path.join(os.environ.get("LOCALAPPDATA", ""), "hermes", "cache", "scratch")
VERDICTS = os.path.join(SCRATCH, "keyglass_review_verdicts.json")

REVIEWER = """You are an independent second reviewer for KeyGlass, an app that teaches keyboard shortcuts to complete beginners.
Each item is beginner help text for one shortcut/command (or a short lesson), plus the OFFICIAL documentation it must match.
For every item decide:
- agree: every claim (what the key/command does, the steps, the tip, AND the shortcut itself) is supported by the official text
  (or, for basic Windows behaviour, by the Microsoft page), nothing important is wrong or misleading, and a beginner pressing that
  key would get what the text promises. Plain-language simplification is fine. Text that says "not documented" or describes a
  DIFFERENT command than the item id/shortcut is NOT fine.
- disagree: anything unsupported, contradicted, describing the wrong command, wrong for the given shortcut, or confusing for a beginner.
For lessons: agree only if a beginner can complete the goal by following the steps in order, and each step matches the
explanation of the command it uses; consider the earlier automatic flag ("issue") and say whether it still applies.
Return strict JSON {"items":[{"id","verdict":"agree"|"disagree","reason":"<= 30 words","quote":"short exact quote from the
official text backing your verdict (empty if none)","fix":"if disagree: the corrected beginner text (title / plain / steps / tip
as needed, or the lesson change), <= 60 words; empty if agree"}]}. One entry per input id, same ids."""


# ---------- budget-guarded API ----------
CALLS = {"n": 0, "cost": 0.0}
_real_urlopen = urllib.request.urlopen


class Budget(Exception):
    pass


def _counting_urlopen(req, *a, **k):
    url = req.full_url if hasattr(req, "full_url") else str(req)
    if url.startswith(da.OR):
        if CALLS["n"] >= LIMITS["calls"] or CALLS["cost"] >= LIMITS["cost"]:
            raise Budget(f"budget reached ({CALLS['n']} calls, ${CALLS['cost']:.3f})")
        CALLS["n"] += 1  # every HTTP attempt counts, retries included
    return _real_urlopen(req, *a, **k)


LIMITS = {"calls": 80, "cost": 2.0}
da.urllib.request.urlopen = _counting_urlopen


# ---------- data ----------
def load(p):
    return json.load(open(p, encoding="utf-8"))


def save(p, data, indent):
    """Same style as the existing files: UTF-8, LF, given indent, no trailing newline."""
    tmp = p + ".tmp"
    with open(tmp, "w", encoding="utf-8", newline="\n") as f:
        f.write(json.dumps(data, indent=indent, ensure_ascii=False))
    os.replace(tmp, p)


def indent_of(p):
    m = re.search(r"\n( +)\"", open(p, encoding="utf-8").read())
    return len(m.group(1)) if m else 2


def triggers(app):
    p = os.path.join(ROOT, "packs", PACKS[app] + ".json")
    out = {}
    if os.path.exists(p):
        for b in load(p)["bindings"]:
            out.setdefault(da.explain_id(b["command"]), []).append(f"{b['trigger']} ({b.get('kind', 'shortcut')}, macro '{b['command']}')")
    return out


_rh_cache = {}


def rhino_page(word):
    if word not in _rh_cache:
        try:
            _rh_cache[word] = da.rhino_doc(word)
        except Exception:
            _rh_cache[word] = None
    return _rh_cache[word]


def rhino_source(k, cached):
    parts = []
    if cached.get(k):
        parts.append(f"OFFICIAL McNeel page cited by the item ({cached[k]['url']}):\n{cached[k]['text'][:4000]}")
    words = [w for w in k.split() if w not in ("toggle",)]
    if k.startswith("maximize ") and k.endswith(" viewport"):
        words = ["setmaximizedviewport", "maxviewport"]
    for w in dict.fromkeys(words):
        d = rhino_page(w)
        if d and not (cached.get(k) and d["url"] == cached[k]["url"]):
            parts.append(f"OFFICIAL McNeel page for '{w}' ({d['url']}):\n{d['text'][:1800]}")
    return "\n\n".join(parts)


def photoshop_source(k, cached):
    d = cached.get(k)
    if not d:
        try:
            d = da.photoshop_doc(k)
        except Exception:
            d = None
    return f"OFFICIAL Adobe help (archived) '{d['title']}' {d['url']}:\n{d['text'][:7000]}" if d else ""


_ms = None


def windows_source():
    global _ms
    if _ms is None:
        _ms = da.text_of(da.get(MS_URL))
    return f"OFFICIAL Microsoft page {MS_URL}:\n{_ms[:40000]}"


def explain_items(app):
    p = os.path.join(ROOT, "packs", "explain", f"{app}.json")
    E = load(p)
    trig = triggers(app)
    cached = {}
    sp = os.path.join(ROOT, "packs", "explain", "sources", f"{app}-docs.json")
    if os.path.exists(sp):
        cached = load(sp)
    items = []
    for k, e in E["entries"].items():
        if e.get("status") != "ai-unreviewed":
            continue
        text = {f: e.get(f) for f in ("title", "plain", "steps", "tip") if e.get(f)}
        if app == "rhino":
            src = rhino_source(k, cached)
        elif app == "photoshop":
            src = photoshop_source(k, cached)
        else:
            src = ""  # windows: shared page, sent once per batch
        items.append({"id": k, "app": APP_NAMES[app],
                      "shortcut": trig.get(k) or "no default shortcut (a typed alias / user macro with these command words)",
                      "TEXT": text, "earlier_flag": e.get("issue", ""), "SOURCE": src})
    return items


def lesson_items():
    out = []
    for app in ("autocad", "rhino", "photoshop"):
        L = load(os.path.join(ROOT, "packs", "lessons", f"{app}.json"))
        E = load(os.path.join(ROOT, "packs", "explain", f"{app}.json"))["entries"]
        sp = os.path.join(ROOT, "packs", "explain", "sources", f"{app}-docs.json")
        docs = load(sp) if os.path.exists(sp) else {}
        trig = triggers(app)
        for l in L["lessons"]:
            if l.get("status") != "ai-unreviewed":
                continue
            expl = {}
            for s in l["steps"]:
                c = s["command"]
                e = E.get(c, {})
                expl[c] = {"shortcut": trig.get(c), **{f: e.get(f) for f in ("title", "plain", "steps", "tip", "source") if e.get(f)},
                           "official_doc_excerpt": (docs.get(c) or {}).get("text", "")[:1500]}
            out.append({"id": f"{app}:{l['id']}", "app": APP_NAMES[app],
                        "LESSON": {f: l.get(f) for f in ("title", "goal", "level", "steps")},
                        "earlier_flag": l.get("issue", ""), "STEP_EXPLANATIONS": expl})
    return out


# ---------- review ----------
def review(key, model, batch, shared=""):
    user = (shared + "\n\n" if shared else "") + json.dumps({"items": batch}, ensure_ascii=False)
    got, cost = da.chat(key, model, REVIEWER, user, timeout=300)
    CALLS["cost"] += cost
    return {g["id"]: g for g in got if isinstance(g, dict) and g.get("id")}


def run(a):
    groups = {"photoshop": explain_items("photoshop"), "rhino": explain_items("rhino"), "windows": explain_items("windows"),
              "lessons": lesson_items()}
    for g, it in groups.items():
        print(f"{g}: {len(it)} items, {sum(len(json.dumps(x, ensure_ascii=False)) for x in it)} chars")
    if a.dry_run:
        print("dry run: no model calls."); return {}
    key = da.api_key()
    jobs = []
    for g, its, per in (("photoshop", groups["photoshop"], 3), ("rhino", groups["rhino"], 4), ("windows", groups["windows"], 11),
                        ("lessons", groups["lessons"], 2)):
        shared = windows_source() if g == "windows" else ""
        for i in range(0, len(its), per):
            jobs.append((g, its[i:i + per], shared))
    verdicts = load(VERDICTS) if os.path.exists(VERDICTS) and a.resume else {}
    jobs = [j for j in jobs if any(f"{j[0]}/{x['id']}" not in verdicts for x in j[1])]
    print(f"{len(jobs)} review calls planned with {a.reviewer}")

    def do(job):
        g, b, shared = job
        try:
            return g, b, review(key, a.reviewer, b, shared)
        except Budget as e:
            print("STOP:", e); return g, b, {}
        except Exception as e:  # leave the batch unreviewed, keep going
            print(f"{g}: batch failed ({type(e).__name__})"); return g, b, {}

    with cf.ThreadPoolExecutor(3) as ex:  # ~20 req/min limit; chat() retries 429 with backoff
        for g, b, got in ex.map(do, jobs):
            for x in b:
                if x["id"] in got:
                    v = got[x["id"]]
                    verdicts[f"{g}/{x['id']}"] = {"verdict": str(v.get("verdict", "")).lower().strip(), "reason": v.get("reason", ""),
                                                  "quote": v.get("quote", ""), "fix": v.get("fix", ""), "model": a.reviewer}
    os.makedirs(SCRATCH, exist_ok=True)
    with open(VERDICTS, "w", encoding="utf-8") as f:
        json.dump(verdicts, f, indent=1, ensure_ascii=False)
    print(f"reviewed {len(verdicts)}; {CALLS['n']} API calls, ${CALLS['cost']:.3f}")
    return verdicts


# ---------- apply + report ----------
def cell(s):
    if isinstance(s, (list, tuple)):
        s = " → ".join(str(x) for x in s)
    if isinstance(s, dict):
        s = "; ".join(f"{k}: {cell(v)}" for k, v in s.items() if v)
    return str(s or "").replace("|", "\\|").replace("\n", " ").strip()


def apply(verdicts):
    stamp = lambda m: f"second-model {m} {TODAY}"
    counts, rows = {}, {}
    for app in ("photoshop", "rhino", "windows"):
        p = os.path.join(ROOT, "packs", "explain", f"{app}.json")
        ind, E = indent_of(p), load(p)
        c = counts.setdefault(app, {"agree": 0, "disagree": 0, "unreviewed": 0})
        for k, e in E["entries"].items():
            if e.get("status") != "ai-unreviewed":
                continue
            v = verdicts.get(f"{app}/{k}")
            if not v or v["verdict"] not in ("agree", "disagree"):
                c["unreviewed"] += 1; continue
            if v["verdict"] == "agree":
                e["status"] = "ai-checked"; e["review"] = stamp(v["model"]); c["agree"] += 1
            else:
                c["disagree"] += 1
                cur = f"**{e.get('title')}**: {e.get('plain')}" + (f" Steps: {cell(e.get('steps'))}" if e.get("steps") else "") + (f" Tip: {e.get('tip')}" if e.get("tip") else "")
                rows.setdefault(app, []).append((k, cur, v))
        save(p, E, ind)
    for app in ("autocad", "rhino", "photoshop"):
        p = os.path.join(ROOT, "packs", "lessons", f"{app}.json")
        ind, L = indent_of(p), load(p)
        c = counts.setdefault(f"lessons ({app})", {"agree": 0, "disagree": 0, "unreviewed": 0})
        for l in L["lessons"]:
            if l.get("status") != "ai-unreviewed":
                continue
            v = verdicts.get(f"lessons/{app}:{l['id']}")
            if not v or v["verdict"] not in ("agree", "disagree"):
                c["unreviewed"] += 1; continue
            if v["verdict"] == "agree":
                l["status"] = "ai-checked"; l["review"] = stamp(v["model"]); c["agree"] += 1  # shown by lessonsFor()
            else:
                c["disagree"] += 1
                cur = f"**{l['title']}**: " + " → ".join(f"{s['say']} (`{s['command']}`)" for s in l["steps"])
                rows.setdefault(f"lessons ({app})", []).append((l["id"], cur, v))
        save(p, L, ind)
    model = next((v["model"] for v in verdicts.values()), "?")
    md = ["# Second-AI review: disagreements only", "",
          f"A second AI ({model}, a different model from the writer GPT-5.6 Luna) re-read each not-yet-checked explanation "
          f"and lesson next to its official help page on {TODAY}. Everything it agreed with is now marked ai-checked. "
          "The items below are the ones it disagreed with: they stay hidden/flagged until you pick one box.", "",
          "Tick **Accept fix** (use the suggestion) or **Keep current** (the reviewer is wrong).", ""]
    for app, rs in rows.items():
        md += [f"## {app.capitalize()} ({len(rs)})", "",
               "| Item | Now says | What's wrong (official text) | Suggested fix | Your call |", "|---|---|---|---|---|"]
        for k, cur, v in rs:
            why = cell(v["reason"]) + (f" Source: “{cell(v['quote']).strip(chr(34) + '“”')}”" if v.get("quote") else "")
            md.append(f"| `{k}` | {cell(cur)} | {why} | {cell(v['fix'])} | ☐ Accept fix<br>☐ Keep current |")
        md.append("")
    if not rows:
        md.append("No disagreements.")
    with open(os.path.join(ROOT, "docs", "review-disagreements.md"), "w", encoding="utf-8", newline="\n") as f:
        f.write("\n".join(md).rstrip() + "\n")
    return counts


def main(argv=None):
    ap = argparse.ArgumentParser()
    ap.add_argument("--reviewer", default="openai/gpt-5.6-terra")
    ap.add_argument("--max-calls", type=int, default=80)
    ap.add_argument("--max-cost", type=float, default=2.0)
    ap.add_argument("--dry-run", action="store_true")
    ap.add_argument("--resume", action="store_true", help="keep saved verdicts and only review the missing items")
    ap.add_argument("--apply-only", action="store_true")
    a = ap.parse_args(argv)
    if a.reviewer.startswith("openai/gpt-5.6-luna") or a.reviewer.startswith("anthropic/"):
        sys.exit("Pick a reviewer different from the writer (gpt-5.6-luna) and the first checker (Claude).")
    LIMITS.update(calls=a.max_calls, cost=a.max_cost)
    verdicts = load(VERDICTS) if a.apply_only else run(a)
    if a.dry_run:
        return 0
    counts = apply(verdicts)
    for g, c in counts.items():
        print(f"{g}: {c['agree']} agreed, {c['disagree']} disagreed, {c['unreviewed']} not reviewed")
    print(f"API calls {CALLS['n']}, cost ${CALLS['cost']:.3f}")
    return 0


if __name__ == "__main__":
    sys.exit(main())
