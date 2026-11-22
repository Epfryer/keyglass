"""KeyGlass end-to-end test harness: drives the real release exe with synthetic keystrokes
and checks window state from the outside (visibility, focus, position, ownership).
Targets are two throwaway Tk windows, so the user's real apps are never touched.
usage: python e2e.py            (expects keyglass.exe NOT running; starts it itself)
"""
import json
import ctypes, ctypes.wintypes as W, subprocess, sys, time, os

u32 = ctypes.WinDLL("user32", use_last_error=True)
k32 = ctypes.WinDLL("kernel32", use_last_error=True)
EXE = os.environ.get("KEYGLASS_EXE", r"C:\Users\epf20\dev\keyglass\target\release\keyglass.exe")
LOG = os.path.join(os.environ["LOCALAPPDATA"], "Temp", "keyglass.log")

VK_CONTROL, VK_SHIFT, VK_MENU, VK_ESC, VK_SLASH = 0x11, 0x10, 0x12, 0x1B, 0xBF
KEYUP = 0x2
GW_OWNER = 4
results = []


def check(name, ok, info=""):
    results.append((name, ok))
    print(f"[{'PASS' if ok else 'FAIL'}] {name}" + (f"  ({info})" if info else ""), flush=True)


def key(vk, up=False):
    u32.keybd_event(vk, 0, KEYUP if up else 0, 0)


def tap(vk, hold=0.03):
    key(vk); time.sleep(hold); key(vk, True)


def chord_down():
    key(VK_CONTROL); key(VK_SHIFT); time.sleep(0.03)


def chord_up():
    key(VK_SHIFT, True); key(VK_CONTROL, True); time.sleep(0.03)


def peek_hold(seconds):
    chord_down(); key(VK_SLASH); time.sleep(seconds); key(VK_SLASH, True); chord_up()


def double_tap():
    """Tap Ctrl+Shift+/ once (short): opens the guide and it stays (or closes it)."""
    chord_down(); tap(VK_SLASH, 0.05); chord_up(); time.sleep(0.1)


def ctrl_double_tap():
    tap(VK_CONTROL, 0.04); time.sleep(0.1); tap(VK_CONTROL, 0.04); time.sleep(0.1)


SW, SH = u32.GetSystemMetrics(0), u32.GetSystemMetrics(1)


def move_to(x, y):
    u32.mouse_event(0x8001, int(x * 65535 / (SW - 1)), int(y * 65535 / (SH - 1)), 0, 0)  # MOVE|ABSOLUTE


def draw(points, ms_per_px=0.8):
    import math
    move_to(*points[0]); time.sleep(0.02)
    for (ax, ay), (bx, by) in zip(points, points[1:]):
        n = max(1, int(math.hypot(bx - ax, by - ay) / 6))
        for i in range(1, n + 1):
            move_to(ax + (bx - ax) * i / n, ay + (by - ay) * i / n)
            time.sleep(6 * ms_per_px / 1000)


def star_pts(cx, cy, r):
    import math
    return [(cx + r * math.cos(math.radians(-90 + 144 * k)), cy + r * math.sin(math.radians(-90 + 144 * k))) for k in range(6)]


def messy_star_pts(cx, cy, r, seed=5):
    """Lopsided, wobbly, not-quite-closed pentagram, like a quick hand-drawn one."""
    import math, random
    g = random.Random(seed)
    corners = []
    for k in range(5):
        a = math.radians(-90 + 144 * k + g.uniform(-12, 12))
        rr = r * g.uniform(0.8, 1.2)
        corners.append((cx + rr * math.cos(a), cy + rr * math.sin(a)))
    corners.append((corners[0][0] + r * 0.15, corners[0][1] + r * 0.1))  # misses the start a bit
    out = []
    for (ax, ay), (bx, by) in zip(corners, corners[1:]):
        bow = g.uniform(-0.07, 0.07)
        for i in range(12):
            f = i / 12
            out.append((ax + (bx - ax) * f - (by - ay) * bow * math.sin(math.pi * f) + g.uniform(-2, 2),
                        ay + (by - ay) * f + (bx - ax) * bow * math.sin(math.pi * f) + g.uniform(-2, 2)))
    out.append(corners[-1])
    return out


def outline_star_pts(cx, cy, r):
    import math
    return [(cx + (r if k % 2 == 0 else r * 0.42) * math.cos(math.radians(-90 + 36 * k)),
             cy + (r if k % 2 == 0 else r * 0.42) * math.sin(math.radians(-90 + 36 * k))) for k in range(11)]



