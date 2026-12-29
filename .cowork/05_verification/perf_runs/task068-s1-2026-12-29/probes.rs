
fn show(label: &str, direct: bool, core: &CaptureCore, report: &FacadeReport) {
    let r = report.core.required;
    eprintln!("{label} {} | records {} complete {} failed {} unknown {} pending {} | losses {:?} | sync_failed {} io_failed {} worker_failed {} success {}",
        if direct { "DIRECT    " } else { "DISPATCHED" }, r.records, r.complete, r.failed, r.unknown, r.pending, output_losses(core), report.core.sync_failed, report.io_failed, report.worker_failed, report.is_success());
}
#[test]
fn probe_1_panic() {
    for direct in [false, true] {
        let temp = Temp::new();
        let (logger, mut writer, blob) = single(direct, &temp, LONG, 64, WriterQuota::small(64, 64));
        let disk = Disk::of(&logger);
        disk.0.hold_writes.store(true, Ordering::Release);
        log(&mut writer, blob, 0, 1, 8);
        until("stall", || disk.0.held.load(Ordering::Acquire));
        log(&mut writer, blob, 1, 31, 8);
        std::thread::sleep(Duration::from_millis(100));
        logger.shared.inject.store(2, Ordering::Release);
        disk.release();
        until("closes", || matches!(writer.try_log(blob, &[0; 8][..]), Err(LogError::Closing)));
        let core = writer.core();
        drop(writer);
        std::thread::sleep(Duration::from_millis(50));
        eprintln!("P1 health failed_records {:?}", logger.health().outputs.iter().map(|o| o.failed_records).collect::<Vec<_>>());
        let report = closed(logger.shutdown(LONG).unwrap());
        show("P1", direct, &core, &report);
    }
}
#[test]
fn probe_2_deadline() {
    for direct in [false, true] {
        let temp = Temp::new();
        let (logger, mut writer, blob) = single(direct, &temp, LONG, 64, WriterQuota::small(64, 64));
        let directory = logger.directories()[0].clone();
        let disk = Disk::of(&logger);
        disk.0.hold_writes.store(true, Ordering::Release);
        log(&mut writer, blob, 0, 40, 8);
        let core = writer.core();
        drop(writer);
        let (_, pending) = incomplete(logger.shutdown(Duration::from_millis(200)).unwrap());
        disk.release();
        let last = closed(pending.wait(BOUND).unwrap());
        show("P2", direct, &core, &last);
        eprintln!("P2 stored {} active files {} losses in the file: unconfirmed {} sync {}", published(&temp).len(), files(&directory, "active"), file_losses(&directory, Cause::Unconfirmed), file_losses(&directory, Cause::Sync));
    }
}
#[test]
fn probe_3_panic_with_loan() {
    for direct in [false, true] {
        let temp = Temp::new();
        let quota = WriterQuota::small(64, 64).with_raw(4, 64);
        let (logger, mut writer, blob) = started(direct, &temp, LONG, continuous(64), quota);
        let disk = Disk::of(&logger);
        disk.0.hold_writes.store(true, Ordering::Release);
        log(&mut writer, blob, 0, 1, 8);
        until("stall", || disk.0.held.load(Ordering::Acquire));
        log(&mut writer, blob, 1, 31, 8);
        std::thread::sleep(Duration::from_millis(100));
        let core = writer.core();
        let loan = writer.producer().try_acquire(64, Importance::Normal).unwrap();
        logger.shared.inject.store(2, Ordering::Release);
        disk.release();
        until("fails", || logger.health().state == HealthState::Failed(Failure::WorkerFailed));
        match logger.shutdown(Duration::from_millis(300)).unwrap() {
            Shutdown::Incomplete { report, pending } => { show("P3 incomplete", direct, &core, &report); drop(loan); drop(writer); show("P3 closed    ", direct, &core, &closed(pending.wait(BOUND).unwrap())); }
            Shutdown::Closed(report) => { show("P3 closed at once", direct, &core, &report); drop(loan); drop(writer); }
            other => panic!("{other:?}"),
        }
    }
}
#[test]
fn probe_4_threads() {
    for (count, asked) in [(4, 3), (4, 4), (4, 2), (5, 4), (3, 2)] {
        let temp = Temp::new();
        let budget = Budget::new().memory_bytes(256 * MIB).sync_every(LONG).drop_deadline(LONG).io_threads(asked).writer_quota(WriterQuota::small(64, 64));
        let mut b = Logger::builder().budget(budget).channel::<[u8]>("blob");
        for n in 0..count { let d = temp.0.join(format!("{n}")); std::fs::create_dir_all(&d).unwrap(); b = b.file_output(&d, continuous(16)); }
        let before = tasks();
        let logger = b.writer("w").start().unwrap();
        let mut now = tasks();
        for t in &before { if let Some(i) = now.iter().position(|n| n == t) { now.remove(i); } }
        eprintln!("P4 files {count} io_threads {asked} -> threads {now:?}");
        logger.shutdown(LONG).unwrap();
    }
}
fn tasks() -> Vec<String> {
    let mut v: Vec<String> = std::fs::read_dir("/proc/self/task").unwrap().map(|t| std::fs::read_to_string(t.unwrap().path().join("comm")).unwrap_or_default().trim().to_owned()).collect();
    v.sort(); v
}
