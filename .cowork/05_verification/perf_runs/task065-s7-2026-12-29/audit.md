# dot-logger 성능 개선 집중 리뷰 (마스터 지시, HEAD `1d5f999a`)

| 항목 | 내용 |
|---|---|
| 일자 / 리뷰어 | 2026-12-29 / Antigravity 독립 리뷰 세션 `61e5d617` (지휘 + 4개 병렬 `research` 서브에이전트 + 지휘자 직접 코드 교차 검수) |
| 대상 기준 | `/home/lim8603/src/dot-logger`, `feature/task-065-s6` HEAD `1d5f999a` (제품 코드 무수정, 읽기 전용 정적 감사) |
| 배제한 기존 검토 | `TASK-065` S1~S5 구현분(단일 시계, 직접 경로, raw 즉시 재사용), `write-path-2026-12-28` 기각분(`sync_file_range` 단독, `DL_BUF=327680` 단독, 앞선 동기화 `off`), 코어 슬립 후 첫 호출 지연(Human 수락) |
| 검증 경계 | **정적 코드 감사 + 기존 측정 원자료 대조**(지휘자가 모든 상위 후보의 실제 코드·줄번호를 직접 확인). 신규 벤치마크·프로파일링 실행은 **미실행**(모든 절감폭은 별도 표기가 없는 한 **추정**이며, 기존 측정에서 확인된 사실만 **실측**으로 표기) |

---

## 0. 핵심 진단과 S7 전 전략 권고

1. **파일 직접 경로(현재 rosbag2 대비 SSD 10만 건/s 1.34~1.35배 · 50만 건/s 1.23~1.24배):**
   - 형식·공개 계약을 전혀 바꾸지 않고도 바로 제거할 수 있는 낭비가 크다: ① `Catalog::check_protection()`의 매 레코드 전체 닫힌 파일 순회, ② `config_update` 기본 활성화로 인한 매 호출 9회+ 원자 로드·`applied`/`consumed` 직격 거짓 공유·선형 검색 3회, ③ `ActiveCall::drop`의 불필요한 `SeqCst` 풀 배리어, ④ `Entry.consumed` 미캐시 `Acquire` 로드, ⑤ `vendor/mcap` 매 청크 힙 재할당 + `HASH_BATCH_SIZE=32 KiB` 이중 복사 + 레코드당 `BTreeMap` 6회, ⑥ 매 레코드 `FileLedger::appended` `lock cmpxchg` + `Sink` `AtomicU64` + 4중 채널 탐색, ⑦ `RecordMeta` `prost` 2-pass 인코딩(표본 **실측** ~5%), ⑧ `QueuedRecord` 160 B → 72~80 B 압축.
   - 여기에 트레이드오프 결정이 필요한 **기본 `batch_records` 256(96 KB) → 1,024~2,048 + `CHUNK_TARGET_BYTES` 768 KiB~1 MiB**, **Safe Rust `AHEAD_BYTES` 4~8 MiB(`prototype.diff:189`에 넣고 미측정)**, **`max_records` 65,535+(과거 `task061-ssd` +10% 실측)**를 결합하면 형식 변경 없이도 **rosbag2 1.1배 이내**를 노릴 수 있다.
   - 50만 건/s의 구조적 하한(1.244배)은 레코드당 `.logger/meta` 메시지(+74 B, 총 377 B vs rosbag2 303 B)에서 나온다. 이를 근본 돌파하려면 청크당 `.logger/meta_batch` 1개로 묶는 `dot-logger/standard/3`(377 → ~313 B)가 필요하다.
2. **TASK-065 S7(네트워크와 여러 파일) 착수 전 중대 진단:**
   - **다중 파일(네트워크 없음)**은 `Dispatched`(`routing` + `completion` + `Arc` 복사)가 병목 본체이므로 **S7 직접 경로 확장 효과가 크다.**
   - **네트워크 포함 경로(단독 또는 파일+네트워크)**는 현재 종단 병목이 `Dispatched`가 아니라 **서버·네트워크·클라이언트 3단**에 있다: `ack_batch`의 64건당 64회 락+64회 `publish()`+64회 `Instant::now()`, `hub.rs` O(W) 선형 탐색, 레코드당 5회+ 복사·4~5회 힙 할당, `receiver.rs:175` 단일 청크 `Vec` 통복사, `transport.rs:356` `Endpoint::buffer_size(1)`, `DEFAULT_RECEIVE_RECORDS=128` 및 HTTP/2 윈도우 32 KiB.
   - **권고:** S7 시제품을 잴 때 네트워크 경로는 `PF-08`·`PF-09`·`PF-15`를 먼저(또는 함께) 정리해야 실제 처리량 상승이 나오며, S7에서는 observer-only 경로의 불필요한 `SharedPayload` 1차 복사 우회를 함께 설계하는 것이 효율적이다.

