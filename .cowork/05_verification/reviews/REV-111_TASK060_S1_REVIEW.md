# REV-111 — TASK-060 S1 raw 접수 한도 분리·파일 묶음 raw 보유 제한 독립 리뷰

| 항목 | 내용 |
|---|---|
| 일자 / 리뷰어 | 2026-12-22 / Antigravity (독립 리뷰 전용 세션 `0a3f4ad9`, `orca_session_id:0a3f4ad9-4eb0-451b-aa1b-a028a8f92eaa`) |
| 대상 | [요청서](REV-111_REQUEST.md), 브랜치 `feature/task-060-s1-raw-queue-batch`의 코드 `36b91239..3b437a05` (`95798bef`·`e256859e`·`3b437a05`) 및 문서 `36b91239..1bd4e0e6` (`b7f07cf6`·`1bd4e0e6`), 코어 [capture/mod.rs](../../../crates/dot-logger/src/capture/mod.rs)·[capture/tests.rs](../../../crates/dot-logger/src/capture/tests.rs)·[profiling.rs](../../../crates/dot-logger/src/profiling.rs)·[routing/mod.rs](../../../crates/dot-logger/src/routing/mod.rs), 파사드 [logger/budget.rs](../../../crates/dot-logger/src/logger/budget.rs)·[logger/host.rs](../../../crates/dot-logger/src/logger/host.rs), 시험 [tc_002_pool.rs](../../../crates/dot-logger/tests/tc_002_pool.rs)·[tc_009_telemetry.rs](../../../crates/dot-logger/tests/tc_009_telemetry.rs)·[tc_013_facade.rs](../../../crates/dot-logger/tests/tc_013_facade.rs)·[tc_015_golden.rs](../../../crates/dot-logger/tests/tc_015_golden.rs)·[tc_015_network.rs](../../../crates/dot-logger-client/tests/tc_015_network.rs)·[rt-allocation/src/tests.rs](../../../tests/rt-allocation/src/tests.rs)·[throughput/src/args.rs](../../../tests/throughput/src/args.rs), 문서 [CHANGELOG.md](../../../CHANGELOG.md)·[interface_contract.md](../../03_design_artifacts/interface_contract.md)·[TASK-060.md](../../04_implementation/tasks/TASK-060.md)·[EV-178](../verification_evidence.md#ev-178)·[runs.jsonl](../perf_runs/task060-s1-2026-12-22/runs.jsonl) |
| 종합 판정 | 최초 **Conditional** (P1 0건, P2 0건, P3 4건). 1차·2차 재확인 **Pass** — 신규·잔여 P1 0건, P2 0건, P3 0건 (§5·§6) |
| 상태 | **Closed** (2026-12-22) — RV-444~447 조치·종료 묶음 대기 수정·기존 시험 경합 수정 확인(2차 재확인 Pass, `1e1d851d`·`4dc17a02`·`1b423cef`), 브랜치 CI `51044242946` 19/19로 위임 수락 |

## 1. 요약정리

핵심 구현과 RT·동시성·메모리 안전성은 탄탄하며 **P1·P2 결함은 0건**이다.

- **접수 한도 불변조건·메모리 순서:** 입력 링 용량을 `small_slots + raw_slots`로 확장하고, `small` 기록은 `small_accepted - consumed.small < small_slots`(중요 포함)와 `normal_accepted - consumed.normal < normal_limit`로 묶으며, `raw` 기록은 대여 슬롯 수(`raw_slots`)로만 제한한다. 소비자는 `bytes.commit_all()` → `records.commit_all()` → `consumed.normal(Release)` → `consumed.small(Release)` 순으로 반납하고, `try_read`·`try_take_raw` 모두 rtrb `records.commit_all()` 이후에 `RawRecord`를 drop/반환한다. [pool/storage.rs](../../../crates/dot-logger/src/pool/storage.rs)의 `Shared::drop(Release)` → `reclaim(Acquire/AcqRel)` → `acquire(Acquire/AcqRel)` happens-before 사슬을 직접 확인해, 슬롯 재대여 시점에 이전 세대 링 칸 해제가 반드시 가시화됨을 증명했다.
- **RT 경로 비용:** 동적 할당·해제·대기·잠금·포맷팅 없음(`rt-allocation --features dot-logger/profiling` 19/19 Pass). small 경로에 `consumed.small.load(Ordering::Acquire)` 1회가 추가되고, raw 경로는 기존 `consumed.load` 1회가 제거됐다.
- **파일 묶음의 raw 보유:** 작성자별 `RawHold::limit = (raw_slots / 2 / outputs.max(1)).max(1)`으로 모든 파일 출력의 대기 배치가 쥔 한 작성자의 raw 슬롯 합계를 항상 `raw_slots / 2` 이하(`limit == 1`이면 대기 보유 0)로 묶는다. `write_batch`(정상·부분실패)·`flags.stop`·`flags.finish` 모두 `held`/`raw_full`을 초기화하며, IO 패닉은 `catch_unwind` → `drain_failed`에서 `batch.clear()` 후 `io_loop`에 복귀하지 않아 계수 어긋남이 없다.
- **메모리 계획·골든:** `input_entry_bytes`(+32 B/writer + 160 B/raw slot)와 `facade_bytes`(+8 B/writer + raw 있을 때 16 B/writer/file output)가 실제 할당과 일치한다. `tc_015_golden` 6개 구성(non-Apple·Apple) 12행과 `PROFILING_GOLDEN` 2행 모두 1바이트 단위 검산이 일치한다.
- **원자료·위생:** `runs.jsonl` 16건과 `TASK-060.md` 효과 표 숫자가 모두 일치하고, 위생(개인정보·UUID 0건) 및 `/dev/shm/t060-s1` 정리도 깨끗하다.

다만 Pass 전 정리할 **P3 4건**이 확인되었다:
- **RV-444 (P3):** [host.rs:1150-1156](../../../crates/dot-logger/src/logger/host.rs#L1150-L1156) — `struct IoTarget`의 문서 주석 2줄이 중간에 삽입된 `RawHold` 위에 잘못 붙어 있음.
- **RV-445 (P3):** [CHANGELOG.md:314-319](../../../CHANGELOG.md#L314-L319) — `Fixed` 첫 불릿이 `Producer::try_acquire`까지 small 한도 거절 대상으로 묶었으나, 실제로 small 한도 때문에 거절되던 함수는 `Producer::try_record_raw`임(`try_acquire` 거절은 바로 아래 두 번째 불릿).
- **RV-446 (P3):** [tc_013_facade.rs:2263-2326](../../../crates/dot-logger/tests/tc_013_facade.rs#L2263-L2326)·[tc_002_pool.rs:246-304](../../../crates/dot-logger/tests/tc_002_pool.rs#L246-L304) — 다중 작성자 순차·대칭 슬롯 및 `limit == 1` 위주라 비대칭 다중 작성자 교차 입력·`limit >= 2` 다중 출력/`io_threads(2)` 및 `Important` 선입 소비 뒤 `normal_consumed` 불변 경계의 시험 보강 필요.
- **RV-447 (P3):** [TASK-060.md:69-70](../../04_implementation/tasks/TASK-060.md#L69-L70) — 원인 2(host `idle_wait`) Human 결정 근거에 `x-idle100-after`의 `dot-logger-host` CPU 2.2배 증가(810 → 1,780 ms)와 20 s 단일 실행(1회) 표본 한계·거절 시점 슬롯 분포(`InUse 32.8 + ReturnPending 29.0`) 명시 필요.

| 확인 항목(요청서 §1) | 독립 결과 |
|---|---|
| §1.1 접수 한도 불변조건 | `small_accepted`/`normal_accepted`와 `consumed.small`/`consumed.normal`의 Acquire/Release 순서, `wrapping_sub` 롤오버, `try_read`의 `records.commit_all(); drop(original);` 및 `pool/storage.rs`의 `Drop(Release)→reclaim(AcqRel)→acquire(AcqRel)` 사슬 모두 검증 완료. `small_layout`도 `entry.small_slots`로 정확히 유지. |
| §1.2 RT 경로 비용 | 할당·해제·잠금·대기·포맷팅 없음. `rt-allocation --features dot-logger/profiling` 19/19 Pass. |
| §1.3 묶음의 raw 보유 | `limit = (raw_slots / 2 / outputs.max(1)).max(1)`으로 다중 작성자·다중 출력·다중 IO 스레드·라우팅 갈림 모두에서 풀 고갈 방지. 실패·패닉·종료 경로 계수 이상 없음. 단 `host.rs` `IoTarget` 주석 오위치(**RV-444**) 및 `raw_slots < 2 × outputs` 시 1건 단위 쓰기 트레이드오프(후속 의견). |
| §1.4 메모리 계획·골든 | `input_entry_bytes`·`facade_bytes`가 실제 할당과 일치. `PLAN_GOLDEN` 12행(non-Apple·Apple) 및 `PROFILING_GOLDEN` 2행 1바이트 단위 전수 검산 모두 일치. |
| §1.5 시험 | 새 시험 3개가 수정 전 결함을 실제로 잡음(EV-178). 기존 시험 5개(대체 1·삭제 1·수정 3) 모두 원래 검증 계약 유지(loan identity 보존은 `rejected_loan_is_the_same_loan_...`, telemetry·RT 할당 0 유지, 삭제 시험은 제거된 `RawRefusedQuota`·도달 불가 `RawRefusedQueue` 대상). 단 다중 작성자 교차/비대칭·`limit >= 2` 다중 출력/`io_threads > 1`·Important 선입 소비 경계 보강 필요(**RV-446**). |
| §1.6 공개 문서·원자료 | API §18.8·rustdoc·EV-178·`runs.jsonl` 16건 대조 일치, 위생 0건, `/dev/shm/t060-s1` 정리 확인. 단 `CHANGELOG.md` `try_acquire` 표기 부정확(**RV-445**)과 `TASK-060.md` 원인 2 결정 근거의 CPU 비용·1회 표본 누락(**RV-447**). |

## 2. 파일 변경표

| 구분 | 파일 | 내용 |
|---|---|---|
| 생성 | 이 리뷰 문서 | REV-111 독립 판정 및 검증 근거 |
| 수정 | [project_state.md](../../06_evolution/project_state.md) | 미처리 리뷰 및 코드리뷰 현황에 REV-111 Open 등록(세션 `0a3f4ad9`) |
| 검토 | [capture/mod.rs](../../../crates/dot-logger/src/capture/mod.rs), [capture/tests.rs](../../../crates/dot-logger/src/capture/tests.rs), [profiling.rs](../../../crates/dot-logger/src/profiling.rs), [routing/mod.rs](../../../crates/dot-logger/src/routing/mod.rs) | 입력 링 `small + raw`, `Consumed { normal, small }`, `try_read` 반납 순서, `RawRefusedQuota` 제거, `is_raw()` 항상 컴파일, rustdoc 링크 정리(`95798bef`) |
| 검토 | [logger/budget.rs](../../../crates/dot-logger/src/logger/budget.rs), [logger/host.rs](../../../crates/dot-logger/src/logger/host.rs) | `facade_bytes`의 `RawHold` 계상, `IoTarget::hold`·`raw_holds`·`raw_full` 조기 쓰기, rustdoc 갱신 |
| 검토 | [tc_002_pool.rs](../../../crates/dot-logger/tests/tc_002_pool.rs), [tc_009_telemetry.rs](../../../crates/dot-logger/tests/tc_009_telemetry.rs), [tc_013_facade.rs](../../../crates/dot-logger/tests/tc_013_facade.rs), [tc_015_golden.rs](../../../crates/dot-logger/tests/tc_015_golden.rs), [tc_015_network.rs](../../../crates/dot-logger-client/tests/tc_015_network.rs), [rt-allocation/src/tests.rs](../../../tests/rt-allocation/src/tests.rs), [throughput/src/args.rs](../../../tests/throughput/src/args.rs) | 신규 시험 3개, 기존 시험 5개 조정, `PLAN_GOLDEN`·`PROFILING_GOLDEN` 갱신 |
| 검토 | [CHANGELOG.md](../../../CHANGELOG.md), [interface_contract.md](../../03_design_artifacts/interface_contract.md), [TASK-060.md](../../04_implementation/tasks/TASK-060.md), [verification_evidence.md](../verification_evidence.md), [runs.jsonl](../perf_runs/task060-s1-2026-12-22/runs.jsonl), [run.sh](../perf_runs/task060-s1-2026-12-22/run.sh), [run2.sh](../perf_runs/task060-s1-2026-12-22/run2.sh) | 공개 변경점·API §18.8·EV-178·S1 전후 16회 원자료 대조 |

## 3. 클래스(타입) 변경표

| 크레이트·파일 | 타입 | 변경 내용 |
|---|---|---|
| `dot-logger` (`capture/mod.rs`) | `struct Consumed` (신규), `struct WriteState`, `struct ReadState`, `struct Entry`, `struct Producer`, `struct CaptureConsumer` | `Consumed { normal, small }` 도입, `small_accepted`·`small_consumed`·`small_slots` 추가, `CaptureConsumer::small_layout`을 링 용량 대신 `(entry.small_slots, entry.slot_bytes)`로 보관 |
| `dot-logger` (`logger/host.rs`) | `pub(crate) struct RawHold` (신규), `struct IoTarget` | 작성자별 배치 내 raw 보유 계수/한도 `RawHold { held, limit }` 추가, `IoTarget`에 `raw: Box<[RawHold]>`·`raw_full: bool`·`hold()` 추가 |
| `dot-logger` (`profiling.rs`) | `enum Counter` | `RawRefusedQuota` 변형 제거(`Counter::ALL` 21 → 20개, `profiling` feature 안·SemVer 대상 아님) |
| `dot-logger` (`routing/mod.rs`) | `impl Delivery` | `is_raw()`의 `#[cfg(feature = "remote")]` 제거해 파일 출력 `IoTarget::hold`에서도 사용 |

## 4. 리뷰 포인트

| ID | 중요도 | 위치·계약 | 문제 | 처리 제안 | 처리담당 판정 | 상태 |
|---|---|---|---|---|---|---|
| RV-444 | P3 | [crates/dot-logger/src/logger/host.rs:1150-1156](../../../crates/dot-logger/src/logger/host.rs#L1150-L1156) | 원래 `struct IoTarget` 위에 있던 문서 주석 2줄(`One file target served by an IO thread...`)과 `struct IoTarget` 사이에 `RawHold`·`raw_holds`가 삽입되어, `IoTarget`의 문서 주석이 `RawHold`에 잘못 붙어 있음 | `/// One file target served by an IO thread...` 2줄을 `struct IoTarget<'s, 'o>` 바로 위로 옮겨 주석 대상을 바로잡는다 | 수용 — 조치 확인 (§5) | Resolved |
| RV-445 | P3 | [CHANGELOG.md:314-319](../../../CHANGELOG.md#L314-L319) | `Fixed` 첫 불릿이 `Raw originals (Producer::try_acquire, try_record_raw) were refused with Capacity although raw slots were free`로 적혀 있으나, small 한도 때문에 거절되던 함수는 `Producer::try_record_raw`뿐이며 `try_acquire`는 raw 풀만 검사함(`try_acquire` 거절은 바로 아래 두 번째 불릿) | 첫 불릿의 함수 표기를 `Producer::try_record_raw`로 한정해 두 불릿의 거절 경로 대응을 정확히 맞춘다 | 수용 — 조치 확인 (§5) | Resolved |
| RV-446 | P3 | [crates/dot-logger/tests/tc_013_facade.rs:2263-2326](../../../crates/dot-logger/tests/tc_013_facade.rs#L2263-L2326), [crates/dot-logger/tests/tc_002_pool.rs:246-304](../../../crates/dot-logger/tests/tc_002_pool.rs#L246-L304) | ① `write_batches_never_hold_a_whole_raw_pool`의 `(3, 1)`이 동일 8슬롯·순차 루프(`32 % 4 == 0`이라 매 작성자 끝마다 배치 0건)이고 `(1, 3)`은 `limit = 1`만 실행하므로, 비대칭 다중 작성자 교차 입력(예: 8슬롯·64슬롯)과 `limit >= 2` 다중 출력/`io_threads(2)` 경계가 미검증, ② `tc_002_pool`의 혼합 시험은 Normal 소비 경로만 지나가 `Important` 선입 소비 시 `normal_consumed`가 증가하지 않음을 직접 단언하지 않음 | ① 비대칭 슬롯 작성자 교차 입력과 `outputs = 2, io_threads = 2, raw_slots = 8`(`limit = 2`) 케이스를 추가하고, ② `tc_002_pool`에서 `Important` small 기록을 먼저 넣어 소비한 뒤에도 `Normal`은 여전히 `normal_limit`으로 막히고 `Important`만 1건 더 들어감을 단언한다 | 수용 — 조치 확인 (§5) | Resolved |
| RV-447 | P3 | [.cowork/04_implementation/tasks/TASK-060.md:69-70](../../04_implementation/tasks/TASK-060.md#L69-L70) | `file-net 4,000` 남은 거절의 "원인 2로 확정" 기술에 Human 결정에 필요한 원자료 사실이 누락됨: `x-idle100-after`의 `dot-logger-host` CPU 2.2배 증가(810 → 1,780 ms), `x-idle100-after`·`x-slots96-after` 각 1회(20 s) 표본 한계, 거절 시점 슬롯 분포(`InUse 32.8 + ReturnPending 29.0 + Queued 2.2`, `x-repeat-after`의 `RawInUse` max 16.59 ms) | `TASK-060.md` 「S1 구현」에 `--idle-wait-us 100`의 `dot-logger-host` CPU 비용(810 → 1,780 ms, 2.2배), 1회 실행 표본 한계, 거절 시점 `InUse`/`ReturnPending` 분포를 함께 적어 원인 2 Human 결정 근거를 균형 있게 보완한다 | 수용 — 조치 확인 (§5) | Resolved |

### RV-444 — `host.rs` `IoTarget` 문서 주석이 `RawHold`에 잘못 부착됨

**[리뷰어]** [crates/dot-logger/src/logger/host.rs:1150-1156](../../../crates/dot-logger/src/logger/host.rs#L1150-L1156):
```rust
/// One file target served by an IO thread. The consumer and log are borrowed
/// from the host, so a panicking IO thread returns them for draining.
/// Raw originals of one writer inside one output's batch.
#[derive(Clone, Copy)]
pub(crate) struct RawHold {
```
`RawHold`와 `raw_holds()`를 삽입하면서 원래 `struct IoTarget<'s, 'o>`([#L1176](../../../crates/dot-logger/src/logger/host.rs#L1176))의 문서 주석 2줄이 그대로 `RawHold` 위에 남았다. 앞의 2줄을 `struct IoTarget<'s, 'o>` 위로 되돌린다.

**[처리담당]** 수용. 주석 2줄을 `struct IoTarget` 위로 옮겼다(`1e1d851d`).

### RV-445 — `CHANGELOG.md` `Fixed` 첫 불릿의 `Producer::try_acquire` 표기 부정확

**[리뷰어]** [CHANGELOG.md:314-319](../../../CHANGELOG.md#L314-L319)는 다음과 같이 적고 있다:
```markdown
- Raw originals (`Producer::try_acquire`, `try_record_raw`) were refused with
  `Capacity` although raw slots were free: they also counted against the
  writer's small slots, so `WriterQuota::small(4, 256).with_raw(64, ..)` could
  queue only 4 of its 64 originals before the next worker turn.
```
`Producer::try_acquire`는 `RawPool::acquire`만 검사하므로 small slots 때문에 거절된 적이 없다. raw 슬롯이 비어 있는데도 small slots 때문에 `Capacity`로 거절되던 것은 `Producer::try_record_raw`뿐이며, `try_acquire`가 거절되던 것은 바로 아래 두 번째 불릿(파일 묶음이 raw 슬롯을 쥔 경우)이다. 첫 불릿을 `Raw originals (\`Producer::try_record_raw\`)`로 고쳐 두 불릿의 원인과 함수 대응을 정확히 맞춘다.

**[처리담당]** 수용. 첫 불릿을 `Producer::try_record_raw`로 한정했다. 후속 의견 2의 40 B 내역(입력 32 + 작업자 8)도 함께 적었다(`1e1d851d`).

### RV-446 — 다중 작성자 교차·`limit >= 2` 다중 출력/`io_threads` 및 `Important` 선입 소비 경계 시험 보강

**[리뷰어]**
1. [crates/dot-logger/tests/tc_013_facade.rs:2263-2326](../../../crates/dot-logger/tests/tc_013_facade.rs#L2263-L2326)의 `write_batches_never_hold_a_whole_raw_pool`은 `(1, 1)`, `(3, 1)`, `(1, 3)`으로 전체 `Σraw_slots / 2` 버그와 `outputs` 미분할 버그를 실제로 잡는다. 다만 `(3, 1)`은 `for w in 0..writers` 순차 루프이고 모든 작성자가 같은 `RAW_SLOTS = 8`을 쓰며 `4 * 8 = 32`가 `limit = 4`의 배수라 한 작성자 종료 시점에 배치가 비어 있다. 또한 `(1, 3)`은 `limit = (8 / 2 / 3).max(1) = 1`만 실행된다. 비대칭 슬롯 작성자(예: 8슬롯·64슬롯)의 교차 입력과 `outputs = 2, io_threads = 2, raw_slots = 8`(`limit = 2`) 조합을 함께 검증하면 요청서 §1.3의 다중 작성자·다중 출력·다중 IO 스레드 경계가 빈틈없이 닫힌다.
2. [crates/dot-logger/tests/tc_002_pool.rs:246-304](../../../crates/dot-logger/tests/tc_002_pool.rs#L246-L304)의 `a_full_small_quota_and_queued_raw_originals_do_not_refuse_each_other`는 Normal 6건을 먼저 넣고 앞의 Normal 1건을 소비한 뒤 Important 1건을 추가하므로 `normal_consumed`와 `small_consumed`가 동시에 증가하는 경로만 거친다. `Important`를 먼저 넣어 소비했을 때 `small_consumed`만 증가하고 `normal_consumed`는 변하지 않아 `Normal`은 여전히 `Capacity`로 거절되고 `Important`만 1건 더 들어감을 함께 단언하면 `Consumed { normal, small }` 분리가 양방향으로 검증된다.

**[처리담당]** 수용(`1e1d851d`). ① `write_batches_never_hold_a_whole_raw_pool`을 작성자 교차 입력, 구성 5개(`[8]`·`[8,8,8]`·`[8,64]` × 출력 1, `[8]` × 출력 2 · IO 스레드 2, `[8]` × 출력 3), 작성자당 35건(4의 배수 아님)으로 바꿨다. ② `a_consumed_important_record_frees_no_normal_slot` 추가. 한도를 전체 raw 합으로 바꾼 돌연변이와 Normal 구분을 없앤 돌연변이를 각각 검출한다.
**새로 찾은 결함:** 35건으로 바꾸자 마지막 3건이 남은 채 종료가 `Incomplete`로 끝났다. 종료가 `batch_wait`를 기다리는 문제로 S1 이전(`36b91239`)에도 재현된다. 종료가 시작되면 묶음을 바로 쓰게 고치고 `shutdown_does_not_wait_for_the_batch_hold`를 추가했다(수정을 빼면 실패). 재확인 범위에 넣어 주기 바란다.

### RV-447 — `TASK-060.md` 원인 2 판정의 CPU 비용·표본 한계·슬롯 분포 보완

**[리뷰어]** [TASK-060.md:69-70](../../04_implementation/tasks/TASK-060.md#L69-L70)은 `file-net 4,000`의 남은 거절(65/48건)을 "원인 2로 확정"이라고 요약했다. [runs.jsonl](../perf_runs/task060-s1-2026-12-22/runs.jsonl) 16건과 대조하면 인용된 숫자는 모두 정확하나, Human의 원인 2(`idle_wait`) 결정에 직접 영향을 주는 세 가지 원자료 사실이 빠져 있다:
1. `x-idle100-after`에서 `dot-logger-host` 스레드 CPU가 **810 ms → 1,780 ms (+120%, 2.2배)** 증가했다(`runs.jsonl` 8·14·15번 줄).
2. `x-idle100-after`와 `x-slots96-after`는 각 **20 s 1회 실행**이다.
3. `fnet64k-4000-after`(65건 거절) 시점의 슬롯 64개 평균 분포는 `InUse 32.8 + ReturnPending 29.0 + Queued 2.2`개이고 `x-repeat-after`의 `RawInUse` 최대는 **16.59 ms**로 이미 64슬롯(= 16 ms) 예산을 채운 상태에서 host 턴 2회(`ReturnPending`·`Queued` 각 ~1.2 ms)가 얹혀 넘친 것이다.

원인 2 결정 근거의 균형과 정직성을 위해 위 CPU 비용, 1회 표본 한계, 슬롯 분포를 함께 기록한다.

**[처리담당]** 수용. `--idle-wait-us 100`과 `--raw-slots 96`을 2회씩 더 재고(각 3회) TASK-060에 host CPU(810 → 1,780~1,820 ms), 표본 수, 슬롯 분포, `RawInUse` 최대 16.6 ms를 적었다. 슬롯 96은 3회 중 1회에서 1건 거절이 나와 「슬롯만 늘려도 0」이라는 서술을 고쳤다.

### 후속 의견 (Pass를 막지 않음)

1. **다수 파일 출력·소규모 raw 풀의 1건 단위 쓰기 트레이드오프([host.rs:1171](../../../crates/dot-logger/src/logger/host.rs#L1171)):** `raw_holds`가 전체 파일 출력 수(`outputs`)로 나누기 때문에 `raw_slots < 2 × outputs`이거나(예: 16파일 출력·`raw_slots = 16`), raw 채널은 1개 출력에만 라우팅되는데 small 전용 출력이 여럿 있는 구성에서도 `limit = 1`이 되어 raw 1건마다 `write_batch`가 실행된다. 현재 API에서는 임의 작성자가 임의 채널에 쓸 수 있어 보수적 상한으로 타당하지만, 향후 16파일급 구성에서 raw 처리량이 중요해지면 출력별 라우팅 대상 채널 반영이나 `raw_slots` 산정 가이드(S1 설계의 SSD 67 ms 대비 산정 지침 포함)를 문서화할 여지가 있다.
2. **`CHANGELOG.md:305-309` 40 B 내역 명시:** `plan().required_bytes grows by 40 bytes per writer`에 `(32 bytes input, 8 bytes worker)`를 덧붙이면 이어지는 `the input part of that`이 더 분명해진다.

### 독립 실행 및 검증 경계

- **독립 실행 확인 (모두 통과):**
  - `git diff --check 36b91239..1bd4e0e6` → 공백 오류 0건.
  - `cargo +1.96.0 fmt --check` → 통과.
  - `cargo +1.96.0 clippy --workspace --all-targets --all-features -- -D warnings` 및 `cargo +1.96.0 clippy -p dot-logger --all-targets -- -D warnings` → 경고 0건.
  - `RUSTDOCFLAGS="-D warnings" cargo +1.96.0 doc --no-deps --workspace --all-features` → 경고 0건(`95798bef` 확인).
  - `cargo +1.96.0 check -p dot-logger --no-default-features` → 통과.
  - `cargo +1.96.0 test` — `capture::tests`(기본 3/3, `--features profiling` 4/4), `tc_002_capture`(16/16), `tc_002_pool`(18/18), `tc_009_telemetry`(10/10), `tc_013_facade`(44/44), `tc_015_golden`(기본 4/4, `--features profiling` 4/4), `tc_015_profiling`(`--features profiling` 1/1), `dot-logger-client` `tc_015_network::profiling_measures_every_point_of_the_network_path`(`--all-features` 1/1), `dot-logger-rt-allocation`(`--features dot-logger/profiling` 19/19), `dot-logger-network-heap`(1/1), `dot-logger-throughput`(25/25) 모두 Pass.
  - `cargo +1.85.0 test` — `capture::tests`(3/3), `tc_002_pool`(18/18), `tc_009_telemetry`(10/10), `tc_013_facade`(44/44), `tc_015_golden`(4/4) 모두 Pass.
  - `PLAN_GOLDEN` 12행(non-Apple·Apple) 및 `PROFILING_GOLDEN` 2행 1바이트 단위 수식 검산 일치.
  - `runs.jsonl` 16건 전수 파싱 대조, 원자료 위생 검사(사용자명·홈 경로·UUID 0건), `/dev/shm/t060-s1` 정리 확인.
- **미실행/미확인:** 워크스페이스 전체 시험 재실행, feature 조합 23개 행렬, Miri(EV-178 보고에 위임), Windows·macOS CI 및 Apple 실측 골든, 20 s 실험 재현 실행, 60 s 한계·SSD file-net 측정.

## 5. 1차 재확인 (2026-12-22)

대상 `74cb949a..4dc17a02`(코드·시험 `1e1d851d`, 문서·원자료·처리담당 답변 `4dc17a02`, 브랜치 `feature/task-060-s1-raw-queue-batch`). **Pass — 신규·잔여 P1 0건, P2 0건, P3 0건.** RV-444~447 4건의 해소와 함께, RV-446 시험 보강 중 발견된 종료 묶음 대기 결함 수정(`Shared::closing`)의 안전성 및 회귀 없음을 확인했다.

### 해소 확인

- **RV-444 (Resolved):** [host.rs:1175-1177](../../../crates/dot-logger/src/logger/host.rs#L1175-L1177) — `/// One file target served by an IO thread...` 2줄이 `struct IoTarget<'s, 'o>` 위로 정확히 복구됨(`1e1d851d`).
- **RV-445 (Resolved):** [CHANGELOG.md:305-327](../../../CHANGELOG.md#L305-L327) — `Fixed` 첫 불릿이 `Producer::try_record_raw`로 정확히 한정됐고, 후속 의견 2번(`40 bytes per writer (32 input, 8 worker)`) 및 신규 종료 묶음 대기 수정 불릿까지 일관되게 반영됨(`1e1d851d`).
- **RV-446 (Resolved):** [tc_013_facade.rs:2260-2343](../../../crates/dot-logger/tests/tc_013_facade.rs#L2260-L2343) `write_batches_never_hold_a_whole_raw_pool`이 5개 구성(`[8]`·`[8, 8, 8]`·`[8, 64]` × 1출력, `[8]` × 2출력·2 IO 스레드, `[8]` × 3출력)·작성자 교차 입력·35건(배치 잔여 포함)으로 확장되었고, [tc_002_pool.rs:306-336](../../../crates/dot-logger/tests/tc_002_pool.rs#L306-L336) `a_consumed_important_record_frees_no_normal_slot`이 Important 선입 소비 뒤 Normal 거절·Important 수락을 직접 단언함(`1e1d851d`).
- **RV-447 (Resolved):** [runs.jsonl](../perf_runs/task060-s1-2026-12-22/runs.jsonl) 20줄(`run3.sh`로 `x-idle100-r2/r3`·`x-slots96-r2/r3` 4건 추가, 위생 0건, `/dev/shm/t060-s1` 정리 확인)과 [TASK-060.md:71-76](../../04_implementation/tasks/TASK-060.md#L71-L76)·[EV-178](../verification_evidence.md#ev-178) 전수 대조 일치 확인(`--idle-wait-us 100` 3회 0/0/0건·host CPU 810 → 1,780~1,820 ms, `--raw-slots 96` 3회 0/1/0건 정정, 거절 시점 분포 `InUse 32.8 / ReturnPending 29.0 / Queued 2.2`, `RawInUse` max 16.0~16.6 ms).

### 추가 범위 검토 — 종료 시 파일 묶음 즉시 쓰기 (`Shared::closing`)

- **결함 원인:** 종료 시작(`control.begin_shutdown`) 뒤 host는 모든 수용 레코드의 `Written` 완료를 기다려야 `shutdown_sync`·`finish`/`stop`을 발행할 수 있는데, IO 스레드가 마지막 잔여 레코드를 `batch_wait` 동안 보유하면 `syncs`와 `flags.stop`이 모두 열리지 않아 `batch_wait > shutdown_deadline`일 때 `Incomplete`로 끝났다.
- **수정 검증([health.rs:157-158, 284](../../../crates/dot-logger/src/logger/health.rs#L157-L158), [host.rs:695, 1268](../../../crates/dot-logger/src/logger/host.rs#L695)):**
  - `begin_shutdown` 단일 진입점(`Command::Shutdown`과 `TryRecvError::Disconnected` 모두 수렴, `host.rs:689`) 직후 `config.flags.closing.store(true, Ordering::Release)`를 기록하고, IO 스레드 `io_loop`의 `due` 조건(`host.rs:1268`)에서 `flags.closing.load(Ordering::Acquire)`를 확인해 보유 배치를 즉시 `write_batch`한다.
  - `idle_sleep`(`host.rs:155-164`)은 `.fold(idle_wait, Duration::min)`으로 최대 `idle_wait`(기본 1 ms)만 대기하므로 `batch_wait`가 길어도 IO 스레드가 즉시 깨어난다. `while` 루프가 큐에 남은 레코드를 먼저 모은 뒤 `write_batch`하므로 불필요한 1건 분할도 없다.
  - `Shared`는 `Arc<Shared>` 내부이며 `Plan` 골든 불변(`tc_015_golden` 기본·`profiling`·1.85 모두 4/4 Pass), RT 경로 무영향(`rt-allocation` 19/19 Pass).
  - 회귀 시험 `shutdown_does_not_wait_for_the_batch_hold`(`tc_013_facade.rs:2345-2369`)가 `batching(256, 600 s)`·`shutdown(10 s)`으로 재현 및 통과를 검증한다.

### 1차 재확인 독립 실행 및 검증 경계

- **통과:** `git diff --check 74cb949a..4dc17a02`(0건), `cargo +1.96.0 fmt --check`, `cargo +1.96.0 clippy --workspace --all-targets --all-features -- -D warnings`(경고 0), `RUSTDOCFLAGS="-D warnings" cargo +1.96.0 doc --no-deps --workspace --all-features`(경고 0), `cargo +1.96.0 test` `tc_002_pool`(19/19)·`tc_013_facade`(45/45)·`tc_015_golden`(기본 4/4, `--features profiling` 4/4)·`logger::tests`(26/26)·`dot-logger-rt-allocation --features dot-logger/profiling`(19/19), `cargo +1.85.0 test` `tc_002_pool`(19/19)·`tc_013_facade`(45/45)·`tc_015_golden`(4/4), `runs.jsonl` 20줄 전수 대조·위생·`/dev/shm/t060-s1` 정리 확인.
- **미실행/미확인:** 워크스페이스 전체 시험 재실행·feature 23개 행렬·Miri(개발 세션 전체 회귀 및 브랜치 CI에 위임), Windows·macOS CI 및 Apple 실측 골든, 20 s 실험 재현 실행.

## 6. 2차 재확인 (2026-12-22)

대상 `804aafca..1b423cef`(커밋 `1b423cef`, 시험 파일 1곳 [switch_tests.rs:949-960](../../../crates/dot-logger/src/logger/switch_tests.rs#L949-L960)). **Pass — 신규·잔여 P1 0건, P2 0건, P3 0건.**

- **원인 및 수정 확인:** `stalled_callers_do_not_delay_the_next_caller`가 `state(c) == PENDING`만 벗어나면 곧바로 `state(c) == APPLIED`를 단언하던 기존 시험 경합을 `matches!(state(c), PENDING | COMMITTED)`로 보정했다. `COMMITTED`는 `APPLIED`로 가는 중간 상태이므로 대기 조건에 포함하는 것이 정확하며, S1 제품 코드 변경과는 무관하다.
- **같은 증상 전수 확인:** `switch_tests.rs` 내 `PENDING`/`COMMITTED`/`APPLIED` 대기 루프 전수 검색 결과, 다른 대기 루프([#L1237](../../../crates/dot-logger/src/logger/switch_tests.rs#L1237))는 이미 `state(&cell) == PENDING || state(&cell) == COMMITTED`를 사용 중으로 추가 누락 없음.
- **독립 실행 확인:** `git diff --check 804aafca..1b423cef`(0건), `cargo +1.96.0 fmt --check`, `cargo +1.96.0 clippy -p dot-logger --all-targets --all-features -- -D warnings`(경고 0), `logger::switch::tests::stalled_callers_do_not_delay_the_next_caller` `1.96.0`(1/1 Pass)·`1.85.0`(1/1 Pass).
- **미실행/미확인:** host `APPLIED` 전이 앞 인위적 5 ms 지연 주입 재현(제품 코드 수정 금지 원칙상 미실행, 개발 세션 확인 보고에 위임) 및 전체 회귀·브랜치 CI.
