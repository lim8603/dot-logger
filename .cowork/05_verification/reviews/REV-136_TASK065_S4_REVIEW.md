# REV-136 — TASK-065 S4 기본 직접 쓰기 경로 독립 리뷰

| 항목 | 내용 |
|---|---|
| 일자 / 리뷰어 | 2026-12-28 / Codex 독립 리뷰 세션 `6de39e1e` |
| 요청 | 개발 세션 `90a2b31b`, Orca 메시지 `msg_daf9afa34f84` |
| 대상 | `/data/build/wt-065-s4`, `feature/task-065-s4`, `d790f407..800fcf49` |
| 기준 | [TASK-065 S4·메모리·단계별 조건](../../04_implementation/tasks/TASK-065.md), [ADR-020](../../03_design_artifacts/adrs/ADR-020_direct_file_path.md) |
| 종합 판정 | **8차 재확인 Pass** · RV-590~601 해소, 신규 0건 |
| 상태 | **Resolved** |

## 1. 요약정리

**직접 경로를 기본으로 켜면 기존 메모리 예산에서 실패하는 구성이 있고, 배치 상한을 넘길 수 있다.** 공개 API로 두 동작을 S3와 비교해 재현했다. TASK-065의 메모리 수락 조건에 따라 기본 전환 전에 Human 판단이 필요하다. 파일 개수·네트워크·raw·이벤트에 따른 경로 선택 및 `Plan`과 `Health`의 표시는 설계와 일치한다. 변경된 통합 시험 16개는 통과했다. 측정 원자료는 처리량과 p99 개선을 뒷받침한다. 최대 호출 지연의 원인과 강제 종료 뒤 기록의 유효성은 이 자료로 판정할 수 없다.

## 2. 파일 변경표

