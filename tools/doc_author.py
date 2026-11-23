"""Write beginner explanations from OFFICIAL docs, then fact-check them with a second model.

usage:
  python tools/doc_author.py --app autocad [--only-status rules] [--limit N] [--dry-run]
  python tools/doc_author.py --app notepad --from-discovered notepad.exe --app-name Notepad   (no docs: status "ai-guess")
      [--writer openai/gpt-5.6-luna] [--checker <independent-model>]

Steps per command:
  1. Find its official Autodesk help page (AutoCAD LT 2026 help, then full AutoCAD) and cache the text in
     packs/explain/sources/<app>-docs.json (free, no key needed).
  2. Writer model writes title / plain / steps / tip / kind / topic from that text only.
  3. An optional, explicitly selected checker compares the answer with the source and lists anything unsupported.
  4. Saved to packs/explain/<app>.json: "ai-checked" only if source-backed and an explicit checker found nothing;
     without a checker, entries remain "ai-unreviewed". "reviewed" and "hand_edited" entries are never touched.
     Commands with no official page are left as they are and listed at the end.
Model choice: see docs/explanations.md (benchmark). Key: OPENROUTER_API_KEY env or Hermes .env. Never printed.
Doc sources: AutoCAD (Autodesk help), Rhino (docs.mcneel.com), Photoshop (Adobe help, archived copies in sources/).
"""
import argparse, concurrent.futures as cf, html, json, os, re, sys, time, urllib.parse, urllib.request, urllib.error

HERE = os.path.dirname(os.path.abspath(__file__))
ROOT = os.path.dirname(HERE)
OR = "https://openrouter.ai/api/v1"
WRITER_MODEL = "openai/gpt-5.6-luna"
CHECKER_MODEL = None
TOPICS = ["Files & saving", "Undo, copy & paste", "Picking things", "Looking around", "Drawing", "Changing shapes",
          "Moving & arranging", "Show, hide & lock", "Layers & groups", "Measuring & notes", "Drawing helpers",
          "Painting & touch-up", "Color & light", "Panels & help", "Other"]

WRITER = f"""You write the explanations in KeyGlass, a shortcut guide for complete beginners ("For Dummies", but modern and calm).
For each {{APP}} command, tool or setting you get the OFFICIAL documentation text. Use ONLY facts from that text; never add facts,
shortcuts, defaults or history that the text does not state. Write for someone who has never used CAD: no jargon, or explain it in 3 words.
Return strict JSON {{"items":[{{"id","kind","title","plain","steps","tip","topic","basis","issue"}}]}}:
- kind: "command", "setting" (a system variable you switch/set), "panel" (opens/closes a palette), or "obsolete" (removed).
- title: <= 40 chars, verb-first plain name, e.g. "Round a corner".
- plain: ONE sentence, <= 25 words: what it does and why you'd want it.
- steps: 0-4 short imperative lines of what happens AFTER typing it, following the real prompts in the doc. For settings: what values mean.
- tip: ONE short "good to know" (<= 25 words) stated in the doc: default value, a gotcha, or a faster way. Empty string if none.
- topic: one of {TOPICS}.
- basis: "docs" if the doc covers it, "guess" if the doc is about something else.
- issue: empty, or a short note ONLY when something you wrote might be wrong or the doc contradicts itself. If the doc is thin
  (just a name and a shortcut), that is NOT an issue: write less (fewer or no steps, no tip) and leave issue empty.
  Do NOT mention AutoCAD vs AutoCAD LT; that is tracked separately.
"""
APP_NAMES = {"autocad": "AutoCAD LT", "rhino": "Rhino 8", "photoshop": "Adobe Photoshop"}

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


