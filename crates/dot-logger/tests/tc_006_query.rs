//! TASK-010: file snapshots, time/filter ordering, bounded pages and payload reads.
#![allow(clippy::unwrap_used)]
mod support;
use dot_logger::{capture::*, config::*, platform::*, query::*, routing::Router, storage::*};
use std::io::{self, Cursor as IoCursor, Read, Seek, SeekFrom, Write};
use std::sync::{Arc, Mutex, atomic::AtomicBool};
#[derive(Clone, Default)]
struct File(Arc<Mutex<IoCursor<Vec<u8>>>>, u64);
impl Write for File {
    fn write(&mut self, b: &[u8]) -> io::Result<usize> {
        let mut bytes = self.0.lock().unwrap();
        bytes.seek(SeekFrom::Start(self.1))?;
        let n = bytes.write(b)?;
        self.1 += n as u64;
        Ok(n)
    }
    fn flush(&mut self) -> io::Result<()> {
        Ok(())
    }
}
impl Read for File {
    fn read(&mut self, b: &mut [u8]) -> io::Result<usize> {
        let mut bytes = self.0.lock().unwrap();
        bytes.seek(SeekFrom::Start(self.1))?;
        let n = bytes.read(b)?;
        self.1 += n as u64;
        Ok(n)
    }
}
impl Seek for File {
    fn seek(&mut self, p: SeekFrom) -> io::Result<u64> {
        let mut bytes = self.0.lock().unwrap();
        bytes.seek(SeekFrom::Start(self.1))?;
        self.1 = bytes.seek(p)?;
        Ok(self.1)
    }
}
impl SyncSink for File {
    fn sync_all(&mut self) -> io::Result<()> {
        Ok(())
    }
}
fn cfg() -> QueryConfig {
    QueryConfig {
        max_loss_reports: 0,
        max_segments: 4,
        max_records: 32,
        max_record_bytes: 16384,
        max_source_bytes: 1_000_000,
        max_payload_bytes: 8192,
        max_metadata_bytes: 1024,
        producers: 2,
        page_records: 2,
        page_bytes: 1024,
        inline_bytes: 16,
        blob_read_bytes: 32,
        read_bytes: 1_000_000,
    }
}
fn channels() -> Vec<StorageChannel> {
    vec![StorageChannel {
        channel: ChannelConfig::new(7, 99, 1),
        topic: "raw".into(),
        payload_encoding: "opaque".into(),
        schema: None,
    }]
}
fn query() -> Query {
    Query {
        basis: TimeBasis::Mono,
        from: 0,
        to: u64::MAX as i128 + 1,
        channel: None,
        minimum_level: Level::Trace,
    }
}
fn budget() -> QueryBudget {
    let mut c = support::plan().config().clone();
    c.memory.external_bytes = 1024 * 1024;
    c.memory.total_bytes += 1024 * 1024;
    QueryBudget::new(
        &SessionBuilder::new(c)
            .validate(&PlatformCapabilities::default())
            .unwrap(),
    )
}
fn record(seq: u64, mono: u64, real: i64) -> CapturedRecord {
    let mut m = support::meta();
    m.mono_ns = mono;
    m.real_ns = real;
    m.importance = Some(Importance::Normal);
    m.source_time = Some(SourceTime {
        ticks: real,
        clock_domain: 9,
    });
    CapturedRecord {
        receipt: CaptureReceipt {
            session_id: 42,
            producer_id: 0,
            accepted_seq: seq,
        },
        revision: 1,
        metadata: m,
        payload_len: 3,
    }
}
fn two_channels() -> Vec<StorageChannel> {
    let mut c = channels();
    c.push(StorageChannel {
        channel: ChannelConfig::new(8, 99, 1),
        topic: "other".into(),
        payload_encoding: "opaque".into(),
        schema: None,
    });
    c
}
fn with_writer(f: impl FnOnce(SegmentWriter<File>, File)) {
    with_writer_on(channels(), f)
}
fn with_writer_on(storage: Vec<StorageChannel>, f: impl FnOnce(SegmentWriter<File>, File)) {
    let p = support::plan();
    let mut o = CaptureOwner::new(&p, 42, 1, &[ChannelConfig::new(7, 99, 1)]).unwrap();
    o.scope(|s| {
        let r = Router::new(&p, s.map(|(_, r)| r).collect(), support::routing()).unwrap();
        let file = File::default();
        let w = SegmentWriter::new(
            r.writer_budget(10).unwrap(),
            WriterConfig {
                max_loss_reports: 0,
                max_payload_bytes: 8192,
                write_buffer_bytes: 0,
                chunk_target_bytes: 16384,
                max_records: 32,
                max_chunks: 16,
                max_metadata_bytes: 1024,
            },
            storage,
            file.clone(),
        )
        .unwrap();
        f(w, file);
    });
}
fn snapshot(file: File, safe: u64, c: QueryConfig) -> Snapshot<File> {
    snapshot_on(channels(), file, safe, c)
}
fn snapshot_on(
    storage: Vec<StorageChannel>,
    file: File,
    safe: u64,
    c: QueryConfig,
) -> Snapshot<File> {
    Snapshot::new(
        &budget(),
        42,
        storage,
        vec![QuerySource::active(file, 0, 1, safe)],
        c,
        0,
        100,
        &AtomicBool::new(false),
    )
    .unwrap()
}
#[test]
fn active_snapshot_hides_unflushed_and_later_complete_chunks() {
    with_writer(|mut w, f| {
        w.append(record(1, 10, 100), &[1, 2, 3]).unwrap();
        w.flush_chunk().unwrap();
        let safe = w.safe_offset();
        w.append(record(2, 20, 200), &[4, 5, 6]).unwrap();
        let mut s = snapshot(f, safe, cfg());
        w.flush_chunk().unwrap();
        let c = s.start(query(), 1, &AtomicBool::new(false)).unwrap();
        let p = s.page(&c, 1, &AtomicBool::new(false)).unwrap();
        assert_eq!(p.records.len(), 1);
        assert_eq!(p.records[0].record.receipt.accepted_seq, 1);
        assert_eq!(p.inline(&p.records[0]), Some([1, 2, 3].as_slice()));
        assert!(p.next.is_none());
    });
}
#[test]
fn pages_sort_out_of_order_timestamps_and_freeze_filters() {
    with_writer(|mut w, f| {
        for (i, t) in [30, 10, 20, 10, 40].into_iter().enumerate() {
            w.append(record(i as u64 + 1, t, 100 - t as i64), &[1, 2, 3])
                .unwrap();
        }
        w.flush_chunk().unwrap();
        let mut s = snapshot(f, w.safe_offset(), cfg());
        let cancel = AtomicBool::new(false);
        let mut c = s.start(query(), 1, &cancel).unwrap();
        let mut got = vec![];
        loop {
            let p = s.page(&c, 1, &cancel).unwrap();
            assert!(p.records.len() <= 2);
            got.extend(p.records.iter().map(|x| x.record.receipt.accepted_seq));
            if let Some(next) = p.next {
                c = next
            } else {
                break;
            }
        }
        assert_eq!(got, [2, 4, 3, 1, 5]);
        let mut q = query();
        q.basis = TimeBasis::Real;
        q.from = 70;
        q.to = 90;
        let c = s.start(q, 1, &cancel).unwrap();
        let p = s.page(&c, 1, &cancel).unwrap();
        assert_eq!(
            p.records
                .iter()
                .map(|x| x.record.receipt.accepted_seq)
                .collect::<Vec<_>>(),
            [1, 3]
        );
        let mut severity = query();
        severity.minimum_level = Level::Error;
        let filtered = s.start(severity, 1, &cancel).unwrap();
        assert!(s.page(&filtered, 1, &cancel).unwrap().records.is_empty());
        let mut q = query();
        q.channel = Some(8);
        let c = s.start(q, 1, &cancel).unwrap();
        assert!(s.page(&c, 1, &cancel).unwrap().records.is_empty());
    });
}
#[test]
fn interleaved_queries_and_reused_cursors_keep_their_original_order() {
    with_writer(|mut w, f| {
        for (i, t) in [30, 10, 20, 10, 40].into_iter().enumerate() {
            let mut r = record(i as u64 + 1, t, 100 - t as i64);
            r.metadata.level = if i == 2 { Level::Error } else { Level::Info };
            w.append(r, &[i as u8; 3]).unwrap();
        }
        w.flush_chunk().unwrap();
        let mut s = snapshot(f, w.safe_offset(), cfg());
        let cancel = AtomicBool::new(false);
        let original = s.start(query(), 1, &cancel).unwrap();
        let next = s.page(&original, 1, &cancel).unwrap().next.unwrap();
        let cases = [
            (
                Query {
                    basis: TimeBasis::Real,
                    to: i64::MAX as i128 + 1,
                    ..query()
                },
                vec![5, 1],
            ),
            (
                Query {
                    basis: TimeBasis::Source(9),
                    to: i64::MAX as i128 + 1,
                    ..query()
                },
                vec![5, 1],
            ),
            (
                Query {
                    from: 20,
                    ..query()
                },
                vec![3, 1],
            ),
            (Query { to: 20, ..query() }, vec![2, 4]),
            (
                Query {
                    channel: Some(8),
                    ..query()
                },
                vec![],
            ),
            (
                Query {
                    minimum_level: Level::Error,
                    ..query()
                },
                vec![3],
            ),
        ];
        for (q, expected) in cases {
            let other = s.start(q, 1, &cancel).unwrap();
            let page = s.page(&other, 1, &cancel).unwrap();
            assert_eq!(
                page.records
                    .iter()
                    .map(|r| r.record.receipt.accepted_seq)
                    .collect::<Vec<_>>(),
                expected
            );
            let page = s.page(&next, 1, &cancel).unwrap();
            assert_eq!(page.records[0].record.receipt.accepted_seq, 3);
            assert_eq!(page.records[1].record.receipt.accepted_seq, 1);
            assert_eq!(page.inline(&page.records[0]), Some([2; 3].as_slice()));
        }
        let restarted = s.start(query(), 1, &cancel).unwrap();
        assert_eq!(
            s.page(&restarted, 1, &cancel).unwrap().records[0]
                .record
                .receipt
                .accepted_seq,
            2
        );
        cancel.store(true, std::sync::atomic::Ordering::Release);
        assert!(matches!(
            s.page(&next, 1, &cancel),
            Err(QueryError::Cancelled)
        ));
        cancel.store(false, std::sync::atomic::Ordering::Release);
        assert_eq!(
            s.page(&next, 1, &cancel).unwrap().records[0]
                .record
                .receipt
                .accepted_seq,
            3
        );
        assert!(matches!(
            s.page(&next, 100, &cancel),
            Err(QueryError::Expired)
        ));
        assert!(matches!(
            s.page(&next, 1, &cancel),
            Err(QueryError::Expired)
        ));
    });
}
#[test]
fn byte_limit_counts_descriptors_and_large_payload_reads_stay_bounded() {
    with_writer(|mut w, f| {
        for seq in 1..=3 {
            let mut r = record(seq, seq, 100);
            r.payload_len = 4096;
            w.append(r, &vec![seq as u8; 4096]).unwrap();
        }
        w.flush_chunk().unwrap();
        let mut config = cfg();
        config.page_bytes = std::mem::size_of::<QueryRecord>();
        let mut s = snapshot(f, w.safe_offset(), config);
        let cancel = AtomicBool::new(false);
        let c = s.start(query(), 1, &cancel).unwrap();
        let p = s.page(&c, 1, &cancel).unwrap();
        assert_eq!(p.records.len(), 1);
        let handle = match &p.records[0].payload {
            Payload::Blob(h) => h.clone(),
            _ => panic!("expected blob"),
        };
        assert!(p.next.is_some());
        let mut foreign = snapshot(
            File(Arc::new(Mutex::new(IoCursor::new(Vec::new()))), 0),
            0,
            cfg(),
        );
        assert!(matches!(
            foreign.read_blob(&handle, 0, 1, 1, &cancel),
            Err(QueryError::Gone)
        ));

        assert_eq!(s.read_blob(&handle, 4000, 32, 1, &cancel).unwrap(), [1; 32]);
        assert!(matches!(
            s.read_blob(&handle, 0, 33, 1, &cancel),
            Err(QueryError::Limit)
        ));
        assert!(matches!(
            s.read_blob(&handle, 4090, 32, 1, &cancel),
            Err(QueryError::Gone)
        ));
        assert!(matches!(
            s.read_blob(&handle, 0, 1, 100, &cancel),
            Err(QueryError::Gone)
        ));
        assert!(matches!(
            s.read_blob(&handle, 0, 1, 1, &cancel),
            Err(QueryError::Gone)
        ));
    });
}
#[test]
fn cursor_and_blob_identity_expiry_and_cancel_are_explicit() {
    with_writer(|mut w, f| {
        w.append(record(1, 1, 1), &[1, 2, 3]).unwrap();
        w.flush_chunk().unwrap();
        let mut a = snapshot(f.clone(), w.safe_offset(), cfg());
        let mut b = snapshot(f, w.safe_offset(), cfg());
        let no = AtomicBool::new(false);
        let c = a.start(query(), 1, &no).unwrap();
        assert!(matches!(b.page(&c, 1, &no), Err(QueryError::Cursor)));

        let yes = AtomicBool::new(true);
        assert!(matches!(a.page(&c, 1, &yes), Err(QueryError::Cancelled)));
        let mut q = query();
        q.basis = TimeBasis::Source(8);
        q.to = i64::MAX as i128 + 1;
        assert!(matches!(a.start(q, 1, &no), Err(QueryError::ClockDomain)));
        q.basis = TimeBasis::Source(9);
        let c = a.start(q, 1, &no).unwrap();
        assert_eq!(a.page(&c, 1, &no).unwrap().records.len(), 1);
        assert!(matches!(a.page(&c, 100, &no), Err(QueryError::Expired)));
    });
}
#[test]
fn malformed_or_over_limit_sources_do_not_produce_partial_snapshots() {
    with_writer(|mut w, f| {
        w.append(record(1, 1, 1), &[1, 2, 3]).unwrap();
        w.flush_chunk().unwrap();
        let safe = w.safe_offset();
        let no = AtomicBool::new(false);
        for end in [safe - 1, safe + 1, u64::MAX] {
            let r = Snapshot::new(
                &budget(),
                42,
                channels(),
                vec![QuerySource::active(f.clone(), 0, 1, end)],
                cfg(),
                0,
                100,
                &no,
            );
            assert!(r.is_err());
        }
        let mut body_limit = cfg();
        body_limit.max_record_bytes = 40;
        assert!(matches!(
            Snapshot::new(
                &budget(),
                42,
                channels(),
                vec![QuerySource::active(f.clone(), 0, 1, safe)],
                body_limit,
                0,
                100,
                &no
            ),
            Err(QueryError::Limit)
        ));
        let mut c = cfg();
        c.max_records = 1;
        w.append(record(2, 2, 2), &[1, 2, 3]).unwrap();
        w.flush_chunk().unwrap();
        assert!(matches!(
            Snapshot::new(
                &budget(),
                42,
                channels(),
                vec![QuerySource::active(f, 0, 1, w.safe_offset())],
                c,
                0,
                100,
                &no
            ),
            Err(QueryError::Limit)
        ));
    });
}
#[test]
fn relabelled_source_sequence_is_rejected_and_shared_reservations_return() {
    with_writer(|mut w, f| {
        w.append(record(1, 20, 100), &[1, 2, 3]).unwrap();
        let finished = w.finish().unwrap();
        let budget = budget();
        let no = AtomicBool::new(false);
        assert!(matches!(
            Snapshot::new(
                &budget,
                42,
                channels(),
                vec![QuerySource::active(f, 2, 1, finished.safe_offset())],
                cfg(),
                0,
                100,
                &no
            ),
            Err(QueryError::CorruptData)
        ));
        assert_eq!(budget.used_bytes(), 0);
    });
}

