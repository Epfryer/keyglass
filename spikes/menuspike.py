"""SPIKE (throwaway): what shortcut info can Windows give us about ANY app, without a pack?
Read-only by default. Three sources:
  win32  - classic menu bar (GetMenu): "&Save\tCtrl+S"
  uia    - UI Automation tree: AcceleratorKey / AccessKey properties, and "Ctrl+X" text in names/tooltips
  expand - (only with --expand) opens each top-level menu via UIA, reads items, closes it again
usage: python menuspike.py <exe-name-or-pid> [--expand] [--json out.json]
"""
import ctypes, ctypes.wintypes as W, json, re, sys, time
import comtypes, comtypes.client

comtypes.client.GetModule("UIAutomationCore.dll")
from comtypes.gen import UIAutomationClient as U  # noqa: E402

u32 = ctypes.WinDLL("user32")
SHORTCUT_RE = re.compile(r"\b((?:Ctrl|Control|Alt|Shift|Win)\s*\+\s*)+(?:F\d{1,2}|[A-Z0-9]|Del(?:ete)?|Ins(?:ert)?|Home|End|Page ?Up|Page ?Down|PgUp|PgDn|Tab|Enter|Space|Esc|Backspace|Left|Right|Up|Down|[\[\]\\;',./`=+-])\b|\bF\d{1,2}\b", re.I)


def pids(name_or_pid):
    if name_or_pid.isdigit():
        return [int(name_or_pid)]
    import subprocess
    out = subprocess.run(["tasklist", "/FI", f"IMAGENAME eq {name_or_pid}", "/FO", "CSV", "/NH"], capture_output=True, text=True).stdout
    return [int(l.split('","')[1]) for l in out.splitlines() if l.startswith('"')]


def main_window(pid_list):
    best = []
    @ctypes.WINFUNCTYPE(W.BOOL, W.HWND, W.LPARAM)
    def cb(h, _):
        p = W.DWORD(); u32.GetWindowThreadProcessId(h, ctypes.byref(p))
        if p.value in pid_list and u32.IsWindowVisible(h) and not u32.GetWindow(h, 4):
            r = W.RECT(); u32.GetWindowRect(h, ctypes.byref(r))
            best.append(((r.right - r.left) * (r.bottom - r.top), h))
        return True
    u32.EnumWindows(cb, 0)
    return max(best)[1] if best else None


def win32_menu(hmenu, path="", depth=0, out=None):
    out = [] if out is None else out
    if not hmenu or depth > 6:
        return out
    for i in range(u32.GetMenuItemCount(hmenu)):
        buf = ctypes.create_unicode_buffer(256)
        u32.GetMenuStringW(hmenu, i, buf, 256, 0x400)  # MF_BYPOSITION
        text = buf.value
        sub = u32.GetSubMenu(hmenu, i)
        label, _, accel = text.replace("\x08", "\t").partition("\t")
        label = label.replace("&", "")
        if sub:
            win32_menu(sub, f"{path}{label} > ", depth + 1, out)
        elif label:
            out.append({"path": path + label, "shortcut": accel})
    return out


def uia_scan(uia, el, limit_s=20):
    cache = uia.CreateCacheRequest()
    for pid in (U.UIA_NamePropertyId, U.UIA_ControlTypePropertyId, U.UIA_AcceleratorKeyPropertyId,
                U.UIA_AccessKeyPropertyId, U.UIA_HelpTextPropertyId):
        cache.AddProperty(pid)
    t0 = time.time()
    arr = el.FindAllBuildCache(U.TreeScope_Descendants, uia.CreateTrueCondition(), cache)
    n = arr.Length
    accel, access, in_text = [], [], []
    for i in range(n):
        e = arr.GetElement(i)
        name = e.CachedName or ""
        a = e.CachedAcceleratorKey or ""
        k = e.CachedAccessKey or ""
        h = e.CachedHelpText or ""
        if a:
            accel.append({"name": name, "shortcut": a})
        if k:
            access.append({"name": name, "keytip": k})
        for t in (name, h):
            m = SHORTCUT_RE.search(t)
            if m and not a:
                in_text.append({"name": name[:80], "text": t[:120], "shortcut": m.group(0)})
                break
    return {"elements": n, "seconds": round(time.time() - t0, 2), "accelerator": accel, "accesskey": access, "in_text": in_text}


