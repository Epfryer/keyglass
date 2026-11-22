"""Real WebView2 + Rust pack workflow; Windows Sandbox only, no host input."""
import base64
from contextlib import ExitStack
import json
import os
from pathlib import Path
import subprocess
import sys
import time
import urllib.request
from websockets.sync.client import connect
import e2e as t

if not Path(r"C:\kgtools").is_dir():
    raise SystemExit("Sandbox-only test: C:\\kgtools marker is missing")

out = Path(os.environ["KG_OUT"])
root = Path(os.environ["APPDATA"]) / "KeyGlass"
seq = 0
sock = None
connections = ExitStack()


def cdp(method, params=None):
    global seq
    seq += 1
    sock.send(json.dumps({"id": seq, "method": method, "params": params or {}}))
    while True:
        data = json.loads(sock.recv(timeout=20))
        if data.get("id") == seq:
            if "error" in data:
                raise RuntimeError(data["error"])
            return data.get("result", {})


def js(expression):
    result = cdp("Runtime.evaluate", {"expression": expression, "returnByValue": True, "awaitPromise": True})
    if "exceptionDetails" in result:
        raise RuntimeError(result["exceptionDetails"])
    return result.get("result", {}).get("value")


def click(text):
    js(f"Array.from(document.querySelectorAll('.kg-user-packs button')).find(b=>b.textContent==={json.dumps(text)}).click()")


def field(label, value):
    js(f"document.querySelector('[aria-label={json.dumps(label)}]').value={json.dumps(value)}")


def status():
    return js("document.querySelector('.kg-user-packs [role=status]').textContent")


def shot(name):
    data = cdp("Page.captureScreenshot", {"format": "png"})
    (out / name).write_bytes(base64.b64decode(data["data"]))


def targets():
    try:
        opener = urllib.request.build_opener(urllib.request.ProxyHandler({}))
        with opener.open("http://127.0.0.1:9222/json", timeout=2) as response:
            return json.load(response)
    except OSError:
        return []


