import array,glob,json,sys,bisect,collections
R=[]
for f in glob.glob('/dev/shm/trace-*.bin'):
    a=array.array('Q'); a.frombytes(open(f,'rb').read())
    R+= [(a[i],a[i+1]) for i in range(0,len(a),2) if a[i]>1]
R.sort(); t=[r[0] for r in R]; k=[chr(r[1]>>56) for r in R]; v=[r[1]&((1<<56)-1) for r in R]
print(dict(collections.Counter(k)))
d=json.load(open('/tmp/tr.json')); print('gap',d['clients'][0]['gap_events'],d['clients'][0]['gap_records'])
t0=t[0]; G=[i for i,x in enumerate(k) if x=='G']; starts=[g for j,g in enumerate(G) if j==0 or t[g]-t[G[j-1]]>2_000_000]
print('gap starts (s):',[round((t[g]-t0)/1e9,3) for g in starts][:40])
wd=[]; o=None
for i,x in enumerate(k):
    if x=='(': o=t[i]
    elif x=='w' and o: wd.append((t[i],t[i]-o)); o=None
wt=[w[0] for w in wd]
def show(g,before=5.0,step=0.5):
    print(f'--- gap at {(t[g]-t0)/1e9:.3f}s, bins of {step} ms'); T=t[g]
    for i in range(int(before/step),-5,-1):
        lo=T-int(i*step*1e6); i0=bisect.bisect_left(t,lo); i1=bisect.bisect_left(t,lo+int(step*1e6)); kk=k[i0:i1]
        c=lambda x:kk.count(x); s=lambda x:sum(v[j] for j in range(i0,i1) if k[j]==x)
        print(f"{-i*step:6.2f} offer{c('O'):4} gap{c('G'):3} sent{c('S'):4} frame{c('F'):4} | ackQ{c('Q'):2}({s('Q'):3}) start{c('T'):2} srv{c('C'):2} ackd({s('A'):3}) done{c('D'):2} reap{c('R'):2} pend{c('P'):2} || srv: rd{c('r'):3}/{s('r'):5}B rdPend{c('x'):3} wr{c('w'):3}/{s('w')//1024:4}K wrPend{c('X'):2} | cli: rd{c('i'):3}/{s('i')//1024:4}K rdPend{c('I'):3} wr{c('o'):2}/{s('o'):5}B wrPend{c('Z'):2} | srv write call mean {(lambda q: sum(q)/len(q)/1e3 if q else 0)([w[1] for w in wd[bisect.bisect_left(wt,lo):bisect.bisect_left(wt,lo+int(step*1e6))]]):5.1f}us park{c('k'):3}")
M=float(sys.argv[2])*1e9 if len(sys.argv)>2 else 1e9
for g in [g for g in starts if t[g]-t0>M][:int(sys.argv[1])]: show(g)
