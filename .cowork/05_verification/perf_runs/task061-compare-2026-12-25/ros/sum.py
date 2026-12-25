import json, statistics as st
R=[json.loads(l) for l in open('/data/build/logcmp/out/ros.jsonl')]
for n in dict.fromkeys(r['logger'] for r in R):
    t=[r for r in R if r['logger']==n and r['mode']=='thr']; e=[(r.get('found') or r['records'])/r['file_s']/1e4 for r in t]
    if t: print(f"{n:26} 만/s {st.mean(e):.0f} ({min(e):.0f}-{max(e):.0f}) missing {[r['records']-r['found'] for r in t if 'found' in r]}")
    for p in (10,1000):
        l=[r for r in R if r['logger']==n and r['mode']=='lat' and r['period_us']==p]
        if l: print('    ',p,'us',{k:sorted(r[k] for r in l) for k in ('p50','p99','p999','max')})
