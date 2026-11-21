# Explanations as data + the AI author

KeyGlass explains every shortcut in plain English. Those explanations used to live only as
regex rules in `src/plain.ts`. This workstream moves them into reviewable data files that a pack
can carry (`packs/explain/<app>.json`) and adds a small AI author that can fill in the commands
the rules don't know yet. The rules are still there and are still the fallback.

## The data file

`packs/explain/<app>.json` — one per app (`autocad`, `rhino`, `photoshop`):

```json
{
  "schema": 1,
  "app": "rhino",
  "generated": "rules",
  "entries": {
    "fillet": {
      "title": "Fillet (round a corner)",
      "plain": "Rounds off a sharp corner.",
      "topic": "Changing shapes",
      "steps": [],
      "status": "rules"
    }
  }
}
```

- The key is the **function id**: the command, lowercased, with leading `_ * ! ' -` marks stripped
  and inner spaces collapsed. `"_Zoom _Extents"` → `"zoom extents"`, `"*FILLET"` → `"fillet"`,
  `"-ACTSTOP"` → `"actstop"`. `explainId()` in `src/plain.ts` computes it; the runtime and the
  exporter use the same function so they always agree.
- `status` is one of:
  - `rules` — wording came from the rule dictionary (known).
  - `ai-unreviewed` — written by `tools/ai_author.py`, waiting for a human to check it.
  - `reviewed` — a human has checked it.
  - `unknown` — exported with `plain: null`: the rules don't know this command yet.
- `steps` are 0–3 short imperative lines describing what the app asks you to do next.
- `unsure: true` may appear on AI entries the model wasn't confident about.

`explainFromData(binding, data)` in `src/plain.ts` prefers a data entry **when it has a real
`plain`** and otherwise falls back to the rules, so an incomplete or missing file never breaks
the guide. A data entry with an unknown `topic` keeps its text but falls back to the rule's topic.

## Exporting (regenerating the files)

The exporter is a vitest file because this repo ships neither `tsx` nor `vite-node`. It only
touches the disk when `EXPORT=1` is set, so ordinary `npm test` runs never write files.

```bash
EXPORT=1 npx vitest run tools/export.test.ts --reporter=verbose
```

It writes all three files and prints one line per app:

```
autocad: total 363, rules-known 329, unknown 34
rhino: total 115, rules-known 115, unknown 0
photoshop: total 47, rules-known 47, unknown 0
```

It covers **every command in `packs/<app>-default.json`** plus the user's real alias files:

- AutoCAD: `acad*.pgp` under `%APPDATA%/Autodesk/AutoCAD*` (e.g.
  `…/AutoCAD LT 2027/R33/enu/Support/acadlt.pgp`, plus the synonym DBs). Parsed as
  `ALIAS, *COMMAND`, skipping `;` comments and any line that isn't exactly two fields.
- Rhino: `settings-Scheme__Default.xml` under `%APPDATA%/McNeel/Rhinoceros`, taking the macros
  from the `<child key="AliasList">` section (`<value key="X">macro</value>`).
- Photoshop: no user alias file; the bundled pack only.

Re-running it is safe: known entries keep the rule wording (`status: rules`); unknown ones are
rewritten as `plain: null`. It does not preserve AI text that hasn't been written into the file
yet — run the AI author against the file the export produced.

## Reviewing

Open the JSON, read the entries with `status: "ai-unreviewed"`, and when the wording is right
change the status to `"reviewed"`. `reviewed` and `rules` entries are never overwritten by the
AI author.

## The AI author

`tools/ai_author.py` (Python 3 standard library only) reads `packs/explain/<app>.json`, picks the
entries that still have no explanation (`plain == null`), and asks an OpenAI-compatible chat
endpoint to write them for a total beginner. Results are written back to the **same file**,
atomically, with `status: "ai-unreviewed"`.

```bash
python tools/ai_author.py --app rhino                                   # LM Studio (default)
python tools/ai_author.py --app autocad --limit 40 --redo               # re-do ai-unreviewed too
python tools/ai_author.py --app rhino --dry-run                         # print what would be sent
python tools/ai_author.py --app rhino \
    --endpoint https://openrouter.ai/api/v1 --model anthropic/claude-3.5-sonnet
```

- **LM Studio** (free, local, the default) must be running with a model loaded at
  `http://localhost:1234/v1`. If it isn't, the tool prints
  `LM Studio isn't running at <url>. Start it or pass --endpoint.` and exits with code 2.
- **OpenRouter**: pass an endpoint containing `openrouter.ai`; the key is read from the
  `OPENROUTER_API_KEY` environment variable and is never printed.
- Requests are batched 20 ids at a time, 120 s timeout per request. The reply is parsed tolerantly
  (``` fences and chatter around the JSON are stripped); invalid items — bad topic, empty plain,
  an id that wasn't asked about — are skipped. Topics must be one of the `TOPICS` list copied from
  `src/plain.ts`.

## Tests

```bash
python -m unittest tools/test_ai_author.py -v   # AI author, against a fake local server (no network)
npx tsc --noEmit && npm test                    # src/plain.test.ts, tools/export.test.ts unit tests
```
