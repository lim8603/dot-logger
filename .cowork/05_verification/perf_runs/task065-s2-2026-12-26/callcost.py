"""callcost.py OUT ROUNDS BIN...: cycles of the calling thread per record at 100,000 records/s on the memory disk, order rotated."""
import fcntl,json,os,statistics as st,subprocess as sp,sys,tempfile,time
lock=open("/tmp/dot-logger-measure.lock","a"); fcntl.flock(lock,fcntl.LOCK_EX|fcntl.LOCK_NB)
bins=sys.argv[3:]; G={}
with open(sys.argv[1],"a") as out:
    for i in range(int(sys.argv[2])):
        k=i%len(bins)
        for b in bins[k:]+bins[:k]:
            with tempfile.TemporaryDirectory(prefix="t065.",dir="/dev/shm") as d:
                os.mkdir(d+"/log"); time.sleep(.2)
                r=json.loads(sp.run([f"/data/build/t064/bin/{b}","pace","100000",d+"/log","dot-logger"],capture_output=True,text=True,check=True,env=os.environ|{"DUR_S":"2"}).stdout)
                out.write(json.dumps(r|{"bin":b})+"\n"); G.setdefault(b,[]).append((r["burst_cycles"]/r["burst_n"],r["burst_p99"]/1e3))
for b,v in G.items(): c=sorted(x for x,_ in v); print(f"{b:14} cycles/call {c[0]:.0f} {st.median(c):.0f} {c[-1]:.0f}  burst p99 us {st.median(p for _,p in v):.1f}")
