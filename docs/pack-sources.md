# Where each pack's shortcuts come from

Every bundled pack is authored from the vendor's own documentation, not from memory.
A shortcut that is confidently wrong teaches a user to press the wrong key in a real
document, which is worse than showing nothing, so the rule is: no pack without a source.

| Pack | Source | Checked |
|---|---|---|
| `autocad-default` | Autodesk AutoCAD keyboard shortcuts (in-product + help.autodesk.com) | before this log |
| `rhino-default` | McNeel Rhino keyboard shortcuts (docs.mcneel.com) | before this log |
| `photoshop-default` | helpx.adobe.com/photoshop/using/default-keyboard-shortcuts.html | before this log |
| `windows-common` | Microsoft Windows keyboard shortcuts (support.microsoft.com) | before this log |
| `illustrator-default` | https://helpx.adobe.com/illustrator/using/default-keyboard-shortcuts.html | 2026-11-23 |

## Rules

- Windows column only. KeyGlass only runs on Windows, and mixing platforms in one pack is
  how a pack ends up telling a Windows user to press Command.
- Trim the list to what a designer actually reaches for. A pack is teaching material, not
  a dump of the vendor's full table: 40-60 bindings that matter beat 300 that do not.
- When a vendor's page is silent on something commonly believed, leave it out rather than
  filling the gap from memory.
- `category` groups bindings in the guide: `Tools`, `File`, `Edit`, `View`, `Panels`.
