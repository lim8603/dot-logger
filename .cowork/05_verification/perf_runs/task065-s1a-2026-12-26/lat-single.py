"""lat-single.py OUT PAIRS free|pinned PERIOD_US: single calls on the memory disk, base and S1a in turn, with how often the caller lost its CPU; pinned: caller on CPU 2, the logger on other cores."""
import fcntl,glob,json,os,subprocess as sp,sys,tempfile,time
lock=open("/tmp/dot-logger-measure.lock","a"); fcntl.flock(lock,fcntl.LOCK_EX|fcntl.LOCK_NB)
out=open(sys.argv[1],"a"); pin=sys.argv[3]=="pinned"
sib=set(); [sib.update(range(int(p.split("-")[0]),int(p.split("-")[-1])+1)) for p in open("/sys/devices/system/cpu/cpu2/topology/thread_siblings_list").read().strip().split(",")]
rest=set(range(os.cpu_count()))-sib
for i in range(int(sys.argv[2])):
    for b in (("rsbench","rsbench-s1a2") if i%2 else ("rsbench-s1a2","rsbench")):
        with tempfile.TemporaryDirectory(prefix="t065.",dir="/dev/shm") as d:
            os.mkdir(d+"/log"); time.sleep(.2)
            p=sp.Popen([f"/data/build/t064/bin/{b}","lat",sys.argv[4],d+"/log","dot-logger"],stdout=sp.PIPE,text=True)
            time.sleep(.03)
            if pin:
                for t in map(int,os.listdir(f"/proc/{p.pid}/task")): os.sched_setaffinity(t,{2} if t==p.pid else rest)
            def look():
                s={}
                for t in glob.glob(f"/proc/{p.pid}/task/*"):
                    try: x=open(t+"/status").read(); s[x.split()[1]+t[-3:]]=(int(open(t+"/stat").read().rsplit(")",1)[1].split()[36]),int(x.split("nonvoluntary_ctxt_switches:")[1].split()[0]))
                    except OSError: pass
                return s
            time.sleep(.1); a=look(); same=n=0
            for _ in range(80):
                time.sleep(.02); z=look(); m=[v[0] for k,v in z.items() if k.startswith("rsbench")]
                n+=1; same+=any(v[0] in m for k,v in z.items() if not k.startswith("rsbench"))
            lost=sum(v[1]-a[k][1] for k,v in z.items() if k.startswith("rsbench") and k in a)
            r=json.loads(p.communicate()[0]); out.write(json.dumps(r|{"bin":b,"pinned":pin,"lost_cpu":lost,"same_cpu":round(same/n,2)})+"\n"); out.flush()