def rhino_doc(cid):
    """McNeel's Rhino 8 command page (docs.mcneel.com), or None."""
    names = [re.sub(r"[^a-z0-9]", "", cid.lower()), re.sub(r"[^a-z0-9]", "", cid.split()[0].lower())]
    t = url = word = None
    for word in dict.fromkeys(n for n in names if n):
        url = f"https://docs.mcneel.com/rhino/8/help/en-us/commands/{word}.htm"
        try:
            h = get(url)
            m = re.search(r'(?i)http-equiv="refresh"[^>]*url=([^"\'>]+)', h)
            if m:  # moved pages: "Redirecting to topic" -> follow to the real page (and its #section)
                target = urllib.parse.urljoin(url, m.group(1))
                page, _, anchor = target.partition("#")
                h = get(page); url = target
                if anchor:
                    i = h.find(f'id="{anchor}"') if f'id="{anchor}"' in h else h.find(f'name="{anchor}"')
                    if i > 0: h = h[max(0, h.rfind("<", 0, i)):]
            t = text_of(h); break
        except Exception:
            t = None
    if not t or "Redirecting to topic" in t[:3000]: return None
    t = re.sub(r"^.*?(?=The \w+ command)", "", t, count=1, flags=re.S) or t  # drop toolbar/menu chrome
    return {"title": f"Rhino 8 help: {word}", "url": url, "text": t[:15000]} if len(t) > 80 else None


_PS = None


def photoshop_doc(cid):
    """Snippets about a Photoshop tool/action from Adobe's tools page and shortcut list (archived copies in sources/)."""
    global _PS
    if _PS is None:
        d = os.path.join(ROOT, "packs", "explain", "sources")
        _PS = [open(os.path.join(d, f), encoding="utf-8").read() for f in ("photoshop-tools.txt", "photoshop-shortcuts.txt") if os.path.exists(os.path.join(d, f))]
    if not _PS: return None
    words = [w for w in re.split(r"[^a-z0-9%]+", cid.lower()) if len(w) > 2 and w not in ("tool", "tools", "the", "and")]
    if not words: return None
    # Best source: the per-topic Adobe pages mapped to this entry (tools/fetch_photoshop_pages.py).
    src_dir = os.path.join(ROOT, "packs", "explain", "sources")
    pmap_p, pages_p = os.path.join(src_dir, "photoshop-page-map.json"), os.path.join(src_dir, "photoshop-pages.json")
    if os.path.exists(pmap_p) and os.path.exists(pages_p):
        slugs = json.load(open(pmap_p, encoding="utf-8")).get(cid, [])
        pages = json.load(open(pages_p, encoding="utf-8"))
        from fetch_photoshop_pages import drop_nav
        got = [(s, drop_nav(pages[s])) for s in slugs if len(pages.get(s, "")) >= 300]
        if got:
            trig = ps_trigger(cid)
            # Only shortcut rows whose Windows keys ARE this shortcut (name matches pull in look-alikes from
            # other contexts, e.g. "Select all pins" in Puppet Warp for Select All).
            rows = [l.strip() for l in shortcuts_rows() if trig and norm_keys(l.split("Windows:", 1)[-1].split(";")[0]) == norm_keys(trig)][:6]
            body = "\n\n".join(f"=== Adobe help: {s} ===\n{t}" for s, t in got)
            if rows: body = "ADOBE SHORTCUT LIST ROWS WITH THIS SAME SHORTCUT:\n" + "\n".join(rows) + "\n\n" + body
            if trig: body = f"THIS ITEM: the menu command / tool '{cid}', Windows shortcut {trig} in KeyGlass's Photoshop pack. Explain THIS command.\n\n" + body
            return {"title": "Adobe Photoshop help: " + ", ".join(s for s, _ in got) + " (archived 2025)",
                    "url": f"https://helpx.adobe.com/photoshop/using/{got[0][0]}.html", "text": body[:15000]}
    snips = []
    tools, shortcuts = (_PS + ["", ""])[:2]
    for l in tools.splitlines():              # sentences describing the tool
        if all(w in l.lower() for w in words[:2]): snips.append("TOOLS PAGE: " + l.strip())
    for l in shortcuts.splitlines():          # whole shortcut rows only (no neighbouring rows)
        if all(w in l.lower() for w in words[:2]): snips.append("SHORTCUT: " + l.strip())
    if not snips: return None
    return {"title": "Adobe Photoshop help (tools page + default shortcuts, archived 2025)",
            "url": "https://helpx.adobe.com/photoshop/using/tools.html", "text": "\n".join(dict.fromkeys(snips))[:6000]}


