# REV-131 — TASK-065 설계(`ADR-020_direct_file_path.md`, `TASK-065.md`) 독립 리뷰

| 항목 | 내용 |
|---|---|
| 일자 / 리뷰어 | 2026-12-26 / Gemini Neon (High) (독립 리뷰 전용 세션 `21e2bf2a`, `orca_session_id:21e2bf2a-1a78-4bfc-9e56-7d74aa6dcc29`) |
| 요청 | 개발 세션 `cba2d9c1`의 REV-131 TASK-065 설계(제품 코드 수정 전) 리뷰 요청(지적 번호 `RV-564`부터) |
| 대상 | 작업 트리 `/data/build/wt-064`, 브랜치 `feature/task-064-cpu-cost`, `git diff 190aa368..85112cd3` ([ADR-020_direct_file_path.md](../../03_design_artifacts/adrs/ADR-020_direct_file_path.md), [TASK-065.md](../../04_implementation/tasks/TASK-065.md), `adr_registry.md`, `task_registry.md`, `TASK-064.md`, `project_state.md`), 근거 코드 `crates/dot-logger/src/{logger,routing,completion,control,storage,capture,loss.rs}` |
| 종합 판정 | **Pass** (1차 재확인 완료, `3c23ef63` — 기존 `RV-564`~`RV-570` 7건 모두 해결, 대안 3건 코드·동시성 검증 통과, 신규 지적 0건) |
| 상태 | **Resolved** |

## 1. 요약정리

**쓰기 스레드 + 평소 잠드는 관리 스레드 분리, 2배 링, `S1 → S2(특성화 시험) → S3(내부 스위치 + 1.4배 관문) → S4 → S5 → S6` 단계 설계의 큰 방향은 탄탄하다.** 그러나 현재 코드(`crates/dot-logger/src/`)와 줄 단위로 대조한 결과, **설계대로 바로 구현하면 동시성 스냅샷 찢어짐·언더플로(`RV-564`), `completion::Registry`·`Router`·`ControlOwner` 강결합 충돌(`RV-565`), 중요 기록 예약 및 동기화 끊는 점 선점 레이스(`RV-566`)**가 발생한다(P1 3, P2 3, P3 1). Human에게 설계 승인을 묻기 전에 `ADR-020`과 `TASK-065.md`의 빈틈을 먼저 닫아야 한다.

- **핵심 P1 3건(Human 승인·구현 전 보완 필수):**
  1. **`RV-564` (P1) — 번호/수 스냅샷 찢어짐 및 `unconfirmed`/`Unconfirmed` 계약 모호성:** `written`·`failed`·`settled`·`accepted`를 개별 `AtomicU64`로 읽으면 관리 스레드가 `Incomplete`/종료 보고를 만들 때 `written + failed != settled` 또는 `accepted - written - failed` 언더플로가 발생한다. `written = settled - failed`로 단순화하고 `(settled, failed, synced)`를 단일 라이터 seqlock으로 묶어야 한다. 또한 `unconfirmed` 시작 번호(`synced + 1 ..= accepted`)와 `Incomplete` 시점의 `Cause::Unconfirmed` 중복 계수 금지 경계를 못 박아야 한다.
  2. **`RV-565` (P1) — 현재 코드 결합 경계(`completion::Registry`, `ActiveCall`, `Router`, `ControlOwner`) 및 종료 순서 미설계:** 현재 코드에서 `enable_config_updates`(`capture/mod.rs:341`), `enable_loss_tracking`(`capture/mod.rs:374`), `ConfigUpdates::ready()`(`config_update.rs:302`), `ActiveCall`/`active_calls()`(`completion/mod.rs:814,884`, `prove_loss_quiescent` 조건)가 **모두 `completion::Registry`에 직접 결합**되어 있고, `open_logs`는 `Router::writer_budget`에, `SegmentLog::sync_work`는 `ControlOwner`의 `SyncWork`에 결합되어 있다. 또한 관리 스레드의 `DeletionThread` 종료 순서(쓰기 스레드 join 이후)와 쓰기 스레드 panic 시 즉시 깨움·`CELL_FAILED` 처리가 빠져 있다.
  3. **`RV-566` (P1) — 중요 기록 예약(`important_slots`) × 2배 링 계약 누락 및 동기화 끊는 점 선점 레이스:** `small_slots`만 2배로 늘리고 `important_slots` 처리를 정하지 않으면 `normal_limit = slots - important_slots` 계약이 변질된다. 또한 `try_record_small`이 `accepted`를 올리고 `rtrb` 게시 직전에 선점되면 쓰기 스레드가 `cutoff = accepted`를 링에서 못 찾는 레이스가 생긴다(`rtrb` 게시 뒤에 `accepted` 저장으로 원천 제거).
