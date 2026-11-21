"""Open the guide over a test window and screenshot it. usage: python snap.py [peek|tap|ctrl] out.png"""
import sys, os, time, subprocess
sys.path.insert(0, os.path.dirname(__file__))
import e2e as t

how, out = sys.argv[1], sys.argv[2]
if not t.pids_of("keyglass.exe"):
    subprocess.Popen([t.EXE], env={**os.environ, "KEYGLASS_DEBUG": "1"}); time.sleep(2.5)
pa, A = t.spawn_target("KG-TEST-A", "1300x800+100+100")
t.focus(A); time.sleep(0.5)
if how == "peek":
    t.chord_down(); t.key(t.VK_SLASH)
elif how == "tap":
    t.double_tap()
else:
    t.ctrl_double_tap()
ov = t.wait_for(lambda: (t.visible_overlays() or [None])[0], 3)
time.sleep(1.2)
r = t.rect(ov) if ov else t.rect(A)
ps = f'''Add-Type -AssemblyName System.Drawing; $b=New-Object System.Drawing.Bitmap({r.right-r.left},{r.bottom-r.top});
$g=[System.Drawing.Graphics]::FromImage($b); $g.CopyFromScreen({r.left},{r.top},0,0,$b.Size); $b.Save("{out}")'''
subprocess.run(["powershell", "-NoProfile", "-Command", ps])
print("overlay", bool(ov), "rect", (r.left, r.top, r.right, r.bottom))
if how == "peek":
    t.key(t.VK_SLASH, True); t.chord_up()
else:
    t.tap(t.VK_ESC)
time.sleep(0.5); pa.kill()
