"""Normal-release acceptance, Sandbox only; retains every child result and EXE hash."""
import hashlib, json, os, pathlib, re, subprocess, sys, time
ROOT = pathlib.Path(__file__).resolve().parent
OUT = pathlib.Path(os.environ['KG_OUT'])
EXE = pathlib.Path(os.environ['KEYGLASS_EXE'])
if not pathlib.Path(r'C:\kgtools').is_dir(): raise SystemExit('Sandbox only')
initial = hashlib.sha256(EXE.read_bytes()).hexdigest()
rows = []
for label, script, env_extra in [
    ('e2e-first','e2e_trace.py',{}), ('e2e-second','e2e_trace.py',{}),
    ('basics','basics_check.py',{}), ('rhino-pack-fixture-dropdown','dropdown_fixture_check.py',{}),
    ('ai-notice','ai_notice_check.py',{}),
    ('keyboard-100','a11y_check.py',{'KG_A11Y_SIZE':'100'}),
    ('keyboard-125','a11y_check.py',{'KG_A11Y_SIZE':'125'}),
    ('keyboard-150','a11y_check.py',{'KG_A11Y_SIZE':'150'}),
    ('maintenance-ui','maintenance_ui.py',{}),
    ('typed-context','typed_context_check.py',{}),
    ('resources','resource_check.py',{}),
]:
    print('START',label,flush=True)
    subprocess.run(['taskkill','/IM','keyglass.exe','/T','/F'],capture_output=True)
    time.sleep(.5)
    result = subprocess.run([sys.executable,str(ROOT/script)],cwd=ROOT,env={**os.environ,**env_extra},capture_output=True,text=True,errors='replace',timeout=180)
    text = result.stdout + '\n' + result.stderr
    (OUT/(label+'.log')).write_text(text,encoding='utf-8')
    if os.path.exists(os.path.join(os.environ['TEMP'],'keyglass.log')):
        (OUT/(label+'.keyglass.log')).write_text(pathlib.Path(os.environ['TEMP'],'keyglass.log').read_text(errors='replace'),encoding='utf-8')
    match = re.findall(r'(\d+)/(\d+) passed',text)
    clean = result.returncode==0 and 'Traceback' not in text and not re.search(r'\bFAIL\b',text)
    if script!='resource_check.py': clean = clean and bool(match) and all(a==b for a,b in match)
    current = hashlib.sha256(EXE.read_bytes()).hexdigest()
    row={'label':label,'exit_code':result.returncode,'counts':match,'passed':bool(clean),'sha256':current,'same_executable':current==initial}
    rows.append(row)
    (OUT/'acceptance-results.json').write_text(json.dumps({'sha256':initial,'results':rows},indent=2),encoding='utf-8')
    print(json.dumps(row),flush=True)
print(f"{sum(r['passed'] and r['same_executable'] for r in rows)}/{len(rows)} suites passed",flush=True)
sys.exit(0 if all(r['passed'] and r['same_executable'] for r in rows) else 1)
