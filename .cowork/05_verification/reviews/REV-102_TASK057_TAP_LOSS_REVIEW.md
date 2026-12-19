# REV-102 — TASK-057 legacy tap 손실을 세고 드러내기 독립 리뷰

| 항목 | 내용 |
|---|---|
| 일자 / 리뷰어 | 2026-12-19 / Antigravity (독립 리뷰 전용 세션 `cd632386`) |
| 대상 | [요청서](REV-102_REQUEST.md), 브랜치 `task-057`의 `origin/main..task-057`(`df08c82`·`dd2f2d0`·`043d37a`), [TASK-057](../../04_implementation/tasks/TASK-057.md) S1, 제품 코드 6개 파일(`adapters/remote/{hub.rs,ledger.rs}`, `logger/{remote.rs,host.rs,health.rs,mod.rs}`), 시험 3개 파일(`adapters/remote/tests.rs`, `dot-logger-client/tests/{facade_remote.rs,tc_015_network.rs}`), `tests/api-surface/logger.txt`, `CHANGELOG.md`, `interface_contract.md` |
| 종합 판정 | 최초 **Conditional** (P1 0건, P2 3건, P3 1건). 1차 재확인 **Pass** — 신규·잔여 P1 0건, P2 0건, P3 0건 (§5) |
| 상태 | **Closed**(2026-12-19) — RV-407~410 조치 및 추가 시험 안정화 확인(1차 재확인 Pass, `2025a9e`·`7352570`·`168a251`), 브랜치 CI `50452978161`(`666f17a`) 19/19로 위임 수락 |

## 1. 요약정리

RT 경로(`try_log`) 변경 0, host 턴에 ledger 잠금 추가 0, 기존 네트워크 출력(accounting hub) 회계 무변경을 확인했으며, `TapReport`(`#[non_exhaustive]`, `remote` feature)를 `is_success()`/`is_lossless()`에서 제외한 판단과 보장표·CHANGELOG·API 표면(+16줄 추가만) 정합성도 MS-013 §2.4 및 2026-12-19 Human 결정과 일치한다(P1 0건).

다만 **P2 3건**(① `TapTally`의 쓰기·읽기 순서 역전으로 실행 중 `Health::tap`에서 `acked + gap + cut + unacked > offered` 및 `Volume`의 `records`/`bytes` 찢어짐이 발생할 수 있어 공개 rustdoc 계약과 충돌 ② `hub.rs:963`이 `self.shared.closed`만 검사해 이미 스스로 끝난 구독에 대한 hub 종료 후 `offer()`를 `refused()`로 오계수하며, `ended == true` 뒤 `refused()` 변경과 주석이 어긋남 ③ `facade_remote.rs:647` `idle_tap()`이 `config.timeout = 200 ms`를 사용해 `TASK-056 S1`(REV-099 RV-399)에서 제거한 연결 핸드셰이크 시간 가정을 재도입)과 **P3 1건**(④ `TapReport::cut` 문서의 종료 원인 누락 및 부분 전송·필터 불일치·자체 종료 뒤 offer 경계 단위 시험 보강)을 지적한다.