---

## 1. 전체 후보 요약표 (우선순위 · 구분)

### Track A — 형식·계약 유지 (바로 적용 가능한 낭비 제거)

| ID | 영역 | 우선순위 | 위치(파일:줄) | 핵심 원인 및 개선안 | 기대 효과(근거 구분) |
|---|---|---|---|---|---|
| PF-01 | RT 호출 | **최상** | `control/config_update.rs:94-98,225-244`, `capture/mod.rs:873-940`, `logger/writer.rs:384` | `config_update` 기본 활성으로 매 호출 9회+ atomic load, `applied`/`consumed` 직격 거짓 공유, `State::policy()` 2회+선형 검색 3회 → `WriteState` 로컬 정책 캐시 + `consumed` 64B 분리 + O(1) 채널 힌트 | 호출당 **~50~120 cycles(1채널) ~ 1,000+ cycles(100채널)** 절감 (**추정**) |
| PF-02 | RT 호출 | **최상** | `completion/mod.rs:956-969` | `ActiveCall::drop`의 `Ordering::SeqCst`(x86 `xchg` LOCK 배리어) → `Ordering::Release`로 수학적 등가 치환 (선택 2단계: Linux `membarrier`) | 모든 RT 호출당 **~20~35 cycles(~6~10 ns)** 확정 제거 (**추정**) |
| PF-03 | RT 호출 | **최상** | `capture/mod.rs:64-75,943-956,1549-1551` | 매 호출 `Entry.consumed` 미캐시 `Acquire` 로드 + `important_slots==0` 죽은 `normal` 검사 + `Entry`(80B) 미정렬 → 로컬 캐시(`rtrb` 방식) + 조건 분기 + `align(64)` | 정상 호출당 atomic load 2→0회, **~15~50 cycles** 절감 (**추정**) |
| PF-04 | 파일/이벤트 | **최상** | `storage/retention.rs:853-854,628-634`, `storage/catalog.rs:197-214` | 매 레코드마다 `Catalog::protected_bytes()`가 닫힌 파일 전체(`closed` × `events`) 순회 → `closed_bytes`/`closed_protected_bytes` 증분 캐시 + `events.is_empty()` 조기 반환 | `events` 및 장기 실행 파일 스레드 CPU **~5~15%+** 절감 (**추정**) |
| PF-05 | 파일/MCAP | **최상** | `vendor/mcap-0.26.0/src/io_utils.rs:10,73-91`, `write.rs:855-867,1723-1915` | 초당 ~1,953회 청크마다 힙 할당·성장·해제, `HASH_BATCH_SIZE=32 KiB`로 4 KiB+ 이중 복사, 레코드당 `BTreeMap` 6회 → 버퍼 재사용 + `HASH_BATCH_SIZE` 2~4 KiB + `ch<64` 배열 + 직접 LE 직렬화 | 출력 바이트 100% 동일, 파일 스레드 사용자 CPU **~5~10%** 절감 (**추정**) |
| PF-06 | 파일 쓰기 | **최상** | `storage/writer.rs:59-65,610-664`, `storage/retention.rs:800-832`, `host/direct.rs:453` | 매 레코드 `FileLedger::appended` `lock cmpxchg`, `Sink` 매 write `AtomicU64`, 채널 선형 탐색 4회·검증 2회·`open_channels` 스캔 → 청크 경계 배치 반영 + 로컬 `pos` + `append_validated(idx)` | 출력 바이트 100% 동일, 파일 스레드 CPU **~3~6%** 절감 (**추정**) |
| PF-07 | 파일 인코딩 | **상** | `storage/codec.rs:64-83`, `storage/writer.rs:619` | `RecordMeta` `prost` 2-pass(`encoded_len`+`encode_raw`) → `[u8; 96]` 1-pass 수동 varint 인코더 | 표본 비중 **~5% 실측**(`write-path/notes.md:9`), **~3~4%** 절감 (**추정**) |
| PF-08 | 네트워크 | **최상** | `adapters/remote/hub.rs:479,608,641,899,1311`, `logger/remote.rs:789-798` | `ack_batch` 64건당 64회 락+64회 `publish()`+64회 `Instant::now()`, `next_with`/`settle_ack` O(W) 선형 탐색, 버려지는 `Arc<AtomicU8>` 힙 할당, `drain` 건당 3회 락 → 일괄 락/발행 + O(1) `unsent` 커서 + `Arc` 생략 | 네트워크/서버 스레드(LTO 각 ~5.5~6 µs/rec **실측**) 락·할당 비용 절반 이하 단축 (**추정**) |
| PF-09 | 네트워크/클라 | **최상** | `adapters/remote/receiver.rs:175-177`, `dot-logger-client/src/transport.rs:356`, `adapters/remote/wire.rs:37-259,297-301`, `hub.rs:497`, `server.rs:338,491-554` | 클라이언트 단일 청크 `Vec` 통복사, `Endpoint::buffer_size(1)`, 서버 `remote`에서 `bytes` 미사용(`to_vec()` + `session`/`schema` 건당 16B `Vec` 할당 + `CopyData` 16 KiB `Vec` 할당 + `RpcService::call` path `String` 할당) | 서버·클라 건당 힙 할당 4~5→0~1건, 복사 5→2회 수준, ACK 파이프라인 대기 제거 (**추정**) |
| PF-10 | RT/링/풀 | **상** | `capture/mod.rs:34-37,975-999`, `pool/storage.rs:47-72`, `pool/mod.rs:288-329`, `completion/mod.rs:32-49,975-999` | `QueuedRecord` 160 B(불변 40 B 중복+패딩) → 72~80 B, `fill_from_iter` → `push_entire_slice`/`push`; `RawPool` `Slot`(24/32B) 64B 정렬·`% len` 나눗셈·`Important` 헛바퀴·Direct `ReturnNotice::post` CAS 제거; Dispatched `Reservation::commit` 단일 작성자 `fetch_add`→load/store | 링 엔벨로프 메모리 50%↓, 캐시라인 3→1~2, raw/Dispatched LOCK RMW·`div` 제거 (**추정**, 메모리 골든 갱신 필요) |
| PF-11 | 빌드/배치 | **상** | `Cargo.toml:1-59`, `capture/mod.rs`, `routing/mod.rs`, `host/direct.rs`, `adapters/remote/server.rs` | 크레이트 전체 `#[cold]`/`#[inline(never)]` **0건**, `#[inline]` 4건뿐 + 워크스페이스 `[profile.release]` 부재 | LTO+CGU=1 **2.2~2.7배 실측**, CGU=16 배치 민감도 **-7~12% 실측**(`task065-s6/notes.md:72-86`); 어노테이션 효과 **추정** |
| PF-12 | 복구/조회/재생 | **상** | `storage/recovery.rs:395-458,510-540,1007`, `storage/read.rs:183-241`, `query/mod.rs:583-819`, `replay/mod.rs:341-356` | `recover_inner` 청크당 CRC 3회·protobuf 디코딩 3~4회·재인코딩 2회, `NativeReader`/`Snapshot` 이중 디코딩, `Hasher::combine` 미사용, `read_frame` 무버퍼 2-syscall, `Replay::poll` 건별 `page_one` | 대용량 복구 **2.5~4배** 단축, 조회·재생 스캔 CPU·syscall 대폭 절감 (**추정**) |

