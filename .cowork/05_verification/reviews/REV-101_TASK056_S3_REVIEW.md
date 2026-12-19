# REV-101 — TASK-056 S3 v0.1.1 client Gap·Disconnect 호환 행 독립 리뷰

| 항목 | 내용 |
|---|---|
| 일자 / 리뷰어 | 2026-12-19 / Antigravity (독립 리뷰 전용 세션 `cd632386`) |
| 대상 | [요청서](REV-101_REQUEST.md), 브랜치 `task-056-s3`의 `e7ad657..de6e3bf`(코드 기준 `42c0f04`), [TASK-056](../../04_implementation/tasks/TASK-056.md) S3 결과, [tc_015_wire_compat.rs](../../../crates/dot-logger-client/tests/tc_015_wire_compat.rs) (시험 2개 추가) |
| 종합 판정 | 최초 **Conditional** (P1 0건, P2 1건, P3 0건). 1차 재확인 **Pass** — 신규·잔여 P1 0건, P2 0건, P3 0건 (§5) |
| 상태 | **Closed**(2026-12-19) — RV-406 조치 확인(1차 재확인 Pass, `d429562`·`1d3cf33`), 브랜치 CI `50431346378`(`de1649b`) 19/19로 위임 수락 |

## 1. 요약정리

제품 코드 변경은 0이며, REV-097 후속 의견에서 남았던 스위치 hub × v0.1.1 client(표시 없음)의 `Gap`·`Disconnect` 두 행을 `tc_015_wire_compat.rs`에 추가해 호환 행렬 빈칸을 채웠다. `Disconnect` 행의 계약 검증(Gap 프레임 없이 `NotFound`, 앞부분 `<= WINDOW` 순서·내용 확인, `sent + cut == WINDOW` 및 보존식)과 `OldClient::next`의 v0.1.1 스키마 왕복/kind ≤ 2 검증은 타당하다.

