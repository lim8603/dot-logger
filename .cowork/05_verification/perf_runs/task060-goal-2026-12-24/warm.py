import json,subprocess,time,fcntl,os
B='/data/build/s1cmp/s3'; O='/data/build/goal/'
SPIN='import os\nos.sched_setscheduler(0,os.SCHED_IDLE,os.sched_param(0))\nwhile True: pass'
def clock(): 
    v=[int(open(f'/sys/devices/system/cpu/cpu{i}/cpufreq/scaling_cur_freq').read())/1e6 for i in range(os.cpu_count())]; return f'{min(v):.1f}~{max(v):.1f}GHz'
def go(win,warm):
    sp=[subprocess.Popen(['python3','-c',SPIN]) for _ in range(os.cpu_count())] if warm else []
    try:
        time.sleep(3); hz=clock()
        p=subprocess.run([B,'--mode','net','--profile','size:4096','--rate','73500','--seconds','10','--ack-window',str(win),'--shutdown-s','30'],capture_output=True,text=True,timeout=80)
    finally:
        for s in sp: s.kill(); s.wait()
    d=json.loads(p.stdout); d['warm']=warm; open(O+'warm.jsonl','a').write(json.dumps(d)+'\n'); c=d['clients'][0]
    H=[(a/73500,b-a+1) for s in c['seq'] for a,b in s['hole_ranges']]
    print('awake' if warm else 'idle ',win,hz,'gap',c['gap_records'],'first 1 s',sum(n for t,n in H if t<1),[(round(t,3),n) for t,n in H][:5],flush=True)
with open('/tmp/dot-logger-measure.lock','w') as l:
    fcntl.flock(l,fcntl.LOCK_EX)
    for _ in range(5):
        for win in (512,1024):
            for warm in (False,True): go(win,warm)
