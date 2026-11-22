"""Drop-down check over the real Rhino window: click search box -> list opens and fits,
type an everyday phrase, Enter -> picks it. Keystrokes only go out while KeyGlass has focus.
Screenshots go to the scratch dir for a visual check."""
import sys, os, time, subprocess
sys.path.insert(0, os.path.dirname(__file__))
import e2e as t
import atexit
_w = t.skip_welcome().__enter__()
atexit.register(_w.__exit__)

S = r"C:\Users\epf20\AppData\Local\hermes\cache\scratch"


def shot(h, name):
    r = t.rect(h)
    ps = (f'Add-Type -AssemblyName System.Drawing; $b=New-Object System.Drawing.Bitmap({r.right-r.left},{r.bottom-r.top});'
          f'$g=[System.Drawing.Graphics]::FromImage($b); $g.CopyFromScreen({r.left},{r.top},0,0,$b.Size); $b.Save("{S}\\{name}")')
    subprocess.run(["powershell", "-NoProfile", "-Command", ps])


def click(x, y):
    t.move_to(x, y); time.sleep(0.05)
    t.u32.mouse_event(0x0002, 0, 0, 0, 0); time.sleep(0.03); t.u32.mouse_event(0x0004, 0, 0, 0, 0)


def search_box(r, h):
    """The search box, in screen pixels. The guide (1100x560 CSS px) sits centred in the overlay,
    which in stay-open mode covers the whole app window; 76 CSS px down from the guide's top."""
    sc = t.u32.GetDpiForWindow(h) / 96 or 1
    w, ht = r.right - r.left, r.bottom - r.top
    gw, gh = min(1100 * sc, w), min(560 * sc, ht)
    top = r.top + (ht - gh) / 2
    return int(r.left + w / 2), int(top + 76 * sc)


def log():
    return open(t.LOG).read() if os.path.exists(t.LOG) else ""


def type_text(s):
    for ch in s:
        vk = t.u32.VkKeyScanW(ord(ch)) & 0xFF
        t.tap(vk, 0.01); time.sleep(0.02)


rp = t.pids_of("Rhino.exe")
if not rp:
    print("Rhino not running"); sys.exit(2)
R = max(t.windows_of(rp[0]), key=lambda h: (t.visible(h), (t.rect(h).right - t.rect(h).left) * (t.rect(h).bottom - t.rect(h).top)))
if os.path.exists(t.LOG):
    os.remove(t.LOG)
if not t.pids_of("keyglass.exe"):
    subprocess.Popen([t.EXE], env={**os.environ, "KEYGLASS_DEBUG": "1"}); time.sleep(2.5)

t.focus(R); time.sleep(0.5); t.ctrl_double_tap()
ov = t.wait_for(lambda: (t.visible_overlays() or [None])[0], 3)
t.check("guide opens over Rhino", bool(ov))
t.check("guide has keyboard focus", bool(t.wait_for(lambda: ov and t.fg() == ov, 2)))
time.sleep(0.8)
t.check("list is closed at first (keyboard visible)", "dropdown open" not in log())
r = t.rect(ov)
SB = search_box(r, ov)
click(*SB)
time.sleep(0.8)
t.check("clicking the search box opens the list", "dropdown open" in log(), log().strip().splitlines()[-1:] if log() else "")
lines = [l for l in log().splitlines() if "dropdown open" in l]
t.check("list shows shortcuts and filters", bool(lines) and "rows=0" not in lines[-1], lines[-1:] if lines else "")
t.check("list fits in the window", "layout:" not in log())
shot(ov, "kg_dd_open.png")
if t.fg() == ov:
    type_text("round corner"); time.sleep(0.6)
    shot(ov, "kg_dd_query.png")
    t.tap(0x0D); time.sleep(0.8)  # Enter picks the top match
    shot(ov, "kg_dd_picked.png")
    t.check("still focused on KeyGlass after typing", t.fg() == ov)
    click(*SB); time.sleep(0.4)
    for _ in range(14): t.tap(0x08, 0.01)  # clear the box
    type_text("save"); time.sleep(0.5); t.tap(0x0D); time.sleep(0.35)
    shot(ov, "kg_dd_flash.png")
    t.check("picking Save flashes the S key", "flash S layer=Ctrl" in log(), [l for l in log().splitlines() if "flash" in l][-1:])
    # Lessons: type a task, Enter opens the lesson, Enter shows step 1, reopening keeps the lesson with step 1 ticked.
    click(*SB); time.sleep(0.4)
    for _ in range(8): t.tap(0x08, 0.01)
    shot(ov, "kg_lesson_cards.png")
    type_text("room outline"); time.sleep(0.5)
    t.tap(0x0D); time.sleep(0.5)
    t.check("Enter on a task opens its lesson", "lesson open create-a-room-outline steps=3" in log(), [l for l in log().splitlines() if "lesson" in l][-1:])
    shot(ov, "kg_lesson_open.png")
    t.tap(0x0D); time.sleep(0.6)
    t.check("Enter shows step 1 on the keyboard", "lesson step 1 rectangle" in log(), [l for l in log().splitlines() if "lesson" in l][-1:])
    shot(ov, "kg_lesson_step.png")
    click(*SB); time.sleep(0.6)
    shot(ov, "kg_lesson_back.png")
    t.tap(t.VK_ESC); time.sleep(0.4)  # closes the list
t.tap(t.VK_ESC); time.sleep(0.4)
t.check("Esc closes the guide", t.wait_for(lambda: not t.visible_overlays(), 2))
t.check("focus back to Rhino", t.wait_for(lambda: t.fg() == R or t.u32.GetAncestor(t.fg(), 3) == R, 2))
t.check("no js errors / panics", "PANIC" not in log() and "js: " not in log().replace("js: dropdown", "").replace("js: flash", "").replace("js: lesson", ""), [l for l in log().splitlines() if "js:" in l][-3:])
print(f"{sum(ok for _, ok in t.results)}/{len(t.results)} passed")
