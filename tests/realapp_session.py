"""Guided real-app acceptance on Ethan's desktop. OBSERVE ONLY.

This script never sends a key or click to AutoCAD, Rhino or Photoshop. It starts KeyGlass with
debug logging, asks the person at the keyboard to do one thing at a time, then reads KeyGlass's
own log. Typed-alias log lines contain control identity only (class / automation id / role).

Run:  python tests/realapp_session.py            (all steps)
      python tests/realapp_session.py autocad    (one app: autocad | rhino | photoshop)
Results: %LOCALAPPDATA%/Temp/keyglass-realapp-<date>.json
"""
import datetime, json, os, re, subprocess, sys, time

EXE = os.environ.get('KEYGLASS_EXE', r'C:\Users\epf20\dev\keyglass\.worktrees\integration-v2\target\release\keyglass.exe')
LOG = os.path.join(os.environ['LOCALAPPDATA'], 'Temp', 'keyglass.log')
OUT = os.path.join(os.environ['LOCALAPPDATA'], 'Temp', f'keyglass-realapp-{datetime.date.today()}.json')
results = []

def log():
    return open(LOG, errors='replace').read() if os.path.exists(LOG) else ''

def step(app, name, instruction, judge):
    """Show the instruction, wait for Enter, then judge only the new log lines."""
    mark = len(log())
    print(f'\n[{app}] {name}\n    -> {instruction}')
    answer = input('    Press Enter when done (s = skip, q = quit): ').strip().lower()
    if answer == 'q':
        raise KeyboardInterrupt
    if answer == 's':
        results.append({'app': app, 'step': name, 'result': 'skipped'}); return
    time.sleep(0.8)
    new = log()[mark:].splitlines()
    ok, evidence = judge(new)
    print(f'    {"PASS" if ok else "FAIL"}  {evidence}')
    results.append({'app': app, 'step': name, 'result': 'pass' if ok else 'fail', 'evidence': evidence})

def typed(lines):
    return [l.split('] ', 1)[-1] for l in lines if 'typed alias' in l]

def counted(expect):
    def judge(lines):
        t = typed(lines)
        if not t:
            return False, 'no typed alias seen (is "Learn which keys I use" on?)'
        return all((f'counted={str(expect).lower()}') in l for l in t), t
    return judge

def opened(lines):
    shows = [l for l in lines if 'show Palette' in l or 'present Palette' in l]
    return bool(shows), shows[-1:] or 'guide did not open'

def guide_lists(word):
    def judge(lines):
        rows = [l for l in lines if 'rows=' in l or 'row' in l.lower()]
        return bool(rows), rows[-2:] or f'open the guide and search "{word}"'
    return judge

STEPS = {
    'autocad': [
        ('guide opens over AutoCAD', 'Click into the AutoCAD drawing, then double-tap Ctrl. Close it with Esc.', opened),
        ('alias in drawing area counts', 'Click empty drawing space, type  L  then Enter, then press Esc to cancel LINE.', counted(True)),
        ('alias in command line counts (captures its control id)', 'Click INTO the command line box at the bottom, type  L  Enter, then Esc.', counted(True)),
        ('alias in a text box does NOT count', 'Open the Layer Properties palette (LA), click a layer name to rename it, type  L  Enter, then Ctrl+Z / Esc to undo.', counted(False)),
        ('alias inside MText editor does NOT count', 'Start MTEXT, place a box, type  L  Enter inside the text, then Esc without saving.', counted(False)),
        ('custom acad.pgp alias recognised', 'Type an alias from YOUR acad.pgp (e.g. CO) + Enter in the drawing, then Esc.', counted(True)),
    ],
    'rhino': [
        ('guide opens over Rhino', 'Click a Rhino viewport, double-tap Ctrl, then Esc.', opened),
        ('alias in viewport counts', 'Click a viewport, type  L  Enter (Line), then Esc.', counted(True)),
        ('alias in command line counts (captures its control id)', 'Click INTO the Command: box, type  L  Enter, then Esc.', counted(True)),
        ('alias in a text box does NOT count', 'In the Layers panel double-click a layer name, type  L  Enter, then Ctrl+Z.', counted(False)),
    ],
    'photoshop': [
        ('guide opens over Photoshop', 'Click the canvas, double-tap Ctrl, then Esc.', opened),
        ('no typed counting in Photoshop', 'Click the canvas, type  L  Enter (lasso tool), then Esc.', lambda lines: (not typed(lines), typed(lines) or 'nothing counted')),
        ('custom .kys shortcut appears', 'If you changed any shortcut in Edit > Keyboard Shortcuts, open the guide and search for it.', guide_lists('shortcut')),
    ],
}

def main():
    apps = sys.argv[1:] or list(STEPS)
    print(__doc__)
    print('Before starting: tray > Settings > turn ON "Learn which keys I use". Nothing you type is stored as text.')
    subprocess.run(['taskkill', '/IM', 'keyglass.exe', '/F'], capture_output=True); time.sleep(0.5)
    if os.path.exists(LOG):
        os.remove(LOG)
    kg = subprocess.Popen([EXE], env={**os.environ, 'KEYGLASS_DEBUG': '1'})
    try:
        for app in apps:
            input(f'\n=== Open {app} with a blank file, then press Enter ===')
            for s in STEPS[app]:
                step(app, *s)
    except KeyboardInterrupt:
        print('\nStopped.')
    finally:
        kg.terminate()
        ids = sorted({m for r in results for m in re.findall(r'class=(\S+) id=(\S*)', json.dumps(r.get('evidence', '')))})
        json.dump({'exe': EXE, 'results': results, 'focus_identities_seen': ids}, open(OUT, 'w'), indent=2)
        passed = sum(r['result'] == 'pass' for r in results)
        print(f'\n{passed}/{len(results)} passed; saved {OUT}')

if __name__ == '__main__':
    main()
