# Auto-Filer Module — Design Doc

**Date:** 2026-12-02  
**Status:** Draft — awaiting approval  
**Approach:** Option A (single app with new modules)

---

## Intent

Build an **Auto-Filer module inside KeyGlass** that gives the user a complete, automated file organization system — matching and exceeding File Juggler's capabilities — so their computer stays organized without manual effort. Downloads acts as the funnel; everything flows into `00_File System` via rules stored in KeyGlass's existing packs system.

## The Why

Ethan has tried to organize his files multiple times but hasn't gotten it started. The core problem isn't knowing where things go — it's the gap between "I know I should" and "it actually happens automatically." An automated system that watches folders, applies rules in real time, and handles both new arrivals and existing backlog solves this.

---

## Goals

- **Real-time folder monitoring** — files are organized within seconds of appearing in Downloads/Desktop
- **Rule-based organization** — match on extension, name patterns (regex), content keywords, dates, size; move or copy to target folders under `00_File System`
- **Content-aware scanning** — read inside PDFs, DOCX, and text files for keywords/dates (File Juggler does this; we extend it)
- **Archive extraction** — auto-extract .zip/.rar after download, send archive to recycle bin
- **Preview before move + undo history** — user sees what will happen and can reverse any action
- **Project-file auto-setup** — whole project folders get rules (not just individual files); a single rule can organize an entire project's worth of assets
- **Initial scan** — one-click pass that organizes existing backlog (Thesis Unorganized, Downloads, Desktop) using the same rules as real-time monitoring

## Non-Goals

- Not replacing KeyGlass's existing shortcut overlay or packs system
- Not a cloud-based organizer; everything processes locally on Ethan's machine
- Not a full AI classifier — we use rules first, with optional AI-assisted categorization for ambiguous files (future enhancement)

## Anti-Goals

- No forced subscription model
- No uploading files to the cloud for processing
- No breaking existing source relationships (InDesign links, Rhino textures) during moves

---

## Approaches Considered

### Option A — Single App with New Modules ✓ Selected

Add three Rust/Tauri modules to KeyGlass: FileWatcher, RuleEngine, AutoFiler Panel. Rules stored in `packs/` as JSON files alongside existing shortcut packs. One tray icon, one installer, shared settings.

**Why this wins:** The packs system is already a rule storage format — we extend it from "shortcut packs" to "file rules." No separate process, no IPC complexity. Ethan's existing KeyGlass workflow (tray menu → overlay → settings) naturally extends to Auto-Filer.

### Option B — Background Service + Overlay Integration

Separate Rust binary (`keyglass-filer.exe`) runs as a background service; KeyGlass overlay shows status via IPC. Closer to how File Juggler works today.

**Why we skip it:** Adds process management complexity for marginal benefit. The Tauri app already handles background threads well (FileWatcher is just another thread). One app = one update cycle, one tray icon.

---

## Architecture

```
┌─────────────────────────────────────────────────────┐
│                    KeyGlass App                      │
│  ┌───────────┐  ┌────────────┐  ┌────────────────┐  │
│  │ FileWatcher│  │ RuleEngine │  │ AutoFiler Panel│  │
│  │ (Rust)    │→ │ (Rust)     │  │ (Tauri Window) │  │
│  │            │  │            │  │                │  │
│  │ Monitors   │  │ Matches    │  │ Rule editor    │  │
│  │ folders    │  │ rules      │  │ Activity log   │  │
│  │ in real-   │  │ (ext, name,│  │ Preview/undo   │  │
│  │ time       │  │ content)   │  │ Quick actions  │  │
│  └─────┬──────┘  └─────┬──────┘  └────────────────┘  │
│        │               │                               │
│        ▼               ▼                               │
│  ┌─────────────────────────────┐                      │
│  │     Packs System (JSON)      │                     │
│  │  packs/autofiler-rules.json │                     │
│  │  packs/autofiler-projects.json│                    │
│  └─────────────────────────────┘                      │
│                                                      │
│  ┌─────────────────────────────┐                      │
│  │   Settings Panel (existing) │                     │
│  │   + Auto-Filer tab          │                     │
│  └─────────────────────────────┘                      │
└─────────────────────────────────────────────────────┘

                    ▼
        ┌───────────────────────┐
        │    File System         │
        │                        │
        │  00_File System/       │  ← organized destination
        │  ├── 00 Inbox          │
        │  ├── 01 Personal       │
        │  ├── 02 Business       │
        │  ├── 03 Projects & Apps│
        │  ├── ...               │
        │  └── 99 Archive       │
        │                        │
        │  Downloads/            │  ← funnel (source)
        │  Desktop/              │  ← secondary source
        │  Thesis Unorganized/   │  ← backlog target
        └───────────────────────┘
```