| 확인 | 독립 결과 |
|---|---|
| ① 계수 완전성 (`offered = acked + gap + cut + unacked`) | 정상 큐잉(`Enqueued`), 창 넘침(`Gap` — `OverflowPolicy::Gap`·`Disconnect` 모두 이중 계수 없음), 부분 전송(`t.sent == false` → `Cut`), `ack`(`Acked`/`Unacked`), `end`(`Cut`/`Unacked`), 구독자 없음(0건), `record_bytes = largest`(`InvalidInput` 불가)는 정합하다. 단 이미 스스로 끝난 스트림(`Lease`/`Limit`)에 hub 종료 후 `offer()`가 들어오면 `refused()`로 오계수된다(RV-408). |
| ② 동시성·RT·기존 accounting hub 격리 | `try_log` 변경 0, `host.rs`는 시작 시 `OnceLock::set`과 종료 보고 시 lock-free 읽기만 수행(ledger 잠금 없음), `ledger.rs:471` 분기로 accounting hub 회계 완전 불변. 단 `TapTally`의 비원자 읽기/쓰기 순서 때문에 실행 중 `Health::tap`에서 `gap`/`cut` > `offered` 역전과 `records`/`bytes` tearing이 가능하다(RV-407). |
| ③ `finalized` 보장 | 정상 `Shutdown::Closed`는 `core Closed`(모든 `shutdown_sync` 배치 완료) → IO `finish()`·`cell.store`(`files.published == true`) → `listener_done`(`try_close()`·`ended == true`) 뒤에 보고서를 만들어 `finalized == true` 이후 변경이 없다. 다만 `RemoteHub` 단위의 `TapTally::ended`는 `try_close()` 뒤 `offer()`가 `refused()`로 바꿀 수 있어 주석과 어긋난다(RV-408). |
| ④ 공개 의미 (`TapReport`, `is_success`/`is_lossless`, 문서·표면) | `TapReport` `#[non_exhaustive]` 및 `tests/api-surface/logger.txt` +16줄 추가만. `is_success()`/`is_lossless()` 미포함은 MS-013 §2.4와 일치. `TapReport::cut` 괄호 설명에 `Disconnect`/클라이언트 단절이 빠져 있어 보완이 필요하다(RV-410). |
| ⑤ 시험 결정성·커버리지 | `tap_counts_the_tail_cut_at_shutdown`의 4 MiB(16×256 KiB) vs HTTP/2 64 KiB window 기반 `cut > 0` 유도는 영리하고 결정적이다. 그러나 `idle_tap()`이 `config.timeout = 200 ms`를 써서 연결·구독 핸드셰이크 시간 가정이 되살아났다(RV-409). 부분 전송·필터 불일치·자체 종료 경계 단위 시험 보강 필요(RV-410). |

## 2. 파일 변경표

| 구분 | 파일 | 내용 |
|---|---|---|
| 생성 | 이 리뷰 문서 | REV-102 독립 판정 및 검증 근거 |
| 수정 | [project_state.md](../../06_evolution/project_state.md) | 코드리뷰 현황에 REV-102 Open 등록 |
| 검토 | [hub.rs](../../../crates/dot-logger/src/adapters/remote/hub.rs), [ledger.rs](../../../crates/dot-logger/src/adapters/remote/ledger.rs) | `TapTally`/`TapCounts` 신설, legacy hub `offer`·`step`·`end_all` 계수 연결 |
| 검토 | [health.rs](../../../crates/dot-logger/src/logger/health.rs), [host.rs](../../../crates/dot-logger/src/logger/host.rs), [mod.rs](../../../crates/dot-logger/src/logger/mod.rs), [remote.rs](../../../crates/dot-logger/src/logger/remote.rs) | `TapReport`, `Health::tap`, `FacadeReport::tap`, `Remote::tap_tally`, 보장표·rustdoc 갱신 |
| 검토 | [adapters/remote/tests.rs](../../../crates/dot-logger/src/adapters/remote/tests.rs), [facade_remote.rs](../../../crates/dot-logger-client/tests/facade_remote.rs), [tc_015_network.rs](../../../crates/dot-logger-client/tests/tc_015_network.rs) | legacy/accounting hub 단위 시험 2건, facade tap 통합 시험 4건, 네트워크 출력 `tap.is_none()` 단정 |
| 검토 | [logger.txt](../../../tests/api-surface/logger.txt), [CHANGELOG.md](../../../CHANGELOG.md), [interface_contract.md](../../03_design_artifacts/interface_contract.md), [TASK-057.md](../../04_implementation/tasks/TASK-057.md) | 공개 표면 +16줄, `[Unreleased]` 기록, 계약·Task 문서 |

## 3. 클래스(타입) 변경표

