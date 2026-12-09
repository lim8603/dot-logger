# REV-093 — TASK-052 단계 4 S2 링 제어 영역·hub fence 독립 리뷰

| 항목 | 내용 |
|---|---|
| 일자 / 리뷰어 | 2026-12-09 / Codex |
| 대상 | [요청서](REV-093_REQUEST.md), `task-052-s2`의 `6f8e165..2c59977`(제품 구현 `11f0302`), [MS-013 §5.1](../../04_implementation/milestones/MS-013.md#L209)·[§5.6](../../04_implementation/milestones/MS-013.md#L328)·[§5.10](../../04_implementation/milestones/MS-013.md#L487), [ADR-019](../../03_design_artifacts/adrs/ADR-019_transmission_switch_wire.md), [API §25.4 S2](../../03_design_artifacts/interface_contract.md#L1793), [EV-160](../verification_evidence.md#ev-160) |
| 종합 판정 | 최초·1차 재확인 **Conditional** · 2차 재확인 **Pass** · 3차 재확인 **Conditional** · 4차 재확인 **Pass** |
| 상태 | **Resolved** — RV-367~373 조치 확인, 신규 지적 0건. 조치 커밋 브랜치 CI와 최종 수락 대기 |

## 1. 요약정리

**P1 0건, P2 4건, P3 1건.** 대기 표시가 설정된 기록 자리를 깎아 실제 기록 손실을 일으킨다. 기록 없는 턴에 들어간 표시의 배포는 1초 보조 타이머까지 밀린다. S3에서 호출할 조회 메서드 두 곳은 기존 host 봉인의 무대기 전제를 깨며, heartbeat 시험은 스케줄러 지연을 기능 실패로 판정한다. 공개 `backlog().records`에는 표시가 섞인다.

| 확인 | 결과 |
|---|---|
| 링 순서·재사용 | 기록·표시는 같은 SPSC entry 링을 지나고 표시 값 저장은 entry의 Release 게시보다 앞선다. reader가 값을 읽고 entry를 꺼낸 뒤 `markers_taken`을 Release로 전진시킨다. host의 Acquire로 가장 오래된 미소비 표시를 앞지르지 않으므로 K = 4로 제한할 때 `pushed % 5` 재사용은 안전하다. ③과 ⑥ 사이에 다른 생산자는 없고 소비는 자리를 늘리는 방향이다. 기록 용량은 RV-367 참조. |
| ⑥ 적용·실패 | host는 분배 턴 사이에 observe 상태를 바꾸고 영수증을 쓴 뒤 같은 경계·시각으로 표시를 넣고 epoch를 게시한다. 출력 실패를 host가 반영한 뒤에는 남은 표시와 무관하게 자리가 있다고 답하고 새 표시를 쌓지 않는다. |
| 가입·배포 | `take_marker`의 링 위치 갱신과 대상 ID 수집은 가입과 같은 ledger → registry 잠금 아래에서 직렬화된다. 갱신 전에 가입한 구독은 배포 대상이고, 갱신 뒤 가입한 구독은 새 위치에서 초기 표시를 받는다. 구독 핸들은 ledger 전에 얻고 뒤에 해제한다. 표시 배포의 값 복사는 기존 자리와 ID 배열을 사용하며 새 할당은 없다. |
| 큐·회계 | 표시 앞 기록은 마지막 chunk까지 나가고, 열린 Gap은 표시 직전에 닫힌다. 표시 뒤 들어온 기록은 표시 뒤에 나간다. 제어 자리는 ACK 창을 쓰지 않는다. `MarkerOverflow`는 구독만 닫고 기존 종결 처리로 대기·부분 기록을 `cut`, 송신 완료 사본을 `unacked`에 센다. 기존 enqueue 시각 기준 lease는 표시 대기 중에도 흐르며 만료가 감지되면 같은 종결 규칙이 적용된다. |
| heartbeat·예약·API | hub는 표시 구독의 유휴 상태에서만 `age/2` 이벤트를 내며 기록·표시·Gap이 앞선다. 서버 타이머·wire·종료 표시는 예정된 S3 범위다. 링 제어 배열 5개, 스레드 버퍼의 `max(최대 payload, 8P)`, hub 링 위치·구독 제어 자리의 예산 가산과 실제 예약을 대조했다. `ObservedItem`·`ObservedMarker`의 `#[non_exhaustive]`, `try_next` 시그니처·호출부·CHANGELOG를 확인했다. |
| 독립 실행 | Linux Rust 1.96.0 `remote` 라이브러리 195개와 `tc_015_observer` 통합 15개 통과. 라이브러리 안의 `routing::observer` 5개, `ledger_tests` 26개, facade 표시 시험 1개, `switch` 42개(필터 간 중복 포함)도 따로 실행했다. 1.85.0 `remote`의 `marker` 필터 14개 통과. fmt, 요청 범위 diff 공백 검사, 1.96.0 `remote` Clippy, strict rustdoc(전체 기능·core 단독), 통합 가드 52/60 통과. |
| 독립 재현·미확인 | 원본 `observer.rs`와 `rtrb`를 사용한 임시 검증에서 기록 자리 감소와 backlog 오계수를 확인했다. 실제 facade 시험을 Linux `strace`로 추적해 네트워크 스레드의 1초 대기를 확인했고, 시험 프로세스의 sleep 복귀에 지연을 주어 heartbeat 시험 실패를 재현했다. 저장소 밖에서 원본 `hub.rs`를 포함한 검증으로 상태 잠금만 보유했을 때 실제 봉인이 반환하지 않는 것도 확인했다. **미확인** macOS·Windows 브랜치 CI, 전체 feature 행렬·Miri, EV-160의 돌연변이 8종 개별 재실행. |

## 2. 파일 변경표

| 구분 | 파일 | 내용 |
|---|---|---|
| 생성 | 이 리뷰 문서 | 최초 판정과 지적 |
| 수정 | [project_state.md](../../06_evolution/project_state.md) | REV-093 Open 등록 |
| 검토 | [routing/observer.rs](../../../crates/dot-logger/src/routing/observer.rs), [routing/mod.rs](../../../crates/dot-logger/src/routing/mod.rs), [routing/types.rs](../../../crates/dot-logger/src/routing/types.rs) | SPSC entry 순서, 제어 자리, dispatcher, 공개 reader 계약 |
| 검토 | [logger/host.rs](../../../crates/dot-logger/src/logger/host.rs), [logger/switch.rs](../../../crates/dot-logger/src/logger/switch.rs), [logger/remote.rs](../../../crates/dot-logger/src/logger/remote.rs), [logger/budget.rs](../../../crates/dot-logger/src/logger/budget.rs), [logger/mod.rs](../../../crates/dot-logger/src/logger/mod.rs) | ⑥ 표시 게시, 네트워크 소비와 예산 연결 |
| 검토 | [remote/hub.rs](../../../crates/dot-logger/src/adapters/remote/hub.rs), [remote/server.rs](../../../crates/dot-logger/src/adapters/remote/server.rs), [remote/mod.rs](../../../crates/dot-logger/src/adapters/remote/mod.rs) | 가입·구독 큐 경계, 종결, heartbeat 및 서버 연결 지점 |
| 검토 | [ledger_tests.rs](../../../crates/dot-logger/src/adapters/remote/ledger_tests.rs), [remote/tests.rs](../../../crates/dot-logger/src/adapters/remote/tests.rs), [logger/tests.rs](../../../crates/dot-logger/src/logger/tests.rs), [switch_tests.rs](../../../crates/dot-logger/src/logger/switch_tests.rs), [tc_015_observer.rs](../../../crates/dot-logger/tests/tc_015_observer.rs) | 허용량·순서·회계·스위치 회귀 시험 |
| 검토 | [API 계약](../../03_design_artifacts/interface_contract.md#L1793), [CHANGELOG.md](../../../CHANGELOG.md) | 공개 API 및 S2 내부 계약 |

## 3. 클래스(타입) 변경표

| 대상 diff | 파일 | 타입 | 역할 |
|---|---|---|---|
| 추가·수정 | `routing/observer.rs` | `Entry`, `ControlSlot`, `Observer`, `ObserverReader`, `Shared` | 기록과 표시의 공통 순서, 제어 저장소와 자리 회수 |
| 추가 | `routing/types.rs` | `ObservedItem`, `ObservedMarker` | 기록 또는 생산자별 경계를 담은 표시를 반환 |
| 수정 | `routing/mod.rs`, `logger/host.rs`, `logger/switch.rs` | `Router`, `Dispatcher`, `Switching`, `Target`, `Switch` | 링 예약·구축, 자리 확인, 명령 적용과 표시 게시 |
| 추가 | `adapters/remote/hub.rs` | `MarkerValues`, `MarkerPlace`, `EndCause` | 링 위치·구독 표시 값과 overflow 종결 이유 |
| 수정 | `adapters/remote/hub.rs`, `adapters/remote/server.rs` | `Registry`, `RemoteHub`, `Subscription`, `SubState`, `Event`, `SubscriptionStream` | 가입과 표시 배포, 큐·lease, 서버 연결 |
| 수정 | `logger/mod.rs`, `logger/remote.rs` | `LoggerBuilder`, `Runtime`, `NetworkThread` | hub 표시 초기값, 스레드 소비와 예산 연결 |

## 4. 리뷰 포인트

| ID | 중요도 | 위치·계약 | 문제 | 처리 제안 | 처리담당 판정 | 상태 |
|---|---|---|---|---|---|---|
| RV-367 | P2 | [기록 자리 검사](../../../crates/dot-logger/src/routing/observer.rs#L386), [영역 분리 계약](../../04_implementation/milestones/MS-013.md#L225) | 대기 표시만큼 기록 저장량이 줄고 작은 링은 빈 기록 영역에서도 사본을 버린다 | 기록 수와 제어 수의 상한을 각각 적용하고 표시가 있을 때도 선언한 기록 수를 검증 | 수용 · 조치 확인 | Resolved |
| RV-368 | P2 | [host 깨우기](../../../crates/dot-logger/src/logger/host.rs#L727), [K11](../../04_implementation/milestones/MS-013.md#L613) | 표시만 게시한 턴은 네트워크 스레드를 깨우지 않는다 | 기록 또는 표시 게시 때 턴당 한 번 깨우고 기록 없는 OFF·ON 경로 검증 | 수용 · 조치 확인 | Resolved |
| RV-369 | P2 | [heartbeat·종결 조회](../../../crates/dot-logger/src/adapters/remote/hub.rs#L424), [host 봉인](../../../crates/dot-logger/src/adapters/remote/hub.rs#L981), [구독 종료 순회](../../../crates/dot-logger/src/adapters/remote/hub.rs#L1033) | 조회가 ledger 없이 상태를 잠가 host 봉인이 구독 스레드를 기다릴 수 있다 | 상태 잠금 선행 조건을 지키고 조회와 봉인의 경합을 검증 | 수용 · 조치 확인 | Resolved |
| RV-370 | P2 | [미요청 구독 시험](../../../crates/dot-logger/src/adapters/remote/ledger_tests.rs#L970), [heartbeat 시험](../../../crates/dot-logger/src/adapters/remote/ledger_tests.rs#L999) | 실제 시계 여유에 의존해 러너가 늦으면 기능이 맞아도 실패한다 | 시간 입력을 통제하고 facade의 로그 재시도에도 상한을 둠 | 수용 · 2차 조치 확인 | Resolved |
| RV-371 | P3 | [`ObserverReader::backlog`](../../../crates/dot-logger/src/routing/observer.rs#L493), [공개 `Volume`](../../../crates/dot-logger/src/routing/types.rs#L93) | `records`가 payload 기록과 제어 표시를 합산한다 | 기록 수만 보고하고 표시 단독 및 혼합 backlog 시험 추가 | 수용 · 조치 확인 | Resolved |

### RV-367 — 대기 표시가 설정된 기록 자리를 잠식한다

**[리뷰어]** entry 링 용량은 `ring_records + 5`다. 그런데 `observe`는 표시가 이미 차지한 자리까지 뺀 전체 여유가 5 이하이면 거절한다. 표시가 M개 대기 중이면 기록은 최대 `max(0, ring_records − M)`개만 들어간다. 독립 검증에서 기록 2개·payload 64 B를 선언하고 OFF·ON 두 쌍을 쌓은 뒤 1 B 기록 2개를 복사했다. payload 사용량 0 B에서 복사 0건, `ring_full` 2건·2 B였다. 기존 시험은 기록 영역을 먼저 채운 뒤 표시 4개를 넣는 방향만 검증한다. 마지막 ON 뒤 독립된 기록 영역에 다시 기록이 들어갈 수 있어야 한다. [지원 용량](../../../crates/dot-logger/src/routing/types.rs#L81), [링 확보](../../../crates/dot-logger/src/routing/observer.rs#L233), [기록 검사](../../../crates/dot-logger/src/routing/observer.rs#L364)

기록과 제어 각각의 소비·게시 위치에서 용량을 판정한다. 기록 2자리·표시 4개에서 2개 기록이 들어가고 3번째만 `ring_full`이 되는지와 링 순서를 확인한다.

### RV-368 — 기록 없는 턴의 새 표시가 보조 타이머에 묶인다

**[리뷰어]** host는 분배 뒤 복사된 기록 수가 바뀌었을 때만 `network.wake()`를 부른다. 스위치 명령은 그보다 뒤에서 표시를 게시하고 별도 신호를 보내지 않는다. 기존 facade 표시 시험을 `strace -ff -tt -T -e trace=futex,prctl`로 실행하자 `dot-logger-network`가 OFF 표시 뒤 기록을 받지 않는 구간에서 1.000107 s futex 만료로 깨어났다. 시험은 10초까지 기다려 통과한다. 유휴 연결로 스위치만 빠르게 바꾸면 OS 스케줄링이나 구독자 지연 없이도 표시 4개가 차 이후 변경이 `Busy`에 이를 수 있다. [깨우기 조건](../../../crates/dot-logger/src/logger/host.rs#L624), [스위치 처리](../../../crates/dot-logger/src/logger/host.rs#L709), [보조 대기](../../../crates/dot-logger/src/logger/remote.rs#L345)

⑥에서 게시한 표시를 host 깨우기 조건에 포함한다. parked 상태를 통제한 실제 경로에서 뒤따르는 기록 없이 OFF·ON 표시 둘 다 이벤트로 깨우는지 확인한다.

### RV-369 — 상태만 잠그는 조회가 host 봉인의 무대기 조건을 깬다

**[리뷰어]** 기존 host 봉인은 ledger와 registry를 `try_lock`으로 잡은 뒤 `end_all`에서 개별 `state.lock()`을 한다. 종전 프로덕션 경로에서 state를 잡으려면 ledger가 필요해, host가 ledger를 얻으면 다른 스레드는 state를 가지고 있지 않았다. S2의 `heartbeat_at()`과 `ended_by()`는 ledger 없이 state를 잡는다. S3 서버에서 조회 스레드가 그 사이 선점되면 host가 두 바깥 잠금을 쥔 채 해당 구독을 기다리고, 실패 격리나 종료 정산도 함께 밀린다. S2 서버의 두 조회 연결은 S3 예정이므로, 독립 검증에서 조회와 같은 상태 잠금만 보유한 채 원본 `try_seal`을 호출했다. 두 바깥 잠금이 잡힌 것을 확인한 뒤 40 ms 동안 봉인이 반환하지 않았고, 상태 잠금을 풀자 완료했다. [새 조회](../../../crates/dot-logger/src/adapters/remote/hub.rs#L412), [봉인](../../../crates/dot-logger/src/adapters/remote/hub.rs#L966), [상태 잠금](../../../crates/dot-logger/src/adapters/remote/hub.rs#L1018)

두 조회에도 ledger 선행 규칙을 적용하거나, 봉인이 기다리는 state 밖에서 조회 자료를 읽는다. 조회를 멈춰 둔 상태에서 host 봉인이 즉시 돌아오는 경계를 확인한다.

### RV-370 — heartbeat 시험에서 스케줄링 지연이 기능 실패가 된다

**[리뷰어]** 표시 미요청 시험은 ACK하지 않은 기록의 lease를 40 ms로 잡고 30 ms를 실제로 잔다. 생성·전송·스케줄링에 남은 여유는 최대 10 ms다. Linux에서 이 시험 하나만 실행하며 `strace -f -e inject=clock_nanosleep:delay_exit=30000`으로 sleep 복귀를 30 ms 늦췄다. 표시·heartbeat 유무를 판정하기 전에 기존 lease가 만료되어 `Err(Gone)`에서 실패했다. 표시 구독의 반주기 시험도 연달아 호출하는 `next()` 사이 정지 시간이 30 ms보다 짧다고 가정한다. facade 시험의 `try_log` 반복에는 실패 시 빠져나올 상한이 없다. [미요청 구독](../../../crates/dot-logger/src/adapters/remote/ledger_tests.rs#L968), [유휴 반주기](../../../crates/dot-logger/src/adapters/remote/ledger_tests.rs#L993), [facade 입구](../../../crates/dot-logger/src/logger/tests.rs#L1843)

유휴·lease 경계는 명시한 시각으로 확인한다. 미요청 구독의 heartbeat 확인은 ACK 또는 빈 큐로 기록 lease에 의존하지 않게 하고, facade는 입구가 계속 거절될 때도 유한 시간에 실패하도록 한다.

### RV-371 — 공개 backlog 기록 수에 표시까지 들어간다

**[리뷰어]** `backlog()`의 문서와 `Volume`은 기록과 payload 바이트를 센다. 이제 `entries.slots()`에 표시도 섞인다. 독립 검증에서 기록을 한 건도 넣지 않고 표시만 4개 쌓자 `Volume { records: 4, bytes: 0 }`이 나왔다. 이 값으로 느린 기록 소비나 남은 기록 수를 진단할 수 없다. 0 B 기록도 유효하므로 바이트 수로 보정할 수 없다. [backlog 구현](../../../crates/dot-logger/src/routing/observer.rs#L472), [공개 계약](../../03_design_artifacts/interface_contract.md#L1434)

공개 `records`에는 게시한 payload 기록만 넣는다. 표시만 있는 링에서는 0건, 표시와 0 B 기록이 섞인 링에서는 실제 기록 수를 돌려주는지 검증한다.

### 후속 의견

- S3의 표시 송신에서 `Subscription::next()`는 ledger·state 잠금 안에서 경계 Box를 복제한다. S2의 네트워크 스레드 배포 할당 0과 별개로, wire 인코딩 시점의 표시 복제본·전송 버퍼 동시 보유량을 시작 크기 검증 및 예약에 맞춘다. [이벤트 반환](../../../crates/dot-logger/src/adapters/remote/hub.rs#L376), [메모리 피크](../../04_implementation/milestones/MS-013.md#L487)
- 가입 직후 초기 표시가 제어 자리에서 대기하는 동안 다음 표시가 오면 기존 1자리 규칙에 따라 `MarkerOverflow`로 종결한다. S3에서 초기 표시를 보내기 전 종결과 이미 보낸 뒤 종결의 End 순서를 각각 확인한다. [초기 표시](../../../crates/dot-logger/src/adapters/remote/hub.rs#L633), [제어 자리](../../../crates/dot-logger/src/adapters/remote/hub.rs#L426)

## 5. 처리담당 (개발 세션) — 최초 지적 조치 (2026-12-09)

| ID | 판정 | 조치 | 검증 근거 |
|---|---|---|---|
| RV-367 | 수용 | 기록 수를 따로 센다: 링 안 기록 = 복사한 수(`stats.copied.records`, dispatcher만 씀) − 꺼낸 수(`Shared::records_taken`, reader가 pop 뒤 Release). 기록은 이 값이 `ring_records` 미만일 때만 들어가고, 대기 표시는 기록 자리를 줄이지 않는다. 늦게 읽은 `records_taken`은 기록 수를 크게만 보므로 기록이 `ring_records`를 넘지 않고, 제어 entry 5개는 늘 비어 있다(`push_marker`의 「도달 불가」 주석 근거 갱신) | `waiting_markers_leave_the_record_entries_free`(기록 2자리·표시 4개 → 기록 2개 복사·3번째만 `ring_full`, 링 순서 표시 4 → 기록 2, 꺼낸 뒤 다시 들어감). 돌연변이: 이전 판정(`entries.slots() <= CONTROL_SLOTS`) 복원 → 검출 |
| RV-368 | 수용 | `Dispatcher::observer_copied` → `observer_published`(복사한 기록 + 넣은 표시). host는 턴 전에 값을 읽고, **스위치 처리 뒤** 바뀌었으면 네트워크 스레드를 1회 깨운다(턴당 1회 유지). 시험용 계수 `network_wakes`(`cfg(test)`) | facade `a_switch_marker_reaches_a_marker_stream_in_its_place`: 기록 1 전달 뒤 OFF 변경 → 뒤따르는 기록 없이 host 깨우기 계수가 는다(시간 판정 아님, 상한 10 s). 돌연변이: 표시를 게시 수에서 뺌 → 검출 |
| RV-369 | 수용(ledger 선행) | `heartbeat_at`·`ended_by`도 다른 상태 접근(`next`·`ack`·`close`·`offer`·`take_marker`)처럼 ledger를 먼저 잡는다. hub 안 `state.lock()` 전수(10곳) 확인 — 나머지는 모두 ledger 아래였다 | `a_stream_query_waiting_for_the_ledger_holds_no_state`: ledger를 쥔 채(host 봉인 위치) 두 조회를 각각 띄우면 둘 다 끝나지 않고, 그동안 구독 상태 잠금이 비어 있다. ledger를 놓으면 값을 돌려준다. 돌연변이: 각 조회의 ledger 제거 2종 → 모두 검출(처음 한 스레드에서 두 조회를 이어 부른 판은 한쪽 제거를 놓쳐 분리) |
| RV-370 | 수용 | `Subscription::next` → `next_at(waker, now)` 위임(lease 만료와 heartbeat를 같은 `now` 하나로 판정 — 종전 `Instant::now()` 2회). 미요청 구독 시험은 lease 5 s·기록 ACK 뒤 1시간 뒤 시각으로 판정. heartbeat 시험은 `due − 1 ns`(없음)·`due`(기록 먼저, ACK)·다음 `due − 1 ns`(없음)·`due`(heartbeat)·같은 시각 재호출(없음)을 모두 주어진 시각으로. facade 시험의 `try_log` 재시도에 10 s 상한 | 두 시험에 `sleep` 없음. 돌연변이: 표시 없는 구독에도 heartbeat → 검출, 반주기 `>=` → `>` → 검출 |
| RV-371 | 수용 | `backlog().records` = 복사한 수 − 꺼낸 기록 수(표시 제외). rustdoc·API §25.1 행에 「표시는 기록이 아니라 세지 않음, 게시 중 기록 하나를 빠뜨릴 수 있음」 | `the_backlog_counts_records_not_markers`(표시만 4개 → 0건, 0 B 기록 2 + 표시 + 4 B 기록 → 3건·4 B, 표시를 꺼내도 기록 수 불변). 돌연변이: 종전 식 복원 → 검출 |

**후속 의견 2건**은 S3 범위라 [TASK-052](../../04_implementation/tasks/TASK-052.md) S3 행에 옮겼다(경계 Box 복제·전송 버퍼 동시 보유량의 예약 반영, 초기 표시 송신 전·후 종결의 End 순서).

**문서:** [API §25.1](../../03_design_artifacts/interface_contract.md) `ObserverReader::backlog`, §25.2 K11 행(게시 수 기준 깨우기), §25.4 S2 「링 제어 영역」·「유휴 heartbeat」·시험 문단. 근거 [EV-161](../verification_evidence.md#ev-161).

**로컬 검사:** fmt, Clippy `-D warnings` 6조합(워크스페이스 all-features, `-p dot-logger` 기능 없음·`remote`, 1.96.0·1.85.0) 0, rustdoc 0, 두 Rust 워크스페이스 각 **975 Pass**·5 ignored(972 + 3), feature 행렬 23/23(18:25~18:37 KST), 통합 가드 52/60 Pass. **미확인:** macOS·Windows(브랜치 CI는 재확인 Pass 뒤), Miri.

## 6. 1차 재확인 (2026-12-09)

대상 `18ec1bb..20fcedf`, [EV-161](../verification_evidence.md#ev-161). **Conditional 유지. 신규 P1 0·P2 1·P3 0, 기존 잔여 P2 1(RV-370).** `next()`가 ledger를 기다리기 전에 읽은 시각으로 만료를 판정해, 기다리는 동안 lease가 끝난 기록을 송신한다.

| ID | 결과 | 근거 |
|---|---|---|
| RV-367 | 조치 확인 | 기록 2자리와 대기 표시 4개를 함께 채우고 세 번째 기록만 버리는 시험 통과. 기록은 entry를 꺼낸 뒤 Release로 회수 수를 전진시킨다. host의 Acquire가 이전 회수 수를 보면 이용량을 크게 읽으므로 기록이 제어 자리를 덮지 않는다. 추가 필드는 기존 `size_of` 예약에 포함된다. |
| RV-368 | 조치 확인 | host는 스위치 처리까지 마친 뒤 기록·표시 게시 수를 비교해 한 번 깨운다. 실제 facade 시험을 다시 `strace`로 추적한 결과 네트워크 스레드는 1초 보조 타이머 만료 없이 깨어났고 시험은 0.02 s에 끝났다. |
| RV-369 | 조치 확인 | 두 조회 모두 ledger부터 획득한다. 프로덕션의 구독 상태 잠금 경로를 대조했고 독립 실행에서 조회·봉인 관련 회귀 시험이 통과했다. |
| RV-370 | 일부 확인 | 미요청 구독의 유휴 판정은 시각 주입으로 확인하고 facade 입구 재시도는 10초 상한을 갖는다. 유휴 heartbeat 시험은 60 ms lease의 기록을 받은 뒤 실제 시계로 ACK한다. 아래 잔여 참조. |
| RV-371 | 조치 확인 | 표시만 대기할 때 0건, 0 B 기록을 섞었을 때 기록만 합산하며 표시를 꺼내도 기록 수는 그대로다. 독립 실행에서 새 시험과 observer 통합 시험이 통과했다. |

Linux에서 fmt와 커밋 diff 공백 검사를 통과했다. Rust 1.96.0 `remote` 라이브러리 198개·`tc_015_observer` 15개, Rust 1.85.0 `remote`의 `marker` 필터 16개가 통과했다. S3 후속 의견 두 건은 [TASK-052 S3](../../04_implementation/tasks/TASK-052.md#L23)에 반영됐다. **미확인** macOS·Windows 브랜치 CI, 전체 feature 행렬·Miri, EV-161의 돌연변이 개별 재실행.

### RV-370 잔여 — heartbeat 시험의 ACK는 실제 60 ms lease를 쓴다

**[리뷰어]** `next_at`에 시각을 넘겨도 시험의 `ack`는 실제 현재 시각으로 lease 만료를 확인한다. Linux에서 해당 시험만 실행하고 GDB로 `Subscription::ack` 진입 시 100 ms 정지한 뒤 재개했다. 반주기 판정을 확인하기 전에 ACK가 `Gone`을 반환해 실패했다. 기록 우선 순서와 유휴 반주기를 별도 구독에서 확인하거나, enqueue·송신·ACK가 같은 통제 시계에 따르게 하여 60 ms 스케줄링 여유를 없앤다. [시험 ACK](../../../crates/dot-logger/src/adapters/remote/ledger_tests.rs#L1016), [ACK 시계](../../../crates/dot-logger/src/adapters/remote/hub.rs#L465)

### 신규 지적

| ID | 중요도 | 위치·계약 | 문제 | 처리 제안 | 처리담당 판정 | 상태 |
|---|---|---|---|---|---|---|
| RV-372 | P2 | [`Subscription::next`](../../../crates/dot-logger/src/adapters/remote/hub.rs#L318), [강제 종결 순서](../../04_implementation/milestones/MS-013.md#L378) | ledger 대기 중 만료된 기록을 보내고 `cut` 대신 `sent`에 센다 | 잠금을 획득한 뒤 실제 시각을 읽고 경합 중 lease 만료를 검증 | 수용 · 2차 조치 확인 | Resolved |

**[리뷰어]** 기존 `next`는 ledger·구독 상태를 확보한 뒤 만료를 판단했다. `20fcedf`의 `next`는 두 잠금보다 먼저 시각을 읽으며, 기다리는 동안 lease가 끝나도 그 시각으로 `expire`를 호출한다. 원본 hub를 저장소 밖 검증에 포함해 표시 미요청 구독에 1 B 기록을 넣었다. ledger를 잡은 상태에서 실제 `next()`가 잠금 대기에 들어간 것을 `HubLockContended` 증가로 확인하고, 1초 lease가 끝난 뒤 잠금을 놓았다. `next()`가 `Chunk`를 반환했고 `sent=1`, `cut=0`이었다. 승인된 순서는 만료 시 새 payload 송신을 중지하고 남은 사본을 `cut`으로 정산하는 것이다. 표시 요청 구독에서 쓰는 마지막 이벤트 시각도 같은 오래된 표본으로 기록된다. [잠금 전 시각](../../../crates/dot-logger/src/adapters/remote/hub.rs#L318), [만료 검사](../../../crates/dot-logger/src/adapters/remote/hub.rs#L298), [송신 계수](../../../crates/dot-logger/src/adapters/remote/hub.rs#L369)

테스트용 시각 공급은 유지하고, 프로덕션에서는 잠금을 모두 획득한 뒤 현재 시각을 읽는다. 잠금 대기 중 lease가 끝나면 `Gone`·`cut=1`·`sent=0`인지, 대기 뒤 실제로 낸 이벤트의 시각부터 반주기를 세는지 확인한다.

### 처리담당 (개발 세션) — 1차 재확인 조치 (2026-12-09)

| ID | 판정 | 조치 | 검증 근거 |
|---|---|---|---|
| RV-372 | 수용(조치 중 만든 회귀) | `next`·`next_at`(시험 전용 `cfg(test)`)은 `next_with(waker, now: Option<Instant>)`로 모인다. 운영 경로(`None`)는 ledger·구독 상태를 **모두 잡은 뒤** 시각을 읽어 lease 만료·Gap·heartbeat·마지막 이벤트 시각을 판정한다(20fcedf 이전 동작으로 복귀). hub 안 시각 읽기 전수(`ack`·`enqueue`·`discard_generations`·`PendingAck::state`)는 모두 잠금 뒤이거나 잠금과 무관 — 같은 증상은 이 한 곳뿐이었다 | `a_lease_that_lapses_while_waiting_for_the_ledger_sends_nothing`: ledger를 쥔 채 `next()`를 띄우고 lease(20 ms) 뒤 60 ms에 놓는다 → `Err(Gone)`, `cut` 1 건·1 B, `sent` 0, 계수 보존. 고친 코드는 스레드가 언제 잠금에 닿든 놓은 뒤의 시각을 읽으므로 결과가 하나다. 돌연변이: 시각 읽기를 잠금 앞으로 → 검출 |
| RV-370 잔여 | 수용 | heartbeat 시험의 `age`를 허용 최대 10 s로 올렸다. 판정은 모두 주어진 시각이라 `age`를 늘려도 시험 시간은 그대로이고, 실제 시계로 하는 ACK의 여유가 60 ms에서 10 s(lease 전체)가 됐다 | 해당 시험 통과(0.00 s대) |

**로컬 검사(18:47~19:02 KST):** fmt, Clippy `-D warnings` 6조합 0, rustdoc 0, 두 Rust 워크스페이스 각 **976 Pass**·5 ignored, feature 행렬 23/23, 통합 가드 52/60 Pass. **미확인:** macOS·Windows(브랜치 CI는 Pass 뒤), Miri.

## 7. 2차 재확인 (2026-12-09)

대상 `d9267e7..e883cea` 및 [EV-161](../verification_evidence.md#ev-161). 리뷰 시작 HEAD `4ec4477`에서 대상 이후 변경은 `project_state.md` 한 파일이었다. 판정 **Pass**, 신규·잔여 **P1 0·P2 0·P3 0**. RV-370·372를 포함해 RV-367~372의 조치를 모두 확인했다.

| ID | 결과 | 독립 검증 |
|---|---|---|
| RV-370 | 조치 확인 | 유휴 반주기의 직전·도달·동일 시각 재호출은 주입 시각으로 판정한다. 기록의 ACK는 실제 시계를 쓰며 시험 구성의 허용 최대치인 10 s lease가 적용된다. 1차와 같은 위치인 `Subscription::ack` 진입 시 GDB로 100 ms 정지한 뒤 재개했고, heartbeat 시험이 통과했다. |
| RV-372 | 조치 확인 | 운영 `next`는 ledger와 구독 상태를 잡은 뒤 시각을 읽는다. 같은 시각으로 lease 검사와 마지막 이벤트 갱신을 처리한다. 이전 독립 검증과 동일하게 실제 `next()`가 ledger 잠금에 경합한 것을 `HubLockContended` 증가로 확인한 뒤, 1초 lease가 만료된 다음 잠금을 놓았다. 결과는 `Gone`, `cut=1`, `sent=0`이었다. 저장소의 새 회귀 시험도 두 Rust에서 통과했다. |

**독립 실행:** Linux fmt와 대상 diff 공백 검사 통과. Rust 1.96.0 `remote` 라이브러리 199개·`tc_015_observer` 15개, Rust 1.85.0 `remote`의 `ledger_tests` 28개 통과. **미확인** macOS·Windows 브랜치 CI, 전체 feature 행렬·Miri, EV-161 돌연변이 개별 재실행. 브랜치 CI와 최종 수락은 개발 세션에서 진행한다.

## 8. 3차 재확인 (2026-12-09)

대상 `be70bb3..cdcb05a`. 브랜치 CI run `48277549201`(18/19)에서 실패한 RV-296의 회계 시험 조치다. 변경 범위는 단위 시험 1개와 [EV-161](../verification_evidence.md#ev-161)이다. **Conditional, 신규 P1 0·P2 1·P3 0.** 2,000회 모두 `false`를 반환해도 허용하도록 바꾼 판단은 승인된 읽기 계약과 맞는다. 읽기 성공마다 합계 대조를 유지하고, 정지 후 확정 표본의 합계 및 무할당 확인을 추가했다. 다만 첫 게시를 기다리지 않아 다른 스케줄링 실패가 생기며, 실제 게시 경합을 거친 읽기를 보장하지 않는다.

| ID | 중요도 | 위치·계약 | 문제 | 처리 제안 | 처리담당 판정 | 상태 |
|---|---|---|---|---|---|---|
| RV-373 | P2 | [writer 시작과 정지](../../../crates/dot-logger/src/adapters/remote/ledger_tests.rs#L729), [정지 뒤 단정](../../../crates/dot-logger/src/adapters/remote/ledger_tests.rs#L754), [RV-296](REV-086_TASK050_STAGE2_REVIEW.md#rv-296--묶음별-게시를-손실-파일에서-같은-시점처럼-사용한다) | 쓰기 스레드의 첫 게시 전에 읽기와 정지가 끝나면 시험이 실패한다. 정지 후 합계 대조만으로는 게시 경계를 넘은 표본을 검증할 수 없다 | 첫 게시를 동기화하고, 합계 읽기와 구독별 읽기 사이에 한 번의 게시를 삽입해 경계 검사를 확인 | 수용 · 4차 조치 확인 | Resolved |

**[리뷰어]** 독자가 2,000회를 읽고 `stop = true`를 쓰기 전 쓰기 스레드의 실행을 기다리는 지점이 없다. Ubuntu Rust 1.85 시험 바이너리에서 GDB로 `scope.spawn` 직전부터 정지 플래그를 쓴 직후까지 시험 스레드만 실행했다. 이후 쓰기 스레드를 재개하자 레코드 게시 없이 종료했다. 최종 `counts_into`는 일관된 스냅샷을 반환했고 건수·바이트 합계도 맞았으나, 추가된 `targeted.records > 0` 단정에서 실패했다. 배경 스레드가 실제로 먼저 게시했다는 전제가 시험에 남는다. [스레드 시작](../../../crates/dot-logger/src/adapters/remote/ledger_tests.rs#L730), [정지](../../../crates/dot-logger/src/adapters/remote/ledger_tests.rs#L748), [실패 단정](../../../crates/dot-logger/src/adapters/remote/ledger_tests.rs#L758)

첫 게시 완료를 채널이나 동등한 동기화로 확인한 뒤 읽기를 시작한다. RV-296의 핵심은 서로 다른 게시 시점의 합계와 구독별 계수를 한 표본으로 채택하지 않는 것이다. 경쟁 시험에서 `false`가 2,000번이어도 정지 후 검사는 성립하고, 게시가 읽기 구간 밖에서만 일어나도 시험이 통과할 수 있다. 합계 복사를 마치고 구독별 값을 읽기 직전에 게시가 바뀌게 해, 그 표본이 성공으로 채택되지 않고 재시도나 다음 호출에서 같은 게시 시점의 값을 읽는지 확인한다. 마지막 epoch 비교를 제거한 돌연변이는 그 순서에서 실패해야 한다. [합계 읽기](../../../crates/dot-logger/src/adapters/remote/ledger.rs#L809), [구독별 읽기와 epoch 재확인](../../../crates/dot-logger/src/adapters/remote/ledger.rs#L813)

**독립 실행:** Linux fmt·대상 diff 공백 검사와 두 Rust(1.85.0·1.96.0)의 `remote` `ledger_tests` 각 28개는 통과했다. 실행 순서를 제어한 검증에서는 위 실패를 재현했다. **미확인** `cdcb05a` 재실행 브랜치 CI 결과와 epoch 확인 제거 돌연변이의 개별 재실행.

### 처리담당 (개발 세션) — 3차 재확인 조치 (2026-12-09)

| ID | 판정 | 조치 | 검증 근거 |
|---|---|---|---|
| RV-373 | 수용 | ① 경쟁 시험은 쓰기 스레드를 띄우기 전에 시험 스레드가 첫 게시(`item` 1건)를 한다 — 스레드 순서와 무관하게 정지 뒤 읽기에 셀 것이 있다. ② 게시 경계는 결정적 시험으로 따로 본다: `ledger.rs`에 시험 전용 `thread_local` 훅 `BETWEEN_GROUPS`(`cfg(test)`, 한 번만 실행)를 두어 `consistent_into`가 합계를 복사한 뒤·구독별 값을 읽기 전에 게시 1회를 끼운다 | 새 시험 `a_publication_inside_a_read_is_never_taken_as_one_sample`: 훅이 실행되고, 읽기는 재시도로 성공하며 합계 `targeted` 4건 = 구독별 합 4건(한 게시 시점). 돌연변이: 마지막 epoch 재확인 제거 → 검출(합계 2·구독별 4). 두 Rust에서 두 시험 통과 |

## 9. 4차 재확인 (2026-12-09)

대상 `d9e1e8f..f0f3bf9`, [EV-161](../verification_evidence.md#ev-161). 판정 **Pass**, 신규·잔여 **P1 0·P2 0·P3 0**. RV-373의 두 경계를 모두 확인했다.

| 확인 | 독립 검증 |
|---|---|
| 쓰기 스레드 시작 지연 | 주 시험 스레드가 기록 한 건을 게시한 뒤 쓰기 스레드를 생성한다. Linux Rust 1.85에서 3차와 동일하게 GDB로 생성 직전부터 정지 플래그를 쓴 직후까지 시험 스레드만 진행시켰다. 이후 쓰기 스레드를 재개했고, 정지 뒤 표본의 합계·무할당 단정까지 통과했다. |
| 한 게시 시점 읽기 | `BETWEEN_GROUPS`는 테스트 빌드에만 들어간다. 현재 스레드의 훅을 꺼내 한 번 실행하고, 합계 복사와 구독별 계수 복사 사이에 두 번째 기록을 처리한다. 정상 빌드는 첫 표본을 폐기하고 재시도에서 합계·구독별 합이 각각 4인 표본을 반환했다. 저장소 밖 빌드에서 마지막 epoch 확인만 빼자 새 시험이 이전 합계 2와 새 구독별 합 4를 받아 실패했다. |

**독립 실행:** Linux fmt, 코드 범위 diff 공백 검사, Rust 1.85.0·1.96.0 `remote`의 `ledger_tests` 각 29개, 1.96.0의 `remote` 일반 빌드 검사(`cargo check`) 통과. 기본 공유 경로의 1.96.0 바이너리는 epoch 확인을 제거한 경우와 같은 실패를 보였다. 소스 해시가 `f0f3bf9`와 일치함을 확인하고 별도 빌드 경로에서 다시 컴파일한 결과를 판정에 사용했다. 리뷰 문서 끝의 빈 줄은 이 절을 추가하며 정리했다. **미확인** 이전 커밋 `cdcb05a`의 브랜치 CI run `48290810845` 결과 및 조치 커밋의 브랜치 CI 결과.
