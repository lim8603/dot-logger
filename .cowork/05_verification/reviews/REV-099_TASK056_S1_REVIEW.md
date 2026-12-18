# REV-099 — TASK-056 S1 시험의 실제 시간 가정 정리 독립 리뷰

| 항목 | 내용 |
|---|---|
| 일자 / 리뷰어 | 2026-12-18 / Antigravity (독립 리뷰 전용 세션 `2a4e063e`) |
| 대상 | [요청서](REV-099_REQUEST.md), 브랜치 `task-056-s0`의 `b45a54f..e12df27`, [TASK-056](../../04_implementation/tasks/TASK-056.md) S0·S1, 시험 코드 9개 파일(`logger/tests.rs`, `adapters/remote/tests.rs`, `tc_013_facade.rs`, `tc_012_performance.rs`, `tc_008_influxdb.rs`, `tc_008_influx_query.rs`, `tc_015_network.rs`, `cli.rs`, `check_host.rs`) |
| 종합 판정 | 최초 **Conditional** (P1 0건, P2 4건, P3 2건). 1차 재확인 **Pass** — 신규·잔여 P1 0건, P2 0건, P3 0건 (§5) |
| 상태 | **Closed**(2026-12-19) — RV-396~401 조치 확인(1차 재확인 Pass, `58efcd1`), 브랜치 CI `50312724736`(`c9129be`) 19/19로 위임 수락 |

## 1. 요약정리

`logger/tests.rs`의 죽은 host 무대기(30 s 기한·10 s 상한), `f40`·`f41`의 `drop_deadline` 3 s, `adapters/remote/tests.rs`의 30 ms→1 s 및 닫힘 감지 10 s, `tc_012_performance.rs` 정상성 상한, `check_host.rs` 기한 정리, 그리고 `next()` 외부 future drop을 되돌린 검수 판단은 모두 타당하며 제품 코드 변경은 없다(P1 0건). 다만 **P2 4건**(① `f9` `progressed(&resumed)`의 `idle.elapsed()` 재평가로 인한 선점 시 거짓 통과 가능성 ② `tc_015_network.rs` 깨우기 시험 `sleep(150 ms) + waited < 700 ms`의 1 s fallback 대비 검출력 틈 ③ `next()` 외부 drop 되돌림 과정에서 짧은 `next()`가 불필요한 `tests/network-heap`·`tc_015_network` 비폴링 구독과 `facade_remote.rs:201` `< 4 s`가 S1에서 누락됨 ④ `tc_008_influxdb`·`tc_008_influx_query`에서 peer 지연만 1.5 s로 늘리고 클라이언트 `50 ms`/`100 ms` 경합 및 `server_action` 1 s/4 s를 그대로 둠)과 **P3 2건**(⑤ `f17`의 `stalest` 삭제 뒤 501 ms 단 1회 완료만으로 통과하는 기아 검출 약화 ⑥ `cli.rs:1060` `request_timeout: 2 s` 잔존)을 지적한다.

