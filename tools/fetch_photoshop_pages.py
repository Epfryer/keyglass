"""Fetch Adobe's per-topic Photoshop help pages (Wayback copies; Adobe blocks scripts) for the pages
listed in packs/explain/sources/photoshop-page-map.json. Caches to photoshop-pages.json, one page at a
time, so a slow/interrupted run keeps its progress.

  python tools/fetch_photoshop_pages.py
"""
import gzip, html, json, os, re, sys, time, urllib.request

ROOT = os.path.dirname(os.path.dirname(os.path.abspath(__file__)))
SRC = os.path.join(ROOT, "packs", "explain", "sources")
MAP = os.path.join(SRC, "photoshop-page-map.json")
CACHE = os.path.join(SRC, "photoshop-pages.json")


def text_of(h):
    h = re.sub(r"(?is)<(script|style|head|nav|header|footer|noscript|svg).*?</\1>", " ", h)
    h = re.sub(r"(?i)<br\s*/?>|</(p|li|h\d|tr|div|dt|dd)>", "\n", h)
    t = html.unescape(re.sub(r"<[^>]+>", " ", h))
    t = re.sub(r"[ \t\r]+", " ", t)
    return re.sub(r"\n\s*\n+", "\n", t).strip()


def wayback(url, timeout=60):
    raw = urllib.request.urlopen(urllib.request.Request(f"https://web.archive.org/web/2025id_/{url}", headers={"User-Agent": "Mozilla/5.0"}), timeout=timeout).read()
    try:
        raw = gzip.decompress(raw)
    except OSError:
        pass
    return raw.decode("utf-8", "replace")


def article(h):
    """Main article text only: cut Adobe's site chrome before the first <h1> and after the feedback block."""
    i = h.lower().find("<h1")
    if i > 0:
        h = h[i:]
    t = text_of(h)
    for end in ("Was this page helpful", "More like this", "Ask the Community", "Legal Notices"):
        j = t.find(end)
        if j > 500:
            t = t[:j]
    return t.strip()


def drop_nav(t):
    """Remove Adobe's table-of-contents blocks: runs of 8+ short lines with no sentence in them."""
    lines, out, run = t.splitlines(), [], []
    for l in lines + ["."]:
        if len(l.strip()) < 60 and not re.search(r"[.:!?]\s*$", l.strip()):
            run.append(l); continue
        if len(run) < 8: out += run
        run = []; out.append(l)
    return "\n".join(out[:-1])


def main():
    pmap = json.load(open(MAP, encoding="utf-8"))
    slugs = sorted({s for v in pmap.values() for s in v})
    cache = json.load(open(CACHE, encoding="utf-8")) if os.path.exists(CACHE) else {}
    todo = [s for s in slugs if len(cache.get(s, "")) < 300]
    print(f"{len(slugs)} pages, {len(todo)} to fetch", flush=True)
    for s in todo:
        for attempt in range(3):
            try:
                t = article(wayback(f"https://helpx.adobe.com/photoshop/using/{s}.html"))
                if len(t) >= 300:
                    cache[s] = t
                    tmp = CACHE + ".tmp"
                    json.dump(cache, open(tmp, "w", encoding="utf-8"), indent=0, ensure_ascii=False)
                    os.replace(tmp, CACHE)
                print(f"  {s}: {len(t)} chars", flush=True)
                break
            except Exception as ex:
                print(f"  {s}: retry ({ex})", flush=True)
                time.sleep(5 * (attempt + 1))
    missing = [s for s in slugs if len(cache.get(s, "")) < 300]
    print(f"done: {len(slugs) - len(missing)}/{len(slugs)} cached; missing: {missing}")
    return 0 if not missing else 1


if __name__ == "__main__":
    sys.exit(main())
