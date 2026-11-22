"""Run KeyGlass desktop tests inside Windows Sandbox, so they never touch Ethan's mouse/keyboard.

usage: python tests/sandbox/run_sandbox.py e2e.py basics_check.py dropdown_check.py
Results: C:/Users/epf20/dev/keyglass-runner/sandbox-out/<test>.log  (+ .keyglass.log, screenshots)
Only one Sandbox can run at a time. Apps not in the Sandbox (Rhino, AutoCAD, Photoshop) can't be tested here.
"""
import os, shutil, subprocess, sys, time

ROOT = os.environ.get("KG_TEST_ROOT", r"C:\Users\epf20\dev\keyglass")
OUT = os.environ.get("KG_TEST_OUT", r"C:\Users\epf20\dev\keyglass-runner\sandbox-out")
PY = os.path.dirname(sys.executable)
EXE = os.environ.get("KG_TEST_EXE", ROOT + r"\target\release\keyglass.exe")
tests = sys.argv[1:] or ["e2e.py", "basics_check.py", "dropdown_check.py"]

shutil.rmtree(OUT, ignore_errors=True); os.makedirs(OUT)
wsb = f"""<Configuration>
  <VGpu>Enable</VGpu>
  <Networking>Enable</Networking>
  <MemoryInMB>6144</MemoryInMB>
  <ClipboardRedirection>Disable</ClipboardRedirection>
  <MappedFolders>
    <MappedFolder><HostFolder>{ROOT}</HostFolder><SandboxFolder>{ROOT}</SandboxFolder><ReadOnly>true</ReadOnly></MappedFolder>
    <MappedFolder><HostFolder>{PY}</HostFolder><SandboxFolder>{PY}</SandboxFolder><ReadOnly>true</ReadOnly></MappedFolder>
    <MappedFolder><HostFolder>{os.path.join(os.path.dirname(OUT), "sandbox-tools")}</HostFolder><SandboxFolder>C:\\kgtools</SandboxFolder><ReadOnly>true</ReadOnly></MappedFolder>
    <MappedFolder><HostFolder>{OUT}</HostFolder><SandboxFolder>C:\\Users\\epf20\\AppData\\Local\\hermes\\cache\\scratch</SandboxFolder><ReadOnly>false</ReadOnly></MappedFolder>
  </MappedFolders>
  <LogonCommand><Command>cmd /c "set KG_TEST_ROOT={ROOT}&amp;&amp; set KEYGLASS_EXE={EXE}&amp;&amp; set PYDIR={PY}&amp;&amp; set KG_TESTS={' '.join(tests)}&amp;&amp; {ROOT}\\tests\\sandbox\\run.cmd"</Command></LogonCommand>
</Configuration>"""
cfg = os.path.join(os.path.dirname(OUT), "kg.wsb"); open(cfg, "w").write(wsb)
subprocess.Popen(["cmd", "/c", "start", "", cfg])
deadline = time.time() + 60 * 25
status = os.path.join(OUT, "status.txt")
while time.time() < deadline:
    s = open(status).read() if os.path.exists(status) else ""
    if "done" in s: break
    time.sleep(10)
else:
    print("TIMEOUT; status:", open(status).read() if os.path.exists(status) else "sandbox never started")
for t in tests:
    p = os.path.join(OUT, os.path.splitext(t)[0] + ".log")
    lines = open(p, errors="replace").read().splitlines() if os.path.exists(p) else ["(no log)"]
    print(f"--- {t}:", *([l for l in lines if "FAIL" in l or "passed" in l][-8:] or lines[-6:]), sep="\n   ")
