"""Guided real-app acceptance on Ethan's desktop. OBSERVE ONLY.

This script never sends a key or click to AutoCAD, Rhino or Photoshop. It starts KeyGlass with
debug logging, asks the person at the keyboard to do one thing at a time, then reads KeyGlass's
own log. Typed-alias log lines contain control identity only (class / automation id / role).

Run:  python tests/realapp_session.py            (all steps)
      python tests/realapp_session.py autocad    (one app: autocad | rhino | photoshop)
      python tests/realapp_session.py verify     (4-step re-check of the open controls)
Results: %LOCALAPPDATA%/Temp/keyglass-realapp-<timestamp>.json
"""
import csv, datetime, json, os, re, subprocess, sys, time
from pathlib import Path

EXE = os.environ.get('KEYGLASS_EXE', r'C:\Users\epf20\dev\keyglass\.worktrees\integration-v2\target\release\keyglass.exe')
LOG = os.path.join(os.environ['LOCALAPPDATA'], 'Temp', 'keyglass.log')
OUT = os.path.join(os.environ['LOCALAPPDATA'], 'Temp', f'keyglass-realapp-{datetime.datetime.now():%Y-%m-%dT%H%M%S-%f}.json')
PROGRESS = Path(os.environ['APPDATA']) / 'KeyGlass' / 'progress.json'
results = []

def log():
    return Path(LOG).read_text(errors='replace') if os.path.exists(LOG) else ''

def usage_count(app, trigger):
    """Read the exact persisted use count without modifying learning progress."""
    try:
        if not PROGRESS.exists():
            return 0
        saved = json.loads(PROGRESS.read_text(encoding='utf-8'))
        uses = saved['apps'].get(app, {}).get('items', {}).get(trigger, {}).get('uses', 0)
        return uses if type(uses) is int and uses >= 0 else None
    except (OSError, ValueError, TypeError, KeyError, AttributeError):
        return None

def save():
    """Write what we have so far, so a crash or Ctrl-C never loses the evidence."""
    Path(OUT).write_text(json.dumps({'exe': EXE, 'results': results}, indent=2, default=str), encoding='utf-8')

def ensure_no_keyglass(wait_seconds=0):
    """Never disturb an instance that may belong to Ethan; wait for him to quit it by hand."""
    deadline = time.monotonic() + wait_seconds
    announced = False
    while True:
        try:
            found = subprocess.run(
                ['tasklist', '/FI', 'IMAGENAME eq keyglass.exe', '/FO', 'CSV', '/NH'],
                capture_output=True, text=True, check=True, timeout=10,
            )
        except (OSError, subprocess.CalledProcessError, subprocess.TimeoutExpired) as exc:
            raise SystemExit(f'Cannot check for an existing KeyGlass process: {exc}') from exc
        if found.returncode != 0:
            raise SystemExit(f'tasklist failed with exit code {found.returncode}; refusing the guided test.')
        if not found.stdout.strip():
            raise SystemExit('tasklist returned no data; refusing the guided test.')
        rows = list(csv.reader(found.stdout.splitlines()))
        if any(row and row[0].strip().casefold() == 'keyglass.exe' for row in rows):
            if time.monotonic() >= deadline:
                raise SystemExit('KeyGlass is still running. Quit it from the tray before this guided test; nothing was changed.')
            if not announced:
                print('KeyGlass is running. Right-click its tray icon and choose Quit; waiting for it to close...')
                announced = True
            time.sleep(2)
            continue
        if not found.stdout.strip().startswith('INFO: No tasks are running'):
            raise SystemExit('Cannot interpret tasklist output; refusing to start the guided test.')
        return

