"""Measure warm-hidden idle CPU and working set; Sandbox only, no host input."""
import ctypes, json, os, pathlib, subprocess, sys, time
import e2e as t
if not pathlib.Path(r'C:\kgtools').is_dir(): raise SystemExit('Sandbox only')
# PowerShell inventories parent/child PIDs once; it is not part of the measured tree.
PS = r'''
$rows=@(Get-CimInstance Win32_Process | Select-Object ProcessId,ParentProcessId,Name)
$rows | ConvertTo-Json -Compress
'''
def processes():
    r=subprocess.run(['powershell','-NoProfile','-Command',PS],capture_output=True,text=True,check=True)
    return json.loads(r.stdout)
class PMC(ctypes.Structure):
    _fields_=[('cb',ctypes.c_ulong),('PageFaultCount',ctypes.c_ulong)]+[(n,ctypes.c_size_t) for n in ['PeakWorkingSetSize','WorkingSetSize','QuotaPeakPagedPoolUsage','QuotaPagedPoolUsage','QuotaPeakNonPagedPoolUsage','QuotaNonPagedPoolUsage','PagefileUsage','PeakPagefileUsage']]
k=ctypes.WinDLL('kernel32',use_last_error=True); psapi=ctypes.WinDLL('psapi',use_last_error=True)
k.OpenProcess.restype=ctypes.c_void_p; k.OpenProcess.argtypes=[ctypes.c_ulong,ctypes.c_int,ctypes.c_ulong]
k.CloseHandle.argtypes=[ctypes.c_void_p]
k.GetProcessTimes.argtypes=[ctypes.c_void_p]+[ctypes.POINTER(ctypes.c_ulonglong)]*4
psapi.GetProcessMemoryInfo.argtypes=[ctypes.c_void_p,ctypes.POINTER(PMC),ctypes.c_ulong]
def sample(pid):
    h=k.OpenProcess(0x410,False,pid)
    if not h: raise RuntimeError(f'Cannot inspect process {pid}')
    try:
        times=[ctypes.c_ulonglong() for _ in range(4)]
        if not k.GetProcessTimes(h,*[ctypes.byref(x) for x in times]): raise ctypes.WinError(ctypes.get_last_error())
        memory=PMC(); memory.cb=ctypes.sizeof(memory)
        if not psapi.GetProcessMemoryInfo(h,ctypes.byref(memory),memory.cb): raise ctypes.WinError(ctypes.get_last_error())
        return {'cpu_seconds':(times[2].value+times[3].value)/1e7,'working_set_bytes':memory.WorkingSetSize}
    finally: k.CloseHandle(h)
subprocess.run(['taskkill','/IM','keyglass.exe','/F'],capture_output=True)
with t.skip_welcome():
    app=subprocess.Popen([t.EXE]); fixture=None
    try:
        time.sleep(2)
        fixture=subprocess.Popen([sys.executable,str(pathlib.Path(__file__).with_name('menuapp.py')),'KG Resource App'])
        win=t.wait_for(lambda:t.find_title('KG Resource App'),10)
        if not win: raise RuntimeError('fixture did not open')
        t.focus(win);time.sleep(.4);t.ctrl_double_tap()
        if not t.wait_for(t.visible_overlays,5): raise RuntimeError('guide did not open')
        time.sleep(2);t.tap(0x1B)
        if not t.wait_for(lambda:not t.visible_overlays(),4): raise RuntimeError('guide not hidden')
        time.sleep(3)
        inventory=processes(); ids={app.pid}
        while True:
            next_ids=ids|{x['ProcessId'] for x in inventory if x['ParentProcessId'] in ids}
            if next_ids==ids:break
            ids=next_ids
        names={x['ProcessId']:x['Name'] for x in inventory}
        before={pid:sample(pid) for pid in ids};start=time.monotonic();time.sleep(10)
        fresh=processes();after_ids={app.pid}
        while True:
            expanded=after_ids|{x['ProcessId'] for x in fresh if x['ParentProcessId'] in after_ids}
            if expanded==after_ids:break
            after_ids=expanded
        if after_ids!=ids:raise RuntimeError(f'Idle process membership changed; measurement invalid: before={sorted(ids)} after={sorted(after_ids)}')
        after={pid:sample(pid) for pid in ids}
        elapsed=time.monotonic()-start
        data={'state':'warm hidden, after one open/close','sample_seconds':elapsed,'cpu_definition':'percent of one logical CPU; not divided by logical processor count','processes':[{'pid':pid,'name':names.get(pid,''),'working_set_mb':after[pid]['working_set_bytes']/1048576,'cpu_percent':100*(after[pid]['cpu_seconds']-before[pid]['cpu_seconds'])/elapsed} for pid in sorted(ids)]}
        data['main']=next(x for x in data['processes'] if x['pid']==app.pid)
        data['tree_working_set_mb']=sum(x['working_set_mb'] for x in data['processes'])
        data['tree_cpu_percent']=sum(x['cpu_percent'] for x in data['processes'])
        pathlib.Path(os.environ['KG_OUT'],'idle-resources.json').write_text(json.dumps(data,indent=2),encoding='utf-8')
        print(json.dumps(data,indent=2))
    finally:
        if fixture:fixture.terminate()
        app.terminate();app.wait(timeout=10)
