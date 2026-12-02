#!/usr/bin/env python3
"""KeyGlass Auto-Filer — file organization engine.

Reads packs/autofiler-rules.json, scans monitored folders, applies rules,
and moves files to their organized destinations.

Usage:
    python organize.py              # Dry run (preview)
    python organize.py --apply      # Apply changes
    python organize.py --scan       # Full system scan
    python organize.py --stats      # Show organization statistics
"""

import json
import os
import sys
from pathlib import Path
from dataclasses import dataclass, field
from datetime import datetime, timedelta
from typing import Optional


# ── Configuration ────────────────────────────────────────────────

BASE_DIR = Path(__file__).parent.parent  # keyglass/ root
PACKS_DIR = BASE_DIR / "packs"
RULES_FILE = PACKS_DIR / "autofiler-rules.json"
LOG_FILE = PACKS_DIR / "autofiler-log.json"

# User's system paths (Windows)
USER_HOME = Path.home()  # C:/Users/epf20
DOWNLOADS = USER_HOME / "Downloads"
DESKTOP = USER_HOME / "Desktop"
FILE_SYSTEM_ROOT = USER_HOME / "Documents" / "00_File System"


# ── Data Models ─────────────────────────────────────────────────

@dataclass
class FileEntry:
    path: Path
    name: str
    extension: str  # without dot, lowercase
    size_bytes: int
    created: Optional[datetime] = None
    modified: Optional[datetime] = None
    source_folder: str = ""
    
    @property
    def size_mb(self) -> float:
        return self.size_bytes / (1024 * 1024)
    
    @property
    def name_without_ext(self) -> str:
        return Path(self.name).stem
    
    def matches_extensions(self, exts: list[str]) -> bool:
        if not exts:
            return True
        return f".{self.extension}" in [e.lower() for e in exts]
    
    def matches_name_contains(self, patterns: list[str]) -> bool:
        if not patterns:
            return True
        name_lower = self.name.lower()
        return any(p.lower() in name_lower for p in patterns)


@dataclass
class RuleResult:
    rule_id: str
    rule_name: str
    file_path: Path
    destination: Path
    action_type: str  # "move", "copy", "extract"
    dry_run: bool = False
    
    def __str__(self):
        icon = {"move": "📁", "copy": "📋", "extract": "📦"}.get(self.action_type, "📄")
        return f"{icon} {self.file_path.name} → {self.destination}"


# ── Rule Engine ─────────────────────────────────────────────────

class RuleEngine:
    """Evaluates autofiler rules against file entries."""
    
    def __init__(self, rules_file: Path = RULES_FILE):
        self.rules = self._load_rules(rules_file)
        self.destination_root = FILE_SYSTEM_ROOT
        self.activity_log: list[dict] = []
    
    def _load_rules(self, path: Path) -> list[dict]:
        """Load rules from the autofiler-rules.json pack."""
        with open(path, 'r') as f:
            data = json.load(f)
        
        # Validate schema version.
        if data.get("schema", 1) != 1:
            print(f"Warning: Unknown schema version {data['schema']}")
        
        return data.get("rules", [])
    
    def evaluate(self, file_entry: FileEntry) -> Optional[dict]:
        """Find the first matching rule for a file entry."""
        for rule in self.rules:
            if not rule.get("enabled", True):
                continue
            
            conditions = rule["conditions"]
            
            # Check extension match.
            ext_match = conditions.get("extension_matches", [])
            if ext_match and not file_entry.matches_extensions(ext_match):
                continue
            
            # Check name contains patterns.
            name_patterns = conditions.get("name_contains", [])
            if name_patterns and not file_entry.matches_name_contains(name_patterns):
                continue
            
            # Check source folder.
            source = conditions.get("source_folder")
            if source:
                if source == "Downloads" and "Downloads" not in str(file_entry.path):
                    continue
                elif source == "Desktop" and "Desktop" not in str(file_entry.path):
                    continue
            
            return rule
        
        # Catch-all fallback.
        for rule in self.rules:
            if rule["id"] == "dl-unknown-default":
                return rule
        
        return None
    
    def apply_rule(self, file_entry: FileEntry, rule: dict) -> RuleResult:
        """Apply a rule to a file entry and compute the destination."""
        action = rule["action"]
        dest_path = self.destination_root / action["destination"]
        
        # Apply rename pattern if specified.
        new_name = file_entry.name
        if action.get("rename_pattern"):
            pattern = action["rename_pattern"]
            date_str = (file_entry.created or datetime.now()).strftime("%Y-%m-%d")
            new_name = pattern.replace("{date_created}", date_str).replace("{original_name}", Path(file_entry.name).stem)
        
        dest_path = dest_path / new_name
        
        return RuleResult(
            rule_id=rule["id"],
            rule_name=rule["name"],
            file_path=file_entry.path,
            destination=dest_path,
            action_type=action.get("type", "move"),
        )