| 확인 | 독립 결과 |
|---|---|
| ① `logger/tests.rs` 「기다리지 않음」(30 s·10 s) | `host_panic_fails_fast…`, `set_channel_reports_closing…`, `a_host_that_dies_before_publishing…` 모두 30 s 기한 대비 10 s 이내 반환으로 「기한까지 기다리지 않음」 계약을 보존하면서 느린 러너 여유를 확보했다. 적절. |
| ② `f9` 진행 판정 | `health()` **뒤**와 `health_until` 반환 **뒤**에서 `idle.elapsed()`를 다시 읽어, 샘플 시점과 판정 시점 사이 선점 시 실패 케이스가 거짓 통과할 수 있다(RV-396, `wait_written` 동종). |
| ③ `f17` `stalest <= 1.2 s` 삭제 | 디스크 flush 속도에 의존하는 `1.2 s` 상한 삭제 방향은 원칙에 맞는다(`SyncOverdue` 계산은 `logger/tests.rs:270`, 부하 중 지속 sync 지연은 TASK-053/soak). 다만 `latest_sync > 500 ms`만 남아 501 ms 1회 완료 후 정지해도 통과하므로 연속 진행 보강이 필요하다(RV-397). |
| ④ `f40`·`f41` `drop_deadline` 3 s | `f40`은 `active`만 rev 2를 적용하고 `idle`이 미적용인 상태에서 3 s 후 `Busy` → `idle.refresh()` 후 `Ok(3)` → `drop(idle)` 후 `Ok(4)`를 확인하므로 의미가 온전히 보존된다. `f41`도 정상 경로라 바로 끝난다. 적절. |
| ⑤ 깨우기 시험(`150 ms`·`700 ms`) | `NETWORK_IDLE = 1 s` 대비 `150 + 700 = 850 ms`(여유 150 ms)로 오히려 마진이 줄었고, Round 1은 `start()` 직후 park이 이미 시작돼 wake 제거 돌연변이도 700 ms 미만으로 통과할 수 있다(RV-398). |
| 되돌린 `next()` 외부 drop 판단 & 누락 | `RemoteSubscription::next`의 외부 future drop을 되돌린 검수 판단은 옳다. 그러나 짧은 `next()` 대기를 쓰지 않는 `tests/network-heap`(1,004회, 500 ms)·`tc_015_network` 비폴링 구독(200 ms)·`facade_remote.rs:201`(`< 4 s`)까지 놓쳤다(RV-399). 그 외 `tc_008_influx*`(RV-400), `cli.rs:1060`(RV-401) 누락 확인. |
| `f15` (`tc_013_preset.rs` `< 10 s`) | `plan().batch_records` 결정적 단정이 이미 있고, `< 10 s`는 Linux 전용이며 옛 버그(약 14 s)와 간격이 좁아 S1 유지 판단은 합리적이다(S2 훅 대체는 후속 의견). |
| 시험 시간·새 매달림 위험 | 합계 약 +12~16 s 증가(로컬 실측: `tc_012` 6.04 s, `tc_008_influx_query` 4.51 s, `tc_008_influxdb` 3.01 s, `f40` 포함 4건 3.03 s, `check_host` 3.03 s). 상한은 정상 경로에서 즉시 종료되며 실패 시에도 최대 10~30 s로 유한하다. |

## 2. 파일 변경표

| 구분 | 파일 | 내용 |
|---|---|---|
| 생성 | 이 리뷰 문서 | REV-099 독립 판정 및 검증 근거 |
| 수정 | [project_state.md](../../06_evolution/project_state.md) | 코드리뷰 현황에 REV-099 Open 등록 |
| 검토 | [TASK-056.md](../../04_implementation/tasks/TASK-056.md) | S0 분류표·원칙 및 S1 결과·CI 이력 대조 |
| 검토 | [logger/tests.rs](../../../crates/dot-logger/src/logger/tests.rs), [remote/tests.rs](../../../crates/dot-logger/src/adapters/remote/tests.rs) | 죽은 host 무대기·`overdue`·명령 기한·`request_timeout`·닫힘 대기 상향 |
| 검토 | [tc_013_facade.rs](../../../crates/dot-logger/tests/tc_013_facade.rs), [tc_015_network.rs](../../../crates/dot-logger-client/tests/tc_015_network.rs) | `f9`·`f17`·`f40`·`f41`, 스위치 기한·lingering shutdown·깨우기 시험 |
| 검토 | [tc_012_performance.rs](../../../crates/dot-logger/tests/tc_012_performance.rs), [tc_008_influxdb.rs](../../../crates/dot-logger/tests/tc_008_influxdb.rs), [tc_008_influx_query.rs](../../../crates/dot-logger/tests/tc_008_influx_query.rs) | 정상성·통제 창 상한, peer 지연·ttl 상향 |
| 검토 | [cli.rs](../../../crates/dot-logger-cli/tests/cli.rs), [check_host.rs](../../../crates/dot-logger-cli/tests/check_host.rs) | `--timeout-ms`·폴링 상한 상향 |
| 대조(diff 밖) | [tests/network-heap/src/tests.rs](../../../tests/network-heap/src/tests.rs), [facade_remote.rs](../../../crates/dot-logger-client/tests/facade_remote.rs), [tc_015_golden_tap.rs](../../../crates/dot-logger-client/tests/tc_015_golden_tap.rs), [tc_013_preset.rs](../../../crates/dot-logger/tests/tc_013_preset.rs), [tail/scenario.rs](../../../crates/dot-logger-client/examples/support/tail/scenario.rs) | 되돌린 연결 RPC 기한·누락 시간 가정·`f15` 대조 |

## 3. 클래스(타입) 변경표

이번 S1 커밋(`b45a54f..e12df27`)은 시험 코드와 [TASK-056.md](../../04_implementation/tasks/TASK-056.md)만 변경했으며 제품 `struct`/`enum`/`trait` 변경은 없다.

## 4. 리뷰 포인트

