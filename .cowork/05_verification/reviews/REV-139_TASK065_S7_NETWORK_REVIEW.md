# REV-139 — TASK-065 S7 ① 네트워크 락 줄이기 독립 리뷰

| 항목 | 내용 |
|---|---|
| 일자 / 리뷰어 | 2026-12-29 / Antigravity 독립 리뷰 세션 `61e5d617` |
| 요청 | 개발 세션 `39d84734`, Orca 메시지 `msg_2371b3322625` |
| 대상 | `/home/lim8603/src/dot-logger`, `feature/task-065-s7`, `a9c8fa9d..413f8d32` (23개 파일, +915 / -101) |
| 기준 | [TASK-065](../../04_implementation/tasks/TASK-065.md) S7 행 · 「단계마다 지킬 것」, [S7 측정 기록](../perf_runs/task065-s7-2026-12-29/notes.md), [MS-013](../../04_implementation/milestones/MS-013.md) §5.4 · 락 순서 규칙(RV-304) |
| 종합 판정 | **Pass** (1차 재확인 2026-12-29, `413f8d32..29f90e12`) · 기존 `RV-612`~`RV-613` 2건 모두 해소, 신규 0건 (다음 번호 `RV-614`) |
| 상태 | **Resolved** |

## 1. 요약정리

**제품 코드(`hub.rs`, `ledger.rs`, `logger/remote.rs`)의 동시성·락 순서·지연 핸들 해제(RV-304)·집계 보존식(MS-013 §5.4)·부분 ACK 정산(ADR-015)에서 P1 안전성 결함은 확인되지 않았다.** 측정 원자료 7종(총 296행)도 `notes.md`·`CHANGELOG.md`의 모든 수치(구독자 1 사이클 −16~−17%, 파일+네트워크 −13%, 구독자 3 −6~−8%, 256 B 70만 건/s 넘침 수신 5.5~5.7만 → 38.4~38.6만 건/s)와 정확히 일치한다.

요청한 7개 검토 축의 판정 요약은 다음과 같다.

1. **락 순서와 핸들 해제 시점(RV-304):** 전 경로에서 `ledger → subs(registry) → sub.state` 순서를 지키며, `record_item`은 `let mut held = [const { None }; ITEM_HANDLES]`를 `let mut ledger`보다 먼저 선언해 정상 반환·`Gone` 조기 반환·패닉 모두 `ledger` 해제 뒤 `Arc<Subscription>`이 소멸한다. `ack_batch` 역시 `sub`를 `ack_all` 바깥에서 보유·해제하고, `RemoteHub::find` 주석 계약도 갱신되었다.
2. **구간 사이 봉인(`try_seal`)·닫기(`close`/`try_close`):** 다중 구간 사이에 `try_seal`이 끼면 `seal() → finish()`가 미정산 항목을 `NotOffered`로 확정·동결하고 다음 구간은 `if ledger.sealed`에서 즉시 `Err(RemoteError::Gone)`을 반환한다. `try_close`나 개별 구독 종료가 끼면 해당 구독이 `Offered::Closed`로 `!settled`에 남아 마지막 구간의 `ledger.finish()`에서 `NotOffered`로 1회 정산되며, 슬롯 퇴역·재사용(RV-295)도 `slot_of`로 격리된다.
3. **집계 보존과 `ack_batch`/`ack_all` 순서·첫 실패 중단:** 빈 배치·타 peer·창 초과·타 구독 ID 혼입은 적용 전 거절되며, `ACK_SECTION(64)` 분할 정산 중 첫 실패 시 `try_for_each`가 중단된 뒤 `drop(s)` 후 `ledger.publish()`가 호출되어 앞선 성공분(`Acked`)과 경합 만료분(`Unacked`)만 게시되고 뒤 항목은 `ack_pending`으로 남는다.
4. **임대 만료(`expire`) 구간당 1회 판정:** `record_item`은 구독별 `enqueue`마다 1회로 기존과 같고, `ack_all`은 64건 구간 진입 시각 1회로 바뀌었다. 동일 구독 큐의 `expires`는 단조 비감소이므로 구간 진입 시각 기준 만료 여부가 맨 앞 원소 하나로 정확히 결정된다.
5. **락 보유 시간 상한:** `copies = (ITEM_SECTION / payload.len().max(1)).clamp(1, ITEM_HANDLES)`로 한 `ledger` 구간 내 복사·CRC32 총량이 `max(64 KiB, payload.len())` 및 핸들 8개 이하로 묶이고, 응답은 64건 이하로 묶인다.
6. **시험의 결함 검출력과 문서 정합성(`RV-612` P2, `RV-613` P3):** 새 시험에서 `ITEM_HANDLES = 8` 초과 다중 섹션 분할을 의도한 단락이 채널 필터 때문에 실제로는 7개(`<= 8`, 1섹션)만 실행되었고, 시험 헬퍼 `item()`이 `owed = [0u64; 8]`로 고정되어 9개 이상 구독을 조용히 `not_offered`로 잘라 버린다. 또한 새 `record_item`의 다중 섹션 루프 사이에 `try_seal`이 끼어드는 직접 시험이 빠져 있으며(`RV-612`), `TASK-065.md` S7 행과 `ab.py` 경로 등 소규모 문서·도구 정합성 3건(`RV-613`)이 확인되었다.