- **P2 3건·P3 1건:**
  4. **`RV-567` (P2) — 공개 API 문구 모순 및 메모리/배치 경계:** "공개 API 이름·형태 그대로"와 "`Plan`·`Health`에 경로 추가"의 모순을 `#[non_exhaustive]` 필드 추가로 정리하고 `NFR-008` 상한(53/60)·`Plan::batch_records` 기준·작은 `small_slot_bytes`(16~64 B) 수동 예산 비증가를 명시한다.
  5. **`RV-568` (P2) — 시각 기준점의 절전(suspend) 복귀 오차 누락 및 선점 스파이크 방지:** Linux(`CLOCK_MONOTONIC`)·macOS(`mach_absolute_time`)는 절전 중 멈추므로 복귀 직후 기준점 재동기화 전까지 절전 시간만큼 벽시계가 과거로 찍힌다. macOS/Windows 슬루 오차(`≤ 50 µs`)와 `m0 → SystemTime → m1` 브래킷 갱신을 명시한다.
  6. **`RV-569` (P2) — `S1`의 `E7a` 분리(`S1a`/`S1b`), `S3` 관문 측정 조건 명시, 빠진 핵심 시험 4건(멈춘 디스크 `shutdown` 시한 `Incomplete`, 쓰기 스레드 `panic`, 배치 부분 실패, 멈춤 중 1·2차 `set_channel` + 다중 생산자 기아 방지).**
  7. **`RV-570` (P3) — 스레드 수/스택 문구(`io_threads.min(1)`) 명확화 및 Human 승인 질문(Q1~Q3)에 절전 오차·`Plan`/`Health` 필드 추가 반영.**

### 검증 경계 (확인한 것 vs 확인하지 않은 것)

- **직접 확인(정적 코드·설계 대조):**
  - `git diff 190aa368..85112cd3` 6개 파일([ADR-020_direct_file_path.md](../../03_design_artifacts/adrs/ADR-020_direct_file_path.md), [TASK-065.md](../../04_implementation/tasks/TASK-065.md) 등) 전수 읽기.
  - 현재 제품 코드 직접 대조: `logger/mod.rs`(`Plan`, `FacadeReport`, `Logger::start`, `set_channel`), `logger/health.rs`(`Health`, `OutputStatus`, `Shared`), `logger/budget.rs`(파티션·`Boundary::Written`·`batch_records`·`important_slots`), `logger/host.rs`(`open_logs`, `acknowledge`, `configure`, `run`, `facade_report`, `unconfirmed`), `capture/mod.rs`(`input_entry_bytes`, `enable_config_updates`, `enable_loss_tracking`, `try_record_small`), `completion/mod.rs`(`ActiveCall`, `active_calls`, `pending_revision`), `control/mod.rs`·`control/types.rs`(`ShutdownReport`), `control/config_update.rs`(`ready`), `storage/retention.rs`(`sync_work`, `write_batch`), `loss.rs`(`Bank`, `Scope`, `Cause`).
- **미실행:** 빌드·테스트·벤치마크(설계 문서 전용 리뷰, 제품 코드 변경 없음).

## 2. 파일 변경표

| 구분 | 파일 | 내용 |
|---|---|---|
| 생성 | 이 리뷰 문서 | REV-131 판정과 근거 (`project_state.md`는 리뷰 문서 단독 커밋 요청에 따라 미수정) |
| 검토(생성) | [ADR-020_direct_file_path.md](../../03_design_artifacts/adrs/ADR-020_direct_file_path.md) | 단일 파일 출력 직접 경로 설계 결정(Proposed) |
| 검토(수정) | [TASK-065.md](../../04_implementation/tasks/TASK-065.md), `adr_registry.md`, `task_registry.md`, `TASK-064.md`, `project_state.md` | TASK-065 상세 설계·단계·관문·Human 결정 질문 |

## 3. 클래스(타입) 변경표

제품 코드 변경은 없다. 설계상 추가/변경 예정인 주요 내부·공개 경계는 `Plan`·`Health`(경로 필드 추가 예정), `CaptureCore`(`ActiveCall`/진행 중 호출 수 분리 필요), `ConfigUpdates`(`Registry` 없는 `ready` 판정 필요), `SegmentLog`(`SyncWork` 없는 `synchronize_direct` 필요), 생산자별 진행 번호 seqlock 구조체이다.

## 4. 리뷰 포인트

