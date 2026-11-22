"""Local-AI notice check: with "Explain other apps with my local AI" on and no model server
reachable, the guide over an app without a pack says so in plain words.
Meant for Windows Sandbox (no LM Studio there). On a PC where LM Studio runs, it checks the
notice is NOT shown. Restores the user's settings afterwards.

usage: python ai_notice_check.py
"""
import json, os, re, subprocess, sys, time, urllib.request
sys.path.insert(0, os.path.dirname(__file__))
import e2e as t
import atexit

KG = os.path.join(os.environ["APPDATA"], "KeyGlass")
SET = os.path.join(KG, "settings.json")
os.makedirs(KG, exist_ok=True)
_orig = open(SET, encoding="utf-8").read() if os.path.exists(SET) else None
atexit.register(lambda: open(SET, "w", encoding="utf-8").write(_orig) if _orig is not None else os.path.exists(SET) and os.remove(SET))
s = json.loads(_orig or "{}"); s.update(ai_explain=True, first_run_done=True)
open(SET, "w", encoding="utf-8").write(json.dumps(s, indent=2))


def log():
    return open(t.LOG).read() if os.path.exists(t.LOG) else ""


try:
    urllib.request.urlopen("http://localhost:1234/v1/models", timeout=2); server_up = True
except Exception:
    server_up = False
print("   model server reachable:", server_up)

subprocess.run(["taskkill", "/IM", "keyglass.exe", "/F"], capture_output=True); time.sleep(0.5)
if os.path.exists(t.LOG):
    os.remove(t.LOG)
subprocess.Popen([t.EXE], env={**os.environ, "KEYGLASS_DEBUG": "1"}); time.sleep(2.5)

fixture = subprocess.Popen([sys.executable, os.path.join(os.path.dirname(__file__), "menuapp.py"), "KG AI App"])
atexit.register(fixture.kill)
win = t.wait_for(lambda: t.find_title("KG AI App"), 10)
t.check("test app opened", bool(win))
time.sleep(1.0); t.focus(win); time.sleep(0.6); t.ctrl_double_tap()
t.check("guide opens", bool(t.wait_for(lambda: t.visible_overlays(), 3)))
got = t.wait_for(lambda: re.findall(r"notice: (.*)", log()), 25)
print("   notice:", got[-1] if got else None)
if server_up:
    t.check("server up: no 'can't reach' notice", not any("can't reach" in g for g in (got or [])))
else:
    t.check("server down: plain 'can't reach your local AI' notice", bool(got) and "can't reach your local AI" in got[-1] and "LM Studio" in got[-1], got[-1:])
t.tap(0x1B); time.sleep(0.4)
bad = [l for l in log().splitlines() if ("js:" in l and "error" in l.lower()) or "panicked" in l]
t.check("no js errors / panics", not bad, bad[:3])
print(f"{sum(ok for _, ok in t.results)}/{len(t.results)} passed")