## 2. 파일 변경표

| 변경 | 파일 | 검토 내용 |
|---|---|---|
| 수정 | [hub.rs](../../../crates/dot-logger/src/adapters/remote/hub.rs) | `ITEM_SECTION`(64 KiB)·`ITEM_HANDLES`(8)·`ACK_SECTION`(64), `record_item`, `offer_owed`, `ack_all`, `ack_batch`, 시험 전용화된 `begin_item`/`offer_item`/`end_item` |
| 수정 | [remote.rs](../../../crates/dot-logger/src/logger/remote.rs) | `drain`에서 3단계 호출 대신 `hub.record_item` 호출 |
| 수정 | [ledger.rs](../../../crates/dot-logger/src/adapters/remote/ledger.rs) | 시험 전용 `Published::publications()` 추가 |
| 수정 | [ledger_tests.rs](../../../crates/dot-logger/src/adapters/remote/ledger_tests.rs), [marker_wire_tests.rs](../../../crates/dot-logger/src/adapters/remote/marker_wire_tests.rs) | `item()` 헬퍼 `record_item` 전환 및 섹션 수·배치 ACK·RV-304 경합 시험 3건 추가 |
| 수정 | [TASK-065.md](../../04_implementation/tasks/TASK-065.md), [CHANGELOG.md](../../../CHANGELOG.md) | S7 범위 및 네트워크 락 축소 성능 기록 |
| 추가 | [task065-s7-2026-12-29/notes.md](../perf_runs/task065-s7-2026-12-29/notes.md) 외 16개 파일 | S7 범위 산정(`out.*`), 락 축소 A/B(`ab*.jsonl`), 수신 처리량(`net7*.jsonl`), 성능 감사 사본(`audit.md`) |

## 3. 타입 변경표

공개 타입·시그니처 변경 없음(`Subscription::ack` → private `ack_all` 전환은 `pub(crate) struct Subscription` 내부 정리이며 `check-integration-surface.py` 통과 확인).

## 4. 리뷰 포인트