### Track B — 설정 · 트레이드오프 · 형식 변경 (Human / S7 설계 결정 필요)

| ID | 영역 | 우선순위 | 위치(파일:줄) | 현재 병목과 변경안 | 기대 효과 · 트레이드오프(근거 구분) |
|---|---|---|---|---|---|
| PF-13 | 파일/배치 | **최상** | `logger/budget.rs:189,994`, `host/direct.rs:28,425,502`, `storage/retention.rs:1282-1285` | 기본 `batch_records=256`(96.5 KB)마다 강제 `flush_chunk()` + `statvfs()`(50만 건/s 초당 청크 1,953·`write` 8,151·`lseek` 4,215 **실측**, `write-path/notes.md:6`) → 기본 `batch_records` 1,024~2,048 + `CHUNK_TARGET_BYTES` 768 KiB~1 MiB 결합 | 로거 스레드 CPU **~8~15%** 절감(단독 최대 레버, **추정**). 공개 기본값("256-record batches")·저부하 배치 지연(최대 10 ms 이내) 변경 |
| PF-14 | 파일/동기화·회전 | **상** | `logger/deleter.rs:53,167-179,251`, `storage/retention.rs:1260-1270`, `logger/budget.rs:191,1002`, `host/direct.rs:316-334` | ① `AHEAD_BYTES=1 MiB` → 4~8 MiB(`prototype.diff:189`에 `"4m"` 넣고 미측정, Safe Rust), ② 매 100 ms 중복 `sync_directory()` 제거, ③ `max_records` 16,384 → 65,535+(초당 30.5→7.6회 회전; 과거 `task061-ssd` **+10% 실측**), ④ `held_since` 상태 `idle_wait=500 µs` 헛깨어남(10만 건/s 배치당 4~5회) 완화 | ①~④ 합산 전체 CPU **~10~20%**, 최대 처리량 **~5~10%** 개선 (**추정**, ahead 10~22% CPU·65K +10% **실측**). 동기화 잔여량·세그먼트 크기(6→25 MB) 트레이드오프 |
| PF-15 | 네트워크/S7 | **상** | `logger/remote.rs:334,369`, `adapters/remote/server.rs:191-196`, `routing/mod.rs:1366,1420`, `logger/budget.rs:780-783` | ① `DEFAULT_RECEIVE_RECORDS=128` 및 HTTP/2 윈도우(32/64 KiB) 상향(`PF-08` O(1) 선행 후), ② S7에서 다중 파일 직접 팬아웃 + **observer-only `SharedPayload` 중간 복사 우회**(`routing/mod.rs:1366→1420`) | 무손실 140k/s(**실측**) 천장 돌파 + 다중 파일 대폭 가속 (**추정**). `RemoteLimits::reservation` 메모리 산정 조정 필요 |
| PF-16 | 파일 형식 | **상(하한 돌파)** | `storage/writer.rs:463,639-653`, `storage/codec.rs:9-83`, `storage/read.rs:198-212` | 레코드당 `.logger/meta`(+74 B, 377 B vs rosbag2 303 B = **1.244배 실측**) → 1단계 `.logger/meta` `MessageIndex` 생략(377→361 B), 2단계 `dot-logger/standard/3` 청크당 `.logger/meta_batch` 1개(377→~313 B, 표준 MCAP 도구 호환 유지) | 2단계 기준 쓰기·CRC **~17%↓**, MCAP 호출 **50%↓**, 50만 건/s rosbag2 대비 **1.23배 → ~1.05~1.08배** 접근 (**추정**). 프로파일 v3 및 리더/복구/CLI v2·v3 병행 지원 필요 |

