#!/usr/bin/env python3
"""AI author: fills in the missing plain-English explanations for an app's commands.

It reads packs/explain/<app>.json (see tools/export.test.ts) for the entries that still have
no explanation (plain == null), asks an OpenAI-compatible chat endpoint to write them for a
total beginner, and writes the results back with status "ai-unreviewed" so a human can review
them before they replace the rules. Entries with status "rules" or "reviewed" are never touched.

Default endpoint is LM Studio on the local machine (free). For OpenRouter pass
--endpoint https://openrouter.ai/api/v1 and set OPENROUTER_API_KEY (the key is never printed).

    python tools/ai_author.py --app rhino
    python tools/ai_author.py --app autocad --limit 40 --redo
    python tools/ai_author.py --app rhino --dry-run
"""
import argparse
import json
import socket
import os
import re
import sys
import urllib.error
import urllib.request

# Copied from src/plain.ts (TOPICS). Keep in sync: a topic outside this list is treated as invalid.
TOPICS = [
    "Files & saving",
    "Undo, copy & paste",
    "Picking things",
    "Looking around",
    "Drawing",
    "Changing shapes",
    "Moving & arranging",
    "Show, hide & lock",
    "Layers & groups",
    "Measuring & notes",
    "Drawing helpers",
    "Painting & touch-up",
    "Color & light",
    "Panels & help",
    "Other",
]

BATCH_SIZE = 20
TIMEOUT = 120
DEFAULT_ENDPOINT = "http://localhost:1234/v1"

SYSTEM = (
    "You write short plain-English help for someone who has never used a design app "
    "(AutoCAD, Rhino or Photoshop). For each command id you are given, write an explanation "
    "for a total beginner. Rules:\n"
    '- "title": a friendly name, at most 40 characters, no ALL-CAPS command names.\n'
    '- "plain": ONE sentence, at most 20 words, everyday words, no jargon.\n'
    '- "steps": 0 to 3 short imperative lines describing what the app asks you to do next.\n'
    '- "topic": exactly one of: ' + ", ".join(TOPICS) + ".\n"
    '- "unsure": true if you are not confident what the command does.\n'
    'Reply with strict JSON only, no commentary: {"items":[{"id","title","plain","steps","topic","unsure"}]}'
)


def repo_root():
    return os.path.dirname(os.path.dirname(os.path.abspath(__file__)))


def default_packs_dir():
    return os.path.join(repo_root(), "packs", "explain")


def load_json(path):
    with open(path, encoding="utf-8") as f:
        return json.load(f)


def save_json_atomic(path, data):
    """Write next to the target and rename, so a crash can't leave a half-written file."""
    tmp = path + ".tmp"
    with open(tmp, "w", encoding="utf-8") as f:
        json.dump(data, f, indent=2, ensure_ascii=False)
        f.write("\n")
    os.replace(tmp, path)


def targets(entries, redo=False):
    """Ids that still need an explanation, in a stable order. Never includes reviewed/rules."""
    out = []
    for cid in sorted(entries):
        e = entries[cid]
        status = e.get("status")
        if status in ("reviewed", "rules", "ai-checked"):
            continue
        if e.get("plain") is None or (redo and status == "ai-unreviewed"):
            out.append(cid)
    return out


def build_messages(ids):
    user = "Write explanations for these command ids:\n" + "\n".join(ids)
    # "/no_think" turns off Qwen3's long hidden reasoning (other models ignore it); answers come back in seconds.
    return [{"role": "system", "content": SYSTEM}, {"role": "user", "content": user + "\n/no_think"}]


def parse_items(text):
    """Tolerant JSON parse: strips ``` fences and any chatter around the JSON object."""
    if not isinstance(text, str):
        return []
    t = text.strip()
    t = re.sub(r"^```[a-zA-Z0-9]*\s*", "", t)
    t = re.sub(r"\s*```$", "", t).strip()
    try:
        data = json.loads(t)
    except json.JSONDecodeError:
        start, end = t.find("{"), t.rfind("}")
        if start < 0 or end <= start:
            return []
        try:
            data = json.loads(t[start : end + 1])
        except json.JSONDecodeError:
            return []
    items = data.get("items") if isinstance(data, dict) else data
    return items if isinstance(items, list) else []


def valid_item(item, allowed):
    if not isinstance(item, dict):
        return None
    cid = item.get("id")
    if not isinstance(cid, str) or cid not in allowed:
        return None
    title, plain, topic = item.get("title"), item.get("plain"), item.get("topic")
    if not isinstance(title, str) or not title.strip():
        return None
    if not isinstance(plain, str) or not plain.strip():
        return None
    if topic not in TOPICS:
        return None
    steps = item.get("steps", [])
    if not isinstance(steps, list) or not all(isinstance(s, str) for s in steps):
        return None
    steps = [s.strip() for s in steps if s.strip()][:3]
    return {"id": cid, "title": title.strip(), "plain": plain.strip(), "topic": topic, "steps": steps, "unsure": bool(item.get("unsure"))}


