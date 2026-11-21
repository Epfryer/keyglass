# Spike: can KeyGlass find shortcuts in ANY app, with no pack?

Date: 2026-11-21. Throwaway probe: `spikes/menuspike.py` (Python + comtypes, read-only).
Ran against apps open on Ethan's PC. Three sources tried:

- **win32**: classic menu bar (`GetMenu`), items look like `&Save\tCtrl+S`
- **uia**: Windows UI Automation (screen-reader layer): `AcceleratorKey`, `AccessKey`
  (Alt key-tips), and shortcuts written in names/tooltips like "Bold (Ctrl+B)"
- **expand**: open each top-level menu through UI Automation, read the items, close it
  (briefly visible; never clicks a command)

## Results (measured)

| App | win32 menu | UIA, passive | UIA, menus opened | Verdict |
|---|---|---|---|---|
| **Rhino 8** | 1,020 menu items, **44 with shortcuts** (File, Edit, View, Zoom, Visibility, Groups, Blocks...). Separator is `\b`, not `\t`, for right-aligned text | 18 Alt key-tips | n/a | **Excellent.** Full command tree for free. Combined with the alias XML we already read, Rhino is covered |
| **AutoCAD LT 2027** | 0 (ribbon UI) | 635 elements, 4 key-tips, 2.3 s scan | n/a | **Nothing useful.** Keep reading `acadlt.pgp` (found at `%APPDATA%/Autodesk/AutoCAD LT 2027/R33/enu/Support/acadlt.pgp`); CUIx parser needed for Ctrl shortcuts |
| **Photoshop 2027** | 0 | 172 elements, 13 key-tips, 14 shortcuts in tooltip text | 11 menu items, 0 shortcuts | **Weak.** Menus are custom-drawn. Need `.kys` parser + built-in pack |
| **Paint (Win 11)** | 0 | 3 accelerators (Save, Undo, Redo), 35 Alt key-tips | 74 items, **23 shortcuts** (New, Open, Save as, Rulers Ctrl+R, Gridlines Ctrl+G, Full screen F11...) | **Good**, if we open menus |
| **Notepad (Win 11)** | 0 | 14 key-tips; "Bold (Ctrl+B)", "Italic (Ctrl+I)" in names | 0 (menus didn't expose through this path) | **Partial** |
| **File Explorer** | 0 | 4 accelerators (Back Alt+Left, Forward Alt+Right, Up Alt+Up, Refresh F5), 2 in text (view modes Ctrl+Shift+2/6) | 6 items, 0 shortcuts | **Partial** |
| **VS Code** | 0 | 13 elements (Electron exposes almost nothing) | 0 | **Nothing from UI.** Read `keybindings.json` + VS Code's built-in defaults instead (file source) |
| **Word** | not tested: launching Word from the agent didn't produce a window (sign-in/activation prompt?) | | | Retest with Word open by hand. Office ribbons have rich key-tips |

Scans are fast: 0.02–0.4 s per app (AutoCAD 2.3 s, ribbon is big). Fine for a one-time
scan the first time an app is seen, cached afterwards.

## What this means for the architecture

1. **"Works with any app" is real, but in three tiers**, not one:
   - *Menu apps* (Rhino, classic Win32/WinForms/WPF apps, Paint): auto-discovery gives real
     shortcuts and a full command list. Free coverage.
   - *Ribbon / custom-drawn apps* (AutoCAD, Photoshop, Office): discovery gives only Alt
     key-tips and a few tooltips. **File parsers + packs** carry them.
   - *Electron/web apps* (VS Code, Slack, Figma desktop, Discord): UI gives nothing; config
     files (`keybindings.json`) or packs.
2. So the **source registry** (roadmap step 2) needs exactly these source kinds:
   `menu` (win32), `uia` (accelerators/key-tips/tooltip text), `file` (pgp, Rhino XML,
   keybindings.json, later CUIx/.kys), `pack` (curated). Merge by command, with
   pack > file > discovered for wording.
3. Rhino's 1,020-item menu tree is a **command catalogue**, not just shortcuts: it can seed
   plain-English explanations (AI author, step 6) and the "you used the menu" signal (step 4).
4. Opening menus to read them is visible to the user; do it only on request ("Scan this
   app") or not at all. Passive win32 + UIA scans are invisible and safe.
5. Alt key-tips (Paint `Save → Alt, S, A`, Rhino 18 top-level) are a teachable shortcut
   family nobody shows. Worth a "Press Alt" layer.

## Not tested / caveats
- Word/Excel (see above), elevated apps, apps with localized (non-English) menus.
- Menus that change with context (Rhino's menus are static; most apps' are).
- UIA can be slow or hang on some apps. The real implementation needs a timeout and must run off the UI thread.