---

## 2. 영역별 상세 근거 (교차 검수 확인분)

### 영역 1 — RT 호출자 · 링 · 풀 (`PF-01`, `PF-02`, `PF-03`, `PF-10`)
- **`PF-01` (`config_update`):** `logger/mod.rs:1634-1640`이 설정 변경 사용 여부와 무관하게 `updates`를 활성화한다. `config_update.rs:94-98`의 `Progress { applied, cutoff, consumed }`는 24 B 비정렬 구조체로, consumer가 매 배치 `release_batch()`(`capture/mod.rs:1553`)에서 `consumed`를 `Release` store할 때마다 producer의 `Writer::try_log_at` → `core.producer()` → `applied.load(Acquire)`(`config_update.rs:225-227`)가 같은 64 B 캐시라인에서 RFO 바운싱을 겪는다. 또한 `try_record_small`(`capture/mod.rs:904-950`)은 `channels.position()` 1회 후 `classify`와 `sampled_out`(`capture/mod.rs:883-900`)이 `state.policy()`를 따로 2번 호출해 매 호출 `channels.position()` 3회 + `banks.find` + `level`/`every` atomic load 9회 이상을 수행한다. → `WriteState`에 로컬 정책 캐시를 두고 리비전 변경 시에만 갱신하며 `consumed`를 64 B 정렬 분리.
- **`PF-02` (`ActiveCall::drop`):** `completion/mod.rs:956-969`에서 `new()`와 `drop()` 모두 `Ordering::SeqCst`를 사용한다. `drop()`은 호출 중 쓰기들이 `active_calls()`(`load(SeqCst)`)에 보이도록 하는 Store-Store 순서만 필요하므로 `Ordering::Release`로 수학적 등가이며, x86-64 `xchg` 풀 배리어 1회를 모든 RT 호출에서 즉시 제거한다.
- **`PF-03` (`Entry.consumed`):** `capture/mod.rs:64-75` `Entry`(80 B, `align(64)` 없음)의 `consumed.small`/`normal`을 `record_small_inner`(`capture/mod.rs:943-956`)가 큐 여유가 충분한 정상 상태에서도 매 호출 `Acquire` 로드하며, 기본값(`important_slots == 0`, `normal_limit == small_slots`)에서도 절대 참이 될 수 없는 `normal_queued >= normal_limit` 검사를 반복한다. → `WriteState` 캐싱(`rtrb` 방식) + 조건 분기 + 64 B 정렬.
- **`PF-10` (엔벨로프 · `rtrb` · `RawPool` · Dispatched `completion`):**
  - `QueuedRecord`(`capture/mod.rs:34-37`)는 160 B(불변 상수 `session_id`/`producer_id`/`schema_id`/`schema_version` 40 B 중복, `Level` 8 B, `Option` 패딩) → crate-private 컴팩트 구조체로 72~80 B 압축. `fill_from_iter`(`capture/mod.rs:975-999`) 대신 `rtrb::Producer::push_entire_slice` + `push`.
  - `RawPool` `Slot`(`pool/storage.rs:64-72`, 24/32 B 미정렬) 64 B 정렬, `RawPool::acquire`(`pool/mod.rs:288-329`)의 `% len` 64비트 나눗셈과 `important_slots == 0` 시 `Important` 헛바퀴 제거, `ReturnNotice::post`(`pool/storage.rs:47-51`)에 `Relaxed` 선검사 추가 및 Direct(`unattended == true`)에서 생략.
  - Dispatched `completion::Reservation::commit`(`completion/mod.rs:975-999`)의 단일 작성자 `retired` 카운터 `fetch_add` → `load(Relaxed)+1`/`store(Relaxed)` 교체, `ProducerState`/`RecordSlot` 64 B 정렬.
  - 추가(중/하): `Writer::try_log_at:365` 조기 `is_closing` `Relaxed`화, `WallClock` 64 B 정렬.

