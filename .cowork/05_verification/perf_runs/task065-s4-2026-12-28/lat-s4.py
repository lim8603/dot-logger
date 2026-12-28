"""lat-s4.py OUT ROUNDS: one call each 11 us, before TASK-065 (e0), S4, and the same loop without a logger (idle, task065-s2 idle.c); order rotates."""
import fcntl,json,os,subprocess as sp,sys,tempfile,time
lock=open("/tmp/dot-logger-measure.lock","a"); fcntl.flock(lock,fcntl.LOCK_EX|fcntl.LOCK_NB)
bins=["rsbench-e0","rsbench-s4","idle"]
with open(sys.argv[1],"a") as out:
    for i in range(int(sys.argv[2])):
        for b in bins[i%3:]+bins[:i%3]:
            with tempfile.TemporaryDirectory(prefix="t065.",dir="/dev/shm") as d:
                os.mkdir(d+"/log"); time.sleep(.1)
                r=json.loads(sp.run([f"/data/build/t065/s4/bin/{b}","lat","11",d+"/log","dot-logger"],capture_output=True,text=True,check=True).stdout)
                out.write(json.dumps(r|{"bin":b,"round":i})+"\n"); out.flush()
