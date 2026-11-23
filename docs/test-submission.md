# Getting field data back from a locked-down machine

The goal: a tester at work installs KeyGlass, uses it for a week, and the data arrives
without them remembering a file path or finding a way to attach anything.

## What rules out the obvious options

**A GitHub token inside the app.** The app would have to hold a PAT to write to a repo.
Anyone can extract a string from a shipped binary, and a leaked PAT can write to, and
delete, the repository. This is not a hardening problem, it is a design error. Never.

**Prefilled "new issue" URL.** No backend needed, but the tester needs a GitHub account
and the body limit is a few KB — not enough for a week of counts. Viable only as a
fallback for you, not for designers.

**Uploading to a random spreadsheet service.** Same trust problem as the PAT, with extra
steps.

## Recommended shape

```
KeyGlass (opt-in)  ──POST JSON──>  Cloudflare Worker  ──fine-grained token──>  private repo
                                   (holds the secret)                        submissions/*.json
```

The token lives in the Worker's secret store, never on a client. The Worker validates the
payload shape, rate-limits, then commits the file to a private repo — so the submissions
still end up in git, which was the original instinct, without handing out write access.
A nightly Action can roll the per-submission files into a `summary.json` that you read
instead of 40 individual files.

Cost is the free tier. The Worker is ~40 lines. It is the only part that needs your
account, so it is the part I cannot build alone.

## What a report contains

Allowlist, not blocklist — the file can only ever hold these fields:

| Field | Why |
|---|---|
| `schema`, `app_version`, `os_version` | Reproduce the report |
| `install_id` — random UUID made on first run | Group reports without identifying anyone |
| `settings` (booleans only) | Which features people actually leave on |
| `usage` — app key → alias/shortcut → count | The entire point |
| `apps_seen` — app keys only | Coverage: which packs matter next |
| `errors` — last 20 log lines that matched the error prefix | Something broke, tell me what |

Never sent: typed text, window titles, file names, document paths, process paths (they
contain the username), IP (the Worker drops it, does not log it), or anything typed into
a text field. This matches the rule already enforced at capture time — only whole
recognised aliases are counted.

Paths need redaction anyway: `%APPDATA%\KeyGlass` is fine, `C:\Users\epf20\…` is not.
Strip anything under a home directory down to its last two components.

## Consent

- A tray item: **Send my usage data…** opens a preview showing the exact JSON, with
  *Copy* and *Send*.
- Sending is off by default in a general build. A build told it is a test build
  (`KEYGLASS_TEST_BUILD=1`) asks once on first run and remembers the answer.
- Sending never blocks quitting: it is queued, retried on next launch, and dropped after
  a week. A killed process loses nothing that matters.

## Build order

1. `report.rs` — build the JSON in Rust, redact paths, cap log lines. Testable without a
   network, and the redaction tests are the ones that matter.
2. Tray item + preview panel, writing `report.json` to the Desktop. This alone fixes the
   manual-copy problem even with no server.
3. The Worker and the private repo, once you have decided the account.

Step 2 is useful on its own, so it ships before step 3 exists.
