# Plain O_DIRECT 64 KiB writes at 100 MB/s to one file, no dot-logger: write latency behind a saturating run, or quiet.
import os, mmap, time, subprocess, sys, tempfile, fcntl
lock=open('/tmp/dot-logger-measure.lock','a'); fcntl.flock(lock, fcntl.LOCK_EX|fcntl.LOCK_NB)
P='/data/build/b3/p070/target/release/p070'; buf=mmap.mmap(-1,65536); buf.write(b'x'*65536)
for mode in ['quiet','quiet']+['after']*6:
    if mode=='after': subprocess.run([P,'/data/db','full','on','100','65536','2'],stdout=subprocess.DEVNULL,check=True)
    os.sync(); time.sleep(0.3)
    d=tempfile.mkdtemp(dir='/data/db',prefix='p070-direct-'); f=d+'/f'
    try:
        fd=os.open(f,os.O_CREAT|os.O_WRONLY|os.O_DIRECT); lat=[]; start=time.monotonic(); late=0
        for i in range(1525*4):
            due=start+i/1525; now=time.monotonic()
            if now<due: time.sleep(due-now)
            t=time.monotonic(); os.write(fd,buf); e=time.monotonic(); lat.append(e-t); late=max(late,e-due)
        os.close(fd)
    finally:
        os.path.exists(f) and os.unlink(f); os.rmdir(d)
    lat.sort(); print(f"{mode} mean={sum(lat)/len(lat)*1e3:.2f}ms p99={lat[int(len(lat)*.99)]*1e3:.2f}ms max={lat[-1]*1e3:.1f}ms furthest_behind={late*1e3:.0f}ms",flush=True)
