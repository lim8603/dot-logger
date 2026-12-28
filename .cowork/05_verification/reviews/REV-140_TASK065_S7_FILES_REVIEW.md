# REV-140 — TASK-065 S7 ② 여러 파일을 새 경로로 독립 리뷰

| 항목 | 내용 |
|---|---|
| 일자 / 리뷰어 | 2026-12-29 / Antigravity 독립 리뷰 세션 `61e5d617` |
| 요청 | 개발 세션 `39d84734`, Orca 메시지 `msg_00a45a15e5fa` |
| 대상 | `/home/lim8603/src/dot-logger`, `feature/task-065-s7`, `a490db81..48fa3bb6` (26개 파일, +1,366 / -402) |
| 기준 | [TASK-065](../../04_implementation/tasks/TASK-065.md) 「여러 파일 (S7 ②)」 · 「단계마다 지킬 것」 · S7 행, [ADR-020](../../03_design_artifacts/adrs/ADR-020_direct_file_path.md), [interface_contract.md §26](../../03_design_artifacts/interface_contract.md#26-파일-출력의-직접-쓰기-경로-task-065), [S7 측정 기록](../perf_runs/task065-s7-2026-12-29/notes.md) |
| 종합 판정 | **Pass** (1차 재확인 2026-12-29, `48fa3bb6..c7fa2c38`) · 기존 `RV-614` 1건 해소, 신규 0건 (다음 번호 `RV-615`) |
| 상태 | **Resolved** |

## 1. 요약정리

**제품 코드(`direct.rs`, `progress.rs`, `capture/mod.rs`, `storage/mod.rs`, `budget.rs`, `host.rs`, `logger/mod.rs`)의 출력 간 고장 격리, 사본 수 보존식과 panic 1회 정산, 다중 출력 동기화 장벽, 슬롯/원본 반환 순서, 파일별 묶음 상한, 단일 파일 불변성, 메모리 예산 및 Apple 골든 산식에서 P1 안전성·정합성 결함은 확인되지 않았다.** 측정 원자료 3종(`files.jsonl` 56행, `filesmax-ssd.jsonl` 48행, `filesmax-mem.jsonl` 16행, 총 120행) 역시 `notes.md`·`TASK-065.md`·`CHANGELOG.md`·`README.md`의 모든 수치와 일치한다.

다만 새로 추가한 다중 파일 직접 경로의 파일별 묶음 상한 시험(`tc_015_profiling.rs`의 `(WritePath::Direct, 2)`)이 **파일별 묶음 상한 검사(`ends |= output.offered >= limit`)를 제거한 변이를 검출하지 못하는 시험 결함 1건(`RV-614`, P2)**이 확인되어 **Conditional**로 판정한다.

요청한 8개 검토 축의 확인 결과는 다음과 같다.

1. **출력 간 고장·거절·동기화 격리:** 각 출력이 독립된 `Output`(`Log`, `OutputStatus`, `Option<Marks>`, `Unsynced`, `segment`, `barrier`, `offered`, `appended`, `fault`, `rejected`)을 가진다. 한 출력의 `append_next`/`flush` 실패는 `outputs[index].fault`와 `reject(index, kept, reason)`으로만 국소화되며, `IoFailure`는 해당 출력의 `status.fail()`과 `Cause::Io`, 보관 한도 거절은 `Cause::Adapter`(`io_failed` 미설정)로만 기록되고 다른 출력은 같은 묶음과 이후 묶음을 정상 기록·동기화한다. 한 출력의 `SegmentLog`가 오류로 `poisoned`가 되면 `log.fate(active_file)`이 `Fate::Lost`를 돌려주어 앞서 열린 파일에 들어가 있던 미동기화 기록이 그 출력의 `Cause::Sync`로 1회 정산되며, 건전한 출력은 자체 `synchronize` 후 `unsynced.clear()`와 `status.synced(now)`를 계속 갱신한다.
2. **사본 수 보존식과 panic 시 1회 정산:** `budget.rs:789-792`가 모든 채널에 `!r.targets.is_empty() && !r.observe`($c(r) \ge 1$)를 요구한다. 묶음 정산 시 `extra = \sum (c(r) - 1)`과 `ended[writer].failed`가 `Progress.written` 락 아래 원자적으로 합산되어 `complete = settled + extra - failed`가 언더플로 없이 성립한다. `Incomplete`·상태 표본(`over == false`)에서는 대기 기록을 1사본으로 세어 `assigned = records + extra = complete + failed + pending`, `Closed`(`over == true`)에서는 `abandon()`이 접수를 닫고 `active_calls() == 0`을 확인한 뒤 `settled`된 `count_rejected`를 `rejected.counted`부터 마저 세고 `sequence > settled`마다 `unended += c(r) - 1`과 대상 출력별 `Cause::Unconfirmed` 1회(이미 `appended_through` 이하이면 `unsynced.sub` 차감)를 기록해 `assigned = records + extra + unended = complete + failed + unknown`을 보전한다.
3. **동기화 번호(`synced`)의 보수성:** `poll_sync`는 모든 출력의 `barrier.is_none()`(`over`)이고 어느 출력도 동기화에 실패하지 않았을 때(`self.sync_ok`)만 `numbers.synchronized`를 호출한다. 한 출력이라도 `Busy`이면 대기하고, 한 출력이라도 실패하면 `sync_ok = false` 및 `handoff.sync_failed = true`가 되어 `synced`가 어느 출력보다도 앞서지 않는다. 동기화 중 새 묶음이 추가된 경우에는 `outputs.iter().all(|o| o.log.is_synchronized())`(`!log.dirty && pending.is_empty()`)일 때만 `through`를 `last_released()`로 올린다.
4. **칸과 큰 기록(`raw`) 원본의 반환 시점:** `read_batch` 클로저 안에서 `raw` 슬롯을 `InUse`로 잡은 채 대상 출력 전부에 `output.append`를 마친 뒤 `put_back`(`Submitted`)하고, 모든 출력의 `flush`·`numbers.settle`·`count_rejected`가 끝난 뒤에만 `release_batch`가 바이트·레코드 링 커밋 후 `pool.give_back`을 수행한다.
5. **파일별 묶음 상한(`Plan::batch_records`):** 제품 코드는 `output.offered += 1` 직후 `ends |= output.offered >= limit`로 `!ends`(`false`)를 반환해 `read_batch`와 작성자 순회 루프를 즉시 중단하므로 모든 출력에서 `output.offered <= Plan::batch_records`가 지켜진다. 그러나 이를 검증하는 `tc_015_profiling.rs` 다중 파일 시험에는 상한 초과가 다른 출력의 여유분과 상쇄되는 검출 누락(`RV-614`)이 있다.
6. **단일 파일 불변성:** `outputs == 1`일 때 `Routes.table`은 빈 슬라이스(힙 할당 0, `spread == 1`), `Output`은 호스트 스택(`single`), `also_for` 미호출, `direct::heap_bytes`·`WriterBudget::unrouted_bytes`·`enable_numbers(vec![1])`가 S5와 바이트 단위로 동일하며 단일 파일 골든 3종(`l1_control_1khz`, `events_telemetry`, `l1_tracing`)이 그대로 유지된다.
7. **메모리 예산과 Apple 골든:** `outputs > 1`에서 추가되는 `Vec<Output<'_>>`, `Routes.table`(`Box<[bool]>`), 출력별 `Unsynced.counts`(`FILES * writers * channels * 2`), `TargetLedger` `Arc`, `loss::Bank` 행/대상 배열이 모두 `heap_bytes`·`unrouted_bytes`·`Bank::required`에 정확히 반영되었고, `the_exact_budget_runs_and_one_byte_less_does_not`이 `outputs in [1, 2]`를 모두 검증한다. `rustc --target aarch64-apple-darwin --emit=asm`으로 교차 확인한 결과 `Option<Marks>`(64 B)·`Receiver<EventWork>`(16 B)·`io::Error`(8 B)는 Linux x86_64와 크기가 같고 `Mutex<T>`만 인라인 `+8 B` + `MUTEX_BYTES`(64 B) 차이를 보여, `explicit_three_outputs` Apple 골든(`worker +192`, `control +136`, `output_need +216 = 3 × 72`, `required +544 = 40,822,327`, `output -328 = 62,467,373`)이 정확하다.
8. **문서와 측정 원자료 정합성:** `files.jsonl`(파일 2 분기 −35 ~ −38%, 파일 4 분기 −42%, 파일 2 동시 기록 −30 ~ −32%, 피크 RSS 20~24 → 18~19 MiB) 및 `filesmax-{ssd,mem}.jsonl`(SSD 파일 2 분기 1,412·1,401 → 2,238·2,227천 건/s, 호출 p99 511~686 → 291~326 ns, 피크 RSS 31~36 → 20~22 MiB), `TASK-065.md`·`interface_contract.md` §26(`38.190 → 38.193 MB`)·`ADR-020`·`README.md`·`CHANGELOG.md`가 원자료와 일치한다.

## 2. 파일 변경표

| 변경 | 파일 | 검토 내용 |
|---|---|---|
| 수정 | [direct.rs](../../../crates/dot-logger/src/logger/host/direct.rs) | `Output`, `Routes`(`to`, `copies`, `spread`), 다중 출력 `Writing`(`write`, `reject`, `count_rejected`, `poll_sync`, `end`, `abandon`), `Books::read` 사본 집계, `heap_bytes` 다중 출력 산식 |
| 수정 | [progress.rs](../../../crates/dot-logger/src/progress.rs) | `Ending.extra` 추가, `Progress::settle(&[Ended], extra)` 및 `Progress::read`의 추가 사본 반환 |
| 수정 | [capture/mod.rs](../../../crates/dot-logger/src/capture/mod.rs), [capture/tests.rs](../../../crates/dot-logger/src/capture/tests.rs) | `enable_numbers(Vec<u32>)`, `read_batch` 조기 중단 반환값(`bool`), `each_waiting(count, ...)` |
| 수정 | [storage/mod.rs](../../../crates/dot-logger/src/storage/mod.rs) | `WriterBudget::unrouted(..., outputs, ...)`, `also_for`, `unrouted_bytes(producers, outputs)` |
| 수정 | [budget.rs](../../../crates/dot-logger/src/logger/budget.rs), [logger/mod.rs](../../../crates/dot-logger/src/logger/mod.rs), [health.rs](../../../crates/dot-logger/src/logger/health.rs), [host.rs](../../../crates/dot-logger/src/logger/host.rs), [deleter.rs](../../../crates/dot-logger/src/logger/deleter.rs) | 다중 파일 `direct` 선택 조건(`io_threads == 1`), `facade_bytes`/`unrouted_bytes` 연결, `WritePath`·`PlanWarning::DirectMemory` rustdoc, 출력별 `DiskHooks.output` 및 `fail_finish: AtomicU64` |
| 수정 | [path_tests.rs](../../../crates/dot-logger/src/logger/path_tests.rs), [tc_013_preset.rs](../../../crates/dot-logger/tests/tc_013_preset.rs), [tc_015_golden.rs](../../../crates/dot-logger/tests/tc_015_golden.rs), [tc_015_profiling.rs](../../../crates/dot-logger/tests/tc_015_profiling.rs) | 다중 파일 격리·동기화·멈춘 디스크·raw 반환·이벤트·panic·정확한 예산·`io_threads(2)` 경로 시험, `explicit_three_outputs` 골든 갱신, 다중 파일 배치 상한 프로파일링 시험 |
| 수정 / 추가 | [TASK-065.md](../../04_implementation/tasks/TASK-065.md), [ADR-020](../../03_design_artifacts/adrs/ADR-020_direct_file_path.md), [adr_registry.md](../../03_design_artifacts/adr_registry.md), [interface_contract.md](../../03_design_artifacts/interface_contract.md), [README.md](../../../README.md), [CHANGELOG.md](../../../CHANGELOG.md), [notes.md](../perf_runs/task065-s7-2026-12-29/notes.md), `files*.py` · `files*.jsonl` | S7 ② 설계·계약·성능 측정 원자료 및 공개 안내 반영 |

## 3. 타입 변경표

공개 API 시그니처·타입 모양 변경 없음(`WritePath::Direct` 및 `PlanWarning::DirectMemory` 문서 주석만 다중 파일 조건에 맞게 갱신). 내부 크레이트 타입으로 `direct::Output<'a>`·`direct::Routes`가 신설되고 `Progress` 내부 `Ending`에 `extra: u64` 필드가 추가되었다(`Follow` 열거형 전체 크기는 `Registry` 변형이 지배하므로 `Progress::required` 바이트는 불변).

## 4. 리뷰 포인트

| ID | 중요도 | 위치 | 요약 | 상태 |
|---|---|---|---|---|
| RV-614 | P2 | [tc_015_profiling.rs:98-159](../../../crates/dot-logger/tests/tc_015_profiling.rs#L98-L159), [direct.rs:649](../../../crates/dot-logger/src/logger/host/direct.rs#L649), [direct.rs:679-681](../../../crates/dot-logger/src/logger/host/direct.rs#L679-L681) | `batches_of_two_writers_keep_the_limit`의 `(WritePath::Direct, 2)` 시험에서 4건마다 두 출력이 모두 1건 이상 받아 `Counter::FileBatches`가 2씩 증가하므로, 파일별 묶음 상한(`ends |= output.offered >= limit`)을 제거해 출력 0이 상한(`2`)을 넘겨 3건씩 써도 `batches * LIMIT >= sent`가 그대로 통과함 | Resolved |

## 5. 상세 내역

### RV-614 — 다중 파일 직접 경로의 파일별 묶음 상한 시험(`batches_of_two_writers_keep_the_limit`)이 파일별 상한 제거 변이를 잡지 못함 (P2)

**[리뷰어]** 제품 코드([direct.rs:649](../../../crates/dot-logger/src/logger/host/direct.rs#L649))는 `ends |= output.offered >= limit`로 어느 한 출력이라도 `Plan::batch_records`에 도달하면 즉시 묶음을 끊어 파일별 상한을 지킨다. 그러나 이 불변식을 검증하기 위해 이번 범위에 추가된 [tc_015_profiling.rs:98-159](../../../crates/dot-logger/tests/tc_015_profiling.rs#L98-L159)의 `(WritePath::Direct, 2)` 케이스는 `direct.rs:649`의 파일별 상한 검사를 제거해도 실패하지 않는다(저장소 내 다른 다중 파일 시험도 최종 저장 건수만 확인하므로 이 변이를 잡지 못한다).

- **원인:** `(WritePath::Direct, 2)`에서 채널 `"x"`는 출력 0, `"y"`는 출력 1로만 가므로 `Routes::spread() == 2`가 되고 묶음 전체 한도 `Writing::most()`는 `LIMIT * spread = 2 * 2 = 4`(`half[writer] = 4`)가 된다. 그런데 138~142줄이 `n = 0..33`에서 `n % 4 == 3`마다 `"y"`를 보내 매 4건 창이 `[x, x, x, y]`로 구성된다. 만약 `ends |= output.offered >= limit`가 빠져 `most = 4`로만 끊기면, `write()` 한 번에 출력 0이 **3건(`> LIMIT = 2`, 상한 위반)**, 출력 1이 **1건**을 받는다. 이때 [direct.rs:679-681](../../../crates/dot-logger/src/logger/host/direct.rs#L679-L681)이 `offered > 0`인 출력마다 `Counter::FileBatches`를 1씩 더해 한 바퀴에 `FileBatches`가 `+2`(출력 1의 여유분 `2 - 1 = 1`이 출력 0의 초과분 `3 - 2 = +1`을 상쇄)가 되므로, 16바퀴(`32`) + 마지막 `[x, x]` 1바퀴(`1`)로 `batches = 33`이 나와 `batches * LIMIT >= sent`(`33 * 2 >= 66`) 단언이 그대로 통과한다.

**처리 제안:** `(WritePath::Direct, 2)`에서 채널 `"y"`(출력 1)는 그대로 선언해 `spread == 2`(`most == 4`)를 유지하되,
1. 모든 기록(66건)을 `"x"`로만 보내는 경우(출력 1의 `offered == 0`이므로 파일별 상한이 깨지면 출력 0이 4건씩 묶여 `batches = 17`, `17 * 2 = 34 < 66`으로 즉시 실패)와,
2. 두 채널을 함께 쓰되 `"y"`를 드물게(예: `n == 32` 한 번만) 보내는 경우(파일별 상한이 깨지면 `[x, x, x, x]` 16묶음 + `[x, y]` 1묶음으로 `batches = 18`, `18 * 2 = 36 < 66`으로 실패)를 검증하거나 출력별 묶음 크기를 직접 단언하도록 보강한다.

## 6. 검증 방법과 범위

- **실제로 실행한 확인:**
  - `git diff --stat/--check a490db81 48fa3bb6` (26개 파일, +1,366 / -402, 공백·형식 경고 0건).
  - `flock /tmp/dot-logger-measure.lock` 및 별도 `CARGO_TARGET_DIR` 아래 핵심 시험 직접 실행:
    - `cargo test -p dot-logger --all-features --lib direct::tests` (**10 passed, 0 failed**)
    - `cargo test -p dot-logger --all-features --lib path_tests` (**63 passed, 0 failed**)
    - `cargo test -p dot-logger --all-features --test tc_013_preset --test tc_015_golden --test tc_015_profiling` (**11 + 4 + 1 passed, 0 failed**)
  - `rustc --target x86_64-unknown-linux-gnu` 및 `rustc --target aarch64-apple-darwin`(`--emit=asm -C opt-level=2`)로 `Mutex<T>`(+8 B 인라인 + 64 B `MUTEX_BYTES`), `Receiver<EventWork>`(16 B 동일), `Option<Marks>`(64 B 동일), `std::io::Error`(8 B 동일) 크기를 컴파일 확인하고 `explicit_three_outputs`의 Linux·Apple 골든 파티션 합계 및 바이트 증분을 독립 검산.
  - 파이썬 스크립트로 `files.jsonl`(56행), `filesmax-ssd.jsonl`(48행), `filesmax-mem.jsonl`(16행) 전수 재집계(120행 모두 `ok == true`, `files.jsonl` 전 행 `refused == 0`, `notes.md`·`TASK-065.md`·`CHANGELOG.md` 모든 수치 일치 확인).
- **읽기만 한 확인:** 변경된 26개 파일 전체 diff 및 `direct.rs`(1~2,090줄 전수), `progress.rs`(1~307줄 전수), `retention.rs`(`fate`·`published_since`·`synchronize`·`finish`·`is_synchronized`), `host.rs`(`open_logs`·`facade_report`·`prove_loss_quiescent`), `loss.rs`(`Bank::required`), `logger/tests.rs`(`a_failed_publication_of_one_output_fails_the_files_side`), `/data/build/t065/s7/chk/result.txt`(로컬 16/16 통과 로그, Miri 포함).
- **미실행:** 로컬 16개 전체 게이트 전수 재실행(위 89개 핵심 단위·통합·골든·프로파일링 시험만 직접 재실행), Miri·MSRV·Windows/macOS 실기 CI 실행, 벤치마크(`files.py`·`filesmax.py`) 재측정, 서로 다른 물리 디스크에 걸친 다중 파일 측정, 다중 파일 구성의 강제 종료(`SIGKILL`) 및 장시간(1시간) 실행.

## 7. 1차 재확인 (2026-12-29, `48fa3bb6..c7fa2c38`)

- **리뷰어 / 요청:** Antigravity 독립 리뷰 세션 `61e5d617` / 개발 세션 `39d84734`(`msg_dfe9608db24b`)
- **대상:** `/home/lim8603/src/dot-logger`, `feature/task-065-s7`, `48fa3bb6..c7fa2c38` (6개 파일, +235 / -8, 제품 코드 변경 없음)
- **판정:** **Pass** (상태 **Resolved**) — `RV-614` 해소, 잔여·신규 지적 **0건** (다음 번호 `RV-615`)

| ID | 원래 심각도 | 판정 | 확인 근거 |
|---|---|---|---|
| RV-614 | P2 | **Resolved** | [tc_015_profiling.rs:124-158](../../../crates/dot-logger/tests/tc_015_profiling.rs#L124-L158)에서 `(WritePath::Direct, 2)`가 출력 1 전용 채널 `"y"`는 선언만 해 `Routes::spread() == 2`(`most == 4`)를 유지하고 66건 전부를 출력 0 채널 `"x"`로 보내도록 수정됨. 출력 1은 `offered == 0`이라 `Counter::FileBatches`를 올리지 않으므로 `direct.rs:649`의 `ends |= output.offered >= limit` 제거 변이는 66건을 4건씩 17묶음(`17 * 2 = 34 < 66`)으로 써 즉시 실패하고 제품 코드는 통과함 |

- **지적 밖 변경 확인:**
  - 다중 파일 강제 종료 검증 도구([killfiles.py](../perf_runs/task065-s7-2026-12-29/killfiles.py), [shape.py](../perf_runs/task065-s7-2026-12-29/shape.py)), 원자료([killfiles.jsonl](../perf_runs/task065-s7-2026-12-29/killfiles.jsonl) 60행), 요약([notes.md:109-111](../perf_runs/task065-s7-2026-12-29/notes.md#L109-L111)) 추가 확인.
  - `shape.py`는 S6의 `shape.py`와 바이트 단위로 동일(`diff -u` 0 B)하며, `killfiles.jsonl` 60행(`f2` 20 · `f4` 20 · `b2` 20) 독립 재집계 결과 출력 160개(출력당 최소 28,949건), 온전한 청크 기록 12,948,507건, 번호 빈틈(`holes`) 0, 첫 번호 불일치 0, 닫힌 파일 732개·쓰던 파일 160개 구조·CRC 불량(`bad`) 0으로 `notes.md` 서술과 정확히 일치함.
- **실제로 실행한 확인:** `git diff --stat/--check 48fa3bb6 c7fa2c38`(경고 0건), `diff -u`로 S6/S7 `shape.py` 일치 확인, 파이썬 스크립트로 `killfiles.jsonl` 60행 전수 재집계.
- **읽기만 한 확인:** `tc_015_profiling.rs`, `c7fa2c38` 시점의 `killfiles.py`·`shape.py`·`notes.md`, `/data/build/t065/s7/chk/result.txt`(`02:29:59` 로컬 16/16 통과) 및 `test-all.log`·`msrv-test.log`(`tc_015_profiling` 통과 기록).
- **미실행:** 개발 세션의 다중 파일 1시간 실행 측정과 겹치지 않도록 이번 재확인에서는 `cargo test` 빌드를 다시 돌리지 않음(제품 코드 무변경). 세 OS CI 및 다중 파일 1시간 실행 결과 확인은 범위 밖.
