"""Write beginner explanations from OFFICIAL docs, then fact-check them with a second model.

usage:
  python tools/doc_author.py --app autocad [--only-status rules] [--limit N] [--dry-run]
      [--writer openai/gpt-5.6-luna] [--checker anthropic/claude-haiku-5.5]

Steps per command:
  1. Find its official Autodesk help page (AutoCAD LT 2026 help, then full AutoCAD) and cache the text in
     packs/explain/sources/<app>-docs.json (free, no key needed).
  2. Writer model writes title / plain / steps / tip / kind / topic from that text only.
  3. Checker model compares the answer with the source and lists anything unsupported.
  4. Saved to packs/explain/<app>.json: "ai-checked" if source-backed and the checker found nothing,
     otherwise "ai-unreviewed" with the reason in "issue". "reviewed" and "hand_edited" entries are never touched.
     Commands with no official page are left as they are and listed at the end.
Model choice: see docs/explanations.md (benchmark). Key: OPENROUTER_API_KEY env or Hermes .env. Never printed.
Only AutoCAD has a doc source so far.
"""
import argparse, concurrent.futures as cf, html, json, os, re, sys, time, urllib.parse, urllib.request, urllib.error

HERE = os.path.dirname(os.path.abspath(__file__))
ROOT = os.path.dirname(HERE)
OR = "https://openrouter.ai/api/v1"
TOPICS = ["Files & saving", "Undo, copy & paste", "Picking things", "Looking around", "Drawing", "Changing shapes",
          "Moving & arranging", "Show, hide & lock", "Layers & groups", "Measuring & notes", "Drawing helpers",
          "Painting & touch-up", "Color & light", "Panels & help", "Other"]

WRITER = f"""You write the explanations in KeyGlass, a shortcut guide for complete beginners ("For Dummies", but modern and calm).
For each AutoCAD LT command or setting you get the OFFICIAL documentation text. Use ONLY facts from that text; never add facts,
shortcuts, defaults or history that the text does not state. Write for someone who has never used CAD: no jargon, or explain it in 3 words.
Return strict JSON {{"items":[{{"id","kind","title","plain","steps","tip","topic","basis","issue"}}]}}:
- kind: "command", "setting" (a system variable you switch/set), "panel" (opens/closes a palette), or "obsolete" (removed).
- title: <= 40 chars, verb-first plain name, e.g. "Round a corner".
- plain: ONE sentence, <= 25 words: what it does and why you'd want it.
- steps: 0-4 short imperative lines of what happens AFTER typing it, following the real prompts in the doc. For settings: what values mean.
- tip: ONE short "good to know" (<= 25 words) stated in the doc: default value, a gotcha, or a faster way. Empty string if none.
- topic: one of {TOPICS}.
- basis: "docs" if the doc covers it, "guess" if the doc is about something else.
- issue: empty, or a short note for the human reviewer about a real doubt. Do NOT mention AutoCAD vs AutoCAD LT; that is tracked separately.
"""

CHECKER = """You fact-check beginner help text against its SOURCE (official documentation). For each item, list every statement in
title/plain/steps/tip that the SOURCE does not support or contradicts. Wording simplifications are fine; new facts are not.
Return strict JSON {"items":[{"id","ok":true|false,"problems":"<= 20 words, empty if ok"}]}"""


def api_key():
    k = os.environ.get("OPENROUTER_API_KEY")
    if k: return k
    env = os.path.expandvars(r"%LOCALAPPDATA%\hermes\.env")
    if os.path.exists(env):
        for l in open(env, encoding="utf-8"):
            if l.startswith("OPENROUTER_API_KEY="): return l.split("=", 1)[1].strip().strip('"')
    sys.exit("No OPENROUTER_API_KEY found.")


def get(u, timeout=30):
    return urllib.request.urlopen(urllib.request.Request(u, headers={"User-Agent": "Mozilla/5.0 KeyGlass"}), timeout=timeout).read().decode("utf-8", "replace")


def text_of(h):
    h = re.sub(r"(?is)<(script|style|head).*?</\1>", " ", h)
    h = re.sub(r"(?i)<br\s*/?>|</(p|li|h\d|tr|div|dt|dd)>", "\n", h)
    t = html.unescape(re.sub(r"<[^>]+>", " ", h))
    t = re.sub(r"[ \t]+", " ", t)
    return re.sub(r"\n\s*\n+", "\n", t).strip()