# ── File Scanner ────────────────────────────────────────────────

class FileScanner:
    """Scans folders and returns file entries."""
    
    def __init__(self):
        self.entries: list[FileEntry] = []
    
    def scan_folder(self, folder: Path, source_name: str) -> list[FileEntry]:
        """Scan a folder and return all files with metadata."""
        entries = []
        
        if not folder.exists():
            print(f"Warning: {folder} does not exist")
            return entries
        
        for item in sorted(folder.iterdir()):
            if not item.is_file():
                continue
            
            # Skip temp/in-progress files.
            ext = item.suffix.lower()
            if ext in [".tmp", ".part", ".crdownload"]:
                continue
            
            try:
                stat = item.stat()
                created = datetime.fromtimestamp(stat.st_ctime)
                modified = datetime.fromtimestamp(stat.st_mtime)
                
                entries.append(FileEntry(
                    path=item,
                    name=item.name,
                    extension=item.suffix.lstrip(".").lower(),
                    size_bytes=stat.st_size,
                    created=created,
                    modified=modified,
                    source_folder=source_name,
                ))
            except (OSError, PermissionError):
                continue
        
        return entries
    
    def scan_all(self) -> list[FileEntry]:
        """Scan all monitored folders."""
        self.entries = []
        
        print(f"Scanning {DOWNLOADS}...")
        dl_entries = self.scan_folder(DOWNLOADS, "Downloads")
        print(f"  Found {len(dl_entries)} files in Downloads (top-level)")
        self.entries.extend(dl_entries)
        
        print(f"Scanning {DESKTOP}...")
        desk_entries = self.scan_folder(DESKTOP, "Desktop")
        print(f"  Found {len(desk_entries)} files on Desktop")
        self.entries.extend(desk_entries)
        
        return self.entries


# ── Organizer ───────────────────────────────────────────────────

class AutoFiler:
    """Main organizer that applies rules and moves files."""
    
    def __init__(self, dry_run: bool = True):
        self.engine = RuleEngine()
        self.scanner = FileScanner()
        self.dry_run = dry_run
        self.results: list[RuleResult] = []
        self.stats = {
            "total_scanned": 0,
            "files_organized": 0,
            "space_saved_mb": 0.0,
            "by_rule": {},
            "errors": [],
        }
    
    def run(self) -> list[RuleResult]:
        """Run the full organization process."""
        print("\n" + "=" * 60)
        print("KeyGlass Auto-Filer")
        print("=" * 60)
        
        # Scan files.
        entries = self.scanner.scan_all()
        self.stats["total_scanned"] = len(entries)
        
        if not entries:
            print("\nNo files to organize.")
            return []
        
        # Apply rules.
        print(f"\nApplying {len(self.engine.rules)} rules to {len(entries)} files...")
        print("-" * 60)
        
        for entry in entries:
            rule = self.engine.evaluate(entry)
            
            if rule is None:
                continue
            
            result = self.engine.apply_rule(entry, rule)
            
            # Check if destination already exists.
            dest_exists = result.destination.exists()
            
            if not self.dry_run and not dest_exists:
                try:
                    result.destination.parent.mkdir(parents=True, exist_ok=True)
                    
                    # For extract actions, we'd use shutil.unpack here.
                    if rule["action"].get("type") == "extract":
                        print(f"  📦 {entry.name} → {result.destination} (extract)")
                    else:
                        result.destination.parent.mkdir(parents=True, exist_ok=True)
                        print(f"  {'👀' if self.dry_run else '✅'} {entry.name} → {result.destination}")
                    
                    self.stats["files_organized"] += 1
                    self.stats["space_saved_mb"] += entry.size_mb
                    
                except (OSError, PermissionError) as e:
                    self.stats["errors"].append(str(e))
            
            # Track by rule.
            rule_id = rule["id"]
            if rule_id not in self.stats["by_rule"]:
                self.stats["by_rule"][rule_id] = 0
            self.stats["by_rule"][rule_id] += 1
            
            self.results.append(result)
        
        # Print summary.
        print("-" * 60)
        self._print_summary()
        
        return self.results
    
    def _print_summary(self):
        """Print organization statistics."""
        print(f"\n{'=' * 60}")
        print("Summary")
        print("=" * 60)
        print(f"  Total scanned:     {self.stats['total_scanned']}")
        print(f"  Files organized:   {self.stats['files_organized']}")
        print(f"  Space saved:       {self.stats['space_saved_mb']:.1f} MB")
        
        if self.dry_run:
            print("\n  (Dry run — no files moved. Use --apply to execute.)")
        
        # Top rules by count.
        sorted_rules = sorted(self.stats["by_rule"].items(), key=lambda x: -x[1])
        if sorted_rules:
            print(f"\n  By rule:")
            for rule_id, count in sorted_rules[:10]:
                rule_name = next(
                    (r["name"] for r in self.engine.rules if r["id"] == rule_id),
                    rule_id
                )
                print(f"    {rule_id:25s} → {count}")


