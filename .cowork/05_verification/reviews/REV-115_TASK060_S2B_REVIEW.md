# REV-115 — TASK-060 S2b client 읽기 양보 및 목표 속도 Gap 조사 독립 리뷰

| 항목 | 내용 |
|---|---|
| 일자 / 리뷰어 | 2026-12-23 / Antigravity (독립 리뷰 전용 세션 `98cdd0cb`, `orca_session_id:98cdd0cb-a5ef-42f0-aefe-4472b8b43958`) |
| 대상 | [요청서](REV-115_REQUEST.md), 브랜치 `feature/task-060-s2b-client-read-yield`, 기준 `git diff 8b5b5b5d..41deb06a` (코드 커밋 `28647dec`, 문서 커밋 `23b10b54`·`41deb06a`), 클라이언트 [transport.rs](../../../crates/dot-logger-client/src/transport.rs), [CHANGELOG.md](../../../CHANGELOG.md), [TASK-060.md](../../04_implementation/tasks/TASK-060.md), [EV-181](../verification_evidence.md#ev-181), [project_state.md](../../06_evolution/project_state.md), [perf_runs/task060-s2b-2026-12-23/](../perf_runs/task060-s2b-2026-12-23/) |
| 종합 판정 | 최초 **Conditional** (P1 0건, P2 0건, P3 3건). 1차 재확인 **Pass** — 신규·잔여 P1 0건, P2 0건, P3 0건 (§6) |
| 상태 | **Closed** (2026-12-23) — RV-454~456·후속 의견 1 조치 확인(1차 재확인 Pass, `4a46d315`·`e42ef7c3`), 브랜치 CI `51337718653` 19/19로 위임 수락 |

## 1. 요약정리

제품 코드 수정(`28647dec`, `ConnectionIo`의 `READ_BURST = 4` 읽기 양보)의 깨우기 안전성·소켓 준비 상태 보존·연결 종료 경합·멀티 스레드 및 Tokio 외부 poll 동작·TLS 호환성은 모두 건전하며 **P1·P2 결함은 0건**이다. 신규 시험의 실패 시 무한 대기 방지 1건과 문서·원자료 대조 정밀화 2건(**P3 3건**)을 지적한다.

- **깨우기 안전성 (`transport.rs:190-206`, 요청서 §1.1):** `tokio 1.51.6` 소스를 직접 확인한 결과, `tokio::task::yield_now()` 1회 poll은 `context::defer(cx.waker())`를 호출한 뒤 `Poll::Pending`을 반환한다.
  - `current_thread` 런타임(`current_thread/mod.rs:430, 445, 785-850`): 실행 큐가 비거나 `event_interval`(기본 61) 턴 끝에 `park_yield()` → `defer.wake()`가 실행되어 `block_on` 본체가 반드시 1턴을 얻은 뒤 연결 태스크가 재깨우기된다.
  - `multi_thread` 런타임(`multi_thread/worker.rs:432, 544, 589, 747`): `maintenance()`(`event_interval` 주기), 작업 큐 소진 시 `park_yield()`, `block_in_place` 직전, 워커 종료 시 모두 `defer.wake()`가 호출되어 누락 경로가 없다.
  - Tokio 외부 poll(`context.rs:168-179`): `with_scheduler`가 `None`이면 `waker.wake_by_ref()`를 즉시 호출하며 패닉하지 않는다.
  - `ConnectionState::close` 경합: `poll_read` 진입 첫 줄(`:190`)에서 `self.state.register(cx, false)`가 최신 waker를 등록하고 `closed`를 검사하므로, `READ_BURST` 분기 직후 `close()`가 와도 `self.read`와 `defer` 양쪽에서 깨어나 다음 `poll_read`가 즉시 `Err(ConnectionAborted)`를 반환한다.
  - 소켓 readiness: 앞선 4회 `poll_read`가 모두 `Poll::Ready`였으므로 edge-triggered readiness가 해제되지 않았고, `defer`가 epoll 이벤트 없이도 다음 poll을 보장한다.
- **지연·TLS·작은 기록 영향 (요청서 §1.2):**
  - 바쁜 런타임: `defer`는 `run_queue`가 비거나 최대 `event_interval`(61) 태스크 뒤에 깨워지므로, 다른 CPU 바운드/연속 준비 태스크가 많은 런타임에서는 일반 `wake_by_ref()`보다 읽기가 뒤로 밀릴 수 있다(무한 기아는 없음). 반대로 단일 스레드 `block_on` 구독자에서는 이 지연 깨우기 덕분에 `block_on` 루프가 밀리지 않는다.
  - TLS(`tokio-rustls 0.26.6`, `common/mod.rs:190-251`): `poll_fill_buf`가 `read_io`의 `Poll::Pending`을 받으면 루프를 멈추고 이미 복호화된 평문 청크가 있으면 반환, 없으면 `Poll::Pending`을 전파하며 `defer`가 재개시키므로 교착·깨우기 누락이 없다(`tls_read_manage_permissions_and_fixed_errors_do_not_expose_credentials` Pass).
  - 작은 기록(64 B): `h2` `FramedRead`가 소켓 1회 `poll_read`마다 수 KiB 단위로 읽어 수십~100여 건을 함께 가져오므로 4회 양보당 수백 건을 소화해 4 KiB 대비 양보 빈도 오버헤드가 오히려 작다.
- **신규 시험 (`a_socket_with_a_backlog_lets_the_blocked_on_caller_run`, 요청서 §1.3):** `peek`로 40 B 도착을 확인한 뒤 실시간·sleep 없이 결정적으로 검증한다. Windows·macOS에서 `WouldBlock`이 섞여도 `burst = 0`으로 초기화돼 `most`가 더 작아질 뿐 오탐 실패가 없다. 다만 `poll_fn`에 `connection.is_finished()` 검사나 턴 상한이 없어 `connection` 태스크 패닉 시 무한 대기할 수 있다(**RV-454**).
- **`READ_BURST = 4` 근거 및 원자료·판정 정직성 (요청서 §1.4·§1.5):** `runs.jsonl` 60건·`hunt2.txt`·`first-second-report.md` 및 위생(`/dev/shm` 잔여 0건, 개인정보·호스트명 0건)을 전수 대조했다.
  - `TASK-060.md` 「S2b」의 창 128건 표(수정 전 7회·고정 3회·4회 양보 제품 2회·시제품 6회·고정 제품 2회·시제품 3회)와 창 256건·192건·`worker_cpus` 수치는 `runs.jsonl`과 일치한다.
  - 첫 1초 조사(`first-second-report.md`)와 `ledger` 락에 대한 개발 세션의 판정("CPU 클럭 램프업 채택, `ledger` 락의 유실 기여는 소표본으로 미확정")은 `cpuonly 1/5` vs `both 0/5`(사전 포함 `0/8`, Fisher exact `p = 0.38`)을 감안하면 통계적으로 정직하다.
  - 다만 ① `2·4·8·16` 비교에서 `2` vs `4`는 `q128` 2회 대조(`871[17] vs 510[13]`, `1,274[27] vs 1,296[24]`)로 동률에 가깝고 CPU 시간 `24~25 s`는 `runs.jsonl`에 미수록(**RV-455**), ② `hunt2.txt`는 9회인데 본문에 `12회`로 기재·창 256건 25회 락 대기 중앙값(`0.96 vs 0.93 ms`) 원자료 미수록·`TASK-060.md` 표의 `S2` 상태 `Planned` 잔존(**RV-456**)의 보완이 필요하다.

| 확인 항목(요청서 §1) | 독립 결과 |
|---|---|
| §1.1 깨우기 안전성 | `current_thread`·`multi_thread`·Tokio 외부 poll·`ConnectionState::close`·epoll readiness 모두 `tokio 1.51.6` 소스로 누락 없음 확인. |
| §1.2 지연·TLS·작은 기록 | 바쁜 런타임 최대 `event_interval`(61) 턴 지연(무한 기아 없음), `tokio-rustls` `poll_fill_buf` 안전, 작은 기록은 1회 read당 다수 레코드 소화로 오버헤드 경미. |
| §1.3 신규 시험 | 실시간 미의존·결함 실제 검출·Windows/macOS 결정성 양호. 단 `connection` 패닉 시 `poll_fn` 무한 루프 방지 필요(**RV-454**). |
| §1.4 `READ_BURST = 4` 근거 | `4` vs `8`은 3/3 우세하나 `2` vs `4`는 2회 대조에서 사실상 동률, `16`은 1회, CPU 시간 `24~25 s`는 `runs.jsonl` 미수록(**RV-455**). |
| §1.5 판정의 정직성·원자료 | 원인 A·B·드문 유실 추정·`ledger` 락 미확정 판정은 정직함. 단 `hunt2.txt` 9회 vs 본문 12회, 25회 락 대기 원자료 미수록, `S2 Planned` 표기 불일치 보완 필요(**RV-456**). |

## 2. 파일 변경표

| 구분 | 파일 | 내용 |
|---|---|---|
| 생성 | 이 리뷰 문서 | REV-115 독립 판정 및 검증 근거 |
| 수정 | [project_state.md](../../06_evolution/project_state.md) | 미처리 리뷰 및 코드리뷰 현황에 REV-115 Open 등록(세션 `98cdd0cb`) |
| 검토 | [crates/dot-logger-client/src/transport.rs](../../../crates/dot-logger-client/src/transport.rs) | `READ_BURST = 4`, `ConnectionIo::burst` 및 `yield_now()` 지연 깨우기 양보, 단위 시험 `a_socket_with_a_backlog_lets_the_blocked_on_caller_run` (`28647dec`) |
| 검토 | [CHANGELOG.md](../../../CHANGELOG.md), [TASK-060.md](../../04_implementation/tasks/TASK-060.md), [verification_evidence.md](../verification_evidence.md), [perf_runs/task060-s2b-2026-12-23/](../perf_runs/task060-s2b-2026-12-23/) | 공개 변경점, S2b 분석·표·첫 1초·`ledger` 락 판정, EV-181, 원자료 `runs.jsonl` 60건·`hunt2.txt`·`first-second-report.md`·보조 스크립트 전수 대조 |

## 3. 클래스(타입) 변경표

| 크레이트·파일 | 타입·함수 | 변경 내용 |
|---|---|---|
| `dot-logger-client` (`transport.rs`) | `const READ_BURST: usize` (신규) | 연속 소켓 읽기 상한 `4` 정의 |
| `dot-logger-client` (`transport.rs`) | `struct ConnectionIo` / `ConnectionIo::new` | `burst: usize` 필드 및 생성자 추가 |
| `dot-logger-client` (`transport.rs`) | `impl AsyncRead for ConnectionIo::poll_read` | `burst >= READ_BURST` 시 `burst = 0`, `pin!(tokio::task::yield_now()).poll(cx)`, `Poll::Pending` 반환; `Ready`마다 `burst += 1`, `Pending` 시 `0` 초기화 |
| `dot-logger-client` (`transport.rs`) | `tests::a_socket_with_a_backlog_lets_the_blocked_on_caller_run` (신규) | 기본 `current_thread` `block_on` 본체가 `READ_BURST` 이내로 턴을 받는지 검증 |

## 4. 리뷰 포인트

| ID | 중요도 | 위치·계약 | 문제 | 처리 제안 | 처리담당 판정 | 상태 |
|---|---|---|---|---|---|---|
| RV-454 | P3 | [crates/dot-logger-client/src/transport.rs:1844-1853](../../../crates/dot-logger-client/src/transport.rs#L1844-L1853) | `a_socket_with_a_backlog_lets_the_blocked_on_caller_run`의 `poll_fn`이 `now == BYTES as u64`만 탈출 조건으로 두고 있어, `connection` 태스크가 `read_u8`/`assert_eq!`에서 패닉하거나 조기 종료하면 `connection.await.unwrap()`에 도달하지 못하고 CI 타임아웃까지 무한 루프함(REV-114 RV-451 유사 패턴) | `if now == BYTES as u64 \|\| connection.is_finished()`로 탈출 조건을 보강해 `connection` 실패가 즉시 `connection.await.unwrap()`으로 드러나게 한다 | 수용 — 조치 확인 (§6, `4a46d315`) | Resolved |
| RV-455 | P3 | [crates/dot-logger-client/src/transport.rs:163](../../../crates/dot-logger-client/src/transport.rs#L163), [.cowork/04_implementation/tasks/TASK-060.md:141](../../04_implementation/tasks/TASK-060.md#L141) | `TASK-060.md:141`의 `양보 간격 2·4·8·16 비교: 4가 가장 적다. 실행 전체 CPU 시간은 차이 없다(24~25 s)`가 원자료와 정밀도가 어긋남: ① `runs.jsonl`에서 `2` vs `4` 대조(`q128`)는 2회(`871[17] vs 510[13]`, `1,274[27] vs 1,296[24]`)로 동률에 가깝고 `16`은 1회(`y128`)뿐임, ② `runs.jsonl`에 CPU 시간 필드가 없어 `24~25 s`가 원자료에서 확인되지 않음 | `TASK-060.md:141`에 간격별 표본 수와 `2` vs `4` 2회 대조 분포(8·16보다 4가 적고 2와는 2회 동률, 작업 전환이 적은 4 선택)를 밝히고, `transport.rs:163` 주석도 과장 없이 맞춘다. CPU 시간 `24~25 s`는 원자료(`runs.jsonl`)에 남기거나 출처(`ab.sh` 표준출력)를 밝힌다 | 수용 — 조치 확인 (§6, `4a46d315`·`e42ef7c3`) | Resolved |
| RV-456 | P3 | [.cowork/04_implementation/tasks/TASK-060.md:32](../../04_implementation/tasks/TASK-060.md#L32), [#L143](../../04_implementation/tasks/TASK-060.md#L143), [#L146](../../04_implementation/tasks/TASK-060.md#L146) | ① `:143` `추적 1건(12회 실행 중)`이나 저장된 [hunt2.txt](../perf_runs/task060-s2b-2026-12-23/hunt2.txt)는 `late gaps` 실행 기록이 **9회**(8번째에서 `1.82 ms` 포착; `hunt2.sh`의 `--seconds 12`와 혼동 또는 3회 누락), ② `:146` `창 256건 25회에서 락 대기 최대값 ... 0.96 ms vs 0.93 ms`의 25회 원자료·`HubLockWait` 필드가 `perf_runs/task060-s2b-2026-12-23/`에 없음(또한 실행 전체 최댓값 중앙값 비교는 기동/포화 시점 교란이 있으므로 표본 부족 근거와 구분 필요), ③ `:32` 작업 단계 표의 `S2`가 여전히 `Planned`로 남아 있음(10 s·20 s 실행 길이도 `runs.jsonl`에 미기록) | ① `12회` → `9회`(또는 누락 3회 원자료 보강) 정정, ② 25회 락 대기 비교 원자료 추가 또는 미수록 문구 정리, ③ `TASK-060.md:32`의 `S2` 상태를 현행(REV-114 Pass)에 맞추고 표에 `10 s`/`20 s` 구분을 명시한다 | 수용 — 조치 확인 (§6, `e42ef7c3`) | Resolved |

### RV-454 — `a_socket_with_a_backlog_lets_the_blocked_on_caller_run`의 `poll_fn` 탈출 조건

**[리뷰어]** [transport.rs:1844-1853](../../../crates/dot-logger-client/src/transport.rs#L1844-L1853):
```rust
poll_fn(|cx| {
    let now = read.load(Ordering::Relaxed);
    most.set(most.get().max(now - seen.replace(now)));
    if now == BYTES as u64 {
        return Poll::Ready(());
    }
    cx.waker().wake_by_ref();
    Poll::Pending
})
.await;
connection.await.unwrap();
```
`connection` 태스크가 `read_u8().await.unwrap()` 오류나 `assert_eq!` 실패로 종료하면 `now`가 `BYTES`에 도달하지 못해 `poll_fn`이 영구 spin한다. `if now == BYTES as u64 || connection.is_finished()`를 탈출 조건으로 두면 실패가 즉시 `connection.await.unwrap()`으로 전파된다. (부수적으로 `:1828` `while stream.peek(...) < BYTES`도 `let n = stream.peek(...).await.unwrap(); assert!(n > 0);`이면 EOF 무한 대기를 막는다.)

**[처리담당]** 수용. `connection.is_finished()` 탈출 조건을 넣고, `peek`이 0을 돌려주면 바로 실패하게 했다. 연결 작업의 기대값을 일부러 틀리게 하면 멈추지 않고 즉시 실패한다.

### RV-455 — `READ_BURST = 4` 근거 표본 수와 CPU 시간 원자료 정합성

**[리뷰어]** [runs.jsonl](../perf_runs/task060-s2b-2026-12-23/runs.jsonl) 60건의 간격별 정상 구간(`later`) 유실 분포는 다음과 같다(모두 `w = 128`, `10 s`):
- `16 deferred`: `y128` **1회** — `1,455(35)`
- `8 deferred`: `y128` 1회 + `z128` 3회(**4회**) — `728(15)`, `821(18)`, `1,688(21)`, `710(22)`
- `4 deferred`: `z128` 3회(`338[7]`, `987[24]`, `606[9]`) + `p128` 1회(`814[17]`) + `q128` 2회(`510[13]`, `1,296[24]`) — `z128`에서는 `8`을 3/3 모두 앞섬
- `2 deferred`: `q128` **2회** — `871(17)`, `1,274(27)` (같은 `q128`에서 `4`는 `510[13]`, `1,296[24]`)

`4`가 `8`·`16`보다 낫고 `2`보다 작업 전환이 절반인 점은 합리적인 선택이나, `q128` 2회 대조만으로는 「4가 가장 적다」는 단정이 강하다. 표본 수와 `2` vs `4` 동률 사실을 [TASK-060.md:141](../../04_implementation/tasks/TASK-060.md#L141)과 [transport.rs:163](../../../crates/dot-logger-client/src/transport.rs#L163)에 정확히 적고, `runs.jsonl`에 없는 `24~25 s` CPU 시간의 출처도 함께 맞춘다.

**[처리담당]** 수용. 간격별 표본 수와 2·4의 우열 없음, 4를 고른 이유를 TASK-060과 주석에 적었다. `runs.jsonl`에 `cpu_s`와 `seconds`를 넣었다. CPU 시간은 8·16에서는 재지 않아 수정 전후 비교로 고쳤다.

### RV-456 — `TASK-060.md` 「S2b」 원자료 대조 불일치 및 단계 표 동기화

**[리뷰어]**
1. [TASK-060.md:143](../../04_implementation/tasks/TASK-060.md#L143): `추적 1건(12회 실행 중)`으로 적혔으나, [hunt2.txt](../perf_runs/task060-s2b-2026-12-23/hunt2.txt)의 `late gaps` 실행 기록은 **9건**(8번째 `late gaps [2.9635]`에서 `srv silent 1.82 ms` 포착)뿐이다([hunt2.sh](../perf_runs/task060-s2b-2026-12-23/hunt2.sh)는 `--seconds 12`).
2. [TASK-060.md:146](../../04_implementation/tasks/TASK-060.md#L146): `창 256건 25회에서 락 대기 최대값도 유실이 있던 회차(중앙값 0.96 ms)와 없던 회차(0.93 ms)가 비슷하다`의 근거 원자료(`HubLockWait.max` 포함 25회)가 `perf_runs/task060-s2b-2026-12-23/`에 없다. 또한 실행 전체의 최댓값 중앙값은 유실 시점과 무관한 락 대기를 섞으므로, 소표본 미확정 판정 근거와 분리해 원자료를 남기거나 문구를 정리한다.
3. [TASK-060.md:32](../../04_implementation/tasks/TASK-060.md#L32): `S2` 행 상태가 `Planned`로 남아 있어 S2 완료(REV-114 Pass) 및 S2b 진행 상태와 어긋난다. 또한 표의 창 128건(10 s)과 창 256건(`q256` 10 s · `f256`/`wc256` 20 s)의 실행 길이를 구분해 적어 두면 원자료와 1:1 대조가 명확해진다.

**[처리담당]** 수용. ① 빠졌던 앞 3회 출력을 `hunt2.txt`에 넣어 12회로 맞췄다. ② `runs.jsonl`에 `hub_lock_wait_max_ms`를 넣고, 실행 전체 최대값이라는 한계를 본문에 적었다. ③ S2 상태와 실행 길이를 고쳤다. 후속 의견 1(CHANGELOG 문구)도 반영했다.

### 후속 의견 (지적 외 참고)

1. [CHANGELOG.md:349](../../../CHANGELOG.md#L349)의 `On a current-thread runtime it now gets one every few reads.`는 구현상 멀티 스레드 런타임에서도 `READ_BURST = 4`로 `yield_now()`가 동작한다(주 증상이 `current-thread`에서 드러났으므로 현 문구도 무방하나 필요시 `it now yields every few reads` 등으로 일반화 가능).

## 5. 독립 검증 근거 및 미실행 경계

- **실행·통과한 검증 (`flock /tmp/dot-logger-measure.lock`, Linux `7.0.0-44-realtime`, `x86_64`, `41deb06a`):**
  - `cargo fmt --check` (1.96.0) — exit 0
  - `cargo clippy --workspace --all-targets --all-features -- -D warnings` (1.96.0) — exit 0
  - `cargo test -p dot-logger-client --all-features` (1.96.0) — **120 passed, 0 failed, 1 ignored** (신규 `a_socket_with_a_backlog_lets_the_blocked_on_caller_run` 및 TLS 통합 시험 `tls_read_manage_permissions_and_fixed_errors_do_not_expose_credentials` 포함)
  - `cargo test -p dot-logger-client --no-default-features` (1.96.0) — 컴파일·실행 exit 0 (0 tests)
  - `cargo test -p dot-logger-cli -p dot-logger-viewer --all-features` (1.96.0) — **74 passed, 0 failed, 0 ignored**
  - `RUSTDOCFLAGS="-D warnings" cargo doc -p dot-logger-client --all-features --no-deps` (1.96.0) — exit 0
  - `cargo +1.85.0 test -p dot-logger-client --all-features` (MSRV 1.85.0) — **120 passed, 0 failed, 1 ignored**
  - 정적 대조: `tokio 1.51.6` (`yield_now`, `context::defer`, `current_thread`, `multi_thread`), `h2 0.4.20`, `tokio-rustls 0.26.6`, `perf_runs/task060-s2b-2026-12-23/` (`runs.jsonl` 60건·`hunt2.txt`·`first-second-report.md`), `/dev/shm` 잔여·위생 검사(개인정보·호스트명 0건).
- **미실행 검증:** Windows·macOS 플랫폼 실행(브랜치 CI 몫), Miri(CI 몫), 전체 feature 조합 행렬(23종), `dot-logger` 코어 크레이트 전체 회귀(이번 코드 변경 없음), `READ_BURST` 재측정 및 `file-net`/60 s 한계 측정.

## 6. 1차 재확인 (2026-12-23)

- **검토 범위:** `git diff 3d8fbcb1..e42ef7c3` (`4a46d315` 시험·주석·CHANGELOG, `e42ef7c3` 문서·원자료).
- **항목별 확인:**
  - **RV-454 (`4a46d315`):** [transport.rs:1830-1837](../../../crates/dot-logger-client/src/transport.rs#L1830-L1837)에 `arrived > 0` 단정과 `arrived == BYTES` 종료, [transport.rs:1852](../../../crates/dot-logger-client/src/transport.rs#L1852)에 `connection.is_finished()` 탈출 조건이 반영되어 `connection` 패닉·조기 종료 시 무한 대기가 제거됨.
  - **RV-455 (`4a46d315`·`e42ef7c3`):** [transport.rs:161-162](../../../crates/dot-logger-client/src/transport.rs#L161-L162) 주석과 [TASK-060.md:141](../../04_implementation/tasks/TASK-060.md#L141)에 간격별 표본 수(16: 1회, 8: 4회, 4: 6회, 2: 2회), 2·4 동률 및 작업 전환 근거가 정확히 반영됨. [runs.jsonl](../perf_runs/task060-s2b-2026-12-23/runs.jsonl)에 `cpu_s`·`seconds`가 수록되어 `f128` 수정 전 `25.1 s`(2회) vs 제품 수정 `25.0·25.4 s`와 일치함.
  - **RV-456 (`e42ef7c3`):** ① [hunt2.txt](../perf_runs/task060-s2b-2026-12-23/hunt2.txt)에 누락 3회 보강으로 `late gaps` 정확히 **12회** 일치, ② [runs.jsonl](../perf_runs/task060-s2b-2026-12-23/runs.jsonl)에 `hub_lock_wait_max_ms` 수록(창 256건 25회: `later > 0` 11회 중앙값 `0.959 ms` vs `later == 0` 14회 중앙값 `0.929 ms`) 및 실행 전체 최댓값 한계 명시, ③ [TASK-060.md:32](../../04_implementation/tasks/TASK-060.md#L32) `S2` 상태 및 표의 `10 s`/`20 s` 실행 길이 정리 확인.
  - **후속 의견 1 (`4a46d315`):** [CHANGELOG.md:349](../../../CHANGELOG.md#L349) `It now yields every few reads.` 반영 확인.
- **재확인 검증 (`flock /tmp/dot-logger-measure.lock`, `e42ef7c3`):** 1.96.0 `cargo fmt --check`, `cargo clippy --workspace --all-targets --all-features -- -D warnings`, `cargo test -p dot-logger-client --all-features`(**120 passed, 0 failed, 1 ignored**), `RUSTDOCFLAGS="-D warnings" cargo doc -p dot-logger-client --all-features --no-deps`, MSRV 1.85.0 `cargo +1.85.0 test -p dot-logger-client --all-features`(**120 passed, 0 failed, 1 ignored**) 모두 통과.
- **미실행:** Windows·macOS·Miri(브랜치 CI 몫), 전체 feature 조합 행렬(23종).
- **1차 재확인 판정:** **Pass** (신규·잔여 P1 0건, P2 0건, P3 0건). 상태를 `Resolved`로 전환.

