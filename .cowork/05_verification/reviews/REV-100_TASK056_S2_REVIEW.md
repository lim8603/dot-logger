# REV-100 — TASK-056 S2 시험이 시점을 정한다(크레이트 안 훅·순서·서버 상태) 독립 리뷰

| 항목 | 내용 |
|---|---|
| 일자 / 리뷰어 | 2026-12-19 / Antigravity (독립 리뷰 전용 세션 `cd632386`) |
| 대상 | [요청서](REV-100_REQUEST.md), 브랜치 `task-056-s2`의 `8efb491..c24d8b3`(코드 기준 `8efb491..dbf35c7`), [TASK-056](../../04_implementation/tasks/TASK-056.md) S2 결과, 시험 코드 및 `cfg(test)` 훅 10개 파일(`logger/{health.rs,remote.rs,switch.rs,switch_tests.rs,tests.rs}`, `adapters/remote/{ledger_tests.rs,marker_wire_tests.rs}`, `tests/tc_013_preset.rs`, `dot-logger-client/tests/{transport.rs,tc_015_network.rs}`) |
| 종합 판정 | 최초 **Conditional** (P1 0건, P2 3건, P3 1건). 1차 재확인 **Pass** — 신규·잔여 P1 0건, P2 0건, P3 0건 (§5) |
| 상태 | **Closed**(2026-12-19) — RV-402~405 조치 확인(1차 재확인 Pass, `50b8b96`·`b7d5f31`), 브랜치 CI `50411867502`(`f21b4fd`) 19/19로 위임 수락 |

## 1. 요약정리

`health.rs`·`remote.rs`·`switch.rs`의 모든 변경은 `#[cfg(test)]`/`#[cfg(not(test))]`로 완전히 격리되어 제품 빌드 경로 변화가 0이며, `network_no_fallback`·`hold_wake` 모두 종료 시 `unpark()` 또는 `HOOK_WAIT`(10 s) 상한이 있어 시험 실패나 종료 시 매달리지 않는다(P1 0건). `FAR = 30 s` + `wait_paused` + `expire_callers`/`lapse` 기반 switch 시험, `jumps <= 51` 계수, `sequential_calls` `* 4 + 50 ms` 여유, `ledger_tests` 주입 시각 `next_at`, `f15`의 `BATCH_WAIT = 5 s` 증폭, 그리고 「닫은 직후 서버 구독 수 단정」 전수(`subscriptions_settle` 4곳 + `tc_015_network.rs` 1곳)도 원칙에 맞게 잘 정리됐다.

다만 **P2 3건**(① `marker_wire_tests.rs:757` `while next.kind == KIND_HEARTBEAT`의 상한 없는 무한 루프 가능성 ② `transport.rs:480-525` 프록시 보류 도달 확인 전 `release.notify_one()` 호출로 인한 느린 러너 거짓 통과 가능성 ③ `switch.rs:983` `hold_wake`에 `tag(w) == COMMITTED` 조건이 없어 `a_late_ok_is_counted`가 `PENDING`에서 걸릴 수 있는 경로/주석 불일치)과 **P3 1건**(④ `logger/tests.rs:2080` 깨우기 시험이 라운드마다 network thread의 실제 park 진입을 기다리지 않아 남는 미세한 선점 틈)을 지적한다.

