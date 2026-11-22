"""Run the Rhino-pack UI regression on a named fixture, NOT installed Rhino."""
import os,pathlib,shutil,subprocess,sys,tempfile,time
import e2e as t
if not pathlib.Path(r'C:\kgtools').is_dir():raise SystemExit('Sandbox only')
base=pathlib.Path(sys.executable).parent
folder=pathlib.Path(tempfile.mkdtemp(prefix='kg-rhino-fixture-',dir=os.environ['TEMP']))
exe=folder/'Rhino.exe';shutil.copyfile(sys.executable,exe)
for dll in base.glob('*.dll'):shutil.copyfile(dll,folder/dll.name)
env={**os.environ,'PYTHONHOME':str(base)}
fixture=subprocess.Popen([str(exe),str(pathlib.Path(__file__).with_name('menuapp.py')),'Rhino-pack fixture'],env=env)
try:
    if not t.wait_for(lambda:t.find_title('Rhino-pack fixture'),10):raise RuntimeError('Rhino-pack fixture did not open')
    print('TEST TARGET: named Tk fixture loading Rhino pack; NOT real Rhino',flush=True)
    r=subprocess.run([sys.executable,str(pathlib.Path(__file__).with_name('dropdown_check.py'))],env=os.environ)
    sys.exit(r.returncode)
finally:
    fixture.terminate();fixture.wait(timeout=5)