def autocad_doc(cid):
    """Official help page for an AutoCAD command or system variable, or None.
    Search '<WORD> (Command)' / '<WORD> (System Variable)': a bare word ranks the reference page too low."""
    word = cid.split()[0]
    for p, v in (("ACDLT", "2026"), ("ACD", "2026")):
        for q in (f"{word.upper()} (Command)", f"{word.upper()} (System Variable)"):
            try:
                d = json.loads(get("https://beehive.autodesk.com/community/service/rest/cloudhelp/resource/cloudhelpchannel/search/"
                                   f"?origin=upi&p={p}&v={v}&l=ENU&maxresults=40&q={urllib.parse.quote(q)}&source=CloudHelp"))
            except Exception:
                continue
            items = d.get("entries", {}).get("item", []) if isinstance(d.get("entries"), dict) else []
            hits = [it for it in items if (m := re.match(r"^(-?)([A-Z0-9_]+)\s*\((Command|System Variable)\)", it.get("title", ""))) and m.group(2).lower() == word.lower()]
            hits.sort(key=lambda it: it["title"].startswith("-"))  # dialog version before the command-line (-) version
            if hits:
                it = hits[0]
                try:
                    return {"title": it["title"] + ("" if p == "ACDLT" else " [full AutoCAD doc]"), "url": it["url"], "text": text_of(get(it["url"]))[:15000]}
                except Exception:
                    return None
    return None


def chat(key, model, system, user, timeout=240):
    body = {"model": model, "temperature": 0.2, "response_format": {"type": "json_object"},
            "messages": [{"role": "system", "content": system}, {"role": "user", "content": user}]}
    req = urllib.request.Request(OR + "/chat/completions", data=json.dumps(body).encode(),
                                 headers={"Authorization": "Bearer " + key, "Content-Type": "application/json"})
    for attempt in range(6):
        try:
            r = json.loads(urllib.request.urlopen(req, timeout=timeout).read())
            break
        except urllib.error.HTTPError as e:
            if e.code not in (429, 500, 502, 503) or attempt == 5: raise
            time.sleep(2 ** attempt + 1)
        except (urllib.error.URLError, TimeoutError):
            if attempt == 5: raise
            time.sleep(2 ** attempt + 1)
    c = (r["choices"][0]["message"].get("content") or "").strip()
    m = re.search(r"(?s)\{.*\}", c)
    return (json.loads(m.group(0)).get("items", []) if m else []), float(r.get("usage", {}).get("cost") or 0)


def atomic_json(path, data):
    tmp = path + ".tmp"
    with open(tmp, "w", encoding="utf-8", newline="\n") as f:
        json.dump(data, f, indent=2, ensure_ascii=False)
    os.replace(tmp, path)