def apply_items(entries, items, allowed):
    """Writes valid items back. Returns (updated, skipped). reviewed/rules are protected twice over."""
    updated = 0
    skipped = 0
    seen = set()
    for item in items:
        good = valid_item(item, allowed)
        if not good or good["id"] in seen:
            skipped += 1
            continue
        seen.add(good["id"])
        e = entries[good["id"]]
        if e.get("status") in ("reviewed", "rules", "ai-checked"):
            skipped += 1
            continue
        e["title"] = good["title"]
        e["plain"] = good["plain"]
        e["topic"] = good["topic"]
        e["steps"] = good["steps"]
        e["status"] = "ai-unreviewed"
        if good["unsure"]:
            e["unsure"] = True
        else:
            e.pop("unsure", None)
        updated += 1
    return updated, skipped


_TIMEOUT = [TIMEOUT]


def args_timeout():
    return _TIMEOUT[0]


def chat(endpoint, model, messages, api_key):
    """One request to an OpenAI-compatible /chat/completions. Returns the assistant text."""
    url = endpoint.rstrip("/") + "/chat/completions"
    body = {"model": model, "messages": messages, "temperature": 0.2}
    headers = {"Content-Type": "application/json"}
    if api_key:
        headers["Authorization"] = "Bearer " + api_key
    req = urllib.request.Request(url, data=json.dumps(body).encode("utf-8"), headers=headers, method="POST")
    with urllib.request.urlopen(req, timeout=args_timeout()) as resp:
        payload = json.loads(resp.read().decode("utf-8"))
    return payload["choices"][0]["message"]["content"]


def chunks(seq, size):
    for i in range(0, len(seq), size):
        yield seq[i : i + size]


def build_parser():
    p = argparse.ArgumentParser(description="Write missing plain-English explanations for an app's commands.")
    p.add_argument("--app", required=True, help="app id, e.g. rhino / autocad / photoshop")
    p.add_argument("--endpoint", default=DEFAULT_ENDPOINT, help="OpenAI-compatible base URL (default: LM Studio)")
    p.add_argument("--model", default=None, help="model id (default: whatever the endpoint has loaded)")
    p.add_argument("--limit", type=int, default=40, help="max entries to author this run")
    p.add_argument("--redo", action="store_true", help="also re-do entries already marked ai-unreviewed")
    p.add_argument("--batch", type=int, default=BATCH_SIZE, help="commands per request (smaller = faster replies)")
    p.add_argument("--timeout", type=int, default=TIMEOUT, help="seconds to wait per request")
    p.add_argument("--dry-run", action="store_true", help="print what would be sent, make no request")
    p.add_argument("--packs", default=None, help="directory holding <app>.json (default: packs/explain)")
    return p


def run(argv=None):
    args = build_parser().parse_args(argv)
    packs_dir = args.packs or default_packs_dir()
    path = os.path.join(packs_dir, args.app + ".json")
    if not os.path.isfile(path):
        print(f"No explanation file at {path}. Run the export first.", file=sys.stderr)
        return 2

    pack = load_json(path)
    entries = pack.get("entries", {})
    todo = targets(entries, redo=args.redo)
    if args.limit and args.limit > 0:
        todo = todo[: args.limit]
    if not todo:
        print(f"Nothing to author for {args.app} ({len(entries)} entries already have explanations).")
        return 0

    model = args.model or "local-model"
    api_key = None
    if "openrouter.ai" in args.endpoint:
        api_key = os.environ.get("OPENROUTER_API_KEY")
        if not api_key:
            print("OpenRouter needs OPENROUTER_API_KEY in the environment.", file=sys.stderr)
            return 2

    _TIMEOUT[0] = args.timeout
    batches = list(chunks(todo, args.batch))
    if args.dry_run:
        print(f"[dry-run] app={args.app} endpoint={args.endpoint} model={model} batches={len(batches)} entries={len(todo)}")
        for i, batch in enumerate(batches, 1):
            print(f"[dry-run] batch {i}: {len(batch)} ids -> {', '.join(batch)}")
            print(json.dumps({"model": model, "messages": build_messages(batch)}, indent=2, ensure_ascii=False))
        return 0

    updated = skipped = 0
    for batch in batches:
        try:
            text = chat(args.endpoint, model, build_messages(batch), api_key)
        except (TimeoutError, socket.timeout) as e:
            print(f"The model at {args.endpoint} is running but took longer than {args.timeout} s. Try --batch 5 or --timeout 300. ({e})", file=sys.stderr)
            return 2
        except (urllib.error.URLError, OSError) as e:
            if "timed out" in str(e):
                print(f"The model at {args.endpoint} is running but took longer than {args.timeout} s. Try --batch 5 or --timeout 300. ({e})", file=sys.stderr)
                return 2
            print(f"LM Studio isn't running at {args.endpoint}. Start it or pass --endpoint. ({e})", file=sys.stderr)
            return 2
        u, s = apply_items(entries, parse_items(text), set(batch))
        updated += u
        skipped += s

    save_json_atomic(path, pack)
    print(f"{args.app}: authored {updated} of {len(todo)} (skipped {skipped} invalid/unchanged) -> status ai-unreviewed.")
    return 0


if __name__ == "__main__":
    sys.exit(run())