SETTINGS = os.path.join(os.environ.get("APPDATA", ""), "KeyGlass", "settings.json")


class skip_welcome:
    """Tests can't click the first-run card; mark it seen while testing, then restore the user's real settings."""
    def __enter__(self):
        self.orig = None
        if os.path.exists(SETTINGS):
            with open(SETTINGS, encoding="utf-8") as f:
                self.orig = f.read()
        data = json.loads(self.orig) if self.orig else {}
        data["first_run_done"] = True
        os.makedirs(os.path.dirname(SETTINGS), exist_ok=True)
        with open(SETTINGS, "w", encoding="utf-8") as f:
            json.dump(data, f)
        return self

    def __exit__(self, *a):
        if self.orig is None:
            os.remove(SETTINGS)
        else:
            with open(SETTINGS, "w", encoding="utf-8") as f:
                f.write(self.orig)


def run_with_welcome_suppressed(run):
    """Run a test without the first-run card, restoring the user's setting afterward."""
    with skip_welcome():
        run()

def pids_of(name):
    out = subprocess.run(["tasklist", "/FI", f"IMAGENAME eq {name}", "/FO", "CSV", "/NH"], capture_output=True, text=True).stdout
    return [int(l.split('","')[1]) for l in out.splitlines() if l.startswith('"')]


def windows_of(pid, title=None):
    found = []
    @ctypes.WINFUNCTYPE(W.BOOL, W.HWND, W.LPARAM)
    def cb(h, _):
        p = W.DWORD(); u32.GetWindowThreadProcessId(h, ctypes.byref(p))
        if p.value == pid:
            buf = ctypes.create_unicode_buffer(256); u32.GetWindowTextW(h, buf, 256)
            if title is None or buf.value == title:
                found.append(h)
        return True
    u32.EnumWindows(cb, 0)
    return found


def find_title(title):
    found = []
    @ctypes.WINFUNCTYPE(W.BOOL, W.HWND, W.LPARAM)
    def cb(h, _):
        buf = ctypes.create_unicode_buffer(256); u32.GetWindowTextW(h, buf, 256)
        if buf.value == title:
            found.append(h)
        return True
    u32.EnumWindows(cb, 0)
    return found[0] if found else None


def overlays():
    ps = pids_of("keyglass.exe")
    return [h for p in ps for h in windows_of(p, "KeyGlass")] if ps else []


def visible(h):
    return bool(u32.IsWindowVisible(h)) and not u32.IsIconic(h)


def visible_overlays():
    return [h for h in overlays() if visible(h)]


def rect(h):
    r = W.RECT(); u32.GetWindowRect(h, ctypes.byref(r)); return r


