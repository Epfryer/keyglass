# KeyGlass team pipeline

How we build KeyGlass with several AI developers working in parallel, without stepping on each other or on Ethan's desktop.

## Roles
| Role | Who | Does |
|---|---|---|
| Product owner | Ethan | Sets priorities, accepts or rejects content and UX decisions, gets only the decisions that need him |
| Lead / integrator | Hermes (main session) | Splits work into independent tickets, reviews, merges to `master`, runs the Sandbox desktop suite, writes the memory note |
| Developers | Subagents (strong model) | One ticket each, in their own git worktree and branch, test-first, unit tests only |
| Content writer | OpenRouter GPT-5.6 Luna (model-scout writer winner) | Drafts explanations from official docs (`tools/doc_author.py`) |
| Content checker | An explicitly selected independent model; if none is available, keep the output `ai-unreviewed` | Fact-checks drafts against the docs; only disagreements go to Ethan |
| QA | Lead, in Windows Sandbox | `python tests/sandbox/run_sandbox.py <suites>` (one Sandbox at a time) |

## Rules for developers
1. Work only in your worktree `C:/Users/epf20/dev/keyglass/.worktrees/<ticket>` on branch `feat/<ticket>`. Never touch `master` or another worktree.
2. Stay in your ticket's files. If you must change a shared file (`src/main.ts`, `src-tauri/src/lib.rs`, `crates/keyglass-core/src/parsers/mod.rs`, `packs/apps.json`), keep the change small and additive (append, don't reorder) so merges are easy.
3. Test first: write or extend a unit test, see it fail, make it pass. Run `npm install` once if `node_modules` is missing, then `npx tsc --noEmit`, `npx vitest run` and `cargo test -q` (in `src-tauri` and `crates/keyglass-core`). All must pass before you finish.
4. No desktop automation, no Windows Sandbox, no release build (`npm run tauri build`). The lead runs those after merging.
5. KeyGlass is read-only: never inject keystrokes into other apps. Privacy-sensitive features (anything reading what the user types) are opt-in, off by default and keep nothing beyond counts.
6. Commit on your branch with a clear message. Don't merge. Report: what changed, test counts, any open questions, and anything the lead must check on the desktop.
6. Never print or commit API keys. The OpenRouter key comes from the environment or the Hermes `.env` via the helpers in `tools/doc_author.py`.
7. Before using an LLM API for inference, check `docs/model-scout.md`; use its role-specific quality gate and cost/time benchmark. The read-only scout never spends money or changes settings; model/provider A/B runs need Ethan's explicit spend-cap approval.
8. Hermes subagent routing is configured separately from the main chat model and from script flags. The current default profile pins delegated agents to `openrouter` / `openai/gpt-5.6-luna`; existing children are not changed retroactively. `doc_author.py` and `lesson_author.py` default writers to Luna; checkers must be explicitly selected with `--checker`. Without one, generated content remains `ai-unreviewed`. Do not switch a checker to Anthropic while its quota is unavailable. The scout measured explanation-writing quality, not code or checker quality; keep those claims separate and retain the existing content review/status gates.

## Flow
ticket → worktree → test-first implementation → unit tests green → branch commit → lead reviews diff → merge to master → release build → Sandbox suite → commit → memory note.
