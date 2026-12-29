"""sim.py TRACE...: reads and bytes per record of read-window policies over the time order of a file set."""
import bisect, random, sys
from concurrent.futures import ProcessPoolExecutor
K=1024; N=80000
def load(n):
    R=[tuple(map(int,l.split())) for l in open(f"/data/build/t067/{n}.txt")]
    if n=="shuffled": pass
    return R[:N]
def current(R,size=64*K,nw=8,LA=256,fix=False):
    W=[None]*nw; used=[0]*nw; ahead=LA; reads=bytes_=0; single=0
    for at,(s,o,l,_) in enumerate(R):
        for i,w in enumerate(W):
            if w and w[0]==s and w[1]<=o and o+l<=w[2]: w[4]+=1; used[i]=at+1; break
        else:
            lo,hi,c,p=o,o+l,1,l
            for r in R[at+1:at+1+ahead]:
                if r[0]!=s: continue
                a,b=min(lo,r[1]),max(hi,r[1]+r[2])
                if b-a<=size: lo,hi,c,p=a,b,c+1,p+r[2]
            reads+=1
            if c>1 and hi-lo-p<=(c-1)*8*K:
                i=min(range(nw),key=used.__getitem__); w=W[i]
                if w and w[4]*2<w[3]: ahead=max(ahead//2,2)
                else: ahead=min(ahead*2,LA)
                W[i]=[s,lo,hi,c,1]; used[i]=at+1; bytes_+=hi-lo
            else:
                bytes_+=l; single+=1
    return reads,bytes_,single
def forward(R,total=512*K,size=64*K,feedback=True):
    """On a miss read the records that follow in the file, of this query, up to `size`; LRU; halve on waste, double on use."""
    nw=total//size; F={}
    for s,o,l,_ in R: F.setdefault(s,[]).append((o,l))
    for v in F.values(): v.sort()
    pos={(s,o):i for s,v in F.items() for i,(o,_) in enumerate(v)}; key={(r[0],r[1]):i for i,r in enumerate(R)}
    W=[None]*nw; used=[0]*nw; reads=bytes_=single=0; cur=size
    for at,(s,o,l,_) in enumerate(R):
        for i,w in enumerate(W):
            if w and w[0]==s and w[1]<=o and o+l<=w[2]: w[4]+=1; used[i]=at+1; break
        else:
            v=F[s]; j=pos[s,o]; hi=o+l; c=1; p=l
            for a,b in v[j+1:]:
                if a+b-o>cur: break
                if key[s,a]>at: hi=a+b; c+=1; p+=b
            reads+=1
            if c>1 and hi-o-p<=(c-1)*8*K:
                i=min(range(nw),key=used.__getitem__); w=W[i]
                if feedback and w: cur=max(cur//2,4*K) if w[4]*2<w[3] else min(cur*2,size)
                W[i]=[s,o,hi,c,1]; used[i]=at+1; bytes_+=hi-o
            else:
                bytes_+=l; single+=1
                if feedback: cur=min(cur*2,size)
    return reads,bytes_,single
P={"current 8x64K":current,"forward 8x64K":forward,"forward 16x32K":lambda R:forward(R,size=32*K),"forward 32x16K":lambda R:forward(R,size=16*K),"forward 64x8K":lambda R:forward(R,size=8*K),"forward 16x64K":lambda R:forward(R,total=1024*K)}
def job(a):
    n,k=a; R=load("n8" if n=="shuffled" else n)
    if n=="shuffled": random.Random(1).shuffle(R)
    r=P[k](R); return n,k,r[0]/len(R),r[1]/len(R),r[2]/len(R)
if __name__=="__main__":
    T=sys.argv[1:]; J=[(n,k) for n in T for k in P]
    with ProcessPoolExecutor(12) as e: res={(n,k):v for n,k,*v in e.map(job,J)}
    print("reads per 1000 records / bytes per record / read alone per 1000"); print(" "*15+"".join(f"{n:>19}" for n in T))
    for k in P: print(f"{k:15}"+"".join(f"{res[n,k][0]*1000:7.0f}/{res[n,k][1]:5.0f}/{res[n,k][2]*1000:4.0f}".rjust(19) for n in T))