### 영역 2 — 직접 쓰기 · MCAP · 파일 I/O (`PF-04`, `PF-05`, `PF-06`, `PF-07`, `PF-13`, `PF-14`, `PF-16`)
- **`PF-04` (`Catalog::check_protection`):** `retention.rs:853-854`가 매 레코드마다 `check_protection()`을 호출하고 `catalog.rs:197-214` `protected_bytes()`가 닫힌 세그먼트 전체를 매번 순회한다(4 GiB 링 256 B 기준 최대 ~660개 세그먼트). `closed_bytes`/`closed_protected_bytes` 증분 캐시와 `events.is_empty()` 조기 반환으로 O(1)화.
- **`PF-05` (`vendor/mcap`):** `io_utils.rs:10,73-91`의 `HASH_BATCH_SIZE = 32 * 1024` 때문에 AVX-512 임계치(2 KiB)를 이미 넘는 4 KiB 레코드까지 `pending`에 복사 후 `Sink.buffer`에 이중 복사된다. 또한 매 청크(50만 건/s 초당 ~1,953회)마다 `pending`, `indexes` `BTreeMap<u16, Vec<_>>`, `index_buf`, 임시 `CountingCrcWriter`가 새로 할당·성장·해제되며, 레코드 1건(유저+메타)당 `BTreeMap` 탐색이 6회 일어난다.
- **`PF-06` (`FileLedger::appended` · `Sink` · 채널 탐색):** `writer.rs:661-664`가 매 레코드마다 `AtomicU64::fetch_max(AcqRel)`(`lock cmpxchg`)을 실행하고, `writer.rs:59-65` `Sink::write`가 매 호출 `AtomicU64`를 갱신하며, `retention`/`writer`/`direct`가 동일 채널을 4회 선형 탐색·2회 검증한다.
- **`PF-07` (`codec::encode_meta`):** `codec.rs:64-83`의 9개 varint 필드를 스택 `[u8; 96]` 1-pass 인코더로 교체(`write-path/notes.md:9` 표본 기준 파일 스레드 ~5%).
- **`PF-13` (96 KB 청크 분할):** `budget.rs:189` 기본 `batch_records=256` × 377 B = 96.5 KB마다 `flush_chunk()` 및 `begin_batch()`(`retention.rs:1282-1285` `room_left = None` → `statvfs()`)가 강제된다. 64 KiB 큰 기록도 `CHUNK_TARGET_BYTES=256 KiB`(`budget.rs:994`) 때문에 3건마다 청크가 쪼개진다. 기본 `batch_records` 1,024~2,048 + `CHUNK_TARGET_BYTES` 768 KiB~1 MiB 결합이 단일 최대 레버.
- **`PF-14` (동기화·회전·헛깨어남):** `deleter.rs:53` `AHEAD_BYTES=1 MiB`가 50만 건/s에서 초당 ~188회 `fdatasync` + `jbd2` 커밋(보조 스레드 10~22% CPU **실측**)을 유발하며, `prototype.diff:189`에 `"4m"`을 넣고 미측정 상태다. `retention.rs:1260-1270` `synchronize_through`는 회전 없이도 매 100 ms `sync_directory()`를 호출한다. `budget.rs:1002` `max_records=16384`는 50만 건/s에서 초당 30.5회 회전을 유발한다(과거 `task061-ssd` 65K에서 +10% 실측). `direct.rs:316-334`는 `idle_wait=500 µs`로 10만 건/s 배치당 4~5회 헛깨어난다.
- **`PF-16` (`standard/3`):** 레코드당 `.logger/meta`(+74 B)가 rosbag2 대비 바이트 비 1.244배의 직접 원인이다.