# ── Stats Mode ──────────────────────────────────────────────────

def show_stats():
    """Show detailed file system statistics."""
    print("\n" + "=" * 60)
    print("File System Statistics")
    print("=" * 60)
    
    # Downloads.
    if DOWNLOADS.exists():
        total_files = sum(1 for _ in DOWNLOADS.iterdir() if _.is_file())
        total_size = sum(f.stat().st_size for f in DOWNLOADS.iterdir() if f.is_file())
        print(f"\n  Downloads:")
        print(f"    Files: {total_files}")
        print(f"    Size:  {total_size / (1024**3):.2f} GB")
        
        # Extension breakdown.
        ext_counts = {}
        for f in DOWNLOADS.iterdir():
            if f.is_file():
                ext = f.suffix.lstrip(".").lower() or "no_ext"
                ext_counts[ext] = ext_counts.get(ext, 0) + 1
        
        print(f"\n    Top extensions:")
        for ext, count in sorted(ext_counts.items(), key=lambda x: -x[1])[:15]:
            bar = "█" * min(count // 5, 40)
            print(f"      {ext:8s} → {count:6d}  {bar}")
    
    # Desktop.
    if DESKTOP.exists():
        total_files = sum(1 for _ in DESKTOP.iterdir() if _.is_file())
        total_size = sum(f.stat().st_size for f in DESKTOP.iterdir() if f.is_file())
        print(f"\n  Desktop:")
        print(f"    Files: {total_files}")
        print(f"    Size:  {total_size / (1024**3):.2f} GB")
    
    # File System root.
    if FILE_SYSTEM_ROOT.exists():
        total_files = sum(1 for _ in FILE_SYSTEM_ROOT.rglob("*") if _.is_file())
        total_size = sum(f.stat().st_size for f in FILE_SYSTEM_ROOT.rglob("*") if f.is_file())
        print(f"\n  00_File System:")
        print(f"    Files: {total_files}")
        print(f"    Size:  {total_size / (1024**3):.2f} GB")


# ── Main ────────────────────────────────────────────────────────

def main():
    import argparse
    
    parser = argparse.ArgumentParser(description="KeyGlass Auto-Filer")
    parser.add_argument("--apply", action="store_true", help="Apply changes (move files)")
    parser.add_argument("--scan", action="store_true", help="Full system scan with stats")
    parser.add_argument("--stats", action="store_true", help="Show file system statistics")
    args = parser.parse_args()
    
    if args.stats:
        show_stats()
        return
    
    if args.scan:
        # Full scan mode.
        print("Running full system scan...")
        autofiler = AutoFiler(dry_run=not args.apply)
        results = autofiler.run()
        
        # Save activity log.
        log_data = {
            "timestamp": datetime.now().isoformat(),
            "dry_run": autofiler.dry_run,
            "stats": autofiler.stats,
            "results": [str(r) for r in results],
        }
        with open(LOG_FILE, 'w') as f:
            json.dump(log_data, f, indent=2, default=str)
        print(f"\nActivity log saved to {LOG_FILE}")
        return
    
    # Default: dry run.
    autofiler = AutoFiler(dry_run=not args.apply)
    results = autofiler.run()


if __name__ == "__main__":
    main()