DOC_SOURCES = {"autocad": autocad_doc, "rhino": rhino_doc, "photoshop": photoshop_doc}


_PS_TRIG = None


def ps_trigger(cid):
    """The shortcut KeyGlass's bundled Photoshop pack has for this item ('Ctrl+E'), or None."""
    global _PS_TRIG
    if _PS_TRIG is None:
        p = json.load(open(os.path.join(ROOT, "packs", "photoshop-default.json"), encoding="utf-8"))
        _PS_TRIG = {b["command"].lower(): b["trigger"] for b in (p["bindings"] if isinstance(p, dict) else p)}
    return _PS_TRIG.get(cid.lower())


def norm_keys(s):
    s = s.lower().replace("control", "ctrl").replace("command", "ctrl").replace("option", "alt").replace(" ", "")
    s = re.sub(r"\(.*?\)", "", s)
    return "+".join(sorted(s.split("+")))


def shortcuts_rows():
    p = os.path.join(ROOT, "packs", "explain", "sources", "photoshop-shortcuts.txt")
    return open(p, encoding="utf-8").read().splitlines()[1:] if os.path.exists(p) else []


def chat(key, model, system, user, timeout=240, field="items"):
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
    obj = json.loads(m.group(0)) if m else {}
    return (obj if field is None else obj.get(field, [])), float(r.get("usage", {}).get("cost") or 0)


def atomic_json(path, data):
    tmp = path + ".tmp"
    with open(tmp, "w", encoding="utf-8", newline="\n") as f:
        json.dump(data, f, indent=2, ensure_ascii=False)
    os.replace(tmp, path)


MENU_WRITER = f"""You write the explanations in KeyGlass, a shortcut guide for complete beginners ("For Dummies", but modern and calm).
You get menu items that KeyGlass read from a Windows program's own menus: the menu path and its shortcut. There is no
documentation, so explain only what a menu item with that name does in that kind of program, in the plainest words.
Every item really exists in this program and does what its name says (it was read from the program's own menus), so never say the program can't do it. 
If the name is ambiguous or program-specific, keep it general and set "unsure": true. Never invent extra shortcuts or options.
Return strict JSON {{"items":[{{"id","title","plain","topic","unsure"}}]}}:
- title: <= 40 chars, verb-first ("Save your file"). plain: ONE sentence <= 20 words. topic: one of {TOPICS}.
"""


def explain_id(command):
    """Same as explainId() in src/plain.ts."""
    return " ".join(w for w in (re.sub(r"^[*_!'\-]+", "", x) for x in command.split()) if w).lower()


