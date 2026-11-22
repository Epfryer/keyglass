"""Native UIA acceptance on the normal executable; Sandbox only, no CDP/devtools."""
import hashlib,os,pathlib,subprocess,sys,time
import e2e as t
if not pathlib.Path(r'C:\kgtools').is_dir():raise SystemExit('Sandbox only')
with t.skip_welcome():
    subprocess.run(['taskkill','/IM','keyglass.exe','/T','/F'],capture_output=True)
    app=subprocess.Popen([t.EXE],env={**os.environ,'KEYGLASS_DEBUG':'1'})
    fixture=None
    try:
        fixture,win=t.spawn_target('KG Maintenance App','900x650+80+60')
        time.sleep(2.5);t.focus(win);time.sleep(.3);t.ctrl_double_tap()
        overlays=t.wait_for(t.visible_overlays,5)
        if not overlays:raise RuntimeError('guide did not open')
        result=subprocess.run(['powershell','-NoProfile','-ExecutionPolicy','Bypass','-File',str(pathlib.Path(__file__).with_suffix('.ps1')),'-Window',str(overlays[0])],capture_output=True,text=True,errors='replace',timeout=90)
        print('Normal executable SHA256:',hashlib.sha256(pathlib.Path(t.EXE).read_bytes()).hexdigest())
        print(result.stdout);print(result.stderr)
        sys.exit(result.returncode)
    finally:
        if fixture:fixture.terminate();fixture.wait(timeout=5)
        app.terminate();app.wait(timeout=10)
