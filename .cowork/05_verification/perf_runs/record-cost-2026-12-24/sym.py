# sym.py <prof> <thread> [bin]: self time by innermost dot-logger/mcap frame + leaf, inline expanded
import sys,subprocess,collections,re
prof,thr,binp=sys.argv[1],sys.argv[2],sys.argv[3]; depth=int(sys.argv[4]) if len(sys.argv)>4 else 40
maps=[];S=[]
for l in open(prof):
    p=l.split()
    if p[0]=='M':
        a,b=[int(x,16) for x in p[1].split('-')]; maps.append((a,b,int(p[3],16),p[6]))
    elif p[1]==thr[:15]: S.append([int(x,16) for x in p[2:]])
base=min(a-o for a,b,o,f in maps if f.endswith(binp.split('/')[-1]))
def where(pc):
    for a,b,o,f in maps:
        if a<=pc<b: return f,pc-min(x-y for x,_,y,g in maps if g==f)
    return None,pc
need=collections.defaultdict(set)
for s in S:
    for i,pc in enumerate(s):
        f,o=where(pc if i==0 else pc-1)
        if f: need[f].add(o)
tab={}
for f,os_ in need.items():
    os_=sorted(os_); 
    try: out=subprocess.run(['addr2line','-a','-i','-f','-C','-e',f],input='\n'.join(hex(x) for x in os_),capture_output=True,text=True).stdout.split('\n')
    except Exception: continue
    cur=None;i=0
    while i<len(out):
        if out[i].startswith('0x'): cur=(f,int(out[i],16)); tab[cur]=[]; i+=1; continue
        if i+1<len(out) and cur: tab[cur].append((out[i],out[i+1].split(' ')[0]))
        i+=2
def frames(s):
    r=[]
    for i,pc in enumerate(s):
        if i==1: continue
        f,o=where(pc if i==0 else pc-1)
        if not f: continue
        t=tab.get((f,o)) or []
        if not t or t[0][0]=='??': r.append((f.split('/')[-1],'')) 
        else: r+=t
    return r
short=lambda n: re.sub(r'<[^<>]*>','',re.sub(r'<[^<>]*>','',re.sub(r'<[^<>]*>','',n)))[-70:]
own=collections.Counter();leaf=collections.Counter();incl=collections.Counter()
for s in S:
    fr=frames(s); L=short(fr[0][0]) if fr else '?'
    mine=[(short(n),re.sub(r'.*/(dot-logger|mcap-0.26.0)/src/','',w)) for n,w in fr if (('/cost1/' in w or '/src/dot-logger/' in w) or 'github' in w or '/src/dot-logger/' in w)]
    o=mine[0] if mine else ('(none)','')
    own[(o[1],o[0],L)]+=1; leaf[L]+=1
    for x in {m[0] for m in mine}: incl[x]+=1
n=len(S); print(n,'samples')
print('== inclusive'); [print(f'{c/n*100:5.1f}% {k}') for k,c in incl.most_common(depth)]
print('== own line -> leaf'); [print(f'{c/n*100:5.1f}% {k[0]:44} {k[1]:46} <- {k[2]}') for k,c in own.most_common(depth+15)]