def from_discovered(a, key):
    """Explanations for an app with no pack, from the shortcuts KeyGlass read out of its menus (no docs -> 'ai-guess')."""
    exe = a.from_discovered.lower()
    disc = os.path.join(os.environ.get("APPDATA", ""), "KeyGlass", "discovered", f"{exe}.json")
    if not os.path.exists(disc): sys.exit(f"No discovered shortcuts for {exe} yet. Open the guide over that app once.")
    found = [f for f in json.load(open(disc, encoding="utf-8")).get("found", []) if f.get("kind") != "keytip"]
    path = os.path.join(ROOT, "packs", "explain", f"{a.app.replace(':', '_')}.json")
    E = json.load(open(path, encoding="utf-8")) if os.path.exists(path) else {"schema": 1, "app": a.app, "generated": "menus", "entries": {}}
    items = {}
    for f in found:
        cmd = f["path"].split(" > ")[-1].strip()
        i = explain_id(cmd)
        if i and i not in items and E["entries"].get(i, {}).get("status") not in ("reviewed",) and not E["entries"].get(i, {}).get("hand_edited"):
            items[i] = {"id": i, "menu_path": f["path"], "shortcut": f["keys"]}
    print(f"{a.app}: {len(items)} menu items from {exe}")
    if a.dry_run or not items: return 0
    name = a.app_name or exe.rsplit(".", 1)[0].title()
    prompt = MENU_WRITER + f"\nThe program is: {name} ({exe})."
    ids = list(items); cost = 0.0; out = {}
    with cf.ThreadPoolExecutor(3) as ex:
        for got, c in ex.map(lambda b: chat(key, a.writer, prompt, json.dumps({"items": [items[i] for i in b]}, ensure_ascii=False)), [ids[j:j + 20] for j in range(0, len(ids), 20)]):
            cost += c
            for it in got:
                if isinstance(it, dict) and it.get("id") in items: out[it["id"]] = it
    for i, o in out.items():
        if not str(o.get("title") or "").strip() or not str(o.get("plain") or "").strip(): continue
        E["entries"][i] = {"title": str(o["title"]).strip()[:60], "plain": str(o["plain"]).strip(), "topic": o.get("topic") if o.get("topic") in TOPICS else "Other",
                           "steps": [], "tip": "", "kind": "command", "basis": "menu", "source": f"{name} menu: {items[i]['menu_path']}",
                           "issue": "Written from the menu name only; no documentation." + (" Unsure." if o.get("unsure") else ""),
                           "status": "ai-guess", "writer": a.writer}
    atomic_json(path, E)
    print(f"saved {len(out)} to {os.path.relpath(path, ROOT)}; ${cost:.3f}")
    return 0


