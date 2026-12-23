# tr3.py <run.json>: where the subscription window sits when each gap starts
import array,glob,json,sys,bisect,collections
R=[]
for f in glob.glob('/dev/shm/trace-*.bin'):
    a=array.array('Q'); a.frombytes(open(f,'rb').read()); R+=[(a[i],a[i+1]) for i in range(0,len(a),2) if a[i]>1]
R.sort(); t=[r[0] for r in R]; k=[chr(r[1]>>56) for r in R]; v=[r[1]&((1<<48)-1) for r in R]; u=[(r[1]>>48)&255 for r in R]; t0=t[0]
print('events',len(R),'gap records',json.load(open(sys.argv[1]))['clients'][0]['gap_records'])
q=dict(O=0,S=0,F=0,Q=0,A=0); lastG=-1e18; out=[]
srv=set('(wXrxkuySPCA'); cli=set('iIoZFQTD'); lastS=lastC=t0; silS=[];silC=[]
for i in range(len(R)):
    c=k[i]
    if c in srv:
        if t[i]-lastS>3e5: silS.append((t[i],t[i]-lastS))
        lastS=t[i]
    elif c in cli:
        if t[i]-lastC>3e5: silC.append((t[i],t[i]-lastC))
        lastC=t[i]
    if c in 'OSF': q[c]+=1
    elif c in 'QA': q[c]+=v[i]
    elif c=='G':
        if t[i]-lastG>2e6: out.append((i,dict(q)))
        lastG=t[i]
print('gap starts',len(out)); cls=collections.Counter()
for i,s in out:
    w=dict(queue=s['O']-s['S'],wire=s['S']-s['F'],client=s['F']-s['Q'],ack=s['Q']-s['A']); big=max(w,key=w.get); cls[big]+=1
    T=t[i]; a=bisect.bisect_left(t,T-1_800_000); kk=k[a:i]; n=kk.count
    sS=max([d for x,d in silS if T-2.5e6<x<T+1e6],default=0); sC=max([d for x,d in silC if T-2.5e6<x<T+1e6],default=0)
    if len(out)<=14 or cls[big]<=6: print(f"{(T-t0)/1e9:8.4f}s {w} | last 1.8 ms: srv wr {n('w')} wrPend {n('X')} rd {n('r')} rdEmpty {n('x')} park {n('k')} yield {n('y')} sent {n('S')} acksIn {n('C')} | cli rd {n('i')} rdEmpty {n('I')} wr {n('o')} frames {n('F')} ackOut {n('Q')} | silence srv {sS/1e6:.2f} cli {sC/1e6:.2f} ms")
print('where the window sat:',dict(cls)); print('server silences >0.3 ms',len(silS),'max',max([d for _,d in silS],default=0)/1e6,'client',len(silC),'max',max([d for _,d in silC],default=0)/1e6)
# speed and core of the server around the slow gaps, 0.5 ms steps
wd=[];p=None
for i in range(len(R)):
    if k[i]=='(': p=t[i]
    elif k[i]=='w' and p is not None: wd.append((t[i],(t[i]-p)/1e3,u[i])); p=None
W=[x[0] for x in wd]; ds=sorted(x[1] for x in wd); print('write us p50 %.1f p90 %.1f p99 %.1f'%tuple(ds[int(len(ds)*z)] for z in (.5,.9,.99)))
mig=[(wd[i][0],wd[i-1][2],wd[i][2]) for i in range(1,len(wd)) if wd[i][2]!=wd[i-1][2]]; print('server core changes',len(mig),'in',round((t[-1]-t0)/1e9,1),'s')
near=0
for i,s in out:
    T=t[i]; m=[(round((x-T)/1e6,2),a,b) for x,a,b in mig if T-4e6<x<T+2e5]; near+=bool(m)
    row=[]
    for j in range(8,-3,-1):
        a=bisect.bisect_left(W,T-j*5e5); b=bisect.bisect_left(W,T-(j-1)*5e5); z=[x[1] for x in wd[a:b]]
        row.append(f"{len(z)}x{sum(z)/len(z):.0f}" if z else '-')
    ccpu={u[j] for j in range(max(0,i-400),i) if k[j] in 'iIFQ'}
    print(f"{(T-t0)/1e9:8.4f}s queue {s['O']-s['S']:3} writes x us per 0.5 ms (-4 ms..+1): {' '.join(row)} | core moves {m} client core {ccpu}")
print('gap starts with a server core change in the 4 ms before:',near,'of',len(out))
import random
rs=[random.randrange(t0+int(1e9),t[-1]-int(1e9)) for _ in range(2000)]; M=[x[0] for x in mig]
print('same for random moments: %.1f%%'%(100*sum(bisect.bisect_left(M,r)>bisect.bisect_left(M,r-4_000_000) for r in rs)/2000))
