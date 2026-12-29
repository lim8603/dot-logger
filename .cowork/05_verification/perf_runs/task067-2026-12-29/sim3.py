"""sim2.py TRACE...: the file-order policy with a window size that follows the use, and a retreat when nothing is used."""
import random, sys
from concurrent.futures import ProcessPoolExecutor
from sim import K, load, current
def adaptive(R,total=512*K,big=64*K,small=16*K,look=16,bad=4,grow=128,limit=1024,part=8):
    F={}
    for s,o,l,_ in R: F.setdefault(s,[]).append((o,l))
    for v in F.values(): v.sort()
    pos={(s,o):i for s,v in F.items() for i,(o,_) in enumerate(v)}; key={(r[0],r[1]):i for i,r in enumerate(R)}
    size=big; W=[None]*(total//size); used=[0]*len(W); reads=bytes_=single=changes=0; seen=wasted=clean=0; rest=0; pause=16
    for at,(s,o,l,_) in enumerate(R):
        for i,w in enumerate(W):
            if w and w[0]==s and w[1]<=o and o+l<=w[2]: w[4]+=1; used[i]=at+1; break
        else:
            if rest: rest-=1; reads+=1; bytes_+=l; single+=1; continue
            v=F[s]; j=pos[s,o]; hi=o+l; c=1; p=l
            for a,b in v[j+1:]:
                if a+b-o>size: break
                if key[s,a]>at: hi=a+b; c+=1; p+=b
            reads+=1
            if not(c>1 and hi-o-p<=(c-1)*8*K): bytes_+=l; single+=1; continue
            i=min(range(len(W)),key=used.__getitem__); w=W[i]
            if w:
                seen+=1; waste=(w[4]*2<w[3]) if size>small else (w[4]*part<w[3] or w[4]<2<w[3]); wasted+=waste; clean=0 if waste else clean+1
                if wasted>=bad:
                    if size>small: size//=2; changes+=1; W=[None]*(total//size); used=[0]*len(W); i=0
                    else: rest=pause; pause=min(pause*2,limit)
                    seen=wasted=clean=0
                    if rest: bytes_+=l; single+=1; continue
                elif seen>=look: seen=wasted=0
                if clean>=grow:
                    pause=16; clean=0
                    if size<big: size*=2; changes+=1; W=[None]*(total//size); used=[0]*len(W); i=0
            W[i]=[s,o,hi,c,1]; used[i]=at+1; bytes_+=hi-o
    return reads,bytes_,single,changes,size
P={"current":lambda R:current(R)+(0,0),"small 16K, 1/8":adaptive,"small 16K, 1/4":lambda R:adaptive(R,part=4),"small 8K, 1/8":lambda R:adaptive(R,small=8*K),"small 8K, 1/4":lambda R:adaptive(R,small=8*K,part=4),"small 16K, 1/8, no growth":lambda R:adaptive(R,grow=1<<60)}
def job(a):
    n,k=a; R=load("n8" if n in("shuffled","backward") else n)
    if n=="shuffled": random.Random(1).shuffle(R)
    if n=="backward": R=R[::-1]
    r=P[k](R); return n,k,r[0]/len(R)*1000,r[1]/len(R),r[2]/len(R)*1000,r[3],r[4]//K
if __name__=="__main__":
    T=sys.argv[1:]
    with ProcessPoolExecutor(12) as e: res={(n,k):v for n,k,*v in e.map(job,[(n,k) for n in T for k in P])}
    for n in T:
        for k in P: print(f"{n:9}{k:26} reads/1000 {res[n,k][0]:6.0f} bytes/rec {res[n,k][1]:6.0f} alone/1000 {res[n,k][2]:5.0f} changes {res[n,k][3]} last size {res[n,k][4]}K")