| ID | 중요도 | 위치·계약 | 문제 요약 | 처리 제안 | 처리담당 판정 | 상태 |
|---|---|---|---|---|---|---|
| RV-564 | P1 | [TASK-065.md:54-81](../../04_implementation/tasks/TASK-065.md#L54), `logger/mod.rs:401`, `control/types.rs:127` | ① 5개 개별 `AtomicU64`(`accepted`·`settled`·`written`·`failed`·`synced`)의 읽기/쓰기 순서 미비로 관리 스레드가 읽을 때 `written + failed != settled` 또는 `accepted - written - failed` 언더플로 발생 가능. ② `unconfirmed` 시작점("멈춘 번호")이 `settled`인지 `synced`인지 모호. ③ `Incomplete` 시점에 `Cause::Unconfirmed`를 올리면 이후 쓰기 스레드가 완료한 기록과 중복/모순됨 | `written = settled - failed`로 단순화하고 `(settled, failed, synced)`를 쓰기 스레드 단독 seqlock(`seq: AtomicU64`, panic 시 `worker_failed` 방어)으로 스냅샷 읽기. `unconfirmed`는 `synced + 1 ..= accepted`로 명시, 동기화 실패 시 `sync_failed`/`io_failed` 설정 명시, `Cause::Unconfirmed`는 쓰기 종료 후 최종 미완료분만 계수 | 수용(대안) | Resolved |
| RV-565 | P1 | [TASK-065.md:27-90](../../04_implementation/tasks/TASK-065.md#L27), `capture/mod.rs:341,374`, `completion/mod.rs:814,884`, `config_update.rs:302`, `host.rs:341,851,902`, `storage/retention.rs:1145` | ① `enable_config_updates`, `enable_loss_tracking`, `ConfigUpdates::ready()`(`!registry.pending_revision`), `ActiveCall`/`active_calls()`(`prove_loss_quiescent` 조건)가 모두 `completion::Registry`에 직접 결합. ② `open_logs`(`Router::writer_budget`)와 `SegmentLog::sync_work`(`ControlOwner` `SyncWork`)도 기존 구조에 결합. ③ 관리 스레드의 `DeletionThread` 종료 순서(쓰기 스레드 join 이후)와 쓰기 스레드 panic 시 즉시 깨움·`CELL_FAILED` 미설계 | `ActiveCall`/`active_calls()`를 `CaptureCore`로 분리, 완료 칸 없는 `enable_loss_tracking`·`enable_config_updates`(`settled >= cutoff` 판정) 경로와 `WriterBudget` 직접 구성·`SegmentLog::synchronize_direct()` 설계를 명시. 관리 스레드가 `scope` 바깥 소유자(Reaper·`mailboxes`·`held`)로 쓰기 스레드 join 뒤 `DeletionThread` 종료 및 panic 즉시 깨움 규약 명시 | 수용 | Resolved |
| RV-566 | P1 | [TASK-065.md:46,69,93](../../04_implementation/tasks/TASK-065.md#L46), `capture/mod.rs:243,925` | ① 링 `small_slots` 2배 확대 시 `important_slots`를 `I`로 둘지 `2I`로 늘릴지 누락(`normal_limit = slots - important_slots` 계약 변질 위험). ② 동기화 끊는 점(`cutoff = accepted`)에서 `accepted` 저장 후 `rtrb` 게시 전 OS 선점되면 쓰기 스레드가 링에서 `cutoff`를 못 찾는 레이스 발생 | `important_slots`의 2배 적용 여부(권고: `2I`로 비율·여력 보존, `Plan::writer_quota` 표기 정의)를 못 박는다. `try_record_small`에서 **`rtrb` 게시 뒤에 `accepted.store(Release)`**를 두어 선점 레이스를 원천 제거하고, 진행 중 `pending_sync_cutoff` 유지 규칙을 명시 | 수용(대안) | Resolved |
| RV-567 | P2 | [ADR-020:16,36](../../03_design_artifacts/adrs/ADR-020_direct_file_path.md#L16), [TASK-065.md:39,93-95,122](../../04_implementation/tasks/TASK-065.md#L39), `budget.rs:774` | ① "공개 API 이름·형태 그대로"와 "`Plan`·`Health`에 경로 추가" 문구가 충돌. ② 2배 링에서 `Plan::batch_records` 상한(`budget_records / 2`) 기준 미명시, 수동 `memory_bytes` + 작은 `small_slot_bytes`(16~64 B)에서 2배 `QueuedRecord`(~160 B)가 기존 예산을 초과할 위험 | `#[non_exhaustive]`인 `Plan`·`Health`에 추가할 필드명·타입(기존 이름·형태 불변, `NFR-008` facade 심볼 60개 상한 확인)을 명시. `batch_records` 기준과 최소 슬롯 크기(16~64 B)·다중 생산자에서의 `need_new <= need_old` 사전 계산 검증을 설계에 포함 | 수용 | Resolved |
| RV-568 | P2 | [TASK-065.md:98-103](../../04_implementation/tasks/TASK-065.md#L98), [ADR-020:35](../../03_design_artifacts/adrs/ADR-020_direct_file_path.md#L35) | ① **절전(suspend) 복귀 오차 누락:** Linux(`CLOCK_MONOTONIC`)·macOS(`mach_absolute_time`)에서 `Instant`는 절전 중 멈춰 복귀 직후 기준점 재동기화 전까지 절전 시간만큼 벽시계가 과거로 찍힘. ② 기준점 계산(`real - mono`) 중 선점되면 수 ms 튄 오프셋이 저장될 수 있음 | `ADR-020`과 `TASK-065.md`에 절전 복귀 오차와 macOS/Windows 슬루 오차 상한(`≤ 50 µs` @ 100 ms 주기)을 정확히 적고, `m0 → SystemTime → m1` 브래킷(`m1 - m0 < 50 µs`일 때만 갱신)을 설계에 추가 | 수용 | Resolved |
| RV-569 | P2 | [TASK-065.md:107-118](../../04_implementation/tasks/TASK-065.md#L107) | ① `S1`에 순수 내부 낭비(`E8`·`E9`)와 사용자 가시 동작·Human Q2 승인 대상인 `E7a`가 혼재. ② `S3` 관문의 측정 조건(SSD, 회차, `outside_cores <= 0.5`) 미명시. ③ 핵심 시험 4건(디스크 멈춤 중 `shutdown` 시한 `Incomplete`, 쓰기 스레드 `panic`, 배치 부분 실패, 멈춤 중 1·2차 `set_channel` + 다중 생산자 기아 방지)이 단계 표에 누락 | `S1`을 `S1a`(E8·E9)와 `S1b`(E7a)로 분리. `S3` 관문에 측정 조건(SSD, 10만·50만, 3회 × 2묶음, `outside_cores <= 0.5`) 명시. S2/S3/S5에 누락 시험 4건(S5 큰 기록 시 `bytes_per_turn` 공정 상한 포함) 추가 | 수용 | Resolved |
| RV-570 | P3 | [TASK-065.md:28,125-131](../../04_implementation/tasks/TASK-065.md#L28) | ① "스레드 수와 스택 예산은 지금과 같다"에 단일 파일 출력(`io_threads.min(1) = 1`) 전제 보충 필요. ② Human 결정 표(Q1~Q3)에 절전 오차(Q2)·`Plan`/`Health` 경로 필드 추가(Q1)를 짧게 반영하면 승인 범위가 완전해짐 | 괄호 설명과 Q1/Q2 요약 문구 한 줄씩 보강 | 수용 | Resolved |

## 5. 상세 내역

### RV-564 (P1) — 번호/수 스냅샷 찢어짐과 `unconfirmed`/`Unconfirmed` 계약 모호성

**[리뷰어]**

1. **비원자적 스냅샷 찢어짐 및 언더플로 (`TASK-065.md:57-67`):**
   - 현재 설계는 생산자마다 5개 원자 변수(`accepted`, `settled`, `written`, `failed`, `synced`)를 두고 *"읽는 쪽은 `settled`를 먼저, `accepted`를 나중에 읽는다"*, *"`pending = accepted - written - failed`"*라고만 적었다.
   - `written`과 `failed`의 발행·읽기 순서가 빠져 있어, 쓰기 스레드가 한 배치의 부분 실패(앞 `W`건 성공, 뒤 `F`건 실패)를 갱신하는 동안 관리 스레드가 `Incomplete` 보고를 읽으면:
     - `accepted`를 먼저 읽고 그 뒤에 쓰기 스레드가 새 배치의 `written`을 올리면 **`written + failed > accepted`로 `accepted - written - failed` 언더플로**(디버그 panic, 릴리스 `u64::MAX` 래핑).
     - `written`과 `failed` 사이에서 찢어지면 **`written + failed != settled`**가 되어 `complete + failed + pending != records`가 깨진다.
   - **단순화 및 해결:** `written`은 별도 원자 변수로 둘 필요 없이 `settled - failed`로 유도하고, 쓰기 스레드 단독 작성인 `(settled, failed, synced)`를 **짝수/홀수 `seq: AtomicU64` seqlock**(배치당 1회, CAS 없음)으로 묶는다. 읽는 쪽(관리 스레드)은 `seq` 짝수 스냅샷으로 `(settled, failed, synced)`를 읽은 **다음에** `accepted.load(Acquire)`를 읽는다(쓰기 스레드가 홀수 `seq` 상태에서 panic할 수 있으므로 `worker_failed` 확인 및 `catch_unwind`에서 `seq` 마감). 이러면 언제 읽어도 `synced ≤ settled ≤ accepted`, `written = settled - failed`, `pending = accepted - settled`, `complete + failed + pending == accepted`가 수학적으로 보장된다.
2. **`unconfirmed` 범위와 `sync_failed`/`io_failed` (`TASK-065.md:68, 76`):**
   - `logger/mod.rs:401`의 공개 계약은 *"Producer ranges frozen at close whose synchronization was not confirmed"*다. 따라서 `unconfirmed`의 시작 번호는 `settled`가 아니라 **`synced + 1 ..= accepted`**(`synced < accepted`인 생산자만)로 명시해야 동기화 실패·종료 시한 초과 때 기존 경로와 의미가 일치한다. 또한 동기화 오류 시 `ShutdownReport.sync_failed = true` 및 `FacadeReport.io_failed = true` 설정을 명시한다.
3. **`Incomplete` 시점 `Cause::Unconfirmed` 중복 계수 방지 (`TASK-065.md:78`):**
   - 종료 시한 초과 시 관리 스레드는 `Shutdown::Incomplete`를 돌려주고 쓰기 스레드는 이어서 쓴다. 이때 `Incomplete` 시점에 손실 계수기에 `Cause::Unconfirmed`를 올리면 이후 쓰기 스레드가 파일에 성공적으로 쓴 기록과 모순된다. `Incomplete`에서는 `FacadeReport::unconfirmed` 범위만 보고하고, `Cause::Unconfirmed`는 쓰기 스레드가 끝내지 못한 채 중단(panic/강제 종료)된 최종 시점에만 계수한다.

**[처리담당]** 수용, 방법은 조금 다르다. `written`을 없애고 `settled − failed`로 구한다. 셋을 묶는 것은 seqlock 대신 잠금 하나로 한다. 묶음마다 한 번이고 제어 스레드는 만지지 않아 비용이 없고, 직접 만든 동시성 장치를 새로 두지 않아도 된다. panic 뒤에도 값은 한 번에 바뀐 상태다. 확인되지 않은 범위는 `synced + 1`부터, `Incomplete`에서는 `Unconfirmed`를 세지 않는다고 적었다.

**[리뷰어 1차 재확인 (`3c23ef63`)]** 대안 ①(묶음당 1회 `Mutex`) 검증 완료: RT 제어 스레드가 만지지 않고, 디스크 I/O 대기 중에는 잡지 않으며, 비경합 잠금·해제 비용은 256건당 ~0.15 cyc/rec로 사실상 0이다. 커스텀 seqlock보다 단순하고 panic 후에도 일관성이 보장된다. `unconfirmed`(`synced + 1 ..= accepted`), `sync_failed`/`io_failed`, `Incomplete` 미계수 모두 반영 확인. **Resolved.**

### RV-565 (P1) — 현재 코드 결합 경계(`Registry`·`ActiveCall`·`Router`·`ControlOwner`) 및 종료 순서 미설계

**[리뷰어]**

현재 제품 코드를 직접 확인한 결과, 새 경로가 완료 장부(`completion::Registry`)와 `Router`/`ControlOwner` 없이 서려면 설계에 명시해야 할 코드 결합 3곳이 있다:

1. **`completion::Registry` 강결합 4곳:**
   - `capture/mod.rs:341`: `CaptureOwner::enable_config_updates`가 `core.completion.as_deref().ok_or(Untracked)?`를 요구.
   - `capture/mod.rs:374`: `CaptureOwner::enable_loss_tracking`이 `core.completion.as_mut().ok_or(InvalidCompletion)?`를 요구.
   - `control/config_update.rs:302`: `ConfigUpdates::ready()`가 `!registry.pending_revision(old)`를 호출.
   - `completion/mod.rs:814, 884` & `logger/host.rs:851`: 진행 중 `try_log` 호출을 세는 `ActiveCall`과 `active_calls()`가 **`completion::Registry` 안에만** 있으며, `host.rs:851`의 `core.prove_loss_quiescent()`와 `TASK-065.md:86`("진행 중인 호출이 없으면 마지막으로 동기화")가 이에 의존한다.
   - **해결 설계 명시 필요:** `ActiveCall`/`active_calls()`를 `CaptureCore`로 이동하고, 새 경로용 `enable_loss_tracking(targets)`·`enable_config_updates_direct()`(은행 재사용 판정은 `consumed >= cutoff`, 즉 쓰기 스레드가 `flush` 후 `settled` 갱신 시 `updates.consumed(p, settled)` 호출로 `pending_revision` 대체)를 설계에 명시한다.
2. **`Router` 및 `ControlOwner` 결합 2곳:**
   - `logger/host.rs:341`: `open_logs`가 `router.writer_budget(target)`에서 `WriterBudget`을 얻는다 → `CaptureCore`의 `loss::Bank` + `session_id` + `MemoryBudget`으로 `WriterBudget`을 직접 구성하는 경로 필요.
   - `storage/retention.rs:1145`: `SegmentLog::sync_work`가 `ControlOwner`의 `SyncWork`를 받는다 → 쓰기 스레드가 직접 부르는 `SegmentLog::synchronize_direct()`(`poll_published` → `settle` → `writer.synchronize()` → `store.sync_directory()` → `synced()` → `active.visible = active.range`)와 `ShutdownReport` 15개 필드 채움 규칙 명시 필요.
3. **관리 스레드·쓰기 스레드·`DeletionThread` 수명과 panic 종료 규약 (`logger/host.rs:250-270, 880-965`):**
   - 관리 스레드가 바깥 소유자(`mailboxes`, `held`, `commands`, 마지막 Reaper 루프)를 맡고 `std::thread::scope` 안에서 쓰기 스레드와 `DeletionThread`를 띄운다.
   - 반드시 **쓰기 스레드 `finish()` 및 join 완료 뒤에 `DeletionThread::poll_stopped()`**를 호출해야 `Work::Publish`/`Work::Close` 유실을 막는다(`host.rs:902` 불변식).
   - 쓰기 스레드가 `catch_unwind` 안에서 panic하면 즉시 `core.close()`(접수 닫기) + `worker_failed` 설정 + 관리 스레드 명령 통로로 알림을 보내야 관리 스레드가 `CELL_FAILED`와 `DeletionThread` 정리를 즉시 끝내고 `Logger::shutdown`이 5초 `Unresponsive`까지 기다리지 않는다.

**[처리담당]** 수용. 「지금 코드에서 떼어 낼 곳」 표를 넣고 S2에서 동작을 바꾸지 않고 먼저 나눈다. 종료 순서(쓰기 스레드 join 뒤 보조 스레드), panic 때의 알림, 보고 필드를 채우는 규칙을 적었다.

**[리뷰어 1차 재확인 (`3c23ef63`)]** `TASK-065.md:67,85-103`에 코드 분리 5항목, 종료 순서(쓰기 스레드 join 뒤 보조 스레드), panic 즉시 깨움, `ShutdownReport` 필드 채움 규칙 모두 반영 확인. **Resolved.**

### RV-566 (P1) — `important_slots` × 2배 링 계약 및 동기화 끊는 점 선점 레이스

**[리뷰어]**

1. **중요 기록 예약(`WriterQuota::important`) 처리 누락 (`TASK-065.md:69, 93`, `capture/mod.rs:243`):**
   - `capture/mod.rs:243`은 `normal_limit = quota.slots - quota.important_slots`로 일반 기록을 제한한다.
   - `TASK-065.md:93`은 `small_slots`를 2배로 잡는다면서도 `important_slots`를 `I` 유지할지 `2I`로 늘릴지 정하지 않았다. `I`를 그대로 두면 `important_slots = S - 1` 구성에서 일반 기록 한도가 `1 → S + 1`로 바뀌고, 기존 구조의 완료 장부 예약분(`important_reserve`)만큼의 보호 여력도 줄어든다. **`important_slots`도 2배(`2I`)로 맞출지(권고: `2I`)와 `Plan::writer_quota` 표시 기준(사용자 요청값 vs 내부 2배값)**을 설계에 확정한다.
2. **동기화 끊는 점(`cutoff = accepted`) 선점 레이스 (`TASK-065.md:46`, `capture/mod.rs:925`):**
   - `prototypes.diff`의 `capture/mod.rs:925`는 `accepted.store(sequence, Release)`가 `records.fill_from_iter(...)`보다 **앞에** 있다. 제어 스레드가 `accepted`를 올리고 `rtrb` 게시 직전에 OS 선점되면, 쓰기 스레드가 `cutoff = N`을 잡았는데 링에는 `N - 1`까지만 들어와 있어 `cutoff`까지 쓸 수 없는 레이스가 생긴다.
   - **단순화 및 해결:** `try_record_small`에서 **`records.fill_from_iter(...)`(rtrb Release 게시) 뒤에 `accepted.store(sequence, Release)`**를 실행하면, 쓰기 스레드가 `accepted`에서 `N`을 본 순간 `N`은 이미 링에 100% 게시되어 있어 선점 레이스가 원천 제거된다(종료 시에는 `active_calls() == 0` 대기로 두 작업 모두 완료 보장).

**[처리담당]** 문제는 수용, 해결은 둘 다 다르게 했다. ① **예약은 `I`를 유지한다.** 지금 구조가 디스크가 멈췄을 때 받는 일반 기록은 링의 `S − I`에 복사본 `S`를 더한 `2S − I`이고, 완료 칸(`2S`)의 예약 `I`도 같은 값을 낸다. `2I`로 하면 `2S − 2I`로 줄고, 예로 든 `I = S − 1`에서는 `S + 1`이 2가 된다. ② **`accepted`는 링에 넣기 전에 올리는 지금 순서를 둔다.** 뒤로 옮기면 쓰기 스레드가 그 사이에 기록을 끝내 `settled > accepted`가 되고 RV-564의 음수가 다시 생긴다. 대신 동기화의 끊는 점을 `accepted`가 아니라 링에 보이는 마지막 기록으로 잡아 기다림을 없앤다. 두 경우 모두 시험 목록에 넣었다. 검토하다가 크기가 다른 작성자끼리 여유를 나눠 쓰던 것이 없어지는 점을 찾아 함께 적었다.

**[리뷰어 1차 재확인 (`3c23ef63`)]** 대안 ②·③ 모두 실제 코드(`budget.rs:902` `window = 2 * per_writer`, `completion/mod.rs:167-172` `important_reserve = important_slots`, `completion/mod.rs:843` 일반 한도 `2S − I`)와 동시성 불변식으로 검증 완료:
- 대안 ②(`I` 유지): 지금 구조(링 `S−I` + 복사본 `S` = `2S−I`, 완료 창 `2S−I`)와 새 경로(2배 링 `2S−I`)가 1건까지 정확히 일치한다. `I` 유지가 맞다.
- 대안 ③(`accepted` 링 전 유지 + 링에 보이는 마지막 기록을 끊는 점으로): `accepted`를 뒤로 옮기면 실제로 `settled > accepted` 역전 레이스가 생기므로 지금 순서를 유지하고 링 기준으로 끊는 것이 동시성적으로 옳다(종료 시에는 `active_calls == 0` 확인 후 비우므로 누락 없음).
- 크기가 다른 작성자 간 여유 비공유 명시(`ADR-020:38`, `TASK-065.md:116,177`)도 정확하다. **Resolved.**

### RV-567 (P2) — 공개 API 문구 모순 및 메모리·배치 경계

**[리뷰어]**

1. **공개 API 문구 충돌 (`ADR-020:16, 36`, `TASK-065.md:39, 122`):** `Plan`(`logger/mod.rs:837`)과 `Health`(`logger/health.rs:79`)는 모두 `#[non_exhaustive]`다. 경로 필드를 추가하는 것은 SemVer 호환(additive) 변경이지만, "공개 API의 이름과 형태는 그대로"라는 문장과 어긋난다. **"기존 공개 API의 이름과 형태는 그대로 두고, `#[non_exhaustive]`인 `Plan`·`Health`에 경로 필드(예: `pub direct: bool` 또는 `pub write_path: WritePath`)만 추가한다"**로 정리하고 `NFR-008` facade 심볼 상한(현재 53/60)을 확인한다.
2. **`Plan::batch_records`와 소형 슬롯 수동 예산 검증 (`TASK-065.md:93-95`, `budget.rs:774`):**
   - `budget.rs:774`의 `batch_records = budget.batch_records.min((budget_records / 2).max(1))`를 원래 `WriterQuota`로 계산할지 2배 링으로 계산할지 명시한다.
   - 수동 `Budget::memory_bytes(M)` + 작은 `small_slot_bytes`(예: 16~64 B) 구성에서는 2배 늘어난 `QueuedRecord`(~160 B/슬롯)가 복사본·완료 칸 절감분보다 커질 수 있으므로, S4 전에 16 B · 64 B · 256 B 및 다중 생산자 구성에서 `need_new <= need_old`를 사전 계산으로 확인한다.

**[처리담당]** 수용. 필드를 더한다고 고치고, `batch_records`와 `writer_quota`는 사용자가 정한 값 기준으로 정했다. 메모리 계산은 S4가 아니라 S3에 들어가기 전에 확인한다.

**[리뷰어 1차 재확인 (`3c23ef63`)]** `ADR-020:16,37` 및 `TASK-065.md:39,117-118,170` 반영 확인. **Resolved.**

### RV-568 (P2) — 시각 기준점의 절전 복귀 오차 및 선점 스파이크 방지

**[리뷰어]**

1. **절전(suspend/hibernate) 복귀 오차 누락 (`TASK-065.md:98-103`, `ADR-020:35`):** Linux(`CLOCK_MONOTONIC`)와 macOS(`mach_absolute_time`)에서 `std::time::Instant`는 절전 중 멈추는 반면 `SystemTime`은 계속 흐른다. 기기가 절전에서 깨어난 직후 쓰기/관리 스레드가 기준점을 다시 잡기 전(최대 100 ms, 디스크 멈춤 시 그 이상) 동안 `try_log`의 벽시계 시각은 절전 시간만큼 과거로 찍힌다. 이 사실을 `ADR-020`과 `TASK-065.md`에 분명히 적어야 Human이 Q2를 정확히 판단할 수 있다.
2. **macOS/Windows 슬루 오차 및 선점 스파이크 방지:** macOS(`mach_absolute_time`)와 Windows(`QueryPerformanceCounter`)는 NTP 슬루를 따라가지 않지만 100 ms 주기 재동기화 덕분에 최대 슬루율 500 ppm × 100 ms = `≤ 50 µs` 오차에 그친다. 또한 기준점 갱신 시 `m0 = now_ns(); r = SystemTime::now(); m1 = now_ns();`로 감싸 `m1 - m0 < 50 µs`일 때만 `r - (m0 + m1)/2`를 `AtomicI64`에 저장하면 갱신 도중 OS 선점으로 기준점이 수 ms 튀는 현상을 막을 수 있다.

**[처리담당]** 수용. 경우마다의 오차를 표로 만들고 절전을 넣었다. 앞뒤로 재서 짧을 때만 쓰는 방법도 넣었다.

**[리뷰어 1차 재확인 (`3c23ef63`)]** `ADR-020:36` 및 `TASK-065.md:122-133` 반영 확인. **Resolved.**

### RV-569 (P2) — 단계 분리(`S1a`/`S1b`), `S3` 관문 조건, 빠진 핵심 시험 4건

**[리뷰어]**

1. **`S1` 분리 (`TASK-065.md:109`):** `S1`에 순수 내부 낭비(`E8`·`E9`)와 사용자 가시 동작 변경 + Human Q2 승인 대상인 `E7a`(시각 기준점)가 섞여 있다. `S1a`(E8·E9)와 `S1b`(E7a)로 나누면 Q2 거절/롤백 시 독립적으로 처리할 수 있다.
2. **`S3` 관문 조건 명시 (`TASK-065.md:117`):** `S3` 관문(1.4배 초과 시 S4 중단)에 측정 조건(SSD, 10만·50만 건/s, 최소 3회 × 2묶음, `outside_cores <= 0.5` 재측정 준수)을 명시한다.
3. **빠진 핵심 시험 4건 (S2·S3·S5 추가):**
   - ① **멈춘 디스크 + `Logger::shutdown(짧은 시한)`:** 쓰기 스레드가 `fsync`/`write`에 묶여 있어도 관리 스레드가 시한 내 `Shutdown::Incomplete`를 반환하고, 멈춤 해제 후 최종 `Closed`·파일 발행까지 마치는 시험(`ADR-020` 결정 #4 검증).
   - ② **쓰기 스레드 `panic` 주입 시험:** 접수 즉시 닫힘, `WorkerFailed`, `unconfirmed`, `DeletionThread` 정리 및 5초 `Unresponsive` 미발생 검증.
   - ③ **배치 부분 실패(`Adapter`/`Io`) 시험:** 앞부분 `W`건 `written`, 뒷부분 `F`건 `failed`, 링 반환, `.logger/loss` 원인별 계수 일치 검증.
   - ④ **멈춤 중 1·2차 `set_channel` + 다중 생산자 기아 방지 시험:** 디스크 멈춤 중 1차 성공·2차 `Busy`·해제 후 2차 성공 검증, 다중 생산자 공정성 검증(S5 큰 기록 추가 시 건수 256건 외에 `bytes_per_turn` 상한 함께 명시).

**[처리담당]** 수용. S1a와 S1b로 나누고, 관문의 조건과 시험 표(9가지)를 넣었다. 지금 경로에서 되는 시험은 S2에서 먼저 쓴다.

**[리뷰어 1차 재확인 (`3c23ef63`)]** `TASK-065.md:139-163` 반영 확인. **Resolved.**

### RV-570 (P3) — 스레드 예산 설명 및 Human 승인 질문 보강

**[리뷰어]**

1. `TASK-065.md:28` *"스레드 수와 스택 예산은 지금과 같다"*에 단일 파일 출력(`io_threads.min(1) = 1`, 호스트+IO+삭제 3개 → 관리+쓰기+삭제 3개) 전제를 짧게 보충한다.
2. `TASK-065.md:125-131` Human 결정 표에서 Q1에 `Plan`/`Health` 경로 필드 추가를, Q2에 절전 복귀 오차(최대 100 ms)를 한 마디씩 보태면 승인 범위가 완전히 투명해진다.

**[처리담당]** 수용.

**[리뷰어 1차 재확인 (`3c23ef63`)]** `TASK-065.md:28,175-179` 반영 확인. **Resolved.**

## 6. 요청 6개 질문별 진단 요약

1. **깨지는 계약:** 그대로 구현하면 `unconfirmed` 시작점 모호성, `Incomplete` 시점 `Cause::Unconfirmed` 중복 계수(`RV-564`), `important_slots` × 2배 링 계약 변질(`RV-566`), `Plan`/`Health` 경로 필드 추가와 "공개 API 불변" 문구 충돌(`RV-567`)이 생긴다. 위 항목을 보완하면 RT 무대기·유실 계수·저장 보장·종료 시한·설정 변경 계약은 모두 유지 가능하다.
2. **번호와 수의 순서 틈:** 5개 개별 `AtomicU64` 방식은 부분 실패·진행 중 스냅샷에서 `written + failed != settled` 및 `accepted - written - failed` 언더플로 틈이 있다(`RV-564`). `written = settled - failed` + 단일 라이터 seqlock `(settled, failed, synced)`으로 단순화·차단할 수 있다.
3. **쓰기·관리 스레드 분리의 현재 코드 적합성:** 현재 코드의 `enable_config_updates`, `enable_loss_tracking`, `ConfigUpdates::ready()`, `ActiveCall`/`active_calls()`, `open_logs`(`Router::writer_budget`), `SegmentLog::sync_work`(`ControlOwner` `SyncWork`)가 기존 구조에 결합돼 있어 설계에 분리 경계를 명시해야 한다(`RV-565`). 관리 스레드가 바깥 소유자(Reaper·`mailboxes`·`held`)를 맡고 쓰기 스레드 join 뒤 `DeletionThread`를 끝내면 깔끔하게 나뉜다.
4. **링 두 배·메모리·공정성·동기화 끊는 점:** `important_slots` 2배 여부(`RV-566`), `Plan::batch_records` 기준 및 소형 슬롯(16~64 B) 수동 예산 비증가 사전 확인(`RV-567`), `rtrb` 게시 뒤 `accepted` 저장으로 동기화 끊는 점 선점 레이스 제거(`RV-566`), S5 큰 기록 시 `bytes_per_turn` 상한(`RV-569`)을 보강한다.
5. **시각 기준점(세 OS·절전·디스크 멈춤):** Linux NTP 슬루 서술은 맞으나 Linux/macOS 절전 복귀 시 `Instant` 정지로 인한 과거 시각 오차(최대 100 ms / 디스크 멈춤 시 그 이상)가 빠졌고, macOS/Windows 슬루 오차 상한(`≤ 50 µs`) 및 `m0 → SystemTime → m1` 브래킷 스파이크 방지가 필요하다(`RV-568`).
6. **단계·관문·빠진 시험·단순화:** `S1`을 `S1a`(E8·E9)와 `S1b`(E7a)로 분리하고, `S3` 관문 측정 조건과 핵심 시험 4건을 추가하며(`RV-569`), `written = settled - failed` seqlock과 `rtrb` 후 `accepted` 저장으로 구조를 단순화할 수 있다.

## 7. 1차 재확인 결과 (2026-12-26, `git diff 1afa50be..3c23ef63`)

- **종합 판정:** **Pass (`Resolved`)** — 기존 지적 7건(`RV-564`~`RV-570`) 모두 해결, 대안 3건 코드·동시성 검증 통과, 신규 지적 0건(다음 지적 번호 `RV-571` 유지).
- **대안 3건 검증 요약:**
  1. **`RV-564` 묶음당 1회 `Mutex`:** RT 미접촉, I/O 대기 중 미점유, ~0.15 cyc/rec, seqlock보다 단순·안전 — **승인.**
  2. **`RV-566` 중요 예약 `I` 유지:** `budget.rs:902`(`window = 2S`) 및 `completion/mod.rs:167,843`(`important_reserve = I`, 일반 한도 `2S − I`)와 1건까지 일치 — **승인.**
  3. **`RV-566` `accepted` 링 전 유지 + 링에 보이는 마지막 기록 기준 끊는 점:** `accepted`를 뒤로 옮길 때의 `settled > accepted` 역전을 원천 방지하면서 동기화 대기도 제거 — **승인.** (S3 구현 시 생산자별 `pending_len()`으로 남은 건수를 고정해 끊으면 계속 들어오는 부하에서도 동기화 기아가 없다.)
- **1차 재확인 검증 경계:**
  - **직접 확인(정적 코드·설계 대조):** `git diff 1afa50be..3c23ef63` 3개 파일 전수 확인 및 `completion/mod.rs:167-176,833-855`, `budget.rs:902`, `capture/mod.rs:243` 대조.
  - **미실행:** 빌드·테스트(설계 문서 전용 리뷰).

## 8. 다음 액션

- `REV-131` 통과(`Resolved`). `ADR-020`과 `TASK-065.md`의 Q1~Q3 승인을 Human에게 요청한 뒤 `S1a`부터 구현에 착수한다. (다음 신규 리뷰 `REV-132`, 다음 지적 `RV-571`.)