| 타입 | 파일 | 역할 및 변경 내용 |
|---|---|---|
| `TapReport` (pub, `#[non_exhaustive]`, `cfg(feature = "remote")`) | [logger/mod.rs](../../../crates/dot-logger/src/logger/mod.rs#L569-L592) | legacy tap 사본 계수 보고 타입 신설(`offered`, `acked`, `gap`, `cut`, `unacked`, `finalized`) |
| `FacadeReport` (pub) | [logger/mod.rs](../../../crates/dot-logger/src/logger/mod.rs#L427-L428) | `#[cfg(feature = "remote")] pub tap: Option<TapReport>` 필드 추가 |
| `Health` (pub) | [logger/health.rs](../../../crates/dot-logger/src/logger/health.rs#L99-L103) | `#[cfg(feature = "remote")] pub tap: Option<super::TapReport>` 필드 추가 |
| `Shared` (pub(crate)) | [logger/health.rs](../../../crates/dot-logger/src/logger/health.rs#L177-L179) | `tap: OnceLock<Arc<TapTally>>` 필드 및 `tap_report(settled)` 메서드 추가 |
| `Tally`, `TapTally`, `TapCounts` (private / pub(crate)) | [adapters/remote/ledger.rs](../../../crates/dot-logger/src/adapters/remote/ledger.rs#L153-L246) | legacy hub 사본 합계 원자 카운터 및 스냅샷 구조체 신설 |
| `Ledger`, `Shared` (pub(crate)) | [adapters/remote/ledger.rs](../../../crates/dot-logger/src/adapters/remote/ledger.rs#L254-L255), [adapters/remote/hub.rs](../../../crates/dot-logger/src/adapters/remote/hub.rs#L38-L39) | `tally: Arc<TapTally>` 보관 및 `tap_tally()` 노출 |

## 4. 리뷰 포인트

| ID | 중요도 | 위치·계약 | 문제 | 처리 제안 | 처리담당 판정 | 상태 |
|---|---|---|---|---|---|---|
| RV-407 | P2 | [ledger.rs](../../../crates/dot-logger/src/adapters/remote/ledger.rs#L153-L246), [logger/mod.rs](../../../crates/dot-logger/src/logger/mod.rs#L561-L563) | `TapTally`가 `gap`/`cut`을 먼저 올리고 `offered`를 나중에 올리는 반면 `snapshot()`은 `offered`를 먼저 읽고 `gap`/`cut`을 나중에 읽어 실행 중 `Health::tap`에서 `acked + gap + cut + unacked > offered` 역전(rustdoc "difference is..." 계약 위반) 및 `Volume`(`records`/`bytes`) 찢어짐이 발생할 수 있다 | 같은 파일 `Published`처럼 `TapTally`에 seqlock(`AtomicU64` 시퀀스 + 단일 writer가 홀/짝 전환, lock-free reader가 일관 스냅샷 획득)을 적용해 실행 중에도 `offered >= acked + gap + cut + unacked`와 `records`/`bytes` 쌍 정합성을 보장한다 | 수용 — 조치 확인 (§5) | Resolved |
| RV-408 | P2 | [hub.rs](../../../crates/dot-logger/src/adapters/remote/hub.rs#L953-L968), [ledger.rs](../../../crates/dot-logger/src/adapters/remote/ledger.rs#L232-L235) | ① `hub.rs:963`이 `self.shared.closed`만 확인해 이미 스스로 끝난 구독(`EndCause::Lease`·`Limit`)에 hub 종료 후 `offer()`가 들어오면 `refused()`로 오계수된다 ② `try_close()` → `mark_ended()`(`ended == true`) 뒤에도 `offer()`가 `refused()`로 `tally`를 바꿔 `ledger.rs:233` 주석(`"once true, nothing below changes"`)과 어긋난다 | `s` 잠금 안에서 `s.end.is_none_or(|e| e.cause == EndCause::Shutdown)`일 때만 hub 종료 거절(`refused`)로 계수하고, `TapTally::ended` 주석을 실제 불변식(모든 스트림 종료; caller offer 종료 뒤 불변)과 일치시킨다 | 수용 — 조치 확인 (§5) | Resolved |
| RV-409 | P2 | [facade_remote.rs](../../../crates/dot-logger-client/tests/facade_remote.rs#L646-L648) | `idle_tap()`이 `config.timeout = Duration::from_millis(200)`을 설정해 `TASK-056 S1`(REV-099 RV-399)에서 제거한 200 ms 연결·구독 핸드셰이크 시간 가정을 재도입했다 | 두 시험 모두 짧은 `next()` 대기에 의존하지 않으므로 `config.timeout = Duration::from_secs(5)`로 올린다 | 수용 — 조치 확인 (§5) | Resolved |
| RV-410 | P3 | [logger/mod.rs](../../../crates/dot-logger/src/logger/mod.rs#L580-L583), [interface_contract.md](../../03_design_artifacts/interface_contract.md#L1502), [adapters/remote/tests.rs](../../../crates/dot-logger/src/adapters/remote/tests.rs#L231) | `TapReport::cut` 문서 괄호에 `(at shutdown, or when its lease lapsed)`만 적어 `Disconnect` 넘침·클라이언트 단절·`discard_generations` 시 `cut` 처리가 빠진 것처럼 읽히며, 부분 전송 `cut`·필터 불일치·자체 종료 뒤 offer 미계수 단위 시험이 없다 | 문서에 disconnect/클라이언트 단절을 함께 명시하고, `adapters/remote/tests.rs`에 부분 전송 `cut`·필터 불일치·자체 종료(lease/Disconnect) 뒤 `offer` 미계수(RV-408 회귀 방지 포함) 단위 시험을 추가한다 | 수용 — 조치 확인 (§5) | Resolved |

### RV-407 — `TapTally` 비원자 스냅샷으로 인한 실행 중 `Health::tap` 불변식 역전 및 `Volume` 찢어짐

**[리뷰어]** [ledger.rs](../../../crates/dot-logger/src/adapters/remote/ledger.rs#L212-L246)에서 `Step::Gap`과 `refused()`는 `gap`/`cut`을 먼저 올리고 `offered`를 나중에 올리는 반면, `snapshot()`은 `offered`를 먼저 읽고 `acked`·`gap`·`cut`·`unacked`를 순서대로 읽는다. 따라서 실행 중 `Health::tap` 독자가 `gap.add()`(또는 `cut.add()`)와 `offered.add()` 사이에 끼어들면 옛 `offered`와 새 `gap`/`cut`을 함께 읽어 **`acked + gap + cut + unacked > offered`**인 스냅샷을 반환할 수 있다. 이는 [logger/mod.rs:561-563](../../../crates/dot-logger/src/logger/mod.rs#L561-L563) 공개 rustdoc의 `"While the logger runs the difference is the copies still queued or awaiting their acknowledgement."`와 충돌한다(호출자가 차이를 계산하면 underflow 발생 가능). 또한 `Tally::add()`/`get()`([ledger.rs:161-175](../../../crates/dot-logger/src/adapters/remote/ledger.rs#L161-L175))도 `records`와 `bytes`를 같은 순서로 쓰고 읽어 실행 중 `records == 1, bytes == 0` 찢어짐이 생길 수 있다.

이미 같은 파일의 `Published`가 단일 writer(ledger mutex 보유자) + lock-free reader용 seqlock 패턴을 사용하고 있다. `TapTally`에도 `seq: AtomicU64` seqlock(쓰기 전 홀수 `Release` + `fence(Release)` → 필드 갱신 → 쓰기 후 짝수 `Release`, 읽기는 짝수 `Acquire` 확인 후 재시도·실패 시 직전 일관 스냅샷 fallback 또는 bounded retry)을 적용하면 잠금·할당을 늘리지 않고도 실행 중 `Health::tap`의 `offered >= acked + gap + cut + unacked`와 `records`/`bytes` 쌍 정합성을 항상 보장할 수 있다.

**[처리담당]** 수용(`2025a9e`). `TapTally`를 `Published`와 같은 seqlock으로 — 쓰는 쪽(ledger 잠금 보유자 하나)이 seq 홀수 → release 경계 → 값 → seq 짝수, 읽는 쪽은 잠금 없이 최대 64회 재시도, 실패하면 `Health`는 직전 일관 값(`tap_last`, `network_last`와 같은 방식). 복사본의 `offered`와 결과를 한 번의 쓰기로 바꿔 모든 스냅샷이 `offered >= acked + gap + cut + unacked`, 기록 수·바이트 짝 일치. 시험: 쓰기 스레드 400k×8회와 동시에 읽는 스레드가 짝·불변식·`offered` 단조를 단정 — seq 확인을 빼는 돌연변이에서 3/3 실패.

### RV-408 — 자체 종료된 구독에 대한 hub 종료 후 `offer()` 오계수 및 `ended` 주석 불일치

**[리뷰어]** 1) [hub.rs](../../../crates/dot-logger/src/adapters/remote/hub.rs#L953-L968)에서 `enqueue()`는 `s.closed || self.shared.closed`이면 `Ok(Offered::Closed)`를 돌려주고, 963줄은 `Ok(Offered::Closed) if self.shared.closed.load(Ordering::Acquire)`일 때 `ledger.refused(payload.len())`를 호출한다. 만약 구독이 실행 중 임대 만료(`EndCause::Lease`)나 `Disconnect` 넘침(`EndCause::Limit`)으로 **이미 스스로 끝났고** 아직 핸들이 drop되지 않은 상태에서 hub가 닫힌 뒤 `offer()`가 들어오면, `self.shared.closed`가 참이라 스스로 끝난 구독의 복사본을 `offered`/`cut`에 잘못 계수한다(955줄 주석 `"A stream that ended on its own (lease, its own limit) is not"`과 불일치). `drop(s)` 전에 `let hub_ended = s.end.is_none_or(|e| e.cause == EndCause::Shutdown);`을 읽어 함께 검사하면 자체 종료 구독은 hub 종료 후에도 오계수되지 않는다.
2) [ledger.rs:232-235](../../../crates/dot-logger/src/adapters/remote/ledger.rs#L232-L235) 주석은 `"The ended flag first: once true, nothing below changes."`라고 적었으나, `try_close()` → `mark_ended()`(`ended == true`) 이후에도 `hub.offer()`가 `refused()`를 통해 `offered`·`cut`을 갱신한다([adapters/remote/tests.rs:285-290](../../../crates/dot-logger/src/adapters/remote/tests.rs#L285-L290)에서도 이를 직접 검증함). `Logger`에서는 `files.published && c.ended`로 불변이 되지만 `TapTally::ended` 자체의 주석은 실제 계약("every stream ended; counts stay fixed once callers stop offering")과 맞게 정정한다.

**[처리담당]** 수용(`2025a9e`). `offer()`가 `s` 잠금 안에서 `s.end`의 원인을 읽어, 스스로 끝나지 않은(Lease·Limit가 아닌) 스트림만 hub 닫힘 거절을 `cut`으로 센다. `ended` 주석을 실제 불변식(모든 스트림이 hub 닫힘으로 끝남, 이후 거절된 offer는 여전히 cut — 최종성은 IO 스레드 게시 뒤)으로 고침. 돌연변이: 거절 판정을 항상 참으로 → 스스로 끝난 스트림 시험 실패(offered 5, 기대 3).

### RV-409 — `facade_remote.rs:647` `idle_tap()`의 200 ms 연결·구독 타임아웃 재도입

**[리뷰어]** [facade_remote.rs](../../../crates/dot-logger-client/tests/facade_remote.rs#L646-L648) `idle_tap()`이 `config.timeout = Duration::from_millis(200)`을 설정한다. 이를 쓰는 `tap_counts_window_overflow_as_gap`과 `tap_counts_the_tail_cut_at_shutdown`은 `read_to_end`가 `TimedOut`을 재시도할 뿐 짧은 `next()` 타임아웃에 의존하지 않는다. 그럼에도 200 ms를 두어 느린 Windows/macOS CI 러너에서 `RemoteClient::connect`/`subscribe` 핸드셰이크가 실패할 수 있으며, 이는 바로 직전 `TASK-056 S1`(REV-099 RV-399)에서 제거한 패턴을 되살린 것이다. `Duration::from_secs(5)`로 상향한다(종료 후 읽는 경로라 시험 시간 증가 없음).

**[처리담당]** 수용(`2025a9e`). `idle_tap()` client timeout 5 s.

### RV-410 — `TapReport::cut` 종료 원인 설명 및 경계 단위 시험 보강

**[리뷰어]** [logger/mod.rs:580-583](../../../crates/dot-logger/src/logger/mod.rs#L580-L583)과 [interface_contract.md:1502](../../03_design_artifacts/interface_contract.md#L1502)에서 `TapReport::cut`의 괄호 설명이 `(at shutdown, or when its lease lapsed)` / `(종료·리스 만료)`로만 되어 있어, `OverflowPolicy::Disconnect` 넘침·클라이언트 단절(`Subscription::drop`)·`discard_generations`에서 `Subscription::end`/`expire`가 대기 복사본을 `cut`으로 세는 실제 동작과 표현이 약간 좁다. `(at shutdown, disconnect, or lease expiry)` 등으로 맞춘다. 아울러 [adapters/remote/tests.rs](../../../crates/dot-logger/src/adapters/remote/tests.rs#L231)에 부분 전송(`sent == false`, `offset > 0`) 시 `cut` 계수, 필터 불일치 시 미계수, 자체 종료(lease/`Disconnect`) 이후 `offer` 미계수(hub 종료 전·후 포함, RV-408 회귀 방지) 단위 시험을 보강한다.

**[처리담당]** 수용(`2025a9e`). `TapReport::cut` rustdoc·interface_contract에 종료·Disconnect 넘침 종료·client 끊김·임대 만료·discard를 적음. 단위 시험 추가: 부분 전송 뒤 종료 → cut, filter 불일치 → 미계수, Lease·Disconnect로 스스로 끝난 스트림에 hub 닫힘 전·후 offer → 미계수. 새 단위 시험 25회·facade `tap_` 20회 0 실패. 추가로 검증 중 찾은 기존 시험 흔들림(표시 구독에서 OFF 직후 ON → 느린 러너에서 `MarkerOverflow`, 1 CPU + stress 1.85에서 2/15)을 OFF 표시를 받은 뒤 ON 하도록 고침(`7352570`), v0.1.1 client 행의 스위치 기한 1 s → 5 s — 고친 뒤 같은 조건 0/15.

### 후속 의견 (Pass를 막지 않음)

- **poisoned `SubState` 경로:** [hub.rs:1192](../../../crates/dot-logger/src/adapters/remote/hub.rs#L1192) `end_all()`에서 구독 `state` 뮤텍스가 poisoned된 극단 경로는 accounting hub가 `ledger.seal()` 슬롯으로 미정산 복사본을 회수(RV-293)하는 반면, 슬롯이 없는 legacy hub는 `TapTally`에서 해당 잔여를 회수하지 못한다. 실전 발생 가능성은 매우 낮으나 참고로 남긴다.
- **교차 플랫폼 `cut > 0` 실측:** `tap_counts_the_tail_cut_at_shutdown`은 HTTP/2 기본 64 KiB 흐름 제어 창에 의해 4 MiB(16×256 KiB)가 막히므로 이론상 플랫폼 무관하게 결정적이나, Windows/macOS에서의 실측은 브랜치 CI에서 최종 확인한다.

### 독립 실행 및 검증 경계

- **정적·빌드 확인(실행함, Linux Rust 1.96.0 `--locked`):**
  - `cargo +1.96.0 fmt --all --check` → 통과.
  - `git diff --check origin/main..task-057` → 0건 통과.
  - `cargo +1.96.0 clippy --workspace --all-targets --all-features --locked -- -D warnings` → 경고 0 통과.
  - `cargo +1.96.0 clippy --locked -p dot-logger --no-default-features --all-targets -- -D warnings` → 경고 0 통과.
- **대상 시험 실행(실행함, Linux Rust 1.96.0 `--locked`):**
  - `cargo +1.96.0 test --locked -p dot-logger --all-features --lib adapters::remote::` → 65/65 Pass (2.28 s).
  - `cargo +1.96.0 test --locked -p dot-logger-client --all-features --test facade_remote -- tap` → 5/5 Pass (3.96 s).
  - `cargo +1.96.0 test --locked -p dot-logger-client --all-features --test tc_015_network -- a_subscriber_receives_the_network_routes_and_every_stage_conserves` → 1/1 Pass (2.03 s).
- **미실행 검증:**
  - Rust 1.85.0(MSRV) 빌드·시험, 워크스페이스 전체 1039건 회귀, `cargo doc -D warnings`, feature 조합 28종, Windows·macOS 브랜치 CI, 돌연변이 재실행.

## 5. 1차 재확인 (2026-12-19, `e574864..168a251`)

- **판정:** **Pass** — 신규·잔여 P1 0건, P2 0건, P3 0건.
- **검토 대상:** 조치 커밋 `2025a9e`, 추가 시험 안정화 커밋 `7352570`, 처리담당 답 커밋 `168a251`.

| ID / 항목 | 조치 확인 | 판정 |
|---|---|---|
| RV-407 | [ledger.rs](../../../crates/dot-logger/src/adapters/remote/ledger.rs#L175-L275)·[health.rs](../../../crates/dot-logger/src/logger/health.rs#L181-L183)·[#L470-L478](../../../crates/dot-logger/src/logger/health.rs#L470-L478) `TapTally` seqlock(`seq` 홀수 `Relaxed` + `fence(Release)` → 10개 원자 값 갱신 → 짝수 `Release`; 독자 `Acquire`·`fence(Acquire)` 64회 재시도, 실패 시 `tap_last` 직전 일관 스냅샷 유지) 확인. `ended` 선행 `Acquire`로 `end_all()` 선행 쓰기 가시성 보장, 동시성 시험(`tap_tally_snapshots_are_consistent_while_a_writer_counts`) 추가 확인. | Resolved |
| RV-408 | [hub.rs](../../../crates/dot-logger/src/adapters/remote/hub.rs#L958-L971) `s` 잠금 안에서 `hub_refused = s.end.is_none_or(\|end\| matches!(end.cause, EndCause::Shutdown))` 검사로 `Lease`/`Limit` 자체 종료 스트림의 hub 종료 후 오계수 제거, `TapTally::ended` 주석 정정 확인. | Resolved |
| RV-409 | [facade_remote.rs](../../../crates/dot-logger-client/tests/facade_remote.rs#L651) `idle_tap()`의 `config.timeout`을 `Duration::from_secs(5)`로 상향 확인. | Resolved |
| RV-410 | [logger/mod.rs](../../../crates/dot-logger/src/logger/mod.rs#L580-L585)·[interface_contract.md](../../03_design_artifacts/interface_contract.md#L1502) `TapReport::cut` 종료 원인 설명 보강 확인. [adapters/remote/tests.rs](../../../crates/dot-logger/src/adapters/remote/tests.rs#L304-L420) 부분 전송 `cut`, 필터 불일치 미계수, `Disconnect`·`Lease` 자체 종료 뒤 hub 닫힘 전·후 offer 미계수 단위 시험 3건 추가 확인. | Resolved |
| 추가 커밋 `7352570` | [tc_015_network.rs](../../../crates/dot-logger-client/tests/tc_015_network.rs#L884-L893) OFF 표시(`Epoch(1, false, off)`) 수신 뒤 ON 스위치로 느린 러너 `MarkerOverflow` 레이스 제거, [tc_015_wire_compat.rs](../../../crates/dot-logger-client/tests/tc_015_wire_compat.rs#L282-L287) 스위치 기한 1 s → 5 s 상향 확인. 계약 의미 보존 및 부작용 없음. | 확인(Pass) |

- **1차 재확인 독립 실행(Linux Rust 1.96.0, `--locked`):**
  - `cargo +1.96.0 fmt --all --check`, `git diff --check e574864..HEAD`, `cargo +1.96.0 clippy --workspace --all-targets --all-features --locked -- -D warnings`, `cargo +1.96.0 clippy --locked -p dot-logger --no-default-features --all-targets -- -D warnings` → 경고 0 통과.
  - `cargo +1.96.0 test --locked -p dot-logger --all-features --lib adapters::remote::` → 69/69 Pass (2.28 s, 신규 4건 포함).
  - `cargo +1.96.0 test --locked -p dot-logger-client --all-features --test facade_remote -- tap` → 5/5 Pass (3.96 s).
  - `tc_015_network -- a_marker_subscription_sees_switches_in_place_and_ends_with_end` 1/1 Pass (0.01 s), `tc_015_wire_compat -- a_v0_1_1_client_on_a_switch_output_reads_only_v0_1_1_frames` 1/1 Pass (0.01 s).
- **미실행 검증:** Rust 1.85.0(MSRV), 워크스페이스 전체 1043건 회귀, feature 조합 28종, Windows·macOS 브랜치 CI, 돌연변이 재실행.
