# REV-094 — TASK-052 S2-T 종료 기한 시험 독립 리뷰

| 항목 | 내용 |
|---|---|
| 일자 / 리뷰어 | 2026-12-09 / Codex |
| 대상 | [요청서](REV-094_REQUEST.md), `task-052-s2t`의 `2d7856f..8c8534e` 코드 범위, [TASK-052 S2-T](../../04_implementation/tasks/TASK-052.md#L41), [MS-013 §5.9](../../04_implementation/milestones/MS-013.md#L428), [EV-162](../verification_evidence.md#ev-162) |
| 종합 판정 | 최초·1차·2차·3차 재확인 **Conditional**, 4차 재확인 **Pass** |
| 상태 | **Closed**(2026-12-10) — RV-374~377 조치 확인(§12), 브랜치 CI `48514515205` 19/19(`42472ad`) |

## 1. 요약정리

**P1 0건, P2 3건, P3 0건.** 호출자 수신 상한과 기한 보고의 시간 순서를 검증하던 단정이 약해졌다. 같은 300 ms 준비 가정을 사용하는 범위 내 네트워크 시험도 남아 있다. 제품 빌드의 종료 동작은 기존과 같다.

| 확인 | 결과 |
|---|---|
| 제품 빌드 | 새 시각 필드·Mutex, 준비 계수·플래그, 네트워크 종료 신호용 Arc와 복제, 기한 수정·보고 생략 분기는 모두 `cfg(test)` 안에 있다. 비시험 빌드에서 대체 CAS 결과를 `_backup`에 받는 것은 기존 CAS의 인자·실행·성공/실패 처리를 바꾸지 않는다. |
| 기한 적용 | core 종료 루프는 host의 기한과 core 기한·종료 sync 자리 기한을 줄이고, Closed 뒤 루프는 facade의 기한·파일 판정·네트워크 취소에 줄인 기한을 사용한다. 종료 sync 자리가 아직 FREE이면 만들 때 갱신한 `shutdown_deadline`을 복사한다. 이미 Closed인 core 보고와 호출자의 `recv_timeout`은 그 뒤 주입으로 다시 계산되지 않는다. 주입은 host의 판정 시점을 통제하며, 테스트 호출의 실제 `LONG` 수신 한도는 따로 유지된다. |
| 준비 신호 | `core_closed`는 core Closed 판정을 본 뒤, `io_reached`는 IO 결과와 정리 상태를 얻은 뒤 셀 정지점 앞, `io_published`는 셀 CAS 뒤, `io_backup`은 host가 스레드를 join하고 대체 CAS에 성공한 뒤 게시된다. `network_at_exit`는 네트워크 작업과 버퍼·예약 해제 뒤 종료 정지점 앞이다. Release/Acquire 덕에 준비 다음에 지정한 시각은 그 시점 이전에 기록한 파일 발행 시각을 포함한다. |
| 보고 억제 | `hold_report`는 core 종료 전과 후의 `Incomplete`를 보내지 않고 한 번 처리한 것으로 표시한다. 무응답 시험의 `hold_host`는 core Closed 후 최종 보고도 막는다. 해제 뒤 최종 `Closed`를 받을 수 있고, `files_settled`는 늦었는지와 별개로 파일 판정이 확정됐는지 본다. 수신 상한 검출은 RV-374 참조. |
| 독립 실행 | Linux Rust 1.96.0의 `logger::tests` 기본 기능 25개·`remote` 42개, fmt·코드 범위 diff 공백 검사 통과. 커밋 원본과 분리한 빌드에서 RV-374·375의 검출 공백을 재현했다. **미확인** Windows·macOS 브랜치 CI, EV-162 부하 반복 및 돌연변이 3종 개별 재실행. |

## 2. 파일 변경표

| 구분 | 파일 | 내용 |
|---|---|---|
| 생성 | 이 리뷰 문서 | 최초 판정과 지적 |
| 수정 | [project_state.md](../../06_evolution/project_state.md) | REV-094 Open 등록 |
| 검토 | [control/mod.rs](../../../crates/dot-logger/src/control/mod.rs), [logger/host.rs](../../../crates/dot-logger/src/logger/host.rs) | core·facade 기한 주입 및 보고 억제 |
| 검토 | [logger/health.rs](../../../crates/dot-logger/src/logger/health.rs), [logger/remote.rs](../../../crates/dot-logger/src/logger/remote.rs) | 시험용 준비 신호와 네트워크 종료 지점 |
| 검토 | [logger/tests.rs](../../../crates/dot-logger/src/logger/tests.rs) | 변경된 10개 종료 시험과 주변 시험의 단정 |

## 3. 클래스(타입) 변경표

| 구분 | 파일 | 타입 | 역할 |
|---|---|---|---|
| 수정 | `control/mod.rs` | `ControlOwner` | 시험에서 종료와 종료 sync 기한을 줄임 |
| 수정 | `logger/health.rs` | `Shared` | 기한·보고 억제·각 스레드 준비 신호 |
| 수정 | `logger/remote.rs` | `NetworkThread` | 시험에서 종료 정지점 도달을 게시 |

## 4. 리뷰 포인트

| ID | 중요도 | 위치·계약 | 문제 | 처리 제안 | 처리담당 판정 | 상태 |
|---|---|---|---|---|---|---|
| RV-374 | P2 | [무응답 시험](../../../crates/dot-logger/src/logger/tests.rs#L1037), [수신 상한 계약](../../04_implementation/milestones/MS-013.md#L430) | 수신 상한보다 늦게 반환해도 통과한다 | 호출자의 실제 수신 상한을 독립적으로 검증 | 수용 · 3차에서 실제 수신 인자 +1 s·+3 s 검출 확인 | Resolved |
| RV-375 | P2 | [공용 종료 시험](../../../crates/dot-logger/src/logger/tests.rs#L791), [늦은 host 시험](../../../crates/dot-logger/src/logger/tests.rs#L877) | 보고 수신과 기한 주입의 순서를 확인하지 않아, 늦은 host가 없이도 시험이 통과한다 | 보고 도착 시각을 즉시 저장하고 host 정지 진입·기한 적용·해제 순서를 검증 | 수용 · 조치 확인 | Resolved |
| RV-376 | P2 | [봉인 잠금 시험](../../../crates/dot-logger/src/logger/tests.rs#L976), [손실 파일 회수 시험](../../../crates/dot-logger/src/logger/tests.rs#L1445) | 범위 내 두 시험이 여전히 300 ms 시계로 보고를 요청하고, 보고가 의도한 네트워크 종료 단계에서 나왔는지 확인하지 않는다 | 필요한 종료 단계를 확인한 시점에 기한을 설정하고 단계·보고를 함께 검증 | 수용 · 조치 확인 | Resolved |
| RV-377 | P2 | [수신 주입 시험 후반부](../../../crates/dot-logger/src/logger/tests.rs#L1107) | 정상적인 기한 경과로 첫 보고가 `Incomplete`이면 실패한다 | 수신 검증에서 실제 파일 종료 시각에 대한 단정을 제거 | 수용 · 4차 조치 확인(§12) | Resolved |

### RV-374 — 호출자의 기한과 유예 상한을 검출하지 않는다

**[리뷰어]** `an_unresponsive_host_returns_at_the_deadline_plus_the_grace`는 `waited >= deadline + REPORT_GRACE`만 검사한다. 이전 시험은 2초의 스케줄링 여유를 둔 상한도 검사했다. 독립 빌드에서 `request_shutdown`이 호출자 수신에 넘기는 시간만 3초 늘렸다. host를 계속 붙잡은 상태에서 1초 기한과 5초 유예가 9초로 늘었고, 새 시험은 통과했다. 기한을 1초로 단축한 결정과 host 무보고 경로는 그대로 검증할 수 있다. [호출자 대기](../../../crates/dot-logger/src/logger/mod.rs#L2071), [현재 단정](../../../crates/dot-logger/src/logger/tests.rs#L1043)

수신 시간 인자를 시험에서 직접 검증하거나, 실제 시간으로 확인한다면 유예 끝의 상한을 별도 허용 오차와 함께 검증한다. 수신 한도에 3초를 덧붙인 돌연변이가 실패해야 한다.

### RV-375 — 보고가 기한에 맞춰 왔는지 확인하지 않는다

**[리뷰어]** `shutdown_held`는 첫 반환 직후 시각을 저장하지 않고 기한 설정 스레드를 `join`한 다음 `at.elapsed() < BOUND`를 확인한다. 먼저 온 보고도 기한 설정 스레드를 기다리면 이 단정을 만족한다. 허브 잠금 시험도 같은 순서이고, 레지스트리 잠금·네트워크 스레드 종료 대기 시험은 반환된 기한 시각을 버려 원래의 `LONG`에서 돌아와도 시각 검사가 없다. 늦은 host 시험도 첫 반환 뒤 해제 스레드를 기다린다. 별도 빌드에서 늦은 host 시험에만 host 정지가 걸리지 않게 하고, 스케줄링 지연을 모사해 기한 설정 스레드를 250 ms 늦췄다. `expire_at`이 비어 있는 동안 첫 `Closed`가 왔고 기존 단정은 모두 통과했다. [공용 시험](../../../crates/dot-logger/src/logger/tests.rs#L791), [늦은 host](../../../crates/dot-logger/src/logger/tests.rs#L880), [리스너](../../../crates/dot-logger/src/logger/tests.rs#L1188), [레지스트리](../../../crates/dot-logger/src/logger/tests.rs#L1237), [네트워크 종료 대기](../../../crates/dot-logger/src/logger/tests.rs#L1009)

보고 수신 순간을 `join` 전에 기록해 주입 기한보다 빠른 반환과 `LONG`까지 기다린 반환을 모두 검출한다. 늦은 host 시험은 host가 실제 정지점에 닿았다는 신호를 기준으로 기한을 설정하고, 해제에 앞서 보고가 없어야 함을 확인한다. 그 순서를 검증하면 정지 시점 후 첫 보고가 `Closed`와 `Incomplete` 중 어느 것이어도 파일 판정 검사는 성립한다.

### RV-376 — 범위 내 네트워크 시험 두 곳에 300 ms 준비 가정이 남는다

**[리뷰어]** `a_stuck_loss_file_writer_delays_only_reclaiming`은 손실 파일 스레드를 붙잡고 300 ms에 첫 보고가 `network.finalized = true`라고 단정한다. core Closed 뒤에 진행되는 host 봉인이 먼저 끝나야 참이므로, 첫 보고 시점까지 나머지 경로가 진행했어야 한다. `a_seal_that_cannot_take_the_lock_is_retried_after_the_deadline_report`도 300 ms를 쓰며 `finalized = false`만 확인한다. 이 값은 core가 아직 Closing이거나 네트워크 스레드가 종료 지점에 이르지 않아도 나올 수 있어, 의도한 봉인 시도가 보고 전에 있었는지 구별하지 못한다. 두 시험은 같은 단위 시험 파일에 있으며 새 준비 신호를 사용할 수 있다. [봉인 잠금 시험](../../../crates/dot-logger/src/logger/tests.rs#L970), [손실 파일 회수 시험](../../../crates/dot-logger/src/logger/tests.rs#L1439), [네트워크 봉인 조건](../../../crates/dot-logger/src/logger/remote.rs#L612)

손실 파일 시험은 계수만 확정되고 붙잡은 회수만 남았음을 관측한 뒤 기한을 설정한다. 봉인 잠금 시험은 core Closed와 네트워크 종료 지점을 확인하고, 잠금 때문에 실제 봉인이 미완료였음을 구별한다. 각 시험에서 잠금 또는 정지를 해제하면 `Closed`인 기존 단정을 유지한다.

### 후속 의견

- 요청 범위 밖인 [legacy tap 통합 시험](../../../crates/dot-logger-client/tests/tc_015_network.rs#L653)은 300 ms 안에 파일이 게시된다는 전제가 남는다. 이 시험의 실제 소비처가 검사할 공개 계약을 별도로 정할 때, 파일 판정과 tap 회수 지연을 각각 구별할 준비 신호가 있는지 함께 확인한다.
- 현재 주입 시험은 준비 신호를 대부분 core Closed 뒤에 얻는다. 향후 core 종료 전 기한을 주입하는 시험이 추가되면, 종료 sync 자리 생성 전 당기기와 이미 진행 중인 sync 당기기를 별도로 검증할 수 있다.

## 5. 처리담당 (개발 세션) — 최초 지적 조치 (2026-12-09)

| ID | 판정 | 조치 | 검증 근거 |
|---|---|---|---|
| RV-374 | 수용 | `request_shutdown`이 호출자 대기 상한을 한 값(`wait = deadline + REPORT_GRACE`)으로 만들고, 시험 빌드에서 그 값을 `report_wait`에 기록한다. 무응답 시험은 하한(실제로 다 기다림)에 더해 기록된 상한이 정확히 `기한 + 유예`인지 단정한다 — 실제 시간 상한을 두지 않아 러너 지연에 흔들리지 않는다 | 돌연변이: 상한에 3 s 추가 → 검출 |
| RV-375 | 수용 | 보고 도착 시각을 `join` 전에 기록하고 `came_at_the_set_deadline(at, arrived)`로 「설정 기한 뒤·`BOUND` 안」을 단정한다(`shutdown_held`·리스너·레지스트리·네트워크 종료 대기·봉인·손실 파일 시험). 늦은 host 시험: host가 실제 정지점에 닿은 신호(`host_held`, 정지 루프 진입 때 세움)와 칸 게시 뒤 기한을 쓰고, 해제 전 호출자 스레드가 끝나지 않았음을 확인한 뒤 해제, 도착이 해제 뒤임을 단정 | 돌연변이: host 정지 무효화 → 검출(준비 신호가 오지 않음) |
| RV-376 | 수용 | 봉인 시도 수·봉인 여부를 시험 빌드에서 내보낸다(`network_seal_tries`·`network_sealed`, host가 매 턴 기록). 봉인 잠금 시험은 「코어 Closed·봉인 시도 ≥ 1·미봉인」 뒤 기한(시도는 기한 전이므로 스레드 종료로 인한 시도), 손실 파일 시험은 「봉인됨」 뒤 기한(회수만 남음). 둘 다 `LONG` + `expire_at` | 돌연변이: 스레드가 끝나도 봉인하지 않고 기한에만 봉인(`if self.thread.is_none() || past` → `if past`) → 검출 |

**살아남은 돌연변이 1종(방어 경로):** Closed 뒤 루프의 `hold_report` 분기를 끄는 돌연변이는 무응답 시험에서 살아남는다. host를 붙잡은 6 s 동안 IO 스레드가 모두 끝나 해제 뒤 첫 턴이 `Closed`를 먼저 보내므로 이 분기에 닿지 않는다. 「코어가 기한 전에 닫히고 해제 시점에 IO 스레드가 아직 끝나지 않은」 경우를 위한 방어 경로로 두며, 이 순서를 결정적으로 만드는 훅은 더하지 않았다.

**후속 의견 2건:** legacy tap 통합 시험은 TASK-052 S2-T 계획의 「같은 가정이 남은 곳」에 이미 기록했다(처리 방법 별도 판단). 코어 종료 전 기한 주입 시험은 해당 시험이 생길 때 확인한다.

## 6. 1차 재확인 (2026-12-09)

대상 `6ab14a2..adabcae`와 [EV-162](../verification_evidence.md#ev-162). **Conditional 유지. 신규 P1·P2·P3 각 0건, 잔여 P2 1건(RV-374).**

| ID | 결과 | 독립 근거 |
|---|---|---|
| RV-374 | 일부 확인 | `request_shutdown`의 대기 값에 3초를 더하는 경우를 기존 단정이 검출한다. 그러나 값은 채널 수신에 들어가기 전에 기록한다. 아래 잔여 참조. |
| RV-375 | 조치 확인 | 보고 수신 시각을 보조 스레드의 `join` 전에 채취한다. 늦은 host 시험은 정지 루프 진입과 셀 게시 뒤에 기한을 지정하고, 해제 전 호출 상태와 해제 뒤 도착 시각을 확인한다. |
| RV-376 | 조치 확인 | 봉인 시험은 core Closed 후 실제 봉인 시도와 미봉인을 확인한다. 손실 파일 시험은 실제 봉인 성공을 확인한다. 두 시험은 조건을 관측한 뒤 기한을 설정한다. |

### RV-374 잔여 — 실제 채널 수신의 상한까지 검증하지 않는다

**[리뷰어]** 현재 시험은 `request_shutdown`에서 `PendingShutdown::wait`에 전달할 값을 기록한다. 약속한 실제 수신 상한은 그 다음 단계인 `recv_timeout`에서 적용된다. 별도 원본 복사본에서 `recv_timeout`의 인자에만 3초를 추가했다. 기록은 6초로 남았고 무응답 시험은 9.00초에 통과했다. 호출자 측 하한 단정과 앞단 인자 단정을 유지해도 이 경로의 상한 회귀를 놓친다. [앞단 기록](../../../crates/dot-logger/src/logger/mod.rs#L2082), [실제 수신](../../../crates/dot-logger/src/logger/mod.rs#L599)

채널 수신 경계에서 실제 인자를 관측하거나, 수신 경계에 시험용 대기를 주입해 상한을 판정한다. 채널 수신에만 3초를 더한 경우도 검출하는지 확인한다.

**독립 실행:** Linux Rust 1.96.0 `remote`의 `logger::tests` 42개, fmt·코드 범위 diff 공백 검사 통과. 채널 수신 인자 돌연변이에서 위 잔여를 재현했다. Closed 뒤 `hold_report` 방어 분기는 §5에 적힌 검출 범위대로다. **미확인** Windows·macOS 브랜치 CI, 전체 feature 행렬·Miri 및 개발 세션 돌연변이 개별 재실행.

## 7. 처리담당 (개발 세션) — RV-374 잔여 조치 (2026-12-10)

| ID | 판정 | 조치 | 검증 근거 |
|---|---|---|---|
| RV-374 | 수용 | ① 기록을 수신 경계로 옮겼다: `PendingShutdown::wait`가 `recv_timeout`에 넘기는 바로 그 `timeout`을 시험 빌드에서 `report_wait`에 기록한다(`PendingShutdown`의 `cfg(test)` 필드로 `Shared`의 기록 자리를 공유). `request_shutdown`의 앞단 기록은 없앴다. ② 무응답 시험에 실제 시간 상한을 더했다: `waited < 기한 + 유예 + RECEIVE_SLACK`(2 s). S2-T 완료 조건의 「상한 대기 제외」에 해당하는 유일한 상한 시간 단정이다 | 돌연변이 4종 모두 검출 — 수신에만 +3 s(상한 단정, 9.00 s), 호출처 +3 s·−1 s(기록값), 수신에만 −1 s(하한) |

**남는 검출 공백(숨기지 않음):** `recv_timeout` 인자만 2 s 미만으로 늘리는 회귀는 기록값과 시간 상한 모두에서 빠진다. 기록과 수신이 한 줄 간격으로 같은 바인딩을 쓰는 지점까지 좁혔고, 그보다 작은 늘림은 러너 지연과 구별할 수 없어 실제 시간으로는 잡지 않는다. `REPORT_GRACE` 값 자체의 변경은 시험이 같은 상수를 쓰므로 검출 대상이 아니다(계약은 「지금 5 s」).

**결정성:** CPU 16개에 바쁜 루프 24개를 건 채 `logger::tests`(`remote`) 5회 반복 → 5/5 통과, 묶음 6.28~6.38 s(무부하 6.01 s) — 상한 여유 2 s 대비 초과분 약 0.3 s.

**검사:** fmt, Clippy `-p dot-logger` 기본·`remote` `-D warnings` 0, `logger::tests` 기본 25·`remote` 42 Pass, `dot-logger --lib --features remote` 200 Pass. **미확인:** Windows·macOS(브랜치 CI 예정), 워크스페이스 전체·feature 행렬·Miri(대상 시험은 Miri 제외).

## 8. 2차 재확인 (2026-12-10)

대상 `3a6a66d..136d67e`, [EV-162](../verification_evidence.md#ev-162). **Conditional 유지. 신규 P1·P2·P3 각 0건, 잔여 P2 1건(RV-374).**

| 확인 | 독립 결과 |
|---|---|
| 수신 인자 +3 s | GDB에서 기록 직후 `recv_timeout` 호출의 초 인자만 6 → 9로 바꿨다. 기록값 단정을 통과했고 실제 시간 상한 단정이 9.015 s에서 실패했다. |
| 수신 인자 +1 s | 같은 호출의 초 인자만 6 → 7로 바꿨다. 7.01 s에 시험이 통과했다. 수신 직전 기록한 값은 뒤에서 바뀐 인자를 관측하지 못한다. |
| 러너 지연 | 정상 수신이 반환한 직후부터 경과 시간을 읽기 전까지 GDB로 2.2 s 실행을 지연시켰다. 수신 인자를 바꾸지 않았고 같은 상한 단정이 8.210 s에서 실패했다. 실제 CI 러너에서 이 지연의 빈도는 미확인이다. |
| 제품 빌드 | `PendingShutdown`의 필드·초기화, `Arc` 복제, 기록용 잠금은 모두 `cfg(test)`다. 일반 빌드에서는 기존과 같이 기한과 유예의 포화 합을 채널 수신에 넘긴다. |

**[리뷰어] RV-374 잔여.** 2 s 여유는 +3 s 회귀를 검출하지만, 반환 후 시험 스레드가 늦게 재개되는 경우에도 같은 실패가 난다. 더 작은 수신 연장도 기록값과 실제 시간 단정을 함께 통과할 수 있다. 시험 주석의 「여유보다 작은 연장은 기록값으로 잡는다」는 호출처에서 바꾼 경우에만 성립한다. 내부 수신 경계에 시험용 수신기를 주입해 실제로 넘긴 `Duration`을 확인하고 `Timeout`을 반환하게 하면, 수신 한도와 `Unresponsive` 변환을 러너 시간과 무관하게 검증할 수 있다. 수신 인자만 +1 s·+3 s로 바꿀 때 모두 실패하는지 확인한다. [수신 경계](../../../crates/dot-logger/src/logger/mod.rs#L602) · [상한 단정](../../../crates/dot-logger/src/logger/tests.rs#L1072)

**독립 실행:** Linux Rust 1.96.0 `remote`의 `logger::tests` 42개, 일반 `remote` 빌드 검사, fmt, 대상 diff 공백 검사 통과. GDB 확인에서는 코드와 시험 파일을 그대로 사용했다. **미확인** Windows·macOS 브랜치 CI, 전체 feature 행렬·Miri.

## 9. 처리담당 (개발 세션) — RV-374 2차 잔여 조치 (2026-12-10)

| ID | 판정 | 조치 | 검증 근거 |
|---|---|---|---|
| RV-374 | 수용 | 수신 경계에 시험용 수신기를 주입했다. `PendingShutdown.progress`의 타입을 `ProgressReceiver`로 두고, 일반 빌드는 `Receiver<Progress>`, 시험 빌드는 `ObservedReceiver`(같은 이름의 `recv_timeout`)다. 그래서 `wait`의 수신 호출 한 줄이 두 빌드에서 같은 코드이고, 그 호출이 실제로 넘긴 `Duration`을 `ReceiveProbe.bound`가 받는다. `ReceiveProbe.time_out`이면 기다리지 않고 `Timeout`을 돌려준다. §7의 실제 시간 상한(`RECEIVE_SLACK`)과 `wait` 안 기록은 없앴다. 새 시험 `a_report_receive_that_times_out_returns_unresponsive_with_the_wait`: 주입 수신기가 즉시 `Timeout` → `Unresponsive`, 넘긴 값 = 기한 7 s + 유예, 이어서 같은 핸들이 실제 수신으로 `Closed`(넘긴 값 `BOUND`). 무응답 시험은 실제 대기의 하한과 넘긴 값만 단정한다 | 돌연변이 5종 모두 두 시험에서 실패 — 수신 인자만 +3 s·+1 s·−1 s, 호출처 +1 s, `Timeout` → `WorkerFailed` |

**남는 검출 공백:** 수신 호출은 두 빌드가 같은 코드이고, 바뀌는 것은 수신기 타입뿐이다(일반 빌드는 std `Receiver::recv_timeout`). 실제 시간 상한 단정이 남지 않는다.

**검사:** fmt, Clippy `-p dot-logger` 기본·`remote` `-D warnings` 0, rustdoc `-D warnings` 0(`--document-private-items`의 기존 오류 3건 `output.rs`·`profiling.rs`는 변경 전과 같음), `logger::tests` 기본 26·`remote` 43 Pass, `dot-logger --lib --features remote` 201 Pass, 바쁜 루프 24개 부하 3/3. **미확인:** Windows·macOS(브랜치 CI 예정), 워크스페이스 전체·feature 행렬·Miri.

## 10. 3차 재확인 (2026-12-10)

대상 `f740a90..3a246d4`, [EV-162](../verification_evidence.md#ev-162). **Conditional. RV-374~376 조치 확인, 신규·잔여 P2 1건(RV-377). P1·P3 각 0건.**

| 확인 | 독립 결과 |
|---|---|
| RV-374 수신 상한 | GDB에서 공용 `recv_timeout` 호출에 전달되는 초 인자만 12 → 13, 12 → 15로 각각 바꿨다. 주입 수신기는 즉시 `Timeout`을 반환했고 두 실험에서 0.01 s에 수신 인자 동등성 단정이 실패했다. 정상 실행은 `Unresponsive`와 정확한 12 s를 확인했다. 기존 무응답 시험의 실제 대기 하한은 유지되고 2 s 상한 여유는 제거됐다. |
| 일반 빌드 및 `Debug` | 비시험 빌드에서 별칭은 `Receiver<Progress>`이고 `PendingShutdown`에 이 타입의 `progress` 필드 하나와 동일한 `derive(Debug)`를 사용한다. 따라서 수신·오류 변환·파생 `Debug`의 필드 구성 및 포맷은 main의 구현과 같다. 시험용 수신기·probe·잠금·`Arc` 복제는 `cfg(test)` 경로에만 있다. |

### RV-377 — 수신 주입 시험이 파일 종료의 7초 기한에 기대어 실패한다

**[리뷰어]** 새 시험은 주입 수신기가 `Timeout`을 반환한 뒤 같은 핸들의 첫 실제 보고를 `Closed`로 요구하고 파일 발행이 기한 안에 끝났어야 참인 `last.is_success()`도 단정한다. 수신 시작 직전 GDB로 프로세스를 7.2 s 정지시켜 이미 전달한 종료 기한을 넘겼다. `Unresponsive`와 12 s 인자 단정은 통과했으나 다음 실제 수신은 정상적인 `Incomplete`였고, 시험은 7.23 s에 `closes`에서 실패했다. 실제 CI에서 이 지연의 빈도는 미확인이다. [첫 실제 수신](../../../crates/dot-logger/src/logger/tests.rs#L1112) · [파일 성공 조건](../../../crates/dot-logger/src/logger/mod.rs#L450)

주입 시험은 `Timeout` 변환과 정확한 수신 인자를 검증하는 데 그친다. 반환된 핸들의 실제 수신은 기존 무응답 시험에서 확인한다. 같은 시험에서 핸들의 재사용까지 검증하려면 준비된 보고를 시험 채널에 넣어 실제 파일 종료 시각과 분리한다.

**독립 실행:** Linux Rust 1.96.0에서 `remote`의 `logger::tests` 43개, 일반 `remote` 빌드 검사, fmt 및 대상 diff 공백 검사 통과. 위 GDB 실험은 코드와 시험 파일을 그대로 사용했다. **미확인** Windows·macOS 브랜치 CI 및 전체 feature 행렬·Miri.

## 11. 처리담당 (개발 세션) — RV-377 조치 (2026-12-10)

| ID | 판정 | 조치 | 검증 근거 |
|---|---|---|---|
| RV-377 | 수용 | 주입 시험(`a_report_receive_that_times_out_returns_unresponsive`로 이름 변경)은 `Timeout` → `Unresponsive`와 넘긴 값(기한 + 유예)만 단정한다. `Closed`·`is_success`·두 번째 인자 단정은 없앴다. 반환된 핸들의 실제 수신은 무응답 시험이 맡는다. 뒤의 수신은 단정이 아닌 정리다 — 임시 디렉터리를 지우기 전에 종료를 끝내려고 `Closed`까지 기다리며, 기한을 넘겨 `Incomplete`가 먼저 와도 그 핸들로 계속 기다린다 | 기한을 임시로 0으로 바꿔 첫 실제 보고가 `Incomplete`인 경로를 3/3 재현 → 통과(되돌림). 돌연변이: 수신 인자만 +1 s, `Timeout` → `WorkerFailed` → 검출 |

**검사:** fmt, Clippy `-p dot-logger` 기본·`remote` `-D warnings` 0, `logger::tests` 기본 26·`remote` 43 Pass. **미확인:** Windows·macOS(브랜치 CI 예정).

## 12. 4차 재확인 (2026-12-10)

대상 `e9799aa..078d388`. **Pass. RV-374~377 조치 확인, 신규·잔여 P1·P2·P3 각 0건.**

| 확인 | 독립 결과 |
|---|---|
| RV-377 지연 후 정리 | §10과 같이 첫 수신 직전 GDB로 7.2 s 정지했다. 정리에서 실제 `Incomplete`와 이어지는 `Closed`를 각각 확인했다. 시험은 7.23 s에 통과했다. 파일 발행의 기한 내 성공을 요구하던 단정은 제거됐다. 정리에서는 보고가 끊기거나 `BOUND`(30 s) 안에 오지 않으면 실패한다. |
| RV-374 수신 인자 | GDB에서 수신 인자만 12 → 13 s로 바꿨다. `Unresponsive` 변환 뒤 인자 단정이 0.01 s에 실패했다. 실제 수신을 통한 재대기는 기존 무응답 시험이 계속 검사한다. |

**독립 실행:** Linux Rust 1.96.0 `remote`의 `logger::tests` 43개, fmt 및 대상 diff 공백 검사 통과. GDB 실험에서 코드와 시험 파일은 그대로 사용했다. **미확인** Windows·macOS 브랜치 CI와 전체 feature 행렬·Miri. [주입 시험 정리](../../../crates/dot-logger/src/logger/tests.rs#L1108)
