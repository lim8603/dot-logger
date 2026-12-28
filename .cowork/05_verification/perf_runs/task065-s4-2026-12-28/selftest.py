"""selftest.py BENCH: `rsbench read` tells whole, cut and damaged files apart (REV-136 RV-593)."""
import concurrent.futures as cf,json,os,sys,subprocess,tempfile,glob,shutil,struct
B=sys.argv[1]
read=lambda d: json.loads(subprocess.run([B,"read",d],capture_output=True,text=True,check=True).stdout)
with tempfile.TemporaryDirectory(dir="/dev/shm") as d:
    os.mkdir(d+"/log"); subprocess.run([B,"thr","60000",d+"/log","dot-logger"],capture_output=True,check=True)
    fs=sorted(glob.glob(d+"/log/**/*.mcap",recursive=True),key=lambda f:int(os.path.basename(f)[:-5])); b=open(fs[0],"rb").read(); print("whole log",read(d+"/log"))
    F=[];at=8
    while at<len(b)-8: n=struct.unpack_from("<Q",b,at+1)[0]; F.append((b[at],at,9+n)); at+=9+n
    end=next(o+n for op,o,n in F if op==15); de=next(o for op,o,n in F if op==15); ch=[(o,n) for op,o,n in F if op==6]; o,n=ch[len(ch)//2]; big=[c for c in ch if c[1]>5000][-1][0]
    foot=next(o for op,o,n in F if op==2); ix=[o for op,o,n in F if op==7][2]; flip=lambda x,i: x[:i]+bytes([x[i]^1])+x[i+1:]
    for name,ext,x in (("closed, whole","mcap",b),("closed, cut after data end","mcap",b[:end]),("closed, cut before data end","mcap",b[:de]),("closed, magic gone","mcap",b[:-8]),("closed, summary byte","mcap",flip(b,end+40)),("open, at a frame","active",b[:de]),("open, inside a chunk","active",b[:big+500]),("open, inside the summary","active",b[:end+100]),("open, all but the name","active",b),("open, inside the magic","active",b[:-3]),("open, summary byte","active",flip(b,end+40)),("open, summary byte, inside the magic","active",flip(b[:-3],end+40)),("open, other bytes for the magic","active",b[:-8]+b"12345678"),("open, more after the magic","active",b+b"x"),("closed, more after the magic","mcap",b+b"x"),("open, index byte before the data end","active",flip(b[:end],ix+20)),("closed, index byte","mcap",flip(b,ix+20)),("open, footer gone, magic left","active",b[:foot]+b[-8:]),("open, footer gone, half the magic","active",b[:foot]+b[-8:-4]),("open, at the footer","active",b[:foot]),("open, inside the footer","active",b[:foot+15]),("open, unknown frame at the end","active",b[:end]+b"\x7f"),("open, frame of the data in the summary","active",b[:end]+b"\x06"),("open, length of a middle chunk","active",flip(b[:de],o+3)),("open, high length byte of a middle chunk","active",flip(b[:de],o+6)),("open, length of an index","active",flip(b[:de],ix+4)),("open, length of the last chunk, torn","active",flip(b[:big+500],big+3)),("open, one byte of a frame","active",b[:big+1]),("open, inside a length","active",b[:big+5]),("open, inside a chunk head","active",b[:big+20]),("open, middle chunk damaged","active",flip(b[:de],o+n//2)),("open, middle chunk damaged and torn","active",flip(b[:big+500],o+n//2))):
        t=d+"/t"; shutil.rmtree(t,ignore_errors=True); os.mkdir(t); open(f"{t}/1.{ext}","wb").write(x); r=read(t); print(f"{name:38}",r)
        assert (bool(r["faults"] or r["unreadable"] or r["wrong"]))==(name not in("closed, whole","open, at a frame","open, inside a chunk","open, inside the summary","open, all but the name","open, inside the magic","open, at the footer","open, inside the footer","open, one byte of a frame","open, inside a length","open, inside a chunk head")),name
    # every kind of place a process can stop at: no beginning of a whole file is a fault
    cuts=sorted({x for op,o,n in F for x in (o,o+1,o+8,o+9,o+20,o+33,o+n-1)}|set(range(end,len(b)+1))); cuts=[c for c in cuts if F[7][1]<=c<=len(b)]; cuts=cuts[::max(1,len(cuts)//400)]+[len(b)]
    def cut(c):
        with tempfile.TemporaryDirectory(dir="/dev/shm") as t: open(t+"/1.active","wb").write(b[:c]); r=read(t); return c if r["faults"] or r["unreadable"] or r["wrong"] else None
    with cf.ThreadPoolExecutor(8) as x: wrong=[c for c in x.map(cut,cuts) if c is not None]
    assert not wrong,("a cut taken for damage",wrong[:9],len(b)); print(len(cuts),"cuts of a whole file, none a fault")
print("self-test ok")
