import re,statistics as st,sys
D={}
for l in open(sys.argv[1]):
    n,v,w,rest=l.split(None,3); m=re.match(r"(\w+)\s+(\d+) rec\s+([\d.]+) s\s+(\d+) ns/rec(?:\s+reads/rec ([\d.]+))?(?:\s+bytes/rec (\d+))?",rest)
    if m and m[1]!="open": D.setdefault((n,w,m[1]),{}).setdefault(v,[]).append((int(m[4]),m[5],m[6]))
    m=re.search(r"p99 ([\d.]+) p99.9",rest)
    if m: D.setdefault((n,w,"p99us"),{}).setdefault(v,[]).append((float(m[1]),None,None))
for k in sorted(D,key=lambda k:(k[2],k[0],k[1])):
    b,p=(D[k][v] for v in("base","proto")); f=lambda v:st.median(x[0] for x in v)
    print(f"{k[2]:8}{k[0]:4} {k[1]}  {f(b):8.6g} -> {f(p):8.6g}  x{f(p)/max(f(b),1e-9):.2f}   ({min(x[0] for x in b)}-{max(x[0] for x in b)} -> {min(x[0] for x in p)}-{max(x[0] for x in p)})  reads {b[0][1]} -> {p[0][1]}  bytes {b[0][2]} -> {p[0][2]}")
