import pathlib
def edit(path, pairs):
    p=pathlib.Path(path); s=p.read_text()
    for o,n in pairs:
        assert o in s,(path,o); s=s.replace(o,n,1)
    p.write_text(s)
p=pathlib.Path('crates/dot-logger/src/profiling.rs'); s=p.read_text(); i=s.index("#[cfg(all(test, feature = \"profiling\"))]")
p.write_text(s[:i]+'''/// TEMP trace.
#[doc(hidden)]
#[cfg(feature = "profiling")]
#[allow(missing_docs, clippy::all)]
pub mod trace {
    use std::sync::{OnceLock, atomic::{AtomicU64, AtomicUsize, Ordering::Relaxed}};
    struct T { at: AtomicUsize, b: Box<[(AtomicU64, AtomicU64)]>, base: (std::time::Instant, u64) }
    static T0: OnceLock<T> = OnceLock::new();
    fn t() -> &'static T {
        T0.get_or_init(|| {
            std::thread::spawn(|| {
                std::thread::sleep(std::time::Duration::from_secs(11));
                let t = t();
                let n = t.at.swap(usize::MAX / 2, Relaxed).min(t.b.len());
                let mut out = Vec::with_capacity(n * 16);
                for e in &t.b[..n] { out.extend(e.0.load(Relaxed).to_le_bytes()); out.extend(e.1.load(Relaxed).to_le_bytes()); }
                let _ = std::fs::write(format!("/dev/shm/trace-{}.bin", std::process::id()), out);
            });
            let b: Box<[_]> = (0..12_000_000).map(|_| (AtomicU64::new(1), AtomicU64::new(1))).collect();
            let unix = std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).unwrap().as_nanos() as u64;
            T { at: AtomicUsize::new(0), b, base: (std::time::Instant::now(), unix) }
        })
    }
    pub fn ev(kind: u8, v: u64) {
        let t = t();
        let i = t.at.fetch_add(1, Relaxed);
        if let Some(e) = t.b.get(i) {
            e.0.store(t.base.1 + t.base.0.elapsed().as_nanos() as u64, Relaxed);
            e.1.store(((kind as u64) << 56) | v, Relaxed);
        }
    }
}
'''+s[i:])
ev=lambda k,v:f"crate::profiling::trace::ev(b'{k}', {v});"
edit('crates/dot-logger/src/adapters/remote/hub.rs',[
("                    t.sent_ns = profiling::now_ns();\n","                    t.sent_ns = profiling::now_ns();\n"+ev('S','t.chunk.transfer')+"\n"),
("        s.waker = Some(waker.clone());\n        if s.marker","        "+ev('P','s.records.len() as u64')+"\n        s.waker = Some(waker.clone());\n        if s.marker"),
("        if overflow {\n            match sub.filter.overflow {","        crate::profiling::trace::ev(if overflow { b'G' } else { b'O' }, transfer);\n        if overflow {\n            match sub.filter.overflow {"),
("        for ack in acks {\n","        "+ev('A','acks.len() as u64')+"\n        for ack in acks {\n"),
])
edit('crates/dot-logger/src/adapters/remote/server.rs',[
(".event_interval(1)\n",".event_interval(1).on_thread_park(|| crate::profiling::trace::ev(b'k', 0)).on_thread_unpark(|| crate::profiling::trace::ev(b'u', 0))\n"),
("        if self.burst >= BURST_FRAMES && !self.finished {\n","        if self.burst >= BURST_FRAMES && !self.finished {\n        crate::profiling::trace::ev(b'y', 0);\n"),
("Some(\"Ack\") => Ok(grpc!()","Some(\"Ack\") if { crate::profiling::trace::ev(b'C', 0); true } => Ok(grpc!()"),
("        Pin::new(&mut self.stream).poll_read(cx, buf)\n","""        let n = buf.filled().len();
        let r = Pin::new(&mut self.stream).poll_read(cx, buf);
        crate::profiling::trace::ev(if r.is_pending() { b'x' } else { b'r' }, (buf.filled().len() - n) as u64);
        r
"""),
("        Pin::new(&mut self.stream).poll_write_vectored(cx, bufs)\n","""        crate::profiling::trace::ev(b'(', 0);
        let r = Pin::new(&mut self.stream).poll_write_vectored(cx, bufs);
        crate::profiling::trace::ev(if r.is_pending() { b'X' } else { b'w' }, if let Poll::Ready(Ok(n)) = &r { *n as u64 } else { 0 });
        r
"""),
])
ev=lambda k,v:f"dot_logger::profiling::trace::ev(b'{k}', {v});"
edit('crates/dot-logger-client/src/transport.rs',[
("                            self.prof.frame_ns = dot_logger::profiling::now_ns();\n","                            self.prof.frame_ns = dot_logger::profiling::now_ns();\n"+ev('F','0')+"\n"),
("        let rpc = tokio::spawn(task);\n","        "+ev('Q','records')+"\n        let rpc = tokio::spawn(task);\n"),
("            let result = task.await;\n            task_done","            "+ev('T','0')+"\n            let result = task.await;\n            "+ev('D','0')+"\n            task_done"),
("        let result = Pin::new(&mut self.stream).poll_read(cx, buf);\n","        let result = Pin::new(&mut self.stream).poll_read(cx, buf);\n        dot_logger::profiling::trace::ev(if result.is_pending() { b'I' } else { b'i' }, (buf.filled().len() - before) as u64);\n"),
("        let result = Pin::new(&mut self.stream).poll_write(cx, buf);\n","        let result = Pin::new(&mut self.stream).poll_write(cx, buf);\n        dot_logger::profiling::trace::ev(if result.is_pending() { b'Z' } else { b'o' }, if let Poll::Ready(Ok(n)) = &result { *n as u64 } else { 0 });\n"),
])
