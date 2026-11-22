"""Getting-in check: tray icon opens the guide over the last app; over the desktop the guide shows
the "no app here" card; an app with no pack gets the standard Windows shortcuts.

usage: python basics_check.py      (closes only the Notepad window it opened)
"""
import os, re, subprocess, sys, time
sys.path.insert(0, os.path.dirname(__file__))
import e2e as t
import atexit
_w = t.skip_welcome().__enter__()
atexit.register(_w.__exit__)


def log():
    return open(t.LOG).read() if os.path.exists(t.LOG) else ""


def shot(h, name):
    """Screenshot a window into the scratch folder (the shared results folder in the Sandbox)."""
    r = t.rect(h)
    out = os.path.join(os.environ.get("KG_OUT") or os.path.join(os.environ["LOCALAPPDATA"], "hermes", "cache", "scratch"), name)
    os.makedirs(os.path.dirname(out), exist_ok=True)
    ps = (f'Add-Type -AssemblyName System.Drawing; $b=New-Object System.Drawing.Bitmap({r.right-r.left},{r.bottom-r.top});'
          f'$g=[System.Drawing.Graphics]::FromImage($b); $g.CopyFromScreen({r.left},{r.top},0,0,$b.Size); $b.Save("{out}")')
    subprocess.run(["powershell", "-NoProfile", "-Command", ps])


def click_tray():
    """Invoke KeyGlass's tray icon through UI Automation (same as a left click)."""
    ps = r"""
Add-Type -AssemblyName UIAutomationClient, UIAutomationTypes
$root = [System.Windows.Automation.AutomationElement]::RootElement
$cond = New-Object System.Windows.Automation.PropertyCondition([System.Windows.Automation.AutomationElement]::ControlTypeProperty, [System.Windows.Automation.ControlType]::Button)
function FindKg {
 foreach ($cls in 'Shell_TrayWnd','TopLevelWindowForOverflowXamlIsland','NotifyIconOverflowWindow') {
  $w = $root.FindFirst([System.Windows.Automation.TreeScope]::Children, (New-Object System.Windows.Automation.PropertyCondition([System.Windows.Automation.AutomationElement]::ClassNameProperty, $cls)))
  if (-not $w) { continue }
  foreach ($b in $w.FindAll([System.Windows.Automation.TreeScope]::Descendants, $cond)) {
    if ($b.Current.Name -like 'KeyGlass*') {
      $p = $null
      if ($b.TryGetCurrentPattern([System.Windows.Automation.InvokePattern]::Pattern, [ref]$p)) { $p.Invoke(); 'invoked'; exit }
      $r = $b.Current.BoundingRectangle; "rect $([int]($r.X+$r.Width/2)) $([int]($r.Y+$r.Height/2))"; exit
    }
  }
 }
}
FindKg
# Windows 11 hides new tray icons behind "Show Hidden Icons": open it and look again.
$tray = $root.FindFirst([System.Windows.Automation.TreeScope]::Children, (New-Object System.Windows.Automation.PropertyCondition([System.Windows.Automation.AutomationElement]::ClassNameProperty, 'Shell_TrayWnd')))
$chev = $tray.FindFirst([System.Windows.Automation.TreeScope]::Descendants, (New-Object System.Windows.Automation.PropertyCondition([System.Windows.Automation.AutomationElement]::NameProperty, 'Show Hidden Icons')))
if ($chev) { $p=$null; if ($chev.TryGetCurrentPattern([System.Windows.Automation.InvokePattern]::Pattern, [ref]$p)) { $p.Invoke(); Start-Sleep -Milliseconds 700; FindKg } }
'none'
"""
    out = subprocess.run(["powershell", "-NoProfile", "-Command", ps], capture_output=True, text=True).stdout.strip()
    m = re.match(r"rect (\d+) (\d+)", out)
    if m:
        t.move_to(int(m[1]), int(m[2])); time.sleep(0.1)
        t.u32.mouse_event(0x0002, 0, 0, 0, 0); time.sleep(0.03); t.u32.mouse_event(0x0004, 0, 0, 0, 0)
        return "clicked"
    return out


subprocess.run(["taskkill", "/IM", "keyglass.exe", "/F"], capture_output=True); time.sleep(0.5)
if os.path.exists(t.LOG):
    os.remove(t.LOG)
