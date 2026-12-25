# sum.py <run.json[.gz]> <steps.txt>: rotation step times and which refusals overlap a deletion.
import gzip,json,re,sys
d=json.load((gzip.open if sys.argv[1].endswith('.gz') else open)(sys.argv[1],'rt')); c=d['conditions']; rate=c['rate_per_s']; t0=d['clients'][0]['first_rx_unix_ns']/1e6
rot=[]; close=[]
for l in open(sys.argv[2]):
    m=re.match(r'ROT (\d+) total_us=(\d+) (.*)',l)
    if m: rot.append((int(m[1]),int(m[2])/1e3,{k:int(v)/1e3 for k,v in re.findall(r'\("(\w+)", (\d+)\)',m[3])}))
    m=re.match(r'CLOSE (\d+) us=(\d+)',l)
    if m: close.append((int(m[1]),int(m[2])/1e3))
rng=lambda v:f'{min(v):.2f}~{max(v):.2f}' if v else '-'
D=[r for r in rot if 'unlink' in r[2]]; N=[r for r in rot if 'unlink' not in r[2]]
print(f"rotations: with deletion {len(D)}, without {len(N)}")
for name,g in (('with',D),('without',N)):
    print(f"  {name}: total ms {rng([r[1] for r in g])}", {k:rng([r[2][k] for r in g if k in r[2]]) for k in ('unlink','dirsync_after_unlink','fsync_file')})
print(f"closes on the thread: {len(close)}, ms {rng([c[1] for c in close])}")
holes=[(a,b) for s in d['clients'][0]['seq'] for a,b in s['hole_ranges']]; total=sum(s['holes'] for s in d['clients'][0]['seq'])
near=0
for a,b in holes:
    ta,tb=t0+a/rate*1e3,t0+b/rate*1e3
    hit=any(e-ms-20<=tb and ta<=e+60 for e,ms,_ in D); near+=(b-a+1)*hit
    print(f"  hole {a}..{b} at {(ta-t0)/1e3:.2f}s overlaps a deletion: {hit}")
print(f"missing {total}, of them at a deletion {near}; lossless={d['lossless']} input={json.dumps(d['input'])} rt={json.dumps(d['rt'])}")