### 영역 3 — 네트워크 · 원격 · Dispatched (`PF-08`, `PF-09`, `PF-15`)
- **`PF-08` (허브·락·선형 탐색):** `hub.rs:1311-1325` `ack_batch`가 배치 64건을 건별로 `sub.ack()` 호출해 **64회 `ledger` 락 + 64회 `sub.state` 락 + 64회 `Instant::now()` + 64회 SeqLock `publish()`**를 실행한다. `hub.rs:479` `next_with`와 `641` `settle_ack`은 매번 `VecDeque`를 O(W) 선형 탐색한다. `hub.rs:899`는 `offer_item`에서 버려지는 `Arc<AtomicU8>`을 건마다 힙 할당하고, `logger/remote.rs:789-798` `drain`은 건마다 `begin_item`/`offer_item`/`end_item`으로 `ledger` 락·`publish()` 3회를 반복한다.
- **`PF-09` (할당·복사·클라이언트):** `receiver.rs:175-177`는 이미 소유한 단일 청크 `Vec<u8>`를 새 `Vec`에 통째로 복사한 뒤 버린다. `dot-logger-client/src/transport.rs:356`은 `Endpoint::buffer_size(1)`로 `ACK_IN_FLIGHT=4`와 즉각 경합한다. 서버 `remote`는 `tonic`이 이미 끌어오는 `bytes`를 쓰지 않아 `hub.rs:497` `to_vec()`, `wire.rs:297-301` 16 B `session`/`schema` `Vec` 할당, `server.rs:338,491-554` path `String` 및 16 KiB `Vec` 할당이 건마다 누적된다.
- **`PF-15` (윈도우 · S7 전략):** `logger/remote.rs:334,369` `DEFAULT_RECEIVE_RECORDS=128`과 `server.rs:191-196` HTTP/2 스트림 32 KiB / 커넥션 64 KiB 윈도우가 무손실 한계(140k/s)를 직접 제한한다. `routing/mod.rs:1366,1420`은 observer-only(네트워크 전용) 레코드도 `SharedPayload`로 1차 복사한 뒤 `rtrb`로 2차 복사하고 즉시 drop한다. (`host.rs:1647` 매 배치 `Vec<&Delivery>` 힙 할당도 재사용 가능.)

