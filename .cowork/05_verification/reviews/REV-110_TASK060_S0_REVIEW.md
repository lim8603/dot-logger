# REV-110 — TASK-060 S0 처리량 상한 원인 계측 독립 리뷰

| 항목 | 내용 |
|---|---|
| 일자 / 리뷰어 | 2026-12-21 / Antigravity (독립 리뷰 전용 세션 `27bca39c`, `orca_session_id:27bca39c-b9ba-4b10-8a8a-65a913d3e34c`) |
| 대상 | [요청서](REV-110_REQUEST.md), 브랜치 `feature/task-060-s0-cause`의 `8dabf91e..45c101d8` (`4fba5c3d`·`f8ab61de`·`393e3b1e`·`bcc49c0f`·`74b812b5`·`99cc81fa`·`45c101d8`), 코어 `profiling.rs`·`capture/{mod,tests}.rs`·`pool/{mod,storage}.rs`·`logger/host.rs`·`routing/mod.rs`·`adapters/remote/hub.rs`, 클라이언트 `transport.rs`·`transport_marker_tests.rs`·`tc_015_network.rs`, 하네스 `tests/throughput/src/{args,client,run,schedule}.rs`, [report.md](../perf_runs/task060-s0-2026-12-21/report.md)·[runs.jsonl](../perf_runs/task060-s0-2026-12-21/runs.jsonl), [TASK-060.md](../../04_implementation/tasks/TASK-060.md), [EV-177](../verification_evidence.md#ev-177) |
| 종합 판정 | 최초 **Conditional** (P1 0건, P2 3건, P3 2건). 1차 재확인 **Pass** — 신규·잔여 P1 0건, P2 0건, P3 0건 (§5) |
| 상태 | **Closed** (2026-12-21) — RV-439~443 조치 확인(1차 재확인 Pass, `e0bdfda8`·`c802723d`), 브랜치 CI `51044242946` 19/19로 위임 수락 |

## 1. 요약정리

`profiling` feature를 끈 기본 빌드 무영향(`#[cfg(feature = "profiling")]` 격리, MSRV 1.85.0 3종 feature 조합 컴파일, fmt·Clippy 0, `rt-allocation --features dot-logger/profiling` 19/19 할당 0), 슬롯 상태 전이(`Loaned → Queued → InUse → ReturnPending → Free`)의 `control` Acquire/Release 기반 happens-before 메모리 순서, `hub.rs`의 `!t.sent` 선행 가드 뒤 `ServerAckWait`/`ServerWindowHold` 기록, `write_batch`의 `target.batch.clear()` 포함 `BatchWrite` 범위, 원자료 위생(개인정보·경로·UUID 0건, `/dev/shm/t060-s0` 정리 완료)은 모두 탄탄하다.

다만 Pass를 막는 **P2 3건·P3 2건**이 확인되었다:
- **RV-439 (P2):** [transport.rs:742-788, 901-911, 1075-1077](../../../crates/dot-logger-client/src/transport.rs#L742-L788) — `ack_profile::SENT` 전역 `HashMap`이 `RemoteSubscription::close()`(Drop·평문 종료·오류 종료)에서 정리(`forget`)되지 않아 영구 메모리 누수가 발생하고, `sent_ns = now_ns()`를 `tokio::spawn(task)` 이후에 찍어 멀티스레드 런타임에서 `done < sent_ns` 역전(`ClientAckRpc` 0 절단) 경합이 생긴다.
- **RV-440 (P2):** [pool/mod.rs:244-248](../../../crates/dot-logger/src/pool/mod.rs#L244-L248), [pool/storage.rs:64-79](../../../crates/dot-logger/src/pool/storage.rs#L64-L79), [profiling.rs:389-393](../../../crates/dot-logger/src/profiling.rs#L389-L393) — `RawPool::metadata_bytes`가 `size_of::<Slot>() - PROFILING_BYTES`로 실제 힙 할당보다 슬롯당 8 B 적게 보고해 예약 정확성 원칙에 어긋나며, `profiling::now_ns()`의 `OnceLock::get_or_init`이 미예열 상태라 RT 첫 진입 시 동시 초기화 블로킹 및 `0 ns` 센티넬 충돌 가능성이 있다.
- **RV-441 (P2):** [report.md](../perf_runs/task060-s0-2026-12-21/report.md)·[runs.jsonl](../perf_runs/task060-s0-2026-12-21/runs.jsonl)·[TASK-060.md](../../04_implementation/tasks/TASK-060.md)·[EV-177](../verification_evidence.md#ev-177) — ① 보고서·TASK-060·EV-177은 "44회"·64 B `기준 ×3`(`915/978`)을 인용했으나 `runs.jsonl`은 **43줄**(`b64-base-1/2` 2건뿐, 첫 기준 실행 원자료 누락), ② `report.md:83`이 4 KiB 기준(`b4k-36k-base`, 실제 `dot-logger-remo` 38%) 설명에 `b4k-42k-p1-idle100`(61.2%) CPU를 혼용, ③ `runs.jsonl` 4번 줄(`a64k-fnet-q4-bw1-2000`, `RawRefusedCompletion: 1`) 누락 및 하네스 선택(대기열 4)·20 s 소표본 한계와 제품 결함 경계 보완 필요.
- **RV-442 (P3):** [profiling.rs:230-250](../../../crates/dot-logger/src/profiling.rs#L230-L250) — `Timing::quantile_ns`가 마지막 버킷(`i = 31`, `BUCKETS = 32`)을 `if i + 1 >= 64`로 검사해 4.29초(`2^32 - 1` ns) 초과 지연에서 `quantile_ns(1.0)`조차 실제 `max_ns`보다 작게 잘린다.
- **RV-443 (P3):** [tc_015_network.rs:620-666](../../../crates/dot-logger-client/tests/tc_015_network.rs#L620-L666), [tests/throughput/src/{args,run}.rs](../../../tests/throughput/src/args.rs) — K14 시험에서 0 하한으로 둔 11개 항목 중 8개(`TargetQueue`·`BatchHold`·`BatchWrite`·`FileBatches`·`FileBatchRecords`·`RawRefusedQuota/Queue/Completion`)가 전체 시험 스위트 어디에서도 `>= 1` 검증되지 않으며, 하네스 전역 `AtomicUsize`(`RAW_SLOTS`/`RAW_QUEUE`) 및 `as usize` 캐스트 정리 필요.

| 확인 항목(요청서 §1) | 독립 결과 |
|---|---|
| §1.1 기본 빌드 무영향·RT 안전성 | `profiling` 비활성 시 모든 계측 필드·시계·함수가 `#[cfg(feature = "profiling")]`로 제외됨(MSRV 1.85.0 기본·`--no-default-features`·`--all-features` 확인). 활성 시 `Slot` 전이는 `control`의 `AcqRel`/`Release`/`Acquire`로 정렬되어 data race 없으며 `rt-allocation --features dot-logger/profiling` 19/19 할당 0 Pass. 단 `now_ns()` `OnceLock` 미예열 및 `0 ns` 센티넬 충돌(**RV-440**), 거절 경로 `pool.snapshot()` O(N) 스캔 주의(후속 의견). |
| §1.2 메모리 계획(`PROFILING_BYTES`) | `RawPool::metadata_bytes`가 `size_of::<Slot>() - 8`을 반환해 `profiling` 활성 시 실제 힙이 계획보다 슬롯당 8 B 초과한다. 골든 시험(`tc_015_golden`) 통과를 위해 핵심 예약 함수를 의도적으로 축소하는 것은 예약 정확성 원칙과 어긋나므로 보완 필요(**RV-440**). |
| §1.3 계측 정확성·원자료 대조 | `RawLoaned..ReturnPending`, `DispatchHold`, `TargetQueue`, `BatchHold`/`BatchWrite`, `ServerSendWait`/`ServerAckWait`/`ServerWindowHold` 경계는 코드 경로와 일치. 반면 client `ack_profile`에 `close()` 미정리 누수·`spawn` 후 `sent_ns` 역전 경합(**RV-439**), `Timing::quantile_ns` 31번 버킷 상한 버그(**RV-442**), 원자료 43줄 vs 보고서 44회·CPU 61% 출처 혼용·`RawRefusedCompletion` 1건 누락(**RV-441**) 확인. |
| §1.4 판정의 정직성 | `report.md` §7에 20 s·1~3회·하네스 선택(대기열 4) 한계를 솔직히 적었으나, `TASK-060.md` 요약·결론 표에서는 하네스 설정(4칸)과 제품 구조 함정(`with_raw`가 `small_slots` 공유) 및 단기 소표본 경계가 흐려져 있음(**RV-441**). |
| §1.5 하네스·K14 시험 | 새 플래그 5종 기본값 불변(`raw_slots=64`, `raw_queue=4`, `client_threads=1`, `idle_wait_us=None`, `batch_wait_ms=None`) 및 단위 시험 25/25 Pass 확인. K14 시험의 0 하한 자체는 소형·net-only 구성상 타당하나 미검증 8개 계측 지점의 보완 시험과 전역 `AtomicUsize`·`as usize` 정리 필요(**RV-443**). |

## 2. 파일 변경표

| 구분 | 파일 | 내용 |
|---|---|---|
| 생성 | 이 리뷰 문서 | REV-110 독립 판정 및 검증 근거 |
| 수정 | [project_state.md](../../06_evolution/project_state.md) | 미처리 리뷰 및 코드리뷰 현황에 REV-110 Open 등록(세션 `27bca39c`) |
| 검토 | [profiling.rs](../../../crates/dot-logger/src/profiling.rs), [pool/storage.rs](../../../crates/dot-logger/src/pool/storage.rs), [pool/mod.rs](../../../crates/dot-logger/src/pool/mod.rs), [capture/mod.rs](../../../crates/dot-logger/src/capture/mod.rs), [capture/tests.rs](../../../crates/dot-logger/src/capture/tests.rs), [routing/mod.rs](../../../crates/dot-logger/src/routing/mod.rs), [logger/host.rs](../../../crates/dot-logger/src/logger/host.rs), [adapters/remote/hub.rs](../../../crates/dot-logger/src/adapters/remote/hub.rs) | 코어 `profiling` 섹션 16개·카운터 11개·log2 히스토그램·`now_ns()`·슬롯 도장·거절 분류·`PROFILING_BYTES` |
| 검토 | [transport.rs](../../../crates/dot-logger-client/src/transport.rs), [transport_marker_tests.rs](../../../crates/dot-logger-client/src/transport_marker_tests.rs), [tc_015_network.rs](../../../crates/dot-logger-client/tests/tc_015_network.rs) | 클라이언트 `ack_profile` 모듈·ACK 주기 계측·K14 시험 하한 조정 |
| 검토 | [tests/throughput/src/{args,client,run,schedule}.rs](../../../tests/throughput/src/args.rs) | 실험용 플래그 5종, 섹션 분위수 JSON 출력, 단위 시험 |
| 검토 | [report.md](../perf_runs/task060-s0-2026-12-21/report.md), [runs.jsonl](../perf_runs/task060-s0-2026-12-21/runs.jsonl), [TASK-060.md](../../04_implementation/tasks/TASK-060.md), [EV-177](../verification_evidence.md#ev-177) | S0 실험 원자료 43건 전수 대조 및 보고서 판정 검토 |

## 3. 클래스(타입) 변경표

| 크레이트·파일 | 타입 | 변경 내용 |
|---|---|---|
| `dot-logger` (`profiling.rs`) | `enum Section`, `enum Counter`, `struct Timing`, `struct Slot` | `Section` 9→25개(+16), `Counter` 10→21개(+11), `BUCKETS = 32` log2 히스토그램 필드 `Timing::buckets` 및 `Timing::quantile_ns()`, `record()`, `now_ns()` 추가(`profiling` feature 안, SemVer 대상 아님) |
| `dot-logger` (`pool/storage.rs`) | `struct Slot` | `#[cfg(feature = "profiling")] stamp: AtomicU64` 및 `PROFILING_BYTES` 추가 |
| `dot-logger` (`adapters/remote/hub.rs`) | `struct Transfer` | `#[cfg(feature = "profiling")] queued_ns: u64`, `sent_ns: u64` 추가 |
| `dot-logger-client` (`transport.rs`) | `struct RemoteSubscription`, `mod ack_profile::{Stamps, Sent}` | `#[cfg(feature = "profiling")] prof: ack_profile::Stamps` 및 전역 `SENT` 맵 기반 ACK RPC 주기 계측 추가 |
| `dot-logger-throughput` (`args.rs`) | `struct Config` | `idle_wait_us`, `batch_wait_ms`, `raw_slots`, `raw_queue`, `client_threads` 필드 추가 |

## 4. 리뷰 포인트

| ID | 중요도 | 위치·계약 | 문제 | 처리 제안 | 처리담당 판정 | 상태 |
|---|---|---|---|---|---|---|
| RV-439 | P2 | [transport.rs:742-788, 901-911, 1075-1077](../../../crates/dot-logger-client/src/transport.rs#L742-L788) | ① `ack_profile::SENT` 전역 맵이 `end()`에서만 `forget()`되고 `RemoteSubscription::close()`(Drop·평문·오류 종료)에서 미정리되어 영구 메모리 누수 발생, ② `sent_ns = now_ns()`를 `tokio::spawn(task)` 뒤에 찍어 멀티스레드 런타임에서 `done < sent_ns` 역전(`ClientAckRpc == 0` 절단) 경합 발생 | ① `RemoteSubscription::close()`에서 `self.in_flight`의 모든 `rpc.id()`를 `ack_profile::forget()`으로 정리(재연결/드롭 시 `SENT` 미누수 단위 시험 추가), ② `sent_ns = now_ns()`를 `tokio::spawn(task)` 직전에 측정해 `ack_profile::sent()`로 전달한다 | 수용 — 조치 확인 (§5) | Resolved |
| RV-440 | P2 | [pool/mod.rs:244-248](../../../crates/dot-logger/src/pool/mod.rs#L244-L248), [pool/storage.rs:64-79](../../../crates/dot-logger/src/pool/storage.rs#L64-L79), [profiling.rs:389-393](../../../crates/dot-logger/src/profiling.rs#L389-L393) | ① `RawPool::metadata_bytes`가 `size_of::<Slot>() - PROFILING_BYTES`로 의도적 언더카운트(실제 힙 > 계획, 슬롯당 +8 B)를 만들어 예약 정확성 원칙에 어긋남, ② `profiling::now_ns()`의 `OnceLock::get_or_init`이 미예열 상태라 RT 첫 진입 시 동시 초기화 블로킹 및 최초 `0 ns` 센티넬 충돌 가능 | ① `metadata_bytes`는 실제 `size_of::<Slot>()`을 반환하고 `tc_015_golden`에서 `profiling` 활성 시 기대값 보정 또는 `#[cfg(not(feature = "profiling"))]` 가드(또는 스탬프를 `Slot` 밖 계측 영역으로 분리해 정책 명시), ② `RawPool::new()`/`Logger::start()`에서 `now_ns()`를 1회 예열하고 `now_ns()`가 최소 `1`을 반환(`max(1)`)하도록 보장한다 | 수용 — 조치 확인 (§5) | Resolved |
| RV-441 | P2 | [report.md:33, 47-55, 62, 83](../../../.cowork/05_verification/perf_runs/task060-s0-2026-12-21/report.md#L33), [runs.jsonl](../../../.cowork/05_verification/perf_runs/task060-s0-2026-12-21/runs.jsonl), [TASK-060.md:33-36](../../04_implementation/tasks/TASK-060.md#L33-L36), [EV-177](../verification_evidence.md#ev-177) | ① 보고서·TASK-060·EV-177은 "44회"·64 B `기준 ×3`(`915/978`)을 적었으나 `runs.jsonl`은 43줄(`b64-base-1/2` 2건뿐), ② `report.md:83`이 4 KiB 기준(`b4k-36k-base`, 실제 CPU 38%) 설명에 `b4k-42k-p1-idle100`(61.2%) 수치를 혼용, ③ `a64k-fnet-q4-bw1-2000`의 `RawRefusedCompletion: 1` 누락 및 `TASK-060.md` 요약의 하네스 선택(4칸)·20 s 소표본 경계 흐림 | ① 43회로 정정하고 `b64` 기준 표를 원자료 2건(`1,066/1,137`·`1,178/1,263`)에 맞추거나 누락 1건을 원자료에 보완, ② `report.md:83`의 4 KiB 기준 CPU(38%)와 42 k/s + P1 + idle100(61%)을 구분, ③ `a64k-fnet-q4-bw1-2000`(`RawRefusedCompletion: 1`)을 표에 반영하고 `TASK-060.md` 요약에 하네스 선택(`small` 4칸) vs 제품 구조 함정(`with_raw`) 및 20 s 소표본 한계를 분리 명시한다 | 수용 — 조치 확인 (§5) | Resolved |
| RV-442 | P3 | [profiling.rs:230-250](../../../crates/dot-logger/src/profiling.rs#L230-L250) | `Timing::quantile_ns`가 `BUCKETS = 32`의 마지막 버킷(`i = 31`, `>= 2^31 ns`)을 `if i + 1 >= 64`로 검사해 4.29초(`2^32 - 1` ns) 초과 지연에서 `quantile_ns(1.0)`조차 실제 `max_ns`보다 작은 4.29초로 잘라 버림(`max_ns == 0`이면 1 반환) | `i + 1 >= BUCKETS`일 때 `upper = u64::MAX`로 두어 `max_ns` 상한을 유지하고 `self.max_ns`가 0일 때 `0`을 반환하게 고치며 5 s 샘플 단위 시험을 추가한다 | 수용 — 조치 확인 (§5) | Resolved |
| RV-443 | P3 | [tc_015_network.rs:620-666](../../../crates/dot-logger-client/tests/tc_015_network.rs#L620-L666), [tests/throughput/src/args.rs:186-210](../../../tests/throughput/src/args.rs#L186-L210), [run.rs:24-27](../../../tests/throughput/src/run.rs#L24-L27) | ① K14 시험에서 0 하한으로 둔 11개 항목 중 8개(`TargetQueue`·`BatchHold`·`BatchWrite`·`FileBatches`·`FileBatchRecords`·`RawRefusedQuota/Queue/Completion`)가 전체 시험 스위트 어디에서도 `>= 1` 검증되지 않음, ② 하네스 `RAW_SLOTS`/`RAW_QUEUE`가 전역 `AtomicUsize`이고 `as usize` 캐스트 사용 | ① 파일+raw 경로(및 `RawRefused*` 3종)를 통과해 위 8개 계측 지점이 `>= 1` 증가함을 검증하는 시험을 추가하고, ② `run.rs`의 `quota(class, cfg)`로 명시 전달해 전역 `AtomicUsize`를 없애며 `args.rs`에 `usize::try_from`을 사용한다 | 수용 — 조치 확인 (§5) | Resolved |

### RV-439 — `ack_profile::SENT` 전역 맵 영구 누수 및 `spawn` 후 `sent_ns` 시각 역전 경합

**[리뷰어]**
1. [crates/dot-logger-client/src/transport.rs:742-788](../../../crates/dot-logger-client/src/transport.rs#L742-L788)의 `ack_profile::SENT`는 프로세스 전역 `static Mutex<Option<HashMap<tokio::task::Id, Sent>>>`이다. 그런데 `ack_profile::forget(rpc.id())` 호출은 마커 구독의 `End` 프레임 경로([#L1090-L1091](../../../crates/dot-logger-client/src/transport.rs#L1090-L1091))에만 있고, `Drop`·`unknown()`·`after_end()`가 호출하는 `RemoteSubscription::close()`([#L901-L911](../../../crates/dot-logger-client/src/transport.rs#L901-L911))는 `self.in_flight`를 `forget()`하지 않는다. 평문 구독이나 오류 종료·구독 재연결이 발생하면 완료되지 않았거나 미회수된 `AckRpc`의 `Sent`와 `Arc<AtomicU64>`가 전역 맵에 영구 잔류한다. `close()`에서 `self.in_flight`의 모든 `rpc.id()`를 `forget()`으로 정리해야 한다.
2. [transport.rs:1075-1077](../../../crates/dot-logger-client/src/transport.rs#L1075-L1077):
```rust
let rpc = tokio::spawn(task);
#[cfg(feature = "profiling")]
ack_profile::sent(rpc.id(), self.prof.queued_ns, &done_ns);
```
`tokio::spawn(task)` 직후 멀티스레드 런타임(`--client-threads 2` 등)에서 `task`가 다른 워커 스레드에서 `ack_profile::sent()`보다 먼저 끝나 `task_done.store(now_ns(), Release)`를 완료하면 `done < sent_ns`가 되어 `ClientAckRpc = done.saturating_sub(sent.sent_ns)`가 `0`으로 절단된다. `sent_ns = now_ns()`는 `tokio::spawn(task)` **직전**에 찍어 `sent()`로 넘겨야 한다.

**[처리담당]** ① `close()`가 `in_flight`의 모든 RPC 도장을 `forget`하도록 고쳐 Drop·평문 종료·오류 종료 모두 전역 맵에 남지 않는다. ② `sent_ns`를 `tokio::spawn` 직전에 찍어 `sent()`에 넘긴다(완료가 송신보다 앞설 수 없음). 시험 `closing_a_subscription_forgets_the_stamps_of_its_ack_rpcs`(close·unknown·drop 3경로)는 수정 전 `close forgets the stamps` 단언으로 실패했고 수정 뒤 통과한다. 커밋 `e0bdfda8`.

### RV-440 — `RawPool::metadata_bytes` 의도적 언더카운트 및 RT 경로 `OnceLock` 미예열

**[리뷰어]**
1. [crates/dot-logger/src/pool/mod.rs:244-248](../../../crates/dot-logger/src/pool/mod.rs#L244-L248)에서 `Slot`에 `stamp: AtomicU64`(+8 B)를 추가한 뒤 `metadata_bytes`에서 `- storage::PROFILING_BYTES`로 빼 버렸다. 이로 인해 `profiling`을 켜면 `RawPool` 실제 힙 할당(`Box<[Slot]>`)이 `Plan.required_bytes`보다 슬롯당 8 B 커져 "예약 ≥ 실제 힙" 원칙과 어긋난다(`tc_015_golden`의 `--all-features` 실패를 피하기 위해 핵심 예산 함수를 축소한 형태). `metadata_bytes`는 실제 `size_of::<Slot>()`을 반환하고 `tc_015_golden`에서 `profiling` 활성 시 기대값을 보정(또는 `#[cfg(not(feature = "profiling"))]`으로 정확 바이트 비교 가드)하거나, 스탬프를 `Slot` 밖 계측 전용 저장소로 분리하고 예외 원칙을 명시해야 한다.
2. [crates/dot-logger/src/profiling.rs:389-393](../../../crates/dot-logger/src/profiling.rs#L389-L393)의 `now_ns()`는 `static EPOCH: OnceLock<Instant>`을 지연 초기화한다. `RawPool::new()`·`Logger::start()`에서 미리 1회 예열하지 않으면, RT 스레드의 최초 `try_acquire()`가 호스트/네트워크 스레드와 동시에 `now_ns()`에 진입할 때 `OnceLock` 내부 동기화로 블로킹될 수 있다. 또한 `EPOCH` 초기화 직후 같은 clock tick에서 `elapsed().as_nanos() == 0`을 반환하면 `transport.rs`의 `0 = none` 센티넬(`done == 0`, `frame_ns != 0`)과 충돌한다. `now_ns()`를 시작 경로에서 예열하고 반환값을 `>= 1`로 보장한다.

**[처리담당]** ① 단순한 쪽을 택했다: `PROFILING_BYTES` 차감을 없애 `metadata_bytes`가 실제 `size_of::<Slot>()`을 계상하게 하고, `tc_015_golden`에 `profiling` 전용 기대값 표(`PROFILING_GOLDEN`, raw 슬롯이 있는 2건)를 두었다. 도장을 `Slot` 밖 별도 할당으로 빼면 그 할당도 계획에 넣어야 해서 구조만 늘어난다. Apple 줄은 기록이 없어 그 2건은 Apple+profiling에서 건너뛴다(CI 확인 대상). ② `now_ns()`는 `RawPool::new`에서 `warm()`으로 미리 시작하고 항상 1 이상을 돌려준다(0은 「도장 없음」 전용). 시험 `the_stamp_clock_never_runs_backwards`에 1 이상 단언 추가. 커밋 `e0bdfda8`.

### RV-441 — S0 원자료(`runs.jsonl`) vs 보고서(`report.md`·`TASK-060.md`·`EV-177`) 불일치 3건 및 판정 경계 보완

**[리뷰어]**
1. **원자료 누락 / 횟수 불일치:** [report.md:33](../../../.cowork/05_verification/perf_runs/task060-s0-2026-12-21/report.md#L33)·[TASK-060.md:33](../../04_implementation/tasks/TASK-060.md#L33)·[EV-177](../verification_evidence.md#ev-177) 모두 실험 **"44회"**를 기록하고 [report.md:62](../../../.cowork/05_verification/perf_runs/task060-s0-2026-12-21/report.md#L62) 표에 64 B `기준 ×3`(`915 / 978 · 1,066 / 1,137 · 1,178 / 1,263`)을 적었으나, 실제 [runs.jsonl](../../../.cowork/05_verification/perf_runs/task060-s0-2026-12-21/runs.jsonl)은 **43줄**이며 `b64-base-1`(`1,066/1,137`)·`b64-base-2`(`1,178/1,263`) 2건만 존재한다(`915/978` 실행 원자료 누락). 원자료와 보고서 수치를 일치시킨다.
2. **CPU 61% 출처 혼용:** [report.md:83](../../../.cowork/05_verification/perf_runs/task060-s0-2026-12-21/report.md#L83)은 4 KiB 기준(`b4k-36k-base`, 2.1 ms 순환)을 설명하면서 `dot-logger-remo 스레드 CPU 12.2 s/20 s ≈ 61%`를 적었으나, 원자료 대조 결과 `b4k-36k-base`/`base2`의 `dot-logger-remo` CPU는 **7.58~7.67 s / 20 s (38%)**이고, **12.24 s (61.2%)**는 **`b4k-42k-p1-idle100`** 실행의 수치다. 기준(38%)과 42 k/s + P1 + idle100(61%)을 구분해 적는다.
3. **누락된 실패 행 및 판정 정직성:** `runs.jsonl` 4번 줄 `a64k-fnet-q4-bw1-2000`(`--batch-wait-ms 1`, 2,000/s)에서 `lossless: false`, **`RawRefusedCompletion: 1`**(`completion_capacity: 1`)이 발생했으나 `report.md` file-net 표에서 빠졌다. 또한 `TASK-060.md:35`의 **「로거 net 64 KiB — 확정」**은 하네스가 `WriterQuota::small(4, 256).with_raw(64, ...)`로 `small` 대기열을 4칸 둔 선택이 직접 트리거다(`report.md` §7에는 "하네스 선택"을 명시했으나 `TASK-060.md` 요약은 이를 흐림). `TASK-060.md` 요약에 ① 하네스 선택(4칸) vs 제품 구조 함정(`with_raw`가 `small_slots`를 `normal_limit`으로 공유), ② 20 s 단기·1~3회 소표본 한계를 분명히 구분해 적는다.

**[처리담당]** 원자료를 되찾았다: 915/978 실행은 같은 이름 파일에 남아 있어 `runs.jsonl`에 `b64-base-0`으로 추가했다(기록 44줄이 되어 「44회」가 맞다. 실행은 45회이고 가장 먼저 한 64 B 기준 실행 1회는 같은 파일 이름으로 덮어써져 원자료가 없으며 표에 넣지 않았고 그 사실을 보고서에 적었다). 4 KiB CPU는 기준 36 k/s 38%, 42 k/s+P1 47%, 42 k/s+P1+idle100 61%로 구분해 report.md·TASK-060에 적었다. `a64k-fnet-q4-bw1-2000`(`RawRefusedCompletion` 1)은 file-net 표에 추가했다. TASK-060 「S0 결과」에 대기열 4가 하네스 선택이고 제품 구조는 `with_raw`가 `small` 슬롯 수를 공유한다는 점, 20 s·조건당 1~3회·이분 탐색 없음을 분리해 적었다. EV-177도 맞췄다. 문서 커밋은 별도(이 문서와 함께).

### RV-442 — `Timing::quantile_ns` 마지막 버킷(`i = 31`) 상한 절단 버그

**[리뷰어]** [crates/dot-logger/src/profiling.rs:230-250](../../../crates/dot-logger/src/profiling.rs#L230-L250)에서 `BUCKETS`는 `32`이고 `bucket(ns)`는 `2^31 ns` 이상 모든 지연을 마지막 버킷 `i = 31`에 넣는다. 그런데 `quantile_ns`는 `let upper = if i + 1 >= 64 { u64::MAX } else { (1u64 << (i + 1)) - 1 };`으로 분기해 `i = 31`에서 `upper = 4_294_967_295` ns(약 4.29초)가 된다. 따라서 5초 타임아웃(`max_ns = 5_000_000_000`)처럼 4.29초를 넘는 샘플은 `quantile_ns(1.0)`조차 실제 `max_ns`보다 작은 4.29초로 잘려 "Upper bound ... capped at the longest run" 계약을 어긴다. 조건을 `if i + 1 >= BUCKETS { u64::MAX }`로 고치고 `max_ns == 0`이면 `0`을 반환하게 정리한다.

**[처리담당]** `i + 1 >= BUCKETS`일 때 상한을 `u64::MAX`로 두고 `max_ns`로만 자르며, `max_ns`가 0이면 0을 돌려준다. 시험 `the_last_bucket_keeps_runs_beyond_its_nominal_bound`(5 s)는 수정 전 `4294967295 != 5000000000`으로 실패했고 수정 뒤 통과한다. 커밋 `e0bdfda8`.

### RV-443 — K14 미검증 계측 지점 8개 보완 시험 및 하네스 전역 상태·캐스트 정리

**[리뷰어]**
1. [crates/dot-logger-client/tests/tc_015_network.rs:620-666](../../../crates/dot-logger-client/tests/tc_015_network.rs#L620-L666)에서 소형·네트워크 전용 실행이므로 raw/파일/거절 11개 항목의 하한을 0으로 둔 것은 그 시험 구성상 타당하다. 그러나 결과적으로 `TargetQueue`, `BatchHold`, `BatchWrite`, `FileBatches`, `FileBatchRecords`, `RawRefusedQuota`, `RawRefusedQueue`, `RawRefusedCompletion` 8개 계측 지점은 워크스페이스 전체 시험 어디에서도 `>= 1` 검증이 되지 않는다. 파일+raw 경로 및 `RawRefused*` 거절 경로를 검증하는 단위/통합 시험을 추가해 계측 회귀를 막는다.
2. [tests/throughput/src/run.rs:24-27](../../../tests/throughput/src/run.rs#L24-L27)의 `RAW_SLOTS`·`RAW_QUEUE`는 전역 `AtomicUsize`로 선언되어 `quota(class)`가 암묵적 전역 상태에 의존한다. `quota(class, cfg)`로 명시 인자를 전달해 전역 상태를 제거하고, [args.rs:188-192](../../../tests/throughput/src/args.rs#L188-L192)의 `as usize`를 `usize::try_from`으로 바꿔 32비트 절단을 막는다.

**[처리담당]** ① 시험 추가: `tc_015_profiling`(파일 출력 50건 → `FileBatches`·`FileBatchRecords`=50·`TargetQueue`=50·`BatchHold`·`BatchWrite` 배치당 1건), `tc_002_pool::raw_refusals_are_counted_by_the_limit_or_the_full_queue`(`RawRefusedQuota`, 중요 기록으로 `RawRefusedQueue`). `RawRefusedCompletion`은 완료표 창이 안 풀려야 나는데 이 층에서 만들 수 없고 실험에서 1건 본 것이 전부라 시험을 두지 않는다(근거: 해당 계수는 한 줄 `add`이고 같은 모양의 두 형제가 시험됨). ② `RAW_SLOTS`/`RAW_QUEUE` 전역을 없애 `Schedule`의 필드로 `quota(class, schedule)`에 명시 전달하고, `args.rs`의 `as usize`는 `usize::try_from` 기반 `count()`로 바꿨다. 커밋 `e0bdfda8`.

### 후속 의견 (Pass를 막지 않음)

- **`count_acquire_refusal` O(N) 스캔 주의([capture/mod.rs:1131-1146](../../../crates/dot-logger/src/capture/mod.rs#L1131-L1146)):** `profiling` 활성 시 RT `try_acquire` 거절마다 `pool.snapshot()`(전체 슬롯 O(N) `Acquire` 로드 순회)과 전역 `AtomicU64::fetch_add` 5회가 실행된다. 기본 빌드 무영향이고 활성 시에도 할당·잠금이 없음을 `rt-allocation --features dot-logger/profiling`으로 확인했으나, 대량 거절 측정 시 RT 거절 지연이 슬롯 수 N에 비례해 커질 수 있음을 함수 주석이나 `profiling.rs` 문서에 남기면 좋다.

### 독립 실행 및 검증 경계

- **독립 실행 확인 (모두 통과):**
  - `git diff --check 8dabf91e..feature/task-060-s0-cause` → 공백 오류 0건.
  - `cargo +1.96.0 fmt --all --check` → 통과.
  - `cargo +1.96.0 clippy --workspace --all-targets --all-features --locked -- -D warnings` 및 `cargo +1.96.0 clippy -p dot-logger --all-targets --locked -- -D warnings` → 경고 0건.
  - `cargo +1.85.0 check --workspace --all-targets --all-features --locked`, `cargo +1.85.0 check -p dot-logger --all-targets --locked`, `cargo +1.85.0 check -p dot-logger-client --no-default-features --all-targets --locked` → MSRV 1.85.0 3종 컴파일 통과.
  - `cargo +1.96.0 test --locked -p dot-logger --all-features --test tc_015_golden --test tc_004_storage` → 4/4 + 26/26 Pass.
  - `cargo +1.96.0 test --locked -p dot-logger-rt-allocation --all-features` (20/20 Pass) 및 `--features dot-logger/profiling` (19/19 Pass — RT 경로 할당 0 확인).
  - `cargo +1.96.0 test --locked -p dot-logger-network-heap --all-features` (1/1 Pass) 및 `--features dot-logger/profiling` (1/1 Pass).
  - 신규 단위·K14 시험: `profiling::tests`(4/4), `pool::storage::tests`(7/7), `capture::tests::acquire_refusals`(1/1), `ack_profile::tests`(2/2), `dot-logger-throughput`(25/25), `tc_015_network::profiling_measures_every_point_of_the_network_path`(1/1) 모두 Pass.
  - 원자료 `runs.jsonl` 43건 전수 파싱 대조, 위생 검사(사용자명·홈 경로·내부 IP·UUID 0건), `/dev/shm/t060-s0` 정리 확인.
- **미실행/미확인:** 워크스페이스 전체 1,084건 재실행(1.96.0·1.85.0), feature 행렬 23/23, rustdoc, Miri, Windows·macOS CI, 20 s 실험 재현 실행 및 SSD file-net 측정(EV-177 및 후속 CI에 위임).

## 5. 1차 재확인 (2026-12-21)

대상 `3d1115ea..c802723d`(코드 `e0bdfda8`, 문서·처리담당 답변 `c802723d`, 브랜치 `feature/task-060-s0-cause`). **Pass — 신규·잔여 P1 0건, P2 0건, P3 0건.** RV-439~443 5건의 해소와 회귀 없음을 확인했다.

### 해소 확인

- **RV-439 (Resolved):** [transport.rs:925-930](../../../crates/dot-logger-client/src/transport.rs#L925-L930) `RemoteSubscription::close()`에서 `self.in_flight`의 모든 `rpc.id()`를 `ack_profile::forget()`으로 정리하고, [#L1094-L1100](../../../crates/dot-logger-client/src/transport.rs#L1094-L1100)에서 `sent_ns = now_ns()`를 `tokio::spawn(task)` 직전에 측정해 전달한다. 단위 시험 `closing_a_subscription_forgets_the_stamps_of_its_ack_rpcs` Pass 확인.
- **RV-440 (Resolved):** [pool/mod.rs:244-251](../../../crates/dot-logger/src/pool/mod.rs#L244-L251)에서 `PROFILING_BYTES` 차감을 제거해 `metadata_bytes`가 실제 `size_of::<Slot>()`을 정직하게 반환하고 `RawPool::new()`에서 `profiling::warm()`을 호출하며, [profiling.rs:396-408](../../../crates/dot-logger/src/profiling.rs#L396-L408)에서 `now_ns()`가 `.max(1)`을 보장한다. [tc_015_golden.rs:254-287](../../../crates/dot-logger/tests/tc_015_golden.rs#L254-L287) `PROFILING_GOLDEN` 2건 반영 및 기본/`--all-features` 양쪽 골든 4/4 Pass 확인. (`macOS+profiling`에서 raw 슬롯 포함 2건 건너뜀은 기본 빌드에서 6/6·`profiling`에서도 나머지 4건이 검증되고 예약 정확성 원칙을 지키는 합리적 트레이드오프로 수용; 추후 macOS CI 로그 확보 시 Apple 줄 보강 가능.)
- **RV-441 (Resolved):** [runs.jsonl](../perf_runs/task060-s0-2026-12-21/runs.jsonl) 44줄(`b64-base-0` `915/978`·`sw 357.1 µs`·`cyc 1,098.5 µs`·`lag 528.7 µs` 복구, 위생 0건) 일치 확인. [report.md](../perf_runs/task060-s0-2026-12-21/report.md)에 45회 실행 중 44회 기록 사유, 4 KiB `dot-logger-remo` CPU(36 k/s 38%·42 k/s+P1 47%·42 k/s+P1+idle100 61%), `a64k-fnet-q4-bw1-2000`(`RawRefusedCompletion: 1`) 행이 정확히 반영됐고, [TASK-060.md](../../04_implementation/tasks/TASK-060.md) 요약에 하네스 선택(4칸) vs 제품 `with_raw` 구조와 20 s 1~3회 표본 한계가 분리 명시됐다.
- **RV-442 (Resolved):** [profiling.rs:248-255](../../../crates/dot-logger/src/profiling.rs#L248-L255) `if i + 1 >= BUCKETS { u64::MAX }` 및 `upper.min(self.max_ns)` 수정, `the_last_bucket_keeps_runs_beyond_its_nominal_bound`(5 s 및 0 ns) Pass 확인.
- **RV-443 (Resolved):** [tc_015_profiling.rs](../../../crates/dot-logger/tests/tc_015_profiling.rs)(파일 50건 → `TargetQueue`·`BatchHold`·`BatchWrite`·`FileBatches`·`FileBatchRecords`) 및 [tc_002_pool.rs:636-680](../../../crates/dot-logger/tests/tc_002_pool.rs#L636-L680)(`RawRefusedQuota`·`RawRefusedQueue`) Pass 확인(`RawRefusedCompletion` 미시험은 한 줄 `add` + 형제 2종 시험 + 실험 1건 실측 근거로 수용). [tests/throughput/src/run.rs](../../../tests/throughput/src/run.rs)·[schedule.rs](../../../tests/throughput/src/schedule.rs)에서 전역 `RAW_SLOTS`/`RAW_QUEUE` 제거 및 [args.rs](../../../tests/throughput/src/args.rs) `usize::try_from` 기반 `count()` 반영 확인.

### 1차 재확인 독립 실행

- **통과:** `git diff --check 3d1115ea..c802723d`(0건), `cargo +1.96.0 fmt --all --check`, `cargo +1.96.0 clippy --workspace --all-targets --all-features --locked -- -D warnings`(경고 0), `tc_002_pool`(18/18)·`tc_015_golden`(`--all-features` 4/4 및 `--no-default-features` 4/4)·`tc_015_profiling`(1/1)·`closing_a_subscription_forgets_the_stamps_of_its_ack_rpcs`(1/1)·`profiling::tests`(5/5)·`dot-logger-throughput`(25/25), `cargo +1.85.0 check --workspace --all-targets --all-features --locked`, `runs.jsonl` 44줄 전수 검증 및 위생 확인.
- **미실행:** 워크스페이스 전체 1,087건 재실행(EV-177 1.96.0/1.85.0 각 1,087 Pass 및 브랜치 CI에 위임), feature 행렬 23/23, Windows·macOS CI, Miri.