#[test]
fn byte_read_and_shared_memory_limits_reject_without_leaking_reservations() {
    with_writer(|mut w, f| {
        w.append(record(1, 1, 1), &[1, 2, 3]).unwrap();
        w.flush_chunk().unwrap();
        let no = AtomicBool::new(false);
        let c = cfg();
        let needed = c.reservation(&channels()).unwrap();
        let mut plan = support::plan().config().clone();
        plan.memory.external_bytes = needed;
        plan.memory.total_bytes += needed;
        let budget = QueryBudget::new(
            &SessionBuilder::new(plan)
                .validate(&PlatformCapabilities::default())
                .unwrap(),
        );
        let source = || vec![QuerySource::active(f.clone(), 0, 1, w.safe_offset())];
        let s = Snapshot::new(&budget, 42, channels(), source(), c, 0, 100, &no).unwrap();
        assert_eq!(budget.used_bytes(), needed);
        assert!(matches!(
            Snapshot::new(&budget, 42, channels(), source(), c, 0, 100, &no),
            Err(QueryError::Limit)
        ));
        drop(s);
        assert_eq!(budget.used_bytes(), 0);
        let mut c = cfg();
        c.read_bytes = w.safe_offset() - 1;
        assert!(matches!(
            Snapshot::new(&budget, 42, channels(), source(), c, 0, 100, &no),
            Err(QueryError::Limit)
        ));
        assert_eq!(budget.used_bytes(), 0);
    });
}
#[test]
fn a_corrupt_complete_chunk_is_rejected_and_keeps_source_bytes_intact() {
    with_writer(|mut w, f| {
        w.append(record(1, 1, 1), &[1, 2, 3]).unwrap();
        w.flush_chunk().unwrap();
        let safe = w.safe_offset();
        let mut bytes = f.0.lock().unwrap().get_ref().clone();
        let mut at = 8;
        while bytes[at] != 6 {
            at += 9 + u64::from_le_bytes(bytes[at + 1..at + 9].try_into().unwrap()) as usize;
        }
        bytes[at + 9 + 24] ^= 1;
        let original = bytes.clone();
        let bad = File(Arc::new(Mutex::new(IoCursor::new(bytes))), 0);
        assert!(matches!(
            Snapshot::new(
                &budget(),
                42,
                channels(),
                vec![QuerySource::active(bad.clone(), 0, 1, safe)],
                cfg(),
                0,
                100,
                &AtomicBool::new(false)
            ),
            Err(QueryError::CorruptData)
        ));
        assert_eq!(*bad.0.lock().unwrap().get_ref(), original);
    });
}