| ID | 중요도 | 위치·계약 | 문제 | 처리 제안 | 처리담당 판정 | 상태 |
|---|---|---|---|---|---|---|
| RV-396 | P2 | [tc_013_facade.rs](../../../crates/dot-logger/tests/tc_013_facade.rs#L401-L412) (동종: [#L1408-L1418](../../../crates/dot-logger/tests/tc_013_facade.rs#L1408-L1418)) | `f9`의 `progressed(&resumed)`가 `health()` 뒤와 `health_until` 반환 뒤 `idle.elapsed()`를 다시 읽어, 선점 시 실패해야 할 옛 스냅샷이 거짓 통과(false positive)할 수 있다 | `at = idle.elapsed()`를 `logger.health()` **직전**에 재어 `(health, at)` 쌍으로 한 번 판정하고 그 결과(`bool`)를 단정한다(`wait_written`도 동일 정리) | 수용 — 조치 확인 (§5) | Resolved |
| RV-397 | P3 | [tc_013_facade.rs](../../../crates/dot-logger/tests/tc_013_facade.rs#L649-L676) | `f17`에서 `stalest <= 1.2 s`를 지우면서 `latest_sync > 500 ms`만 남아, 501 ms에 sync 1회만 완료된 뒤 남은 부하 구간 내내 기아/정지해도 통과한다 | 디스크 속도에 의존하지 않는 진행 단정으로 보강한다(예: `> 500 ms` 첫 완료 이후 `latest_sync`가 그 완료 시각보다 뒤로 한 번 더 전진함을 20 s 상한 안에서 확인) | 수용 — 조치 확인 (§5) | Resolved |
| RV-398 | P2 | [tc_015_network.rs](../../../crates/dot-logger-client/tests/tc_015_network.rs#L454-L473), [logger/remote.rs](../../../crates/dot-logger/src/logger/remote.rs#L353) | 깨우기 시험이 `sleep(150 ms)` 뒤 `waited < 700 ms`를 단정해 1 s `NETWORK_IDLE` 대비 여유가 150 ms뿐이며, Round 1은 `start()` 직후 park이 이미 시작돼 wake가 망가져도 통과할 수 있다 | Round 1 전 동기화 기록 1회 전송으로 park 기준점을 맞추고, `sleep` 시작부터 완료까지의 총 경과가 `NETWORK_IDLE` 미만(예: `< 900 ms`)이도록 검증하거나, 복사 wake의 결정적 검출을 `logger/tests.rs` `network_wakes` 훅으로 이관한다 | 수용 — 조치 확인 (§5) | Resolved |
| RV-399 | P2 | [tests/network-heap/src/tests.rs](../../../tests/network-heap/src/tests.rs#L174), [tc_015_network.rs](../../../crates/dot-logger-client/tests/tc_015_network.rs#L145), [facade_remote.rs](../../../crates/dot-logger-client/tests/facade_remote.rs#L201) | `next()` 외부 drop 되돌림은 옳으나, 짧은 `next()`를 안 쓰는 `tests/network-heap`(1,004회 연결, 500 ms)과 `tc_015_network` 비폴링 구독(200 ms), 그리고 `facade_remote.rs:201` `elapsed < 4 s`(vs `STOP_GRACE` 2 s)가 S1에서 빠졌다 | `tests/network-heap`은 `timeout = 5 s`로 즉시 상향, `tc_015_network`는 폴링 없는 구독용 `5 s` 도우미 분리, `facade_remote.rs:201`은 `shutdown(30 s)`·`< 10 s`로 정리한다 | 수용 — 조치 확인 (§5) | Resolved |
| RV-400 | P2 | [tc_008_influxdb.rs](../../../crates/dot-logger/tests/tc_008_influxdb.rs#L372-L426), [tc_008_influx_query.rs](../../../crates/dot-logger/tests/tc_008_influx_query.rs#L86-L98), [#L320-L358](../../../crates/dot-logger/tests/tc_008_influx_query.rs#L320-L358) | peer 지연만 1.5 s로 늘렸으나 `tc_008_influxdb` `cancellation == true` 케이스도 `request_timeout = 100 ms`라 느린 러너에서 취소 전 타임아웃 경합이 나고, `tc_008_influx_query`도 `ttl = 50 ms`/`request_timeout = 100 ms`와 `server_action` `accept` 4 s·`read_timeout` 1 s가 그대로 남았다 | `cancellation == true`는 넉넉한 `request_timeout`(예: 5 s)으로 분리하고, timeout/ttl 케이스도 첫 요청·부분 응답 수신이 여유 있게 끝나도록 기한(예: 300~500 ms)과 peer 지연(예: 2 s)을 함께 맞추며 `server_action`도 10 s/5 s로 올린다 | 수용 — 조치 확인 (§5) | Resolved |
| RV-401 | P3 | [cli.rs](../../../crates/dot-logger-cli/tests/cli.rs#L1056-L1061) | `cli_tail_acks_only_after_successful_stdout_handoff`에서 `max_age`(10 s)·`--age-ms`(5 s)·`--timeout-ms`(10 s)·폴링(10 s)을 올렸으나 같은 `RemoteLimits`의 `request_timeout: 2 s`만 남았다 | 같은 테스트의 `request_timeout`도 10 s로 맞춘다 | 수용 — 조치 확인 (§5) | Resolved |

### RV-396 — `f9`의 `progressed(&resumed)`가 `idle.elapsed()`를 뒤늦게 재평가해 거짓 통과(false positive)할 수 있다

**[리뷰어]** [tc_013_facade.rs](../../../crates/dot-logger/tests/tc_013_facade.rs#L401-L412)의 `progressed` 클로저는 `logger.health()` 반환 **이후**에 `idle.elapsed()`를 호출하고, `health_until`이 20 s 타임아웃으로 빠져나온 뒤 410줄 `assert!(progressed(&resumed))`에서 옛 고정 스냅샷 `resumed.outputs[0].since_sync`를 **새 `idle.elapsed()`** 와 다시 비교한다. 만약 sync가 `idle + 0.4 s`에 마지막으로 완료되고 영원히 멈춰 실패해야 하는 경우에도, `resumed`를 찍은 시점과 `progressed(&resumed)` 실행 시점 사이에 스레드 선점이 발생하면 `resumed.since_sync`는 고정된 채 `idle.elapsed()`만 커져 `age < idle.elapsed() - 500 ms`가 참으로 뒤집힐 수 있다(같은 파일 `f17` [#L662-L665](../../../crates/dot-logger/tests/tc_013_facade.rs#L662-L665)는 반대로 `at = started.elapsed()`를 `logger.health()` **앞**에서 재어 보수적으로 판정했다). 같은 패턴이 [wait_written](../../../crates/dot-logger/tests/tc_013_facade.rs#L1408-L1418)에도 있다. `at = idle.elapsed()`를 `logger.health()` **직전**에 기록해 `(health, at)` 쌍으로 조건을 평가하고, 루프에서 실제로 조건을 만족했는지(`bool`)를 반환해 단정한다.

**[처리담당]** 수용. 판정을 한 번만 하는 `health_until_since` 도우미를 두고 f9와 `wait_written`에 썼다. 시각(`at`)을 `health()` 직전에 재어 `(health, at)` 쌍으로 판정하고, 루프가 조건을 만족했는지(bool)를 단정한다. 반환된 옛 스냅샷을 나중 시각과 다시 비교하지 않는다.

### RV-397 — `f17`에서 `stalest` 삭제 뒤 501 ms 단 1회 완료만으로 통과해 기아 방지가 약해졌다

**[리뷰어]** [tc_013_facade.rs](../../../crates/dot-logger/tests/tc_013_facade.rs#L649-L676)에서 디스크 flush 시간에 묶인 `stalest <= 1200 ms` 상한을 지운 방향은 TASK-056 원칙에 맞는다(`SyncOverdue` 계산은 `logger/tests.rs:270`에 있고, 부하 중 지속 sync 지연은 TASK-053·soak에서 다룬다). 그러나 기존에는 `stalest <= 1200 ms`가 500 ms~1500 ms 구간 동안 sync가 멈추지 않고 계속 갱신됨을 간접 강제했던 반면, 변경 뒤에는 `latest_sync > 500 ms` 하나만 남아 **501 ms 시점에 sync가 딱 한 번 완료된 뒤 남은 1초간 완전히 기아/정지해도 통과**한다(종료 시 `shutdown(30 s)`의 최종 sync는 부하가 끝난 뒤 실행됨). 디스크 속도에 의존하지 않으면서 연속 부하 중 기아 없음을 지키려면, 첫 진행(`first > 500 ms`)이 관측된 뒤 **`latest_sync > first`(또는 `first` 이후 추가 완료)** 까지 20 s 상한 안에서 한 번 더 전진함을 확인하도록 보강한다.

**[처리담당]** 수용. f17은 `latest_sync > 500 ms`인 첫 완료(first)를 본 뒤, 부하를 이어 가며 20 s 상한 안에서 `latest_sync`가 first보다 한 번 더 앞으로 가야 통과한다. 디스크 속도에는 의존하지 않는다.

### RV-398 — 깨우기 시험의 `sleep(150 ms)` + `waited < 700 ms` 조합에 검출력 틈이 있다

**[리뷰어]** [tc_015_network.rs](../../../crates/dot-logger-client/tests/tc_015_network.rs#L454-L473)은 [logger/remote.rs](../../../crates/dot-logger/src/logger/remote.rs#L353)의 `NETWORK_IDLE = 1 s`를 상대로 `sleep(150 ms)` 뒤 `waited < 700 ms`를 단정한다. 원래(`300 + 500 = 800 ms`, 마진 200 ms)보다 합이 `850 ms`(마진 **150 ms**)로 오히려 줄었을 뿐 아니라, 다음 두 경로에서 wake가 완전히 망가져도(unpark 제거 돌연변이) 통과할 수 있다:
1. **Round 1:** `logger(&temp)`가 `start()` 안에서 `NetworkThread`를 시작하고 스레드는 즉시 빈 링을 보고 `park_timeout(1 s)`에 들어간다. `channel()`·`take_writer()`·`sleep(150 ms)`까지 합쳐 300 ms만 지나도 남은 fallback은 700 ms 미만이다.
2. **Round 2·3:** 느린 러너에서 `sleep(150 ms)`가 150 ms만 늦게 깨어나도(바로 700 ms 상한으로 흡수하려는 그 러너 지연) 남은 fallback이 `1000 - 300 = 700 ms` 이하가 되어 wake 없이 fallback 만료로 통과한다.
Round 1 전에 동기화 기록 1회를 보내 park 기준점을 맞추고, `sleep` 시작 시점부터 `until` 완료까지의 총 경과가 `NETWORK_IDLE`보다 작음(예: `sleep_begun.elapsed() < 900 ms`)을 함께 확인해 sleep 지연이 fallback 여유를 잠식한 경우와 실제 wake를 구분한다. 근본적으로는 이미 존재하는 `logger.shared.network_wakes` 훅([logger/tests.rs:2001](../../../crates/dot-logger/src/logger/tests.rs#L2001))을 사용해 복사 wake 단위 시험을 크레이트 안에 추가해(S2 연계) 결정적 검출력을 확보한다.

**[처리담당]** 수용. Round 1 전에 기록 1회(priming)로 park 기준점을 맞추고, 라운드마다 sleep 시작부터 `until` 완료까지 총 경과 `< 900 ms`(`NETWORK_IDLE` 1 s 미만)를 단정하며 `waited < 700 ms`는 그 안에 둔다. 돌연변이: `logger/remote.rs`의 `n.wake()`를 주석 처리하면 3/3 실패(999 ms·1.0007 s·1.0001 s), 원복 뒤 제품 코드 diff 0. 크레이트 안 `network_wakes` 훅 시험은 S2.

### RV-399 — `next()` 외부 drop 되돌림이 과도해 짧은 `next()`가 불필요한 시험과 `facade_remote.rs:201`이 누락됐다

**[리뷰어]** `RemoteSubscription::next`를 `tokio::time::timeout`으로 감싸 future를 drop하는 방식을 되돌린 검수 판단은 옳다(제품 문서는 내부 local timeout만 보장). 그러나 S0 표 첫 행의 모든 파일이 짧은 `next()` 대기를 쓰는 것이 아니다:
1. [tests/network-heap/src/tests.rs](../../../tests/network-heap/src/tests.rs#L174): `config.timeout = Duration::from_millis(500)`. 이 시험은 1,000회 재연결에서 레코드 1개를 기다리는 루프와 4개 유휴 구독 유지뿐이며 짧은 `TimedOut`에 의존하지 않는다. `next()`를 감쌀 필요 없이 `Duration::from_secs(5)`로 바로 올려 1,004회 핸드셰이크의 500 ms 위험을 없앨 수 있다.
2. [tc_015_network.rs](../../../crates/dot-logger-client/tests/tc_015_network.rs#L145): `Subscriber::connect_full`이 일괄 `200 ms`를 써서 `event()`만 호출하거나 연결만 유지하는 시험(`a_lingering_tap_client…`, `a_marker_subscription…`, `the_legacy_tap_refuses…` 등)까지 200 ms 핸드셰이크 위험을 진다. 짧은 폴링이 필요한 호출만 `200 ms`(또는 `500 ms`)로 분리하고 나머지는 `5 s`로 올린다.
3. [facade_remote.rs](../../../crates/dot-logger-client/tests/facade_remote.rs#L201): `logger.shutdown(Duration::from_secs(10))` 뒤 `begun.elapsed() < Duration::from_secs(4)`가 남아 있다. `STOP_GRACE`가 이미 2 s이므로 느린 러너에서 2 s만 지연돼도 실패한다. `logger/tests.rs`와 같이 `shutdown(Duration::from_secs(30))` + `begun.elapsed() < Duration::from_secs(10)`으로 맞춘다.

**[처리담당]** 수용. `tests/network-heap` timeout 500 ms → 5 s(수신 루프의 TimedOut은 재시도뿐 — S1 보완 1차의 되돌림이 지나쳤다). `tc_015_network.rs`는 `next()` 호출처 6곳(338·401·553·607·681·825) 모두 전체 상한이 있는 재시도 루프라 「아무것도 안 옴」 증거로 쓰는 곳이 없어, 도우미를 나누지 않고 연결 timeout을 5 s로 올렸다(팀장이 호출처를 직접 확인). `facade_remote.rs:201`은 `shutdown(30 s)`·`< 10 s`.

### RV-400 — `tc_008_influxdb`·`tc_008_influx_query`의 클라이언트 짧은 기한 경합과 `server_action` 타임아웃이 남았다

**[리뷰어]** 1) [tc_008_influxdb.rs](../../../crates/dot-logger/tests/tc_008_influxdb.rs#L372-L426)에서 peer의 sleep을 1.5 s로 늘렸으나, `cancellation == true` 케이스도 406줄 `cfg.request_timeout = Duration::from_millis(100)`을 그대로 사용한다. peer가 HTTP 요청을 `read()`한 뒤 `peer_cancel.store(true)`를 세팅하기까지 느린 러너에서 100 ms를 넘으면 클라이언트가 `Stop::Cancelled` 대신 `Stop::Attempts`로 실패한다. `cancellation == true`는 넉넉한 `request_timeout`(예: 5 s)을 쓰고, `cancellation == false`도 TCP connect + 요청 전송이 100 ms 안에 끝나야 하는 빡빡함을 줄이도록 `request_timeout`(예: 300~500 ms)과 peer sleep(예: 2 s)을 함께 넓힌다.
2) [tc_008_influx_query.rs](../../../crates/dot-logger/tests/tc_008_influx_query.rs#L320-L358)도 `mode == 1`(`request_timeout = 100 ms`), `mode == 2`(`ttl = 50 ms`)가 그대로라 느린 러너에서 TCP connect + 부분 응답(`CSV`) 수신이 50 ms를 넘기면 "drop partial results" 경로를 타기 전에 만료되거나 peer 쓰기가 끊길 수 있다(같은 PR의 [tc_008_influxdb.rs:325](../../../crates/dot-logger/tests/tc_008_influxdb.rs#L325)는 50 ms를 500 ms로 올렸다). 또한 형제 파일과 달리 [server_action](../../../crates/dot-logger/tests/tc_008_influx_query.rs#L86-L98)의 `accept` 4 s·`set_read_timeout` 1 s도 그대로 남아 있어 10 s·5 s로 함께 올릴 필요가 있다.

**[처리담당]** 수용. `tc_008_influxdb`: 취소 케이스 `request_timeout` 5 s, 기한 케이스 400 ms + peer 지연 2 s(ttl 케이스는 S1에서 500 ms). `tc_008_influx_query`: mode 1·2 기한·ttl 400 ms + peer 2 s, `server_action` accept 10 s·read_timeout 5 s. 취소·기한·ttl 경로 구분은 peer가 기한보다 훨씬 늦게 답하는 구성으로 유지. 시험 시간 약 +1~1.5 s.

### RV-401 — `cli.rs:1060` `RemoteLimits::request_timeout` 2 s 잔존

**[리뷰어]** [cli.rs](../../../crates/dot-logger-cli/tests/cli.rs#L1056-L1061) `cli_tail_acks_only_after_successful_stdout_handoff`에서 `max_age`(10 s)·`--age-ms`(5 s)·`--timeout-ms`(10 s)·폴링 대기(10 s)를 모두 올렸으나 같은 `RemoteLimits` 안의 `request_timeout: Duration::from_secs(2)`(1060줄)만 2 s로 남아 있다. `10 s`로 통일한다.

**[처리담당]** 수용. `cli.rs:1060` `request_timeout` 2 s → 10 s.

### 후속 의견 (Pass를 막지 않음)

- **클라이언트 연결/구독 timeout과 `next()` local wait 분리(제품 API):** 현재 `RemoteConfig.timeout` 하나가 연결·구독 핸드셰이크와 `RemoteSubscription::next()` 로컬 대기 기한을 겸해, 짧은 `next()` 폴링이 필요한 통합 시험(`facade_remote.rs:516`, `tc_015_golden_tap.rs:124`, `tail/scenario.rs:127`)에서 연결 핸드셰이크 기한을 분리할 수 없다. 추후 제품 API에서 `connect_timeout` 또는 `next_within(timeout, cancel)` 도입을 검토할 만하다.
- **S2 연계 (`network_wakes`·`f15`):** 복사 wake 검출은 이미 있는 `logger.shared.network_wakes` 훅([logger/tests.rs:2001](../../../crates/dot-logger/src/logger/tests.rs#L2001))으로 크레이트 안 단위 시험에 추가하고, `f15_batch_is_capped`([tc_013_preset.rs:341](../../../crates/dot-logger/tests/tc_013_preset.rs#L341))의 Linux `< 10 s` 단정도 S2에서 배치 건수/회수 훅으로 대체하면 플랫폼·부하 의존성을 없앨 수 있다.

**[처리담당] 후속 의견:** ① 연결 timeout과 `next()` local wait 분리(제품 API)는 기능 논의 안건으로 넘긴다. ② `network_wakes` 크레이트 안 시험과 `f15`의 Linux `< 10 s` 대체는 TASK-056 S2에 넣는다. 참고: 보완 중 1 CPU 경합에서 `f32_a_marked_event_window…`(이번에 바꾸지 않음)가 200 s 안에 끝나지 않은 일이 한 번 있었다 — S2에서 원인을 본다.

**[처리담당] 검증(팀장 직접, 23:09 KST):** fmt·Clippy 0, 워크스페이스 `--all-features` 1.96.0·1.85.0 각 1029 Pass·0 실패·5 ignored. 제품 코드 diff 0.

### 독립 실행

- 정적 검사:
  - `cargo +1.96.0 fmt --all --check` → 통과.
  - `git diff --check b45a54f..e12df27` → 0건 통과.
  - `cargo +1.96.0 clippy --workspace --all-targets --all-features --locked -- -D warnings` → 경고 0 통과.
- 대상 시험 실행(Linux Rust 1.96.0, `--locked`):
  - `cargo +1.96.0 test --locked -p dot-logger --all-features --lib logger::tests` → 45/45 Pass (6.01 s).
  - `cargo +1.96.0 test --locked -p dot-logger --all-features --lib adapters::remote::tests::sockets` → 7/7 Pass (1.01 s).
  - `cargo +1.96.0 test --locked -p dot-logger --all-features --test tc_013_facade -- f9_health_is_running f17_continuous_load f40_an_idle f41_the_idle` → 4/4 Pass (3.03 s).
  - `cargo +1.96.0 test --locked -p dot-logger-client --features remote --test tc_015_network` → 13/13 Pass (2.31 s).
  - `cargo +1.96.0 test --locked -p dot-logger --all-features --test tc_008_influx_query` → 9/9 Pass (4.51 s).
  - `cargo +1.96.0 test --locked -p dot-logger --all-features --test tc_008_influxdb` → 10/10 Pass (3.01 s).
  - `cargo +1.96.0 test --locked -p dot-logger --all-features --test tc_012_performance -- a_slow_setup a_load_that_ends_early` → 2/2 Pass (6.04 s).
  - `cargo +1.96.0 test --locked -p dot-logger-cli --test check_host -- remote_deadline` → 1/1 Pass (3.03 s).
  - `cargo +1.96.0 test --locked -p dot-logger-cli --test cli -- cli_tail_acks_only_after_successful_stdout_handoff remote_tail_reports_overflow_gaps_or_disconnects remote_tail_failure_reports_confirmed_acknowledgements` → 3/3 Pass (3.01 s).
- **미실행/미확인:** Rust 1.85.0(MSRV) 개별 재실행, 워크스페이스 전체 1,029건·1 CPU 부하(stress-ng)·Windows·macOS CI·Miri(브랜치 CI 및 조치 후 확인 예정).

## 5. 1차 재확인 (2026-12-18)

대상 `2ecb196..58efcd1`(조치 커밋 `58efcd1`). **Pass — 신규·잔여 P1 0건, P2 0건, P3 0건.** RV-396~401 6건의 해소와 회귀 없음을 확인했다. 브랜치 CI(Windows·macOS 포함) 19/19 확인 및 S2 착수가 남았다.

### 해소 확인

- **RV-396 (Resolved):** [tc_013_facade.rs](../../../crates/dot-logger/tests/tc_013_facade.rs#L373-L389)에 `health_until_since`를 추가해 `at = origin.elapsed()`를 `logger.health()` 직전에 재어 `(health, ok)`를 반환하고, `f9`([#L424-L432](../../../crates/dot-logger/tests/tc_013_facade.rs#L424-L432))와 `wait_written`([#L1438-L1444](../../../crates/dot-logger/tests/tc_013_facade.rs#L1438-L1444)) 모두 옛 스냅샷의 재비교를 제거했다.
- **RV-397 (Resolved):** [tc_013_facade.rs](../../../crates/dot-logger/tests/tc_013_facade.rs#L671-L704) `f17`이 `first > 500 ms` 첫 완료 이후 `latest_sync > first + 25 ms`까지 20 s 상한 안에서 한 번 더 전진해야 통과하도록 보강됐다.
- **RV-398 (Resolved):** [tc_015_network.rs](../../../crates/dot-logger-client/tests/tc_015_network.rs#L464-L486) 깨우기 시험에 Round 1 전 priming 기록 1회 전송으로 park 기준점을 맞추고, 라운드마다 `round_begun.elapsed() < 900 ms`(`NETWORK_IDLE` 1 s 미만)와 `waited < 700 ms`를 함께 단정한다.
- **RV-399 (Resolved):** [tests/network-heap/src/tests.rs](../../../tests/network-heap/src/tests.rs#L176) `timeout = 5 s`, [tc_015_network.rs](../../../crates/dot-logger-client/tests/tc_015_network.rs#L148) `timeout = 5 s`(`next()` 호출처 6곳 모두 재시도 루프임을 직접 대조 확인), [facade_remote.rs](../../../crates/dot-logger-client/tests/facade_remote.rs#L199-L205) `shutdown(30 s)`·`begun.elapsed() < 10 s`로 정리됐다.
- **RV-400 (Resolved):** [tc_008_influxdb.rs](../../../crates/dot-logger/tests/tc_008_influxdb.rs#L399-L412) 취소 케이스 `request_timeout = 5 s`·기한 케이스 `400 ms` + peer `2 s`, [tc_008_influx_query.rs](../../../crates/dot-logger/tests/tc_008_influx_query.rs#L86-L98)·[#L333-L344](../../../crates/dot-logger/tests/tc_008_influx_query.rs#L333-L344) `server_action` `accept` 10 s·`read_timeout` 5 s 및 mode 1·2 `400 ms` + peer `2 s`로 반영됐다.
- **RV-401 (Resolved):** [cli.rs](../../../crates/dot-logger-cli/tests/cli.rs#L1060) `request_timeout: Duration::from_secs(10)` 통일 확인.
- **후속 의견 처리 확인:** 제품 API timeout 분리 안건 및 S2 연계(`network_wakes`·`f15`·`f32` 원인 확인)가 [TASK-056.md](../../04_implementation/tasks/TASK-056.md)에 반영됐다.

### 독립 실행

- 정적 검사: `cargo +1.96.0 fmt --all --check`, `git diff --check 2ecb196..58efcd1`, `cargo +1.96.0 clippy --workspace --all-targets --all-features --locked -- -D warnings` 통과(경고 0).
- 수정된 시험 재실행(Linux Rust 1.96.0, `--locked`):
  - `tc_013_facade` (`f9`·`f17`) → 2/2 Pass (1.53 s).
  - `facade_remote` → 8/8 Pass (4.07 s).
  - `tc_015_network` → 13/13 Pass (2.31 s).
  - `tc_008_influx_query` → 9/9 Pass (6.01 s).
  - `tc_008_influxdb` → 10/10 Pass (4.01 s).
  - `cli` (`cli_tail_acks_only_after_successful_stdout_handoff`) → 1/1 Pass (0.01 s).
  - `dot-logger-network-heap` → 1/1 Pass (2.12 s).
- **미실행/미확인:** Rust 1.85.0(MSRV) 개별 재실행, 워크스페이스 전체 1,029건·1 CPU 부하·Windows·macOS 브랜치 CI·Miri(브랜치 CI에서 확인 예정).