| 변경 | 파일 | 검토 내용 |
|---|---|---|
| 수정 | [logger/mod.rs](../../../crates/dot-logger/src/logger/mod.rs), [logger/budget.rs](../../../crates/dot-logger/src/logger/budget.rs), [logger/health.rs](../../../crates/dot-logger/src/logger/health.rs), [Cargo.toml](../../../crates/dot-logger/Cargo.toml) | 내부 스위치 제거, 경로 선택과 예산, 계획·상태의 공개 필드 |
| 수정 | [logger/host.rs](../../../crates/dot-logger/src/logger/host.rs), [logger/host/direct.rs](../../../crates/dot-logger/src/logger/host/direct.rs), [logger/tests.rs](../../../crates/dot-logger/src/logger/tests.rs), [profiling.rs](../../../crates/dot-logger/src/profiling.rs) | 상태 생성과 직접 경로의 배치 대기 계측 |
| 수정 | [tc_013_preset.rs](../../../crates/dot-logger/tests/tc_013_preset.rs), [tc_015_golden.rs](../../../crates/dot-logger/tests/tc_015_golden.rs), [tc_015_profiling.rs](../../../crates/dot-logger/tests/tc_015_profiling.rs), [공개 표면](../../../tests/api-surface/logger.txt) | 양쪽 경로의 예약·계수, 구성별 골든, API 표면 |
| 수정·추가 | [계약 §26](../../03_design_artifacts/interface_contract.md#26-파일-하나의-직접-쓰기-경로-task-065-s4), [TASK-065](../../04_implementation/tasks/TASK-065.md), [README](../../../README.md), [CHANGELOG](../../../CHANGELOG.md), [재측정 기록·원자료](../perf_runs/task065-s4-2026-12-28/notes.md) | 공개 설명과 재측정 결론 |

## 3. 타입 변경표

| 타입 | 역할 |
|---|---|
| `WritePath` | `Direct`와 `Dispatched`를 표시하는 공개 `#[non_exhaustive]` 열거형 |
| `Plan`, `Health`, `Shared` | 같은 `Derived::direct`로 계산한 경로를 계획과 시작된 로거에 표시 |
| `Writing`, `Unsynced` | 기존 직접 경로의 배치 실행·계측과 파일별 미동기화 계수. S4부터 적격 로거의 기본값 |

## 4. 리뷰 포인트

| ID | 중요도 | 위치 | 요약 | 상태 |
|---|---|---|---|---|
| RV-590 | P2 | [direct.rs](../../../crates/dot-logger/src/logger/host/direct.rs#L40), [계약 §26](../../03_design_artifacts/interface_contract.md#26-파일-하나의-직접-쓰기-경로-task-065-s4) | 작성자·채널 조합에 따라 기존 메모리 예산이 거부됨 | Open |
| RV-591 | P2 | [direct.rs](../../../crates/dot-logger/src/logger/host/direct.rs#L351), [Budget::batching](../../../crates/dot-logger/src/logger/budget.rs#L246) | 출력 전체 배치 상한을 링마다 적용함 | Open |
| RV-592 | P2 | [계약 §26](../../03_design_artifacts/interface_contract.md#26-파일-하나의-직접-쓰기-경로-task-065-s4), [종료 시험](../../../crates/dot-logger/src/logger/path_tests.rs#L1087) | 상태에서 즉시 보이는 panic과 시한에 오는 종료 응답을 구별하지 않음 | Open |
| RV-593 | P2 | [s4.py](../perf_runs/task065-s4-2026-12-28/s4.py#L19), [강제 종료](../perf_runs/task065-s4-2026-12-28/notes.md#강제-종료) | 바이트 패턴만 검사해 파일·레코드의 유효성을 확인하지 못함 | Open |
| RV-594 | P2 | [호출 지연](../perf_runs/task065-s4-2026-12-28/notes.md#호출-하나), [TASK-065 수락 조건](../../04_implementation/tasks/TASK-065.md#단계마다-지킬-것) | 더 큰 최대 지연 관측을 원인 근거 없이 제외함 | Open |
| RV-595 | P2 | [s4.py](../perf_runs/task065-s4-2026-12-28/s4.py#L14), [디스크 멈춤](../perf_runs/task065-s4-2026-12-28/notes.md#디스크가-멈췄을-때) | 종료 보고의 완료 계수를 파일에서 센 수로 서술함 | Open |
| RV-596 | P3 | [CHANGELOG](../../../CHANGELOG.md#L56) | S3의 SSD 사이클과 S4 실측 수치의 측정 대상을 밝히지 않음 | Open |

## 5. 상세 내역

### RV-590 — 같은 구성에서 기존 메모리 예산이 거부된다

**[리뷰어]** 단일 continuous 파일, `WriterQuota::small(4, 64)`, 작성자 32명, 채널 5,000개, raw·네트워크·이벤트 없이 `plan()`을 실행했다. `batching(2, 1s)`, `sync_every(10s)`다. S3 기본 배분 경로는 169,218,301 B를 요구하고 이 예산으로 계획을 반환한다. S4 기본 직접 경로는 170,293,848 B를 요구하며, 같은 예산에서 `Budget { resource: Total, required: 170293848, available: 169218301 }`을 반환한다. 증가량은 1,075,547 B다. `start()`도 같은 `resolve()`를 거친다. 직접 경로는 쓰기 스레드에 파일별 `writer × channel` 계수표를 둔다. 기존 시험은 채널 1개와 100개를 확인하므로 이 증가를 잡지 못한다. Human에게 관측값을 전달하고, 자동 선택 정책 또는 메모리 설계를 확정한 뒤 기존 예산의 회귀 시험을 추가한다.

- **[처리담당] RV-590:** 수용. 관측값을 Human에게 알렸고 2026-12-28 Human이 정했다: 경로는 그대로 두고, 더 큰 요구량은 계획의 경고로 알리고, 모자란 예산은 거절한다. `PlanWarning::DirectMemory`를 더했다. 시험 `f_a_direct_path_that_needs_more_memory_warns_and_a_short_budget_is_refused`가 이 구성의 경고와 두 값, 옛 요구량을 준 예산의 거절과 파일이 생기지 않는 것, 채널 100개에서 경고가 없는 것을 본다. 경고를 넣기 전에 실패했다. ADR-020 결정 5, 계약 §26, CHANGELOG, README를 고쳤다.

### RV-591 — 다중 작성자의 배치가 공개 상한을 넘는다

**[리뷰어]** `Budget::batching`은 최대 배치 건수를, `Plan::batch_records`는 실제 IO 배치 크기를 설명한다. `Writing::write`는 `batch_records`를 링마다 적용하면서 하나의 `begin_batch()`와 `flush()`로 처리한다. 공개 API와 `profiling`으로 작성자 2명에게 두 건씩 넣었을 때 `Plan::batch_records = 2`인 S4에서 `FileBatches = 1`, `FileBatchRecords = 4`를 확인했다. 같은 입력에서 S3는 배치 2개, 기록 4건이었다. 새 설계는 링마다 상한을 쓰므로 공개 설정과 계획 문서에도 그 의미를 밝히고, 정상 배치와 동기화 시 배치 경계를 시험으로 고정한다. 기존 공개 상한을 유지해야 한다면 출력 전체 한도를 지키되 작성자 간 순회 및 동기화 절단점을 보존한다. §26의 `batch_records` 설명에는 기존 절반 상한으로 계산한다는 점도 포함한다.

- **[처리담당] RV-591:** 수용. 공개 상한을 지키는 쪽으로 고쳤다. `Writing::write`는 모든 링을 합쳐 `batch_records`까지만 담고 다음 묶음은 다음 링에서 시작한다. 시험 `batches_of_two_writers_keep_the_limit`(`tc_015_profiling`)이 두 경로에서 짧은 동기화와 긴 동기화(종료 때 비우기)를 본다. 고치기 전 코드에서 「66 records in 17 batches」로 실패했다. `a_busy_writer_does_not_delay_the_others`는 바쁜 작성자가 먼저 차례를 받는 순서로 바꿨다. TASK-065의 「한 바퀴」 2번과 계약 §26의 `batch_records`도 고쳤다.

### RV-592 — panic이 보이는 시점과 종료 보고 시한이 다르다

**[리뷰어]** §26은 쓰기 스레드 panic을 5초의 여유를 기다리지 않고 보고한다고 적는다. `Writing::abandon`은 실패를 게시하고 접수를 바로 닫지만, 파일 발행이 멈춘 동안 `shutdown()` 응답은 요청 시한의 `Incomplete`까지 대기할 수 있다. 기존 장애 주입 시험이 이 동작을 확인했고, 이번 HEAD에서 다시 통과했다. 같은 시험의 `required.pending = 0`, `required.unknown > 0`은 진행 상태에 따라 끝나지 않은 기록이 `unknown`으로 정산될 수 있음도 보여 준다. §26에서 즉시 보이는 `Health`·접수 상태, `Incomplete` 시한, 최종 `Closed`와 `unknown`을 구분한다. REV-135에서 수용한 종료 동작을 문서에 정확히 옮기면 된다.

- **[처리담당] RV-592:** 수용. §26에서 바로 보이는 접수 닫힘과 `Health`, `Unconfirmed`와 `totals.unknown`, 발행이 멈췄을 때의 `Incomplete`와 최종 `Closed`를 나눠 적었다.

### RV-593 — 강제 종료 뒤 기록의 유효성을 검증하지 않는다

**[리뷰어]** 정규식은 각 파일에서 `8자리 숫자 + 고정 문자열`을 찾고, 찾은 개수만큼 기대 순번을 만든다. 빈 입력과 `not a file: 00000000ijklmnopqrstuvwxyz` 모두 현재 비교식을 통과한다. 헤더·길이·메시지 내용이 손상돼도 패턴이 남으면 유효한 기록처럼 세며, 검출한 마지막 패턴 이후의 누락이나 손상도 구별하지 못한다. 원자료 32회는 모두 양수 기록을 찾았고 `bad=[]`다. 현재 결론은 발견한 패턴의 순서에 한정하고, 기록의 유효성까지 주장하려면 MCAP 판독기 또는 복구 경로로 유효 레코드의 순번과 내용 및 절단된 꼬리를 확인한다.

- **[처리담당] RV-593:** 수용. 벤치에 `read`를 더해 제품의 `NativeReader`로 파일을 읽고 순번과 256 B 내용 전체를 견준다. 기록이 0건이거나, 읽지 못한 파일이 있거나, 닫힌 파일이 잘렸으면 실패다. 32회를 다시 돌려 모두 통과했고 쓰던 파일의 잘린 꼬리는 3회다.

### RV-594 — 최대 호출 지연의 수락 판단이 남았다

**[리뷰어]** 10쌍에서 p99 중앙값은 371 → 190 ns, 최대값의 중앙값은 10,594 → 6,973 ns다. 동시에 관측한 최댓값은 34,634 → 56,294 ns이고, 10쌍 중 6쌍에서 S4의 최대가 높았다. 기록에 운영체제 개입을 식별한 근거가 없다. 분포만으로 제품 회귀도 확정할 수 없다. 원인 미확인으로 바로잡고 TASK-065에 따라 관측값을 Human에게 제시한다. 필요하면 스케줄링을 같이 관측해 원인을 확인한다.

- **[처리담당] RV-594:** 수용. 로거 없는 같은 반복문을 셋째로 넣어 20회씩 다시 쟀다. 최대의 중앙값은 앞 8,791, S4 7,945, 로거 없음 8,180 ns이고 S4가 앞보다 높은 회는 8회다. 늘었다는 증거가 없다고 적고, 앞의 10회에서 본 56,294 ns와 원인을 추적하지 않은 것도 남겼다. 관측값은 Human에게 보고한다.

### RV-595 — 디스크 멈춤 시험에서 읽은 것은 완료 계수다

**[리뷰어]** 56회에 대해 `s4.py`는 `bench.diff`가 stderr에 쓴 `core.totals.complete`와 `retries`의 합을 `records`와 비교한다. 파일의 레코드 수를 읽지 않으며, JSONL에 세 원계수를 남기지도 않는다. 내부 합계 확인으로 문구를 정정하고 재실행 시 원계수를 함께 남긴다. 파일 보존 건수가 수락 근거라면 실제 파일을 읽어 따로 대조한다.

- **[처리담당] RV-595:** 수용. 문구를 고치고, 56회를 다시 돌려 파일에서 읽은 기록 수(`in_files`)를 완료 수와 대조했다. 원계수 넷을 원자료에 남긴다.

### RV-596 — SSD 사이클 감소율의 측정 대상을 명시한다

**[리뷰어]** 릴리즈 노트가 SSD 사이클 42%·35%와 S4의 호출·처리량 수치를 같은 항목에 적는다. 해당 비율은 [S3의 SSD 측정](../perf_runs/task065-s3-2026-12-26/notes.md)에서 지원된다. S4 원자료에는 SSD 건당 사이클이 없다. 사이클은 S3 코드에서 얻은 값이라고 문장에 밝히고, S4 실측 항목의 범위를 구분한다.

- **[처리담당] RV-596:** 수용. 최종 코드 `5d7d8369`로 SSD 사이클을 다시 재서 CHANGELOG의 값을 모두 S4 실측으로 바꿨다(41% · 35%). 측정 기록의 「SSD에서 한 건의 CPU」, `gate.jsonl`.

## 6. 검증 방법과 범위

- `git diff --check d790f407 800fcf49` 통과. `09e8f1ec`와 `800fcf49`의 `crates` 및 API 표면 파일에 차이가 없음을 확인했다. 단일 파일의 올바른 경로는 파일 ID 1이고, 네트워크와 `remote()`에는 추가 스레드가 예약된다. `Retention::events`와 어느 작성자의 raw 풀도 직접 경로를 제외한다. `Plan`과 `Health`는 같은 경로 선택값을 사용한다.
- 측정 잠금 `/tmp/dot-logger-measure.lock` 아래 Linux Rust 1.96.0으로 `cargo test --offline --locked -p dot-logger --all-features --test tc_013_preset --test tc_015_golden --test tc_015_profiling` 실행. 11·4·1건 통과. 같은 기능으로 메모리 격자 시험과 발행 중 panic 시험 각각 통과. 기존 기대값 갱신은 예산의 정확한 차이, 경로 표시, 큐·배치 계수를 계속 검사한다. 다중 작성자의 배치 상한과 많은 채널의 메모리는 해당 통과 범위 밖이며 별도 공개 API 실행으로 재현했다.
- 동일 공개 API 호출을 `d790f407`과 `800fcf49`의 Linux 라이브러리에 연결해 RV-590과 RV-591을 재현했다. 메모리 비교는 두 커밋에 동일한 구성과 명시 예산을 사용했다. 배치 비교는 생산자별 두 건을 기록하고 종료한 뒤 `FileBatches`와 `FileBatchRecords` 차이를 사용했다.
- 원자료 검산에서 SSD 중앙값은 1,846,523 → 2,406,539건/s, SSD 포화 실행의 최대 RSS는 25~26 → 16 MiB다. 메모리 디스크 포화 측정의 S4 값은 16~17 MiB다. 디스크 멈춤 56회의 묶음 입력 최대는 366.915 µs였다. 회차별 호출 지연, 디스크 멈춤 계수, 강제 종료 판별식은 별도 검산 후 직접 대조했다.
- **미실행** — 이 리뷰에서 Rust 1.85, Windows·macOS, 외부 소비자, 전체 CI 및 성능 재측정을 실행하지 않았다. Apple 골든 수치는 실제 대상 OS CI에서 확인할 항목이다.

- **[처리담당] 리뷰 밖에서 고친 것:** 전체 검사에서 `f4_expired_deadline_reports_incomplete_then_closes_without_forced_release`가 한 번 실패했다. 시한 0의 보고 앞에 쓰기 스레드가 100건의 동기화를 끝내, 확인되지 않은 범위가 비고 파일 발행만 남은 옳은 보고였다(보고의 `complete` 100, `files_late` 없음). 시험이 그 경우에 두 값을 확인하게 했다. 단독 반복 약 3만 번에서는 다시 나오지 않았다.

## 7. 1차 재확인 (2026-12-28, `800fcf49..f7501174`)

**Conditional (`Open`).** 기존 7건 중 6건 해소, RV-593(P2) 잔여, 신규 0건. 다음 지적 번호는 `RV-597`이다. Linux에서 직접 실행한 관련 시험 34개는 모두 통과했다.

| 지적 | 상태 | 재확인 결과 |
|---|---|---|
| RV-590 | Resolved | 2026-12-28 Human이 확정한 ADR-020 결정 5와 구현이 일치한다. 적격 로거는 `Direct`를 유지한다. 예산이 충분하면 `DirectMemory`가 직접·배분 경로의 요구량을 돌려주고, 부족하면 파일을 만들기 전에 `StartError::Budget`을 반환한다. 채널 100개에서 경고 없음, 5,000개에서 경고와 기존 예산 거부, 직접 경로 필요량을 준 계획 성공을 시험에서 확인했다. |
| RV-591 | Resolved | `Writing::write`는 앞선 링에서 취한 건수를 뺀 공간을 다음 링에 준다. 매 묶음 시작 링을 하나씩 옮겨 다른 링이 계속 차 있어도 각 링이 먼저 읽히는 차례를 받는다. `drain`은 한 번 읽은 링별 수량만 차감해 끊는 점 뒤에 도착한 기록을 따라가지 않는다. 배치 계수 시험, 바쁜 작성자 시험, 동기화 경계 시험이 통과했다. [배치와 순회](../../../crates/dot-logger/src/logger/host/direct.rs#L352) · [동기화 범위](../../../crates/dot-logger/src/logger/host/direct.rs#L515) |
| RV-592 | Resolved | §26에서 즉시 보이는 접수 닫힘·`Health`, `Unconfirmed` 계수, 시한의 `Incomplete`와 발행 뒤의 `Closed`를 구분했다. 발행이 멈춘 상태에서 panic을 주는 시험이 통과했다. |
| RV-593 | Open | 제품 판독기로 순번과 전체 payload를 확인하는 조치는 반영됐다. 다만 닫힌 파일의 꼬리 구조 누락과 활성 파일의 중간 손상을 각각 통과시키는 경우를 재현했다. 아래에 상세 근거를 기록했다. |
| RV-594 | Resolved | 이전 최댓값 56,294 ns와 원인 미확인을 남겼다. 대조군을 둔 재측정 20쌍에서 S4가 기존보다 높은 회는 8회, 최대 지연의 중앙값은 기존 8,790.5 ns, S4 7,945 ns, 로거 없는 대조군 8,180 ns였다. 가장 큰 값은 각각 25,357·21,871·40,124 ns였다. 개별 원인은 확인되지 않았고 새 자료에서 일관된 증가를 관측하지 않았다. |
| RV-595 | Resolved | 원자료 56회 모두 `complete + refused == sent` 및 `in_files == complete`다. `in_files`는 종료 보고와 독립적으로 `NativeReader`에서 읽으며, 묶음 입력 최대는 788.893 µs다. |
| RV-596 | Resolved | 최종 제품 코드 `5d7d8369`의 SSD 자료 36회를 확인했다. 묶음별 기존 코드 대비 감소율은 10만 건/s에서 약 41~42%, 50만 건/s에서 약 35~37%다. rosbag2 대비 1.34~1.35배와 1.23~1.24배이며, 명시된 프로세스 합 기준에서 외부 CPU 최대 약 0.363코어다. 변경 기록의 41%·35%는 이 자료와 일치한다. |

### RV-593 잔여 — 잘린 꼬리와 중간 손상이 같은 판정을 받는다

**[리뷰어]** `NativeReader`는 유효 청크를 확인하지만 데이터 끝 레코드에서 읽기를 멈추며, 프레임 경계의 EOF도 정상적인 접두부로 읽는다. [bench.diff](../perf_runs/task065-s4-2026-12-28/bench.diff#L8)는 닫힌 파일에서 판독 오류만 세므로 요약·footer·끝 magic의 누락을 검출하지 못한다. 검토용으로 생성한 3,000건짜리 `.mcap`을 데이터 끝 레코드 직후에서 잘랐다. 기존 측정기의 `read` 결과는 `records=3000`, `torn_closed=0`이고, [s4.py의 판정](../perf_runs/task065-s4-2026-12-28/s4.py#L26)은 통과였다.

활성 파일의 경우에는 청크 검사값 불일치도 `torn_active`로 분류하고 통과시킨다. 120개 청크를 가진 시험 파일에서 중간 청크 본문 1바이트를 바꾸고 뒤쪽 청크는 그대로 둔 `.active`를 만들었다. 판독 결과는 `records=2467`, `wrong=0`, `torn_active=1`이었고 역시 통과였다. 이는 실제로 측정한 32회에서 손상이 있었다는 증거와 구분된다. 원자료로 확인되는 사실은 읽은 기록의 순번과 내용이 일치했고 활성 파일의 판독 오류가 세 번 있었다는 것이다. [NativeReader의 종료 조건](../../../crates/dot-logger/src/storage/read.rs#L216)

닫힌 파일의 끝 구조를 별도로 검사하고, 활성 파일에서는 파일 끝에서 프레임 본문이 짧게 끊긴 경우를 내부 청크 오류와 구분한다. 그 근거를 추가하기 전에는 측정 결론을 검증한 접두부와 판독 오류 관측에 맞춘다.

- **[처리담당] RV-593 잔여:** 수용. 벤치의 `read`에 제품과 따로 짠 MCAP 읽기(`shape`)를 더했다. 닫힌 파일은 데이터 끝, 검사값이 맞는 요약과 footer, 끝 magic이 있어야 한다. 쓰던 파일은 온전한 청크의 검사값이 모두 맞아야 하고, 판독기의 오류는 파일 끝에서 프레임이 짧게 끊겼을 때만 받아들인다. 온전한 청크의 기록 수와 판독기가 돌려준 수도 견준다. 지적한 두 경우를 포함한 손상 여섯을 `selftest.py`가 잡고 정상 넷은 통과한다. 멈춤 56회와 강제 종료 32회를 다시 돌려 결함 0건이다. 측정 기록의 「강제 종료」를 다시 썼다. 제품 코드는 바꾸지 않았다.

### 추가 시험과 검증 범위

- `tc_013_facade`의 `f4`는 확인되지 않은 범위가 비어 있으면 완료 100건과 `files_late == None`을 확인한다. `Incomplete`, 시한 경과, 최종 파일의 100건 일치도 계속 검증하므로, 이미 동기화가 끝났고 발행만 남은 경우를 허용할 근거가 있다. 이번 실행에서 통과했다.
- `/tmp/dot-logger-measure.lock` 아래 Linux Rust 1.96.0 `--all-features`로 `tc_013_facade`의 메모리 경고·`f4` 각 1개, `tc_015_profiling` 1개, `logger::path_tests` 31개를 실행했다. `git diff --check 800fcf49 f7501174`를 실행하고 마지막 커밋의 제품·시험 코드가 `5d7d8369`와 같은지 확인했다. 강제 종료 판정식은 별도의 작은 파일 두 개로 실행했다.
- 디스크 멈춤·강제 종료·호출 지연 원자료를 직접 검산했다. 측정 보조 검토에서 SSD 산식을 별도로 검산했다. **미실행** — 리뷰에서 Rust 1.85, Windows·macOS, 외부 소비자, 세 OS CI 및 성능 재측정을 실행하지 않았다. 개발 측 로컬 검사 13/13은 별도 기록이다.

## 8. 2차 재확인 (2026-12-28, `f7501174..2054d257`)

**Conditional (`Open`).** RV-593에서 재현한 두 경우는 해소됐다. 새 지적은 RV-597(P2) 1건이며 다음 번호는 `RV-598`이다.

| 지적 | 상태 | 재확인 결과 |
|---|---|---|
| RV-593 | Resolved | 닫힌 `.mcap`에서 데이터 끝 뒤 구조가 빠진 파일에 `faults=1`을 반환한다. `.active`의 중간 청크를 손상시키면 파일 끝이 잘렸는지와 관계없이 `faults=1`이다. 정상 파일과 마지막 프레임만 끊긴 파일은 통과한다. |
| RV-597 | Open | 요약과 footer가 모두 쓰인 `.active`에서 요약 검사값이 틀려도 손상 없이 통과한다. [검사 결과를 적용하는 조건](../perf_runs/task065-s4-2026-12-28/bench.diff#L49) |

### RV-597 — 요약까지 쓰인 `.active`의 구조 검사 실패가 반영되지 않는다

**[리뷰어]** `.active` 이름으로 파일 끝 구조 전체가 남는 경우가 있다. `SegmentLog::publish`는 `writer.finish()` 후에 동기화와 이름 변경을 하므로 그 사이 프로세스가 종료될 수 있다. `shape`는 닫는 footer의 요약 검사값과 끝 magic을 계산하지만 `read`의 `.active` 분기는 `s.ended`를 쓰지 않는다. `NativeReader`는 데이터 끝에서 멈추므로 뒤의 요약 손상도 발견하지 못한다. [파일 발행 순서](../../../crates/dot-logger/src/storage/retention.rs#L967) · [footer와 요약 검사](../perf_runs/task065-s4-2026-12-28/bench.diff#L25)

같은 4,000건짜리 정상 파일에서 footer와 끝 magic은 유지하고 요약 내부의 1바이트만 바꿨다. `.mcap`으로 검사하면 `faults=1`이다. 동일한 바이트를 `.active`로 검사하면 `records=4000`, `faults=0`, `torn_active=0`이고 강제 종료 판정도 통과한다. 대조군으로 온전한 `.active`와 끝 magic의 마지막 3바이트만 잘린 `.active`는 기대대로 통과했다. 실제 32회에서 요약이 손상됐다는 근거는 없다.

끝 구조가 완전히 쓰인 경우에는 이름과 관계없이 구조와 검사값이 일치해야 한다. 실제로 쓰다 끊긴 끝 구조는 별도 상태로 허용하고, 정상·잘림·요약 손상 `.active`를 나란히 자가 시험에 넣는다. 측정 결론에는 이 경계에서 확인한 범위를 반영한다.

- **[처리담당] RV-597:** 수용. 규칙을 「중단된 파일은 온전한 파일의 앞부분」으로 바꿨다. 이름과 관계없이, footer가 쓰였으면 요약의 검사값이 맞고 그 뒤는 끝 magic의 앞부분이어야 하며, 데이터 끝이 쓰였으면 그 앞 전체의 검사값이 맞아야 한다. 하나라도 틀리면 `faults`다. 자가 시험에 정상 `.active`, 끝 magic이 잘린 `.active`, 요약이 손상된 `.active`와 그 밖의 여섯을 더해 손상 열셋과 정상 여섯을 본다. 강제 종료 32회를 다시 돌려 결함 0건이다. 견줄 검사값이 없어 보지 못하는 범위를 측정 기록에 적었다. 제품 코드는 바꾸지 않았다.

### 검증 범위

- `/tmp/dot-logger-measure.lock` 아래 제공된 `rsbench-s4`로 `selftest.py`를 실행했다. 손상 6개 검출과 정상·허용된 잘림 4개 통과를 확인했다. 별도 임시 파일에 대해 RV-597의 이름과 요약 손상 조합 4개를 실행했다.
- `s4.jsonl`의 멈춤 56회에서 `complete + refused == sent`, `in_files == complete`를 확인했다. 묶음 입력 최대는 436.755 µs였다. 강제 종료 32회의 원자료에는 `faults=0`, 닫힌 파일 1,250개, 활성 파일의 짧은 끝 프레임 3회(기존 1, S4 2)가 기록됐다.
- `git diff --check f7501174 2054d257` 통과. `crates`와 `tests`에 변경이 없다. 제품 빌드, 세 OS CI, 전체 성능 측정은 이번 재확인에서 실행하지 않았다.

## 9. 3차 재확인 (2026-12-28, `2054d257..81904fc8`)

**Conditional (`Open`).** RV-597 해소, 신규 RV-598(P3) 1건. 다음 지적 번호는 `RV-599`다.

| 지적 | 상태 | 재확인 결과 |
|---|---|---|
| RV-597 | Resolved | footer가 있는 `.active`도 요약 검사값 및 끝 매직의 접두부를 검사한다. 온전한 `.active`와 끝 매직만 잘린 `.active`는 통과했고, 요약 손상이 있는 두 경우에는 모두 `faults=1`이었다. 데이터 끝 검사값이 있는 파일의 인덱스 손상도 검출했다. |
| RV-598 | Open | `.active`에서 footer만 빠지고 끝 매직이 남으면 정상적인 끝 잘림으로 분류한다. [짧은 프레임 판정](../perf_runs/task065-s4-2026-12-28/bench.diff#L15) |

### RV-598 — footer 없이 남은 끝 매직을 잘린 프레임으로 처리한다

**[리뷰어]** `shape`는 footer를 만나면 그 뒤가 끝 매직의 접두부인지 검사한다. 다음 프레임 헤더 길이인 9 B보다 적게 남아 있으면 그보다 앞서 `short_tail`로 반환하며 남은 첫 바이트나 프레임 종류를 확인하지 않는다. 따라서 footer가 있어야 할 자리에 8 B의 끝 매직 전부가 있어도 허용한다. `read`는 데이터 끝이 이미 확인된 `.active`에서 이 `short_tail`에 오류를 더하지 않는다. [footer 검사](../perf_runs/task065-s4-2026-12-28/bench.diff#L24) · [활성 파일 판정](../perf_runs/task065-s4-2026-12-28/bench.diff#L50)

4,000건짜리 정상 파일에서 footer와 끝 매직을 함께 잘라낸 대조군은 `faults=0`, `torn_active=0`이었다. 같은 파일에서 footer만 빼고 기존 끝 매직을 그대로 남긴 `.active`는 `faults=0`, `torn_active=1`로 통과했다. 이 경우 순번·payload 결과는 그대로이며, 파일 구조를 검사하는 측정 도구의 지적이다. 원자료에서 이 손상이 발생했다는 근거는 없다.

끝 매직은 footer가 검증된 뒤에만 받아들인다. 짧은 프레임을 받아들이기 전에 현재 구간에서 허용되는 프레임 첫 바이트를 확인하고, footer 누락과 정상 중단을 대조 시험에 넣는다. 검사값이 아직 쓰이지 않은 영역의 내용 검증과 별개로 프레임의 위치는 판정할 수 있다.

- **[처리담당] RV-598:** 수용. 모든 프레임은 짧게 끊긴 것까지 첫 바이트가 그 구간(데이터 · 요약)에 올 수 있는 종류여야 하고, 끝 magic은 검증된 footer 뒤에서만 받아들인다. 같은 자리에서 하나를 더 찾아 막았다. 중간 프레임의 길이가 깨지면 그 뒤 전체가 잘린 끝으로 보였다. 이제 길이가 1 MiB를 넘거나 청크가 두 번 적는 크기가 서로 다르면 잘못이다.
- **[처리담당] `6e8286bd`는 잘못 나간 커밋이다.** 그 검사기는 강제 종료 32회 가운데 2회(앞의 코드)를 결함으로 셌고, 그 결과를 반영하기 전에 커밋과 요청이 나갔다. 파일을 남겨 보니 손상이 아니라 쓰는 쪽이 청크의 머리를 아직 채우지 않은 상태였다(`vendor/mcap-0.26.0/src/write.rs`의 `write_placeholder_header`와 `finish`). 두 코드에서 같다. 자리표시자가 마지막 청크에 있고 그 뒤가 메시지뿐일 때만 받아들이게 고쳤다. 자가 시험은 손상 25개, 정상 14개, 자른 곳 406개를 보며, 강제 종료 32회와 268회를 다시 돌려 결함 0건이다. 제품 코드는 바꾸지 않았다.

### 검증 범위

- `/tmp/dot-logger-measure.lock` 아래 제공된 `rsbench-s4`로 `selftest.py`를 실행해 손상 사례 13개와 정상·허용 잘림 사례 6개가 기대대로 판정되는 것을 확인했다. 임시 파일로 RV-598의 구조와 정상 중단 대조군을 별도로 실행했다.
- 갱신된 강제 종료 원자료 32회에서 `faults=0`, 닫힌 파일 1,248개, 끝이 짧게 끊긴 파일 6회(기존 3, S4 3)를 확인했다. 측정 기록의 데이터 끝 이전 청크 바깥 영역과 footer 이전 요약에 대한 검사값 제한도 확인했다.
- `git diff --check 2054d257 81904fc8` 통과. `crates`와 `tests`에 변경이 없다. 제품 빌드, 세 OS CI, 전체 성능 측정은 이번 재확인에서 실행하지 않았다.

## 10. 4차 재확인 (2026-12-28, `81904fc8..6e519c20`)

**Conditional (`Open`).** RV-598 해소, 신규 RV-599(P3) 1건. 다음 지적 번호는 `RV-600`이다. `6e8286bd`의 판정은 보류했고 이번 판정은 `6e519c20`을 대상으로 한다.

| 지적 | 상태 | 재확인 결과 |
|---|---|---|
| RV-598 | Resolved | footer 없이 끝 매직 전체나 일부가 남은 `.active`를 거부한다. footer 직전·도중의 정상 잘림과 검증된 footer 뒤에서 끝 매직 일부만 쓰인 경우는 통과한다. |
| RV-599 | Open | 추가 강제 종료 시험 `kills.py`는 판독 불가나 읽은 기록 0건을 집계에 반영하지 않으므로, 추가 268회에 대한 결함 0건 결론의 범위가 부족하다. |

마지막 청크 허용 조건은 벤치의 비압축 MCAP 쓰기 순서와 일치한다. `write_placeholder_header`가 길이와 크기를 채우기 전의 헤더를 쓰고, `finish`가 메시지를 쓴 뒤 돌아가 확정 헤더로 덮어쓴다. 검사기는 자리표시자와 일치하는 마지막 청크를 별도로 다루며, 그 뒤에서 메시지 외의 프레임을 발견하거나 닫힌 파일이 그 상태이면 거부한다. 판독 가능한 앞선 청크의 기록 수는 그대로 대조하고, 자리표시자 청크에는 비교할 데이터 검사값이 없다는 점을 측정 기록에 명시했다. [자리표시자 쓰기](../../../vendor/mcap-0.26.0/src/write.rs#L1744) · [헤더 확정](../../../vendor/mcap-0.26.0/src/write.rs#L1859) · [측정 검사기](../perf_runs/task065-s4-2026-12-28/bench.diff#L16)

### RV-599 — 보조 강제 종료 집계가 판독 불가를 누락한다

**[리뷰어]** 본 시험 `s4.py`는 읽은 기록이 0건이거나 `wrong`, `unreadable`, `faults` 중 하나라도 있으면 실패로 센다. 추가 반복 도구 `kills.py`는 `faults`, `torn_active`, `wrong`만 돌려주고 집계한다. 증거 파일을 남기는 조건에도 `unreadable`이 없다. 따라서 보조 시험의 출력만으로는 본 시험과 같은 판정을 268회 모두 통과했다고 말할 수 없다. [본 시험 판정](../perf_runs/task065-s4-2026-12-28/s4.py#L26) · [보조 시험 집계](../perf_runs/task065-s4-2026-12-28/kills.py#L10) · [측정 결론](../perf_runs/task065-s4-2026-12-28/notes.md#강제-종료)

임시 프로세스에서 판독할 수 없는 `1.active` 하나를 만들고, `kills.py`의 `one`과 제공된 실제 판독 실행 파일을 사용했다. 판독기는 `records=0`, `unreadable=1`, `faults=0`, `wrong=0`, `torn_active=0`을 반환했다. 보조 집계에는 `('e0', 0, 0, 0)`만 남았고 파일도 보존하지 않았다. 측정한 실제 268회에서 판독 불가가 발생했다는 증거와 구분한다. 보조 시험에 본 시험의 성공 조건과 증거 보존 기준을 적용하고 원계수를 남기거나, 현재 결론을 집계한 항목으로 한정한다.

- **[처리담당] RV-599:** 수용. 판정을 `rsbench read`의 `bad` 하나로 모아 `s4.py`, `kills.py`, `selftest.py`가 함께 쓴다. `kills.py`는 회마다 원계수를 `kills.jsonl`에 남기고, 잘못이거나 끝이 잘린 파일을 보존하고, 잘못이 있으면 1로 끝난다. **고친 도구로 267회를 돌리니 지적대로 앞 집계가 세지 않던 판독 불가가 앞의 코드에서 2회 나왔다.** 둘 다 새 파일을 만든 직후의 0바이트 `.active`였고 그 앞 파일의 기록은 온전했다. 가장 새 쓰던 파일이 첫 청크 전이고 거기까지 잘못이 없을 때만 `begun`으로 따로 세고, 다른 자리의 빈 파일과 닫힌 빈 파일은 잘못으로 둔다. 자가 시험은 잘못 32개, 정상 17개, 자른 곳 405개를 본다. 강제 종료 32회와 268회를 다시 돌려 잘못이 없다. 제품 코드는 바꾸지 않았다.

### 검증 범위

- 측정 잠금 아래 제공된 `rsbench-s4`로 `selftest.py`를 실행했다. 손상 25개 검출, 정상·허용 중단 14개 통과, 정상 파일을 자른 406곳 통과를 확인했다.
- 본 강제 종료 32회의 JSONL에 결과가 남아 있다. 32회 모두 기록이 1건 이상이며 `bad`, `wrong`, `unreadable`, `faults`가 0이다. 닫힌 파일은 1,248개, 끝이 잘린 활성 파일은 S4 1개다. 보조 268회는 이번 재확인에서 다시 돌리지 않았다.
- `git diff --check 81904fc8 6e519c20` 통과. `5d7d8369`와 비교해 `crates`와 `tests`에 변경이 없다. 제품 빌드와 세 OS CI는 이번 재확인에서 실행하지 않았다.

## 11. 5차 재확인 (2026-12-28, `6e519c20..5bb3be39`)

**Pass (`Resolved`).** RV-599 해소, 신규 0건. 다음 지적 번호는 `RV-600`이다.

- `rsbench read`가 `records == 0` 또는 `wrong`, `unreadable`, `faults`가 양수인 경우를 `bad`로 반환한다. 본 시험과 추가 반복 시험은 같은 판정 필드를 저장하고, 어느 회라도 `bad`면 종료 코드 1을 반환한다. 추가 반복 시험은 실패한 회의 활성 파일도 보존한다. [판독기](../perf_runs/task065-s4-2026-12-28/bench.diff#L63) · [본 시험](../perf_runs/task065-s4-2026-12-28/s4.py#L24) · [추가 반복 시험](../perf_runs/task065-s4-2026-12-28/kills.py#L9)
- 최신 `.active`가 첫 청크에 도달하지 않았고 구조 검사에서 오류가 없을 때는 `begun`으로 센다. 앞선 정상 기록이 있는 로그에서 최신 0바이트 파일만 이 예외에 들어가는 사례, 이전 번호 또는 닫힌 0바이트 파일의 거부 사례를 실행했다. 로그 전체가 0건이면 `begun`만 있어도 실패한다. 이전 267회에서 보고된 0바이트 파일 2회는 재측정 원자료와 구분해 서술했다.
- 본 시험 32회와 추가 반복 268회의 JSONL에서 회차별 `bad`가 원계수와 일치하고 모두 `false`임을 확인했다. `unreadable`, `faults`, `wrong`, `begun`은 모두 0이고 모든 회에 기록이 있다. 잘린 활성 파일은 본 시험 6개(기존 2, S4 4), 추가 반복 23개(기존 13, S4 10)로 측정 기록과 일치한다. [본 시험 원자료](../perf_runs/task065-s4-2026-12-28/s4.jsonl) · [추가 반복 원자료](../perf_runs/task065-s4-2026-12-28/kills.jsonl)
- 측정 잠금 아래 `selftest.py`를 실행해 실패 사례 32개, 정상·허용 중단 사례 17개, 파일 절단 405곳의 기대 판정을 확인했다. 별도 임시 입력을 `kills.py`의 회차 실행 함수와 실제 판독기에 넣어 판독 불가 1건과 로그 전체 0건이 각각 `bad=true`가 되고 두 파일 모두 보존되는 것을 확인했다. `git diff --check 6e519c20 5bb3be39` 통과. 제품·시험 코드는 `5d7d8369`와 같다. 전체 강제 종료 재측정, 제품 빌드, 세 OS CI는 이번 재확인에서 실행하지 않았다.

## 12. 6차 재확인 (2026-12-28, `c8e056d6`, 확인 HEAD `ef2b5e92`)

**Conditional (`Open`).** Windows에서 발견한 최종 발행 실패의 범위 누락은 해소됐다. 신규 RV-600(P3) 1건이다. 다음 번호는 `RV-601`이다.

- 동기화 뒤 마지막 발행만 실패할 때 두 경로가 받은 기록 전체를 보고하는 주입 시험을 Linux에서 통과했다. 시한만 넘겨 뒤늦게 발행되는 기존 시험도 통과했다. 시한 분기는 실패 표시가 없으면 빈 동기화 범위를 그대로 쓴다. 이전 동기화가 성공한 뒤 마지막 동기화가 실패하는 갈래에서는 직접 경로가 마지막 성공 뒤의 범위를 유지한다. 발행보다 앞서 오류가 드러나는 Linux `f5`와 앞 단계 실패 시험도 통과했다. [두 경로 발행 실패 시험](../../../crates/dot-logger/src/logger/path_tests.rs#L583) · [이후 동기화 실패 시험](../../../crates/dot-logger/src/logger/path_tests.rs#L488)

### RV-600 — 시한 보고가 발행 실패를 참조하는 시점이 두 곳에서 다르다 (P3)

**[리뷰어]** 직접 경로는 미확인 범위를 정할 때 `io_failed`를 먼저 읽고, 공통 `facade_report`는 보고서의 실패 필드를 채울 때 같은 값을 다시 읽는다. 시한이 지나 호스트가 `Incomplete`를 만드는 상황에서 동기화는 이미 끝났고, 첫 읽기에는 파일 스레드가 아직 발행 중일 수 있다. 두 읽기 사이에 파일 스레드가 `Writing::fail()`로 실패를 게시하면, 두 번째 읽기는 참을 얻어 `report.io_failed=true`가 되지만 범위 계산은 첫 읽기의 거짓을 사용해 비어 있게 된다. Linux에서도 실제 마지막 파일 발행 실패가 이 순서로 일어나면 같은 결과다. 최종 `Closed`는 파일 스레드의 결과를 회수한 뒤 만들므로 이 경합의 영향을 받지 않는다. 코드의 실행 순서로 확인했으며 이 순서를 강제하는 시험은 실행하지 않았다. [범위 계산](../../../crates/dot-logger/src/logger/host/direct.rs#L879) · [실패 게시](../../../crates/dot-logger/src/logger/host/direct.rs#L600) · [공통 보고](../../../crates/dot-logger/src/logger/host.rs#L1263)

같은 보고서에서 `io_failed` 필드와 전체 범위 여부를 한 번 읽은 값으로 결정한다. `Incomplete`에서 실제 발행 실패를 보고하면 동기화가 끝난 기록 범위를 함께 싣고, 발행이 대기 중이면 두 필드 모두 대기 상태를 반영하도록 경계 시험을 둔다.

- **[처리담당] RV-600:** 수용. 범위를 정하는 함수가 실패 표시를 따로 읽지 않는다. `facade_report`가 보고서에 적은 `io_failed`를 넘겨주고, 시한 보고와 마지막 보고가 같은 함수(`Books::unconfirmed`)를 쓴다. 한 보고 안에서 두 값이 어긋날 수 없다. 경계 시험 `a_deadline_report_names_records_by_the_failure_it_says`가 두 경로에서 시한 때 발행이 이미 실패한 경우와 아직 기다리는 경우를 본다. 두 읽기 사이의 순서를 강제한 시험은 아니다. 그 순서는 읽기가 하나라 없어졌다.

### 검증 범위

- 측정 잠금 아래 Linux Rust 1.96.0 `--all-features`로 `logger::path_tests` 33개, `a_publication_after_the_deadline_is_late_even_when_closed`, `tc_013_facade`의 `f5_file_failure_is_reported_and_never_success`를 실행해 35개 모두 통과했다. `git diff --check c8e056d6^ c8e056d6` 통과. `c8e056d6`과 `ef2b5e92` 사이에 `crates`·`tests` 차이가 없다.
- GitHub에서 이전 실행 `52215396702`의 Windows 작업 6개가 실패한 것을 확인했다. 이번 커밋의 세 OS CI `52221778272`는 확인 시점에 대기 중이었다. Windows에서 해당 시험을 별도로 실행하지 않았다. [새 CI 실행](https://github.com/lim8603/dot-logger/actions/runs/52221778272)

## 13. 7차 재확인 (2026-12-28, `ef2b5e92..ee4d6da0`, 리뷰 세션 `61e5d617`)

**Conditional (`Open`).** RV-600 해소, 신규 RV-601(P3) 1건이다. 다음 지적 번호는 `RV-602`다.

| 지적 | 상태 | 재확인 결과 |
|---|---|---|
| RV-600 | Resolved | `facade_report`가 `config.flags.io_failed.load(Ordering::Acquire) || files.failed`를 한 번 읽어 `report.io_failed`에 저장하고, `!report.is_success()`일 때 그 같은 값을 `unconfirmed(report.io_failed)`에 전달한다. 직접 경로의 두 보고 호출처(`run`의 `publish_files` 콜백과 `manage`의 시한 보고) 모두 `io_failed`를 따로 읽지 않으므로, 한 보고서 안에서 `io_failed`와 `unconfirmed`가 두 번의 실패 표시 읽기 때문에 어긋나는 경로가 없어졌다. 배분 경로(`host.rs:805`·`859`)는 기존 `unconfirmed(&control, producers)` 동작을 유지한다. [공통 보고](../../../crates/dot-logger/src/logger/host.rs#L1263) · [직접 경로 호출처](../../../crates/dot-logger/src/logger/host/direct.rs#L885) · [경계 시험](../../../crates/dot-logger/src/logger/tests.rs#L1218) |
| RV-601 | Open | `manage()` 시한 보고에서 `Books::unconfirmed`가 `self.numbers.read()`를 다시 호출해, 진행 중인 생산자 호출이 있는 동안 한 보고서 안에서 `totals.records`와 `unconfirmed`의 `accepted` 시점이 어긋날 수 있다. [Books::unconfirmed](../../../crates/dot-logger/src/logger/host/direct.rs#L721) · [manage 시한 보고](../../../crates/dot-logger/src/logger/host/direct.rs#L984) |

### RV-601 — `manage()` 시한 보고가 `accepted`를 두 번 읽어 `totals.records`와 `unconfirmed`가 어긋날 수 있다 (P3)

**[리뷰어]** 이번 커밋에서 `manage()`의 시한 보고도 `books.unconfirmed(unsynced, failed)`를 호출하게 바뀌었다. `manage()`는 `core.control().close()` 뒤라도 진행 중인 생산자 호출(`active_calls > 0`)이 끝나기 전에 시한이 지나면 `Incomplete` 보고를 만든다. 이미 `enter()`와 `closing` 검사를 통과한 생산자는 `close()` 뒤에도 `numbers.accept(self.producer_id, sequence)`를 실행할 수 있다. 앞선 파일의 발행 실패나 체크포인트 IO 오류로 `io_failed == true`이고 직전 기록(`1..=N`)까지는 모두 동기화되어 `unsynced`가 비어 있는 상태에서, `books.report(false, true)`가 `self.numbers.read(&mut counts)`로 `totals.records = N`과 `unsynced = []`를 읽은 직후 생산자가 `numbers.accept(0, N + 1)`을 실행하면, 바로 이어지는 `facade_report` 안의 `books.unconfirmed([], true)`가 `self.numbers.read(&mut counts)`를 다시 호출해 `unconfirmed = [1..=N+1]`을 반환한다. 결과적으로 같은 `Incomplete` 보고서 안에서 `core.totals.records`는 `N`(또는 `0`)인데 `unconfirmed`는 `N + 1`(또는 `1`)까지 싣는 불일치가 가능하다. (`publish_files` 호출처는 `manage()` 종료 뒤 `active_calls == 0` 이후라 영향이 없고, 배분 경로는 `active_calls == 0` 뒤에만 `shutdown_ranges`를 얼린다.) 코드 경로로 확인했으며 두 읽기 사이에 `accept()`를 강제하는 시험은 실행하지 않았다. [Books::read](../../../crates/dot-logger/src/logger/host/direct.rs#L701) · [Books::unconfirmed](../../../crates/dot-logger/src/logger/host/direct.rs#L721) · [manage 시한 보고](../../../crates/dot-logger/src/logger/host/direct.rs#L984) · [접수 순서](../../../crates/dot-logger/src/capture/mod.rs#L909) · [accept 호출](../../../crates/dot-logger/src/capture/mod.rs#L1017)

`Books::report`가 읽은 단일 스냅샷(`counts`)에서 `unsynced`와 전체 `accepted` 범위를 함께 만들거나 스냅샷을 넘겨 `Books::unconfirmed`가 `self.numbers.read()`를 다시 부르지 않게 한다.

- **[처리담당] RV-601:** 수용. `Books::unconfirmed`가 번호를 다시 읽지 않고, 바로 앞의 `Books::report`가 읽어 둔 값(`counts`)에서 범위를 만든다. 시험 `a_record_accepted_meanwhile_is_in_no_part_of_the_report`가 두 단계 사이에 기록 둘(그 작성자의 다음 기록과 다른 작성자의 첫 기록)이 접수되는 순서를 그대로 만든다. 고치기 전에는 범위에 그 둘이 들어가 실패했다.

### 검증 범위

- **실제로 실행한 확인:** `git diff --check ef2b5e92 ee4d6da0` 통과. 측정 잠금 `/tmp/dot-logger-measure.lock` 아래 별도 `CARGO_TARGET_DIR=/tmp/dot-logger-rev136-target`, Linux Rust 1.96.0에서 다음을 실행해 모두 통과했다:
  - `cargo fmt --check`
  - `cargo clippy --offline --locked -p dot-logger --all-features --all-targets -- -D warnings`
  - `cargo clippy --offline --locked -p dot-logger --no-default-features --all-targets -- -D warnings`
  - `cargo test --offline --locked -p dot-logger --all-features --lib -- a_deadline_report_names_records_by_the_failure_it_says` (1 passed)
  - `cargo test --offline --locked -p dot-logger --no-default-features --lib -- a_deadline_report_names_records_by_the_failure_it_says` (1 passed)
  - `cargo test --offline --locked -p dot-logger --all-features --lib -- logger::path_tests` (33 passed)
  - `cargo test --offline --locked -p dot-logger --all-features --lib -- a_publication_after_the_deadline_is_late_even_when_closed` (1 passed)
  - `cargo test --offline --locked -p dot-logger --all-features --test tc_013_facade -- f5_file_failure_is_reported_and_never_success` (1 passed)
- **읽기만 한 확인:** `host.rs` (`facade_report`, `publish_files`, `files`, `file_thread`, `io_main`, 배분 경로 시한 보고), `host/direct.rs` (`Books`, `Writing`, `run`, `manage`), `progress.rs`, `capture/mod.rs` (`try_record_small`, `classify`, `accept`), `control/mod.rs` (`drive_shutdown`, `shutdown_ranges`), `logger/mod.rs` (`FacadeReport`), `logger/tests.rs` (`shutdown_held`, `expire_when`, `a_deadline_report_names_records_by_the_failure_it_says`), `TASK-065.md` 「번호와 수」, 계약 §26.
- **미실행:** Rust 1.85, Windows·macOS 로컬 실행, 전체 테스트 스위트, Miri, 성능 재측정, 두 `numbers.read()` 사이 경합 강제 시험. 현재 HEAD `ee4d6da0`의 세 OS CI run `52228584323`은 확인 시점 진행 중이었다.

## 14. 8차 재확인 (2026-12-28, `ee4d6da0..411e4569`, 리뷰 세션 `61e5d617`)

**Pass (`Resolved`).** RV-601 해소, 신규 0건이다. 다음 지적 번호는 `RV-602`다.

| 지적 | 상태 | 재확인 결과 |
|---|---|---|
| RV-601 | Resolved | `Books::unconfirmed`가 `self.numbers.read()`를 다시 호출하지 않고 직전 `Books::report`가 채운 `self.counts.borrow()`에서 범위를 만든다. `manage()` 시한 보고(985~986줄)와 `run()`의 `publish_files` 구간(859~886줄) 어느 쪽에서도 `books.report`와 `books.unconfirmed` 사이에 `books.read`가 호출되지 않으므로, 한 보고서의 `totals`와 `unconfirmed`가 항상 같은 스냅샷에서 계산된다. 새 단위 시험 `a_record_accepted_meanwhile_is_in_no_part_of_the_report`는 `books.report`와 `books.unconfirmed` 사이에 기존·신규 생산자 기록이 각각 접수되는 순서를 직접 재현해 `totals.records` 범위만 반환함을 검증한다. [Books::unconfirmed](../../../crates/dot-logger/src/logger/host/direct.rs#L722) · [회귀 시험](../../../crates/dot-logger/src/logger/host/direct.rs#L1509) |

### 한 보고 안의 개별 읽기 점검 결과 (신규 지적 0건)

- **`Books::counts` 스냅샷 수명:** `self.counts.borrow_mut()`은 `Books::read` 한 곳이며, 호출처는 `manage()`의 telemetry 샘플링(928줄), `manage()` 시한 보고(985줄), `run()` 최종 보고(859줄)뿐이다. 보고 생성과 `books.unconfirmed` 사이에 덮어쓰기나 재진입 대여 경로가 없다.
- **`sync_failed` · `io_failed` 순서:** 쓰기 쪽이 `io_failed` 뒤 `sync_failed`를 `Release`로 쓰고(`direct.rs:560-561`, `625-626`), 읽기 쪽이 `Books::report`에서 `sync_failed`(`Acquire`)를 먼저 읽은 뒤 `facade_report`에서 `io_failed`(`Acquire`)를 읽으므로 `sync_failed == true`인데 `io_failed == false`인 모순은 불가능하다.
- **기타 관측 필드:** `producer_calls`, `sync_in_flight`, `writers_outstanding`은 각자 독립된 상태 관측값이며, `publish_files`의 `files(cells, ...)`는 셀 배열을 한 번 읽어 `Files`로 넘긴다. (참고: `worker_failed`와 `io_failed`는 기존 `host.rs:911-912`·`1274-1277` 및 `direct.rs:624-625`에서 모두 `worker_failed`를 먼저 쓰고 먼저 읽어 panic 직후 `worker_failed == true, io_failed == false`의 좁은 창은 이론상 존재하나, 이 경우에도 `report.is_success()`는 `false`이며 이번 변경으로 도입된 결함이 아니므로 지적으로 올리지 않았다.)

### 검증 범위

- **실제로 실행한 확인:** `git diff --check ee4d6da0 411e4569` 통과. 측정 잠금 `/tmp/dot-logger-measure.lock` 아래 별도 `CARGO_TARGET_DIR=/tmp/dot-logger-rev136-target`, Linux Rust 1.96.0에서 다음을 실행해 모두 통과했다:
  - `cargo fmt --check`
  - `cargo clippy --offline --locked -p dot-logger --all-features --all-targets -- -D warnings`
  - `cargo clippy --offline --locked -p dot-logger --no-default-features --all-targets -- -D warnings`
  - `cargo test --offline --locked -p dot-logger --all-features --lib -- logger::host::direct::tests` (7 passed, 새 시험 포함)
  - `cargo test --offline --locked -p dot-logger --no-default-features --lib -- logger::host::direct::tests` (7 passed, 새 시험 포함)
  - `cargo test --offline --locked -p dot-logger --all-features --lib -- a_deadline_report_names_records_by_the_failure_it_says` (1 passed)
  - `cargo test --offline --locked -p dot-logger --no-default-features --lib -- a_deadline_report_names_records_by_the_failure_it_says` (1 passed)
  - `cargo test --offline --locked -p dot-logger --all-features --lib -- logger::path_tests` (33 passed)
  - `cargo test --offline --locked -p dot-logger --all-features --test tc_013_facade -- f5_file_failure_is_reported_and_never_success` (1 passed)
- **읽기만 한 확인:** `host/direct.rs`의 `Books::counts` 전체 사용처 및 `manage()`/`run()` 보고 생성 경로, `host.rs`의 `facade_report`·`publish_files`·`file_thread`, 새 시험 `a_record_accepted_meanwhile_is_in_no_part_of_the_report`.
- **미실행:** Rust 1.85, Windows·macOS 로컬 실행, 전체 테스트 스위트, Miri, 세 OS CI(재확인 뒤 실행 예정).
