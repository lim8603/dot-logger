# run the harness; optionally pin its threads; report run delay per thread
import subprocess,sys,time,os,json
name,binary,mode,rate=sys.argv[1:5]; extra=sys.argv[5:]
O='/data/build/s1cmp/out/'
p=subprocess.Popen([f'/data/build/s1cmp/{binary}','--mode','net','--profile','size:4096','--rate',rate,'--seconds','20',*extra],stdout=open(O+name+'.json','w'),stderr=open(O+name+'.err','w'))
time.sleep(2.5); import glob
def kids(pid):
    r=[pid]
    for c in open(f'/proc/{pid}/task/{pid}/children').read().split(): r+=kids(int(c))
    return r
def allkids():
    r=[]
    for d in glob.glob(f'/proc/{p.pid}/task/*/children'):
        for c in open(d).read().split(): r+=kids(int(c))
    return r
P={}
for pid in [p.pid]+allkids():
    for t in os.listdir(f'/proc/{pid}/task'): P[t]=pid
cpus={'spread':[2,4,6,8,10,12,14],'same':[4]}.get(mode)
T={}
for i,t in enumerate(sorted(P,key=int)):
    c=open(f'/proc/{P[t]}/task/{t}/comm').read().strip(); T[t]=c if P[t]==p.pid else 'CLIENT '+c
    if mode=='rt':
        if c.startswith('dot-logger') or P[t]!=p.pid: os.system(f'chrt -r -p 5 {t}')
    if cpus: os.sched_setaffinity(int(t),{cpus[i%len(cpus)]})
def ss(t): return [int(x) for x in open(f'/proc/{P[t]}/task/{t}/schedstat').read().split()]
def sw(t): return {l.split(':')[0]:int(l.split()[1]) for l in open(f'/proc/{P[t]}/task/{t}/status') if 'ctxt' in l}
a={t:(ss(t),sw(t)) for t in T}; time.sleep(16); b={}
for t in T:
    try: b[t]=(ss(t),sw(t))
    except OSError: pass
p.wait()
d=json.load(open(O+name+'.json')); g=d['clients'][0]
def f(o,n):
    if isinstance(o,dict):
        if o.get('section')==n and o.get('mean_ns'): return o
        for v in o.values():
            r=f(v,n)
            if r: return r
    if isinstance(o,list):
        for v in o:
            r=f(v,n)
            if r: return r
print(name,'gap',g['gap_events'],g['gap_records'],{s:(round(x['mean_ns']/1e3),round(x['max_ns']/1e3)) for s in('ServerWindowHold','ClientAckRpc') if (x:=f(d,s))})
for t in b:
    r=(b[t][0][1]-a[t][0][1])/1e6; c=(b[t][0][0]-a[t][0][0])/1e6
    if c>100: print(f"    {T[t]:24} cpu {c:7.0f} ms  run-delay {r:7.1f} ms  involuntary {b[t][1]['nonvoluntary_ctxt_switches']-a[t][1]['nonvoluntary_ctxt_switches']}")