def main(argv=None):
    ap = argparse.ArgumentParser()
    ap.add_argument("--app", default="autocad")
    ap.add_argument("--only-status", default="rules", help="which entries to (re)write: rules | flagged | ai-unreviewed | doc-author (redo this tool's own output) | all")
    ap.add_argument("--limit", type=int, default=0)
    ap.add_argument("--writer", default="openai/gpt-5.6-luna")
    ap.add_argument("--checker", default="anthropic/claude-haiku-5.5")
    ap.add_argument("--context-chars", type=int, default=3000, help="how much of each doc page the writer sees")
    ap.add_argument("--dry-run", action="store_true")
    a = ap.parse_args(argv)
    if a.app != "autocad":
        sys.exit("Only AutoCAD has an official doc source so far.")
    path = os.path.join(ROOT, "packs", "explain", f"{a.app}.json")
    srcp = os.path.join(ROOT, "packs", "explain", "sources", f"{a.app}-docs.json")
    E = json.load(open(path, encoding="utf-8"))
    docs = json.load(open(srcp, encoding="utf-8")) if os.path.exists(srcp) else {}
    todo = [k for k, e in E["entries"].items() if e.get("status") != "reviewed" and not e.get("hand_edited") and (a.only_status == "all" or e.get("status") == a.only_status
            or (a.only_status == "doc-author" and e.get("writer"))
            or (a.only_status == "flagged" and e.get("status") == "ai-unreviewed"))]
    if a.limit: todo = todo[:a.limit]
    print(f"{a.app}: {len(todo)} entries to write")

    t0 = time.time()
    # retry earlier misses; refetch pages cached shorter than the context we now want
    need = [k for k in todo if not docs.get(k) or (len(docs[k].get("text", "")) in (3500,) and a.context_chars > 3000)]
    with cf.ThreadPoolExecutor(8) as ex:
        for k, d in zip(need, ex.map(autocad_doc, need)):
            docs[k] = d
    os.makedirs(os.path.dirname(srcp), exist_ok=True)
    atomic_json(srcp, docs)
    have = [k for k in todo if docs.get(k)]
    nodoc = [k for k in todo if not docs.get(k)]
    print(f"docs: {len(have)} found, {len(nodoc)} without an official page ({round(time.time() - t0)} s)")
    if a.dry_run:
        print("dry run: no model calls."); return 0

    key = api_key()
    payload = {k: {"id": k, "context": f"OFFICIAL DOC '{docs[k]['title']}' {docs[k]['url']}:\n{docs[k]['text'][:a.context_chars]}"} for k in have}
    per = 10 if a.context_chars <= 3000 else 4
    batches = [have[i:i + per] for i in range(0, len(have), per)]
    cost = 0.0
    def write(b):
        return chat(key, a.writer, WRITER, json.dumps({"items": [payload[k] for k in b]}, ensure_ascii=False))
    out = {}
    with cf.ThreadPoolExecutor(3) as ex:
        for got, c in ex.map(write, batches):
            cost += c
            for it in got:
                if isinstance(it, dict) and it.get("id") in payload: out[it["id"]] = it
    print(f"writer {a.writer}: {len(out)}/{len(have)} written, ${cost:.3f}")

    def check(b):
        items = [{"id": k, "SOURCE": payload[k]["context"], "ANSWER": {f: out[k].get(f) for f in ("title", "plain", "steps", "tip")}} for k in b if k in out]
        return chat(key, a.checker, CHECKER, json.dumps({"items": items}, ensure_ascii=False))
    verdict, ccost = {}, 0.0
    with cf.ThreadPoolExecutor(3) as ex:
        for got, c in ex.map(check, [list(out)[i:i + 10] for i in range(0, len(out), per)]):
            ccost += c
            for it in got:
                if isinstance(it, dict) and it.get("id") in out: verdict[it["id"]] = it
    print(f"checker {a.checker}: {len(verdict)} checked, ${ccost:.3f}")

    counts = {"ai-checked": 0, "ai-unreviewed": 0}
    for k, o in out.items():
        title, plain = str(o.get("title") or "").strip(), str(o.get("plain") or "").strip()
        if not title or not plain: continue
        v = verdict.get(k, {"ok": False, "problems": "not fact-checked"})
        full_only = "[full AutoCAD doc]" in docs[k]["title"] or "[ACD" in docs[k]["title"]
        own = str(o.get("issue") or "").strip()
        if re.search(r"(?i)full AutoCAD|AutoCAD LT|not exist in LT", own): own = ""
        issue = "; ".join(x for x in [own, "" if v.get("ok") else f"Checker: {v.get('problems') or 'flagged'}"] if x)
        basis = o.get("basis") if o.get("basis") in ("docs", "guess") else "docs"
        status = "ai-checked" if basis == "docs" and not issue else "ai-unreviewed"
        counts[status] += 1
        E["entries"][k] = {"title": title[:60], "plain": plain, "topic": o.get("topic") if o.get("topic") in TOPICS else "Other",
                           "steps": [str(s).strip() for s in (o.get("steps") or []) if str(s).strip()][:4],
                           "tip": str(o.get("tip") or "").strip(), "kind": o.get("kind") or "command", "basis": basis,
                           "source": docs[k]["url"], "issue": issue, "status": status, "writer": a.writer,
                           "editions": "AutoCAD (not LT)" if full_only else "AutoCAD and AutoCAD LT"}
    atomic_json(path, E)
    print(f"saved: {counts['ai-checked']} ai-checked, {counts['ai-unreviewed']} ai-unreviewed; total ${cost + ccost:.3f}; {round(time.time() - t0)} s")
    if nodoc: print("no official page (left unchanged):", ", ".join(nodoc))
    return 0


if __name__ == "__main__":
    sys.exit(main())