# "New user" means no saved learning progress: earlier suites' lookups must not leak in.
# Back the file up and restore it on exit so a developer's real progress is never lost.
import atexit, shutil
PROGRESS = os.path.join(os.environ.get("APPDATA", ""), "KeyGlass", "progress.json")
if os.path.exists(PROGRESS):
    shutil.move(PROGRESS, PROGRESS + ".basics-backup")
    atexit.register(lambda: shutil.move(PROGRESS + ".basics-backup", PROGRESS))
else:
    atexit.register(lambda: os.path.exists(PROGRESS) and os.remove(PROGRESS))
subprocess.Popen([t.EXE], env={**os.environ, "KEYGLASS_DEBUG": "1"}); time.sleep(2.5)

# 1. Over the desktop: the "no app here" card, not silence.
desk = t.u32.FindWindowW("Progman", None)
t.focus(desk); time.sleep(0.6); t.ctrl_double_tap()
ov = t.wait_for(lambda: (t.visible_overlays() or [None])[0], 3)
t.check("desktop: guide opens anyway", bool(ov))
t.check("desktop: 'no app here' card", bool(t.wait_for(lambda: "no-app card shown" in log(), 3)))
t.tap(0x1B); time.sleep(0.6)

# 2. Notepad (no pack): Windows basics are there before any menu scan.
# Notepad, or (Windows Sandbox has none) a small window with a real menu bar.
HAS_NOTEPAD = os.path.exists(os.path.join(os.environ["WINDIR"], "System32", "notepad.exe")) or os.path.exists(os.path.join(os.environ["WINDIR"], "notepad.exe"))
before = set(t.pids_of("notepad.exe"))
if HAS_NOTEPAD:
    subprocess.Popen(["notepad.exe"])
    win = t.wait_for(lambda: next((h for p in t.pids_of("notepad.exe") for h in t.windows_of(p) if t.visible(h) and p not in before), None), 8) \
        or t.wait_for(lambda: next((h for p in t.pids_of("notepad.exe") for h in t.windows_of(p) if t.visible(h)), None), 4)
else:
    fixture = subprocess.Popen([sys.executable, os.path.join(os.path.dirname(__file__), "menuapp.py"), "KG Menu App"])
    atexit.register(fixture.kill)
    win = t.wait_for(lambda: t.find_title("KG Menu App"), 10)
t.check("test app opened", bool(win))
time.sleep(1.5); t.focus(win); time.sleep(0.6); t.ctrl_double_tap()
ov = t.wait_for(lambda: (t.visible_overlays() or [None])[0], 3)
rows = t.wait_for(lambda: [int(x) for x in re.findall(r"scan-button at \d+,\d+ rows=(\d+)", log())], 4)
print("   rows:", rows)
t.check("app without a pack: Windows basics listed (>= 25 shortcuts before any menu scan)", bool(rows) and max(rows) >= 25)
strip = t.wait_for(lambda: re.findall(r"learning strip shown=(\w+) streak=(\S+) nudge=(\S+)", log()), 3)
t.check("learning strip: hidden for a new user (nothing to say yet)", bool(strip) and strip[-1][0] == "false", strip[-1:])
shot(ov, "kg_learning_strip.png") if ov else None
t.tap(0x1B); time.sleep(0.6)

# 3. Tray icon: opens the guide over the last app (Notepad), from anywhere.
t.focus(desk); time.sleep(0.5)
n0 = log().count("show Palette")
how = click_tray(); print("   tray:", how)
t.check("tray: icon found", how in ("invoked", "clicked"))
t.check("tray: guide opens", bool(t.wait_for(lambda: log().count("show Palette") > n0, 3)))
last = re.findall(r"show Palette .*app=(\S+)", log())[n0:]
t.check("tray: opened over the last app used", bool(last) and last[-1] not in ("None",) and "explorer" not in last[-1], last[-1:])
t.tap(0x1B); time.sleep(0.4)

bad = [l for l in log().splitlines() if ("js:" in l and "error" in l.lower()) or "panicked" in l]
t.check("no js errors / panics", not bad, bad[:3])
for p in set(t.pids_of("notepad.exe")) - before:
    subprocess.run(["taskkill", "/PID", str(p)], capture_output=True)
print(f"{sum(ok for _, ok in t.results)}/{len(t.results)} passed")