#[test]
fn observed_expiry_cannot_be_reversed_with_an_older_time_argument() {
    with_writer(|mut w, f| {
        w.append(record(1, 1, 1), &[1, 2, 3]).unwrap();
        w.flush_chunk().unwrap();
        let mut s = snapshot(f, w.safe_offset(), cfg());
        let no = AtomicBool::new(false);
        let c = s.start(query(), 1, &no).unwrap();
        assert!(matches!(s.page(&c, 100, &no), Err(QueryError::Expired)));
        assert!(matches!(s.page(&c, 1, &no), Err(QueryError::Expired)));
    });
}

/// Drain every page of `q`, returning `(channel, producer, seq)` per record.
fn drain(s: &mut Snapshot<File>, q: Query) -> Vec<(u32, u32, u64)> {
    let cancel = AtomicBool::new(false);
    let mut c = s.start(q, 1, &cancel).unwrap();
    let mut got = vec![];
    loop {
        let p = s.page(&c, 1, &cancel).unwrap();
        assert!(p.records.len() <= cfg().page_records);
        got.extend(p.records.iter().map(|x| {
            let r = &x.record;
            (
                r.metadata.channel_id,
                r.receipt.producer_id,
                r.receipt.accepted_seq,
            )
        }));
        match p.next {
            Some(next) => c = next,
            None => return got,
        }
    }
}

