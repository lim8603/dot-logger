import json,subprocess,time,fcntl
B='/data/build/s1cmp/s3'; O='/data/build/goal/'
def go(rate,secs,win):
    for _ in range(60):
        if float(open('/proc/loadavg').read().split()[0])<1.0: break
        time.sleep(3)
    p=subprocess.run([B,'--mode','net','--profile','size:4096','--rate',str(rate),'--seconds',str(secs),'--ack-window',str(win),'--shutdown-s','30'],capture_output=True,text=True,timeout=secs+90)
    if not p.stdout.strip(): print(rate,win,'could not run',p.stderr[-200:],flush=True); return
    open(O+'runs.jsonl','a').write(p.stdout.strip()+'\n'); d=json.loads(p.stdout); c=d['clients'][0]
    holes=[(a/rate,b-a+1) for s in c['seq'] for a,b in s['hole_ranges']]
    total=sum(s['holes'] for s in c['seq'])
    print(time.strftime('%H:%M:%S'),rate,f'{secs}s win',win,'lossless',d['lossless'],'refused',d['rt']['refused'],'gap',c['gap_records'],f'({100*c["gap_records"]/d["rt"]["generated"]:.4f}%) events',c['gap_events'],'at s',[(round(t,2),n) for t,n in holes][:8],'server cpu',max(round(t['cpu_ms']/secs/1000,2) for t in d['threads_cpu']),flush=True)
with open('/tmp/dot-logger-measure.lock','w') as l:
    fcntl.flock(l,fcntl.LOCK_EX)
    for _ in range(3):
        go(73500,60,512); go(73500,60,1024)
    for r in (98000,122000,147000): go(r,20,1024)
