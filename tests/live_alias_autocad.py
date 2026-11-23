"""Live check: does a real AutoCAD alias count end to end?

Types into a real CAD session, so it is NOT collected by unittest discovery and
refuses to run without `--i-approve-typing`, which is Ethan's approval, not a formality.
It activates AutoCAD, sends L then Enter, cancels with Esc (nothing is drawn), and
reads KeyGlass's debug log plus the persisted use count.

    python tests/live_alias_autocad.py --i-approve-typing            # command line path
    python tests/live_alias_autocad.py --i-approve-typing --click-canvas   # dynamic input

Expect `counted=true` in the log and the alias count to rise by exactly one
per run. Measured 2026-11-23: `Edit`/`1` (command line) and `Edit`/`59648`
(canvas dynamic input) both count and persist.
"""
import ctypes
import ctypes.wintypes as w
import json
import os
import subprocess
import sys
import time

user32 = ctypes.WinDLL("user32", use_last_error=True)
kernel32 = ctypes.WinDLL("kernel32", use_last_error=True)

VK_L, VK_RETURN, VK_ESCAPE = 0x4C, 0x0D, 0x1B
INPUT_KEYBOARD, KEYEVENTF_KEYUP = 1, 0x0002
APPROVAL = "--i-approve-typing"


class KEYBDINPUT(ctypes.Structure):
    _fields_ = [("wVk", w.WORD), ("wScan", w.WORD), ("dwFlags", w.DWORD),
                ("time", w.DWORD), ("dwExtraInfo", ctypes.POINTER(ctypes.c_ulong))]


class MOUSEINPUT(ctypes.Structure):
    _fields_ = [("dx", w.LONG), ("dy", w.LONG), ("mouseData", w.DWORD),
                ("dwFlags", w.DWORD), ("time", w.DWORD),
                ("dwExtraInfo", ctypes.POINTER(ctypes.c_ulong))]


class HARDWAREINPUT(ctypes.Structure):
    _fields_ = [("uMsg", w.DWORD), ("wParamL", w.WORD), ("wParamH", w.WORD)]


class INPUT(ctypes.Structure):
    # The union must be mouse-sized (32 bytes on x64) or SendInput rejects the call
    # with ERROR_INVALID_PARAMETER (87) because cbSize no longer matches.
    class _U(ctypes.Union):
        _fields_ = [("ki", KEYBDINPUT), ("mi", MOUSEINPUT), ("hi", HARDWAREINPUT)]
    _anonymous_ = ("u",)
    _fields_ = [("type", w.DWORD), ("u", _U)]


def send(vk):
    for flags in (0, KEYEVENTF_KEYUP):
        inp = INPUT(type=INPUT_KEYBOARD)
        inp.ki = KEYBDINPUT(wVk=vk, wScan=0, dwFlags=flags, time=0, dwExtraInfo=None)
        if user32.SendInput(1, ctypes.byref(inp), ctypes.sizeof(INPUT)) != 1:
            raise OSError(ctypes.get_last_error(), "SendInput failed")
        time.sleep(0.04)
    time.sleep(0.10)


def find_acad():
    found = []

    @ctypes.WINFUNCTYPE(w.BOOL, w.HWND, w.LPARAM)
    def cb(hwnd, _):
        buf = ctypes.create_unicode_buffer(256)
        user32.GetClassNameW(hwnd, buf, 256)
        if buf.value == "AfxMDIFrame140u":
            found.append(hwnd)
        return True

    user32.EnumWindows(cb, 0)
    return found[0] if found else None


def activate(hwnd):
    fg = user32.GetForegroundWindow()
    tid_fg = user32.GetWindowThreadProcessId(fg, None)
    tid_me = kernel32.GetCurrentThreadId()
    attached = False
    if tid_fg and tid_fg != tid_me:
        attached = bool(user32.AttachThreadInput(tid_me, tid_fg, True))
    user32.ShowWindow(hwnd, 9)  # SW_RESTORE
    user32.SetForegroundWindow(hwnd)
    user32.BringWindowToTop(hwnd)
    time.sleep(0.6)
    if attached:
        user32.AttachThreadInput(tid_me, tid_fg, False)
    return user32.GetForegroundWindow() == hwnd


def click_canvas(hwnd):
    """Left-click the middle of the client area: focuses the drawing area and not the
    ribbon or the command line. Any running command has already been cancelled."""
    rect = w.RECT()
    user32.GetClientRect(hwnd, ctypes.byref(rect))
    pt = w.POINT((rect.left + rect.right) // 2, (rect.top + rect.bottom) // 2)
    user32.ClientToScreen(hwnd, ctypes.byref(pt))
    user32.SetCursorPos(pt.x, pt.y)
    time.sleep(0.15)
    user32.mouse_event(0x0002, 0, 0, 0, 0)  # LEFTDOWN
    time.sleep(0.06)
    user32.mouse_event(0x0004, 0, 0, 0, 0)  # LEFTUP
    time.sleep(0.4)


def uses_of(alias="L"):
    try:
        with open(os.path.join(os.environ["APPDATA"], "KeyGlass", "progress.json"), encoding="utf-8") as f:
            progress = json.load(f)
        return progress.get("apps", {}).get("autocad", {}).get("items", {}).get(alias, {}).get("uses")
    except (OSError, ValueError):
        return None


def main():
    if APPROVAL not in sys.argv:
        print(f"Refusing to type into AutoCAD without {APPROVAL}.", file=sys.stderr)
        return 2
    exe = next((a for a in sys.argv[1:] if a.endswith(".exe")), r"target/release/keyglass.exe")
    if not os.path.exists(exe):
        print(f"No executable at {exe}.", file=sys.stderr)
        return 2
    if not find_acad():
        print(json.dumps({"error": "AutoCAD frame 'AfxMDIFrame140u' not found"}))
        return 3

    log_path = os.path.join(os.environ["TEMP"], "keyglass.log")
    before = uses_of()
    log_start = os.path.getsize(log_path) if os.path.exists(log_path) else 0
    proc = subprocess.Popen([exe], env=dict(os.environ, KEYGLASS_DEBUG="1"), close_fds=True)
    try:
        time.sleep(5.0)  # tray, hooks, discovery
        hwnd = find_acad()
        if not hwnd or not activate(hwnd):
            print(json.dumps({"error": "could not bring AutoCAD to the front — nothing was typed"}))
            return 3
        if "--click-canvas" in sys.argv:
            click_canvas(hwnd)
        send(VK_L)
        send(VK_RETURN)
        time.sleep(1.0)
        send(VK_ESCAPE)
        time.sleep(2.0)
    finally:
        proc.terminate()
        try:
            proc.wait(timeout=5)
        except subprocess.TimeoutExpired:
            proc.kill()

    lines = []
    if os.path.exists(log_path):
        with open(log_path, encoding="utf-8", errors="replace") as f:
            f.seek(log_start)
            lines = [ln.rstrip() for ln in f if "typed alias" in ln]
    after = uses_of()
    delta = (after - before) if None not in (after, before) else None
    print(json.dumps({
        "uses_before": before,
        "uses_after": after,
        "delta": delta,
        "counted": any("counted=true" in ln for ln in lines),
        "log": lines[-4:],
    }, indent=1))
    return 0 if delta == 1 else 1


if __name__ == "__main__":
    sys.exit(main())