def center(h):
    r = rect(h); return ((r.left + r.right) // 2, (r.top + r.bottom) // 2)


gdi = ctypes.WinDLL("gdi32")


def sample_content(h):
    """Keep the original grid/threshold unchanged; expose diagnostic evidence."""
    r = rect(h); dc = u32.GetDC(0); colors = set()
    try:
        for i in range(1, 25):
            for j in range(1, 13):
                colors.add(gdi.GetPixel(dc, r.left + (r.right - r.left) * i // 25, r.top + (r.bottom - r.top) * j // 13))
    finally:
        u32.ReleaseDC(0, dc)
    return r, colors


_content_calls = 0


def has_content(h, min_colors=6):
    """Original 0.6-second pixel assertion, with observational first-open probes."""
    global _content_calls
    _content_calls += 1
    start = time.monotonic()
    time.sleep(0.6)
    r, colors = sample_content(h)
    passed = len(colors) >= min_colors
    def report(label, bounds, values):
        print(f"[PIXELS] call={_content_calls} phase={label} elapsed={time.monotonic()-start:.3f} "
              f"epoch={time.time():.3f} hwnd={h} rect={(bounds.left,bounds.top,bounds.right,bounds.bottom)} "
              f"distinct={len(values)} colors={sorted(values)[:16]}", flush=True)
    report("assertion", r, colors)
    if _content_calls == 1 or not passed:
        # Capture observed occlusion; do not replace the original assertion outcome.
        print(f"[PIXELS] foreground={fg()} owner={owner(h)} above={u32.GetWindow(h, 3)}", flush=True)
        u32.WindowFromPoint.argtypes = [W.POINT]
        u32.WindowFromPoint.restype = W.HWND
        point = W.POINT((r.left+r.right)//2, (r.top+r.bottom)//2)
        hit = u32.WindowFromPoint(point)
        chain = []
        cursor = u32.GetTopWindow(0)
        for _ in range(40):
            if not cursor:
                break
            if visible(cursor):
                title = ctypes.create_unicode_buffer(256)
                u32.GetWindowTextW(cursor, title, 256)
                bounds = rect(cursor)
                chain.append((cursor, title.value, (bounds.left,bounds.top,bounds.right,bounds.bottom)))
            cursor = u32.GetWindow(cursor, 2)
        print(f"[PIXELS] center_hit={hit} zorder={chain}", flush=True)
        out = os.environ.get("KG_OUT")
        if out:
            path = os.path.join(out, f"peek-pixel-call-{_content_calls}.png")
            ps = f'''Add-Type -AssemblyName System.Drawing; $b=New-Object System.Drawing.Bitmap({r.right-r.left},{r.bottom-r.top});
$g=[System.Drawing.Graphics]::FromImage($b); $g.CopyFromScreen({r.left},{r.top},0,0,$b.Size); $b.Save('{path}'); $g.Dispose(); $b.Dispose()'''
            subprocess.run(["powershell", "-NoProfile", "-Command", ps], timeout=20)
    return passed


def centred_on(app, ov, tol=6):
    """The guide is centred on the app, or pushed in just enough to stay on screen (small screens)."""
    a, o = rect(app), rect(ov)
    sw, sh = u32.GetSystemMetrics(0), u32.GetSystemMetrics(1)
    ow, oh = o.right - o.left, o.bottom - o.top
    ax, ay = (a.left + a.right) / 2, (a.top + a.bottom) / 2
    ex = min(max(ax, ow / 2), sw - ow / 2)
    ey = min(max(ay, oh / 2), sh - oh / 2)
    ox, oy = (o.left + o.right) / 2, (o.top + o.bottom) / 2
    return abs(ex - ox) < tol and abs(ey - oy) < tol


def owner(h):
    return u32.GetWindow(h, GW_OWNER)


def fg():
    return u32.GetForegroundWindow()


def focus(h):
    """Reliably bring a test window to the front (same trick KeyGlass uses)."""
    fg_thread = u32.GetWindowThreadProcessId(fg(), None)
    me = k32.GetCurrentThreadId()
    u32.AttachThreadInput(me, fg_thread, True)
    u32.ShowWindow(h, 9)  # SW_RESTORE
    u32.BringWindowToTop(h); u32.SetForegroundWindow(h)
    u32.AttachThreadInput(me, fg_thread, False)
    time.sleep(0.3)


def wait_for(pred, timeout=3.0):
    end = time.time() + timeout
    while time.time() < end:
        v = pred()
        if v:
            return v
        time.sleep(0.05)
    return pred()


TK = r'''
import tkinter as tk, sys
r = tk.Tk(); r.title(sys.argv[1]); r.geometry(sys.argv[2]); r.mainloop()
'''


def spawn_target(title, geom):
    p = subprocess.Popen([sys.executable, "-c", TK, title, geom])
    h = wait_for(lambda: find_title(title), 10)
    return p, h


def _run_e2e():
    if pids_of("keyglass.exe"):
        print("keyglass.exe already running; stop it first"); sys.exit(2)
    if os.path.exists(LOG):
        os.remove(LOG)
    kg = subprocess.Popen([EXE], env={**os.environ, "KEYGLASS_DEBUG": "1"}); time.sleep(2.5)
    check("app starts and stays running", bool(pids_of("keyglass.exe")))

    # Sized to the screen (the Windows Sandbox screen is smaller than Ethan's): two windows side by side.
    sw, sh = u32.GetSystemMetrics(0), u32.GetSystemMetrics(1)
    w, h = min(900, sw // 2 - 40), min(700, sh - 200)
    pa, A = spawn_target("KG-TEST-A", f"{w}x{h}+{20}+{60}")
    pb, B = spawn_target("KG-TEST-B", f"{w}x{h}+{sw // 2 + 20}+{min(250, sh - h - 80)}")
    print(f"   screen {sw}x{sh}, test windows {w}x{h}")
    check("test windows created", bool(A and B))

    # 1. Peek: shows while held, does not steal focus, hides on release.
    focus(A)
    chord_down(); key(VK_SLASH)
    ov = wait_for(lambda: visible_overlays(), 3)
    check("peek: overlay appears while held", bool(ov))
    check("peek: target keeps keyboard focus", fg() == A, f"fg={fg()} A={A}")
    check("peek: guide is actually drawn (first open)", bool(ov) and has_content(ov[0]))
    key(VK_SLASH, True); chord_up()
    check("peek: hides on release", wait_for(lambda: not visible_overlays(), 2))

    # 2. Peek repeat (window already exists): drawn again, hides again.
    focus(A); chord_down(); key(VK_SLASH)
    ov = wait_for(lambda: visible_overlays(), 3)
    check("peek again: guide is drawn after a close", bool(ov) and has_content(ov[0]))
    key(VK_SLASH, True); chord_up()
    check("peek again: hidden after release", wait_for(lambda: not visible_overlays(), 2))

    # 3. Search: double-tap opens, takes focus, Esc closes, focus returns.
    focus(A); time.sleep(0.5)  # clear double-tap window
    double_tap()
    ov = wait_for(lambda: visible_overlays(), 3)
    check("search: opens on double-tap", bool(ov))
    oa = ov[0] if ov else None
    got = wait_for(lambda: oa and fg() == oa, 2)
    check("search: overlay has keyboard focus", bool(got), f"fg={fg()} overlay={oa}")
    if oa:
        check("search: overlay is owned by its app (A)", owner(oa) == A, f"owner={owner(oa)} A={A}")
        ca, co = center(A), center(oa)
        check("search: centered over app A", centred_on(A, oa), f"A={ca} ov={co}")
    tap(VK_ESC)
    check("search: Esc closes it", wait_for(lambda: not visible_overlays(), 2))
    check("search: focus returns to app A", wait_for(lambda: fg() == A, 2), f"fg={fg()}")

    # 4. Follow: overlay follows A when A moves.
    focus(A); time.sleep(0.5); double_tap()
    oa = wait_for(lambda: (visible_overlays() or [None])[0], 3)
    u32.MoveWindow(A, 300, 120, w, h, True)
    time.sleep(0.4)
    if oa:
        ca, co = center(A), center(oa)
        check("follow: overlay moved with app A", centred_on(A, oa), f"A={ca} ov={co}")

    # 5. Pinned: click into B, A's overlay stays with A (does not jump to B).
    focus(B); time.sleep(0.5)
    if oa:
        check("pinned: A's overlay still open after switching to B", visible(oa))
        check("pinned: A's overlay still over A, not B", abs(center(A)[0] - center(oa)[0]) < 6, f"A={center(A)} ov={center(oa)} B={center(B)}")

    # 6. Second app: the ONE shared guide window moves to B (no second window = less RAM).
    double_tap()
    ob = wait_for(lambda: (visible_overlays() or [None])[0], 3)
    check("second app: guide opens over B", bool(ob))
    if ob:
        check("second app: same single window (no new overlay)", len(overlays()) == 1, f"overlays={len(overlays())}")
        check("second app: now owned by B", owner(ob) == B, f"owner={owner(ob)} B={B}")
        check("second app: centred over B", centred_on(B, ob), f"B={center(B)} ov={center(ob)}")
        check("second app: has focus", wait_for(lambda: fg() == ob, 2), f"fg={fg()}")
        tap(VK_ESC)
        check("second app: Esc closes it", wait_for(lambda: not visible_overlays(), 2))
        # hide_overlay restores B asynchronously after hiding the guide. Do not
        # race that restoration by immediately focusing A for the next gesture.
        if not wait_for(lambda: fg() == B, 2):
            raise RuntimeError(f"fixture: Esc did not restore B before switching to A (fg={fg()} B={B})")

    # 7. Double-tap in A opens it over A again; double-tap again closes (toggle).
    focus(A); time.sleep(0.5)
    double_tap()
    oa = wait_for(lambda: (visible_overlays() or [None])[0], 3)
    check("toggle: double-tap reopens over A", bool(oa) and owner(oa) == A)
    time.sleep(0.4)
    double_tap()
    check("toggle: double-tap closes it", wait_for(lambda: not visible_overlays(), 2))

    # 7b. Tap = stays open (the reported bug), and a second tap closes.
    focus(A); time.sleep(0.4); double_tap()
    oa = wait_for(lambda: (visible_overlays() or [None])[0], 3)
    time.sleep(2.0)
    check("tap: guide STAYS open after letting go (2 s later)", bool(oa) and visible(oa))
    check("tap: guide is drawn (after several closes)", bool(oa) and has_content(oa))
    double_tap()
    check("tap: tapping again closes it", wait_for(lambda: not visible_overlays(), 2))

    # 7c. Double-tap Ctrl (one hand) opens and closes.
    focus(A); time.sleep(0.4); ctrl_double_tap()
    oa = wait_for(lambda: (visible_overlays() or [None])[0], 3)
    check("ctrl x2: opens the guide over A", bool(oa) and owner(oa) == A)
    check("ctrl x2: guide has keyboard focus", wait_for(lambda: oa and fg() == oa, 2))
    time.sleep(1.5)
    check("ctrl x2: stays open", bool(oa) and visible(oa))
    check("ctrl x2: guide is drawn", bool(oa) and has_content(oa))
    ctrl_double_tap()
    check("ctrl x2 again: closes it", wait_for(lambda: not visible_overlays(), 2))

    # 7d. Things that must NOT open it.
    focus(A); time.sleep(0.4)
    key(VK_CONTROL); tap(0x43); key(VK_CONTROL, True); time.sleep(0.1)   # Ctrl+C
    key(VK_CONTROL); tap(0x56); key(VK_CONTROL, True); time.sleep(0.5)   # Ctrl+V
    check("no false open: Ctrl+C then Ctrl+V", not visible_overlays())
    tap(VK_CONTROL); time.sleep(0.8); tap(VK_CONTROL); time.sleep(0.5)  # two slow taps
    check("no false open: two slow Ctrl taps", not visible_overlays())
    import random
    random.seed(7); x, y = 500, 400
    for _ in range(300):
        x = min(max(x + random.randint(-25, 25), 50), SW - 50); y = min(max(y + random.randint(-25, 25), 50), SH - 50)
        move_to(x, y); time.sleep(0.008)
    draw([(200, 300), (700, 300), (700, 700), (200, 700), (200, 300)])    # a square
    time.sleep(0.4)
    check("no false open: random mouse movement + square", not visible_overlays())

    # 7e. Drawing a star with the mouse opens it.
    focus(A); time.sleep(0.4)
    r = rect(A); cx, cy = (r.left + r.right) // 2, (r.top + r.bottom) // 2
    draw(star_pts(cx, cy, 180))
    oa = wait_for(lambda: (visible_overlays() or [None])[0], 3)
    check("star: drawing a star opens the guide", bool(oa))
    check("star: guide is drawn", bool(oa) and has_content(oa))
    check("star: guide has keyboard focus", wait_for(lambda: oa and fg() == oa, 2))
    tap(VK_ESC)
    check("star: Esc closes it", wait_for(lambda: not visible_overlays(), 2))
    move_to(cx, cy)
    for label, pts, speed in (("messy hand-drawn star", messy_star_pts(cx, cy, 170), 1.0),
                              ("outline star", outline_star_pts(cx, cy, 170), 0.9)):
        focus(A); time.sleep(0.6)
        draw(pts, speed)
        oa = wait_for(lambda: (visible_overlays() or [None])[0], 3)
        check(f"star: {label} opens the guide", bool(oa))
        tap(VK_ESC)
        wait_for(lambda: not visible_overlays(), 2)
        move_to(cx, cy); time.sleep(1.1)  # past the 1 s cooldown

    # 8. Minimize: overlay hides with its app.
    focus(A); time.sleep(0.5); double_tap()
    oa = wait_for(lambda: (visible_overlays() or [None])[0], 3)
    u32.ShowWindow(A, 6)  # SW_MINIMIZE
    check("minimize: overlay hidden with app", wait_for(lambda: not visible_overlays(), 2))
    u32.ShowWindow(A, 9); time.sleep(0.5)
    if oa and visible(oa):
        tap(VK_ESC) if fg() == oa else None
    focus(A)
    for h in visible_overlays():
        pass

    # 9. Closing the app hides the guide that was over it (the shared window is kept, hidden).
    focus(A); time.sleep(0.5); double_tap()
    wait_for(lambda: visible_overlays(), 3)
    pa.kill()
    focus(B)  # any foreground change triggers cleanup
    gone = wait_for(lambda: not visible_overlays(), 3)
    check("close app: its guide disappears", bool(gone))
    check("close app: still only one overlay window", len(overlays()) <= 1, f"overlays={len(overlays())}")

    # 10. Single instance.
    subprocess.Popen([EXE]); time.sleep(2.5)
    check("single instance: relaunch does not add a copy", len(pids_of("keyglass.exe")) == 1, str(pids_of("keyglass.exe")))
    check("still alive after all tests", bool(pids_of("keyglass.exe")))

    pb.kill()
    log = open(LOG).read() if os.path.exists(LOG) else ""
    check("log has no PANIC", "PANIC" not in log, log.strip()[-300:])
    print("--- log ---\n" + log)
    failed = [n for n, ok in results if not ok]
    print(f"\n{len(results) - len(failed)}/{len(results)} passed")
    sys.exit(1 if failed else 0)


def main():
    run_with_welcome_suppressed(_run_e2e)


if __name__ == "__main__":
    main()