/// TASK-033 S3 (UC-31): a positive channel selector returns exactly that
/// channel's records, in time order, from a file where two channels interleave.
#[test]
fn positive_channel_filter_returns_only_the_selected_channel_across_pages() {
    with_writer_on(two_channels(), |mut w, f| {
        for (seq, (channel, t)) in [(7, 10), (8, 20), (7, 30), (8, 40), (8, 50), (7, 60)]
            .into_iter()
            .enumerate()
        {
            let mut r = record(seq as u64 + 1, t, t as i64);
            r.metadata.channel_id = channel;
            w.append(r, &[channel as u8; 3]).unwrap();
        }
        w.flush_chunk().unwrap();
        let mut s = snapshot_on(two_channels(), f, w.safe_offset(), cfg());
        assert_eq!(drain(&mut s, query()).len(), 6);
        let only = |channel| Query {
            channel: Some(channel),
            ..query()
        };
        assert_eq!(drain(&mut s, only(8)), [(8, 0, 2), (8, 0, 4), (8, 0, 5)]);
        assert_eq!(drain(&mut s, only(7)), [(7, 0, 1), (7, 0, 3), (7, 0, 6)]);
    });
}

/// TASK-033 S3 (UC-06): equal timestamps from several producers break ties by
/// producer id, then accepted sequence, consistently across page boundaries.
#[test]
fn equal_timestamps_from_two_producers_tie_break_by_producer_then_sequence() {
    with_writer(|mut w, f| {
        // Append order interleaves producers so neither append order nor
        // sequence order alone matches the documented (time, producer, seq).
        for (producer, seq, t) in [(1, 1, 10), (0, 2, 10), (1, 3, 10), (0, 4, 10), (1, 5, 5)] {
            let mut r = record(seq, t, 100);
            r.receipt.producer_id = producer;
            w.append(r, &[seq as u8; 3]).unwrap();
        }
        w.flush_chunk().unwrap();
        let mut s = snapshot(f, w.safe_offset(), cfg());
        let expected = [(7, 1, 5), (7, 0, 2), (7, 0, 4), (7, 1, 1), (7, 1, 3)];
        assert_eq!(drain(&mut s, query()), expected);
        // Real time is identical for all five, so producer/seq decide alone.
        let real = Query {
            basis: TimeBasis::Real,
            to: i64::MAX as i128 + 1,
            ..query()
        };
        assert_eq!(
            drain(&mut s, real),
            [(7, 0, 2), (7, 0, 4), (7, 1, 1), (7, 1, 3), (7, 1, 5)]
        );
    });
}

