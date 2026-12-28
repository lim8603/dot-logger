# REV-137 — TASK-065 S5 큰 기록과 이벤트 보관 독립 리뷰

| 항목 | 내용 |
|---|---|
| 일자 / 리뷰어 | 2026-12-28 / Antigravity 독립 리뷰 세션 `61e5d617` |
| 요청 | 개발 세션 `3e39b540`, Orca 메시지 `msg_cf8ebf78e0a9` |
| 대상 | `/data/build/wt-065-s5`, `feature/task-065-s5`, `6db8589e..269c3c45` (`f32c1519` 설계, `65568dcf` 구현, `269c3c45` 측정·문서) |
| 기준 | [TASK-065 S5·메모리·실패·단계별 조건](../../04_implementation/tasks/TASK-065.md), [ADR-020](../../03_design_artifacts/adrs/ADR-020_direct_file_path.md), [계약 §26](../../03_design_artifacts/interface_contract.md#26-파일-하나의-직접-쓰기-경로-task-065-s4) |
| 종합 판정 | **2차 재확인 Pass** · RV-602~603 해소 · 시험 2건 및 문서 확인, 신규 0건 (다음 번호 `RV-604`) |
| 상태 | **Resolved** |

## 1. 요약정리

**큰 기록(raw) 원위치 쓰기·반환과 이벤트 보관의 직접 경로 구현, 동시성·메모리 순서, 종료 보고, 메모리 계산, 공개 문서는 설계 및 계약과 일치하며 Miri를 포함한 실행 검증을 통과했다.** 다만 측정 기록([notes.md](../perf_runs/task065-s5-2026-12-28/notes.md))이 원자료(`raw.jsonl`)에 실제로 관측된 상위 호출 지연 최댓값(S4 48 µs, S5 85·171 µs)을 축소 기록했고 `stall.py` 실행 방식·`max-raw4k` 최대 메모리 표기가 원자료·스크립트와 어긋난다(`RV-602`, P2). 또한 `Slot::give_back`이 상태·세대 검증 전에 `profiling` 스탬프를 갱신하고 실패 시에도 반환 알림을 게시한다(`RV-603`, P3). 큰 칸이 놀 때 작은 기록 접수 한도 차이는 요청대로 Human 확인 대기 사항으로 두어 지적으로 올리지 않았다.

## 2. 파일 변경표

| 변경 | 파일 | 검토 내용 |
|---|---|---|
| 수정 | [pool/storage.rs](../../../crates/dot-logger/src/pool/storage.rs), [pool/mod.rs](../../../crates/dot-logger/src/pool/mod.rs) | `unattended` 풀의 `ReturnPending` 직접 재대여, `Shared::put_back`, `Slot::give_back`, `RawPool::loaned` |
| 수정 | [capture/mod.rs](../../../crates/dot-logger/src/capture/mod.rs), [capture/tests.rs](../../../crates/dot-logger/src/capture/tests.rs) | `Room` 기반 `read_batch`, `release_batch`의 링 자리 선반환 후 슬롯 `give_back`, `raw_waiting`, `raw_loaned`, 동시성 시험 |
| 수정 | [logger/host/direct.rs](../../../crates/dot-logger/src/logger/host/direct.rs), [logger/host.rs](../../../crates/dot-logger/src/logger/host.rs), [logger/event.rs](../../../crates/dot-logger/src/logger/event.rs) | `BATCH_BYTES`(1 MiB) · `RawSeen` 묶음 제어, `Marks::serve` 추출 및 직접 경로 이벤트 만료·응답·종료, `raw_loaned` 종료 대기 |
| 수정 | [logger/budget.rs](../../../crates/dot-logger/src/logger/budget.rs), [logger/health.rs](../../../crates/dot-logger/src/logger/health.rs) | `Direct` 선택 조건에서 raw/events 제외 해제, `facade_bytes`에 `raw_bytes`·`held_bytes` 반영, `WritePath::Direct` 문서 갱신 |
| 수정 | [logger/path_tests.rs](../../../crates/dot-logger/src/logger/path_tests.rs), [tc_013_preset.rs](../../../crates/dot-logger/tests/tc_013_preset.rs), [tc_015_golden.rs](../../../crates/dot-logger/tests/tc_015_golden.rs), [tc_015_profiling.rs](../../../crates/dot-logger/tests/tc_015_profiling.rs) | 두 경로 대조 시험 7종 추가, 메모리 격자 확장, `events_telemetry` 골든 갱신, `Dispatched` 대조 구성 전환 |
| 수정·추가 | [TASK-065.md](../../04_implementation/tasks/TASK-065.md), [계약 §26](../../03_design_artifacts/interface_contract.md#26-파일-하나의-직접-쓰기-경로-task-065-s4), [README.md](../../../README.md), [CHANGELOG.md](../../../CHANGELOG.md), [S5 측정 기록·원자료](../perf_runs/task065-s5-2026-12-28/notes.md) | S5 설계·공개 계약·변경 기록·측정 스크립트 및 원자료 |

## 3. 타입 변경표

| 타입 | 소속 파일 | 역할 및 변경 내용 |
|---|---|---|
| `Room` | [capture/mod.rs](../../../crates/dot-logger/src/capture/mod.rs#L89) | 한 배치가 소비할 남은 건수·바이트(`bytes`)·원본(`raw`) 상한을 `read_batch`로 전달 |
| `RawPool` | [pool/mod.rs](../../../crates/dot-logger/src/pool/mod.rs#L236) | `unattended: bool` 추가, `lend_returned` · `give_back` · `loaned` 메서드 추가 |
| `Slot` / `Shared` | [pool/storage.rs](../../../crates/dot-logger/src/pool/storage.rs#L80) | `acquire(..., returned)`로 `ReturnPending` 직접 재대여, `Shared::put_back`, `Slot::give_back` 추가 |
| `RawSeen` | [logger/host/direct.rs](../../../crates/dot-logger/src/logger/host/direct.rs#L167) | 직접 경로에서 작성자별 링 앞쪽 대기 원본 수(`hold`)와 검사 위치(`seen`) 추적 |
| `Marks` | [logger/event.rs](../../../crates/dot-logger/src/logger/event.rs#L177) | 공통 이벤트 요청 처리 `serve` 메서드 추출(배분·직접 경로 공유) |

## 4. 리뷰 포인트

| ID | 중요도 | 위치 | 요약 | 상태 |
|---|---|---|---|---|
| RV-602 | P2 | [notes.md](../perf_runs/task065-s5-2026-12-28/notes.md#L3), [notes.md](../perf_runs/task065-s5-2026-12-28/notes.md#L40), [notes.md](../perf_runs/task065-s5-2026-12-28/notes.md#L64), [stall.py](../perf_runs/task065-s5-2026-12-28/stall.py#L2) | 측정 기록의 호출 지연 최댓값 범위·`max-raw4k` 최대 메모리·`stall.py` 병렬 실행 서술이 원자료·스크립트와 불일치함 | Open |
| RV-603 | P3 | [pool/storage.rs](../../../crates/dot-logger/src/pool/storage.rs#L184) | `Slot::give_back`이 세대·`Queued` 상태 검증 전에 `profiling` 스탬프를 갱신하고 실패 시에도 `notice.post()`를 호출함 | Open |

## 5. 상세 내역

### RV-602 — 측정 기록의 호출 지연 최댓값·최대 메모리·실행 방식 서술이 원자료와 맞지 않는다 (P2)

**[리뷰어]** `raw.jsonl`(114행)과 `stall.jsonl`(108행), `raw.py`, `stall.py`를 전수 대조한 결과 세 가지 불일치를 확인했다.

1. **호출 지연 최댓값 축소 기록([notes.md:40](../perf_runs/task065-s5-2026-12-28/notes.md#L40)):** 문서에는 "최댓값은 두 코드 모두 회마다 크게 흔들리고(S4 2 ~ 30 µs, S5 2 ~ 71 µs)"라고 적혀 있다. 그러나 `raw.jsonl`의 `ssd-a`·`ssd-b` 48행 전체를 집계하면 실제 범위는 **S4 `2.2 ~ 48.2 µs`**(`2,173 ns` ~ `48,208 ns`, 30 µs 초과 3건: `31,869`·`36,737`·`48,208 ns`), **S5 `1.5 ~ 171.2 µs`**(`1,463 ns` ~ `171,225 ns`, 71 µs 초과 2건: `mixed ssd-a` small `85,147 ns`, `events ssd-a` small `171,225 ns`)다. TASK-065 「단계마다 지킬 것」은 호출 지연 최댓값을 나빠지면 안 되는 항목으로 관리하므로, 관측된 상위 값(`85 µs`, `171 µs`)이 빠지면 S6 재측정·판정의 기준이 왜곡된다.
2. **최대 메모리 표기 구분 누락([notes.md:64](../perf_runs/task065-s5-2026-12-28/notes.md#L64)):** 「최대 처리량과 바이트 상한」 절 끝에 "최대 메모리: raw4k 40 → 37 MiB, 이벤트의 최대 처리량 26 → 16 MiB, 나머지는 같다"고 적혀 있다. 원자료에서 `40 → 37 MiB`는 정속 `raw4k`(`ssd-a`·`ssd-b`)의 값이고, 최대 처리량 `max-raw4k`는 `max-ram` `43 → 37 MiB`, `max-ssd` `42 ~ 43 → 37 MiB`다. 정속과 최대 처리량의 수치를 구분해 적어야 원자료와 일치한다.
3. **실행 방식 서술 불일치([notes.md:3](../perf_runs/task065-s5-2026-12-28/notes.md#L3), [stall.py:2,10](../perf_runs/task065-s5-2026-12-28/stall.py#L2)):** 첫 문단이 `raw.py`·`stall.py`를 함께 묶어 "한 번에 하나씩 순서를 바꿔 가며 돌렸다"고 적었으나, `stall.py` 10줄은 `ThreadPoolExecutor(4)`로 4개씩 병렬 실행하며 같은 파일 2줄 docstring은 `"three at a time"`으로 적혀 있다.

그 외 SSD 사이클 중앙값·비율(`raw64k` 0.93·0.91, `raw4k` 0.72·0.73, `mixed` 0.82·0.80, `events` 0.64·0.64), 거절 0건, 호출 p50/p99 중앙값, `stall.jsonl` 거절 건수, `max-ram`·`max-ssd` 처리량(`sent / done_s` 기준 중앙값·최소~최대), `CHANGELOG.md`·`TASK-065.md` 요약 비율은 모두 원자료와 일치함을 확인했다.

**처리 제안:** `notes.md`의 호출 지연 최댓값 범위를 원자료 전수(`S4 2 ~ 48 µs, S5 1 ~ 171 µs`)로 정정하고, 최대 메모리에서 `raw4k` 정속(`40 → 37 MiB`)과 최대 처리량(`42 ~ 43 → 37 MiB`)을 구분하며, `notes.md`와 `stall.py`의 실행 방식(4개 병렬)을 일치시킨다.

### RV-603 — `Slot::give_back`이 상태·세대 검증 전에 `profiling` 스탬프를 갱신하고 실패 시에도 알림을 게시한다 (P3)

**[리뷰어]** `Slot::give_back`([pool/storage.rs:184-200](../../../crates/dot-logger/src/pool/storage.rs#L184))은 `identity.generation <= MAX_GENERATION`이나 슬롯이 해당 세대의 `SlotState::Queued` 상태인지 확인하지 않고 먼저 `self.leave(Section::RawInUse)`를 호출한다. 이어 `compare_exchange`가 실패해도 `notice.post()`를 호출한다.

`Shared` 가드가 슬롯을 쥔 `InUse` 상태나 이미 반환·재대여된 `ReturnPending`·`Loaned` 상태, 또는 낡은/범위 밖 세대로 `give_back`이 호출되면 `false`를 반환하면서도 현재 소유자의 `self.stamp`를 덮어쓰고 거짓 `Section::RawInUse` 샘플을 기록한다(단위 시험 `a_record_put_back_is_read_again_and_returned_once`의 실패 호출 2건이 실제로 이 경로를 실행한다). 비교 대상으로 `Slot::reclaim`([pool/storage.rs:202-215](../../../crates/dot-logger/src/pool/storage.rs#L202))은 먼저 `state(current) != SlotState::ReturnPending`이면 `false`로 돌아간 뒤 `leave()`를 호출한다. 같은 파일의 `Slot::acquire`([pool/storage.rs:118-121](../../../crates/dot-logger/src/pool/storage.rs#L118))도 `ReturnPending if returned` 분기에서 `generation == MAX_GENERATION` 은퇴나 CAS 실패 전에 `leave(Section::RawReturnPending)`를 먼저 호출한다.

**처리 제안:** `give_back`에서 `identity.generation <= MAX_GENERATION` 및 `self.control.load(Ordering::Acquire) == word(identity.generation, SlotState::Queued)`를 먼저 확인해 불일치 시 `stamp`와 `notice`를 건드리지 않고 즉시 `false`를 반환하며, `notice.post()`는 `if returned`일 때만 호출한다. `Slot::acquire`도 `generation < MAX_GENERATION`과 CAS 성공 기준으로 `RawReturnPending` 기록을 정렬한다.

## 6. 주요 항목 검토 요약 (결함 없음 확인)

- **큰 기록 상태 전이와 두 스레드 순서:** `Shared::put_back`이 `Shared`를 값으로 소비해 payload 빌림이 끝난 뒤 `Queued`를 `Release`로 게시한다. `release_batch`가 32건씩 `records.commit_all()`로 링 자리를 먼저 비운 뒤 `pool.give_back`으로 `Queued → ReturnPending`(`AcqRel`)을 게시하고, `unattended` 풀의 `acquire`가 `Acquire`/`AcqRel`로 이를 받아 세대를 올려 재대여한다. `each` 안 panic으로 `Shared::drop`이 `ReturnPending`을 게시해도 `abandon()`은 `record.receipt`/`metadata`만 읽고 원본 payload에 접근하지 않는다. Miri에서 두 핵심 시험이 통과했다.
- **묶음 시작 조건·상한·`RawSeen` 불변식:** `raw_holds`가 `limit`을 `.max(1)`로 보장해 raw 풀이 없는 작성자(`held = 0 < 1`)에서 거짓 만원이 나지 않으며 `drain()`에서도 매 `write()`마다 최소 1건이 진행되어 무한 루프가 불가능하다. `0 <= held <= seen <= ring.pending_len()`이 `due()`와 `write()`(`taken`) 전반에서 보존된다.
- **실패·panic·종료 보고:** `fault` 뒤에도 `read_batch`가 `taken`을 반환하고 `reject`·`settle`·`count_rejected` 뒤 `release_batch`가 모든 raw 슬롯을 반환한다. `manage()`는 `core.raw_loaned() == 0`까지 `Closed`를 보류하며 `lent` 플래그로 지연 반환 시 `deadline_elapsed`를 유지한다. `abandon()`과 `file_thread` `clean`에서 `marks = None`으로 대기 중인 `mark_event`에 즉시 `Closing`을 반환한다.
- **메모리 계산과 골든:** `facade_bytes`가 `raw_bytes`와 `held_bytes`를 포함하며, `events_telemetry`의 Apple 골든 기대값(`control +208`, `worker +192`, `required +472`, `total = 13539592`, `output = 8877960`)이 `MUTEX_BYTES = 64`와 `l1_control_1khz` 기준 산술과 일치함을 검산했다.
- **공개 문서 일치:** `README.md`, `CHANGELOG.md`, `계약 §26`, `TASK-065.md`, `health.rs`, `budget.rs`의 `Direct` 선택 조건, `raw_loaned` 종료 조건, 사이클 감소율이 코드·원자료와 일치한다.

## 7. 검증 방법과 범위

- **실제로 실행한 확인:**
  - `git diff --check 6db8589e 269c3c45` 통과, `65568dcf..269c3c45`가 문서·측정·CHANGELOG 변경뿐임을 확인.
  - 측정 잠금 `/tmp/dot-logger-measure.lock` 아래 별도 `CARGO_TARGET_DIR=/tmp/dot-logger-rev137-target`, Linux Rust 1.96.0에서 다음 실행 후 모두 통과:
    - `cargo fmt --check`
    - `cargo clippy --offline --locked -p dot-logger --all-features --all-targets -- -D warnings`
    - `cargo clippy --offline --locked -p dot-logger --no-default-features --all-targets -- -D warnings`
    - `cargo test --offline --locked -p dot-logger --all-features --lib -- pool:: capture:: logger::host::direct::tests logger::path_tests`
    - `cargo test --offline --locked -p dot-logger --no-default-features --lib -- pool:: capture:: logger::host::direct::tests logger::path_tests`
    - `cargo test --offline --locked -p dot-logger --all-features --test tc_013_preset --test tc_015_golden --test tc_015_profiling --test tc_013_facade` (11 · 4 · 1 · 47 passed)
  - 측정 잠금 아래 `CARGO_TARGET_DIR=/tmp/dot-logger-rev137-miri`, `nightly-2026-10-26` Miri 실행 후 모두 통과:
    - `cargo +nightly-2026-10-26 miri test --offline --locked -p dot-logger --no-default-features --lib -- a_record_put_back_is_read_again_and_returned_once originals_read_in_place_are_lent_again_after_their_room_is_free` (2 passed)
  - 파이썬으로 `raw.jsonl`(114행)과 `stall.jsonl`(108행) 전 항목을 독립 재집계해 `notes.md`·`CHANGELOG.md`·`TASK-065.md`와 대조.
- **읽기만 한 확인:** 변경된 23개 파일의 전체 diff, `pool/storage.rs`·`pool/mod.rs`·`capture/mod.rs`·`logger/host.rs`·`logger/host/direct.rs`·`logger/event.rs`·`logger/budget.rs`·`logger/mod.rs`(`mark_event`/`release_event`)·`sync.rs`의 관련 경로, `events_telemetry` Apple 골든 산술 검산.
- **미실행:** Rust 1.85, Windows·macOS 로컬 실행, 전체 테스트 스위트·외부 소비자·교차 Clippy, 세 OS CI, 성능 벤치마크 재실행. macOS 골든 기대값은 실제 macOS CI에서 최종 확인이 필요하다.

## 8. [처리담당] 조치 (2026-12-28)

- **RV-602 — 조치.** 세 항목 모두 원자료와 대조해 맞는 지적임을 확인했다. ① 최댓값을 회마다의 값으로 모두 적었다. 축소된 범위는 중앙값으로 낸 요약에서 옮긴 잘못이다. S5가 높은 회가 더 많아 글만 고치지 않고 다시 쟀다. 섞은 구성에서 1 ms마다 자고 깨는 호출자의 첫 호출 p99가 3.2 → 6.9 µs로 느려지고, 코어가 잠들지 않으면 S5가 같거나 빠르다(notes 「자고 깨는 호출자의 첫 호출」). ② 최대 메모리를 최대 처리량과 정속으로 나눠 적었다. ③ 멈춘 디스크만 넷씩 함께 돌린 것을 notes와 `stall.py`에 적었다.
- **RV-603 — 조치.** `give_back`은 세대와 `Queued`를 먼저 확인하고, 맞을 때만 시각을 남기고 CAS 성공 뒤에만 알린다. 시각은 CAS 앞에 남긴다(뒤면 다시 빌린 쪽의 시각을 덮을 수 있다. `Queued`를 떠나게 하는 것은 소비자 하나뿐이다). `acquire`의 `ReturnPending`은 CAS에 성공한 뒤에 남긴다. 시험 `a_record_put_back_is_read_again_and_returned_once`가 실패한 반환이 알림과 시각을 바꾸지 않는 것을 본다. 고치기 전에 실패하는 것은 알림 쪽만 확인했다(시각의 확인보다 먼저 멈춘다).
- 검사: 로컬 전체 검사 통과(기존 13항목 가운데 전체 시험 둘을 `dot-logger`와 나머지로 나눠 15묶음, 15 / 15). Miri로 위 시험 통과(`profiling`).

## 9. 1차 재확인 (2026-12-28, `269c3c45..7e4d8bb4`, 리뷰 세션 `61e5d617`)

**Pass (`Resolved`).** RV-602 · RV-603 해소, 신규 지적 0건이다. 다음 지적 번호는 `RV-604`다.

| 지적 | 상태 | 재확인 결과 |
|---|---|---|
| RV-602 | Resolved | ① `notes.md`의 5개 구성 × 6회 최댓값 표가 `raw.jsonl`의 48행 원자료와 반올림 기준 전부 일치함을 검산했다(`mixed` small S5 85·62·35 µs, `events` small S5 71·40·171·50 µs 포함). ② 최대 메모리가 `raw4k` 최대 처리량(`42 ~ 43 → 37 MiB`)과 정속(`40 → 37 MiB`), `events` 최대 처리량(`25 ~ 26 → 16 MiB`)과 정속(`16 ~ 17 MiB`)으로 구분되어 원자료와 일치한다. ③ `notes.md:3`과 `stall.py:2,10` 모두 멈춘 디스크 4개 병렬 실행으로 일치했다. [notes.md](../perf_runs/task065-s5-2026-12-28/notes.md) · [stall.py](../perf_runs/task065-s5-2026-12-28/stall.py#L2) |
| RV-603 | Resolved | `Slot::give_back`이 `identity.generation > MAX_GENERATION || self.control.load(Ordering::Acquire) != queued`일 때 `stamp`와 `notice`를 건드리지 않고 즉시 `false`를 반환하고, CAS 성공 시에만 `notice.post()`를 호출한다. `Queued`에서 벗어나는 주체는 단일 소비자뿐이므로 CAS 직전 `leave(Section::RawInUse)`로 재대여 스탬프 덮어쓰기도 막았다. `Slot::acquire`의 `ReturnPending` 분기도 CAS 성공 뒤에만 `leave(Section::RawReturnPending)`를 실행한다. 단위 시험 `a_record_put_back_is_read_again_and_returned_once`가 실패 반환 뒤 `!notice.pending()`과 `stamp` 불변을 단언하며 `--features profiling`과 Miri에서 모두 통과했다. [pool/storage.rs](../../../crates/dot-logger/src/pool/storage.rs#L116) · [give_back](../../../crates/dot-logger/src/pool/storage.rs#L184) |

### 추가 결론 검증 (「자고 깨는 호출자의 첫 호출」)

- **원자료 대조 일치:** `lat-sleep.jsonl`(40행, 각 20회), `lat-spin.jsonl`(48행, 각 8회), `lat-noidle.jsonl`(24행, 각 12회), `lat.jsonl`(48행, 각 8회) 전수를 파이썬으로 재집계한 결과 `notes.md`의 표와 본문 수치가 모두 원자료와 일치한다:
  - `lat-sleep.jsonl` (`mixed`): `small` p50 `0.411 → 0.290`, p99 `0.911 → 5.050`, max `13.886 → 20.948 µs`; `first` p99 `3.186 → 6.857 µs`; `second` p99 `0.792 → 0.712 µs`; S5 20회 중 p99 `< 3 µs` 8회, 나머지 12회 `4.92 ~ 6.80 µs`.
  - `lat-spin.jsonl` (`mixed`): `small` p99 `0.481 → 0.311`, max `1.718 → 1.312 µs` (`events` max `3.397 → 1.278 µs`).
  - `lat-noidle.jsonl` (`mixed`, 1 ms `sleep` 유지 + `idle_probe.sh`로 C-state만 억제): `small` p50 `0.291 → 0.175`, p99 `0.701 → 0.601`, max `2.960 → 2.409 µs` (`first` p99 `0.842 → 0.712 µs`).
  - `lat.jsonl` (`events`): `small` p99 `0.631 → 0.511`, max `15.178 → 21.154 µs`.
- **코드 및 논리 정합성:** 직접 경로의 실시간 호출(`try_log`, `try_acquire`, `try_record_raw`)은 디스크나 타 스레드 대기가 없으며, 배분 스레드가 사라져 유휴 중 깨어나는 스레드가 하나 적다는 구조 사실과 세 실험 대조(`sleep` vs `spin` vs `noidle`)가 "코어가 잠들지 않으면 S5가 같거나 빠르고, 1 ms마다 자고 깰 때 첫 호출만 느려진다"는 결론을 뒷받침한다. 식은 캐시 가설은 "본다. 캐시까지는 재지 않았다"로 추정임을 명확히 구분했다.
- **참고(지적 아님):** 본문 57줄의 코어 유휴 진입 횟수 `64,558 → 41,873`번은 별도 관측치이며 이 디렉터리의 JSONL 원자료에는 저장되어 있지 않다(핵심 결론은 위 `lat*.jsonl` 4종으로 독립 입증됨).

### 검증 범위

- **실제로 실행한 확인:**
  - `git diff --check 269c3c45 7e4d8bb4` 통과.
  - 측정 잠금 `/tmp/dot-logger-measure.lock` 아래 별도 `CARGO_TARGET_DIR=/tmp/dot-logger-rev137-target`, Linux Rust 1.96.0에서 다음 실행 후 모두 통과:
    - `cargo fmt --check`
    - `cargo clippy --offline --locked -p dot-logger --all-features --all-targets -- -D warnings`
    - `cargo clippy --offline --locked -p dot-logger --no-default-features --all-targets -- -D warnings`
    - `cargo test --offline --locked -p dot-logger --all-features --lib -- pool::storage::tests` (7 passed)
    - `cargo test --offline --locked -p dot-logger --no-default-features --lib -- pool::storage::tests` (5 passed)
    - `cargo test --offline --locked -p dot-logger --features profiling --lib -- pool::storage::tests` (7 passed)
  - 측정 잠금 아래 `CARGO_TARGET_DIR=/tmp/dot-logger-rev137-miri`, `nightly-2026-10-26` Miri 실행 후 통과:
    - `cargo +nightly-2026-10-26 miri test --offline --locked -p dot-logger --no-default-features --features profiling --lib -- a_record_put_back_is_read_again_and_returned_once` (1 passed)
  - 파이썬으로 `raw.jsonl`(최댓값 5행 × 6회), `lat-sleep.jsonl`(40행), `lat-spin.jsonl`(48행), `lat-noidle.jsonl`(24행), `lat.jsonl`(48행) 전 항목을 독립 재집계해 `notes.md`와 대조.
- **읽기만 한 확인:** `pool/storage.rs`의 `acquire`·`give_back`·단위 시험, `notes.md`, `lat.py`, `idle_probe.sh`, `rawbench.rs`, `stall.py`.
- **미실행:** Rust 1.85, Windows·macOS 로컬 실행, 전체 테스트 스위트, 세 OS CI(재확인 뒤 실행 예정), `lat.py`/`idle_probe.sh` 재실행 및 코어 C-state 카운터(`64,558 → 41,873`) 단독 재현.

## 10. 2차 재확인 (2026-12-28, `c3d334cc..3b1ef5b7`, 리뷰 세션 `61e5d617`)

**Pass (`Resolved`).** 시험 수정 2건과 Human 수락 반영 문서(ADR-020·TASK-065·README) 모두 결함 없음, 신규 지적 0건이다. 다음 지적 번호는 `RV-604`다.

- **제품 코드 무변경 확인:** `git diff --stat c3d334cc 3b1ef5b7`가 `path_tests.rs`, `ADR-020`, `TASK-065.md`, `README.md` 4개 파일뿐임을 확인했다.
- **Miri 조합 축소(`the_direct_path_needs_no_more_memory_than_the_ledger`, [path_tests.rs:741](../../../crates/dot-logger/src/logger/path_tests.rs#L741)):** 일반 실행(`!cfg!(miri)`)에서는 기존 162개 조합(`3 × 3 × 6 × 3`) 전체가 그대로 돈다. Miri 실행(`cfg!(miri)`)에서는 8개 조합(`bytes = 1`, `writers = 1`, `(slots, raw) ∈ {(1,0),(8,0),(1,1),(8,64)}`, `(channels, events) ∈ {(1,false),(1,true)}`)이 남으며, `direct`/`dispatched`, `raw` 유무, `events` 유무, 최소 칸 경계(`slots = 1`) 분기를 모두 덮는다. 실제 Miri 실행 시간이 2.16초로 줄어들면서 통과했다.
- **Windows 열린 파일 크기 조회(`half_of_the_raw_slots_make_a_batch_due`, [path_tests.rs:1354](../../../crates/dot-logger/src/logger/path_tests.rs#L1354)):** `DirEntry::metadata()`(Windows 디렉터리 엔트리 캐시) 대신 `std::fs::metadata(e.unwrap().path())`(Windows에서 파일 핸들 기반 실제 크기 조회)로 바뀌었다. `LONG` `batch_wait`·`sync_every` 아래에서 raw 2건 + small 4건 뒤 50 ms 동안 `bytes() == before` 확인, 3번째 raw 추가(`raw_slots / 2`) 뒤 `bytes() > before + 3 * 4096` 확인, 종료 후 7건 전체 보존 검증이 그대로 유지된다. `Retention::continuous(64 MiB)`에서 회전이 일어나지 않아 경로 조회 `NotFound` 경합도 없다.
- **문서 일치 확인:**
  - [README.md:302-307](../../../README.md#L302): 1 ms 주기 자고 깨는 혼합 부하의 첫 호출 p99 `6.9 µs` 대 `3.2 µs`, 코어가 잠들지 않을 때 증가 없음이 `notes.md`·`lat-sleep.jsonl`·`lat-noidle.jsonl`과 일치한다. Linux 대응 안내(`/dev/cpu_dma_latency` 유지)도 운영 권고로서 타당하다.
  - [ADR-020:39-40](../../03_design_artifacts/adrs/ADR-020_direct_file_path.md#L39) · [TASK-065.md:155,207-208](../../04_implementation/tasks/TASK-065.md#L155): 작은 칸 8·큰 칸 6(`22 → 16건`), `Preset::sensor`의 계산상 버티는 시간(`1.25 × 3 = 3.75 s` → `1.25 × 2 = 2.5 s`, `preset.rs:173` 대조 확인), 첫 호출 p99 `3.2 → 6.9 µs` 및 S6 재측정 계획이 코드·원자료와 일치한다.

### 검증 범위

- **실제로 실행한 확인:** `git diff --check c3d334cc 3b1ef5b7` 통과. 측정 잠금 `/tmp/dot-logger-measure.lock` 아래 Linux Rust 1.96.0(`CARGO_TARGET_DIR=/tmp/dot-logger-rev137-target`) 및 `nightly-2026-10-26` Miri(`CARGO_TARGET_DIR=/tmp/dot-logger-rev137-miri`)에서 다음 실행 후 모두 통과:
  - `cargo fmt --check`
  - `cargo clippy --offline --locked -p dot-logger --all-features --all-targets -- -D warnings`
  - `cargo clippy --offline --locked -p dot-logger --no-default-features --all-targets -- -D warnings`
  - `cargo test --offline --locked -p dot-logger --all-features --lib -- half_of_the_raw_slots_make_a_batch_due the_direct_path_needs_no_more_memory_than_the_ledger` (3 passed)
  - `cargo test --offline --locked -p dot-logger --no-default-features --lib -- half_of_the_raw_slots_make_a_batch_due the_direct_path_needs_no_more_memory_than_the_ledger` (3 passed)
  - `cargo +nightly-2026-10-26 miri test --offline --locked -p dot-logger --no-default-features --lib -- the_direct_path_needs_no_more_memory_than_the_ledger` (1 passed, 2.16 s)
- **읽기만 한 확인:** `c3d334cc..3b1ef5b7` 전체 diff 4개 파일, `preset.rs`의 `Preset::sensor` 산식 대조.
- **미실행:** Windows · macOS 로컬 실행, Rust 1.85, 전체 테스트 스위트. 세 OS CI run `52274044112`(`33dcca4f`)는 확인 시점 진행 중이었다(Windows `half_of_the_raw_slots_make_a_batch_due` 통과 여부는 해당 CI 결과로 최종 확인).
