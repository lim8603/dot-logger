"""kills.py BENCH_DIR: as the kill test of s4.py at 500,000/s, 6 at a time for 35 s; keeps every open file that is a fault or torn"""
import concurrent.futures as cf,glob,json,os,shutil,signal,subprocess,sys,tempfile,time
B=sys.argv[1]+"/"; K=B+"../kept"; shutil.rmtree(K,ignore_errors=True); os.mkdir(K); T=time.monotonic()
def one(i):
    if time.monotonic()-T>35: return None
    b=("rsbench-e0","rsbench-s4")[i%2]
    with tempfile.TemporaryDirectory(dir="/dev/shm") as d:
        os.mkdir(d+"/log"); p=subprocess.Popen([B+b,"pace","500000",d+"/log","dot-logger"],stdout=subprocess.DEVNULL,stderr=subprocess.DEVNULL,env=os.environ|{"DUR_S":"10"})
        time.sleep(.5+(i*0.0137)%.4); p.send_signal(signal.SIGKILL); p.wait()
        r=json.loads(subprocess.run([B+"rsbench-s4","read",d+"/log"],capture_output=True,text=True,check=True).stdout)
        if r["faults"] or r["torn_active"]:
            for f in glob.glob(d+"/log/**/*.active",recursive=True): shutil.copy(f,f"{K}/{b[8:]}-{i}-{'fault' if r['faults'] else 'torn'}.active")
        return b[8:],r["faults"],r["torn_active"],r["wrong"]
with cf.ThreadPoolExecutor(6) as x: R=[r for r in x.map(one,range(600)) if r]
for b in("e0","s4"): g=[r for r in R if r[0]==b]; print(b,len(g),"runs, faults",sum(r[1] for r in g),"torn",sum(r[2] for r in g),"wrong",sum(r[3] for r in g))
import struct
for f in sorted(glob.glob(K+"/*"))[:14]:
    b=open(f,"rb").read(); at=8; last=[]
    while at+9<=len(b):
        n=struct.unpack_from("<Q",b,at+1)[0]
        if at+9+n>len(b): break
        last=last[-2:]+[(hex(b[at]),at,9+n)]; at+=9+n
    print(os.path.basename(f),"size",len(b),hex(len(b)),"last",last,"tail",len(b)-at,b[at:at+44].hex(" ",1))
