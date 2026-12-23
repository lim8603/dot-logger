# REV-114 — TASK-060 S2 수신 창 정체(ACK) 수정 독립 리뷰

| 항목 | 내용 |
|---|---|
| 일자 / 리뷰어 | 2026-12-22 / Antigravity (독립 리뷰 전용 세션 `0a3f4ad9`, `orca_session_id:0a3f4ad9-4eb0-451b-aa1b-a028a8f92eaa`) |
| 대상 | [요청서](REV-114_REQUEST.md), 브랜치 `feature/task-060-s2-client-ack`, 기준 `git diff develop..feature/task-060-s2-client-ack` (`d4067224..f0a19461`, 코드 커밋 `2e2c4161`·`5e87ead2`·`c2983bef`), 클라이언트 [transport.rs](../../../crates/dot-logger-client/src/transport.rs)·[transport_marker_tests.rs](../../../crates/dot-logger-client/src/transport_marker_tests.rs), 서버 [mod.rs](../../../crates/dot-logger/src/adapters/remote/mod.rs)·[server.rs](../../../crates/dot-logger/src/adapters/remote/server.rs)·[ledger_tests.rs](../../../crates/dot-logger/src/adapters/remote/ledger_tests.rs)·[logger/remote.rs](../../../crates/dot-logger/src/logger/remote.rs), 문서·원자료 [CHANGELOG.md](../../../CHANGELOG.md)·[TASK-060.md](../../04_implementation/tasks/TASK-060.md)·[EV-179](../verification_evidence.md#ev-179)·[project_state.md](../../06_evolution/project_state.md)·[perf_runs/task060-s2-2026-12-22/](../perf_runs/task060-s2-2026-12-22/) |
| 종합 판정 | 최초 **Conditional** (P1 0건, P2 0건, P3 4건). 1차 재확인 **Pass** — 신규·잔여 P1 0건, P2 0건, P3 0건 (§6) |
| 상태 | **Closed** (2026-12-22) — RV-450~453·후속 의견 1 조치 확인(1차 재확인 Pass, `99ae1556`·`36d9c0fb`), 브랜치 CI `51337718653` 19/19로 위임 수락 |

## 1. 요약정리

세 제품 수정(`2e2c4161` client ACK 회수, `5e87ead2` 서버 `event_interval(1)`·vectored write, `c2983bef` 구독 스트림 8프레임 양보)의 동시성·취소 안전성·메모리 예약·프로토콜 순서 정합성은 모두 건전하며 **P1·P2 결함은 0건**이다.

- **client `next`의 `select!` (`2e2c4161`):** 세 갈래(`stream.message()`, `in_flight.front_mut()`, `sleep_until(deadline)`)가 단일 `biased;` `select!`로 통합됐다. `&mut JoinHandle`은 취소 안전(drop 시 결과 유지·중단 없음)하며, 프레임과 RPC 완료가 동시에 준비돼 `message`가 먼저 선택돼도 직후 `self.reap()?`(프레임 경로) 또는 `self.unsettled()`(EOF/오류 경로)가 끝난 RPC를 프레임·End·EOF보다 먼저 관측해 REV-071 RV-177과 REV-096 RV-384·385·386·387 우선순위를 그대로 유지한다. `profiling`의 `ack_profile::reaped(id)`도 `pop_front()` 직전 1회만 호출돼 쌍이 맞는다.
- **`serving_runtime`의 `event_interval(1)` (`5e87ead2`):** Tokio `current_thread`의 `event_interval`은 실행 큐가 비지 않고 계속 돌 때만 추가 비블로킹 IO 폴링을 수행하므로 유휴·저부하 추가 비용이 0이며, 송신 중 관리 RPC·조회·`remote()` tap의 도착 반응성도 함께 개선된다. 단 고급 사용자가 직접 만든 런타임에 `RemoteServer::serve`를 올릴 때는 적용되지 않으므로 공개 문서 안내 보강이 필요하다(**RV-450**).
- **vectored write와 메모리 예약 (`5e87ead2`):** `LimitedIo`가 `poll_write_vectored`와 `is_write_vectored`를 내부 `TcpStream`에 위임한다(`tokio 1.51.6` `TcpStream::is_write_vectored()`는 플랫폼 공통 `true`, TLS 경로의 `tokio_rustls::TlsStream`도 위임 지원). `h2 0.4`의 `FramedWrite`를 직접 확인한 결과, `CHAIN_THRESHOLD`가 1024 → 256으로 내려가도 `Encoder::buf` 기본 용량(16 KiB)은 불변이고 체인 보관(`encoder.next`)은 한 번에 최대 1조각(`≤ M + 5`)뿐이어서 REV-095 RV-378의 `send_share(M) = 5M + 20` 상한을 넘지 않는다(`the_encoder_path_stays_within_each_subscriptions_send_share` Pass).
- **스트림 양보 (`c2983bef`):** `SubscriptionStream::poll_next`가 `BURST_FRAMES(8)` 도달 시 `burst = 0`, `cx.waker().wake_by_ref()`, `Poll::Pending`을 반환하고, 평소 `poll_frame`이 `Pending`을 돌려줄 때도 `burst = 0`으로 초기화하므로 깨우기 누락이 없다. `tonic 0.13.1` `EncodedBytes` 소스를 직접 확인한 결과 `SubscribeEncoder`의 `yield_threshold == 0` 덕분에 매 프레임마다 `buf`가 비워져 양보 시 즉시 `Poll::Pending`이 전파된다. `Heartbeat`는 유휴(`Pending` 뒤) 경로라 지연되지 않고 `End`·`Gap`·`Marker`의 순서는 깨지지 않는다.
- **시험 4개:** 3개(`a_finished_ack_rpc_is_observed_while_queued_acks_wait`·`an_accepted_connection_writes_several_buffers_at_once`·`a_stream_with_a_backlog_yields_every_few_frames`)는 결정적이며 수정 제거 시 실패한다. `a_busy_serving_thread_still_reads_what_arrived`도 기본 `event_interval(61)`을 턴 수로 잡으나, `poll_fn`에 최대 턴 탈출 상한이 없어 읽기 태스크 이상 시 무한 대기할 수 있다(**RV-451**).
- **원자료·판정 정직성:** `runs.jsonl` 75건과 위생(개인정보·호스트명·`/dev/shm` 잔여 0건)을 전수 대조했다. `client-yield-unproven.patch` 미채택 근거(`j73` 4,408 → 4,911 악화, `n2` 233 → 759 악화, `ei+y16`은 대조 2/3 vs 3/3으로 미판정)는 원자료와 정확히 맞는다. 다만 `TASK-060.md`에 수치 오기(`4,463` → `4,433`)·표본 생략(`w=256` 5회 중 3회만 집계, `42,000건/s` `i42b` 첫 1초 68건 미표기)·낡은 `REV-113` 표기가 있고(**RV-452**), `CHANGELOG.md`의 스레드·CPU 주체 표기를 정밀화할 필요가 있다(**RV-453**).

| 확인 항목(요청서 §1) | 독립 결과 |
|---|---|
| §1.1 client `next` `select!` | 취소 안전성(`&mut JoinHandle`·`Streaming::message`), `biased;` 우선순위(RV-177·RV-384~387), `AckGone` 동일 기한, `ack_profile::reaped` 모두 이상 없음. `transport::` 32/32 Pass. |
| §1.2 `serving_runtime` `event_interval(1)` | 유휴 비용 0, 관리 요청·조회·`remote()` tap 반응성 개선. 단 공개 `RemoteServer` 문서에 단일 스레드 커스텀 런타임 안내 누락(**RV-450**). |
| §1.3 vectored write·메모리 예약 | `LimitedIo` 위임 정확, `h2` `CHAIN_THRESHOLD` 1024 → 256 변경이 `send_share(5M + 20)`을 넘지 않음을 `h2` 소스 및 시험으로 확인. |
| §1.4 스트림 양보 | 깨우기 누락 없음, `SubscribeEncoder`(`yield_threshold = 0`)와 정합, `Heartbeat`·`End`·`Gap`·`Marker` 순서 보존. `finished` 선검사는 후속 의견 1. |
| §1.5 새 시험 4개 | 4개 모두 결함을 실제 검출. 단 `a_busy_serving_thread_still_reads_what_arrived`의 `poll_fn` 상한 부재 보완 필요(**RV-451**). |
| §1.6 판정의 정직성·원자료 | `client-yield-unproven.patch` 서술과 위생 일치. `TASK-060.md` 수치 오기·표본 누락·낡은 `REV-113`(**RV-452**) 및 `CHANGELOG.md` 스레드·CPU 주체 표기(**RV-453**) 보완 필요. |

## 2. 파일 변경표

| 구분 | 파일 | 내용 |
|---|---|---|
| 생성 | 이 리뷰 문서 | REV-114 독립 판정 및 검증 근거 |
| 수정 | [project_state.md](../../06_evolution/project_state.md) | 미처리 리뷰 및 코드리뷰 현황에 REV-114 Open 등록(세션 `0a3f4ad9`) |
| 검토 | [crates/dot-logger-client/src/transport.rs](../../../crates/dot-logger-client/src/transport.rs), [transport_marker_tests.rs](../../../crates/dot-logger-client/src/transport_marker_tests.rs) | `next_inner` 3갈래 `biased;` `select!` 통합(`2e2c4161`), 멈춘 시계 단위 시험 추가 |
| 검토 | [crates/dot-logger/src/adapters/remote/mod.rs](../../../crates/dot-logger/src/adapters/remote/mod.rs), [server.rs](../../../crates/dot-logger/src/adapters/remote/server.rs), [ledger_tests.rs](../../../crates/dot-logger/src/adapters/remote/ledger_tests.rs), [logger/remote.rs](../../../crates/dot-logger/src/logger/remote.rs) | `serving_runtime`(`event_interval(1)`), `LimitedIo` vectored write(`5e87ead2`), `SubscriptionStream` `BURST_FRAMES = 8` 양보(`c2983bef`), 신규 단위 시험 3개 |
| 검토 | [CHANGELOG.md](../../../CHANGELOG.md), [TASK-060.md](../../04_implementation/tasks/TASK-060.md), [verification_evidence.md](../verification_evidence.md), [perf_runs/task060-s2-2026-12-22/](../perf_runs/task060-s2-2026-12-22/) | 공개 변경점, S2 분석·효과 표, EV-179 CI 줄, 원자료 `runs.jsonl` 75건·보조 스크립트·미채택 패치 대조 |

## 3. 클래스(타입) 변경표

| 크레이트·파일 | 타입·함수 | 변경 내용 |
|---|---|---|
| `dot-logger-client` (`transport.rs`) | `RemoteSubscription::next_inner` | 3갈래(`stream.message()`, `in_flight.front_mut()`, `sleep_until(deadline)`) 단일 `biased;` `select!` 통합 |
| `dot-logger` (`adapters/remote/server.rs`, `mod.rs`) | `pub(crate) fn serving_runtime` (신규) | `current_thread` + `enable_all()` + `event_interval(1)` 생성 헬퍼(`logger/remote.rs` 및 시험 공용) |
| `dot-logger` (`adapters/remote/server.rs`) | `impl AsyncWrite for LimitedIo` | `poll_write_vectored`·`is_write_vectored`를 내부 `TcpStream`에 위임 |
| `dot-logger` (`adapters/remote/server.rs`) | `pub(super) struct SubscriptionStream` | `BURST_FRAMES = 8`, `burst: usize`, `new()`, `poll_frame()` 분리 및 8프레임마다 `wake_by_ref()` + `Poll::Pending` 양보 |

## 4. 리뷰 포인트

| ID | 중요도 | 위치·계약 | 문제 | 처리 제안 | 처리담당 판정 | 상태 |
|---|---|---|---|---|---|---|
| RV-450 | P3 | [crates/dot-logger/src/adapters/remote/server.rs:34-36](../../../crates/dot-logger/src/adapters/remote/server.rs#L34-L36), [#L153-L156](../../../crates/dot-logger/src/adapters/remote/server.rs#L153-L156) | 공개 `RemoteServer`는 호출자가 Tokio 런타임을 직접 공급하는 API인데, 기본 `Logger`에 적용한 `event_interval(1)`이 커스텀 단일 스레드 런타임에는 적용되지 않는다는 안내가 문서 주석에 없음(요청서 §1.2) | `RemoteServer` 또는 `RemoteServer::serve` 문서 주석에 단일 스레드 Tokio 런타임 사용 시 송신 중 ACK 읽기가 밀리지 않도록 `event_interval(1)` 설정을 권장하는 안내를 덧붙인다 | 수용 — 조치 확인 (§6) | Resolved |
| RV-451 | P3 | [crates/dot-logger/src/adapters/remote/server.rs:809-844](../../../crates/dot-logger/src/adapters/remote/server.rs#L809-L844) | `a_busy_serving_thread_still_reads_what_arrived`의 `busy` 태스크 `poll_fn`에 최대 턴 탈출 상한이 없어, 읽기 태스크가 오류·EOF로 조기 종료하면 `assert!(turns < 10)`에 도달하지 못하고 CI 타임아웃까지 무한 대기함 | `poll_fn` 종료 조건에 상한(예: `turns >= 100`)을 추가해 실패 시에도 즉시 `assert!(turns < 10)`으로 종료하게 한다 | 수용 — 조치 확인 (§6) | Resolved |
| RV-452 | P3 | [.cowork/04_implementation/tasks/TASK-060.md:10](../../04_implementation/tasks/TASK-060.md#L10), [#L119-L120](../../04_implementation/tasks/TASK-060.md#L119-L120) | ① `:120` `창 128건 ... 2,940~4,463건`의 상한 오기(`runs.jsonl` 4회 최댓값은 `m73-s2c` **4,433건**, `4,463`은 원자료에 없음), ② `:120` `창 256건 ... 3회 중 2회 0, 1회 233건`이 같은 조건의 앞선 2회(`i73w256a` 이후 304건·`i73w256b` 0)를 빼고 `n1~n3`만 집계(전체 5회 중 3회 0, 2회 304·233건), ③ `:119` `4 KiB 42,000건/s 62 → 54(4회 중 2회는 0)`에 `i42b`의 첫 1초 68건과 `h42-s2c`의 10 s 54건 분포가 생략돼 `c2983bef`로 첫 1초 Gap이 완전 소멸된 것처럼 읽힐 수 있음, ④ `:10` `다음 액션`에 `REV-113`이 낡게 남아 있음 | `4,463` → `4,433` 정정, `w=256` 5회 전체(또는 `n1~n3` 범위) 명시, `42,000건/s` 4회 전체(`54[10 s] · 0 · 68[첫 1초] · 0`)를 적어 8프레임 양보가 콜드 스타트 자체를 없애지 않음을 밝히고, `다음 액션`을 `REV-114`로 갱신한다 | 수용 — 조치 확인 (§6, `k73-s2c` 원자료 추가) | Resolved |
| RV-453 | P3 | [CHANGELOG.md:335-343](../../../CHANGELOG.md#L335-L343) | ① 첫 하위 불릿이 `The default Logger's network thread`로 적었으나 `event_interval(1)`이 적용된 스레드는 복사 링 스레드(`dot-logger-network`)가 아니라 원격 서빙 스레드(`dot-logger-remote`)임, ② 세 번째 하위 불릿의 `takes about a quarter less CPU`도 프로세스 전체가 아니라 서빙 스레드 기준(`v42-s2` 9.44~9.61 s → `v42-t-vec` 7.14 s ≈ -25%, `s2c` 최종 7.62~7.85 s ≈ -19%)임 | `network thread` → `remote serving thread`(또는 `serving thread`), `less CPU` → `less serving-thread CPU`로 대상을 정확히 맞춘다 | 수용 — 조치 확인 (§6) | Resolved |

### RV-450 — 공개 `RemoteServer` 문서에 단일 스레드 커스텀 런타임 `event_interval(1)` 안내 누락

**[리뷰어]** `serving_runtime()`([server.rs:212](../../../crates/dot-logger/src/adapters/remote/server.rs#L212))은 `pub(crate)`이므로 기본 `Logger` 파사드에만 적용된다. 공개 `RemoteServer`([server.rs:34-36](../../../crates/dot-logger/src/adapters/remote/server.rs#L34-L36), [#L153-L156](../../../crates/dot-logger/src/adapters/remote/server.rs#L153-L156))를 직접 쓰는 호출자가 `tokio::runtime::Builder::new_current_thread()` 기본값(`event_interval = 61`)으로 `serve`를 실행하면 동일한 ~3 ms ACK 읽기 지연이 그대로 재현된다. `RemoteServer` 또는 `RemoteServer::serve` 문서 주석에 단일 스레드 런타임에서 `event_interval(1)` 설정을 권장하는 안내를 추가한다.

**[처리담당]** 수용(`99ae1556`). `RemoteServer::serve` 문서에 단일 스레드 runtime은 `event_interval(1)`로 만들라는 안내와 이유를 적었다. 후속 의견 1(`finished` 선검사)도 함께 반영했다.

### RV-451 — `a_busy_serving_thread_still_reads_what_arrived`의 `poll_fn` 상한 부재

**[리뷰어]** [server.rs:831-840](../../../crates/dot-logger/src/adapters/remote/server.rs#L831-L840):
```rust
let busy = tokio::spawn(poll_fn(move |cx| {
    if read.load(Ordering::Relaxed) > round {
        return Poll::Ready(turns);
    }
    turns += 1;
    std::thread::sleep(Duration::from_millis(1));
    cx.waker().wake_by_ref();
    Poll::Pending
}));
```
읽기 태스크(`served.read_u8()`)가 예기치 않게 종료하거나 루프백 읽기가 막히면 `poll_fn`이 `Poll::Ready`를 반환하지 못해 시험 전체가 CI 타임아웃까지 멈춘다. `if read.load(Ordering::Relaxed) > round || turns >= 100`처럼 상한 탈출을 두면 기본 `event_interval(61)` 회귀(61턴)와 실제 고장(100턴) 모두 `assert!(turns < 10)`으로 즉시 실패한다. (참고: 매 턴 `sleep(1 ms)`를 끼우므로 주석 `Counts turns of the busy task, not time.`도 1 ms 대기를 통한 루프백 전달 가정이 있음을 함께 의식해 두는 편이 정확하다.)

**[처리담당]** 수용(`99ae1556`). 100턴 상한을 넣었다. `event_interval`을 빼면 여전히 `read after 61 turns`로 실패한다.

### RV-452 — `TASK-060.md` 원자료(`runs.jsonl`) 대조 오기·표본 생략 및 낡은 헤더

**[리뷰어]** [runs.jsonl](../perf_runs/task060-s2-2026-12-22/runs.jsonl) 75건을 `queues.samples` 기준으로 전수 대조한 결과 아래 네 곳의 보완이 필요하다:
1. [TASK-060.md:120](../../04_implementation/tasks/TASK-060.md#L120): `2,940~4,463건` → `runs.jsonl`의 `73,500건/s · w=128 · s2c` 4회(`h73-s2c` 3,865 · `j73-s2c` 4,408 · `m73-s2c` 4,433 · `m73r2-s2c` 2,940) 최댓값은 **`4,433건`**이다(`4,463`은 원자료 Gap 수치에 없음).
2. [TASK-060.md:120](../../04_implementation/tasks/TASK-060.md#L120): `창 256건이면 첫 1초 212~451건을 빼면 3회 중 2회 0, 1회 233건` → `runs.jsonl`에는 대조 묶음 `n1~n3` 3회 외에 동일 조건(`73,500건/s · w=256 · s2c`)인 `i73w256a`(첫 1초 254 / 이후 **304건**)·`i73w256b`(324 / 0) 2회가 더 있어 전체 기준은 **5회 중 3회 정상 구간 0, 2회 발생(304·233건)**이다.
3. [TASK-060.md:119](../../04_implementation/tasks/TASK-060.md#L119): `4 KiB 42,000건/s 62 → 54(4회 중 2회는 0)` → `c2983bef` 4회(`h42-s2c` 54[10 s] · `i42a` 0 · `i42b` **68[첫 1초]** · `i42c` 0) 중 `i42b`의 첫 1초 68건과 `h42-s2c`의 10 s 54건이 가려져 8프레임 양보로 첫 1초 Gap이 완전 해소된 것처럼 오독될 수 있다. 4회 분포를 그대로 적어 8프레임 양보가 서버 비양보 증폭을 끊더라도 호스트 콜드 스타트 자체가 남아 1/4회 첫 1초 Gap이 재발할 수 있음을 정직하게 남긴다.
4. [TASK-060.md:10](../../04_implementation/tasks/TASK-060.md#L10): `다음 액션`의 `S2 조사 마무리 ... → 전체 회귀·REV-113`을 `REV-114` 기준으로 갱신한다(`REV-113`은 `feature/task-060-seal-test-race`에 사용됨).

**[처리담당]** 수용. `4,463`은 오기가 아니라 원자료에 넣지 않은 실행 `k73-s2c`의 값이어서, 숫자를 바꾸지 않고 원자료에 그 실행을 추가하고 「5회 2,940~4,463건」으로 적었다. 창 256건은 5회 전체, 42,000건/s는 4회 분포를 그대로 적고 시작 직후 Gap이 완전히 없어지지 않음을 밝혔다. 다음 액션도 고쳤다.

### RV-453 — `CHANGELOG.md`의 스레드·CPU 절감 주체 표기 정밀화

**[리뷰어]** [CHANGELOG.md:335-343](../../../CHANGELOG.md#L335-L343)에서:
- `The default Logger's network thread`는 복사 링 소비 스레드(`dot-logger-network`)와 혼동될 수 있으며, `event_interval(1)`이 적용된 실제 스레드는 원격 gRPC 서빙 스레드(`dot-logger-remote`)다.
- `takes about a quarter less CPU at 42,000 records/s of 4 KiB`도 프로세스 전체가 아니라 서빙 스레드(`dot-logger-remote`) 기준(`v42-s2` 9.44~9.61 s → `v42-t-vec` 7.14 s ≈ -25%, `s2c` 최종 7.62~7.85 s ≈ -19%)이다.

두 문장의 대상을 `remote serving thread`·`serving-thread CPU`로 분명히 적는다.

**[처리담당]** 수용(`99ae1556`). `remote serving thread`, `serving thread's CPU time`으로 고쳤다.

### 후속 의견 (Pass를 막지 않음)

1. **`SubscriptionStream::poll_next`의 `finished` 선검사([server.rs:598-607](../../../crates/dot-logger/src/adapters/remote/server.rs#L598-L607)):** 8번째 프레임이 `End`나 `Err`여서 `self.finished = true`가 된 직후 다음 `poll_next`가 `Poll::Ready(None)` 대신 불필요한 1회 자가 깨우기(`Poll::Pending`)를 거친다. 정확성·순서 문제는 없으나 `if self.finished { return Poll::Ready(None); }`를 `burst` 검사 앞에 두면 깔끔하다.
2. **`BURST_FRAMES = 8`의 64 B 소형 기록 영향:** `runs.jsonl`에서 256 B·4 KiB·64 KiB는 모두 개선됐으나 64 B 80,000건/s(`h64-s2b` → `h64-s2c`, 각 1회)는 서빙 스레드 CPU가 5.95 s → 6.36 s(+6.9%) 늘고 10 s 지점 158건 Gap이 1회 나왔다. 4 KiB 외 크기(특히 64 B)의 60 s 한계 영향은 S3 재측정에서 확인할 대상이다.

## 5. 독립 실행 및 검증 경계

- **독립 실행 확인 (측정 잠금 `/tmp/dot-logger-measure.lock` 해제 뒤 별도 `CARGO_TARGET_DIR=/tmp/dot-logger-rev114-target`에서 실행, 모두 통과):**
  - `git diff --check develop..feature/task-060-s2-client-ack` → 공백 오류 0건.
  - `runs.jsonl` 75건 전수 대조 및 위생(`lim8603`·`/home/`·`K12`·`/dev/shm` 잔여 0건) 확인.
  - `cargo +1.96.0 fmt --check` → 통과.
  - `cargo +1.96.0 clippy -p dot-logger --features remote --tests -- -D warnings` → 통과(경고 0).
  - `cargo +1.96.0 clippy -p dot-logger-client --features remote --tests -- -D warnings` → 통과(경고 0).
  - `cargo +1.96.0 test -p dot-logger --features remote --lib adapters::remote::` → **72 passed, 0 failed** (2.34 s; 신규 시험 3개 및 `the_encoder_path_stays_within_each_subscriptions_send_share` 포함).
  - `cargo +1.96.0 test -p dot-logger-client --features remote --lib transport::` → **32 passed, 0 failed** (0.02 s; `a_finished_ack_rpc_is_observed_while_queued_acks_wait` 및 RV-177·RV-384~387 시험 포함).
- **미실행 검증:**
  - MSRV `1.85.0` 빌드·시험, 전체 워크스페이스 기능 조합 행렬·통합 시험·Miri, Windows·macOS CI 실행, 수정 제거 돌연변이 재실행, 60 s·`file-net` 처리량 재측정.

## 6. 1차 재확인 (2026-12-22)

- **기준:** `git diff 756943ac..36d9c0fb` (`99ae1556` 코드·시험·CHANGELOG 조치, `36d9c0fb` 문서·`EV-180`·`runs.jsonl` `k73-s2c` 추가)
- **판정:** **Pass** — RV-450~453 및 후속 의견 1 모두 조치 확인, 신규·잔여 지적 **0건**(P1 0 / P2 0 / P3 0).
- **항목별 확인:**
  - **RV-450:** [server.rs:161-166](../../../crates/dot-logger/src/adapters/remote/server.rs#L161-L166) `RemoteServer::serve` 문서에 단일 스레드 런타임 `event_interval(1)` 권장 및 기본값 61의 ACK 읽기 지연 이유 명시 확인.
  - **RV-451:** [server.rs:838](../../../crates/dot-logger/src/adapters/remote/server.rs#L838) `a_busy_serving_thread_still_reads_what_arrived`의 `poll_fn`에 `|| turns >= 100` 탈출 상한 추가 확인.
  - **RV-452:** [runs.jsonl](../perf_runs/task060-s2-2026-12-22/runs.jsonl) 76번 줄에 누락됐던 `k73-s2c`(`gap=225(4,463)`, `net_gap=4,463`, `holes=4,463`) 추가 확인, [TASK-060.md:10, 121-122](../../04_implementation/tasks/TASK-060.md#L121-L122)의 `5회 2,940~4,463건`, 창 256건 5회 전체(3회 0, 2회 304·233건), 42,000건/s 4회 분포(`54[10 s에 한 번] · 0 · 68[첫 1초] · 0`) 및 다음 액션 갱신 확인.
  - **RV-453:** [CHANGELOG.md:337-344](../../../CHANGELOG.md#L337-L344) `remote serving thread` 및 `alone took about a quarter off the serving thread's CPU time` 정밀화 확인.
  - **후속 의견 1:** [server.rs:605](../../../crates/dot-logger/src/adapters/remote/server.rs#L605) `if self.burst >= BURST_FRAMES && !self.finished`로 마지막 프레임 뒤 불필요한 자가 깨우기 제거 확인.
  - **EV-180:** [verification_evidence.md](../verification_evidence.md#ev-180) 기록의 커밋 해시·시험·미확인 경계 정합 확인.
- **독립 실행 확인 (`99ae1556`·`36d9c0fb`, 별도 `CARGO_TARGET_DIR` 사용·정리):**
  - `git diff --check 756943ac..36d9c0fb` → 공백 오류 0건.
  - `cargo +1.96.0 fmt --check` → 통과.
  - `cargo +1.96.0 clippy -p dot-logger --features remote --tests -- -D warnings` → 통과.
  - `cargo +1.96.0 test -p dot-logger --features remote --lib adapters::remote::` → **72 passed, 0 failed** (2.32 s).
- **미실행 검증:** 개발 세션의 전체 회귀(1.96.0·1.85.0 각 1,095 Pass, EV-180)와 별도로 본 세션에서는 `1.85.0`·전체 기능 조합 행렬·Windows/macOS CI·Miri를 직접 재실행하지 않았다.
