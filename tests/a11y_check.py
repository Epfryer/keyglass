"""Keyboard-only check: everything in the guide can be reached and used without a mouse.
Open with Ctrl Ctrl -> Tab reaches the on-screen keyboard -> arrow keys move between lit keys and
explain each -> Shift+Tab back to the app-name button -> Enter opens the full list -> Esc closes.
Meant for Windows Sandbox (uses tests/menuapp.py, no real apps needed).
"""
import os, re, subprocess, sys, time, atexit
sys.path.insert(0, os.path.dirname(__file__))
import e2e as t

VK_TAB, VK_SHIFT, VK_RIGHT, VK_DOWN, VK_RETURN, VK_ESC = 0x09, 0x10, 0x27, 0x28, 0x0D, 0x1B


def log():
    return open(t.LOG).read() if os.path.exists(t.LOG) else ""


def shift_tab():
    t.key(VK_SHIFT); t.tap(VK_TAB); t.key(VK_SHIFT, up=True); time.sleep(0.15)


import json
KG = os.path.join(os.environ["APPDATA"], "KeyGlass"); SET = os.path.join(KG, "settings.json"); os.makedirs(KG, exist_ok=True)
_orig = open(SET, encoding="utf-8").read() if os.path.exists(SET) else None
atexit.register(lambda: open(SET, "w", encoding="utf-8").write(_orig) if _orig is not None else os.path.exists(SET) and os.remove(SET))
FIRST_RUN = "--welcome" in sys.argv
st = json.loads(_orig or "{}"); st["first_run_done"] = not FIRST_RUN
st["text_size"] = int(os.environ.get("KG_A11Y_SIZE", "100"))
open(SET, "w", encoding="utf-8").write(json.dumps(st, indent=2))

subprocess.run(["taskkill", "/IM", "keyglass.exe", "/F"], capture_output=True); time.sleep(0.5)
if os.path.exists(t.LOG):
    os.remove(t.LOG)
subprocess.Popen([t.EXE], env={**os.environ, "KEYGLASS_DEBUG": "1"}); time.sleep(2.5)
fixture = subprocess.Popen([sys.executable, os.path.join(os.path.dirname(__file__), "menuapp.py"), "KG A11y App"])
atexit.register(fixture.kill)
atexit.register(lambda: subprocess.run(["taskkill", "/IM", "keyglass.exe", "/F"], capture_output=True))
win = t.wait_for(lambda: t.find_title("KG A11y App"), 10)
t.check("test app opened", bool(win))
time.sleep(1.0); t.focus(win); time.sleep(0.6); t.ctrl_double_tap()
ov = t.wait_for(lambda: t.visible_overlays(), 3)
t.check("guide opens from the keyboard (Ctrl Ctrl)", bool(ov))
time.sleep(0.8)
if FIRST_RUN:
    # Welcome card: Tab and Shift+Tab stay inside it; Enter on "Got it" dismisses it.
    t.tap(VK_TAB); time.sleep(0.2); shift_tab(); shift_tab()
    t.check("welcome card keeps keyboard focus", log().count("welcome card keeps focus") >= 3)
    print(f"{sum(ok for _, ok in t.results)}/{len(t.results)} passed"); sys.exit()

# Tab until a lit key on the on-screen keyboard has focus
first = None
for i in range(25):
    t.tap(VK_TAB); time.sleep(0.15)
    got = re.findall(r"key focus (.+)", log())
    if got:
        first = got[-1]; break
t.check("Tab reaches the on-screen keyboard and the focused key is explained", bool(first), f"after {i + 1} Tabs: {first}")
t.tap(VK_RIGHT); time.sleep(0.3)
got = re.findall(r"key focus (.+)", log())
t.check("Right arrow moves to the next lit key", bool(got) and got[-1] != first, got[-2:])
n_before = len(re.findall(r"js:", log()))
t.tap(VK_DOWN); time.sleep(0.3)
after = log()
# Down goes to the nearest lit key in the next row, or stays put when there is none below (unit-tested in keynav.test.ts).
errs = [l for l in after.splitlines() if "error" in l.lower() and "js:" in l]
t.check("Down arrow keeps focus on a lit key (no error, guide stays open)", not errs and bool(t.visible_overlays()), re.findall(r"key focus (.+)", after)[-1:])

# Close, reopen: focus starts in the search box (logged by the guide), Enter there opens the list,
# Shift+Tab walks back through the header (close, ?, ...) to the app-name button, Enter opens the list.
t.tap(VK_ESC); time.sleep(0.5)
n_opens = len(re.findall(r"guide open: focus on", log()))
t.focus(win); time.sleep(0.5); t.ctrl_double_tap(); time.sleep(1.0)
opens = re.findall(r"guide open: focus on (.+)", log())
t.check("after reopening, focus starts in the search box", len(opens) > n_opens and opens[-1].strip() == "#search", opens[-1:])
n_open = len(re.findall(r"dropdown open", log()))
t.tap(VK_RETURN); time.sleep(0.6)
t.check("Enter in the search box opens the list", len(re.findall(r"dropdown open", log())) > n_open)
t.tap(VK_ESC); time.sleep(0.4)  # closes the list only
n_focus = log().count("focus app-name")
for _ in range(6):
    shift_tab()
    if log().count("focus app-name") > n_focus:
        break
t.check("Shift+Tab from the search reaches the app-name button", log().count("focus app-name") > n_focus)
n_open = len(re.findall(r"dropdown open", log()))
t.tap(VK_RETURN); time.sleep(0.6)
t.check("Enter on the app-name button opens the list without a mouse", len(re.findall(r"dropdown open", log())) > n_open)
t.check("focus never fell back to nothing", "focus search" not in log().split("guide open: focus on")[-1], "fallback 'focus search' logged after reopen")
t.tap(VK_ESC); time.sleep(0.4)
t.tap(VK_ESC); time.sleep(0.4)
t.check("Esc closes the guide", not t.visible_overlays())
bad = [l for l in log().splitlines() if ("js:" in l and "error" in l.lower()) or "panicked" in l]
t.check("no js errors / panics", not bad, bad[:3])
print(f"{sum(ok for _, ok in t.results)}/{len(t.results)} passed")