| 확인 | 독립 결과 |
|---|---|
| ① 제품 경로 변화 0 & 훅 매달림 방지 | `health.rs`·`remote.rs`·`switch.rs` 모두 `cfg(test)` 격리 확인. `network_no_fallback`(3600 s)은 `request_stop`·`cancel`·`finish`(`Drop`)가 모두 `handle.unpark()`를 호출해 종료/panic 시 즉시 깨어난다. `hold_wake`는 `HOOK_WAIT`(10 s) 상한을 가진다. 적절. |
| ② switch 시험(`ahead`·`lapse`·`wait_paused` + `FAR`) | `a_committed_command…`, `host_stalls_right_after…`, `committed_returned_then…`, `io_panic_sets_only…`, `a_host_stopped_after_its_deadline_check…` 모두 `GRACE` 하한과 경합 판정이 보존됐다. 단 `a_late_ok_is_counted`의 `hold_wake`는 `PENDING`에서도 걸려 주석과 어긋난다(RV-404). |
| ③ `late_wakeups…` (`jumps <= 51`) & `sequential_calls…` (`* 4 + 50 ms`) | `jumps <= (deadline + GRACE) / JUMP = 51`과 `ahead == JUMP * jumps`·`late == 1`·`!max_late.is_zero()`로 누적 부재를 러너 속도와 무관하게 검증한다. `sequential_calls`도 호출당 ~0.3 ms 이상 누적을 잡으면서 러너 노이즈를 흡수한다. 적절. |
| ④ client `transport.rs` (211·284·426·1065·1262) | 211(`ttl = 2 s`), 284(`1 s` vs `100 ms`/`10 s`), 1065(순서 `woke_at < before_second + ttl`), 1262(`subscriptions_settle`) 모두 의미가 보존됐다. 단 426(`next_timeout_during_partial_tcp_frame…`)은 프록시 보류 도달을 확인하지 않아 거짓 통과 틈이 있다(RV-403). |
| ⑤ `f15` (`BATCH_WAIT = 5 s` 증폭) & `marker_wire_tests` heartbeat | `f15`는 16칸·160건에서 옛 버그(≥ 45 s) vs 정상(0.03 s)·상한 20 s로 간격을 벌려 타이머 해상도 의존을 제거했다(Windows·macOS 실측은 브랜치 CI 대기). `marker_wire_tests` 하한(`> age_ms`)은 적절하나 청크 앞 heartbeat 소비 루프에 상한이 없다(RV-402). |
| ⑥ 깨우기 증명 & `tc_015_network.rs` `< 10 s` | 크레이트 안 `a_copied_record_wakes_the_network_thread_without_its_fallback_wait`가 3600 s 대기로 깨우기를 증명하므로 `tc_015_network.rs`의 `< 10 s` 생존 상한 전환은 타당하다. 단 라운드 전 park 진입 확인을 보강하면 결정성이 100%가 된다(RV-405). |
| ⑦ 누락 확인 | S0 표 (나) 행 모두 처리됨. `hub.subscriptions` / `.subscribers` 전수 대조 결과 닫은 직후 재구독 계수 단정은 `transport.rs` 4곳·`tc_015_network.rs` 1곳 모두 정리됨. `examples/support/tail/scenario.rs:156`은 예제 코드로 범위 밖 유지가 타당하다. |
| ⑧ 시험 시간·새 실패 가능성 | 로컬 실측: `logger::` 6.07 s, `adapters::remote::` 2.26 s, `tc_013_preset` 0.03 s, `tc_015_network` 2.31 s, `transport` 3.31 s. 정상 경로 시간 증가는 수용 범위이나, `marker_wire_tests` 회귀 시 무한 루프 위험이 있다(RV-402). |

## 2. 파일 변경표

| 구분 | 파일 | 내용 |
|---|---|---|
| 생성 | 이 리뷰 문서 | REV-100 독립 판정 및 검증 근거 |
| 수정 | [project_state.md](../../06_evolution/project_state.md) | 코드리뷰 현황에 REV-100 Open 등록 |
| 검토 | [TASK-056.md](../../04_implementation/tasks/TASK-056.md) | S2 결과 및 단계 상태 갱신 |
| 검토 | [health.rs](../../../crates/dot-logger/src/logger/health.rs), [remote.rs](../../../crates/dot-logger/src/logger/remote.rs), [switch.rs](../../../crates/dot-logger/src/logger/switch.rs) | `cfg(test)` 전용 훅(`network_no_fallback`, `hold_wake`, `held_wakes`) 추가 및 `oversleep` 제거 |
| 검토 | [switch_tests.rs](../../../crates/dot-logger/src/logger/switch_tests.rs), [logger/tests.rs](../../../crates/dot-logger/src/logger/tests.rs) | `FAR = 30 s`·`expire_callers`·`lapse`·`hold_wake` 적용, `jumps <= 51`, `* 4 + 50 ms`, 크레이트 안 깨우기 시험 추가 |
| 검토 | [ledger_tests.rs](../../../crates/dot-logger/src/adapters/remote/ledger_tests.rs), [marker_wire_tests.rs](../../../crates/dot-logger/src/adapters/remote/marker_wire_tests.rs) | `next_at` 주입 시각 임대 시험, heartbeat 하한 및 청크 앞 heartbeat 허용 |
| 검토 | [tc_013_preset.rs](../../../crates/dot-logger/tests/tc_013_preset.rs) | `f15` `plan()` 분리 및 `BATCH_WAIT = 5 s` 증폭 런타임 시험(플랫폼 조건 제거) |
| 검토 | [transport.rs](../../../crates/dot-logger-client/tests/transport.rs), [tc_015_network.rs](../../../crates/dot-logger-client/tests/tc_015_network.rs) | `Notify` 프록시·순서 판정·`subscriptions_settle`, 깨우기 생존 상한 `< 10 s`·구독 수 대기 |

