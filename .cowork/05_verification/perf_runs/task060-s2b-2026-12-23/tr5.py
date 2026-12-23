# tr5.py <run.json>: which thread was silent when the pipeline stopped for over 1.2 ms after the first second
import array,glob,json,sys,bisect,collections
R=[]
for f in glob.glob('/dev/shm/trace-*.bin'):
    a=array.array('Q'); a.frombytes(open(f,'rb').read()); R+=[(a[i],a[i+1]) for i in range(0,len(a),2) if a[i]>1]
R.sort(); t0=R[0][0]; who={'H':'host','j':'host','n':'net','m':'net','O':'net','G':'net'}
for c in '(wXrxkuySPCA': who[c]='srv'
who['P']='srv'
last={}; S=collections.defaultdict(list); gaps=[]; lg=0; hs=[]
for x,y in R:
    c=chr(y>>56); w=who.get(c,'cli'); v=y&((1<<48)-1); cpu=(y>>48)&255
    if w in last and x-last[w][0]>6e5 and x-t0>1.3e9: S[w].append((last[w][0],x,last[w][1],c,last[w][2],cpu,v))
    if c=='G':
        if x-lg>2e6: gaps.append(x)
        lg=x
    if c=='H' and v: hs.append((x,v))
    last[w]=(x,c,cpu)
d=json.load(open(sys.argv[1])); print('late gaps',[round((g-t0)/1e9,4) for g in gaps if g-t0>1.3e9],'| silences >0.6 ms after start:',{w:len(l) for w,l in S.items()},'| writer late max ms',d['rt']['by_class'][0]['late_max_ms'])
ev=sorted(((b-a,a,b) for a,b,*_ in S['srv'] if b-a>1.0e6),reverse=True)[:6]
for dd,a,b in ev:
    o={w:[(f"{(p-a)/1e6:+.2f}..{(q-a)/1e6:+.2f}",f"{c0}>{c1}",f"cpu {u0}>{u1}",f"v{v}") for p,q,c0,c1,u0,u1,v in S[w] if p<b and q>a-3e6] for w in ('host','net','srv')}
    print(f"  srv silent {dd/1e6:.2f} ms at {(a-t0)/1e9:.4f}s gap-after {any(b-1e6<g<b+6e6 for g in gaps)}",o,'host batches after',[v for x,v in hs if b-3e5<x<b+1.5e6][:8])
for w in ('host','net'):
    z=sorted(((b-a)/1e6,round((a-t0)/1e9,3),c0+'>'+c1,f'{u0}>{u1}',v) for a,b,c0,c1,u0,u1,v in S[w]); print('   longest',w,z[-3:])