/// REV-071 RV-187: a schema name counts toward the query's metadata limit,
/// as it does for the writer.
#[test]
fn schema_names_count_toward_the_query_metadata_limit() {
    let named = |length: usize| {
        vec![StorageChannel {
            channel: ChannelConfig::new(7, 99, 1),
            topic: "robot/a".into(),
            payload_encoding: "opaque".into(),
            schema: Some(dot_logger::storage::PayloadSchema {
                name: Some("n".repeat(length)),
                encoding: "opaque".into(),
                descriptor: Vec::new(),
            }),
        }]
    };
    let mut c = cfg();
    c.max_metadata_bytes = 128;
    assert!(c.reservation(&named(1)).is_ok());
    assert!(matches!(c.reservation(&named(200)), Err(QueryError::Limit)));
}

/// Counts the bytes really read from the file.
struct Counted(File, std::rc::Rc<std::cell::Cell<u64>>);
impl io::Read for Counted {
    fn read(&mut self, out: &mut [u8]) -> io::Result<usize> {
        let n = io::Read::read(&mut self.0, out)?;
        self.1.set(self.1.get() + n as u64);
        Ok(n)
    }
}
impl io::Seek for Counted {
    fn seek(&mut self, to: SeekFrom) -> io::Result<u64> {
        io::Seek::seek(&mut self.0, to)
    }
}