| ID | 중요도 | 위치 | 요약 | 상태 |
|---|---|---|---|---|
| RV-612 | P2 | [ledger_tests.rs:116](../../../crates/dot-logger/src/adapters/remote/ledger_tests.rs#L116), [ledger_tests.rs:1792](../../../crates/dot-logger/src/adapters/remote/ledger_tests.rs#L1792), [hub.rs:1032](../../../crates/dot-logger/src/adapters/remote/hub.rs#L1032), [ledger.rs:598](../../../crates/dot-logger/src/adapters/remote/ledger.rs#L598) | `ITEM_HANDLES = 8` 초과 다중 섹션 경계가 필터 때문에 미실행(7개·1섹션)되었고 `item()`의 `[0u64; 8]`이 9+ 구독을 절단하며, `record_item` 다중 섹션 도중 `try_seal` 시험과 입력 길이 `debug_assert`가 없음 | Resolved |
| RV-613 | P3 | [TASK-065.md:209](../../04_implementation/tasks/TASK-065.md#L209), [ab.py:12](../perf_runs/task065-s7-2026-12-29/ab.py#L12), [net7b.py:2](../perf_runs/task065-s7-2026-12-29/net7b.py#L2), [notes.md:72](../perf_runs/task065-s7-2026-12-29/notes.md#L72) | `TASK-065.md` S7 행에 시제품 수치만 있고 ① 구현 결과 미반영, `ab.py` 상대 경로 의존·`net7b.py` 주석 오기, `net7b.jsonl`의 `3sub-256-60k` 표 생략 | Resolved |

## 5. 상세 내역

### RV-612 — `ITEM_HANDLES = 8` 초과 다중 섹션 경계 미검증, `item()` 헬퍼의 8개 절단, 다중 섹션 `record_item` 봉인 경계 시험 부재 (P2)

**[리뷰어]** 세 가지가 맞물려 작은 기록의 다중 핸들 섹션 분할과 `record_item` 루프의 구간 사이 봉인 경로가 시험에서 빠져 있다.

1. **`ITEM_HANDLES = 8` 초과 분할 미실행:** [ledger_tests.rs:1792-1801](../../../crates/dot-logger/src/adapters/remote/ledger_tests.rs#L1792-L1801)(`an_item_takes_one_ledger_section_unless_its_copies_are_large`)은 `// More subscriptions than a section holds handles for.` 주석 아래 총 10개 구독 상태에서 `sections(1)`을 호출한다. 그러나 1788줄의 `_big` 3개가 `Some(3)`(채널 3 전용) 필터를 갖고 있어 채널 1에서는 필터링되고 실제 `owed` 사본은 **7개**(`<= ITEM_HANDLES = 8`)뿐이다. 그 결과 핸들 상한 분할이 전혀 일어나지 않고 1섹션(`assert_eq!(sections_for_ten, 1, "seven owed copies")`)만 실행되었다(REV-118 `RV-473` ②에서 제품화 전제로 남긴 `count == 8` / `count > 8` 경계가 미검증).
2. **`item()` 헬퍼의 `owed = [0u64; 8]` 절단과 무음 `NotOffered`:** [ledger_tests.rs:116-121](../../../crates/dot-logger/src/adapters/remote/ledger_tests.rs#L116-L121)의 `fn item`이 `let mut owed = [0u64; 8];`로 고정되어 있다. 실제 `owed` 구독이 9개 이상이면 [ledger.rs:598](../../../crates/dot-logger/src/adapters/remote/ledger.rs#L598)(`else if let Some(out) = owed.get_mut(count)`)에서 9번째 이후 ID가 기록되지 않고 `count`가 8로 잘리며, 마지막 `ledger.finish()`가 9번째 이후 구독을 조용히 `Step::NotOffered`로 손실 처리한다. 제품 경로([logger/remote.rs:568](../../../crates/dot-logger/src/logger/remote.rs#L568))는 `vec![0u64; subscriptions]`를 넘기므로 안전하지만, `record_item`([hub.rs:1032](../../../crates/dot-logger/src/adapters/remote/hub.rs#L1032))에 `owed.len()` 및 `record.payload_len == payload.len()` 불변식 어설션이 없어 짧은 슬라이스 오용이 소리 없이 통과한다.
3. **`record_item` 다중 섹션 루프의 구간 사이 `try_seal` 시험 부재:** 기존 [ledger_tests.rs:340](../../../crates/dot-logger/src/adapters/remote/ledger_tests.rs#L340)(`sealing_at_every_step_...`)은 이제 `#[cfg(test)]` 전용이 된 `begin_item`/`offer_item`/`end_item`을 호출한다. 따라서 제품 함수 `record_item`이 2개 이상 섹션으로 돌 때(`next > 0`인 다음 바퀴) 구간 사이에 `try_seal`이 끼어들어 `if ledger.sealed { return Err(RemoteError::Gone); }`로 멈추고 `ledger.begin` 재호출이나 이중 정산 없이 `is_conserved()`를 유지하는 경로를 직접 타는 시험이 없다.

**처리 제안:**
1. `ledger_tests.rs:116`의 `item()`이 허브의 구독 한도(`hub.shared.limits.subscriptions`)만큼 `owed` 버퍼를 잡게 고치고, `record_item`에 `debug_assert_eq!(record.payload_len, payload.len())` 및 `debug_assert!(owed.len() >= self.shared.limits.subscriptions)`(또는 `ledger.begin`의 `owed` 용량 검증)을 추가한다.
2. `an_item_takes_one_ledger_section_unless_its_copies_are_large`에서 실제 `owed == 8`(1섹션)과 `owed >= 9`(2섹션, `enqueued` 전량 및 `not_offered == 0`)를 모두 단언한다.
3. 다중 섹션 `record_item`(예: `ITEM_SECTION` 크기 기록 × 다수 구독 또는 9+ 구독) 실행 중 다른 스레드가 `try_seal`(및 `close`)을 경합 호출할 때 `Gone` 종료와 최종 보존식(`assert_final` / `is_conserved`)을 검증하는 시험을 추가한다.

### RV-613 — `TASK-065.md` S7 행 갱신 누락 및 측정 스크립트·표 소규모 정합성 3건 (P3)

**[리뷰어]**
1. [TASK-065.md:209](../../04_implementation/tasks/TASK-065.md#L209) S7 상태 칸에는 `[첫 측정]` 시제품 수치(`네트워크 락 −15 ~ −17%(시제품)`)만 적혀 있고, 이번 커밋으로 완료된 ① 제품 구현 및 측정 결과(구독자 1 −16 ~ −17% · 파일+네트워크 −13% · 구독자 3 −6 ~ −8%, 70만 건/s 넘침 수신 5.5~5.7만 → 38.4~38.6만 건/s)가 아직 반영되지 않았다.
2. [ab.py:12](../perf_runs/task065-s7-2026-12-29/ab.py#L12)는 `out.py`·`net7.py`와 달리 `"t-tp/release/dot-logger-throughput"` 상대 경로를 하드코딩해 빌드 폴더 밖에서 실행하면 클라이언트 기동이 실패하며, [net7b.py:2](../perf_runs/task065-s7-2026-12-29/net7b.py#L2) docstring 파일명이 `net7.py`로 되어 있다.
3. `net7b.jsonl`에 수록된 `3sub-256-60k`(구독자 3명 무손실 확인: 앞·뒤 모두 합계 `18.0만 건/s`, `gaps [0, 0]`, `dup 0`)가 [notes.md:72-81](../perf_runs/task065-s7-2026-12-29/notes.md#L72-L81) 「받는 속도」 표에서 생략되어 있다.

**처리 제안:** `TASK-065.md` S7 행에 ① 구현·측정 현황을 반영하고, `ab.py` 클라이언트 경로(`T` 기준 또는 인자화)·`net7b.py` docstring 정리 및 `notes.md`에 구독자 3 무손실 행(`3sub-256-60k`) 한 줄 추가를 권한다.

## 6. 검증 방법과 범위

- **실제로 실행한 확인:**
  - `git diff --stat/--check a9c8fa9d 413f8d32` (23개 파일, 공백·형식 경고 0건).
  - `flock /tmp/dot-logger-measure.lock` 및 별도 `CARGO_TARGET_DIR` 아래 `cargo test -p dot-logger --all-features --lib remote` 실행 (**81 passed, 0 failed**).
  - `sum-out.py out.jsonl`, `sum7.py net7.jsonl`, `sum7.py net7b.jsonl` 실행 및 파이썬 독립 스크립트로 `out.jsonl`(60행), `ab.jsonl`(40행), `ab2.jsonl`(48행), `ab3.jsonl`(32행), `ab4.jsonl`(48행), `net7.jsonl`(48행), `net7b.jsonl`(20행) 전수 재집계(`notes.md`·`CHANGELOG.md` 모든 수치 및 `out`/`ab*` 228회 전수 `ok == true`, `refused == 0`, `gap == 0`, `dup == 0` 확인).
- **읽기만 한 확인:** `hub.rs` 전체(1~1,533줄 전수 락 순서·핸들 수명·회계 전이 감사), `ledger.rs`, `logger/remote.rs`, `routing/observer.rs`, `adapters/remote/server.rs`, `ledger_tests.rs`, `marker_wire_tests.rs`, `MS-013.md` §5.4, `REV-086`(`RV-304`)·`REV-118`(`RV-473`), `/data/build/t065/s7/chk/result.txt`(로컬 16/16 기록) 및 `chk.sh`.
- **미실행:** 로컬 16개 전체 품질 게이트 재실행(`remote` 81개 단위 시험만 직접 재실행), Miri·MSRV·Windows/macOS CI 실행, 벤치마크(`out.py`·`ab.py`·`net7*.py`) 재측정, TLS 및 실제 물리 네트워크 측정.

## 7. 1차 재확인 (2026-12-29, `413f8d32..29f90e12`)

- **리뷰어 / 요청:** Antigravity 독립 리뷰 세션 `61e5d617` / 개발 세션 `39d84734`(`msg_f97ae72fd670`)
- **대상:** `/home/lim8603/src/dot-logger`, `feature/task-065-s7`, `413f8d32..29f90e12` (8개 파일, +186 / -14)
- **판정:** **Pass** (상태 **Resolved**) — `RV-612`·`RV-613` 모두 해소, 잔여·신규 지적 **0건** (다음 번호 `RV-614`)

| ID | 원래 심각도 | 판정 | 확인 근거 |
|---|---|---|---|
| RV-612 | P2 | **Resolved** | ① `ledger_tests.rs:1797`(`an_item_for_more_subscriptions_than_a_section_holds_reaches_them_all`) 추가로 구독 `(8, 1)`·`(9, 2)`·`(16, 2)` 구간 수와 전 사본 도착·`not_offered == 0` 검증 및 옛 잘못된 단락 제거. ② `item()`의 `owed`를 `[0u64; 16]`으로 확장하고 `hub.rs:1043-1044`(`record_item`)에 `debug_assert_eq!(record.payload_len, payload.len())` 및 `debug_assert!(owed.len() >= self.shared.limits.subscriptions)` 추가. ③ 시험 전용 1회성 훅 `BETWEEN_SECTIONS`(`hub.rs:1048`, 첫 구간 `ledger`·`held` 해제 직후 실행 및 `take()`로 즉시 비움)와 `an_item_interrupted_between_its_sections_counts_each_copy_once`(`ledger_tests.rs:1817`)로 구간 사이 `try_seal`(`Err(Gone)`·`assert_final`), `try_close`(`cut=1`·`not_offered=2`), 개별 구독 `close`/`drop`(`enqueued=2`·`not_offered=1`) 모두 검증 |
| RV-613 | P3 | **Resolved** | `TASK-065.md:210` S7 행에 ① 구현 결과(구독자 1 −16~−17%, 파일+네트워크 −13%, 구독자 3 −6~−8%, 70만 넘침 5.6만 → 38.5만 건/s) 반영, `ab.py:12` 절대 경로 통일, `net7b.py:2` docstring 정정, `notes.md:79`에 `구독자 3, 256 B 6만(한 묶음)` 무손실 행 추가(`net7b.jsonl` 일치) |

- **지적 밖 변경 확인:** `logger/remote.rs:736-738` `drain` 주석에서 옛 3단계 설명을 제거해 현재 `record_item` 단일 호출과 일치시킨 변경 확인.
- **실제로 실행한 확인:** `git diff --stat/--check 413f8d32 29f90e12`(경고 0건), `flock /tmp/dot-logger-measure.lock` 및 별도 `CARGO_TARGET_DIR` 아래 `cargo test -p dot-logger --all-features --lib remote` 실행(**83 passed, 0 failed**, 신규 시험 2건 통과 확인).
- **읽기만 한 확인:** `hub.rs`, `ledger_tests.rs`, `logger/remote.rs`, `TASK-065.md`, `notes.md`, `ab.py`, `net7b.py`, `/data/build/t065/s7/chk/result.txt`(로컬 16/16 기록).
- **미실행:** 로컬 16개 전체 게이트 재실행(`remote` 83개만 직접 재실행), 세 OS CI, 벤치마크 재측정.