def step(app, name, instruction, judge, usage_key=None, expected_delta=None):
    """Show the instruction, wait for Enter, then judge only the new log lines.

    The person has to move focus twice per step (do it in the app, then record it here), so this
    loop is deliberately forgiving: text typed into this window instead of the app is caught,
    and `r` repeats the step so a fumbled keystroke never has to become evidence.
    """
    while True:
        before = usage_count(app, usage_key) if usage_key else None
        mark = len(log())
        print(f'\n[{app}] {name}\n    -> {instruction}')
        answer = ''
        while True:
            answer = input('    >>> Now CLICK THIS WINDOW and press Enter to record it (s = skip, r = redo, q = quit): ').strip().lower()
            if answer in ('', 's', 'r', 'q'):
                break
            print(f'    "{answer}" went into this window, not the app. Nothing recorded: do the step in the app first.')
        if answer == 'q':
            raise KeyboardInterrupt
        if answer == 's':
            results.append({'app': app, 'step': name, 'result': 'skipped'}); save(); return
        if answer == 'r':
            continue
        time.sleep(0.8)
        new = log()[mark:].splitlines()
        ok, evidence = judge(new)
        after = usage_count(app, usage_key) if usage_key else None
        delta = after - before if before is not None and after is not None else None
        if usage_key is not None:
            if delta is None:
                ok = None
                evidence = [evidence, f'{app}/{usage_key} progress unavailable']
            elif delta != expected_delta:
                # A positive with no completion log remains inconclusive; a changed negative count
                # is a real privacy failure even when the debug line is missing.
                ok = False if ok is not None or delta > 0 else None
                evidence = [evidence, f'{app}/{usage_key} uses {before}->{after}, expected +{expected_delta}']
        verdict = 'inconclusive' if ok is None else ('pass' if ok else 'fail')
        if verdict == 'inconclusive' and not new:
            print('    Nothing reached KeyGlass at all: the keystrokes went somewhere else. Press r to redo this step.')
        print(f'    {verdict.upper()}  {evidence}')
        results.append({'app': app, 'step': name, 'result': verdict, 'evidence': evidence,
                        'usage_key': usage_key, 'usage_before': before, 'usage_after': after, 'usage_delta': delta})
        save()
        return

def typed(lines):
    return [l.split('] ', 1)[-1] for l in lines if 'typed alias' in l]

def held(lines):
    return [l.split('] ', 1)[-1] for l in lines if 'typed buffer len=' in l]

def dropped(lines):
    return [l.split('] ', 1)[-1] for l in lines if 'typed word dropped' in l or 'typed key ignored' in l]

def counted(expect):
    def judge(lines):
        t = typed(lines)
        if t and not all(re.search(r'\bcounted=(true|false)\b', l) and re.search(r'\bclass=\S+\s+id=\S*', l) for l in t):
            return None, [t, 'completed alias lacks a count decision or focus identity']
        if expect:
            if not t:
                seen = dropped(lines) or held(lines)
                return None, seen or 'no completed typed alias seen; check tracking and input delivery'
            return all('counted=true' in l for l in t), t
        # A partial word does not prove that the privacy gate rejected a completed alias.
        if t:
            return all('counted=false' in l for l in t), t
        if held(lines) or dropped(lines):
            return None, f'word never completed ({held(lines) or dropped(lines)})'
        return None, 'no completed alias or buffered letter; input delivery unverified'
    return judge

def opened(lines):
    shows = [l for l in lines if 'show Palette' in l or 'present Palette' in l]
    return bool(shows), shows[-1:] or 'guide did not open'

def guide_lists(word):
    def judge(lines):
        ans = input('    Did your changed shortcut show up in the guide? (y/n): ').strip().lower()
        return ans == 'y', f'reported by person: {ans or "n"}'
    return judge

STEPS = {
    'autocad': [
        ('guide opens over AutoCAD', 'Click into the AutoCAD drawing, then double-tap Ctrl. Close it with Esc.', opened),
        ('alias in drawing area counts', 'Click empty drawing space, type  L  then Enter, then press Esc to cancel LINE.', counted(True), 'L', 1),
        ('alias in command line counts (captures its control id)', 'Click INTO the command line box at the bottom, type  L  Enter, then Esc.', counted(True), 'L', 1),
        ('alias in a text box does NOT count', 'Open the Layer Properties palette (LA), click a layer name to rename it, type  L  Enter, then Ctrl+Z / Esc to undo.', counted(False), 'L', 0),
        ('alias inside MText editor does NOT count', 'Start MTEXT, place a box, type  L  Enter inside the text, then Esc without saving.', counted(False), 'L', 0),
        ('custom acad.pgp alias recognised', 'Type CO + Enter in the drawing (from YOUR acad.pgp), then Esc.', counted(True), 'CO', 1),
    ],
    'rhino': [
        ('guide opens over Rhino', 'Click a Rhino viewport, double-tap Ctrl, then Esc.', opened),
        ('alias in viewport counts', 'Click a viewport, type  L  Enter (Line), then Esc.', counted(True), 'L', 1),
        ('alias in command line counts (captures its control id)', 'Click INTO the Command: box, type  L  Enter, then Esc.', counted(True), 'L', 1),
        ('alias in a text box does NOT count', 'In the Layers panel double-click a layer name, type  L  Enter, then Ctrl+Z.', counted(False), 'L', 0),
    ],
    'photoshop': [
        ('guide opens over Photoshop', 'Click the canvas, double-tap Ctrl, then Esc.', opened),
        ('no typed counting in Photoshop', 'Click the canvas, type  L  Enter (lasso tool), then Esc.', lambda lines: (not typed(lines), typed(lines) or 'nothing counted')),
        ('custom .kys shortcut appears', 'If you changed any shortcut in Edit > Keyboard Shortcuts, open the guide and search for it.', guide_lists('shortcut')),
    ],
}