/// REV-126 RV-536 and RV-537: reading several payloads at once never reads
/// more than the allowance still permits, and never reads for a record that a
/// page hands out as a blob.
#[test]
fn reading_ahead_stays_within_the_allowance_and_skips_blobs() {
    with_writer(|mut w, f| {
        // Inline payloads of 8 bytes, except every other one from the tenth on.
        for seq in 1..=30u64 {
            let len = if seq >= 10 && seq % 2 == 0 { 400 } else { 8 };
            let mut r = record(seq, seq, 100);
            r.payload_len = len;
            w.append(r, &vec![seq as u8; len]).unwrap();
        }
        w.flush_chunk().unwrap();
        let safe = w.safe_offset();
        let cancel = AtomicBool::new(false);
        let open = |extra: u64| {
            let read = std::rc::Rc::new(std::cell::Cell::new(0));
            let mut c = cfg();
            c.page_records = 1;
            c.read_bytes = safe + extra;
            let source = QuerySource::active(Counted(f.clone(), read.clone()), 0, 1, safe);
            let s = Snapshot::new(&budget(), 42, channels(), vec![source], c, 0, 100, &cancel);
            read.set(0);
            (s.unwrap(), read)
        };
        // One payload allowed: exactly that one is read, then the limit holds.
        let (mut s, read) = open(8);
        let first = s.start(query(), 1, &cancel).unwrap();
        let next = s.page(&first, 1, &cancel).unwrap().next.unwrap();
        assert_eq!(read.get(), 8);
        assert!(matches!(s.page(&next, 1, &cancel), Err(QueryError::Limit)));
        assert_eq!(read.get(), 8);
        // A larger allowance bounds each read too.
        for extra in [9, 100, 200, 1000] {
            let (mut s, read) = open(extra);
            let first = s.start(query(), 1, &cancel).unwrap();
            s.page(&first, 1, &cancel).unwrap();
            assert!(read.get() <= extra, "{extra}: {}", read.get());
        }
        // Between blobs the inline payloads are far apart only because of
        // them: no read goes over a blob's end for the blob's sake.
        let (mut s, read) = open(1 << 20);
        let last = Query {
            from: 28,
            ..query()
        };
        let first = s.start(last, 1, &cancel).unwrap();
        // 28 is a blob, 29 is inline, 30 is a blob.
        let next = s.page(&first, 1, &cancel).unwrap().next.unwrap();
        assert_eq!(read.get(), 0);
        s.page(&next, 1, &cancel).unwrap();
        assert_eq!(read.get(), 8);
    });
}