with t.skip_welcome():
    kg = subprocess.Popen([t.EXE], env={**os.environ, "KEYGLASS_DEBUG": "1", "WEBVIEW2_ADDITIONAL_BROWSER_ARGUMENTS": "--remote-debugging-port=9222 --remote-allow-origins=*"})
    fixture = None
    try:
        fixture, win = t.spawn_target("KG Packs App", "900x650+80+60")
        time.sleep(2.5)
        t.focus(win)
        t.ctrl_double_tap()
        t.check("pack workflow: guide opens", bool(t.wait_for(t.visible_overlays, 5)))
        pages = t.wait_for(lambda: [p for p in targets() if p.get("type") == "page" and "tauri" in p.get("url", "")], 10)
        if not pages:
            diagnostic = subprocess.run(["powershell", "-NoProfile", "-Command", "Get-CimInstance Win32_Process | Where-Object {$_.Name -like '*webview*'} | Select-Object Name,CommandLine | ConvertTo-Json -Compress; netstat -ano | Select-String ':9222'"], capture_output=True, text=True)
            print(diagnostic.stdout, diagnostic.stderr, flush=True)
            raise RuntimeError(f"No app WebView debugging target: {targets()}")
        sock = connections.enter_context(connect(pages[0]["webSocketDebuggerUrl"], origin="http://localhost"))
        js("document.querySelector('#help').click()")
        t.check("pack workflow: settings editor opens", bool(t.wait_for(lambda: js("!!document.querySelector('.kg-user-packs') && !document.querySelector('#kg-settings').hidden"), 5)))
        click("New pack")
        field("Pack ID", "sandbox-pack")
        field("Pack name", "Sandbox shortcuts")
        js("(()=>{const s=document.querySelector('[aria-label=\"Which app?\"]');s.value='autocad';s.dispatchEvent(new Event('change'));})()")
        click("Add shortcut")
        field("Shortcut 1", "Ctrl+S")
        field("Command 1", "MY_SAVE")
        field("Explanation 1", "My custom save command")
        js("document.querySelector('.kg-user-packs').scrollIntoView({block:'start'})")
        shot("user-packs-editor.png")
        click("Save pack")
        saved = root / "packs" / "sandbox-pack.json"
        t.check("pack workflow: form saves a real pack file", bool(t.wait_for(saved.exists, 5)))
        data = json.loads(saved.read_text())
        t.check("pack workflow: saved fields match", data["app"] == "autocad" and data["bindings"][0]["command"] == "MY_SAVE")
        bindings = t.wait_for(lambda: js("window.__TAURI_INTERNALS__.invoke('get_bindings',{app:'autocad'}).then(xs=>xs.filter(x=>x.kind==='shortcut' && x.trigger.toLowerCase()==='ctrl+s').map(x=>x.command))") == ["MY_SAVE"], 5)
        t.check("pack workflow: user shortcut replaces bundled Ctrl+S", bool(bindings))
        t.check("pack workflow: saved pack labeled yours", bool(t.wait_for(lambda: "yours" in status(), 5)))
        click("Export a copy")
        t.check("pack workflow: native export reports a path", bool(t.wait_for(lambda: status().startswith("Exported a copy: "), 5)))
        first = Path(status().removeprefix("Exported a copy: "))
        t.check("pack workflow: exported file matches saved pack", json.loads(first.read_text()) == data)
        click("Export a copy")
        t.check("pack workflow: repeated export never overwrites", bool(t.wait_for(lambda: status().startswith("Exported a copy: ") and str(first) != status().removeprefix("Exported a copy: "), 5)))
        replacement = {**data, "name": "Imported replacement"}
        imported = out / "import-pack.json"
        imported.write_text(json.dumps(replacement))
        doc = cdp("DOM.getDocument")
        node = cdp("DOM.querySelector", {"nodeId": doc["root"]["nodeId"], "selector": ".kg-user-packs input[type=file]"})
        cdp("DOM.setFileInputFiles", {"nodeId": node["nodeId"], "files": [str(imported)]})
        t.check("pack workflow: real file selection loads preview", bool(t.wait_for(lambda: "Imported preview" in status(), 5)))
        t.check("pack workflow: preview does not change saved file", json.loads(saved.read_text())["name"] == "Sandbox shortcuts")
        click("Save pack")
        t.check("pack workflow: duplicate requires confirmation", bool(t.wait_for(lambda: js("!document.querySelector('[aria-label=\"Replace existing pack?\"]').hidden"), 5)))
        click("Cancel replacement")
        t.check("pack workflow: cancellation preserves saved file", json.loads(saved.read_text())["name"] == "Sandbox shortcuts")
        click("Save pack")
        t.wait_for(lambda: js("!document.querySelector('[aria-label=\"Replace existing pack?\"]').hidden"), 5)
        click("Replace existing pack")
        t.check("pack workflow: explicit replacement persists", bool(t.wait_for(lambda: json.loads(saved.read_text())["name"] == "Imported replacement", 5)))
        field("Pack name", "Unsaved edit that must not survive reload")
        js("document.querySelector('#kg-settings [data-act=done]').click();document.querySelector('#help').click()")
        t.check("pack workflow: reopen reloads saved pack", bool(t.wait_for(lambda: js("document.querySelector('[aria-label=\"Pack name\"]').value") == "Imported replacement", 5)))
        js("document.querySelector('.kg-user-packs').scrollIntoView({block:'start'})")
        shot("user-packs-saved.png")
        (out / "verified-saved-pack.json").write_text(saved.read_text(), encoding="utf-8")
        (out / "verified-exported-pack.json").write_text(first.read_text(), encoding="utf-8")
    finally:
        connections.close()
        if fixture:
            fixture.terminate()
            fixture.wait(timeout=5)
        kg.terminate()
        kg.wait(timeout=5)

failed = [name for name, ok in t.results if not ok]
print(f"{len(t.results)-len(failed)}/{len(t.results)} passed")
sys.exit(bool(failed))
