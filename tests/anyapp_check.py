"""Explain-any-app check: open a plain Windows app that has no KeyGlass pack, show the guide over it,
and wait for (1) menu discovery and (2) the local model's "best guess" explanations to land in
%APPDATA%/KeyGlass/explain/. Needs settings.ai_explain on and a model server (LM Studio) running.

usage: python anyapp_check.py notepad.exe [mspaint.exe ...]
Only closes app windows it opened itself.
"""
import json, os, subprocess, sys, time
sys.path.insert(0, os.path.dirname(__file__))
import e2e as t
import atexit
_w = t.skip_welcome().__enter__()
atexit.register(_w.__exit__)

S = r"C:\Users\epf20\AppData\Local\hermes\cache\scratch"
EXPL = {"notepad.exe": "notepad", "mspaint.exe": "paint"}  # registry app keys
KG = os.path.join(os.environ["APPDATA"], "KeyGlass")


def log():
    return open(t.LOG).read() if os.path.exists(t.LOG) else ""


def shot(h, name):
    r = t.rect(h)
    ps = (f'Add-Type -AssemblyName System.Drawing; $b=New-Object System.Drawing.Bitmap({r.right-r.left},{r.bottom-r.top});'
          f'$g=[System.Drawing.Graphics]::FromImage($b); $g.CopyFromScreen({r.left},{r.top},0,0,$b.Size); $b.Save("{S}\\{name}")')
    subprocess.run(["powershell", "-NoProfile", "-Command", ps])


# Turn the opt-in on for this run only; put the user's settings back afterwards.
SET = os.path.join(KG, "settings.json")
_orig = open(SET, encoding="utf-8").read() if os.path.exists(SET) else None
atexit.register(lambda: _orig is not None and open(SET, "w", encoding="utf-8").write(_orig))
_s = json.loads(_orig or "{}"); _s["ai_explain"] = True
open(SET, "w", encoding="utf-8").write(json.dumps(_s, indent=2))
subprocess.run(["taskkill", "/IM", "keyglass.exe", "/F"], capture_output=True); time.sleep(0.5)
if os.path.exists(t.LOG):
    os.remove(t.LOG)
if not t.pids_of("keyglass.exe"):
    subprocess.Popen([t.EXE], env={**os.environ, "KEYGLASS_DEBUG": "1"}); time.sleep(2.5)

for exe in [a for a in sys.argv[1:] if not a.startswith("--")] or ["notepad.exe"]:
    name = exe.lower()
    before = set(t.pids_of(exe))
    for f in (os.path.join(KG, "explain", EXPL.get(name, f"exe_{name}") + ".json"),):
        if os.path.exists(f): os.remove(f)
    proc = subprocess.Popen([exe])
    win = t.wait_for(lambda: next((h for p in set(t.pids_of(exe)) - before for h in t.windows_of(p) if t.visible(h)), None), 8)
    if not win:  # Store apps re-launch under another pid
        win = t.wait_for(lambda: next((h for p in t.pids_of(exe) for h in t.windows_of(p) if t.visible(h)), None), 4)
    t.check(f"{exe}: window opened", bool(win))
    if not win: continue
    time.sleep(1.5); t.focus(win); time.sleep(0.6); t.ctrl_double_tap()
    ov = t.wait_for(lambda: (t.visible_overlays() or [None])[0], 3)
    t.check(f"{exe}: guide opens", bool(ov))
    disc = os.path.join(KG, "discovered", f"{name}.json")
    t.check(f"{exe}: menus discovered", bool(t.wait_for(lambda: os.path.exists(disc) and json.load(open(disc, encoding="utf-8")).get("found"), 20)))
    # "Find more shortcuts": the guide reads every menu; the shortcut count must go up.
    if "--menus" in sys.argv:
        import re as _re
        t.wait_for(lambda: _re.findall(r"scan-button at", log()), 4); time.sleep(1.5)  # let the layout settle
        pos = _re.findall(r"scan-button at (\d+),(\d+) rows=(\d+)", log())
        t.check(f"{exe}: 'Find more shortcuts' button shown", bool(pos))
        if pos:
            for _attempt in range(3):  # the guide may re-lay out (explanations arriving) just as we click
                x, y, n0 = map(int, _re.findall(r"scan-button at (\d+),(\d+) rows=(\d+)", log())[-1]); sc = t.u32.GetDpiForWindow(ov) / 96 or 1; r = t.rect(ov)
                t.move_to(int(r.left + x * sc), int(r.top + y * sc)); time.sleep(0.1)
                t.u32.mouse_event(0x0002, 0, 0, 0, 0); time.sleep(0.03); t.u32.mouse_event(0x0004, 0, 0, 0, 0)
                if t.wait_for(lambda: "menuscan" in log().replace("menuscan: ", ""), 2.5): break
            done = t.wait_for(lambda: _re.findall(r"menuscan (done before=(\d+) after=(\d+)|failed.*)", log()), 50)
            print("   menuscan:", done[-1][0] if done else None)
            t.check(f"{exe}: menu scan finds many more shortcuts", bool(done) and done[-1][2] != "" and int(done[-1][2]) >= int(done[-1][1]) + 8)
            time.sleep(1.0)
            shot(ov, f"kg_menus_{name}.png")
    ef = os.path.join(KG, "explain", EXPL.get(name, f"exe_{name}") + ".json")
    got = t.wait_for(lambda: os.path.exists(ef) and json.load(open(ef, encoding="utf-8")).get("entries"), 240)
    n = len(got or {})
    t.check(f"{exe}: model wrote explanations", n > 0, [l for l in log().splitlines() if "ai-explain" in l][-2:] or n)
    if got:
        sample = list(got.items())[:4]
        print("   sample:", [(k, v["title"], v["plain"]) for k, v in sample])
        t.check(f"{exe}: all marked as guesses", all(v.get("status") == "ai-guess" for v in got.values()))
    time.sleep(1.5)
    if ov: shot(ov, f"kg_any_{name}.png")
    t.tap(t.VK_ESC); time.sleep(0.4); t.tap(t.VK_ESC); time.sleep(0.4)
    t.check(f"{exe}: guide closes", t.wait_for(lambda: not t.visible_overlays(), 2))
    for p in set(t.pids_of(exe)) - before:  # close only what we opened
        subprocess.run(["taskkill", "/PID", str(p), "/F"], capture_output=True)

t.check("no js errors / panics", "PANIC" not in log() and "js: " not in log().replace("js: dropdown", "").replace("js: flash", "").replace("js: menuscan", "").replace("js: scan-button", ""), [l for l in log().splitlines() if "js:" in l or "PANIC" in l][-3:])
print(f"{sum(ok for _, ok in t.results)}/{len(t.results)} passed")
