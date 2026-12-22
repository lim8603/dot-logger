import array,glob,json,sys,bisect
R=[]
for f in glob.glob('/dev/shm/trace-*.bin'):
    a=array.array('Q'); a.frombytes(open(f,'rb').read()); R+=[(a[i],a[i+1]) for i in range(0,len(a),2) if a[i]>1]
R.sort(); t=[r[0] for r in R]; k=[chr(r[1]>>56) for r in R]; v=[r[1]&((1<<56)-1) for r in R]; t0=t[0]
G=[i for i,x in enumerate(k) if x=='G']; st=[g for j,g in enumerate(G) if j==0 or t[g]-t[G[j-1]]>2_000_000]
print('gap',json.load(open('/tmp/tr.json'))['clients'][0]['gap_records'],[round((t[g]-t0)/1e9,3) for g in st])
# longest silences of each side
for name,ks in (('server thread',set('(wXrxkuySPCA')),('client io',set('iIoZFQTD'))):
    p=None; best=[]
    for i,x in enumerate(k):
        if x in ks:
            if p is not None: best.append((t[i]-t[p],p,i))
            p=i
    best.sort(reverse=True); print(name,'longest silences ms:',[(round(d/1e6,2),k[a]+'>'+k[b],round((t[b]-t0)/1e9,3)) for d,a,b in best[:8]])
late=[g for g in st if t[g]-t0>1e9]
for g in late[:2]:
    print('--- gap at',round((t[g]-t0)/1e9,4)); T=t[g]
    for i in range(16,-4,-1):
        lo=T-int(i*5e5); a=bisect.bisect_left(t,lo); b=bisect.bisect_left(t,lo+500000); kk=k[a:b]
        s=lambda x:sum(v[j] for j in range(a,b) if k[j]==x)
        print(f"{-i*.5:5.1f} "+' '.join(f"{n}{kk.count(c):4}" for n,c in (('offer','O'),('gap','G'),('sent','S'),('frame','F'),('ackQ','Q'),('srvAck','C'),('yield','y'),('pend','P'),('wr','w'),('wrPend','X'),('rd','r'),('rdPend','x'),('park','k'),('cliRd','i'),('cliRdPend','I'),('cliWr','o')))+f" wrKB {s('w')//1024} cliKB {s('i')//1024}")
