"""Typed-command privacy gate, Sandbox only, on the normal executable.

A fixture named acad.exe (NOT real AutoCAD) shows a drawing area and a real Win32 EDIT text box.
A real-format acad.pgp gives the alias L -> LINE. Typing "L" + Enter must count in the drawing
area and must NOT count in the text box. Evidence is KeyGlass's own debug line, which records
control identity only, never text.
"""
import ctypes, os, pathlib, shutil, subprocess, sys, tempfile, time, json, hashlib
sys.path.insert(0, os.path.dirname(__file__))
import e2e as t

if not pathlib.Path(r'C:\kgtools').is_dir():
    raise SystemExit('Sandbox only')
print('TEST TARGET: named Win32 fixture acad.exe; NOT real AutoCAD')

FIXTURE = r'''
import ctypes, ctypes.wintypes as w
u = ctypes.windll.user32; k = ctypes.windll.kernel32
u.DefWindowProcW.argtypes = [w.HWND, w.UINT, w.WPARAM, w.LPARAM]; u.DefWindowProcW.restype = ctypes.c_ssize_t
P = ctypes.WINFUNCTYPE(ctypes.c_ssize_t, w.HWND, w.UINT, w.WPARAM, w.LPARAM)
def proc(h, m, wp, lp):
    if m == 2: u.PostQuitMessage(0); return 0
    if m == 0x0201: u.SetFocus(h); return 0   # click in the "drawing": focus the frame itself
    return u.DefWindowProcW(h, m, wp, lp)
cb = P(proc)
class WC(ctypes.Structure):
    _fields_ = [('style', w.UINT), ('proc', P), ('a', ctypes.c_int), ('b', ctypes.c_int), ('inst', w.HINSTANCE),
                ('icon', w.HICON), ('cur', w.HANDLE), ('bg', w.HBRUSH), ('menu', w.LPCWSTR), ('name', w.LPCWSTR)]
hi = k.GetModuleHandleW(None)
u.RegisterClassW(ctypes.byref(WC(0, cb, 0, 0, hi, None, None, 6, None, 'KGAcadDrawing')))
u.CreateWindowExW.restype = w.HWND
main = u.CreateWindowExW(0, 'KGAcadDrawing', 'KG Typed Fixture', 0x10CF0000, 80, 60, 900, 650, None, None, hi, None)
u.CreateWindowExW(0x200, 'EDIT', '', 0x50810080, 20, 20, 400, 28, main, None, hi, None)
msg = w.MSG()
while u.GetMessageW(ctypes.byref(msg), None, 0, 0) > 0:
    u.TranslateMessage(ctypes.byref(msg)); u.DispatchMessageW(ctypes.byref(msg))
'''

appdata = pathlib.Path(os.environ['APPDATA'])
pgp = appdata / 'Autodesk/AutoCAD 2026/R25.1/enu/Support/acad.pgp'
pgp.parent.mkdir(parents=True, exist_ok=True)
pgp.write_text('; KeyGlass typed-context fixture\nL,       *LINE\n', encoding='utf-8')

settings = pathlib.Path(t.SETTINGS)
orig = settings.read_text(encoding='utf-8') if settings.exists() else None
data = json.loads(orig) if orig else {}
data.update(first_run_done=True, track_usage=True)
settings.parent.mkdir(parents=True, exist_ok=True)
settings.write_text(json.dumps(data), encoding='utf-8')

tmp = pathlib.Path(tempfile.mkdtemp(prefix='kg-acad-fixture-'))
base = pathlib.Path(sys.executable).parent
for f in base.iterdir():
    if f.is_file():
        shutil.copy2(f, tmp / f.name)
shutil.copy2(sys.executable, tmp / 'acad.exe')
(tmp / 'fixture.py').write_text(FIXTURE, encoding='utf-8')
env = {**os.environ, 'PYTHONHOME': str(base)}

def log():
    return open(t.LOG, errors='replace').read() if os.path.exists(t.LOG) else ''

def click(x, y):
    t.move_to(x, y); time.sleep(0.05)
    t.u32.mouse_event(0x0002, 0, 0, 0, 0); time.sleep(0.03); t.u32.mouse_event(0x0004, 0, 0, 0, 0); time.sleep(0.25)

def type_alias():
    before = len(log())
    for vk in (0x4C, 0x0D):  # L, Enter
        t.tap(vk); time.sleep(0.05)
    time.sleep(1.0)
    lines = [l for l in log()[before:].splitlines() if 'typed alias' in l]
    return lines

subprocess.run(['taskkill', '/IM', 'keyglass.exe', '/T', '/F'], capture_output=True)
if os.path.exists(t.LOG):
    os.remove(t.LOG)
app = subprocess.Popen([t.EXE], env={**os.environ, 'KEYGLASS_DEBUG': '1'})
fx = None
try:
    time.sleep(3)
    fx = subprocess.Popen([str(tmp / 'acad.exe'), str(tmp / 'fixture.py')], env=env, cwd=tmp)
    win = t.wait_for(lambda: t.find_title('KG Typed Fixture'), 10)
    t.check('fixture window found', bool(win))
    t.focus(win); time.sleep(1.5)
    r = t.rect(win)

    click(r.left + 450, r.top + 400)          # drawing area
    drawing = type_alias()
    t.check('alias in drawing area is counted', any('counted=true' in l for l in drawing), drawing)

    click(r.left + 120, r.top + 60)           # the EDIT text box (client 20..420, 20..48 + caption)
    textbox = type_alias()
    t.check('alias in text box is seen', bool(textbox), textbox)
    t.check('alias in text box is NOT counted', bool(textbox) and all('counted=false' in l for l in textbox), textbox)

    joined = '\n'.join(drawing + textbox)
    t.check('debug line carries no typed text field', 'text=' not in joined and 'value=' not in joined, joined)
    print('Normal executable SHA256:', hashlib.sha256(pathlib.Path(t.EXE).read_bytes()).hexdigest())
finally:
    if fx:
        fx.terminate(); fx.wait(timeout=5)
    app.terminate(); app.wait(timeout=10)
    if orig is None:
        settings.unlink(missing_ok=True)
    else:
        settings.write_text(orig, encoding='utf-8')
    pgp.unlink(missing_ok=True)
failed = [n for n, ok in t.results if not ok]
print(f"\n{len(t.results) - len(failed)}/{len(t.results)} passed")
sys.exit(1 if failed else 0)
