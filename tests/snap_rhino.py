import sys, os, time, subprocess
sys.path.insert(0, os.path.dirname(__file__)); import e2e as t
S = r"C:\Users\epf20\AppData\Local\hermes\cache\scratch"
def shot(h, name):
    r = t.rect(h)
    ps = f'Add-Type -AssemblyName System.Drawing; $b=New-Object System.Drawing.Bitmap({r.right-r.left},{r.bottom-r.top}); $g=[System.Drawing.Graphics]::FromImage($b); $g.CopyFromScreen({r.left},{r.top},0,0,$b.Size); $b.Save("{S}\\{name}")'
    subprocess.run(["powershell", "-NoProfile", "-Command", ps])
rp = t.pids_of("Rhino.exe")
R = max(t.windows_of(rp[0]), key=lambda h: (t.visible(h), (t.rect(h).right - t.rect(h).left) * (t.rect(h).bottom - t.rect(h).top)))
if not t.pids_of("keyglass.exe"):
    subprocess.Popen([t.EXE], env={**os.environ, "KEYGLASS_DEBUG": "1"}); time.sleep(2.5)
tag = sys.argv[1] if len(sys.argv) > 1 else ""
t.focus(R); time.sleep(0.5); t.ctrl_double_tap()
ov = t.wait_for(lambda: (t.visible_overlays() or [None])[0], 3); time.sleep(1.2)
print("open", bool(ov)); ov and shot(ov, f"kg_rhino_open{tag}.png")
t.tap(t.VK_ESC); time.sleep(0.6)
t.focus(R); time.sleep(0.5); t.chord_down(); t.key(t.VK_SLASH)
ov = t.wait_for(lambda: (t.visible_overlays() or [None])[0], 3); time.sleep(1.2)
print("peek", bool(ov)); ov and shot(ov, f"kg_rhino_peek{tag}.png")
t.key(t.VK_SLASH, True); t.chord_up()
