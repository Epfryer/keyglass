"""Quick real-app check against a running Rhino: peek, search, Esc, focus returns. Plus resources."""
import subprocess, time, sys, os
sys.path.insert(0, os.path.dirname(__file__))
import e2e as t
import atexit
_w = t.skip_welcome().__enter__()
atexit.register(_w.__exit__)

rp = t.pids_of("Rhino.exe")
if not rp:
    print("Rhino not running"); sys.exit(2)
R = max(t.windows_of(rp[0]), key=lambda h: (t.visible(h), (t.rect(h).right - t.rect(h).left) * (t.rect(h).bottom - t.rect(h).top)))
if os.path.exists(t.LOG):
    os.remove(t.LOG)
if not t.pids_of("keyglass.exe"):
    subprocess.Popen([t.EXE], env={**os.environ, "KEYGLASS_DEBUG": "1"}); time.sleep(2.5)

t.focus(R); fg0 = t.fg()
t.chord_down(); t.key(t.VK_SLASH)
ov = t.wait_for(lambda: t.visible_overlays(), 3)
t.check("rhino peek: overlay shows", bool(ov))
t.check("rhino peek: Rhino keeps focus", t.fg() == fg0)
time.sleep(0.8)
t.check("rhino peek: keyboard fits on screen", "layout:" not in (open(t.LOG).read() if os.path.exists(t.LOG) else ""))
t.key(t.VK_SLASH, True); t.chord_up()
t.check("rhino peek: hides on release", t.wait_for(lambda: not t.visible_overlays(), 2))
time.sleep(0.5); t.double_tap()
ov = t.wait_for(lambda: t.visible_overlays(), 3)
time.sleep(0.8)
t.check("rhino guide: keyboard fits on screen (no layout warning)", "layout:" not in (open(t.LOG).read() if os.path.exists(t.LOG) else ""))
t.check("rhino search: opens with focus", bool(ov) and t.wait_for(lambda: t.fg() == ov[0], 2))
t.tap(t.VK_ESC)
t.check("rhino search: Esc closes", t.wait_for(lambda: not t.visible_overlays(), 2))
t.check("rhino search: focus back to Rhino", t.wait_for(lambda: t.fg() == fg0, 2))

# Resources: idle for 20 s, sum the KeyGlass process tree.
time.sleep(5)
ps = r'''$p=Get-Process keyglass; $ids=@($p.Id); for($i=0;$i -lt 3;$i++){ $ids+= (Get-CimInstance Win32_Process | ? { $ids -contains $_.ParentProcessId }).ProcessId; $ids=$ids|select -Unique }
$a=(Get-Process -Id $ids|measure CPU -Sum).Sum; Start-Sleep 20; $g=Get-Process -Id $ids -ErrorAction SilentlyContinue
"exe_private_MB={0:N1} tree_private_MB={1:N1} procs={2} idle_cpu_s_in_20s={3:N3}" -f ($p.PrivateMemorySize64/1MB),(($g|measure PrivateMemorySize64 -Sum).Sum/1MB),$g.Count,((($g|measure CPU -Sum).Sum)-$a)'''
print(subprocess.run(["powershell", "-NoProfile", "-Command", ps], capture_output=True, text=True).stdout.strip())
log = open(t.LOG).read() if os.path.exists(t.LOG) else ""
t.check("rhino: app detected as rhino", ("app=Some(Rhino)" in log or 'app=Some("rhino")' in log))
t.check("no js errors / panics in log", "js:" not in log and "PANIC" not in log)
print(f"{sum(ok for _, ok in t.results)}/{len(t.results)} passed")
