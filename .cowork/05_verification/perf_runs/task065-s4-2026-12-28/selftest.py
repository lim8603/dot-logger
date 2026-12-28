"""selftest.py BENCH: `rsbench read` tells whole, cut and damaged files apart (REV-136 RV-593)."""
import json,os,sys,subprocess,tempfile,glob,shutil,struct
B=sys.argv[1]
read=lambda d: json.loads(subprocess.run([B,"read",d],capture_output=True,text=True,check=True).stdout)
with tempfile.TemporaryDirectory(dir="/dev/shm") as d:
    os.mkdir(d+"/log"); subprocess.run([B,"thr","60000",d+"/log","dot-logger"],capture_output=True,check=True)
    fs=sorted(glob.glob(d+"/log/**/*.mcap",recursive=True),key=lambda f:int(os.path.basename(f)[:-5])); b=open(fs[0],"rb").read(); print("whole log",read(d+"/log"))
    F=[];at=8
    while at<len(b)-8: n=struct.unpack_from("<Q",b,at+1)[0]; F.append((b[at],at,9+n)); at+=9+n
    end=next(o+n for op,o,n in F if op==15); de=next(o for op,o,n in F if op==15); ch=[(o,n) for op,o,n in F if op==6]; o,n=ch[len(ch)//2]; big=[c for c in ch if c[1]>5000][-1][0]
    ix=[o for op,o,n in F if op==7][2]; flip=lambda x,i: x[:i]+bytes([x[i]^1])+x[i+1:]
    for name,ext,x in (("closed, whole","mcap",b),("closed, cut after data end","mcap",b[:end]),("closed, cut before data end","mcap",b[:de]),("closed, magic gone","mcap",b[:-8]),("closed, summary byte","mcap",flip(b,end+40)),("open, at a frame","active",b[:de]),("open, inside a chunk","active",b[:big+500]),("open, inside the summary","active",b[:end+100]),("open, all but the name","active",b),("open, inside the magic","active",b[:-3]),("open, summary byte","active",flip(b,end+40)),("open, summary byte, inside the magic","active",flip(b[:-3],end+40)),("open, other bytes for the magic","active",b[:-8]+b"12345678"),("open, more after the magic","active",b+b"x"),("closed, more after the magic","mcap",b+b"x"),("open, index byte before the data end","active",flip(b[:end],ix+20)),("closed, index byte","mcap",flip(b,ix+20)),("open, middle chunk damaged","active",flip(b[:de],o+n//2)),("open, middle chunk damaged and torn","active",flip(b[:big+500],o+n//2))):
        t=d+"/t"; shutil.rmtree(t,ignore_errors=True); os.mkdir(t); open(f"{t}/1.{ext}","wb").write(x); r=read(t); print(f"{name:38}",r)
        assert (bool(r["faults"] or r["unreadable"] or r["wrong"]))==(name not in("closed, whole","open, at a frame","open, inside a chunk","open, inside the summary","open, all but the name","open, inside the magic")),name
print("self-test ok")