# A short pass over the four controls that the 2026-11-22 session left open. Each step is written
# to be typed once and cancelled once, because extra keystrokes are what made the last run
# inconclusive.
VERIFY = [
    ('autocad', 'command line counts (new allow-list)', 'Click ONCE in the command line box at the bottom. Type  L  and press Enter in AUTOCAD so LINE starts. Press Esc in AutoCAD. THEN come back here.', counted(True), 'L', 1),
    ('autocad', 'drawing area: capture its identity (expect 0 uses)', 'Click once on empty drawing space. Type  L  and press Enter in AUTOCAD. Press Esc in AutoCAD. THEN come back here.', counted(False), 'L', 0),
    ('autocad', 'MText editor does NOT count', 'Type MTEXT Enter, drag a small box, click inside it, type  L  Enter in AUTOCAD, then Esc twice (do not save). THEN come back here.', counted(False), 'L', 0),
    ('rhino', 'viewport counts', 'Click a viewport. Type  L  Enter in RHINO. Press Esc in Rhino. THEN come back here.', counted(True), 'L', 1),
]

def main():
    apps = sys.argv[1:] or list(STEPS)
    unknown = [name for name in apps if name not in STEPS and name != 'verify']
    if unknown:
        raise SystemExit(f'Unknown app(s): {", ".join(unknown)}')
    ensure_no_keyglass(wait_seconds=int(os.environ.get('KEYGLASS_WAIT', '0')))
    print(__doc__)
    # Turn on "Count which shortcuts I use" for the session; the original setting is restored after.
    settings = Path(os.environ['APPDATA']) / 'KeyGlass' / 'settings.json'
    orig = settings.read_bytes() if settings.exists() else None
    kg = None
    try:
        data = json.loads(orig.decode('utf-8-sig')) if orig else {}
        data.update(track_usage=True, first_run_done=True)
        settings.parent.mkdir(parents=True, exist_ok=True)
        settings.write_text(json.dumps(data), encoding='utf-8')
        # Keep earlier logs and result files; each step judges only newly appended lines.
        kg = subprocess.Popen([EXE], env={**os.environ, 'KEYGLASS_DEBUG': '1'})
        # A fresh KeyGlass has no foreground context for a moment; keys typed then leave no
        # trace at all, which reads exactly like a typing mistake. Prove the hook is listening
        # before the first step is judged.
        warm = len(log())
        print('\nWarm-up: click the app you are about to test and press Esc once.')
        for _ in range(max(0, int(os.environ.get('KEYGLASS_WARMUP', '20')))):
            time.sleep(1)
            if len(log()) > warm:
                print('    KeyGlass is listening.')
                break
        else:
            print('    WARNING: no log line from the warm-up key; steps may read empty (r = redo a step).')
        for app in apps:
            if app == 'verify':
                for s in VERIFY:
                    step(*s)
                continue
            input(f'\n=== Open {app} with a blank file, then press Enter ===')
            for s in STEPS[app]:
                step(app, *s)
    except KeyboardInterrupt:
        print('\nStopped.')
    finally:
        try:
            if kg is not None and kg.poll() is None:
                kg.terminate()
                try:
                    kg.wait(timeout=5)
                except subprocess.TimeoutExpired:
                    print(f'WARNING: test-owned KeyGlass PID {kg.pid} did not exit; quit it from the tray.')
        finally:
            if orig is None:
                settings.unlink(missing_ok=True)
            else:
                settings.write_bytes(orig)
        ids = sorted({m for r in results for m in re.findall(r'class=(\S+) id=(\S*)', json.dumps(r.get('evidence', '')))})
        Path(OUT).write_text(json.dumps({'exe': EXE, 'results': results, 'focus_identities_seen': ids}, indent=2), encoding='utf-8')
        passed = sum(r['result'] == 'pass' for r in results)
        print(f'\n{passed}/{len(results)} passed; saved {OUT}')

if __name__ == '__main__':
    main()