다만 **P2 1건**(RV-406): 새로 추가된 `Gap` 행(`a_v0_1_1_client_on_a_switch_output_gets_a_gap_when_its_window_overflows`)이 `WINDOW + 3` 넘침이 **항상 단일 `Gap` 프레임(3건 병합)**으로 도착한다고 가정한다. 그러나 [hub.rs:884-917](../../../crates/dot-logger/src/adapters/remote/hub.rs#L884-L917)에서 17번 기록이 넘친 직후 `w.wake()`로 깨어난 서버 스트림 태스크가 19번 기록 offer 전에 `s.gap.take()`를 수행하면 `Gap(17..=18)` + `Gap(19..=19)`처럼 2~3개의 연속 `Gap` 프레임으로 쪼개져 전송된다. 실제로 이번 리뷰의 독립 실행 첫 회에서 `gap_first: 17, gap_last: 18` (`left: 2, right: 3`)으로 즉시 실패가 재현됐다.

| 확인 | 독립 결과 |
|---|---|
| ① 결정성 (`gap.records` 대기 & HTTP/2·서버 송신 큐) | `WINDOW` 창(ACK 미전송 16건)으로 넘침 총량(`gap.records == 3` / `1`)을 만드는 방식 자체는 시간 가정이 없다. 그러나 서버 스트림 태스크가 `s.gap.take()`로 Gap을 먼저 꺼내 보내는 비동기 경합 때문에 `Gap` 행이 단일 프레임 3건 병합을 단정하다 실제 실패했다(RV-406). |
| ② v0.1.1 호환 계약 (`Gap`·`Disconnect`, 필드 16~18·kind ≤ 2) | `OldClient::next`가 모든 프레임에서 v0.1.1 decode → re-encode 바이트 동치와 `kind <= 2`를 단정하므로 새 필드(16~18) 및 kind 3~5 누출 방지는 충분하다. `Disconnect` 행도 `whole(&frame)`이 `kind == 1`을 강제해 Gap 프레임 부재를 정확히 잡는다. |
| ③ 판정 한계 (`Limit`·`<= WINDOW`) | 종료 원인 `Limit`이 `NetworkHealth`에 미공개이므로 `NotFound` + `ended` + `gap.records == 1` + `sent + cut == WINDOW` 조합이 공개 API 범위에서 최선이다. `received <= WINDOW` 역시 HTTP/2 송신 타이밍과 `sent >= received`를 함께 보므로 적절하다. |
| ④ 빠진 조합 | REV-097 후속 의견의 빈칸(`v0.1.1 client × switch hub`의 `Gap`·`Disconnect`)을 모두 채웠다. legacy tap은 같은 `RemoteHub`를 공유하고, `this client × v0.1.1 server` 3모드는 기존 시험이 덮고 있어 추가 빈칸 없음. |

## 2. 파일 변경표

| 구분 | 파일 | 내용 |
|---|---|---|
| 생성 | 이 리뷰 문서 | REV-101 독립 판정 및 검증 근거 |
| 수정 | [project_state.md](../../06_evolution/project_state.md) | 코드리뷰 현황에 REV-101 Open 등록 |
| 검토 | [TASK-056.md](../../04_implementation/tasks/TASK-056.md) | S3 결과 및 단계 상태 갱신 |
| 검토 | [tc_015_wire_compat.rs](../../../crates/dot-logger-client/tests/tc_015_wire_compat.rs) | `Overflowing` 도우미 및 v0.1.1 client `Gap`·`Disconnect` 호환 시험 2건 추가 |

## 3. 클래스(타입) 변경표

제품 빌드 `struct`·`enum`·`trait` 변경은 없다. 통합 시험 내부 도우미만 다음과 같다:

| 타입 | 파일 | 변경 내용 |
|---|---|---|
| `Overflowing` | [tc_015_wire_compat.rs](../../../crates/dot-logger-client/tests/tc_015_wire_compat.rs#L365-L407) | 스위치 출력 + v0.1.1 `OldClient`(`disconnect` 정책 선택) 기동·기록 송신 도우미 신설 |
| `OldClient` | [tc_015_wire_compat.rs](../../../crates/dot-logger-client/tests/tc_015_wire_compat.rs#L172-L195) | `subscribe_with(address, disconnect)` 메서드 추가 |

## 4. 리뷰 포인트

| ID | 중요도 | 위치·계약 | 문제 | 처리 제안 | 처리담당 판정 | 상태 |
|---|---|---|---|---|---|---|
| RV-406 | P2 | [tc_015_wire_compat.rs](../../../crates/dot-logger-client/tests/tc_015_wire_compat.rs#L438-L456) | `a_v0_1_1_client_on_a_switch_output_gets_a_gap_when_its_window_overflows`가 `WINDOW + 3` 넘침이 항상 단일 `Gap` 프레임(3건 병합)으로 온다고 단정해, 서버 스트림 태스크가 19번째 기록 offer 전에 `s.gap.take()`를 수행하면 분할 전송(`17..=18` + `19..=19`)으로 **실제 실패**한다(독립 실행 첫 회에 재현됨) | `chunks[0].transfer + WINDOW`부터 연속된 1개 이상의 `Gap` 프레임(`kind == 2`, `gap_reason == 1`, `gap_first == prev_last + 1`, `gap_last >= gap_first`)을 읽어 누적 누락 건수가 정확히 3이 될 때까지 소비하고, 뒤 기록의 `transfer == last + 1`을 단정한다 | 수용 — 조치 확인 (§5) | Resolved |

### RV-406 — `Gap` 호환 시험의 단일 `Gap` 프레임 병합 가정으로 인한 비결정성 실패

**[리뷰어]** [tc_015_wire_compat.rs](../../../crates/dot-logger-client/tests/tc_015_wire_compat.rs#L425-L456)는 `t.log(1, WINDOW + 3)` 뒤 `n.subscriptions.gap.records == 3`을 기다린 다음, `WINDOW`개 청크 뒤에 **정확히 1개의 `Gap` 프레임**이 `gap_last - gap_first + 1 == 3`으로 온다고 단정한다(438~443줄). 그러나 [hub.rs](../../../crates/dot-logger/src/adapters/remote/hub.rs#L884-L917)는 첫 넘침 기록(transfer 17)을 `s.gap`에 기록할 때마다 `w.wake()`로 서버 스트림 태스크를 깨우므로, 비동기 파이프라인(writer → host → observer ring → network thread → hub)에서 19번째 기록이 `offer_item`에 닿기 전에 서버 스트림 태스크가 `s.gap.take()`를 실행하면 `Gap(17..=18)`과 `Gap(19..=19)`(또는 3개)로 쪼개져 전송된다. 실제로 이번 리뷰의 독립 실행 첫 회에서 다음과 같이 즉시 실패했다:

```text
panicked at crates/dot-logger-client/tests/tc_015_wire_compat.rs:443:5:
assertion `left == right` failed: missing count Frame { ..., gap_first: 17, gap_last: 18, kind: 2, gap_reason: 1 }
  left: 2
 right: 3
```

또한 쪼개진 뒤쪽 `Gap(19..=19)`를 소비하지 않으면 뒤이은 `later` 청크 읽기(455줄 `whole(&later)`)도 `kind == 2`를 만나 실패한다.

**수정 제안:** `let mut last = chunks[0].transfer + WINDOW - 1; let mut missing = 0_u64;`로 두고 `while missing < 3` 루프에서 `t.old.next()`로 `Gap` 프레임을 읽으며 매 프레임마다 `gap.kind == 2`, `gap.subscription == chunks[0].subscription`, `gap.gap_reason == 1`, `gap.gap_first == last + 1`, `gap.gap_last >= gap.gap_first`를 단정하고 `missing += gap.gap_last - gap.gap_first + 1; last = gap.gap_last;`로 누적한 뒤 루프 종료 시 `assert_eq!(missing, 3)`과 뒤 기록 `later.transfer == last + 1`을 검증한다. 이렇게 하면 1~3개 분할 여부와 무관하게 100% 결정적이면서 연속 범위·누락 3건·v0.1.1 스키마 및 `(first, first)` 돌연변이 검출력이 모두 유지된다.

**[처리담당]** 수용. 서버 스트림이 대기 중인 범위를 가져가는 시점에 따라 누락 3건은 Gap 프레임 하나로도, 연달아 여러 개로도 올 수 있다. 시험은 16건 뒤 Gap 프레임을 누락 합이 3이 될 때까지 읽고, 각 프레임이 앞 프레임 바로 다음 번호에서 시작하는지(구멍·겹침 없음)를 단정한다. 뒤 기록은 마지막 `gap_last + 1`. 확인: 20회 반복 20/20, CPU 1개 + `stress-ng` 10회 10/10, 1.85.0 통과, 돌연변이(hub가 Gap 범위의 첫 번호만 보냄) → 실패(남은 누락을 기다리다 `OldClient::next` 10 s 상한), 되돌림.

### 후속 의견 (Pass를 막지 않음)

- **`tc_015_wire_compat.rs` 내부 5 s 상한:** `until`([tc_015_wire_compat.rs:124](../../../crates/dot-logger-client/tests/tc_015_wire_compat.rs#L124))과 `shutdown(Duration::from_secs(5))`가 5 s 상한을 쓰고 있다. 기존 3개 시험과 같은 값이나, 추후 느린 러너 내성을 높일 때 10 s로 맞춰 두면 TASK-056 전반과 일관된다.
- **종료 원인 공개 여부:** `NetworkHealth`에 구독 종료 원인(`Limit` 등)을 공개할지는 제품 API 논의 안건으로 남긴다.

### 독립 실행 및 검증 경계

- **정적·빌드 확인(실행함, Linux Rust 1.96.0 `--locked`):**
  - `cargo +1.96.0 fmt --all --check` → 통과.
  - `git diff --check e7ad657..HEAD` → 0건 통과.
  - `cargo +1.96.0 clippy --workspace --all-targets --all-features --locked -- -D warnings` → 경고 0 통과.
- **대상 시험 실행(실행함, Linux Rust 1.96.0 `--locked`):**
  - `cargo +1.96.0 test --locked -p dot-logger-client --all-features --test tc_015_wire_compat` → **4/5 Pass, 1 Failed** (`a_v0_1_1_client_on_a_switch_output_gets_a_gap_when_its_window_overflows`, `tc_015_wire_compat.rs:443` `gap_first: 17, gap_last: 18`, RV-406 재현).
- **미실행 검증:**
  - Rust 1.85.0(MSRV) 빌드·시험, Windows·macOS 브랜치 CI, `stress-ng` 경합 반복, 돌연변이 재실행.

## 5. 1차 재확인 (2026-12-19, `ea6a51e..1d3cf33`)

- **판정:** **Pass** — 신규·잔여 P1 0건, P2 0건, P3 0건.
- **검토 대상:** 조치 커밋 `d429562`, 처리담당 답 커밋 `1d3cf33`. 제품 코드 변경 0.

| ID | 조치 확인 | 판정 |
|---|---|---|
| RV-406 | [tc_015_wire_compat.rs](../../../crates/dot-logger-client/tests/tc_015_wire_compat.rs#L438-L469) `while missing < 3` 루프로 `Gap` 프레임을 소비하며 매 프레임 `kind == 2`, `subscription`, `gap_reason == 1`, `gap_first == next_missing`(구멍·겹침 없음), `gap_last >= gap_first`(최대 3회 반복, 무한 루프 불가)를 단정하고, 누적 `missing == 3`과 뒤 기록 `later.transfer == gap_last + 1`을 검증함을 확인. 분할/병합 모두 결정적으로 처리된다. | Resolved |

- **1차 재확인 독립 실행(Linux Rust 1.96.0, `--locked`):**
  - `cargo +1.96.0 fmt --all --check`, `git diff --check ea6a51e..HEAD`, `cargo +1.96.0 clippy --workspace --all-targets --all-features --locked -- -D warnings` → 경고 0 통과.
  - `a_v0_1_1_client_on_a_switch_output_gets_a_gap_when_its_window_overflows` 5회 연속 실행 → 5/5 Pass.
  - `cargo +1.96.0 test --locked -p dot-logger-client --all-features --test tc_015_wire_compat` → 5/5 Pass (2.02 s).
- **미실행 검증:** Rust 1.85.0(MSRV), Windows·macOS 브랜치 CI, `stress-ng` 경합 반복, 돌연변이 재실행.
