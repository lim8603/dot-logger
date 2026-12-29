"""lat.py OUT: base and S1a in turn on the SSD, 10 pairs each: bursts (pace) and single calls (lat). The order alternates."""
import fcntl,json,os,subprocess as sp,sys,tempfile,time
lock=open("/tmp/dot-logger-measure.lock","a"); fcntl.flock(lock,fcntl.LOCK_EX|fcntl.LOCK_NB)
def busy(): v=[int(x) for x in open("/proc/stat").readline().split()[1:9]]; return (sum(v)-v[3]-v[4])/100
out=open(sys.argv[1],"a")
for i in range(10):
    for mode,arg,dur in (("pace","100000","2"),("pace","500000","1"),("lat","10","0")):
        for b in (("rsbench","rsbench-s1a2") if i%2==0 else ("rsbench-s1a2","rsbench")):
            with tempfile.TemporaryDirectory(prefix="t065.",dir="/data/db") as d:
                os.mkdir(d+"/log"); os.sync(); time.sleep(.4); b0,t0=busy(),time.monotonic()
                p=sp.run([f"/data/build/t064/bin/{b}",mode,arg,d+"/log","dot-logger"],capture_output=True,text=True,env=os.environ|{"DUR_S":dur},check=True)
                r=json.loads(p.stdout); own=os.times(); r|={"bin":b,"pair":i,"cores_all":round((busy()-b0)/(time.monotonic()-t0),2)}
                out.write(json.dumps(r)+"\n"); out.flush()