## 3. 클래스(타입) 변경표

제품 빌드(비시험) `struct`·`enum`·`trait` 변경은 없다. 시험 전용(`#[cfg(test)]`) 필드 변경만 다음과 같다:

| 타입 | 파일 | 변경 내용 |
|---|---|---|
| `Shared` | [health.rs](../../../crates/dot-logger/src/logger/health.rs#L214-L215) | `#[cfg(all(test, feature = "remote"))]` 필드 `network_no_fallback: Arc<AtomicBool>` 추가 |
| `DrainHooks<'a>` | [remote.rs](../../../crates/dot-logger/src/logger/remote.rs#L698-L699) | `#[cfg(test)]` 필드 `no_fallback: &'a AtomicBool` 추가 |
| `Hooks` | [switch.rs](../../../crates/dot-logger/src/logger/switch.rs#L378-L384) | `#[cfg(test)]` 필드 `oversleep` 제거, `hold_wake: AtomicBool`·`held_wakes: AtomicU64` 추가 |

## 4. 리뷰 포인트

| ID | 중요도 | 위치·계약 | 문제 | 처리 제안 | 처리담당 판정 | 상태 |
|---|---|---|---|---|---|---|
| RV-402 | P2 | [marker_wire_tests.rs](../../../crates/dot-logger/src/adapters/remote/marker_wire_tests.rs#L757-L761) | `while next.kind == KIND_HEARTBEAT` 루프에 종료 상한이 없어, 서버가 `item(1)` 청크를 보내지 못하고 heartbeat(100 ms 주기)만 계속 보내는 회귀 시 `frame()`의 10 s 타임아웃이 매번 초기화되어 테스트가 무한히 매달린다 | 전체 대기 상한(예: 10 s deadline) 또는 허용 heartbeat 개수 상한(예: 최대 20회)을 두고, 상한 안에 `KIND_CHUNK`가 오지 않으면 명시적 메시지로 실패시킨다 | 수용 — 조치 확인 (§5) | Resolved |
| RV-403 | P2 | [transport.rs](../../../crates/dot-logger-client/tests/transport.rs#L480-L525) | `next_timeout_during_partial_tcp_frame_retains_decoder_and_record`가 프록시의 1바이트 전송·보류 도달을 확인하지 않고 `stream.next` 뒤 바로 `release.notify_one()`을 호출해, 느린 러너에서 첫 바이트 도착 전에 `TimedOut`이 나면 partial frame 경로를 타지 않고 거짓 통과(false positive)할 수 있다 | 프록시가 `down_write.write_all(&bytes[..1])`를 끝내고 보류에 들어갔음을 알리는 신호(`oneshot` 등)를 추가해, `stream.next` 타임아웃 전에 보류 도달을 기다리거나 `release.notify_one()` 직전에 보류가 실제 발생했음을 단정한다 | 수용 — 조치 확인 (§5) | Resolved |
| RV-404 | P2 | [switch.rs](../../../crates/dot-logger/src/logger/switch.rs#L983-L990), [switch_tests.rs](../../../crates/dot-logger/src/logger/switch_tests.rs#L1256-L1292) | `hold_wake` 훅에 `tag(w) == COMMITTED` 조건이 없어(`skew` 훅 994줄과 불일치), `a_late_ok_is_counted`에서 호출자가 `PENDING`을 읽고 `hold_wake`에 걸려 `COMMITTED`/grace 경로를 한 번도 거치지 않은 채 주석과 다르게 통과할 수 있다 | `switch.rs:983` 조건을 `if self.hooks.hold_wake.load(Ordering::Acquire) && tag(w) == COMMITTED`로 제한해 호출자가 `COMMITTED`를 본 뒤에만 보류되도록 일치시킨다 | 수용 — 조치 확인 (§5) | Resolved |
| RV-405 | P3 | [logger/tests.rs](../../../crates/dot-logger/src/logger/tests.rs#L2080-L2106), [remote.rs](../../../crates/dot-logger/src/logger/remote.rs#L788-L799) | `a_copied_record_wakes_the_network_thread_without_its_fallback_wait`가 `taken(h) == round` 직후 바로 다음 기록을 넣어, network thread가 아직 `park_timeout(3600s)`에 들어가기 전에 루프에서 집는 미세한 선점 틈이 남는다 | `Shared`에 `#[cfg(all(test, feature = "remote"))] network_parks: AtomicU64`를 두고 `park_timeout` 직전에 증가시켜, 각 라운드의 `log(round)` 전에 직전 park 진입(`parks > before_parks`)을 기다린 뒤 기록을 넣는다 | 수용 — 조치 확인 (§5) | Resolved |

### RV-402 — `marker_wire_tests.rs:757` 청크 대기 `while` 루프의 무한 매달림 가능성

**[리뷰어]** [marker_wire_tests.rs](../../../crates/dot-logger/src/adapters/remote/marker_wire_tests.rs#L757-L761)에서 늦은 테스트 스레드가 청크 앞에 heartbeat를 한 번 더 받을 수 있게 `while next.kind == KIND_HEARTBEAT { next = frame(&mut marked).await; }`로 바꾼 의도는 타당하다. 그러나 `frame()`은 호출마다 개별 10 s 타임아웃을 걸므로, 만약 서버 회귀로 `served.item(1)`의 `KIND_CHUNK`가 전달되지 않고 heartbeat(약 100 ms 주기)만 계속 도착하면 `frame()`이 매번 성공해 이 루프가 **끝나지 않는 무한 루프**가 된다. 전체 대기 시간 상한(예: `let wait_begun = Instant::now();` 10 s) 또는 허용 heartbeat 횟수 상한을 두고 초과 시 실패하도록 막는다.

**[처리담당]** 수용. 청크를 기다리는 heartbeat 소비 루프에 전체 상한 10 s를 두고, 넘으면 「only heartbeats, no chunk」로 실패한다(`frame()` 호출마다의 10 s와 별개).

### RV-403 — `transport.rs:480-525` partial TCP frame 중 타임아웃 시험의 거짓 통과(false positive) 경로

**[리뷰어]** [transport.rs](../../../crates/dot-logger-client/tests/transport.rs#L480-L525)에서 프록시의 고정 250 ms sleep을 `tokio::sync::Notify`로 바꾼 방향은 좋다. 다만 테스트는 `hub.offer(...)` 직후 `stream.next(&cancel).await`(1 s)가 `TimedOut`을 반환하면 곧바로 `release.notify_one()`을 호출한다. 느린 러너에서 `hub.offer` → 서버 송신 → 프록시 1바이트 전송이 1 s 안에 도달하지 못하면:
1. `stream.next(&cancel)`는 **프레임 1바이트도 받지 못한 상태**에서 `TimedOut`으로 반환해 첫 단정을 통과한다.
2. 바로 다음 줄 `release.notify_one()`이 `Notify` permit 1개를 미리 저장한다.
3. 뒤늦게 프록시에 프레임이 도착해 `pause_copy.swap(false)`가 참이 되더라도 `release_copy.notified().await`가 저장된 permit을 즉시 소비하고 멈추지 않아 전체 프레임이 한 번에 전달되고 두 번째 `stream.next`도 성공한다.

결과적으로 이 시험의 핵심 계약("partial TCP frame 수신 도중 `next` 타임아웃 시 디코더와 레코드를 보존")을 전혀 밟지 않고 거짓 통과한다. 프록시가 `down_write.write_all(&bytes[..1]).await`를 마치고 보류에 진입했음을 알리는 `oneshot::channel()`(또는 `AtomicBool`)을 두고, `paused_rx.await` 이후에 `stream.next(&cancel)`의 `TimedOut`을 기다리거나 `release.notify_one()` 직전에 보류가 실제 발생했음을 단정해 partial frame 중 타임아웃임을 보장한다.

**[처리담당]** 수용. 프록시가 첫 바이트를 보내고 나머지를 붙잡은 순간 `oneshot`(`held`)으로 알리고, 시험은 그 신호(상한 30 s)를 받은 뒤에 `stream.next`의 `TimedOut`을 본다 — 타임아웃은 언제나 프레임 도중이다. 미리 쌓인 `Notify` permit으로 보류가 건너뛰어지는 경로도 없어진다(`notify_one`은 보류 확인 뒤).

### RV-404 — `switch.rs:983` `hold_wake` 훅이 `PENDING` 상태에서도 발동해 `a_late_ok_is_counted`의 경로·주석과 어긋난다

**[리뷰어]** [switch.rs](../../../crates/dot-logger/src/logger/switch.rs#L983-L990)에 추가된 `hold_wake` 훅은 직하 994줄의 `skew` 훅(`if skew > 0 && tag(w) == COMMITTED`)과 달리 `tag(w)` 검사가 없다. [switch_tests.rs](../../../crates/dot-logger/src/logger/switch_tests.rs#L1256-L1292) `a_late_ok_is_counted`는 호출자 스레드를 띄우기 전에 `hold_wake = true`를 세팅하고, host의 `wait_paused()`(AfterCommit) 뒤 `held_wakes > 0`을 확인하며 주석에 `"The caller read the cell (committed) and is held"`라고 적었다. 그러나 호출자가 host의 commit 전에 첫 recheck(`tag(w) == PENDING`)를 돌면 그 자리에서 `hold_wake`에 걸려 `held_wakes`를 1로 올리므로, 호출자는 `COMMITTED`와 grace 대기 경로를 한 번도 거치지 않은 채 `PENDING`에서 바로 `APPLIED`로 건너뛴다. `switch.rs:983` 조건에 `&& tag(w) == COMMITTED`를 추가해 `skew` 훅과 일관되게 맞추고, 주석과 실제 실행 경로를 일치시킨다.

**[처리담당]** 수용. `switch.rs`의 `hold_wake` 조건에 `tag(w) == COMMITTED`를 더해 `skew` 훅과 맞췄고, 훅 문서도 「committed를 본 호출자만」으로 고쳤다. `a_late_ok_is_counted`의 주석(「committed를 읽고 붙잡힘」)이 이제 실행 경로와 같다. CPU 1개(`taskset -c 3`) 5회 통과.

### RV-405 — `logger/tests.rs:2080` 깨우기 시험의 라운드 전 park 진입 확인 보강

**[리뷰어]** [logger/tests.rs](../../../crates/dot-logger/src/logger/tests.rs#L2080-L2106) `a_copied_record_wakes_the_network_thread_without_its_fallback_wait`는 `taken(h) == 1` 직후 바로 `log(1)`을 호출한다. `taken`은 `end_item()`에서 증가하므로 network thread가 다음 루프에서 `Ok(None)`을 보고 `park_timeout(3600s)`에 들어가기 전에 `log(1)`이 링에 들어오면 park 없이 바로 집힐 수 있다(3라운드 반복 및 `wakes() > before` 확인이 있어 실전 검출 실패 확률은 매우 낮으나, `network_wakes`는 `host.rs:743`에서 `network.wake()`와 별도 카운터로 올라간다). `Shared`에 `#[cfg(all(test, feature = "remote"))] network_parks: AtomicU64`를 두고 `remote.rs:790` `park_timeout` 직전에 증가시킨 뒤, 각 라운드 `log(round)` 전에 `parks > before_parks`를 확인하면 「반드시 3600 s park에 들어간 스레드를 host의 `unpark()`로 깨웠다」는 증명이 100% 결정적이 된다.

**[처리담당]** 수용. 제안한 park 계수 대신 `cfg(test)` 플래그 `network_parked`를 뒀다 — 빈 링을 본 뒤 park 직전에 세우고 park에서 돌아오면 내린다. 계수는 시험이 읽기 전에 이미 park했으면 값이 더 오르지 않아 매달리므로 「지금 park 중(또는 들어가는 중)」 상태가 맞다. 각 라운드는 플래그를 본 뒤 기록한다. 돌연변이: host의 `network.wake()` 제거 → `tests.rs:1641`(「no wake」)에서 실패, 되돌림.

### 후속 의견 (Pass를 막지 않음)

- **`transport.rs` 내부 잔여 2 s 대기 상한:** [transport.rs](../../../crates/dot-logger-client/tests/transport.rs#L582) `command(inbox)`와 ACK 상태 대기(`177·961·1004·1425`)가 `Duration::from_secs(2)`로 남아 있다. 현재 CI 실패 이력은 없으나 같은 파일의 `subscriptions_settle`이 30 s를 쓰는 만큼, 추후 여유가 있을 때 10~30 s로 통일하면 느린 러너 내성이 더 올라간다.
- **`f32` 경합 지연 및 공용 `budget()`:** `f32`는 시간 가정이 아니라 CPU 기아로 확인됐으므로 S2 범위 제외 판단이 적절하다. 공용 `budget()` writer 칸 확대 여부는 별도 안건으로 다룬다.

### 독립 실행 및 검증 경계

- **정적·빌드 확인(실행함):**
  - `cargo +1.96.0 fmt --all --check` → 통과.
  - `git diff --check 8efb491..HEAD` → 0건 통과.
  - `cargo +1.96.0 clippy --workspace --all-targets --all-features --locked -- -D warnings` → 경고 0 통과.
- **대상 시험 실행(실행함, Linux Rust 1.96.0 `--locked`):**
  - `cargo +1.96.0 test --locked -p dot-logger --all-features --lib logger::` → 100/100 Pass (6.07 s).
  - `cargo +1.96.0 test --locked -p dot-logger --all-features --lib adapters::remote::` → 63/63 Pass (2.26 s).
  - `cargo +1.96.0 test --locked -p dot-logger --all-features --test tc_013_preset` → 11/11 Pass (0.03 s).
  - `cargo +1.96.0 test --locked -p dot-logger-client --all-features --test tc_015_network` → 14/14 Pass (2.31 s).
  - `cargo +1.96.0 test --locked -p dot-logger-client --all-features --test transport` → 17/17 Pass (3.31 s).
- **미실행 검증:**
  - Rust 1.85.0(MSRV) 빌드·시험, 전체 워크스페이스 회귀(1031건), Windows·macOS 브랜치 CI(특히 `f15` 플랫폼 제거 뒤 Windows·macOS 실측), `stress-ng` 경합 반복 실행, 돌연변이 재실행은 이 리뷰에서 직접 돌리지 않았다.

## 5. 1차 재확인 (2026-12-19, `d2a8c2e..b7d5f31`)

- **판정:** **Pass** — 신규·잔여 P1 0건, P2 0건, P3 0건.
- **검토 대상:** 조치 커밋 `50b8b96`, 처리담당 답 커밋 `b7d5f31`. 제품 경로 변화 0(`health.rs`·`remote.rs`·`switch.rs` 추가 코드는 모두 `#[cfg(test)]`/`#[cfg(all(test, feature = "remote"))]`).

| ID | 조치 확인 | 판정 |
|---|---|---|
| RV-402 | [marker_wire_tests.rs](../../../crates/dot-logger/src/adapters/remote/marker_wire_tests.rs#L759-L765) heartbeat 소비 루프에 전체 상한 `10 s`(`"only heartbeats, no chunk"`) 추가 확인. 무한 매달림 해소. | Resolved |
| RV-403 | [transport.rs](../../../crates/dot-logger-client/tests/transport.rs#L465-L530) 프록시 첫 바이트 전송 직후 `held_tx.send(())`, 테스트가 `timeout(30 s, held_rx)` 확인 뒤 `stream.next` `TimedOut` 및 `release.notify_one()` 수행 확인. 거짓 통과 경로 해소. | Resolved |
| RV-404 | [switch.rs](../../../crates/dot-logger/src/logger/switch.rs#L986) `hold_wake` 조건에 `&& tag(w) == COMMITTED` 추가 및 문서 일치 확인. `skew` 훅(994줄)과 일관됨. | Resolved |
| RV-405 | [health.rs](../../../crates/dot-logger/src/logger/health.rs#L219-L220)·[remote.rs](../../../crates/dot-logger/src/logger/remote.rs#L805-L809)·[logger/tests.rs](../../../crates/dot-logger/src/logger/tests.rs#L2101-L2110) `network_parked: Arc<AtomicBool>`(`SeqCst`)로 빈 링 확인 뒤 `park_timeout` 직전 `true`·반환 직후 `false` 설정, 각 라운드 전 `while !parked()` 대기 확인. 단조 계수 대비 선행 park 매달림을 피하는 대안 판단 타당하며, `std::thread::park` permit 보존으로 데드락 없음. | Resolved |

- **1차 재확인 독립 실행(Linux Rust 1.96.0, `--locked`):**
  - `cargo +1.96.0 fmt --all --check`, `git diff --check d2a8c2e..b7d5f31`, `cargo +1.96.0 clippy --workspace --all-targets --all-features --locked -- -D warnings` → 경고 0 통과.
  - 수정된 대상 시험 4건 개별 실행: `a_copied_record_wakes_the_network_thread_without_its_fallback_wait` (0.01 s), `a_late_ok_is_counted` (0.01 s), `an_idle_marker_stream_gets_heartbeats_and_outlives_its_age` (0.41 s), `next_timeout_during_partial_tcp_frame_retains_decoder_and_record` (1.05 s) → 4/4 Pass.
- **미실행 검증:** Rust 1.85.0(MSRV) 빌드·시험, 전체 워크스페이스 1031건 회귀, Windows·macOS 브랜치 CI, 돌연변이 재실행.