def main(argv=None):
    ap = argparse.ArgumentParser()
    ap.add_argument("--app", default="autocad")
    ap.add_argument("--only-status", default="rules", help="which entries to (re)write: rules | flagged | ai-unreviewed | doc-author (redo this tool's own output) | all")
    ap.add_argument("--limit", type=int, default=0)
    ap.add_argument("--writer", default=WRITER_MODEL)
    ap.add_argument("--checker", default=CHECKER_MODEL)
    ap.add_argument("--context-chars", type=int, default=3000, help="how much of each doc page the writer sees")
    ap.add_argument("--refetch", action="store_true", help="fetch every doc again instead of using the cache")
    ap.add_argument("--dry-run", action="store_true")
    ap.add_argument("--from-discovered", metavar="EXE", help="no docs: explain the shortcuts read from this exe's menus (e.g. notepad.exe)")
    ap.add_argument("--app-name", help="display name for --from-discovered (e.g. Notepad)")
    a = ap.parse_args(argv)
    if a.from_discovered:
        return from_discovered(a, api_key())
    if a.app not in DOC_SOURCES:
        sys.exit(f"No official doc source for {a.app} yet (have: {', '.join(DOC_SOURCES)}).")
    find_doc = DOC_SOURCES[a.app]
    writer_prompt = WRITER.replace("{APP}", APP_NAMES[a.app])
    path = os.path.join(ROOT, "packs", "explain", f"{a.app}.json")
    srcp = os.path.join(ROOT, "packs", "explain", "sources", f"{a.app}-docs.json")
    with open(path, encoding="utf-8") as f:
        E = json.load(f)
    if os.path.exists(srcp):
        with open(srcp, encoding="utf-8") as f:
            docs = json.load(f)
    else:
        docs = {}
    todo = [k for k, e in E["entries"].items() if e.get("status") != "reviewed" and not e.get("hand_edited") and (a.only_status == "all" or e.get("status") == a.only_status
            or (a.only_status == "doc-author" and e.get("writer"))
            or (a.only_status == "flagged" and e.get("status") == "ai-unreviewed"))]
    if a.limit: todo = todo[:a.limit]
    print(f"{a.app}: {len(todo)} entries to write")

    t0 = time.time()
    # retry earlier misses; refetch pages cached shorter than the context we now want
    need = [k for k in todo if not docs.get(k) or (len(docs[k].get("text", "")) in (3500,) and a.context_chars > 3000)
            or a.refetch or "Redirecting to topic" in docs[k].get("text", "")[:3000]]
    with cf.ThreadPoolExecutor(8) as ex:
        for k, d in zip(need, ex.map(find_doc, need)):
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
        return chat(key, a.writer, writer_prompt, json.dumps({"items": [payload[k] for k in b]}, ensure_ascii=False))
    out = {}
    with cf.ThreadPoolExecutor(3) as ex:
        for got, c in ex.map(write, batches):
            cost += c
            for it in got:
                if isinstance(it, dict) and it.get("id") in payload: out[it["id"]] = it
    print(f"writer {a.writer}: {len(out)}/{len(have)} written, ${cost:.3f}")

    verdict, ccost = {}, 0.0
    if a.checker:
        def check(b):
            items = [{"id": k, "SOURCE": payload[k]["context"], "ANSWER": {f: out[k].get(f) for f in ("title", "plain", "steps", "tip")}} for k in b if k in out]
            return chat(key, a.checker, CHECKER, json.dumps({"items": items}, ensure_ascii=False))
        with cf.ThreadPoolExecutor(3) as ex:
            for got, c in ex.map(check, [list(out)[i:i + 10] for i in range(0, len(out), per)]):
                ccost += c
                for it in got:
                    if isinstance(it, dict) and it.get("id") in out: verdict[it["id"]] = it
        print(f"checker {a.checker}: {len(verdict)} checked, ${ccost:.3f}")
    else:
        print("checker skipped: pass --checker <independent-model>; generated entries will remain ai-unreviewed")

    counts = {"ai-checked": 0, "ai-unreviewed": 0}
    for k, o in out.items():
        title, plain = str(o.get("title") or "").strip(), str(o.get("plain") or "").strip()
        if not title or not plain: continue
        v = verdict.get(k, {"ok": False, "problems": "not fact-checked"})
        full_only = a.app == "autocad" and ("[full AutoCAD doc]" in docs[k]["title"] or "[ACD" in docs[k]["title"])
        own = str(o.get("issue") or "").strip()
        if re.search(r"(?i)full AutoCAD|AutoCAD LT|not exist in LT", own): own = ""
        issue = "; ".join(x for x in [own, "" if v.get("ok") else f"Checker: {v.get('problems') or 'flagged'}"] if x)
        basis = o.get("basis") if o.get("basis") in ("docs", "guess") else "docs"
        status = "ai-checked" if basis == "docs" and not issue else "ai-unreviewed"
        counts[status] += 1
        prev = E["entries"].get(k, {})  # keep the old everyday wording as search words ("round a corner")
        words = sorted({w for w in prev.get("words", []) + [prev.get("title"), prev.get("plain")] if w and w not in (title, plain)})
        E["entries"][k] = {"title": title[:60], "plain": plain, **({"words": words} if words else {}), "topic": o.get("topic") if o.get("topic") in TOPICS else "Other",
                           "steps": [str(s).strip() for s in (o.get("steps") or []) if str(s).strip()][:4],
                           "tip": str(o.get("tip") or "").strip(), "kind": o.get("kind") or "command", "basis": basis,
                           "source": docs[k]["url"], "issue": issue, "status": status, "writer": a.writer,
                           **({"editions": "AutoCAD (not LT)" if full_only else "AutoCAD and AutoCAD LT"} if a.app == "autocad" else {})}
    atomic_json(path, E)
    print(f"saved: {counts['ai-checked']} ai-checked, {counts['ai-unreviewed']} ai-unreviewed; total ${cost + ccost:.3f}; {round(time.time() - t0)} s")
    if nodoc: print("no official page (left unchanged):", ", ".join(nodoc))
    return 0


if __name__ == "__main__":
    sys.exit(main())
