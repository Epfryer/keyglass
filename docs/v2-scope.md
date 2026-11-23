# KeyGlass v2 scope: requirements audit and gap list

Audited 2026-11-22 against `keyglass-runner/specs/{w1..w6,i1,i2}.md`, `docs/*.md` and the code at `f0adc5b`.
Read-only audit: statuses come from reading the code. Tests run for this audit: `npx vitest run` gave 87 passed and 2 skipped.
`cargo test -q --workspace` passed (49 + 51 + 1 + 1, 2 ignored). `python -m unittest tools/test_ai_author.py` passed.
Desktop e2e tests (`tests/*.py`) were not run. Behaviour that only those tests cover is marked "(e2e, not re-run)".
`README.md` is still the Tauri template and contains no requirements.

Status key: **Done** = implemented, with code or a test as evidence. **Partial** = some of it is implemented, or it is implemented but not wired, tested or shown to the user.
**Missing** = not implemented. **Superseded** = later work replaced the requirement on purpose.

## 1. Requirements table

| # | Spec § | Requirement | Status | Evidence |
|---|---|---|---|---|
| 1 | w1 §1 | `packs/apps.json` with the 7 apps (autocad incl. acadlt.exe, rhino, photoshop, paint, notepad, explorer, vscode) | Done | packs/apps.json |
| 2 | w1 §1 | Registry API `from_json/bundled/lookup_exe/key_for_exe/display_name` (unknown -> `exe:x.exe`, display "X") | Done | core registry.rs; tests `looks_up_known_and_unknown_exes`, `bundled_registry_parses` |
| 3 | w1 §2 | `Origin` order Discovered<File<Pack<User; `Trigger`, `Function` structs | Done | core library.rs |
| 4 | w1 §2 | `function_id` normalization (`_Save`, `*LINE`, `'_Zoom _Extents`) | Done | library::function_id; test `normalizes_ids` |
| 5 | w1 §2 | `build`: trigger union and dedup, wording from the highest origin, a higher-origin remap removes the lower trigger, essential-first sort | Done | library::build; tests `merges_wording_and_triggers_and_user_remap`, `sorts_essential_then_bound_functions` |
| 6 | w1 §2 | `from_bindings` / `to_bindings` round trip | Done | test `bindings_round_trip` |
| 7 | w1 §3 | `PackV2`, `PackFunction`, `AnyPack`, `parse_any` (schema 1/2), `PackV2::facts` | Done | core pack.rs:148 (no unit test for a v2 pack; no bundled pack uses v2) |
| 8 | w1 §3 | `deny_unknown_fields` on PackV2; reject packs over 2 MB | Done | pack.rs:61,79,149 (untested) |
| 9 | w1 §3 | `Lesson` inside PackV2 | Superseded | lessons live in packs/lessons/*.json, loaded by src/lessons.ts; `PackV2.lessons` is unused |
| 10 | w1 §4 | Integration test loads EVERY packs/*.json and expects at least 20 functions with non-empty ids | Partial | tests/packs_v2.rs hardcodes 3 files, so a new pack isn't covered automatically |
| 11 | w2 API | `Found`/`Report` types | Done | src-tauri discovery.rs |
| 12 | w2 API | `menu_shortcuts`: recursive (depth up to 6), TAB or `\x08` separator, `&` stripped | Done | discovery::walk_menu, split_menu_text |
| 13 | w2 API | `uia_shortcuts`: accelerator/keytip/tooltip, 5000-element cap | Done | discovery.rs:43,289 |
| 14 | w2 API | `shortcut_in_text` examples | Done | test `text_shortcuts` |
| 15 | w2 API | `scan` on a worker thread with timeout, dedup by (path, keys) | Done | discovery::scan |
| 16 | w2 API | `scan_cached`: %APPDATA%/KeyGlass/discovered/<exe>.json, 7 days | Done | discovery.rs:44,389; test `cache_round_trip` |
| 17 | w2 Files | Tauri command `discover_app(hwnd)` with 3 s timeout | Done | lib.rs `discover_app` |
| 18 | w2 Tests | `split_menu_text` cases; hidden-window menu test; scan finishes in under 3 s | Done | tests `menu_text_split`, `reads_menu_of_hidden_window_and_scan_finishes` |
| 19 | w2 Goal | Never opens menus, never sends input | Done | discovery.rs is passive (GetMenu/UIA cache only) |
| 20 | w3 §1 | One overlay window "overlay", re-owned with GWLP_HWNDPARENT; `state_for` returns the current target | Done | overlay::ensure_window, present, state_for |
| 21 | w3 §1 | `target-changed` emitted on every show; frontend reloads | Done | overlay.rs:288; main.ts listener |
| 22 | w3 §2 | DWM frame bounds, scale factor, min(1100x560, 92% of work area), centred, clamped; `place_rect` + 4 tests | Done | overlay::place_rect, want_size; tests `centred_over_a_normal_target` … `tiny_target_still_gets_full_size` |
| 23 | w3 §3 | settings.json with serde defaults, corrupt file -> defaults, atomic save, tests | Done | settings.rs; 5 tests |
| 24 | w3 §3 | input.rs honours star_gesture / double_tap_ctrl at runtime | Done | input.rs:106,128 |
| 25 | w3 §3 | Tray check items "Open by drawing a star" / "Open by double-tapping Ctrl" | Done | tray::create |
| 26 | w3 §3 | Commands `get_settings` / `set_settings` | Done | lib.rs |
| 27 | w3 §4 | First-run card (title, 3 lines, "Got it" sets first_run_done) | Done | index.html #first-run; main.ts maybeShowFirstRun |
| 28 | w3 §5 | No window per target; hidden, not destroyed | Done | overlay::ensure_window |
| 29 | w3 Goal | Peek/Palette, Esc, focus, hide on minimize/close, tap/hold/double-tap/star kept | Done | overlay.rs, lib.rs PEEK_PRESS (e2e, not re-run) |
| 30 | w4 | `KeyMatcher`: modifier state only, no buffer, typing never reported, auto-repeat ignored | Done | core keymatch.rs; 5 tests |
| 31 | w4 | `vk_name`, `normalize` | Done | keymatch.rs; test `normalizes_modifier_order_and_case` |
| 32 | w4 | `Progress` record_lookup/use/mute/stage, Gold rule edge cases | Done | learn.rs; tests `records_and_stages_gold_edges`, `two_days_is_not_gold` |
| 33 | w4 | `queue`, `todays_three` (deterministic, rotates, no dups or muted or Gold), `gold`, `weekly_streak`, `nudges` | Done | learn.rs tests |
| 34 | w4 | `load` (corrupt -> default) / `save` (atomic) | Done | test `corrupt_load_and_round_trip` |
| 35 | w5 | manifest.ts PERMISSIONS + `validateManifest` with plain-English errors | Done | src/widgets/manifest.ts; manifest.test.ts |
| 36 | w5 | WidgetHost: iframe with `allow-scripts` and no same-origin, sized; source identity; permission map; 20 calls/s; showTip up to 200 chars | Done | host.ts; host.test.ts (5 tests) |
| 37 | w5 | Calls need the user's GRANT (not only the declaration) | Partial | host checks the declaration, but main.ts:271 grants all 4 permissions to every widget, and there is no grant UI |
| 38 | w5 | today3 widget.json: id, name, perms, size 260x150 | Partial | public/widgets/today3/widget.json size is 260x96 |
| 39 | w5 | today3 page: heading, chips + title rows, empty text, refreshes on events, palette colours | Done | today3/index.html; heading is drawn by the host frame bar (main.ts widgetFrame) |
| 40 | w5 | docs/widgets.md; vitest validates the bundled manifest | Done | docs/widgets.md; test "accepts the bundled widget manifest" |
| 41 | w6 | Exporter (vitest `EXPORT=1`), documented | Done | tools/export.test.ts; docs/explanations.md |
| 42 | w6 | packs/explain/{autocad,rhino,photoshop}.json, covering pack + user pgp/Rhino XML | Done | export.test.ts tests; files have 363/115/47 entries |
| 43 | w6 | Statuses "rules"/"ai-unreviewed"/"reviewed" from the rule dictionary | Superseded | tools/doc_author.py rewrote them from official docs (`ai-checked`: 349/100/36) |
| 44 | w6 | `explainFromData` prefers data and keeps the rules | Done | plain.ts; plain.test "prefers a data entry…" |
| 45 | w6 | ai_author.py: batches of 20, beginner prompt, strict JSON, skips invalid, never overwrites reviewed/rules, atomic | Done | tools/ai_author.py; test_ai_author (4 tests OK) |
| 46 | w6 | OpenRouter key from env, `--dry-run`, 120 s, "LM Studio isn't running…" exit 2 | Done | tests `test_connection_refused_exits_2…`, `test_dry_run…` |
| 47 | w6/docs | Human review workflow ("reviewed" status) | Partial | 0 entries `reviewed`; 17 `ai-unreviewed` (rhino 10, photoshop 7) shown without a label; review-*.md items not ticked |
| 48 | i1 §1 | Backend uses registry string keys (not the AppId enum); acadlt -> autocad | Done | foreground.rs:51, appkey.rs; test `exe_paths_map_to_app_keys` |
| 49 | i1 §1 | Overlay opens over any window except KeyGlass, Progman/WorkerW/Shell_TrayWnd, untitled | Done | appkey::is_excluded_window, foreground.rs:33; test `shell_and_untitled_windows_are_excluded` |
| 50 | i1 §2 | Library per app = Pack + File + Discovered; get_bindings/search over the merged list | Done | funclib.rs; test `merges_pack_user_and_discovered_and_rebuilds_on_change` |
| 51 | i1 §3 | Discovery the first time an app is shown (menu/uia/unknown), background thread, Found->facts, keytip/non-chord skipped, `bindings-changed` | Done | livedisc::maybe_start, chord::facts_from_found; tests in chord.rs, `discovery_policy_follows_registry_sources` |
| 52 | i1 §4 | progress.json loaded at startup, saved off the hook thread | Done | learning::Learner; test `learner_persists_in_the_background_and_reloads` |
| 53 | i1 §4 | Commands record_lookup / get_progress / mute_item (contract) | Done | lib.rs |
| 54 | i1 §4 | Usage counting only when track_usage is on; known set follows app and bindings changes; persisted via channel | Done | usage.rs (5 tests), input.rs kb_proc, refresh_usage |
| 55 | i1 §5 | `name` in target-changed / overlay-show / overlay_state; get_active {key,name} | Done | overlay.rs:288-289,420; appkey::ActiveApp |
| 56 | i1 contract | `progress-changed` after lookup/use/mute | Done | learning::notify |
| 57 | i1/i2 contract | mute_item usable by the user | Partial | backend done; no frontend call (grep: only main.ts mentions record_lookup, nothing calls mute_item) |
| 58 | i2 §1 | Title "<name> shortcuts ▾" for any key | Done | ui.ts appTitle; ui.test "names an exe app…" |
| 59 | i2 §2 | Empty-state sentence; reload on `bindings-changed` | Done | main.ts render/listener (but see gap G3) |
| 60 | i2 §3 | Explanations from packs/explain via Vite | Done | explainfiles.ts (glob, plus the user "best guess" file) |
| 61 | i2 §4 | record_lookup on pick and on hover over 1 s | Done | main.ts showOnKeyboard, hoverBinding |
| 62 | i2 §4 | get_progress on show and on progress-changed; `.gold` keys + "Gold = you know it" chip | Done | main.ts refreshProgress/render; keyboard.ts |
| 63 | i2 §5 | today3 mounted in #widgets, hidden while the drop-down is open; HostApi; app-changed/progress-changed broadcast | Done | main.ts:232-321; placement is now draggable (widgets/drag.ts) instead of fixed top-right |
| 64 | i2 §6 | First-run checkbox (off by default) saves track_usage | Done | index.html #track-usage; main.ts:224 |
| 65 | i2 §7 | Keep js_log lines and the layout self-check | Done | main.ts checkLayout, "dropdown open", "flash" |
| 66 | i2 §8 | vitest: naming, gold class, record_lookup on pick (mock invoke), data preferred, widget hidden | Partial | ui.test / plain.test cover 4 of 5; no mocked-invoke test for record_lookup |
| 67 | spike §2 | File sources: VS Code keybindings.json; later AutoCAD CUIx and Photoshop .kys | Missing | none; registry gives vscode `sources:["pack"]` but no vscode pack exists, so VS Code is never scanned and shows the empty state |
| 68 | spike §5 | "Press Alt" key-tip layer (Alt, F, S…) | Missing | key-tips are found and then dropped (chord::facts_from_found) |
| 69 | spike §4 | Opt-in "Scan this app" that expands menus (Paint: 23 extra shortcuts) | Missing | — |
| 70 | spike caveats | Office/Word, elevated apps, localized menus verified | Missing | not tested |

**Counts (70 rows):** Done 58 · Partial 6 · Missing 4 · Superseded 2.

## 2. Gaps that block a full-functionality V2 (ordered by impact on a complete beginner)

| # | Gap | Suggested implementation | Size |
|---|---|---|---|
| G1 | The tray can't open the guide. There is no tray click handler and no "Open guide" item, so a beginner who forgets the gesture is stuck. If the Ctrl+Shift+/ hotkey fails to register, that only goes to the log. | Add `on_tray_icon_event` (left click) plus an "Open guide" item that shows Palette for the last real target; show a one-time tip when the hotkey is taken. | S |
| G2 | The no-app text is outdated and contradicts "any app": "Open AutoCAD, Rhino or Photoshop…" (main.ts:119) and "No supported app here". Triggering over the desktop does nothing silently (overlay::show returns). | New copy ("Click into any app, then double-tap Ctrl"); show a small centred card when there is no target. | S |
| G3 | The empty state can be permanent. Discovery that finds 0 shortcuts emits nothing (livedisc.rs), so the screen keeps saying "looks in the app's menus the first time". VS Code (row 67) and ribbon/Electron apps get nothing. | Emit `discovery-finished {app, count}`; switch to "This app doesn't list its shortcuts. Here are Windows shortcuts that work everywhere" and show a bundled universal pack (Ctrl+C/V/Z/S, Alt+Tab, Win+…). | M |
| G4 | No "Start here" essentials. No pack sets `essential`, so `essential_triggers` is always empty and Today's 3 falls back to an arbitrary daily rotation of all shortcuts. | Add an `essential` flag to packs/explain or move the bundled packs to schema 2; mark about 10 per app; add a "Start here" filter. | M |
| G5 | Local-AI failures are invisible. If LM Studio isn't running or has no model loaded, the error only goes to %TEMP%\keyglass.log (autoexplain::maybe_start). The tray toggle gives no feedback, and turning it on doesn't re-run for apps already scanned this session. | On toggle, ping `/models`; show a status line in the guide ("Local AI is off / not running – how to start it"); re-run for the active app. | S–M |
| G6 | Learning results are computed but never shown: `queue`, `streakWeeks` and `nudges` (not even exposed as a command), and there is no Mute button (row 57). | Add a "Learning" filter/strip in the drop-down: queue, streak, "you looked up X 3 times – try pressing it"; mute on each row (×). | M |
| G7 | Usage counting can't see typed aliases (AutoCAD/Rhino "L", "C"), so Gold keys and streaks never happen for alias-heavy apps (keymatch ignores plain letters by design). | Opt-in alias matching: letters typed then Enter/Space, kept only when equal to a known alias, never buffered beyond the longest alias. Needs a privacy review. | L |
| G8 | Content isn't human-reviewed: 17 `ai-unreviewed` explanations are shown with no label, 0 entries are `reviewed`, and 4 lessons are hidden as failed (docs/review-lessons.md). | Label unreviewed text like `ai-guess`; work through the docs/review-*.md queues; fix the 4 lessons. | M |
| G9 | No universal Windows/Office coverage: no "Press Alt" key-tip layer (row 68), no opt-in menu expansion (row 69), Office not verified (row 70). | Keep keytip `Found` entries as a separate "Alt" layer in the guide; add a "Scan this app more deeply" button. | M |
| G10 | Discovered shortcuts can't be refreshed. The cache lasts 7 days and is scanned once per session; the tray "Rescan" only re-reads user files. | Make "Rescan" also delete `discovered/<exe>.json` for the active app and clear `livedisc::STARTED`. | S |
| G11 | Customized Ctrl shortcuts are missed: no AutoCAD CUIx or Photoshop .kys parser (row 67). | Add parsers in keyglass-core/parsers as `Origin::File`. | L |
| G12 | Packs can't be extended: schema 2 exists, but there is no user pack folder or import, and the bundled packs are all v1. | Load %APPDATA%/KeyGlass/packs/*.json via parse_any into `Origin::User`; migrate bundled packs to v2. | M |
| G13 | Widgets: no user grant UI and no third-party widget loading (row 37). | Store per-widget grants in settings, ask on first mount, load from %APPDATA%/KeyGlass/widgets. | L |
| G14 | Test debt: packs_v2 hardcodes its file list (row 10); no PackV2/TooLarge unit tests; no mocked record_lookup test (row 66); today3 size differs from the spec (row 38). | Glob packs/*.json in the test; add the 3 small tests; settle the widget size. | S |

## 3. Gaps not in the spec but needed for "accessibility by education" (not in spec)

| # | Area | Finding (evidence) | Suggested fix | Size |
|---|---|---|---|---|
| A1 | Keyboard-only (not in spec) | How/For filter chips and the title button react to `mousedown` only (palette.ts:48, main.ts:184), so Enter/Space does nothing. On-screen keys are `div`s with `mouseenter` only (keyboard.ts:59), so the "point at a lit key" explanations need a mouse. | Use `click` + `keydown`; make keys focusable (roving tabindex, arrows) and show the explanation on focus; add Tab between the search, filters and list. | M |
| A2 | Visible focus (not in spec) | `#search { outline: none }` and no `:focus-visible` styles anywhere in styles.css. | Add a high-visibility focus ring. | S |
| A3 | Screen readers (not in spec) | The search has only a placeholder (no label). The results `ul` has no listbox/option roles or `aria-activedescendant`. `#detail` isn't `aria-live`. Keys have no accessible name. The first-run card isn't focused or trapped. | Add ARIA combobox pattern on search/results, `aria-live="polite"` on #detail, `aria-label` per key ("Ctrl plus S: Save"), focus the card's button. | M |
| A4 | High contrast (not in spec) | Translucent glass over a blurred backdrop, text at opacity 0.55–0.72, and modifier meaning partly carried by colour. There is no `forced-colors`/`prefers-contrast` handling. | Add a `@media (forced-colors: active)` / `prefers-contrast` theme with solid background; never rely on colour alone (text already says "Ctrl", so keep it). | M |
| A5 | Text size (not in spec) | Fixed px fonts as small as 9–11px (key labels .cap/.label 9.5px, counts 11px). The Windows "Text size" setting isn't honoured, and there is no zoom. | Use rem units and a text-size setting (100/125/150%) that also scales the window size; respect Windows text scale factor. | M |
| A6 | Reduced motion (not in spec) | Open/close, flash and drag animations; no `prefers-reduced-motion`. | Wrap animations in a reduced-motion media query. | S |
| A7 | Settings and help (not in spec) | Every setting is tray-only; you can't re-open the welcome card; the welcome card doesn't mention Ctrl+Shift+/ or the tray. | Add a "?"/settings panel in the guide (gestures, usage, AI, text size, reset, show welcome again). | M |
| A8 | Error states (not in spec) | Keyboard/mouse hook failure, hotkey conflict, a corrupt settings/progress file reset to defaults, and AI errors all go only to %TEMP%\keyglass.log (lib.rs log). | Show a "Something isn't working" line in the guide with a "Copy details" button. | S |
| A9 | Data reset and uninstall (not in spec) | NSIS currentUser uninstall leaves %APPDATA%\KeyGlass (settings, progress, discovered, explain, ai.json). There is no "reset my progress / forget this app". | Add "Reset learning data" and "Clear cache" actions; NSIS uninstall hook that asks to delete the data. | S |
| A10 | Start with Windows (not in spec) | No autostart, so a beginner must find and launch KeyGlass every boot. | tauri-plugin-autostart, on by default from the first-run card. | S |
| A11 | Multi-monitor / DPI (not in spec) | Size uses the overlay window's current `scale_factor()` (overlay.rs:125,176), which may belong to the previous monitor when the target is on a monitor with different DPI. Mixed-DPI isn't covered by tests. | Compute scale from `GetDpiForMonitor(target monitor)`; add a pure test; e2e on 2 monitors. | M |
| A12 | Elevated apps (not in spec) | Low-level hooks and GWLP_HWNDPARENT don't work over admin windows (UIPI). Nothing tells the user. | Detect an elevated target (OpenProcessToken fails) and show "KeyGlass can't help in apps run as administrator". | S |
| A13 | Keyboard layout and language (not in spec) | Only a US QWERTY 104-key layout (keyboard.ts/keys.ts); the UI is English only. Non-US users see the wrong key positions. | Read the active layout (GetKeyboardLayout/MapVirtualKey) for key labels; externalize UI strings. | L |
| A14 | Updates and security (not in spec) | No updater (version 0.1.0); `"csp": null` in tauri.conf.json. | Add tauri-plugin-updater; set a strict CSP (widgets are already sandboxed). | M |
| A15 | AI privacy disclosure (not in spec) | `ai.json` can point at a remote endpoint, but the tray label says "my local AI" and doesn't warn when it isn't local. | Show the endpoint host in the toggle and warn if it isn't localhost. | S |

Hard constraint check: there are no keystroke-injection APIs. `SendInput`/`keybd_event` aren't used. The hooks only observe and always `CallNextHookEx` (input.rs). Discovery reads menus and UIA passively (discovery.rs). The constraint holds.

## 4. V2 plan (agreed scope; tick as each lands with tests)

Rule: V2 = every S/M gap below, working and tested. No installer/polish pass until this list is done.

**Getting in and never being stuck**
- [x] G1 Tray: left-click opens the guide over the last app; "Open guide" item; hotkey-conflict tip
- [x] G2 No-app copy for "any app"; card when triggered over the desktop
- [x] G3 Universal Windows shortcuts (Microsoft-sourced, 31, free keys only) so no app is ever empty
- [x] A12 "Can't help in apps run as administrator" message
- [ ] A8 Visible error line in the guide (hook/hotkey/settings/AI) with "Copy details"

**Learning**
- [x] G4 "Start here" essentials (~10 per app) + filter; Today's 3 uses them
- [x] G6 Learning strip: streak, queue, "you looked this up 3 times"; mute per row
- [x] G8 Label `ai-unreviewed` text "not yet checked"; review checklist for Ethan (item 4)

**Local AI and discovery**
- [x] G9/row 69 "Find more shortcuts" menu scan (65bf9a2)
- [x] G5 AI status: ping LM Studio on toggle, status line + how-to, re-run for the active app; normal-build AI notice 4/4
- [x] A15 Show the AI endpoint host; warn when not localhost; normal-build AI notice regression
- [ ] G10 Rescan also forgets the active app's discovered cache

**Settings and help**
- [x] A7 Settings/help panel in the guide: gestures/help, usage, AI, text size, reset data, show welcome again; frontend tests (gesture toggles remain in tray)
- [ ] A10 Start with Windows (on from the first-run card)
- [ ] A9 Reset learning data / clear caches; uninstaller asks about data
- [x] First-run tour: welcome -> "try a lesson"; wired to palette.startLesson and frontend regression

**Accessibility**
- [x] A1 Keyboard-only: chips/title on Enter/Space, focusable keys with arrow keys, Tab order; normal-build a11y 12/12 at each text size
- [x] A2 Visible focus ring; CSS and regression coverage
- [x] A3 Screen reader: combobox/listbox roles, aria-live detail, key labels, focus the welcome card; semantic tests, not a full screen-reader usability certification
- [x] A4 High contrast / forced-colors theme; implemented CSS, OS-mode visual acceptance not claimed
- [x] A5 Text size 100/125/150% (rem units); normal-build keyboard acceptance 12/12 each
- [x] A6 Reduced motion; implemented media query and frontend coverage

**Quality**
- [ ] G14 Test debt (glob packs, PackV2/TooLarge, record_lookup)
- [ ] Header layout shift when content loads (seen in anyapp test)
- [ ] Full desktop suite green on the final build

**Large items: Ethan's decision (2026-11-22)**
- [ ] G7 Count typed commands (AutoCAD/Rhino aliases like L, C) for learning. Privacy-safe: only whole command words that match the app's alias list, typed while that app is in front; never other text, never stored as raw keystrokes.
- [ ] G11 Read the user's own shortcut files: AutoCAD `.cuix` (custom keys) and Photoshop `.kys`.
- [x] G12 User shortcut packs: make/import/export your own pack; shown as "yours" and winning over bundled. Implemented `7a7278f` + `a8f8900`, QA integration `cde5102`; real WebView-to-Rust-to-disk workflow 15/15 in `sandbox-out-user-packs-qa-final/user_packs_check.log` (dedicated Sandbox-only QA build). Normal-release full regression and other V2 gates remain separate.
- Deferred past V2: A13 non-US layouts + translations, G13 third-party widgets, A11 mixed-DPI, A14 updater/CSP.

## 5. Current reconciliation — 2026-11-22 normal-build acceptance

The tables above are the **original baseline**, not the current implementation inventory. Unchecked baseline items must not be described as absent without reading the current code.

| Area | Current disposition | Evidence / remaining boundary |
|---|---|---|
| G1–G4, G6, G8 | Implemented | Tray entry/fallback, essentials, learning strip, explicit unreviewed label; retained from prior reviewed work. |
| G5 / A15 | Implemented, regression covered | `autoexplain.rs`, `ui.ts`, guide notice; server check and non-local endpoint warning. |
| G10 | Implemented; normal-release UI acceptance separate | `livedisc::refresh` bypasses disk/session cache, replaces discovered facts, emits bindings change and restarts explanations; `refresh_shortcuts` also reloads user files. |
| A7 | Implemented | Guide help/settings modal, text-size choices, usage/AI, welcome reopening, confirmed learning reset. Gesture enable/disable remains available through the tray. |
| A8 | Implemented; normal-release UI acceptance separate | Bounded diagnostics in `maintenance.rs`; visible guide problem line, settings errors, Copy details; failed saves and refresh errors remain visible. |
| A10 | Implemented as **explicit opt-in** | Per-user Windows Run registration, quoted exact executable path, post-write read-back, visible checkbox. Nothing enabled on Ethan's host by this work. |
| First-run lesson handoff | Implemented | `first-run-lesson`, `palette.startLesson`; frontend regression test. |
| A1–A6 | Implemented; acceptance matrix records tested sizes | Keyboard access/focus/roles/contrast/reduced motion; app-controlled 100/125/150% text sizes. No claim of mixed-DPI, non-US layouts, or Windows text-scale integration. |
| A9 | Partial | Confirmed learning reset exists; active-app refresh replaces the discovered cache. The uninstall data prompt now ships (0.2.1 asks before deleting `%APPDATA%\KeyGlass`, and a silent uninstall keeps the data by default); the uninstaller also stops the tray app, removes a stale startup entry and deletes nothing else. A clear-all-caches/forget-app action inside the app is still missing. |
| G7 typed commands | **Implemented; all four AutoCAD/Rhino contexts captured from real sessions** | Exact recognized aliases only; no raw text persisted. An alias counts only when focus is not an arbitrary text-entry control (UIA Edit/Document, Win32 Edit/RichEdit) or a dialog (`typed::context_allows`, `typedctx.rs`; identity only). Captured identities: AutoCAD command line (`Edit`/`1`), AutoCAD dynamic input on the canvas (`Edit`/`59648` + `!text_entry`), MText refused (frame class `Afx:…:28:…`, same id, different class), Rhino viewport (`Afx:…`) and autocomplete (`ListBox`) counted, Rhino panels refused. Foreground resolution now uses the owner window's pid, so a frame hosting helper-process children (Chrome webview, D3D view) still resolves to its app. Diagnostics: each completed alias logs `would=` (caret candidate) and `children=`; `caret_present` is presence-only after `GUI_CARETBLINKING` was found to be a blink-phase flag. **Live proof 2026-11-23:** command line (`Edit`/`1`) and canvas dynamic input (`Edit`/`59648`) each logged `counted=true` and raised autocad `L` 3→4→5. Rhino is still unproven live. |
| G11 custom files | Parser/store/library verified; real-app acceptance open | CUIx/KYS fixtures, actual temporary-file loading, changes/default handling, override precedence; File-origin shortcut source labeling fixed. Installed-app behavior needs the separately approved real-app session. |
| G12 packs | Previously accepted on dedicated QA build | See retained 15/15 workflow evidence above. Do not substitute generic normal-build tests for this workflow's evidence. |
| G14 test debt | Improved, not wholly closed | Bundled pack test now enumerates every pack JSON; schema-2 facts/unknown-field/2-MiB boundary tests added. Mocked frontend lookup contract and original widget dimension decision remain distinct audit items. |
| VS Code trust | Resolved conservatively in its isolated worktree | `tools/test_explanation_provenance.py` passes. 126 ai-unreviewed, 1 unknown; no unsupported checked labels. VS Code worktree has not been merged into integration/master. |
| Header layout shift | No causal closure claimed | Retain layout checks; passing generic regression is not proof every content-arrival shift is eliminated. |
| Final acceptance | Merge gate on `7e5558ecb4fed9d9d3a6eb2a82d0e8a979d6d5ca8aef23a93525d6b1fae037fe` | Prior EXE `2d4f1c13…`: 9/10 (basics failed only because earlier suites' learning lookups leaked in; basics now isolates progress.json and passed 9/9). |
| Idle memory | Reduced, not at a "tiny" target | WebView2 MemoryUsageTargetLevel=Low while hidden (`webmem.rs`). Sandbox idle tree 441.9 → 310.1 MB (single samples), main 33 MB, CPU ≈0%. Most of the rest is Edge's fixed helper processes; going lower means replacing WebView2. |
| Deferred platform items | Still deferred by prior decision | G13 third-party widgets, A11 mixed-DPI, A13 translations/non-US layouts, A14 updater/CSP. |

The normal build and full frontend/Rust suites passed after the production fixes. Added tests do not change the executable. Neither V2 as a whole nor master integration is declared complete by this reconciliation.

## 6. Adherence review — 2026-11-23 (master `5a57310`)

Checked the table above against the repository, not against its own prose.

| Claim | Check | Verdict |
|---|---|---|
| G3 "31 universal Windows shortcuts" | `packs/windows-common.json` holds 31 entries | Verified by count; the Microsoft sourcing was not re-checked. |
| G5 / A15 | `src-tauri/src/autoexplain.rs` present | Verified. |
| G10 | `livedisc::refresh` present | Verified. |
| A7 / A8 | `maintenance.rs` bounded diagnostics present | Verified. |
| First-run handoff | `first-run-lesson` and `palette.startLesson` present in `src/` | Verified. |
| G7 | Contexts encoded in `typed.rs` with tests; 178 Rust, 857 frontend, 18 Python tests green | Verified in code; the live count delta is still open. |
| Hard constraint: no keystroke injection | No `SendInput`, `keybd_event` or `mouse_event` in `src-tauri/src` or `crates/*/src`; `CallNextHookEx` 3× in `input.rs` | Holds. |
| G12 "15/15 in `sandbox-out-user-packs-qa-final/user_packs_check.log`" | File absent from disk and from `git log --all` | **Evidence missing** — the claim now rests on prose alone. |
| VS Code trust "`tools/test_explanation_provenance.py` passes" | File exists only in `.worktrees/vscode` (branch `feat/vscode`, unmerged) | Not reproducible from `master`. |
| G14 "record_lookup remains an audit item" | `record_lookup` has unit tests in `learning.rs` | Backend covered; the mocked frontend lookup contract was not re-checked. |

Two documentation defects found:

1. The baseline checklist still shows `[ ]` for G7, G10, A8 and A10 while §5 calls all four implemented. The "baseline, not inventory" note explains it, but a reader who trusts the checkboxes gets the opposite answer.
2. The merge gate hash `7e5558ec…` is not the current executable (`05d87a601cd8afd1…`). Any acceptance recorded against it describes an older binary.

## 7. Live proof — 2026-11-23 09:47 EST (approved keystroke)

Ethan approved one automated keystroke against his open AutoCAD LT 2027 session. The script activates `AfxMDIFrame140u`, sends `L` then `Enter`, cancels with `Esc` (nothing is drawn), then reads `%TEMP%\keyglass.log` and `%APPDATA%\KeyGlass\progress.json`.

| Run | Focus identity at completion | `counted` | autocad `L` uses |
|---|---|---|---|
| Frame activated only | `owned=true text_entry=true caret=true class=Edit id=1` | true | 3 → 4 |
| Client area clicked first | `owned=true text_entry=false caret=true class=Edit id=59648` | true | 4 → 5 |

Both paths count and persist. The caret candidate rule returned `would=false` for both, which confirms the allow-list — not the caret — is what makes G7 work. MText was not exercised: reaching the in-place editor needs a double-click on an entity, which would modify the drawing.

## 8. Installer polish — 2026-11-23 (0.2.1)

`bundle` metadata was thin (no publisher, no description, no category) and the uninstaller was rough: it left `%APPDATA%\KeyGlass` behind without saying so, could not remove a running app's files, and left a startup entry pointing at a deleted exe if "start with Windows" had been on.

| Change | Why |
|---|---|
| `publisher`, `copyright`, `category`, short/long description | Explorer and Settings→Apps now show a real name and description instead of a bare "KeyGlass". |
| `installer.nsh` with `NSIS_HOOK_PREINSTALL` | Stops the tray app before overwriting it, so an upgrade actually replaces the binary instead of failing silently and leaving the old one until reboot. |
| `NSIS_HOOK_PREUNINSTALL` | Removes the `HKCU\…\Run\KeyGlass` value; a stale entry would launch a missing exe at every sign-in. |
| `NSIS_HOOK_POSTUNINSTALL` | Asks once, only when data exists, whether to delete `%APPDATA%\KeyGlass`. Silent uninstalls keep the data (`/SD IDNO`). |
| `webviewInstallMode: downloadBootstrapper, silent` | No WebView2 wizard on a fresh machine. |
| `languages: [English]`, `displayLanguageSelector: false` | Removes a pointless language dialog from a single-language build. |

Verified on this machine end to end: silent install → `0.2.1 | KeyGlass | [D.EF Studio]`; silent uninstall → program folder gone, `progress.json` intact (autocad `L` still 5), no Run value; reinstall → `0.2.1` with the same data. The startup-entry deletion could not be exercised because that option had never been enabled here, so it is unproven rather than proven.

**Item 4 (content review): second-AI pass.** A different model re-checks every flagged/unreviewed explanation and hidden lesson against the official docs; only disagreements go to Ethan (docs/review-disagreements.md). Agreed items become `ai-checked`; disputed ones stay labelled "not yet checked".
