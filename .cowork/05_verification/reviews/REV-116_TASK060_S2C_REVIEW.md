# REV-116 — TASK-060 S2c 수신 창 안내·하네스 윈도우 지원 독립 리뷰

| 항목 | 내용 |
|---|---|
| 일자 / 리뷰어 | 2026-12-23 / Antigravity (독립 리뷰 전용 세션 `98cdd0cb`, `orca_session_id:98cdd0cb-a5ef-42f0-aefe-4472b8b43958`) |
| 대상 | [요청서](REV-116_REQUEST.md), 브랜치 `feature/task-060-s2c-window-256`, 기준 `git diff feature/task-060-s2b-client-read-yield..feature/task-060-s2c-window-256` (`fbc43b66..0c4cfab8`), [README.md](../../../README.md), [crates/dot-logger-client/README.md](../../../crates/dot-logger-client/README.md), [crates/dot-logger/src/logger/output.rs](../../../crates/dot-logger/src/logger/output.rs), [crates/dot-logger-client/tests/tc_015_network.rs](../../../crates/dot-logger-client/tests/tc_015_network.rs), [tests/throughput/src/](../../../tests/throughput/src/), [TASK-060.md](../../04_implementation/tasks/TASK-060.md), [EV-182](../verification_evidence.md#ev-182), [project_state.md](../../06_evolution/project_state.md), [perf_runs/task060-s2b-2026-12-23/](../perf_runs/task060-s2b-2026-12-23/), [perf_runs/task060-windows-2026-12-23/](../perf_runs/task060-windows-2026-12-23/) |
| 종합 판정 | 최초 **Conditional** (P1 0건, P2 4건, P3 3건). 1차 재확인 Conditional(잔여 RV-458 1줄). 2차 재확인 **Pass** — 신규·잔여 P1 0건, P2 0건, P3 0건 (§7) |
| 상태 | **Closed** (2026-12-23) — RV-457~463·후속 의견 2건 조치 확인(2차 재확인 Pass, `4b9cbf48`·`a1cb1476`·`b35c2955`), 브랜치 CI `51337718653` 19/19로 위임 수락 |

## 1. 요약정리

**제품 코드 동작(S2b 대비 diff 0)과 하네스 리눅스 안전 검사는 모두 건전하며 P1 결함은 0건이다.** 되돌림(128칸·8 MiB 기본값)은 누락 없이 깨끗하게 완료되었고, 신규 시험 `a_larger_window_admits_what_the_default_refuses` 및 Rust/TOML API 예시도 실제 구현과 일치한다. 다만 **공개 수신 창 안내 문서의 계산식·표·실행 조건 불일치(1건)**와 **드문 멈춤(자기 조사 보고서 포함) 및 윈도우 측정 원자료·보고서 정합성 결함(3건)** 총 **P2 4건**, 그리고 원자료 위생·옵션 파일 테이블 위치·헤더/주석 정합성 **P3 3건**을 지적한다.

| 확인 항목(요청서 §1) | 독립 결과 |
|---|---|
| §1.1 되돌림 | **양호.** 최종 `git diff ... -- crates/`는 `client/README.md`, `output.rs` 문서 주석 4줄, `tc_015_network.rs` 시험 1개뿐이며 제품 런타임 동작은 S2b와 완전히 동일. `README.md`, `CHANGELOG.md`, `interface_contract.md`, `release_note.md`, `remote.rs`, `tests/throughput/src/` 전반에 256칸·16 MiB 기본 전제 잔여 없음. |
| §1.2 안내의 정확성 | **보완 필요(RV-457, RV-462).** Rust API(`NetworkOutput::window`, `ReceiverConfig`, 상한 1,024)·TOML 파서(`window = { records, bytes }`)·메모리 예약·"PC 한 대 측정" 한계 고지는 정확하나, `client/README.md` 표에서 계산식(`73,500 × 0.004 = 294 > 256`)·윈도우 멈춤 꼬리(`up to about 20 ms` vs `rate.jsonl` 256칸 유실·`stalls-default` max 48.3 ms)·윈도우 실행 시간(`10 s` 누락)이 어긋남. |
| §1.3 하네스 윈도우 지원 | **양호(사소한 주석 1건 RV-463).** 리눅스 `safety::check`·`RunDir`·단위 시험 4건은 변경 없음. 비-리눅스는 `safety::check`가 모든 파일 디렉터리를 거절(`--mode net`만 허용), `observe.rs`는 `/proc` 부재 시 빈 목록/0 반환, `run.rs`의 `uname`은 `OS` 상수로 폴백. `tests/throughput/Cargo.toml` 주석만 구버전 잔존. |
| §1.4 판정의 정직성·원자료 대조 | **보완 필요(RV-458, RV-459, RV-460, RV-461, RV-463).** 리눅스 드문 멈춤 결론("OS가 CPU를 주지 않음")과 윈도우 핵심 수치(`runs.jsonl` 3.7~8.6% 및 초당 중앙값 3,832·3,505·3,776·2,864, `rate.jsonl`, `sockets.txt`, `tcp-stall.txt`, `wake.txt`)는 원자료와 일치. 그러나 ① 자기 조사 보고서 `rare-stop-report.md`의 사건 수(23 vs **25건**)·`nonvol`·`d2p_3` 유실(2,056 vs **2,156건**)·**`HubLock` 보유 중 선점 오귀속(`HubLockHold.max = 73.1 µs` vs `HubLockWait.max = 3,372.1 µs`)** 오류, ② 윈도우 `direction.py:25`의 음수 `d` 오집계, ③ `report.md:123-125` `timeBeginPeriod(1)` 표의 출처 혼합·`1 ms` 중앙값 범위(`4.1~4.4 ms`) 오기가 확인됨. |

## 2. 파일 변경표

| 구분 | 파일 | 내용 |
|---|---|---|
| 생성 | 이 리뷰 문서 | REV-116 독립 판정 및 검증 근거 |
| 수정 | [project_state.md](../../06_evolution/project_state.md) | 미처리 리뷰 및 코드리뷰 현황에 REV-116 Open 등록(세션 `98cdd0cb`) |
| 검토 | [README.md](../../../README.md), [crates/dot-logger-client/README.md](../../../crates/dot-logger-client/README.md), [crates/dot-logger/src/logger/output.rs](../../../crates/dot-logger/src/logger/output.rs) | 128칸 기본 유지 및 「Choosing the receive window」·`NetworkOutput::window` 안내 |
| 검토 | [crates/dot-logger-client/tests/tc_015_network.rs](../../../crates/dot-logger-client/tests/tc_015_network.rs) | 신규 통합 시험 `a_larger_window_admits_what_the_default_refuses` |
| 검토 | [tests/throughput/src/main.rs](../../../tests/throughput/src/main.rs), [run.rs](../../../tests/throughput/src/run.rs), [safety.rs](../../../tests/throughput/src/safety.rs) | 하네스 Windows 네트워크 모드 지원 및 비-리눅스 파일 출력 거절 |
| 검토 | [TASK-060.md](../../04_implementation/tasks/TASK-060.md), [verification_evidence.md](../verification_evidence.md), [perf_runs/task060-s2b-2026-12-23/](../perf_runs/task060-s2b-2026-12-23/), [perf_runs/task060-windows-2026-12-23/](../perf_runs/task060-windows-2026-12-23/) | S2c 결정·EV-182·`default-window-256.jsonl`·`rare-stop-report.md`·`rare-stop/`·윈도우 측정 보고서 및 원자료·분석 스크립트 전수 대조 |

## 3. 클래스(타입) 변경표

| 크레이트·파일 | 타입·함수 | 변경 내용 |
|---|---|---|
| `dot-logger` (`logger/output.rs`) | `NetworkOutput::window` | rustdoc 주석 4줄 보강(창 지속 시간 예시 및 `ReceiverConfig::records` 동반 설정 안내; 코드 변경 없음) |
| `dot-logger-client` (`tests/tc_015_network.rs`) | `a_larger_window_admits_what_the_default_refuses` (신규 시험) | 기본 창(128)이 256칸 구독을 `InvalidInput`으로 거절하고 `NetworkOutput::window(256, 256 * 4096)`이 수락함을 검증 |
| `dot-logger-throughput` (`main.rs`) | `main` / 모듈 `cfg` | `#[cfg(target_os = "linux")]` → `#[cfg(any(target_os = "linux", windows))]` |
| `dot-logger-throughput` (`run.rs`) | `measure` | `/proc/sys/kernel/osrelease` 읽기 실패 시 `std::env::consts::OS` 폴백 |
| `dot-logger-throughput` (`safety.rs`) | `check` (`#[cfg(not(target_os = "linux"))]`, 신규) | 비-리눅스 파일 출력 디렉터리 일괄 거절; 리눅스 `check`·`nearest_existing`·`tests`는 `#[cfg(target_os = "linux")]`로 분리(동작 불변) |

## 4. 리뷰 포인트

| ID | 중요도 | 위치·계약 | 문제 | 처리 제안 | 처리담당 판정 | 상태 |
|---|---|---|---|---|---|---|
| RV-457 | P2 | [crates/dot-logger-client/README.md:86-96](../../../crates/dot-logger-client/README.md#L86-L96) | ① `:86` 공식(`records >= rate × pause`)에 `:90` 리눅스 표(`1 to 4 ms`, `73,500 records/s`)를 넣으면 `294`건(`3.5 ms`도 `257`건)인데 예시가 `256`건임(`256 / 73,500 = 3.48 ms`). ② `:91` 윈도우 `up to about 20 ms` + `10,000 records/s: 256`은 256칸(`25.6 ms`)이면 충분할 것처럼 읽히나 `rate.jsonl` 10,000건/s 3/3회 모두 유실(`hole 24·26·119`, 최소 28~37.5 ms 멈춤 함의) 및 `stalls-default.txt` max `20.5~48.3 ms`. ③ `:94-96` 윈도우 문장에 실행 시간(`10 s`, 각 3회)이 빠져 앞 문장의 `20 s`로 오독됨 | ① 리눅스 예시를 공식과 맞게 조정(예: `256`이 3.5 ms 상한임을 밝히거나 4 ms 기준 `300+`), ② 윈도우 멈춤 표현을 꼬리까지 정직하게 고치고(`typically up to ~20 ms, occasionally longer` 등) 10,000건/s 예시와 유실 문장의 모순 해소, ③ 윈도우 문장에 `in 10 s runs` 명시 | 수용 — 조치 확인 (§6, `4b9cbf48`) | Resolved |
| RV-458 | P2 | [.cowork/05_verification/perf_runs/task060-s2b-2026-12-23/rare-stop-report.md:15, 25, 50-51, 59, 73, 104, 106](../perf_runs/task060-s2b-2026-12-23/rare-stop-report.md#L15) | 자기 조사 보고서의 원자료·코드 대조 오류 5건: ① `> 0.7 ms` 멈춤 **23건** 기재 → `rare-stop/*.stall` 실측 **25건**(`d2p_3` 표 2건 누락: `t=9.4502s`, `t=14.4662s`). ② `nonvol` 「실행 중 지점마다 +1씩 증가」 → 실측 `+0`(5건)·`+2`(1건) 혼재, `k->u dt_cpu` 최대 `0.009 ms` → `d2u_2.stall:3` **`0.011 ms`**. ③ `d2p_3` 1초 후 유실 `2,056건` 오기 → 실측 **`2,156건`**(`2,393 - 237`). ④ `HubLockWait.max = 3,372 µs`를 「`HubLock` 보유 중 선점」으로 오귀속 — [hub.rs:432-433, 1402-1416](../../../crates/dot-logger/src/adapters/remote/hub.rs#L432-L433)에서 `ServerChunk`가 `HubLockWait`를 감싸고 `d2p_3.json` 실측 **`HubLockHold.max = 73.1 µs`**이므로 락 보유 중이 아니라 **락 대기 구간** 선점임. ⑤ 부수 오기(`:59` CLI `1.7~3.6 ms` → 실측 `1.120~3.608 ms`; `:73` `diag2 client` → 원문 `diag2(p=...)`; `:15` `off_cpu ≈ dt_wall`은 `win_wall` 기준 차이 존재) | `rare-stop-report.md`의 5건(특히 사건 수 25건, `HubLockHold 73.1 µs` vs `HubLockWait 3,372 µs` 정정, `2,156건`, `nonvol`·`dt_cpu` 범위)을 원자료·코드에 맞게 정정한다 | 수용 — 조치 확인 (§6·§7, `a1cb1476`·`b35c2955`) | Resolved |
| RV-459 | P2 | [.cowork/05_verification/perf_runs/task060-windows-2026-12-23/direction.py:25](../perf_runs/task060-windows-2026-12-23/direction.py#L25), [direction.txt:3, 8](../perf_runs/task060-windows-2026-12-23/direction.txt#L3), [report.md:110-115](../perf_runs/task060-windows-2026-12-23/report.md#L110-L115) | `direction.py:25`가 `("under way" if d else "all read")`를 사용해 음수 `d`(`direction.txt:3` `watch-73500-256-r2a1` `min = -7,060,216`, `:8` `timer-default-73500-256-r4a1` `min = -1,492,538`)를 truthy로 취급해 `"server->client data under way"`에 합산함. `report.md:110-115` 분류 표에 이 이상값·오집계 가능성이 미고지됨 | `direction.py`에서 `d > 0` / `d < 0`을 구분하도록 고치고, 1 GB 원본이 로컬에 없어 재집계할 수 없다면 `report.md:110-115`에 `r2a1`·`r4a1` 음수 `d` 이상값으로 인한 과대 집계 가능성을 명시한다 | 수용 — 조치 확인 (§6, `a1cb1476`) | Resolved |
| RV-460 | P2 | [.cowork/05_verification/perf_runs/task060-windows-2026-12-23/report.md:123-125](../perf_runs/task060-windows-2026-12-23/report.md#L123-L125) | `timeBeginPeriod(1)` 비교 표에서 ① `:123` 유실 합계는 `timer.jsonl`(`gap_records`)을, `:124` 유실 횟수는 `timer.jsonl`(`gap_events`: `50·22·32·29·33` / `41·24·31·35·34`)이 아니라 `stalls-*.txt`(`losses`: `47·22·32·28·30` / `37·19·30·31·31`)를 출처 구분 없이 혼합함. ② `:125` 「함께 잠든 시간 중앙값」 `1 ms 4.1 ms`는 커밋된 `stalls-1ms.txt` `server` p50 실측 `4.09~4.42 ms`(`4.1~4.4 ms`, 기본 `8.77~12.31 ms`)와 어긋나며, 별도 스크립트 산출 시 원자료·출처 표기가 없음 | `:123-124`를 `timer.jsonl`로 통일하거나 행별 출처(`timer.jsonl` vs `stalls-*.txt`)를 밝히고, `:125`의 `1 ms` 중앙값 범위(`4.1 ~ 4.4 ms` 또는 실제 산출 원자료/출처)를 맞춘다 | 수용 — 조치 확인 (§6, `a1cb1476`) | Resolved |
| RV-461 | P3 | [.cowork/05_verification/perf_runs/task060-s2b-2026-12-23/rare-stop-report.md:4, 6, 32, 76, 77, 81, 113](../perf_runs/task060-s2b-2026-12-23/rare-stop-report.md#L4) | `rare-stop-report.md`가 인용하는 `scan_*`, `pin_*`, `fix_*`, `d2p_*.json`, `d2u_*.json`, `ROOT.md`(문법 오류로 미사용)가 저장소에 커밋되지 않았고, `/data/build/rev-rare-stop/...`·`/data/build/s1cmp/...` 로컬 절대 경로가 본문에 잔존함 | 저장소 커밋 원자료(`rare-stop/`)와 측정 PC 잔류 자료를 구분 명시하고, 로컬 절대 경로(`/data/build/...`) 및 미사용 `ROOT.md` 인용을 정리한다 | 수용 — 조치 확인 (§6, `a1cb1476`) | Resolved |
| RV-462 | P3 | [crates/dot-logger-client/README.md:108-112](../../../crates/dot-logger-client/README.md#L108-L112) | 옵션 파일 예시 `window = { records = 256, bytes = 1048576 }`에 어느 테이블(`[[output]]`, `kind = "network"`)에 넣는지 누락되어 있고, `NetworkOutput::ring`(TOML `ring`) 별도 지정 시 copy ring이 창을 따라가지 않는 예외([output.rs:288](../../../crates/dot-logger/src/logger/output.rs#L288))가 생략됨 | `[[output]]` (`kind = "network"`) 아래 항목임을 밝히고 `ring` 별도 지정 시 예외를 한 구절 보강한다 | 수용 — 조치 확인 (§6, `4b9cbf48`) | Resolved |
| RV-463 | P3 | [.cowork/04_implementation/tasks/TASK-060.md:7-8, 156](../../04_implementation/tasks/TASK-060.md#L7-L8), [tests/throughput/Cargo.toml:16-17](../../../tests/throughput/Cargo.toml#L16-L17) | ① `TASK-060.md:7-8` 헤더 `마지막 갱신일: 2026-12-22`, `다음 액션: S2 브랜치 CI 초록 → develop 머지`가 S2b·S2c 이전 구버전. ② `TASK-060.md:156`에서 별도 실행 집합(`stalls-default.txt` 159회 중 157회와 `sockets.txt` 204회 중 199회)이 한 문장으로 이어지고 `tcp-stall` 65회 중 수신측 소진 확인이 15회뿐이라는 단서(`report.md:114`)가 생략됨. ③ `tests/throughput/Cargo.toml:16-17` 주석이 여전히 `Linux only (the harness is Tier 1 Linux, other targets get a stub binary)`로 Windows 지원(`main.rs:4-5, 53`)과 불일치 | `TASK-060.md` 헤더를 S2c 현행으로 갱신하고 `:156`에 별도 실행·`15/65` 단서를 보강하며, `tests/throughput/Cargo.toml:16-17` 주석을 Linux/Windows 네트워크 모드 지원에 맞게 맞춘다 | 수용 — 조치 확인 (§6, `4b9cbf48`·`a1cb1476`) | Resolved |

### RV-457 — `crates/dot-logger-client/README.md` 「Choosing the receive window」 계산식·표·실행 시간 불일치

**[리뷰어]** [crates/dot-logger-client/README.md:86-96](../../../crates/dot-logger-client/README.md#L86-L96):
- 공식 `records >= records per second x longest pause in seconds` 바로 아래 표에서 리눅스 `1 to 4 ms`에 `73,500 records/s: 256`을 제시하지만, `73,500 × 0.004 = 294`건(`256 / 73,500 = 3.48 ms`)으로 예시 자체가 공식을 만족하지 못한다.
- 윈도우 행의 `up to about 20 ms` + `10,000 records/s: 256`도 256칸(`25.6 ms`)이면 충분할 것처럼 보이나, [rate.jsonl](../perf_runs/task060-windows-2026-12-23/rate.jsonl) 10,000건/s 창 256건 3/3회 모두 유실(`hole 24`, `26`, `[33, 119, 20]` — 최대 구멍 119건은 256칸 소진 포함 ≥ 37.5 ms 멈춤 함의)이 났고 [stalls-default.txt](../perf_runs/task060-windows-2026-12-23/stalls-default.txt) 손실 길이 최댓값도 `20.5~48.3 ms`다.
- `:94-96`에서 `"In 20 s runs on Linux ... On Windows the same window lost nothing at 5,000 records/s and up to 0.2 % at 10,000."`은 [rate.jsonl](../perf_runs/task060-windows-2026-12-23/rate.jsonl)의 실제 실행 길이(**10 s**, 각 3회)가 빠져 독자가 20 s 실행으로 오독한다.

**[처리담당]** 수용. 표의 마지막 칸을 계산값(73,500건/s × 4 ms ≈ 300건, 10,000건/s × 20 ms = 200건·50 ms = 500건)으로 바꾸고 「계산한 값」이라고 밝혔다. 윈도우 멈춤은 「대개 20 ms까지, 때로 30~50 ms」로, 측정 문장에는 창이 버티는 시간과 실행 길이(20 s·10 s)를 넣었다.

### RV-458 — `rare-stop-report.md` 사건 수·`nonvol`·유실 건수 및 `HubLock` 보유자 선점 오귀속

**[리뷰어]** 요청서 §1.4("자기 조사 결과도 똑같이 의심해 볼 것")에 따라 `rare-stop-report.md`와 저장된 `rare-stop/*.stall`, 로컬 `d2p_3.json`, `hub.rs`를 직접 재대조한 결과 5건의 오류가 확인되었다.
1. `rare-stop/*.stall`의 `SRV` 행(`dt_wall > 0.7 ms`)은 `d2u_1..4` 7건 + `d2p_3` **17건** + `d2p_5` 1건 = **25건**이나, 보고서(`:15, :104`)는 **23건**으로 집계했고 `d2p_3` 표에서 `d2p_3.stall:2`(`t=9.4502s x(7)->S(7) dt_wall=0.921ms`)와 `d2p_3.stall:14`(`t=14.4662s k(7)->u(7) dt_wall=0.736ms`) 2건을 누락했다.
2. 보고서(`:15, :104`)는 실행 중 지점마다 `nr_involuntary_switches`가 +1씩 증가하고 `k->u`의 `dt_cpu`가 `0.004~0.009 ms`라고 적었으나, `d2p_3.stall`에서 직전 `SRV` 행 대비 `nonvol` 변화는 `+0`(L2·L10·L16·L18·L23)과 `+2`(L5)가 섞여 있고, `d2u_2.stall:3`(`k(13)->u(5)`)의 `dt_cpu`는 **`0.011 ms`**다.
3. 보고서(`:51`)의 `d2p_3` 1초 이후 유실 합계 `2,056건`은 계산 오기이며, 실제 8개 구간 합은 **`2,156건`**(`total 2,393 - 첫 1초 237`)이다.
4. 보고서(`:25, :106`)는 `d2p_3`의 `HubLockWait.max = 3,372.1 µs`·`ServerChunk.max = 3,410.6 µs`를 「`HubLock` 보유 중 선점」으로 해석했으나, [hub.rs:432-433](../../../crates/dot-logger/src/adapters/remote/hub.rs#L432-L433)·[hub.rs:1402-1416](../../../crates/dot-logger/src/adapters/remote/hub.rs#L1402-L1416)에서 `ServerChunk`는 `self.shared.ledger()?`(즉 `HubLockWait`)를 먼저 감싸고 `HubLockHold`는 락 획득 뒤에 시작한다. `d2p_3.json` 실측 `HubLockHold.max`는 **73.1 µs**에 불과하므로 3.37 ms 지연은 락 보유 중 선점이 아니라 **락 획득 대기(`HubLockWait`) 구간**의 오프-CPU 선점이다.
5. 부수 오기: `:59` CPU 6 `CLI` 10회 범위 `1.7~3.6 ms` → `d2p_3.stall.cli:26-36` 실측 `1.120~3.608 ms`; `:73` `diag2 client` → 원문 `diag2(p=1106409,...)`; `:15` `off_cpu ≈ dt_wall`은 `win_wall` 기준이므로 `d2p_3.stall:2`(`dt_wall 0.921 ms`, `off_cpu 1.449 ms`) 등에서 차이가 난다.

**[처리담당]** 수용. 25건, 유실 2,156건, 비자발적 전환 0~2회 증가, `dt_cpu` 0.011 ms, 「락을 기다리던 구간」, CLI 1.1~3.6 ms, `off_cpu`의 기준 차이를 고쳤다.

### RV-459 — `task060-windows-2026-12-23/direction.py` 음수 바이트 오집계 및 `report.md` 미고지

**[리뷰어]** [direction.py:24-25](../../../.cowork/05_verification/perf_runs/task060-windows-2026-12-23/direction.py#L24-L25):
```python
d, u = int(cum["w"][a] - cum["i"][a]), int(cum["o"][a] - cum["r"][a])
table[("server->client data " + ("under way" if d else "all read"), ...)] += 1
```
[direction.txt:3](../perf_runs/task060-windows-2026-12-23/direction.txt#L3)(`watch-73500-256-r2a1.trace`, `min = -7,060,216`)와 [direction.txt:8](../perf_runs/task060-windows-2026-12-23/direction.txt#L8)(`timer-default-73500-256-r4a1.trace`, `min = -1,492,538`)에서 `d`가 큰 음수로 내려간 사건이 존재한다. 파이썬의 `if d`는 음수도 참으로 평가하므로 이 이상값들이 `"server->client data under way"`에 합산되며, [report.md:110-115](../perf_runs/task060-windows-2026-12-23/report.md#L110-L115) 분류 표는 이 점을 고지하지 않는다.

**[처리담당]** 수용. 음수를 따로 세도록 스크립트를 고치고, 표가 근사라는 것과 잘못 들어간 최대 건수(18·24번)를 적었다. 원본 추적이 측정 PC에만 있어 다시 집계하지는 않았다.

### RV-460 — `task060-windows-2026-12-23/report.md` `timeBeginPeriod(1)` 표 출처 혼합 및 `1 ms` 중앙값 범위 오기

**[리뷰어]** [report.md:123-125](../perf_runs/task060-windows-2026-12-23/report.md#L123-L125):
- `유실 합계(5회)` 행은 [timer.jsonl](../perf_runs/task060-windows-2026-12-23/timer.jsonl)의 `gap_records`(`52,273·20,521·36,717·22,904·26,941` / `19,431·12,758·15,032·16,253·18,224`)를 썼으나, 바로 아래 `유실이 난 횟수(5회)` 행은 `timer.jsonl`의 `gap_events`(`50·22·32·29·33` / `41·24·31·35·34`)가 아니라 [stalls-default.txt](../perf_runs/task060-windows-2026-12-23/stalls-default.txt)·[stalls-1ms.txt](../perf_runs/task060-windows-2026-12-23/stalls-1ms.txt)의 트레이스 `losses`(`47·22·32·28·30` / `37·19·30·31·31`)를 출처 구분 없이 섞어 놓았다.
- `함께 잠든 시간 중앙값(회차별)` 행에 `기본 8.7 ~ 12.3 ms` / `1 ms 4.1 ms`가 적혀 있으나, 커밋된 `stalls-1ms.txt`의 `server: silences > 1 ms` 5회 중앙값은 `4.42, 4.16, 4.09, 4.19, 4.18 ms`(범위 `4.1 ~ 4.4 ms`, 기본 `8.77 ~ 12.31 ms`)이며, 별도 스크립트로 잰 "함께 잠든 시간" 회차별 중앙값 원자료는 커밋되어 있지 않다.

**[처리담당]** 수용. 두 행 모두 `timer.jsonl` 값으로 맞추고, 중앙값 행은 `stalls-*.txt`의 서버 값(8.8~12.3 / 4.1~4.4 ms)과 출처로 바꿨다.

### RV-461 — `rare-stop-report.md` 미커밋 원자료 인용 및 로컬 절대 경로 잔존

**[리뷰어]** [rare-stop-report.md:4, 6, 32, 76, 77, 81, 113](../perf_runs/task060-s2b-2026-12-23/rare-stop-report.md#L4)가 `/data/build/rev-rare-stop/runs/`의 `scan_1..5`, `pin_1..4`, `fix_unpin_1..2`, `fix_pin_1..2`, `d2p_*.json`, `d2u_*.json` 및 `/data/build/rev-rare-stop/ROOT.md`(문법 오류로 미사용)를 인용하지만, 저장소에는 `rare-stop/*.stall*`과 `probe_*.txt`만 커밋되어 있고 로컬 절대 경로가 그대로 남아 있다. 저장소 커밋 자료와 측정 PC 잔류 자료의 경계를 밝히고 로컬 경로·미사용 `ROOT.md` 인용을 정리할 필요가 있다.

**[처리담당]** 수용. 저장소에 있는 자료와 측정 PC에만 있는 자료를 나눠 적고, 로컬 절대 경로와 `ROOT.md` 인용을 지웠다.

### RV-462 — `crates/dot-logger-client/README.md` 옵션 파일 테이블 위치 및 `ring` 예외 보강

**[리뷰어]** [crates/dot-logger-client/README.md:108-112](../../../crates/dot-logger-client/README.md#L108-L112)는 `window = { records = 256, bytes = 1048576 }`만 단독으로 보여 주어 `[[output]]` (`kind = "network"`) 아래 항목임이 드러나지 않으며([config_file.rs:783, 1018-1028](../../../crates/dot-logger/src/logger/config_file.rs#L783)), `ring`을 별도로 지정한 경우 copy ring이 `window`를 따라가지 않는 예외([output.rs:288](../../../crates/dot-logger/src/logger/output.rs#L288))가 빠져 있다.

**[처리담당]** 수용. 옵션 파일 예에 표 머리와 `kind`를 넣고, `ring`을 따로 정하면 복사 ring은 따라가지 않는다고 적었다.

### RV-463 — `TASK-060.md` 헤더·윈도우 요약 단서 및 `tests/throughput/Cargo.toml` 주석 정합성

**[리뷰어]**
1. [TASK-060.md:7-8](../../04_implementation/tasks/TASK-060.md#L7-L8) 헤더의 `마지막 갱신일: 2026-12-22`, `다음 액션: S2 브랜치 CI 초록 → develop 머지`가 S2b·S2c(2026-12-23) 이전 상태로 남아 있다.
2. [TASK-060.md:156](../../04_implementation/tasks/TASK-060.md#L156)에서 서로 다른 실행(`stalls-default.txt` 159회 중 157회와 `sockets.txt` 204회 중 199회)이 한 문장으로 이어지고, `tcp-stall` 65회 중 수신측 소진이 확인된 것은 15회뿐이라는 `report.md:114`의 핵심 단서가 생략되어 있다.
3. [tests/throughput/Cargo.toml:16-17](../../../tests/throughput/Cargo.toml#L16-L17) 주석이 `Linux only (the harness is Tier 1 Linux, other targets get a stub binary)`로 남아 이번 Windows 네트워크 모드 지원([main.rs:4-5, 53](../../../tests/throughput/src/main.rs#L4-L5))과 어긋난다.

**[처리담당]** 수용. Task 머리, 별도 실행 구분, 15/65 단서, `Cargo.toml` 주석을 고쳤다. 후속 의견 1(출처 표시)과 2(윈도우에서 디렉터리 거절 시험)도 반영했다.

### 후속 의견 (지적 외 참고)

1. [task060-windows-2026-12-23/report.md:63-64](../perf_runs/task060-windows-2026-12-23/report.md#L63-L64)의 `ClientAckQueue`(18.4~21.8 ms)·`ClientAckRpc`(18.6~24.8 ms)·`ClientFrame`(0.2 ms) 수치는 커밋된 `runs.jsonl`에 수록되어 있지 않다(1 GB `.trace` 원본 미커밋은 `:142`에 명시).
2. [tests/throughput/src/safety.rs:139](../../../tests/throughput/src/safety.rs#L139)가 `#[cfg(all(test, target_os = "linux"))]`로 제한되어 Windows에서는 `safety::check`가 파일 모드를 거절한다는 단위 시험이 실행되지 않는다. `#[cfg(all(test, not(target_os = "linux")))]` 시험 1개를 두면 Windows CI에서도 거절 계약을 직접 검증할 수 있다.

## 5. 독립 검증 근거 및 미실행 경계

- **실행·통과한 검증 (`flock /tmp/dot-logger-measure.lock`, Linux `7.0.0-44-realtime`, `x86_64`, `0c4cfab8`, 2026-12-23 21:43~21:45 KST):**
  - `cargo fmt --check` (1.96.0) — exit 0
  - `cargo clippy --workspace --all-targets --all-features -- -D warnings` (1.96.0) — exit 0
  - `cargo test -p dot-logger-client --all-features` (1.96.0) — **121 passed, 0 failed, 1 ignored** (신규 `a_larger_window_admits_what_the_default_refuses` 포함)
  - `cargo test -p dot-logger --test tc_015_network_output --test tc_015_config_file --all-features` (1.96.0) — **45 passed, 0 failed, 0 ignored**
  - `cargo test -p dot-logger-throughput` (1.96.0) — **25 passed, 0 failed, 0 ignored** (리눅스 `safety` 4건 포함)
  - `RUSTDOCFLAGS="-D warnings" cargo doc -p dot-logger -p dot-logger-client --all-features --no-deps` (1.96.0) — exit 0
  - `cargo +1.85.0 test -p dot-logger-client --test tc_015_network --all-features` (MSRV 1.85.0) — **17 passed, 0 failed, 0 ignored**
  - `cargo +1.85.0 test -p dot-logger-throughput` (MSRV 1.85.0) — **25 passed, 0 failed, 0 ignored**
  - 정적 대조: `git diff`·`grep` 되돌림 전수 검사, `hub.rs`·`remote.rs`·`output.rs`·`config_file.rs`·`receiver.rs`·`transport.rs` 코드 대조, `default-window-256.jsonl`·`rare-stop/*.stall*`·`d2p_3.json`·`task060-windows-2026-12-23/` (`runs.jsonl`·`rate.jsonl`·`timer.jsonl`·`sockets.txt`·`tcp-stall.txt`·`direction.py`/`direction.txt`·`stalls-*.txt`·`wake.txt`) 전수 재계산 및 위생 검사(사용자명·PC명·이메일·토큰 0건, 단 로컬 경로 RV-461 별도 지적).
- **미실행 검증:** Windows·macOS 실제 빌드/시험 실행(브랜치 CI 몫), Miri(CI 몫), 전체 feature 조합 행렬(23종), 1 GB 미커밋 윈도우 `.trace` 원본 재분석, 윈도우 20,000건/s+ 큰 창 실측, root 커널 스케줄러 트레이스.

## 6. 1차 재확인 (2026-12-23)

- **검토 범위:** `git diff 287d7002..a1cb1476` (`4b9cbf48` 문서·하네스, `a1cb1476` 기록·보고서).
- **항목별 확인:**
  - **RV-457 (`4b9cbf48`):** [crates/dot-logger-client/README.md:88-98](../../../crates/dot-logger-client/README.md#L88-L98) 표의 마지막 열을 계산값(`300 at 73,500 records/s`, `200 at 10,000 records/s, 500 for the long ones`)으로 공식과 일치시켰고, 윈도우 멈춤 꼬리(`mostly up to 20 ms, sometimes 30 to 50 ms`)와 측정 실행 길이(`20 s`·`10 s`) 및 창 지속 시간(`3.5 ms`·`51 ms`·`26 ms`)을 명확히 표기함 — **Resolved**.
  - **RV-458 (`a1cb1476`):** [rare-stop-report.md](../perf_runs/task060-s2b-2026-12-23/rare-stop-report.md)의 본문 핵심 5항목(25건, `dt_cpu = 0.004~0.011 ms`, `nonvol` 0~2회, `off_cpu` 기준 차이, `HubLockHold` 최대 `0.073 ms` vs `HubLockWait` 대기 구간, CLI `1.1~3.6 ms`, `diag2`, `:51` `2,156건`)은 모두 원자료와 맞게 정정됨. 단, **[:50](../perf_runs/task060-s2b-2026-12-23/rare-stop-report.md#L50) 소제목에 `8개 late hole(2,056건)` 1곳이 그대로 남아 바로 아래 `:51`의 `late_holes=8건(2,156건)`과 모순**됨 — **In Progress (잔여 1줄, P3 상당)**.
  - **RV-459 (`a1cb1476`):** [direction.py:27](../perf_runs/task060-windows-2026-12-23/direction.py#L27)에서 `d > 0` / `d == 0` / `unknown (negative)` 분기 반영, [report.md:117](../perf_runs/task060-windows-2026-12-23/report.md#L117)에 근사 고지 및 `r4a1`(최대 18번: `17+1`)·`r2a1`(최대 24번: `3+21`) 상한 정확히 기재됨 — **Resolved**.
  - **RV-460 (`a1cb1476`):** [report.md:125-127](../perf_runs/task060-windows-2026-12-23/report.md#L125-L127)의 유실 합계·Gap 횟수를 모두 `timer.jsonl`(`50·22·32·29·33` / `41·24·31·35·34`)로 통일하고, 중앙값 행을 `stalls-*.txt` 서버 값(`8.8 ~ 12.3 ms` / `4.1 ~ 4.4 ms`)과 출처로 정정함 — **Resolved**.
  - **RV-461 (`a1cb1476`):** [rare-stop-report.md](../perf_runs/task060-s2b-2026-12-23/rare-stop-report.md)에서 `/data/build/...` 및 `ROOT.md` 인용 전부 제거, 저장소(`rare-stop/`)와 측정 PC 자료 경계 명시 확인 — **Resolved**.
  - **RV-462 (`4b9cbf48`):** [crates/dot-logger-client/README.md:109-122](../../../crates/dot-logger-client/README.md#L109-L122)에 `[[output]]`·`kind = "network"`·`bind = "127.0.0.1:0"`([config_file.rs:777, 987](../../../crates/dot-logger/src/logger/config_file.rs#L777) 필수 키 일치)·`window` 전체 예시 및 `ring` 별도 지정 예외 반영 — **Resolved**.
  - **RV-463 (`4b9cbf48`·`a1cb1476`) 및 후속 의견 1·2:** [TASK-060.md:9-10, 156](../../04_implementation/tasks/TASK-060.md#L9-L10) 헤더 갱신·별도 실행 4회(204회 중 199회)·`15/65` 단서, [tests/throughput/Cargo.toml:16-17](../../../tests/throughput/Cargo.toml#L16-L17) 주석, [report.md:64](../perf_runs/task060-windows-2026-12-23/report.md#L64) `Client*` 출처, [tests/throughput/src/safety.rs:193-202](../../../tests/throughput/src/safety.rs#L193-L202) 비-리눅스 `every_directory_is_refused` 시험 모두 반영 확인 — **Resolved**.
- **재확인 검증 (`flock /tmp/dot-logger-measure.lock`, `a1cb1476`, 2026-12-23 21:54 KST):** 1.96.0 `cargo fmt --check`, `cargo clippy --workspace --all-targets --all-features -- -D warnings`, `cargo test -p dot-logger-throughput`(**25 passed, 0 failed**), `cargo test -p dot-logger-client --test tc_015_network --all-features`(**17 passed, 0 failed**), `RUSTDOCFLAGS="-D warnings" cargo doc -p dot-logger -p dot-logger-client --all-features --no-deps`, MSRV 1.85.0 `cargo +1.85.0 test -p dot-logger-throughput`(**25 passed, 0 failed**) 모두 exit 0.
- **미실행:** Windows·macOS 실제 빌드/시험(`safety.rs` `other_target_tests` 포함, 브랜치 CI 몫), Miri(CI 몫).
- **1차 재확인 판정:** **Conditional** — 잔여 1건(RV-458 `rare-stop-report.md:50` 소제목 `2,056건` → `2,156건`, P3 상당), 신규 0건.

## 7. 2차 재확인 (2026-12-23)

- **검토 범위:** `git diff 2d4a815b..b35c2955` (문서 2파일 수정: `rare-stop-report.md`, `TASK-060.md`).
- **확인 내역:**
  - **RV-458 (`b35c2955`):** [rare-stop-report.md:50](../perf_runs/task060-s2b-2026-12-23/rare-stop-report.md#L50) 소제목의 `2,056건` → `2,156건` 정정 및 `:16, :50, :105`의 1 ms 초과 15건 / 0.7 ms 초과 17건 기준 명시, [TASK-060.md:144](../../04_implementation/tasks/TASK-060.md#L144)의 `0.7 ms 넘는 멈춤 25건(rare-stop/*.stall) 모두 멈춘 시간의 대부분이 CPU를 받지 못한 시간` 정리 모두 확인 — **Resolved**.
- **검증:** 코드 변경 없음(직전 `a1cb1476`의 1.96.0·MSRV 1.85.0 빌드·시험 결과 유효). 미실행 범위는 §6과 동일(Windows·macOS 실제 빌드/시험·Miri는 브랜치 CI 몫).
- **2차 재확인 판정:** **Pass** (신규·잔여 P1 0건, P2 0건, P3 0건). 상태를 `Resolved`로 전환.
