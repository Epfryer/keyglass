#!/usr/bin/env python3
"""KeyGlass Auto-Filer — actual file mover (Windows-compatible).

Moves files from Downloads/Desktop to organized destinations using shutil.move().
"""

import json
import shutil
from pathlib import Path
from datetime import datetime


# Paths
DOWNLOADS = Path("C:/Users/epf20/Downloads")
DESKTOP = Path("C:/Users/epf20/Desktop")
DEST_ROOT = Path("C:/Users/epf20/Documents/00_File System")

# Rules: (extensions, name_patterns, destination)
RULES = [
    # Images → Personal/Images
    ([".jpg", ".jpeg", ".png", ".gif", ".webp", ".bmp", ".tiff", ".tif"], [], "01 Personal/Images"),
    # Vector images → Design Assets/Vectors
    ([".svg", ".ai", ".eps"], [], "01 Personal/Design Assets/Vectors"),
    # PSD → Design Assets/Photoshop
    ([".psd", ".psb"], [], "01 Personal/Design Assets/Photoshop"),
    # PDFs → Business/PDFs
    ([".pdf"], ["plan", "drawing", "spec", "detail", "section", "elevation"], "03 Projects & Apps/CAD/PDFs"),
    ([".pdf"], [], "02 Business/PDFs"),
    # DWG/DXF → CAD
    ([".dwg"], [], "03 Projects & Apps/CAD/DWG"),
    ([".dxf"], [], "03 Projects & Apps/CAD/DXF"),
    # Rhino files → 3D Models/Rhino
    ([".3dm", ".rh"], [], "03 Projects & Apps/3D Models/Rhino"),
    # SketchUp → 3D Models/SketchUp
    ([".skp"], [], "03 Projects & Apps/3D Models/SketchUp"),
    # InDesign → Design Assets/InDesign
    ([".indd", ".indt"], [], "01 Personal/Design Assets/InDesign"),
    # Word docs → Business/Documents
    ([".docx", ".doc"], [], "02 Business/Documents"),
    # Excel sheets → Business/Spreadsheets
    ([".xlsx", ".xls"], [], "02 Business/Spreadsheets"),
    # PowerPoint → Business/Presentations
    ([".pptx", ".ppt"], [], "02 Business/Presentations"),
    # ZIP archives → Archive/Installers
    ([".zip"], [], "99 Archive/Installers"),
    # RAR archives → Archive
    ([".rar"], [], "99 Archive/Installers"),
    # Video files → Personal/Media/Videos
    ([".mp4", ".mov", ".avi", ".mkv", ".webm", ".m4v"], [], "01 Personal/Media/Videos"),
    # Audio files → Personal/Media/Audio
    ([".mp3", ".wav", ".aac", ".flac", ".ogg", ".m4a"], [], "01 Personal/Media/Audio"),
    # Fonts → Design Assets/Fonts
    ([".ttf", ".otf", ".woff", ".woff2", ".eot"], [], "01 Personal/Design Assets/Fonts"),
    # Text/markdown → Business/Documents
    ([".txt", ".md", ".csv"], [], "02 Business/Documents"),
    # Code files → Projects/Dev/Source Code
    ([".js", ".ts", ".jsx", ".tsx", ".html", ".css", ".json", ".xml", ".py", ".rs"], [], "03 Projects & Apps/Dev/Source Code"),
    # Installers (.exe with setup/install) → Archive/Installers
    None,  # special handler for .exe
]

# CUDA cache extensions to skip
CUDA_EXTS = {".pyc", ".pyo", ".str", ".co", ".cuobj"}


def get_destination(path: Path):
    """Determine the destination folder for a file based on rules."""
    name_lower = path.name.lower()
    ext = path.suffix.lower()
    
    # Skip CUDA cache files.
    if ext in CUDA_EXTS:
        return None
    
    # Special handler for .exe installers.
    if ext == ".exe" and ("setup" in name_lower or "install" in name_lower):
        return DEST_ROOT / "99 Archive/Installers"
    
    # Apply rules in order.
    for rule in RULES:
        if rule is None:
            continue
        
        extensions, patterns, dest = rule
        
        # Check extension match.
        ext_match = any(ext == e.lower() for e in extensions)
        if not ext_match:
            continue
        
        # Check name patterns (for PDFs with project keywords).
        if patterns and not any(p.lower() in name_lower for p in patterns):
            continue
        
        return DEST_ROOT / dest
    
    # Catch-all → 00 Inbox.
    return DEST_ROOT / "00 Inbox"


def organize_files(dry_run: bool = False) -> dict:
    """Organize files from Downloads and Desktop."""
    stats = {
        "moved": 0,
        "skipped": 0,
        "errors": [],
        "by_destination": {},
    }
    
    for source in [DOWNLOADS, DESKTOP]:
        if not source.exists():
            continue
        
        files = sorted(source.iterdir())
        
        for path in files:
            if not path.is_file():
                continue
            
            dest = get_destination(path)
            
            if dest is None:
                stats["skipped"] += 1
                continue
            
            # Create destination folder.
            dest.mkdir(parents=True, exist_ok=True)
            
            # Skip if already at destination.
            if path == dest / path.name:
                stats["skipped"] += 1
                continue
            
            try:
                if dry_run:
                    print(f"  👀 {path.name} → {dest}")
                else:
                    shutil.move(str(path), str(dest / path.name))
                    print(f"  ✅ {path.name} → {dest}")
                
                dest_key = str(dest)
                stats["by_destination"][dest_key] = stats["by_destination"].get(dest_key, 0) + 1
                stats["moved"] += 1
                
            except Exception as e:
                print(f"  ❌ {path.name}: {e}")
                stats["errors"].append(str(e))
    
    return stats


def main():
    import argparse
    
    parser = argparse.ArgumentParser(description="KeyGlass Auto-Filer (actual mover)")
    parser.add_argument("--dry-run", action="store_true", help="Preview only")
    args = parser.parse_args()
    
    print(f"\n{'=' * 60}")
    print("KeyGlass Auto-Filer — File Mover")
    print("=" * 60)
    
    stats = organize_files(dry_run=args.dry_run)
    
    print(f"\n{'=' * 60}")
    print(f"Moved: {stats['moved']} | Skipped: {stats['skipped']}")
    if stats["errors"]:
        print(f"Errors: {len(stats['errors'])}")
    
    print("\nBy destination:")
    for dest, count in sorted(stats["by_destination"].items(), key=lambda x: -x[1]):
        print(f"  {dest}: {count} files")


if __name__ == "__main__":
    main()
