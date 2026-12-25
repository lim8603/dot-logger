# TASK-062 S1 — 배치 처리(파일 쓰기) · 캐시(스레드 사이 링 · 메모리 재사용) 조사

조사일 2026-12-25. 읽기 전용 조사이며 빌드 · 측정은 하지 않았다. 아래 효과는 모두 **S0 값과 코드 읽기로 한 어림**이다.

## 결론

**새 I/O 방식(io_uring · mmap · 새 큐)보다 지금 경로의 낭비를 먼저 없앤다. 첫째는 파일 쓰기를 묶음마다 한 번으로 합치는 것이다.** 지금은 묶음(256건, 약 88 KB + 색인 4 KB)마다 `write` 4번과 `lseek` 2번을 부른다(코드 읽기로 센 값). MCAP chunk 머리를 되돌아가 고쳐 쓰는데, 쓰기 버퍼(64 KiB)가 chunk보다 작고 `Sink::seek`가 먼저 버퍼를 비우기 때문이다. 파일 형식을 바꾸지 않고 세 OS에서 같은 코드로 고칠 수 있다.

**함께 알아야 할 것:** 포화 처리량을 막는 것은 파일 스레드(451 ns × 220만 = 약 99%)다. 배분 스레드(254 ns)를 줄이면 CPU는 줄지만 처리량은 거의 늘지 않는다.

## 후보표

| 순위 | 후보 | 어림 효과(안 잼) | OS | 비용 · 위험 |
|---|---|---|---|---|
| A | 묶음당 `write` 1번(버퍼 안에서 chunk 머리 고치기, 버퍼 확대) + 묶음 상한 늘려 재기 | 파일 스레드 -15 ~ -40 ns, 처리량 +3 ~ 9% | 전부 | 낮음 |
| B | 배분 ↔ 파일 스레드의 계수 · 참조 수 · 완료 알림을 묶음 단위로 | 배분 -20 ~ -60 ns, 파일 -10 ~ -25 ns | 전부 | 중간(보관 한도 · 손실 계수 의미 유지) |
| C | 미리 내려쓰기를 `fdatasync`에서 `sync_file_range(WRITE)`로, 주기 동기화도 파일 스레드 밖으로 | SSD에서만. 처리량 많아야 +7% 안팎, 장치 FLUSH 감소 | Linux(다른 OS는 지금 경로) | 중간(`unsafe` 또는 `fadvise` 대용) |
| D | 드문 호출: 만지는 캐시 줄 세고 줄이기, `warm()` 호출 | 1 ms 간격 호출 350 ~ 450 ns 중 일부 | 전부 | 원인 확인이 먼저 |
| E | 파일 스레드 · 배분 스레드의 앞당겨 읽기(prefetch) | 항목당 0 ~ 20 ns | x86-64 우선 | `unsafe` 예외 필요 |
| F | 페이지 캐시 비우는 시점(닫은 파일 `fadvise`, `RWF_DONTCACHE`) | CPU 감소 없음. 메모리 압박 완화 | Linux | 조회 · 재생이 디스크에서 읽음 |
| G | 부하에 맞춘 쉬는 시간(적응형 sleep) | 낮은 속도의 기록당 CPU만. 크기 모름 | 전부 | 원인 확인 안 됨 |
| H | 파일 미리 할당(`fallocate`) · ext4 `fast_commit` | 모름(작을 것) | OS별 | 낮음 / 운영 설정 |
| I | `O_DIRECT` + io_uring(등록 버퍼) | 상한은 가장 큼(커널 쓰기 130 ns의 대부분) | Linux | 높음. 지금은 보류 |

---

## 후보별 근거

### A. 묶음당 한 번 쓰기 + 묶음 크기

- **코드 근거**(`/data/build/wt-062`)
  - `crates/dot-logger/src/storage/retention.rs`의 `write_batch`는 끝에 `flush()` → mcap `finish_chunk`를 부른다.
  - `vendor/mcap-0.26.0/src/write.rs` 1860행 부근은 chunk 머리로 `seek`해 고쳐 쓰고 다시 `SeekFrom::End(0)`로 간다.
  - `storage/writer.rs`의 `Sink::seek`는 항상 `drain_buffer()` 뒤 `lseek`한다.
  - `logger/budget.rs` 953행: `write_buffer_bytes: 64 * 1024`, chunk 목표 256 KiB. 묶음 256건은 약 88 KB라 chunk가 버퍼보다 크다.
  - 그래서 ① 64 KiB가 차서 `write` ② seek로 나머지 `write` + `lseek` ③ 고친 머리 약 57 B `write` + `lseek` ④ 색인 `write`.
  - S0 표본(`profiles.txt`): 파일 스레드에서 `Writer::flush` 14.8%, `seek` 8.6%(안에서 버퍼를 비우는 큰 쓰기 포함).