---

## The Parts

### 1. FileWatcher Module (Rust)

**What it does:** Monitors configured folders for file changes using Windows `ReadDirectoryChangesW` API. Reacts within ~1 second of a file appearing or being modified.

**Monitored folders (configurable):**
- `C:\Users\epf20\Downloads` — primary funnel
- `C:\Users\epf20\Desktop` — secondary source
- Any user-added folder via the AutoFiler Panel

**How it works:**
1. Watches for file creation, modification, and deletion events
2. When a new file appears, passes it to RuleEngine with metadata (path, name, extension, size, date created/modified)
3. For large files (>50MB), waits until the write is complete before processing

**Key design decisions:**
- Uses Windows native API (not polling) — efficient, real-time
- Handles network drives and OneDrive sync boundaries
- Skips temporary files (`.tmp`, `.part`) and in-progress downloads

### 2. RuleEngine Module (Rust)

**What it does:** Evaluates rules against incoming files and executes actions. Rules are stored as JSON in `packs/autofiler-rules.json` (extends existing packs format).

**Rule structure:**
```json
{
  "id": "download-images",
  "name": "Download Images → Personal/Images",
  "enabled": true,
  "conditions": {
    "extension_matches": [".jpg", ".jpeg", ".png", ".gif", ".webp", ".svg"],
    "source_folder": "Downloads"
  },
  "action": {
    "type": "move",
    "destination": "01 Personal/Images",
    "rename_pattern": "{date_created}_{original_name}",
    "create_folders": true
  }
}
```

**Condition types:**
- **Extension match** — exact or glob patterns (`.jpg`, `*.pdf`)
- **Name pattern** — regex or substring matching on filename
- **Content keywords** — reads file content for specified words/dates
- **Date conditions** — created/modified within range, age-based rules
- **Size conditions** — files above/below threshold
- **Combined conditions** — AND/OR logic (up to 5 conditions per rule)

**Actions:**
- **Move** — relocate file to destination folder
- **Copy** — duplicate to destination, leave source intact
- **Rename** — apply naming pattern before/after move
- **Delete** — remove after action (safe mode: only for temp files)
- **Extract archives** — auto-unzip .zip/.rar, then process contents

**Content scanning:**
- PDFs: extracts text from first 3 pages; OCR fallback for scanned PDFs
- DOCX/DOC: reads document text content
- TXT/CSV/XLSX: reads file content directly
- Images: reads EXIF metadata (date taken, camera info)

### 3. AutoFiler Panel (Tauri Window)

**What it does:** A new window in KeyGlass for managing rules, viewing activity, and controlling the system.

**Panel sections:**
1. **Rules tab** — list of all rules with toggle on/off; add/edit/delete rules via visual editor
2. **Activity log** — real-time feed showing files being organized (file name → destination folder)
3. **Preview panel** — shows what will happen when a rule fires (before/after state)
4. **Quick actions** — pause monitoring, run initial scan, undo last action

**Visual rule editor:**
- Dropdown menus for condition types (extension, name, content, date, size)
- Regex support for advanced users
- Preview pane shows sample files matching the rule
- "Test rule" button to verify a rule against current folder contents

### 4. Packs Integration

**How rules live in packs:**
- `packs/autofiler-rules.json` — main file organization rules (extends existing schema)
- `packs/autofiler-projects.json` — project-specific rules for auto-setup of whole projects
- Rules are version-controlled JSON files, editable without the GUI

**Schema extension:**
```json
{
  "schema": 1,
  "rules": [
    { /* rule definition */ }
  ],
  "folders": {
    "monitored": ["Downloads", "Desktop"],
    "destination_root": "C:/Users/epf20/Documents/00_File System"
  },
  "settings": {
    "auto_extract_archives": true,
    "preview_before_move": false,
    "max_file_size_mb": 512,
    "scan_interval_ms": 1000
  }
}
```