### 영역 4 — 빌드 · 코드배치 · 복구/조회/재생 (`PF-11`, `PF-12`)
- **`PF-11` (인라이닝 · 핫/콜드 분리 · 프로파일):** `crates/` 전역에 `#[cold]`/`#[inline(never)]`가 0건이고 `#[inline]`은 `profiling.rs` 4건뿐이다. 오류·손실·거절 경로를 `#[cold] #[inline(never)]`로 분리하고 소형 핫 접근자에 `#[inline]`을 두면 비-LTO/CGU=16 배치 민감도(-7~12% 실측)를 크게 줄일 수 있다. 워크스페이스 `Cargo.toml`의 `[profile.release]` 설정 및 외부 소비처 권장안 문서화 병행.
- **`PF-12` (복구·조회·재생):** `recovery.rs:395-458` `recover_inner`가 청크 1개에 대해 `chunk_data` CRC-32를 3회, `loss_report`/`pair` protobuf 디코딩을 3~4회, `encode_meta`를 2회 반복한다. `read.rs:183-241`·`query/mod.rs:583-680`의 이중 디코딩, `recovery.rs:1007` `Hasher` 프레임당 재생성(`Hasher::combine` 미사용), `recovery.rs:510-540` `read_frame` 무버퍼 2-syscall, `replay/mod.rs:341-356` 건별 `page_one` 호출이 확인되었다.

---

## 3. 권장 실행 로드맵 (가성비 · 리스크 · S7 순서 기준)

1. **Phase 1 — 즉시 체감, 저위험·무계약변경 퀵윈 (실측 1회로 검증 가능):**
   - **파일 직접 경로:** `PF-04`(`Catalog` O(1) 캐시) + `PF-02`(`ActiveCall::drop` `Release`) + `PF-01`(`config_update` 로컬 캐시·64 B 분리) + `PF-03`(`Entry.consumed` 캐싱) + `PF-06`(`FileLedger::appended` 배치·`Sink` 로컬 pos) + `PF-07`(`encode_meta` 1-pass).
   - **네트워크(S7 선행):** `PF-09` 일부(`receiver.rs:175` 단일 청크 `Vec` 이동, `transport.rs:356` `buffer_size` 상향, `server.rs:338` path `String` 제거) + `PF-08`(`ack_batch` 단일 락/발행, `hub.rs` O(1) `unsent` 커서, 미사용 `Arc<AtomicU8>` 생략).
2. **Phase 2 — 핵심 구조·벤더 최적화 (계약 불변, 테스트 보강):**
   - `PF-05`(`vendor/mcap` 청크 버퍼 재사용 + `HASH_BATCH_SIZE` 4 KiB + `ch<64` 배열), `PF-10`(`QueuedRecord` 160→80 B + `push_entire_slice` + `RawPool` 64 B 정렬/`% len` 제거), `PF-11`(`#[cold]`/`#[inline]` 정비), `PF-09` 본체(`remote` `bytes` 도입 + `drain` 배치 `enqueue`), `PF-12`(`recover_inner` 중복 CRC/디코딩 제거).
3. **Phase 3 — Human 트레이드오프 결정 + S7 연계:**
   - **파일:** `PF-13`(기본 `batch_records` 1,024~2,048 + `CHUNK_TARGET_BYTES` 768 KiB~1 MiB) + `PF-14`(`AHEAD_BYTES` 4~8 MiB 실측 + 중복 `sync_directory` 제거 + `max_records` 65K).
   - **S7(네트워크·다중 파일):** 다중 파일 직접 팬아웃 + observer-only `SharedPayload` 우회 + `PF-15`(수신/HTTP2 윈도우 확대).
   - **하한 돌파(선택, TASK-066 판정 후 판단):** `PF-16`(`dot-logger/standard/3` 청크당 배치 메타).