- **할 일**
  1. 되돌아갈 위치가 아직 버퍼 안이면 `Sink`가 메모리에서 고친다(vendor 수정 없이 `Sink`만).
  2. 버퍼를 chunk 목표보다 크게 한다(출력당 수백 KiB 증가, 예약 계산에 반영).
  3. 코드 없이 먼저: 공개 설정 `batching(records, wait)`로 256 → 512 · 768을 잰다. 루프가 있는 만큼 꺼내므로 낮은 부하에서는 10 ms 상한이 지배하고, 높은 부하에서만 묶음이 커진다. 대신 낮은 속도의 `Written` 보고가 최대 10 ms까지 늦어진다.
- **커널 쪽 덤:** Linux 7.0은 `write` 길이로 folio 크기를 고른다(`write_begin_get_folio`의 `fgf_set_order(len)`, [pagemap.h v7.0](https://raw.githubusercontent.com/torvalds/linux/v7.0/include/linux/pagemap.h), 직접 확인). 큰 `write`가 페이지 캐시 비용을 더 줄일 수 있다(크기는 모름).
- **원문:** 상한 있는 묶음 처리는 [IX, OSDI'14](https://www.usenix.org/conference/osdi14/technical-sessions/presentation/belay)(**초록만**. 「bounded batches」까지만 확인, 적응 방식은 미확인). 새 알고리즘은 필요 없다.
- **제약:** 파일 바이트가 같다(같은지 바이트 비교로 확인할 것). `Written`은 지금처럼 `flush` 뒤에만 알린다. 큰 본문은 지금 경로를 그대로 탄다. 쓰기 횟수에 기대는 실패 주입 시험은 손봐야 할 수 있다.

### B. 계수 · 참조 수 · 완료 알림의 묶음 처리

- **코드 근거:** `routing/mod.rs`
  - 배분 스레드는 기록마다 `TargetLedger`에 `fetch_add` 2번 + `queued` 1번, `Arc<TargetLedger>`와 `Arc<SharedPayload>` 복제, rtrb `push` 1번(Release 저장)을 한다.
  - 파일 스레드는 기록마다 `TargetPermit` drop에서 `fetch_sub` 2번 + 참조 수 감소를 한다. 즉 같은 캐시 줄을 두 코어가 **기록마다** 번갈아 쓴다.
  - `report_written`(18 ns)과 `flush_feedback`(27 ns)도 기록 단위다.
- **할 일:** 파일 스레드는 묶음의 합을 한 번에 뺀다. 원장(`ledger`)은 `Arc` 대신 빌림(`'owner`)으로 둔다. 배분 스레드는 한 바퀴 합을 한 번에 더하고 링에 `write_chunk`로 한 번에 게시한다.
- **원문**
  - 제어 변수를 묶어 게시해 코어 간 통신을 줄이는 [MCRingBuffer, Lee 외, ANCS'09](https://www.sciweavers.org/publications/lock-free-cache-efficient-shared-ring-buffer-multi-core-architectures)(**초록만**. 저자 환경 Intel Xeon에서 기존 링 대비 처리량 최대 4.9배 — 우리 효과가 아니다).
  - [Quill `BoundedSPSCQueue.h`](https://raw.githubusercontent.com/odygrd/quill/master/include/quill/core/BoundedSPSCQueue.h)(직접 확인): 읽은 위치를 용량의 5%마다 또는 비었을 때 게시, 생산자는 `prefetchw`. MIT, 마지막 push 2026-12-25.
- **이미 있는 것:** rtrb 0.4는 head · tail을 `CachePadded`로 나누고 상대 색인 사본을 쓴다(소스 확인). 사본 색인([Rigtorp](https://rigtorp.se/ringbuffer/), Ryzen 3900X에서 550만 → 1.12억 건/s)을 새로 넣을 것은 없다. 메모리 재사용(spare)도 있다.
- **어림:** 배분의 `submit` 41 + `take_shared` 90 = 131 ns가 상한 쪽이고 그중 일부다. S0의 `contains` 33 ns · `belongs_to` 24 ns가 앞선 원자 연산의 대기라면 함께 준다(미확인).
- **위험:** 보관 한도(`retained_bytes`, `queue_slots`) 판정이 묶음만큼 늦게 풀려 `Capacity` 유실이 늘 수 있다(늦게 빼는 쪽이라 한도를 넘지는 않는다). 유실 계수는 그대로 기록 단위여야 한다. 먼저 `TargetLedger`만 바꿔 흔들림 시험으로 원인을 확인한다.

### C. 내려쓰기와 동기화

- **이미 된 것:** 마감 동기화는 보조 스레드(`bd1e566a`), 쓰는 중 파일은 1 MiB마다 별도 descriptor로 `sync_data`(`logger/deleter.rs`). 「쓰기와 동기화 겹치기」의 큰 몫은 이미 얻었다(106만 → 163만 건/s, task061-ssd).
- **남은 것**
  1. 1 MiB마다의 `fdatasync`는 크기가 늘어난 파일이라 journal commit과 장치 FLUSH까지 한다(이 SSD는 `write_cache=write back`). 목적이 「미리 내려쓰기」뿐이면 `sync_file_range(SYNC_FILE_RANGE_WRITE)`로 충분하다. 보장은 뒤의 `fdatasync`가 그대로 맡는다.
  2. 100 ms 주기 동기화(`sync_work` → `synchronize`)는 지금도 파일 스레드가 기다린다.
- **원문:** [sync_file_range(2)](https://man7.org/linux/man-pages/man2/sync_file_range.2.html)(직접 확인): 메타데이터와 장치 캐시는 내려쓰지 않고, 요청 큐가 차면 막힐 수 있다. 영속 보장으로 쓰면 안 되고 내려쓰기 시작으로만 쓴다. 보조 스레드라 막혀도 된다.
- **구현 선택:** rustix 1.1에는 `sync_file_range`가 없어 `libc` + `unsafe`가 필요하다(crate는 `pool/storage` 밖 `unsafe` 금지). 안전한 대용은 rustix `fadvise(DONTNEED)`다. 7.0 커널은 먼저 `filemap_flush_range`를 부른다([fadvise.c](https://raw.githubusercontent.com/torvalds/linux/v7.0/mm/fadvise.c), 직접 확인). 다만 이미 깨끗한 페이지는 캐시에서 버린다.
- **어림:** task061-ssd의 「동기화 안 함 175만 대 지금 구조 약 163만」 차이(약 7%)가 상한 쪽이다. 지금 코드로 다시 잰 값이 아니다.

### D. 드문 호출의 식은 캐시

- **우리 자료:** record-cost-2026-12-24: 1 ms 간격 p50 약 350 ~ 450 ns, 연달아 부르면 150 ~ 230 ns. **원자료가 없어** 다시 재야 한다.
- **원문:** [Bilokon · Gunduz, arXiv 2309.04259](https://arxiv.org/abs/2309.04259)(2023, **초록만**): HFT 지연 기법 중 cache warming의 감소가 컸다고 한다. 수치 · 조건은 미확인. CPU의 cache 분할은 [resctrl 문서](https://docs.kernel.org/filesystems/resctrl.html)(직접 확인): L3만 나눈다. 1 ms 뒤 L1 · L2가 식는 것은 막지 못할 수 있다.
- **제안 순서:** ① 차이가 캐시 miss인지 클록 · C-state인지 perf 계수로 가른다 ② 캐시면 `try_log`가 만지는 줄 수를 세어 모은다 ③ `Writer::warm()`(RT 루프가 한가한 때 다음 칸 · 공유 상태를 미리 만짐. 기다림 · 할당 없음, 유실 계수에 영향 없어야 함) ④ 코어 고정 · governor · CAT는 배포 안내.
- 호출 끝의 `prefetchw`는 1 ms 뒤까지 남는다는 보장이 없어 드문 호출에는 기대하지 않는다.

### E. 앞당겨 읽기

- 파일 스레드는 묶음 256건을 손에 들고 차례로 읽는다. 몇 칸 앞 기록을 미리 읽게 하면 `belongs_to`(24 ns, 다른 코어가 쓴 줄의 첫 접근으로 추정)를 겹칠 수 있다.
- **원문:** [AMAC, Kocberber 외, PVLDB'15](https://infoscience.epfl.ch/entities/publication/470caa93-f46f-499f-a480-54589e810212/articledetails)(**초록만**. 불규칙 탐색에서 최대 2.3배 — 우리 구조와 다르다).
- x86-64의 `_mm_prefetch`는 `unsafe`다. 안전한 `black_box` 선읽기는 효과가 더 작을 수 있다. B를 한 뒤에도 남을 때만.

### F. 페이지 캐시 비우는 시점

- `RWF_DONTCACHE`: [LWN 998783](https://lwn.net/Articles/998783/)(직접 확인. ext4 포함 시리즈, 당시 6.14 반영 예상 — 실제 반영 버전은 미확인). master의 ext4는 `FOP_DONTCACHE`가 있다([file.c](https://raw.githubusercontent.com/torvalds/linux/master/fs/ext4/file.c) 확인. v7.0 태그는 429로 **미확인**).
- v7.0은 dontcache 쓰기마다 **쓰는 스레드**에서 `filemap_flush_range`를 부른다([fs.h v7.0](https://raw.githubusercontent.com/torvalds/linux/v7.0/include/linux/fs.h) `generic_write_sync`). 파일 스레드 일이 늘 수 있다. 내려쓰기를 flusher로 넘기는 개선은 7.2에 합쳐졌다([LWN 1078767](https://lwn.net/Articles/1078767/)). 우리 PC(7.0)에는 없다.
- 더 단순한 대안: 게시가 끝난 파일에 보조 스레드가 `fadvise(DONTNEED)`. 최근 기록 조회 · 재생이 SSD에서 읽게 되는 것(S0: 77 → 260 ns/기록, 묶어 읽기 기준)과 맞바꾼다.

### G. 적응형 sleep

- S0: 50만 건/s에서 파일 620 · 배분 393 ns(포화 451 · 254). 깨어나는 비용 분담 때문인지는 미확인이다.
- [Metronome, arXiv 2103.13263](https://arxiv.org/abs/2103.13263)(**초록만**, IEEE/ACM ToN 게재): DPDK에서 부하에 맞춰 sleep 시간을 조절해 CPU를 아끼고 목표 지연을 지킨다. 대신 지연이 늘 수 있다. 우리는 RT 호출이 소비 쪽을 깨우지 않으므로 구조는 맞는다.
- 먼저 `idle_wait`(공개 설정)를 바꿔 가며 재면 원인이 가려진다. 링이 넘치지 않는 상한이 필요하다.

### H. `fallocate` · `fast_commit`

- `fallocate(KEEP_SIZE)`(rustix에 있음, 보조 스레드에서): 조각 감소와 ENOSPC 조기 발견. 파일 크기는 여전히 늘어 `fdatasync`의 journal commit은 남는다. 처리량 효과는 근거를 찾지 못했다.
- [FastCommit, ATC'24](https://www.usenix.org/conference/atc24/presentation/shirwadkar)(**초록 수치만**: 처리량 최대 +120%, 저자의 mail server류 부하): ext4 기능이라 코드 변경 없이 운영 설정(mkfs/tune2fs)이다. 우리 부하의 효과는 미확인.

### I. `O_DIRECT` + io_uring

- [Jasny 외, arXiv 2512.04859v2](https://arxiv.org/html/2512.04859v2)(본문 약 3/4 읽음, PostgreSQL 그림 등 끝부분 미확인. Linux 6.15, PCIe 5 기업용 SSD 8대): 그대로 바꿔 끼우면 이득이 없고 구조를 맞춰야 한다. 등록 버퍼 약 +11%(YCSB). `fsync`는 worker 스레드로 넘어간다. 일반 SSD에서는 ms 단위 fsync가 지배한다. 코드 [vldb26-iouring](https://github.com/mjasny/vldb26-iouring)은 라이선스 표시가 없어 **가져오지 않는다**(마지막 push 2026-03-31).
- ext4는 `FOP_BUFFER_WASYNC`가 없고 `IOCB_NOWAIT` buffered 쓰기를 `-EOPNOTSUPP`로 돌린다(master `file.c` 확인). 즉 **buffered 쓰기를 io_uring에 넣으면 io-wq 스레드로 넘어간다.** 130 ns는 줄지 않는다.
- 줄이려면 `O_DIRECT`(정렬 버퍼, 꼬리 블록 처리, chunk 머리 고치기, tmpfs · 일부 FS 대체 경로, 조회 캐시 상실)까지 가야 한다. A를 한 뒤에도 커널 쓰기가 가장 크면 다시 본다. crate [io-uring](https://github.com/tokio-rs/io-uring) 0.7.17: MIT/Apache-2.0, MSRV 1.63, 2026-11-30 갱신.

## 다른 로거에서 본 것

| 구현 | 확인한 방식 | 라이선스 · 마지막 push | 우리에게 |
|---|---|---|---|
| [Quill](https://raw.githubusercontent.com/odygrd/quill/master/include/quill/core/BoundedSPSCQueue.h) | 사본 색인, 읽은 위치 5% 묶음 게시, `prefetchw` | MIT · 2026-12-25 | B · E의 참고 |
| [fmtlog](https://raw.githubusercontent.com/MengRao/fmtlog/main/fmtlog-inl.h) | 기록마다 pop, 8 KiB 버퍼, 최대 3 s 늦게 flush | MIT · 2025-02-13 | 보장이 달라 가져올 것 없음 |
| [NanoLog](https://raw.githubusercontent.com/PlatformLab/NanoLog/master/runtime/RuntimeLogger.h)([ATC'18](https://www.usenix.org/conference/atc18/presentation/yang-stephen), 초록) | 남은 공간 사본, POSIX AIO, 512 B 맞춤 | GitHub이 판별 못 함 · 2024-03-04 | 사본 방식은 이미 있음 |

## 버린 것과 이유

| 후보 | 이유 |
|---|---|
| buffered io_uring | ext4에서 worker 스레드로 넘어가고, 묶음당 호출이 A 뒤에는 1번이라 아낄 호출 비용이 없다 |
| `mmap` 쓰기 | 디스크 가득 · IO 오류가 반환값이 아니라 신호로 와 유실을 세기 어렵고 page fault로 멈춘다([Crotty 외, CIDR'22](https://www.cidrdb.org/cidr2022/papers/p13-crotty.pdf), 초록 · 서론 확인. DBMS buffer pool 대상 논문) |
| `writev` | mcap은 `Write`로 흘려보낸다. 256 B 조각은 iovec 비용이 복사와 비슷할 것으로 본다(추정). 합치기는 A로 된다 |
| `O_SYNC` · `O_DSYNC` · 쓸 때마다 FUA | 지금의 100 ms 주기보다 동기화가 늘어난다. Jasny 외: `O_SYNC`는 write+fsync보다 2배 넘게 느림 |
| `FALLOC_FL_WRITE_ZEROES` | 이 SSD는 `write_zeroes_unmap_max_bytes=0`이라 지원하지 않는다(sysfs 확인) |
| 파일을 0으로 채우거나 재활용([PostgreSQL `wal_init_zero` · `wal_recycle`](https://www.postgresql.org/docs/current/runtime-config-wal.html)) | 쓰기가 두 배가 되거나, 옛 기록이 남아 복구 의미가 바뀐다(Human 결정 영역) |
| [BBQ, ATC'22](https://www.usenix.org/conference/atc22/presentation/wang-jiawei)(초록. SPSC 11.3 ~ 42.4배) | 비교 대상이 Linux · DPDK · Boost · Folly 링의 경합 구조다. rtrb는 SPSC에 사본 색인이 있고, 우리 비용은 링보다 주변의 원자 연산이다. 교체 근거 없음 |
| writer 쪽 소비 위치 사본 | 이미 시험: 첫 호출 -35 ns, 연속 호출 변화 없음(record-cost-2026-12-24) |
| [TCP 묶음 추정, HotOS'25](https://dants.github.io/papers/batching-hotos-2025.pdf)(초록 · 서론) | 네트워크 Nagle 전환용. 파일 쓰기에는 해당 없음 |

## 미확인

- 모든 어림 효과. 특히 A의 `write` 4 + `lseek` 2는 코드로 센 것이고 `strace`로 확인하지 않았다.
- S0의 비중은 메모리 디스크 값이다. SSD(ext4)에서 `write` 하나는 약 15 µs 대 9 µs(task061)라 A의 효과가 다를 수 있다.
- B에서 어느 원자 연산이 비싼지(AMD에서 `perf c2c`/IBS를 권한 없이 쓸 수 있는지 포함).
- D의 원인(캐시 · 클록 · C-state).
- IX · MCRingBuffer · AMAC · BBQ · Metronome · FastCommit · Bilokon은 초록(또는 요약 페이지)만 봤다. MCRingBuffer의 IPDPS'10 본문은 열지 못했다.
- 「Nitro류」 로거는 어떤 구현을 가리키는지 특정하지 못해 조사하지 않았다.
- 2024 ~ 2026년에 로거용 SPSC 링이나 append 전용 fsync를 직접 다룬 새 논문은 검색에서 찾지 못했다(검색 몇 번이며 없다는 뜻은 아니다). BTrace(ASPLOS'25) · Hindsight(NSDI'23)는 검색 결과만 보고 열지 않았다.
- ext4 large folio의 실측 효과(패치 메일의 수치와 회귀 보고는 검색 요약만 봤다).