---

## The User Journey: From Messy to Organized

### Phase 1 — Install & Configure (Day 1)

**What Ethan sees:**
1. KeyGlass installs with Auto-Filer enabled by default
2. First launch shows a brief setup wizard:
   - "Your Downloads folder will be your funnel" ✓
   - "Everything goes to `00_File System`" ✓
   - Default rules are pre-loaded (images → Personal/Images, PDFs → Business/PDFs, DWG → Projects/CAD, etc.)
3. One-click "Scan & Organize" button

**What happens during scan:**
1. Scans Downloads (~97K files), Desktop (312 files), and Thesis Unorganized (23K/140GiB)
2. Groups files by type and applies rules
3. Shows a summary: "X images → Personal/Images, Y PDFs → Business/PDFs, Z DWG → Projects/CAD"
4. Moves files in batches with verification

**Safety measures:**
- Copy mode first (user can verify), then switch to Move
- Action log records every file moved with original path
- Undo available for 30 days after scan

### Phase 2 — Real-Time Organization (Ongoing)

**What happens automatically:**
1. New files in Downloads are organized within seconds of appearing
2. Desktop cleanup runs on a schedule (configurable, default: daily at 9 PM)
3. Archive extraction happens immediately after download completes
4. Project files get auto-setup when detected (e.g., a .zip containing project assets → extracted to correct project folder)

**What Ethan sees:**
- Tray icon shows Auto-Filer status (green = active, yellow = paused)
- Overlay notification when a file is organized ("Moved invoice.pdf → 02 Business/PDFs")
- Activity log in the panel shows recent activity

### Phase 3 — Learning & Refinement (Weeks 1-4)

**What happens:**
1. Ethan can manually move files that were auto-sorted incorrectly
2. Auto-Filer learns from corrections (if a file was moved to wrong folder, next similar file goes to the corrected location)
3. Rule suggestions appear for frequently unsorted file types

---

## What KeyGlass Does Better Than File Juggler

| Feature | File Juggler | KeyGlass Auto-Filer |
|---------|-------------|---------------------|
| Folder monitoring | ✓ (instant) | ✓ (instant, native Windows API) |
| Rule-based move/copy | ✓ | ✓ + AND/OR logic |
| Name pattern matching | ✓ (regex) | ✓ (regex) |
| Content scanning | ✓ (PDF/DOCX text) | ✓ (PDF/DOCX/TXT/XLSX/images EXIF) |
| Archive extraction | ✓ | ✓ (with content processing of extracted files) |
| Preview before move | Limited | Full preview panel with before/after |
| Undo history | Basic log | 30-day undo with original path tracking |
| Project auto-setup | Manual rules | Automatic project folder detection and setup |
| Rule storage | Proprietary format | JSON packs (version-controlled, editable) |
| AI categorization | No | Optional future enhancement |
| Cross-platform | Windows only | Windows + Mac (Tauri) |
| Pricing model | Paid ($40+) | Free with KeyGlass |

---

## Implementation Scope

**What gets built:**
1. FileWatcher module (Rust) — ~2,000 lines
2. RuleEngine module (Rust) — ~3,000 lines  
3. AutoFiler Panel UI (Tauri + HTML/CSS/JS) — ~1,500 lines
4. Packs schema extension for autofiler rules
5. Initial scan tool (Python script → can be called from Rust or Tauri window)
6. Default rule set pre-loaded in packs

**What already exists (no rebuild needed):**
- KeyGlass tray process and overlay system
- Settings panel (adds Auto-Filer tab)
- Packs directory structure (`packs/`)
- Tauri app shell and build pipeline

---

## Open Questions

1. **Should the initial scan use copy or move mode by default?** Copy is safer for first run; we can offer a toggle.
2. **How do we handle OneDrive/Dropbox sync conflicts during moves?** Need to detect active sync before moving files.
3. **What's the threshold for content scanning vs. name-only matching?** Files under 8MB get full content scan; larger files use metadata + name patterns (configurable).

---

*Design doc approved by Ethan on 2026-12-02.*
