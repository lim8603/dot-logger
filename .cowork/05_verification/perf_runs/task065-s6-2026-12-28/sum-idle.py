import json,statistics as st,sys
R=[json.loads(l) for l in open(sys.argv[1])]
for awake in (False,True):
    for k in ("small","mixed","events","raw64k"):
        for rt in (False,True):
            o=f"awake={awake:d} rt={rt:d} {k:7}"
            for n in ('first','small','raw'):
                g={b:[r[n] for r in R if (r['awake'],r['kind'],r['rt'],r['bin'])==(awake,k,rt,b) and r[n]] for b in ('base','head')}
                if g['base']: o+=f" | {n} "+" -> ".join(f"{st.median(v[0] for v in g[b]):.0f}/{st.median(v[1] for v in g[b]):.0f}/{st.median(v[2] for v in g[b])/1000:.0f}" for b in g)
            print(o)