def uia_expand_menus(uia, el, pid_list):
    """Open each top-level menu, read what appears, close it. Touches the UI (menus open briefly)."""
    cond = uia.CreatePropertyCondition(U.UIA_ControlTypePropertyId, U.UIA_MenuItemControlTypeId)
    bar_cond = uia.CreatePropertyCondition(U.UIA_ControlTypePropertyId, U.UIA_MenuBarControlTypeId)
    bars = el.FindAll(U.TreeScope_Descendants, bar_cond)
    found = []
    root = uia.GetRootElement()
    for b in range(bars.Length):
        tops = bars.GetElement(b).FindAll(U.TreeScope_Children, cond)
        for i in range(tops.Length):
            top = tops.GetElement(i)
            name = top.CurrentName
            try:
                pat = top.GetCurrentPattern(U.UIA_ExpandCollapsePatternId).QueryInterface(U.IUIAutomationExpandCollapsePattern)
                pat.Expand()
            except Exception as ex:  # noqa: BLE001
                found.append({"menu": name, "error": str(ex)[:80]})
                continue
            time.sleep(0.5)
            items = []
            # popups may live under the item, under the window, or as separate top-level windows
            for scope_el in (top, el, root):
                arr = scope_el.FindAll(U.TreeScope_Descendants if scope_el is not root else U.TreeScope_Children, cond if scope_el is not root else uia.CreateTrueCondition())
                for j in range(arr.Length):
                    e = arr.GetElement(j)
                    if scope_el is root:
                        if e.CurrentProcessId not in pid_list:
                            continue
                        sub = e.FindAll(U.TreeScope_Descendants, cond)
                        for k in range(sub.Length):
                            s = sub.GetElement(k)
                            items.append((s.CurrentName, s.CurrentAcceleratorKey))
                    else:
                        items.append((e.CurrentName, e.CurrentAcceleratorKey))
            seen = set()
            for n, a in items:
                if (n, a) in seen or n == name:
                    continue
                seen.add((n, a))
                found.append({"menu": name, "item": n, "shortcut": a or ""})
            try:
                pat.Collapse()
            except Exception:  # noqa: BLE001
                pass
            time.sleep(0.2)
    return found


def main():
    target = sys.argv[1]
    expand = "--expand" in sys.argv
    out_path = sys.argv[sys.argv.index("--json") + 1] if "--json" in sys.argv else None
    pl = pids(target)
    hwnd = main_window(pl)
    if not hwnd:
        print(json.dumps({"target": target, "error": "no window"})); return
    buf = ctypes.create_unicode_buffer(256); u32.GetWindowTextW(hwnd, buf, 256)
    res = {"target": target, "title": buf.value}
    res["win32_menu"] = win32_menu(u32.GetMenu(hwnd))
    uia = comtypes.client.CreateObject(U.CUIAutomation, interface=U.IUIAutomation)
    el = uia.ElementFromHandle(hwnd)
    try:
        res["uia"] = uia_scan(uia, el)
    except Exception as ex:  # noqa: BLE001
        res["uia"] = {"error": str(ex)[:200]}
    if expand:
        try:
            res["expanded"] = uia_expand_menus(uia, el, pl)
        except Exception as ex:  # noqa: BLE001
            res["expanded"] = [{"error": str(ex)[:200]}]
    w = res["win32_menu"]; x = res.get("uia", {}); e = res.get("expanded", [])
    summary = {
        "target": target, "title": res["title"][:60],
        "win32_items": len(w), "win32_with_shortcut": sum(1 for i in w if i["shortcut"]),
        "uia_elements": x.get("elements"), "uia_seconds": x.get("seconds"),
        "uia_accelerator": len(x.get("accelerator", [])), "uia_accesskey": len(x.get("accesskey", [])),
        "uia_shortcut_in_text": len(x.get("in_text", [])),
        "expanded_items": len([i for i in e if "item" in i]), "expanded_with_shortcut": len([i for i in e if i.get("shortcut")]),
    }
    print(json.dumps(summary))
    if out_path:
        json.dump(res, open(out_path, "w", encoding="utf-8"), indent=1, ensure_ascii=False)


if __name__ == "__main__":
    main()
