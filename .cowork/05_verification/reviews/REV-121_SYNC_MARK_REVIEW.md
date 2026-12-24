# REV-121 — 동기화 표시 충돌 수정 및 SSD·README 처리량 재측정 독립 리뷰

| 항목 | 내용 |
|---|---|
| 일자 / 리뷰어 | 2026-12-25 / Antigravity (독립 리뷰 전용 세션 `98cdd0cb`, `orca_session_id:98cdd0cb-a5ef-42f0-aefe-4472b8b43958`) |
| 대상 | [요청서](REV-121_REQUEST.md), 브랜치 `feature/sync-mark-collision`, 기준 `git diff f59dae0c..c2e7d265` (최초 `f59dae0c..54106ac4`, 1차 재확인 `70494723..ce8952cc`, 2차 추가 확인 `32baa152..ddd13a18`, 3차 재확인 `c706733f..c2e7d265` — 코드·시험·문서 `7030d326`, Miri 이력 보관 수정 `49595498`, 기록 `c2e7d265`), [completion/mod.rs](../../../crates/dot-logger/src/completion/mod.rs), [control/mod.rs](../../../crates/dot-logger/src/control/mod.rs), [control/tests.rs](../../../crates/dot-logger/src/control/tests.rs), [tc_004_storage.rs](../../../crates/dot-logger/tests/tc_004_storage.rs), [tc_015_network_output.rs](../../../crates/dot-logger/tests/tc_015_network_output.rs), [tc_015_network.rs](../../../crates/dot-logger-client/tests/tc_015_network.rs), [tc_015_wire_compat.rs](../../../crates/dot-logger-client/tests/tc_015_wire_compat.rs), [logger/tests.rs](../../../crates/dot-logger/src/logger/tests.rs), [network.rs](../../../crates/dot-logger/src/logger/network.rs), [observer.rs](../../../crates/dot-logger/src/routing/observer.rs), [loss_file.rs](../../../crates/dot-logger/src/logger/loss_file.rs), [tests/network-heap/src/tests.rs](../../../tests/network-heap/src/tests.rs), [README.md](../../../README.md), [CHANGELOG.md](../../../CHANGELOG.md), [release_note.md](../../07_delivery/release_note.md), [EV-189](../verification_evidence.md#ev-189)·[EV-190](../verification_evidence.md#ev-190)·[EV-191](../verification_evidence.md#ev-191), [perf_runs/record-cost-ssd-2026-12-25/](../perf_runs/record-cost-ssd-2026-12-25/report.md), [perf_runs/record-cost-readme-2026-12-25/](../perf_runs/record-cost-readme-2026-12-25/report.md) |
| 종합 판정 | 최초 Conditional (P1 0, P2 5, P3 4) → 1차 Pass → 2차 추가 확인 Conditional (신규 P1 0, P2 2, P3 2) → **3차 재확인 Pass** (신규·잔여 0건) |
| 상태 | **Resolved** (2026-12-25, 3차 재확인 Pass) |

## 1. 요약정리

**P1 결함은 0건이다.** `ControlOwner::poll`의 훑기 좌표 변환 `physical = producer * window + (start + offset) % window`은 임의의 `window >= 1`(2의 거듭제곱 여부 무관)에서 `[0, window)` 전단사이며, `target.start`는 `offset == 0`에서만 기록되어 `work_per_poll` 분할·`offset > 0` `Busy` 중단·재개 구간에 유지된다(`offset == 0`에서 `Busy`로 재시작해도 새 `start`로 `window` 칸 전체를 1회씩 방문). `SyncSlot::claim`(`AcqRel`) / `SlotPublication::drop`(`Release`)이 스레드 간 `target.start`·`cursor`의 `Relaxed` 접근에 happens-before를 제공하고, 64비트 기준 `SyncTarget` 크기는 기존 패딩에 들어가 16 B 불변(예약 바이트 변동 없음)이다. 실시간 경로(`reserve`·`try_record_*`)와 종료·비상 경로의 변경은 없으며, `Completion::reserve`와 `EMPTY | TERMINAL` 칸 잠금으로 충돌하는 다른 경로도 전수 점검 결과 없다. Linux 워크스페이스 전체 검사(`cargo fmt --check`, `cargo clippy --all-targets --all-features -- -D warnings`, `cargo test --workspace --all-features`) **1,133 Pass(실패 0, ignored 5)** 통과를 직접 확인했다.

다만 **① `Completion::sweep_start`가 `state.important_reserve` 활주로(`completion/mod.rs:820-844`)를 건너뛰지 않고 `1 < window < 256`에서 `window / 256 == 0`이 되어 바로 다음 칸을 잡는 결함(`RV-501`, P2)**, **② 새 회귀 시험이 `poll` 중 실제 생산자 쓰기·`important_reserve` 충돌·다중 생산자·`Busy` 재개를 검증하지 못하고 `WHILE_REPORTING` 정리에 `Drop` 가드가 없는 점(`RV-502`, P2)**, **③ README 343행의 `at most 0.34 cores`가 표 첫 열 4 KiB 이하 최대(`0.326` → `0.33`)가 아니라 1건 유실 실패 행(`confirm.jsonl #7`, `0.3435`)에서 온 수치 불일치(`RV-503`, P2)**, **④ `EV-191` 미확인 항목에서 `파일과 함께 쓸 때의 256 B`가 이전 값(2026-12-23)임을 누락한 점(`RV-504`, P2)**, **⑤ SSD 보고서의 5분 안정성 2건 원자료 미보존 표기 누락 및 `refusals.txt` 실행 메타데이터 부재(`RV-505`, P2)** 총 **P2 5건**과 **P3 4건**(`RV-506`~`RV-509`)을 지적한다.

| 확인 항목(요청서 §1) | 독립 결과 |
|---|---|
| §1.1 `sweep_start`·`poll` 완주·동시성·예약 | **핵심 안전, `important_reserve`·작은 창 경계 보완 필요(RV-501).** `(start + offset) % window` 전단사, `work_per_poll`·`Busy`·종료·비상 경로 완주, `SyncSlot::claim`/`SlotPublication` 동기화, 64비트 `SyncTarget` 16 B 불변 확인. 단 `PrioritizeImportant` 기본 모드에서 `important_slots >= window / 256`(기본 창 32,768에서는 128 이상)이면 매 동기화마다 일반 기록 활주로 안에서 시작해 `Busy` 거절이 발생하고, `1 < window < 256`이면 `window / 256 == 0`으로 다음 칸을 바로 잡음. |
| §1.2 새 시험의 검출력·격리 | **보완 필요(RV-502).** `control/tests.rs` 시험이 `poll` 중 기록을 쓰지 않아 `accepted`가 고정되고(`offset > 0`마다 `sweep_start` 재기록 결함 미검출), `WHILE_REPORTING` 안에서 실제 `reserve()`를 호출하지 않으며, 다중 생산자·`Busy` 재개·패닉 시 `Drop` 가드 누락. |
| §1.3 같은 원인의 다른 경로 | **이상 없음.** `completion/mod.rs`·`capture/mod.rs`·`routing/mod.rs`·`control/mod.rs` 전수 확인 결과 `EMPTY | TERMINAL` 칸을 `UPDATING`으로 잠가 `reserve()`와 충돌할 수 있는 다른 경로 없음(`observe`/`poll`/`query`는 읽기 전용, `reconcile`은 `ACTIVE -> UPDATING`만 CAS, `apply_dispatch`/`report_at(Written)`은 생산자 뒤에서 동작). |
| §1.4 SSD·5분·README 수치와 원자료 | **보완 필요(RV-503~507).** SSD `runs.jsonl`(24행, 쓰기 12.22 GB), `refusals.txt`, README `confirm*.jsonl`·`target.jsonl`·`throughput-sweep-*.jsonl`·`ab.jsonl`·`device-writes.txt`(5.21 GB) 주요 수치는 일치. 단 README `0.34 cores` 오기(`RV-503`), `EV-191` `256 B` 이전 값 누락(`RV-504`), 5분 안정성 원자료 미보존·`refusals.txt` 메타데이터 누락(`RV-505`), `CHANGELOG`/`README`/`K12` 조건·표현 과장 보강(`RV-506`, `RV-507`). |
| §1.5 스크립트·원자료 위생 | **보완 필요(RV-508, RV-509).** 개인정보·절대 홈 노출 없음. 단 0바이트 `stage-*.txt` 18개 커밋, `device-writes.txt` 뒤 6행 라벨 중복(`w512-` 접두사 누락), `run*.sh`/`ab.py`/`ssd.py` 종료 정리 `trap`·`returncode` 검사·바이너리 해시 기록 누락. |

### 검증 경계 (확인한 것 vs 확인하지 않은 것)

- **직접 실행 확인:** `flock /tmp/dot-logger-measure.lock` 아래 Linux(x86-64, `7.0.0-44-realtime`)에서 `cargo fmt --check`, `cargo clippy --all-targets --all-features -- -D warnings`, `cargo test --workspace --all-features` 실행 → **1,133 Pass, 0 failed, 5 ignored** (`marking_synced_records_stays_clear_of_the_slot_the_producer_needs_next` 포함). Python 스크립트로 SSD `runs.jsonl`·`refusals.txt` 및 README `confirm.jsonl`·`confirm-w512.jsonl`·`target.jsonl`·`ab.jsonl`·`device-writes.txt`·`stage-*.txt` 원자료 직접 재계산.
- **정적 확인만 수행(미실행):** MSRV 1.85 빌드, Miri, macOS/Windows 타깃, `refusals.patch` 적용 및 `/data/db`·tmpfs 실측 재현(하드웨어 측정·`/data/db` 쓰기 금지 규칙).

## 2. 파일 변경표

| 구분 | 파일 | 내용 |
|---|---|---|
| 생성 | 이 리뷰 문서 | REV-121 독립 리뷰 판정 및 코드·시험·원자료·문서 감사 근거 |
| 수정 | [project_state.md](../../06_evolution/project_state.md) | 미처리 리뷰 및 코드리뷰 현황에 REV-121 Open 등록(세션 `98cdd0cb`) |
| 검토 | [completion/mod.rs](../../../crates/dot-logger/src/completion/mod.rs), [control/mod.rs](../../../crates/dot-logger/src/control/mod.rs), [control/tests.rs](../../../crates/dot-logger/src/control/tests.rs) | `e0672651` `Completion::sweep_start`, `SyncTarget::start`, `ControlOwner::poll`, `WHILE_REPORTING` 훅 및 회귀 시험 |
| 검토 | [README.md](../../../README.md), [CHANGELOG.md](../../../CHANGELOG.md), [release_note.md](../../07_delivery/release_note.md), [verification_evidence.md](../verification_evidence.md) | `54106ac4` 네트워크 처리량 표·각주·본문, CHANGELOG Performance/Fixed, K12, EV-190·EV-191 |
| 검토 | [perf_runs/record-cost-ssd-2026-12-25/](../perf_runs/record-cost-ssd-2026-12-25/), [perf_runs/record-cost-readme-2026-12-25/](../perf_runs/record-cost-readme-2026-12-25/) | SSD·5분·거절 진단 보고서/원자료/패치/스크립트 및 README 재측정 보고서/원자료/스크립트(62파일 diff 전수) |

## 3. 클래스(타입) 변경표

공개 API 시그니처 변경 없음(신규 필드·메서드·테스트 훅은 모두 비공개 또는 `pub(crate)`).

| 소속 파일 | 타입·함수 | 변경 내용 |
|---|---|---|
| [completion/mod.rs](../../../crates/dot-logger/src/completion/mod.rs) | `Completion::sweep_start` | `accepted` 기준 `(accepted % window + 1 + window / 256) % window` 물리 시작 칸 계산 (`pub(crate)`) |
| [completion/mod.rs](../../../crates/dot-logger/src/completion/mod.rs) | `WHILE_REPORTING` (`#[cfg(test)]`) | `report_at`가 슬롯을 `UPDATING`으로 잡은 구간에 호출되는 스레드 로컬 테스트 훅 추가 |
| [control/mod.rs](../../../crates/dot-logger/src/control/mod.rs) | `SyncTarget::start` (`AtomicU32`) | 생산자별 훑기 시작 물리 칸 저장(64비트 패딩 활용, 16 B 불변) |
| [control/mod.rs](../../../crates/dot-logger/src/control/mod.rs) | `ControlOwner::poll` | `offset == 0`에서 `sweep_start(producer)`를 `target.start`에 저장하고 `(start + offset) % window`로 물리 슬롯 조회 |

## 4. 리뷰 포인트

| ID | 중요도 | 위치·계약 | 문제 | 처리 제안 | 처리담당 판정 | 상태 |
|---|---|---|---|---|---|---|
| RV-501 | P2 | [completion/mod.rs:780-787, 820-844](../../../crates/dot-logger/src/completion/mod.rs#L780-L787) | `sweep_start`가 ① `state.important_reserve` 활주로를 건너뛰지 않아 `PrioritizeImportant`(기본 `Logger`)에서 `important_slots >= window / 256`(기본 창 32,768에서는 `128` 이상)이면 매 동기화마다 일반 기록이 확인하는 활주로(`index + 1 ..= index + important_reserve`) 안쪽 칸을 잡아 즉시 `Busy` 거절을 유발하고, ② `1 < window < 256`에서 `window / 256 == 0`이 되어 바로 다음 칸 `(accepted + 1) % window`에서 시작한다 | `reserve = (state.important_reserve as u64).min(window - 1)`와 `lead = (window / 256).max(1).min(window.saturating_sub(1 + reserve))`를 함께 건너뛰어 `(accepted % window + 1 + reserve + lead) % window`에서 시작하도록 보강하고, `important_reserve > 0` 및 작은 창 경계 시험을 추가한다 | 수용·처리 | Resolved |
| RV-502 | P2 | [control/tests.rs:435-505](../../../crates/dot-logger/src/control/tests.rs#L435-L505), [completion/mod.rs:522-527, 1202-1205](../../../crates/dot-logger/src/completion/mod.rs#L522-L527) | ① 새 시험이 `control.poll()` 루프 중 실제 기록을 쓰지 않아 `accepted`가 고정되어, 매 `poll`마다 `sweep_start`를 재계산해 슬롯을 건너뛰는 결함을 잡지 못한다. ② `WHILE_REPORTING` 훅 안에서 실제 `try_record_small`을 호출하지 않아 `reserve()`·`important_reserve` 충돌을 검증하지 않는다. ③ 다중 생산자(`producers > 1`)·`Busy` 재개 경로 시험이 없고, ④ `WHILE_REPORTING` 정리에 `Drop` 가드가 없어 패닉 시 후속 시험으로 누수된다 | `WHILE_REPORTING`에 `Drop` 가드를 도입하고, 훅·`poll` 사이에서 실제 생산자 쓰기(`try_record_small`)가 거절되지 않으며 모든 대상 기록이 1회씩 마킹됨을 검증한다. `important_reserve > 0`·다중 생산자·`Busy` 재개 케이스를 보강한다 | 수용·처리 | Resolved |
| RV-503 | P2 | [README.md:343](../../../README.md#L343), [confirm.jsonl](../perf_runs/record-cost-readme-2026-12-25/confirm.jsonl) | `README.md:343`이 `"used at most 0.34 cores at the rates in the first column up to 4 KiB"`라고 적었으나, `confirm.jsonl` 원자료에서 첫 열 4 KiB 이하 무손실 3행의 `dot-logger-remo` CPU는 64 B `0.264`(#9), 256 B `0.326`(#3), 4 KiB `0.261`(#2)로 최대 **`0.33`코어**다. `0.34`는 1건 유실 실패 행인 `h6 k=14.57`(#7, `0.3435`)에서 온 값이며 표에 실린 `h6`는 2026-12-23 값(`k=8.75`, `0.36`코어)이다 | 실제 첫 열 4 KiB 이하 무손실 상한 **`0.33 cores`**로 정정한다(또는 `h6`까지 포함할 경우 2026-12-23 기준 `0.36 cores`와 시점 차이를 명시한다) | 수용·처리 | Resolved |
| RV-504 | P2 | [verification_evidence.md:3116](../verification_evidence.md#L3116), [README.md:320, 329](../../../README.md#L320), [record-cost-readme/report.md:18](../perf_runs/record-cost-readme-2026-12-25/report.md#L18) | `EV-191` 미확인 줄이 `"파일과 함께 쓸 때의 4 KiB·64 KiB는 이전 값이다"`만 적어 **`256 B`**를 빠뜨렸다. 실제 README 표의 `file-net 256 B`(47,500 rec/s)도 2026-12-23 이전 값이며 2026-12-25 재측정은 51,562/s에서 25건 유실 후 쓰기 상한(5 GB)으로 중단됐다 | `EV-191` 미확인 줄에 `256 B`를 포함해 `"파일과 함께 쓸 때의 256 B·4 KiB·64 KiB는 이전 값이다"`(256 B는 쓰기 상한으로 미완료)로 정정한다 | 수용·처리 | Resolved |
| RV-505 | P2 | [record-cost-ssd/report.md:42-48](../perf_runs/record-cost-ssd-2026-12-25/report.md#L42-L48), [refusals.txt](../perf_runs/record-cost-ssd-2026-12-25/refusals.txt) | ① SSD 보고서의 5분 안정성 2건(256 B 100만 건/s 300 s 거절 152건·RSS, h6 10만 건/s 300 s·RSS)을 뒷받침하는 원자료 파일이 저장소에 전혀 없고 미보존 표기도 없다. ② `refusals.txt`에 실행 시각, 커밋 해시(둘째 묶음 `e0672651` 등), 바이너리 SHA-256, 실행 명령줄이 빠져 재현 추적이 끊긴다 | 5분 원자료가 남아 있으면 커밋하고, 없으면 `report.md`·`EV-191`에 「당시 관찰값(원자료 미보존)」을 명시한다. `refusals.txt` 상단에 실행 시각·기준/수정 커밋·명령 요약(또는 원자료 미보관 경계)을 보강한다 | 수용·처리 | Resolved |
| RV-506 | P3 | [CHANGELOG.md:347-352](../../../CHANGELOG.md#L347-L352), [completion/mod.rs:776-779](../../../crates/dot-logger/src/completion/mod.rs#L776-L779), [EV-190](../verification_evidence.md#ev-190) | `CHANGELOG.md:352`의 `"The marking now starts ahead of the writer and stays there."`와 `completion/mod.rs:778` 주석이 무조건적인 보장으로 읽힌다. ① host가 훑는 중 오래 멈추면 생산자가 따라잡아 부딪칠 수 있고(`EV-190`에 명시), ② `write.sequence`가 거절 시 증가하지 않아 선점 지속 시 연속 거절도 가능하며, ③ `sync_every`가 길어 한 동기화 구간에 창을 넘고 훑기 중 진행이 `window / 256` 미만인 특수 조건에서도 경계가 남는다 | `CHANGELOG.md`·`completion/mod.rs` 문구를 `"starts ahead of the writer so it normally finishes before the writer wraps around"` 수준으로 완화해 `EV-190`의 남는 제약과 일치시킨다 | 수용·처리 | Resolved |
| RV-507 | P3 | [README.md:326, 348-349, 361-363](../../../README.md#L326), [CHANGELOG.md:243-245](../../../CHANGELOG.md#L243-L245), [release_note.md:101](../../07_delivery/release_note.md#L101) | 조건·출처 표기 축약이 흩어져 있다: ① `README.md:326` `ab.py` 비교(20 s × 5, `profiling` off; 4 KiB 38k/s는 전 5/5 vs 후 4/5 [16건 유실])의 `profiling` off 조건 생략, ② `:348-349` `15 to 25 %`는 기록 비용 개선 전 바이너리(2026-12-24) 기준임을 미표기, ③ `:361-363` 원자료 폴더 안내에 `task060-s4-max-2026-12-24`(64 KiB file-net) 및 `task060-goal-2026-12-24`(부하 PC) 누락, ④ `CHANGELOG.md:243-245`와 `release_note.md:101` K12 `512칸 332 MB/s`에 `profiling`·루프백·실행 시간 조건 축약 | 각 문장에 핵심 조건(2 s 평균·`profiling` off/on·2026-12-24 이전 바이너리·관련 `perf_runs/` 폴더명)을 한 구절씩 덧붙여 수치 해석 오해를 막는다 | 수용·처리 | Resolved |
| RV-508 | P3 | [record-cost-readme-2026-12-25/stage-*.txt](../perf_runs/record-cost-readme-2026-12-25/), [device-writes.txt:23-28](../perf_runs/record-cost-readme-2026-12-25/device-writes.txt#L23-L28), [run-w512.sh:41](../perf_runs/record-cost-readme-2026-12-25/run-w512.sh#L41) | ① `stage-*.txt` 28개 중 **18개가 0바이트 빈 파일**로 커밋됐다(`REV-117 RV-468`과 같은 위생 문제). ② `run-w512.sh`가 라벨에 `w512-` 접두사를 붙이지 않아 `device-writes.txt:23-28`에 `net-256`, `net-4096`, `net-h6` 등 6개 이름이 앞 구간과 중복된다. ③ 스크립트에 측정 PC 로컬 경로 하드코딩 | 0바이트 `stage-*.txt` 18개를 정리하고(또는 원천 설명), `run-w512.sh` 라벨 접두사와 `device-writes.txt` 주석(또는 구분 표기)을 정리한다 | 수용·처리 | Resolved |
| RV-509 | P3 | [run.sh](../perf_runs/record-cost-readme-2026-12-25/run.sh), [run-w512.sh](../perf_runs/record-cost-readme-2026-12-25/run-w512.sh), [ab.py](../perf_runs/record-cost-readme-2026-12-25/ab.py), [ssd.py](../perf_runs/record-cost-ssd-2026-12-25/ssd.py) | 측정 스크립트 방어 누락: ① `run.sh`·`run-w512.sh`에 `INT`/`TERM`/`EXIT` 정리 `trap`(`setsid` 자식·`/data/db`) 및 `$BIN` SHA-256 기록 누락, ② `run-w512.sh:6` 복붙 오기(`run.sh`), ③ `ab.py`에 `subprocess.run` 반환코드 검사 및 `profiling` 상태 메타데이터 누락, ④ `ssd.py`에 `SIGTERM` 시 `/data/db` 정리 및 NVMe 장치명 파싱(`.split("p")[0]`) 방어 누락 | 스크립트에 `trap` 정리·`returncode` 확인·오타 수정·바이너리 해시 로깅을 보강한다(재측정 불필요) | 수용·처리 | Resolved |

### RV-501 — `Completion::sweep_start`의 `important_reserve` 활주로 및 작은 창(`window < 256`) 경계 미처리

**[리뷰어]** [completion/mod.rs:780-787](../../../crates/dot-logger/src/completion/mod.rs#L780-L787)의 현재 구현:
```rust
u32::try_from((accepted % window + 1 + window / 256) % window).unwrap_or(0)
```
1. **기본 `Logger`(`PrioritizeImportant`) 활주로 충돌:** [completion/mod.rs:820-844](../../../crates/dot-logger/src/completion/mod.rs#L820-L844)에서 `Importance::Normal` 기록을 예약할 때 `reserve()`는 자기 칸 `index`뿐 아니라 뒤따르는 `important_reserve`개 칸(`index + 1 ..= index + important_reserve`)이 모두 `EMPTY | TERMINAL`인지 검사하고, 하나라도 `UPDATING`이면 `CompletionError::Busy`를 반환한다. 따라서 `sweep_start`가 `window / 256`만 건너뛰면, `important_reserve >= window / 256`인 구성(기본 창 `window = 32,768`에서는 `important_slots >= 128`, 예: 소형 슬롯 설정 또는 `window = 256`에서 `important_slots >= 1`)에서 매 동기화 시작점 자체가 일반 기록의 활주로 안에 놓여 오히려 결정적으로 거절을 유발한다.
2. **작은 창 경계(`1 < window < 256`):** 정수 나눗셈 `window / 256 == 0`이 되어 `(accepted % window + 1) % window`, 즉 생산자가 **바로 다음에 쓸 칸**부터 잠그기 시작한다.
3. **수정 제안:** `let reserve = (state.important_reserve as u64).min(window - 1);`을 먼저 건너뛰고, 남는 여유 안에서 `let lead = (window / 256).max(1).min(window.saturating_sub(1 + reserve));`을 더해 `(accepted % window + 1 + reserve + lead) % window`를 반환하면 활주로와 작은 창 경계를 모두 안전하게 피한다(`window == 1` 또는 `reserve == window - 1`인 퇴화 경우에도 `saturating_sub`로 안전).

**[처리담당]** 수용. 다음 칸 + 중요 기록 예약 + 창의 1/256(최소 1칸)을 건너뛴 곳에서 시작한다(`2a58f62e`). 건너뛴 칸은 마지막에 보므로, 훑는 동안 생산자가 그만큼도 나아가지 못하면 만날 수 있다. EV-190 「남는 것」에 적었다.

### RV-502 — 회귀 시험의 동적 쓰기·실제 `reserve()`·다중 생산자·`Busy` 재개 검증 및 훅 정리 가드 부재

**[리뷰어]** [control/tests.rs:435-505](../../../crates/dot-logger/src/control/tests.rs#L435-L505)과 [completion/mod.rs:522-527, 1202-1205](../../../crates/dot-logger/src/completion/mod.rs#L522-L527) 점검 결과:
1. `while !control.sync_snapshot(token, now).unwrap().finished { control.poll(now).unwrap(); }` 구간 동안 생산자가 새 기록을 전혀 쓰지 않아 `producer.accepted`가 384로 고정되어 있다. 이 때문에 `control/mod.rs:564`의 `if offset == 0` 조건을 지우고 매 `poll`마다 `sweep_start`를 다시 불러 `target.start`를 덮어쓰는 결함이 들어가도(실제로는 `accepted`가 전진하며 슬롯을 건너뛰어 누락) 이 시험은 통과한다.
2. `WHILE_REPORTING` 훅이 `receipt.accepted_seq`만 수집하고 실제 `producer.try_record_small(...)`을 호출하지 않아 `Completion::reserve`와 `important_reserve` 활주로 검사가 실제 `UPDATING` 슬롯과 만나는 경로를 전혀 밟지 않는다(RV-501도 이 공백 때문에 잡히지 않았다).
3. `producers == 1`·`Busy` 없는 경로만 다뤄 다중 생산자에서 생산자 1로 넘어갈 때 `offset == 0`으로 새 `start`가 설정되는지, `offset > 0`에서 `Busy` 반환 후 같은 `start`로 이어 완주하는지가 검증되지 않는다.
4. `WHILE_REPORTING.with(|hook| *hook.borrow_mut() = None)`가 `Drop` 가드 없이 시험 끝에 놓여 있어 중간 단언이 패닉하면 같은 스레드의 후속 시험으로 훅이 남는다.

**[처리담당]** 수용. 칸을 잡고 있는 동안 실제로 `try_record_small`을 부르고, 예약 2칸·생산자 2·창 16칸·멈췄다 잇기를 넣고, 훅은 `Drop`으로 치운다(`2a58f62e`). 고치기 전 순서, 첫 고침, 작은 창의 여유 없음, 시작점 다시 읽기, 멈춘 기록 건너뛰기로 망가뜨려 모두 실패하는 것을 확인했다.

### RV-503 — `README.md:343` 서버 스레드 CPU `at most 0.34 cores` 원자료 불일치

**[리뷰어]** [README.md:343](../../../README.md#L343)은 `"the busiest thread of the logger, its server's, used at most 0.34 cores at the rates in the first column up to 4 KiB"`라고 기술한다. 그러나 [confirm.jsonl](../perf_runs/record-cost-readme-2026-12-25/confirm.jsonl)을 직접 집계하면:
- 첫 열 4 KiB 이하 무손실 3행(`dot-logger-remo`, 60 s):
  - `#9` 64 B (68,281 rec/s, lossless): `15,840 ms / 60,000 ms` = **`0.2640`코어**
  - `#3` 256 B (68,750 rec/s, lossless): `19,560 ms / 60,000 ms` = **`0.3260`코어**
  - `#2` 4 KiB (35,943 rec/s, lossless): `15,660 ms / 60,000 ms` = **`0.2610`코어**
  - 따라서 첫 열 4 KiB 이하 상한은 **`0.326` → `0.33 cores`**다.
- `0.34`에 해당하는 `0.3435`코어(`20,610 ms`)는 **1건 유실로 실패해 표에 들어가지 않은 행** `#7`(`h6 k=14.57`)에서 나왔다. 표에 실린 `h6`는 2026-12-23 값(`k=8.75`)이며 당시 `dot-logger-remo`는 `0.359` → `0.36`코어였다.

**[처리담당]** 수용. 0.33코어로 고치고 2026-12-25에 잰 값이라고 적었다.

### RV-504 — `EV-191` 미확인 항목에서 `file-net 256 B` 이전 값 누락

**[리뷰어]** [verification_evidence.md:3116](../verification_evidence.md#L3116)은 `미확인: 파일과 함께 쓸 때의 4 KiB·64 KiB는 이전 값이다`라고 적었으나, [README.md:320, 329](../../../README.md#L320)과 [record-cost-readme/report.md:18](../perf_runs/record-cost-readme-2026-12-25/report.md#L18)에 따르면 `파일과 함께 쓸 때의 256 B`(47,500 rec/s) 역시 2026-12-23 이전 값이며 2026-12-25 재측정은 51,562/s에서 25건 유실 뒤 쓰기 상한(5 GB)에 걸려 확인을 마치지 못했다. `EV-191`만 읽으면 `256 B`는 이번에 새로 확인된 값으로 오독된다.

**[처리담당]** 수용. EV-191에 256 B·4 KiB·64 KiB 모두 이전 값이라고 적고, 256 B를 다시 잰 결과를 덧붙였다.

### RV-505 — 5분 안정성 원자료 미보존 표기 누락 및 `refusals.txt` 실행 메타데이터 부재

**[리뷰어]**
1. [record-cost-ssd/report.md:42-48](../perf_runs/record-cost-ssd-2026-12-25/report.md#L42-L48)은 5분 안정성 2건(256 B 100만 건/s 300 s, 거절 152건, 2억 9,999만 9,848건 완료, RSS 20~22 MB / h6 10만 건/s 300 s, 3,006만 건, RSS 63.1→63.7 MB, 구독자 6.3→10.0 MB)을 보고하지만 해당 원자료 JSON/로그가 저장소에 커밋되지 않았고 "원자료 미보존" 경계도 적혀 있지 않다(`REV-120 RV-494`와 동일 기준).
2. [refusals.txt](../perf_runs/record-cost-ssd-2026-12-25/refusals.txt)에는 계수 12줄만 있고 실행 시각, 기준·수정 커밋 해시(특히 둘째 묶음의 `e0672651`), 바이너리 SHA-256, 실행 명령이 없어 어떤 빌드로 얻은 결과인지 원자료 자체로 추적할 수 없다.

**[처리담당]** 수용. 원자료가 남아 있어 `soak-*.json`·`soak-*.rss`·`soak.sh`를 넣었다. `refusals.txt`에 시각, 기준 커밋, 바이너리 해시, 명령을 적었다.

### RV-506 — `CHANGELOG.md`·`completion/mod.rs`의 `"and stays there"` 단정 표현 완화

**[리뷰어]** [CHANGELOG.md:352](../../../CHANGELOG.md#L352)의 `"The marking now starts ahead of the writer and stays there."`와 [completion/mod.rs:778](../../../crates/dot-logger/src/completion/mod.rs#L778) 주석은 예외 없는 보장으로 읽힌다. [EV-190](../verification_evidence.md#ev-190) 자체가 밝히듯 host가 훑는 도중 오래 멈추면 생산자가 따라잡아 부딪칠 수 있으며, 거절 시 생산자의 `write.sequence`가 증가하지 않으므로 host가 같은 `UPDATING` 슬롯에서 선점된 채 멈추면 그 기간에 연속 거절도 일어날 수 있다. `EV-190`의 제약과 어긋나지 않게 표현을 완화하는 것이 정확하다.

**[처리담당]** 수용. CHANGELOG·주석·EV-190을 「보통 먼저 끝난다」로 낮추고, 멈추면 거절이 이어질 수 있다고 적었다.

### RV-507 — `README.md`·`CHANGELOG.md`·`release_note.md` K12 측정 조건·출처 표기 보강

**[리뷰어]**
1. [README.md:326](../../../README.md#L326): `ab.py` 비교(5회 20 s)가 `profiling` off 조건임을 빠뜨렸고(본문 360행 조건은 `profiling` on), 4 KiB 38k/s는 전 5/5 무손실 vs 후 4/5(16건 유실)로 표본이 작다.
2. [README.md:348-349](../../../README.md#L348-L349): `with every CPU busy 15 to 25 % was lost (2026-12-24)`가 기록 비용 개선 전 바이너리 기준임을 명시하지 않았고, `:361-363`의 `perf_runs/` 안내에 `task060-s4-max-2026-12-24`(64 KiB file-net 각주 4)와 `task060-goal-2026-12-24`(부하 PC)가 빠졌다.
3. [CHANGELOG.md:243-245](../../../CHANGELOG.md#L243-L245)(385k→1,114k, 341→784 MB/s)에 2 s × 3 평균·`profiling` off 조건이 빠졌고, [release_note.md:101](../../07_delivery/release_note.md#L101) K12의 `512칸이면 332 MB/s`에 60 s·루프백·단일 구독자·유휴 CPU 조건이 생략돼 있다.

**[처리담당]** 수용. 네 곳에 조건과 자료 폴더를 적었고, `ab.py`의 무손실 횟수를 README 각주에 그대로 실었다.

### RV-508 — 0바이트 `stage-*.txt` 18개 커밋 및 `device-writes.txt` 라벨 중복

**[리뷰어]**
1. `.cowork/05_verification/perf_runs/record-cost-readme-2026-12-25/`의 `stage-*.txt` 28개 중 18개가 0바이트 빈 파일이다(`REV-117 RV-468`에서 같은 위생 문제를 정리한 선례).
2. [run-w512.sh:41](../perf_runs/record-cost-readme-2026-12-25/run-w512.sh#L41)이 라벨에 `w512-` 접두사를 붙이지 않아 [device-writes.txt:23-28](../perf_runs/record-cost-readme-2026-12-25/device-writes.txt#L23-L28)에 `net-256`, `net-256-60s-1`, `net-4096`, `net-4096-60s-1`, `net-4096-60s-2`, `net-h6` 6개 이름이 앞의 128칸 구간과 중복된다.

**[처리담당]** 수용. 빈 `stage-*.txt` 18개를 지우고 `w512-` 라벨을 붙였다. 스크립트의 PC 경로는 측정 조건(`/data/db`)이라 두었다.

### RV-509 — 측정 스크립트 정리 `trap`·반환코드·오타·해시 기록 보강

**[리뷰어]**
1. [run.sh](../perf_runs/record-cost-readme-2026-12-25/run.sh)·[run-w512.sh](../perf_runs/record-cost-readme-2026-12-25/run-w512.sh): `INT`/`TERM`/`EXIT` 정리 `trap`(`setsid` 자식·`/data/db`)이 없고 `$BIN` SHA-256을 로그에 남기지 않는다. `run-w512.sh:6` 주석에 `run.sh` 복붙 오타가 있다.
2. [ab.py](../perf_runs/record-cost-readme-2026-12-25/ab.py): `subprocess.run` 반환코드 미검사 및 `profiling` 상태 메타데이터 미기록.
3. [ssd.py](../perf_runs/record-cost-ssd-2026-12-25/ssd.py): `SIGTERM` 핸들러 없이 `/data/db`가 남을 수 있고, 블록 장치명 파싱이 `.split("p")[0]`에 의존한다.

**[처리담당]** 수용. 종료 정리, 바이너리 해시, 반환코드, 장치 이름 처리, 오타를 고쳤다. 다시 재지 않았고 보고서에 측정 뒤에 고쳤다고 적었다.

## 5. 다음 액션

1. **개발 세션 조치(필수 — P2 5건 `RV-501`~`RV-505`, 권장 — P3 4건 `RV-506`~`RV-509`):**
   - `Completion::sweep_start`에서 `important_reserve` 활주로와 `window < 256` 최소 lead 1칸을 반영하고, `control/tests.rs`에 `Drop` 가드·실시간 쓰기(`try_record_small`)·`important_reserve`·다중 생산자·`Busy` 재개 회귀 시험을 보강한다(`RV-501`, `RV-502`).
   - `README.md:343` CPU 상한(`0.33 cores`), `EV-191` `file-net 256 B` 이전 값 명시, 5분 원자료 보존 여부 표기 및 `refusals.txt` 메타데이터를 정리한다(`RV-503`~`RV-505`).
   - `CHANGELOG.md`·`completion/mod.rs` 단정 표현 완화, `README`/`CHANGELOG`/`K12` 조건 보강, 0바이트 `stage-*.txt` 18개·`device-writes.txt` 라벨 중복·스크립트 위생을 정리한다(`RV-506`~`RV-509`).
2. **재확인:** 조치 커밋과 본 문서 `[처리담당]` 칸을 채운 뒤 이 리뷰 세션(`98cdd0cb`)에 1차 재확인을 요청한다.

## 6. 1차 재확인 (2026-12-25)

- **대상:** `git diff 70494723..ce8952cc` (브랜치 `feature/sync-mark-collision`, 코드 `2a58f62e`, 신규 시험 예산 수정 `0e7f5230`, 문서·원자료·스크립트 `ce8952cc`).
- **판정:** **Pass** (신규·잔여 지적 **P1 0건, P2 0건, P3 0건**; 상태 **Resolved**).

### 6.1 지적 9건(`RV-501`~`RV-509`) 해소 확인

- **RV-501 (`2a58f62e`, [completion/mod.rs:782-790](../../../crates/dot-logger/src/completion/mod.rs#L782-L790)):** `reserve = (state.important_reserve as u64).min(window - 1)`, `lead = (window / 256).max(1).min(window - 1 - reserve)`, `next = accepted % window + 1`, `(next + reserve + lead) % window` 산식을 수학적으로 검증했다. `window >= 1`에서 0나눗셈·언더플로·`u64::MAX` 오버플로가 없고, `0 <= R <= window - 2`일 때 `reserve()`가 검사하는 `next ..= next + R` 활주로와 시작점·앞구간이 단 1칸도 겹치지 않는다(`1 < window < 256`에서도 `lead = 1`).
- **RV-502 (`2a58f62e`, [control/tests.rs:443-592](../../../crates/dot-logger/src/control/tests.rs#L443-L592), [completion/mod.rs:792-799](../../../crates/dot-logger/src/completion/mod.rs#L792-L799)):** `ReportHook` Drop 가드(이중 차용 패닉·스레드 조인 데드락 없음), `std::thread::scope` 별도 스레드에서의 실제 `try_record_small` 동시 쓰기(양방향 채널 happens-before, 시간 가정 0), `important_reserve = 2`·`producers = 2`·`window = 16` 조합, `swap_phase` 기반 `Busy` 중단·재개 및 `kept + 1..=accepted` 전수·`dedup` 검증을 확인했다.
- **RV-503~RV-505 (`ce8952cc`):** [README.md:344](../../../README.md#L344) `0.33 cores`·`2026-12-25 rates`, [EV-191](../verification_evidence.md#ev-191) `256 B·4 KiB·64 KiB` 이전 값 및 256 B 재측정 결과 명시 확인. 5분 원자료(`soak-file.json` 152거절·`299,999,848`건, `soak-filenet.json` 0유실·`30,060,000`건, `soak-file.rss` 30행, `soak-filenet.rss` 60행, `soak.sh`)와 [refusals.txt](../perf_runs/record-cost-ssd-2026-12-25/refusals.txt) 메타데이터·`2a58f62e` 셋째 묶음 재측정(`e9443a6bf0ac90f4`, 180만·100만 건/s 모두 0거절) 대조 일치 확인. 개인정보·호스트명 노출 없음.
- **RV-506~RV-509 (`ce8952cc`):** [CHANGELOG.md:243-245, 353-354](../../../CHANGELOG.md#L243-L245)·[completion/mod.rs:778-780](../../../crates/dot-logger/src/completion/mod.rs#L778-L780)·[EV-190](../verification_evidence.md#ev-190)·[README.md:329-331, 350, 364-366](../../../README.md#L329-L331)·[release_note.md:101](../../07_delivery/release_note.md#L101) 조건·표현 보강 및 `ab.jsonl` 무손실 횟수(64 B 2/5·2/5, 4 KiB 5/5·4/5, 1 MiB 2/5·4/5) 일치 확인. 0바이트 `stage-*.txt` 18개 삭제(잔존 0개), [device-writes.txt:23-28](../perf_runs/record-cost-readme-2026-12-25/device-writes.txt#L23-L28) `w512-` 접두사 적용(합계 `10,174,664` 섹터 불변), `run.sh`·`run-w512.sh`·`ab.py`·`ssd.py` 정리 트랩·반환코드·해시·오타 수정 및 `report.md` 측정 뒤 수정 고지 확인(`bash -n`·`ast.parse` 통과).

### 6.2 신규 변경(`0e7f5230`) 독립 감사

- **대상:** [tc_004_storage.rs:869-878](../../../crates/dot-logger/tests/tc_004_storage.rs#L869-L878) (`small()`의 `write_buffer_bytes: 1024 → 512`).
- **원인·산식 검증:** `Returned` 도입(`aaa63b36`)으로 `Router::required(2, routing, Some(8))`가 `Dispatcher` `+32 B` + `TargetConsumer` `2×8 = +16 B` + macOS `Mutex` `+64 B` = `+112 B`(`9,704 → 9,816 B`) 증가하면서 `support::plan()`의 고정 `output_bytes = 262,144 B`에서 `small()` 2-writer(`126,208 × 2 = 252,416 B`) 합계가 `262,232 B`로 정확히 **88 B 초과**한 것이 원인이다. `write_buffer_bytes: 512`로 줄이면 2-writer 합계 `1,024 B`가 감소해 macOS에서 `936 B` 여유(`261,208 <= 262,144`)를 확보한다.
- **영향·전수 점검:** `small()` 호출처 6곳(`tc_004_storage.rs` 전용: 2-writer 5개 + 1-writer 1개)은 모두 `write_delivery` 기반 동기화 배리어 귀속 검증이며 버퍼 병합 시험은 `config(256)`(`4096 B`)을 별도로 사용하므로 계약 약화가 없다. 다른 2-writer/고정 예산 시험(`fault_storage.rs:812`, `tc_005_retention.rs:641`, `tc_004_storage.rs:258/675/710/1354/1545`)도 macOS에서 충분한 여유를 가짐을 확인했다.

### 6.3 실행 검증 및 경계

- **직접 실행 확인:** `flock /tmp/dot-logger-measure.lock` 하 Linux `cargo fmt --check`, `cargo clippy --all-targets --all-features -- -D warnings`, `cargo test --workspace --all-features` → **1,134 Pass, 0 failed, 5 ignored** (`marking_synced_records_never_refuses_a_writer_that_keeps_writing`, `marking_resumes_where_a_busy_record_stopped_it` 포함). 셸(`bash -n`)·파이썬(`ast.parse`) 문법 검사 및 `soak-*`·`confirm.jsonl`·`ab.jsonl`·`device-writes.txt` 원자료 대조 완료.
- **미확인(정적 확인만 수행):** MSRV 1.85, Miri, macOS/Windows 러너 실제 실행(브랜치 CI로 확인 예정), 측정 스크립트 재실행.

### 6.4 후속 의견 (참고, Pass 판정 영향 없음)

1. [record-cost-ssd-2026-12-25/report.md:47-52](../perf_runs/record-cost-ssd-2026-12-25/report.md#L47-L52): `soak-*.rss`의 `VmRSS`(KiB)를 1,000으로 나눠 `MB`로 적으면서 약 2.4% 단위 차이가 난다(예: `20,160~21,916 KiB` = `19.7~21.4 MiB` / 십진 `20.6~22.4 MB`). 「메모리가 늘지 않음」 결론에는 영향 없으나 다음 편집 시 `MiB` 또는 십진 환산으로 맞추면 더 정확하다.
2. [soak.sh:4](../perf_runs/record-cost-ssd-2026-12-25/soak.sh#L4): 실행 원본 보존 파일이라 수정 불필요하나, 향후 재사용 시 `go()` 내부 `trap`이 둘째 호출에서 첫 임시 디렉터리 정리를 덮어쓰지 않도록 함수 밖으로 빼는 것을 권장한다.

## 7. 2차 추가 확인 — CI `stale` 시험 수정 (`32baa152..ddd13a18`, 2026-12-25)

- **대상:** `git diff 32baa152..ddd13a18` (커밋 `5e9a3c5b` 시험 3곳 — [tc_015_network_output.rs:505-508](../../../crates/dot-logger/tests/tc_015_network_output.rs#L505-L508), [tc_015_network.rs:293-303](../../../crates/dot-logger-client/tests/tc_015_network.rs#L293-L303), [logger/tests.rs:731](../../../crates/dot-logger/src/logger/tests.rs#L731); 커밋 `ddd13a18` [EV-189](../verification_evidence.md#ev-189) 문단).
- **판정:** **Conditional** (신규 **P1 0건, P2 2건, P3 2건** — `RV-510`~`RV-513`; 상태 **Open**).

### 7.1 요청 질문 3건에 대한 진단

1. **수정된 3곳의 검출력은 약화되지 않았는가?** — **약화 없음(오히려 강화).**
   - L1(`observed.is_conserved()`)과 L3(`subscriptions.is_conserved()`, `recent[i].counts.is_conserved()`)은 단일 seqlock 묶음(및 직전 정상값 폴백)이므로 `stale`일 때도 항상 참이며, 시험들은 이를 계속 무조건 단언한다.
   - `RingCounts`는 L1 `copied`와 L2 `taken`의 교차 합성이므로 `stale_l1 == true`일 때 `last_observed.copied < taken`이 되면 `ring_pending = copied.saturating_sub(taken) == 0`으로 포화되어 `ring.is_conserved()`가 거짓이 된다.
   - 3곳 모두 루프 탈출·반환에 `!stale`을 강제하므로 제품 결함으로 `stale`이 영구 고착되면 5초 타임아웃으로 즉시 잡히고(특히 `a_failed_network_thread_degrades_only_that_output`은 수정 전보다 검출력이 강해짐), 정지 상태의 신선한 읽기에서 `ring.is_conserved()`와 단계 교차 등식을 그대로 검증한다.
2. **`stale` 계약에 비추어 시험 완화만으로 충분한가?** — **아니오 (`RV-510`, `RV-512`).**
   - `Observer::observe`([observer.rs:395-409](../../../crates/dot-logger/src/routing/observer.rs#L395-L409))가 `entries.push`(Release 게시)를 `stats.record(&stats.copied, len)`보다 먼저 실행해 **`stale == false`(신선한 읽기)에서도 `copied < taken` → `ring.is_conserved() == false`가 발생할 수 있는 제품 코드 순서 역전 창**이 남아 있다(`RV-510`).
   - 또한 공개 rustdoc([network.rs:125-135](../../../crates/dot-logger/src/logger/network.rs#L125-L135))이 `"gets the last consistent one with stale set. Each identity holds within its snapshot."`라고 적어 `stale`일 때 `ring.is_conserved()`가 깨질 수 있다는 사실과 괴리가 있다(`RV-512`).
3. **같은 문제가 남은 시험이 있는가?** — **있음 (`RV-511`, `RV-513`).**
   - 저장소 전체(`crates/`, `tests/`)의 `health()`·`NetworkHealth`·`is_conserved()` 호출처를 전수 분류한 결과, [tests/network-heap/src/tests.rs:269-275](../../../tests/network-heap/src/tests.rs#L269-L275)에 **`stale_l1` 시 `ring_pending == 0` 포화로 배수 루프를 조기 탈출하고 직후 단발 `health()`가 `stale` 미확인으로 `gap > 0`을 단언하는 취약점**이 그대로 남아 있다(`RV-511`).
   - 동형 헬퍼인 [tc_015_wire_compat.rs:119-132, 474-477, 529-540](../../../crates/dot-logger-client/tests/tc_015_wire_compat.rs#L119-L132)도 `until`의 `!stale` 게이트와 반환값 전달이 빠져 단발 `health()` 2곳이 직전 캐시에 암묵 의존한다(`RV-513`).

### 7.2 신규 리뷰 포인트 (`RV-510`~`RV-513`)

| ID | 중요도 | 위치·계약 | 문제 | 처리 제안 | 처리담당 판정 | 상태 |
|---|---|---|---|---|---|---|
| RV-510 | P2 | [observer.rs:395-409](../../../crates/dot-logger/src/routing/observer.rs#L395-L409), [health.rs:498](../../../crates/dot-logger/src/logger/health.rs#L498), [network.rs:183-184](../../../crates/dot-logger/src/logger/network.rs#L183-L184) | `Observer::observe`가 `self.entries.push(...)`(395줄, `rtrb` Release 게시)와 `drop(copy_span)`(407줄)을 먼저 실행한 뒤 409줄에서야 `stats.record(&stats.copied, len)`을 올린다. 395~409줄 사이에 디스패처가 선점되고 네트워크 스레드가 항목을 꺼내 L2 `taken`을 올리면, `logger.health()`가 **`stale == false`인 신선한 읽기에서도 `copied < taken` → `ring_pending = 0` → `ring.is_conserved() == false`**를 반환한다. 따라서 `5e9a3c5b` 시험 완화만으로는 `"신선한 읽기에서 `ring.is_conserved()` 성립"` 계약이 닫히지 않으며 CI 간헐 실패 원인이 남는다 | `entries.push`는 378·384줄에서 슬롯·페이로드 여유를 이미 확인한 단일 생산자 경로이므로, `stats.record(&stats.copied, len)`을 `entries.push`보다 먼저 수행해(또는 게시 전 L1 `copied` 반영) `"L2 먼저, L1 나중"` 읽기 순서를 실제 happens-before로 보장하고 회귀 시험을 추가한다 | 수용·처리 | Resolved |
| RV-511 | P2 | [tests/network-heap/src/tests.rs:269-275](../../../tests/network-heap/src/tests.rs#L269-L275) | 1초 포화 직후 첫 `logger.health()` 호출(`network_last.copied == 0`)에서 `while logger.health().network.unwrap().ring.ring_pending.records > 0`으로 배수를 기다린다. `stale_l1`이 1회만 걸려도 `ring_pending = 0.saturating_sub(taken) == 0`으로 **링 배수 전 루프를 즉시 조기 탈출**하며, 273줄도 `stale` 확인 없이 단발 `logger.health()`로 `gap.records > 0`을 단언해 거짓 실패 및 조기 `PEAK` 측정 위험이 있다 | 배수 대기 루프에서 `!n.stale && n.ring.ring_pending.records == 0`(및 `n.observed.observed.records == sent` 등 생산분 도달)을 확인한 뒤 그 신선한 `health`로 `gap > 0`·`is_conserved()`를 단언하도록 수정한다 | 수용·처리 | Resolved |
| RV-512 | P3 | [network.rs:11-31, 125-135](../../../crates/dot-logger/src/logger/network.rs#L11-L31), [logger/mod.rs:545](../../../crates/dot-logger/src/logger/mod.rs#L545) | 공개 rustdoc이 `"gets the last consistent one with stale set. Each identity holds within its snapshot."`라고 서술해 `RingCounts`(L1 `copied` + L2 합성)가 `stale` 시 `is_conserved() == false`가 될 수 있다는 구현과 어긋난다. `NetworkReport.counts`의 ``(`stale` is false)`` 문구도 기한(`Incomplete`) 보고에서 `stale`을 유지하는 [remote.rs:118](../../../crates/dot-logger/src/logger/remote.rs#L118)과 괴리가 있다 | `RingCounts`/`NetworkHealth` rustdoc에 `ring`은 L1·L2 합성이라 `!stale`일 때만 `ring.is_conserved()`가 성립함을 명시하고(`observed`/`subscriptions`는 `stale`에서도 성립), `NetworkReport.counts`의 `stale is false`도 `finalized` 최종 보고 기준으로 한정한다 | 수용·처리 | Resolved |
| RV-513 | P3 | [tc_015_wire_compat.rs:119-132, 474-477, 529-540](../../../crates/dot-logger-client/tests/tc_015_wire_compat.rs#L119-L132), [verification_evidence.md:3100](../verification_evidence.md#L3100) | ① `tc_015_wire_compat.rs:119` 동형 `until`에 `!network.stale` 게이트와 `Health` 반환이 빠져 474·529줄 단발 `health()` 2곳이 직전 `last.totals` 캐시에 암묵 의존한다(강제 `stale` 사본에서 실패 가능). ② `EV-189` 문단이 `"같은 자리 세 곳을 고쳤다"`로 닫고 `network-heap`·rustdoc 괴리·CI `51649223902` 실패 스냅샷의 실제 `stale` 값을 밝히지 않았다 | `tc_015_wire_compat.rs`의 `until`이 `!network.stale` 신선한 `Health`를 반환하게 통일해 474·529줄 단발 호출을 제거하고, `EV-189`를 조치 결과에 맞춰 보강한다 | 수용·처리 | Resolved |

### RV-510 — `Observer::observe`의 `entries.push` → `stats.record(&stats.copied)` 순서 역전

**[리뷰어]** [observer.rs:395-409](../../../crates/dot-logger/src/routing/observer.rs#L395-L409)에서 `self.entries.push(...)`(395줄)가 `rtrb` Release로 네트워크 스레드에 항목을 먼저 노출한 뒤 `drop(copy_span)`(407줄)을 거쳐 409줄에서야 `stats.record(&stats.copied, len)`을 갱신한다. 디스패처가 395~409줄 사이에서 선점되고 네트워크 스레드가 항목을 꺼내 L2 `taken`을 올리면, 제3 스레드의 `logger.health()`는 `hub.counts()`(`stale = false`, `taken = C + 1`)와 `stats.snapshot()`(`stale_l1 = false`, `copied = C`)를 모두 신선하게 읽고 **`stale == false` && `ring.is_conserved() == false`**를 돌려준다. `entries.push`는 378·384줄에서 여유를 이미 확인한 단일 생산자 경로이므로 `stats.record(&stats.copied, len)`을 `entries.push` 앞으로 옮겨(또는 `copied` 선행 갱신 후 push) `!stale`에서의 `copied >= taken` 불변식을 실제로 성립시켜야 한다.

**[처리담당]** 수용. 넣기 전에 세고, 빈 항목은 그 앞에서 확인한다(`7030d326`). 넣은 직후에 읽는 쪽이 꺼내는 시험은 이전 순서에서 `0 != 1`로 실패하고 고친 뒤 통과한다.

### RV-511 — `tests/network-heap/src/tests.rs:269-275`의 `stale` 미확인 배수 대기 및 단발 단언

**[리뷰어]** [tests/network-heap/src/tests.rs:269-275](../../../tests/network-heap/src/tests.rs#L269-L275)은 1초 포화 직후 첫 `logger.health()` 호출에서 `ring_pending.records > 0`만 보며 대기한다. 첫 호출은 `network_last.copied == 0`이므로 `stale_l1 == true`가 발생하면 `ring_pending = 0.saturating_sub(taken) == 0`이 되어 링 배수 전에 루프를 즉시 탈출하고, 273줄 단발 `health()`에서 `gap.records == 0` 거짓 실패 및 조기 `PEAK` 힙 측정으로 이어질 수 있다.

**[처리담당]** 수용. 새 값이고 보낸 기록을 모두 본 뒤 링이 빌 때까지 기다리고, 그 조회로 단언한다(`7030d326`).

### RV-512 — `NetworkHealth`·`RingCounts`·`NetworkReport` 공개 rustdoc의 `stale` 계약 괴리

**[리뷰어]** [network.rs:11-31, 125-135](../../../crates/dot-logger/src/logger/network.rs#L11-L31)은 `stale` 시 직전 일관 스냅샷을 반환하며 `"Each identity holds within its snapshot."`라고 적지만, `RingCounts`는 L1 `copied`와 L2의 합성이므로 `stale_l1`에서 `is_conserved()`가 거짓이 된다. 또한 [logger/mod.rs:545](../../../crates/dot-logger/src/logger/mod.rs#L545)은 `NetworkReport.counts`에서 `stale`이 항상 `false`라고 적지만 기한(`Incomplete`) 보고는 [remote.rs:118](../../../crates/dot-logger/src/logger/remote.rs#L118)에서 `stale`을 보존한다.

**[처리담당]** 수용. `ring`은 `stale`이 아닐 때만 맞는다고 `RingCounts`·`NetworkHealth`에 적고, `NetworkReport.counts`는 `finalized` 뒤에 새 값이라고 고쳤다(`7030d326`).

### RV-513 — `tc_015_wire_compat.rs` 동형 `until`·단발 `health()` 및 `EV-189` 정리

**[리뷰어]** [tc_015_wire_compat.rs:119-132, 474-477, 529-540](../../../crates/dot-logger-client/tests/tc_015_wire_compat.rs#L119-L132)의 `until`은 `!network.stale` 게이트와 `Health` 반환이 없어 474·529줄이 라이브 로거에 단발 `health()`를 다시 호출한다. [EV-189](../verification_evidence.md#ev-189) 문단도 `RV-510`~`512` 조치 후 사실관계(고친 범위, CI `51649223902` 실제 `stale` 여부 확인 가능 시 기록)를 맞춰야 한다.

**[처리담당]** 수용. `until`이 새 값만 받아 돌려주게 하고 단발 조회 두 곳을 없앴다(`7030d326`). EV-189에 실패 때의 `stale` 값(true)과 추가로 고친 자리를 적었다. 7.3절의 `loss_file.rs` 순서도 함께 고쳤다.

### 7.3 검증 경계 및 범위 밖 후속 관찰

- **직접 실행 확인:** `flock /tmp/dot-logger-measure.lock` 하 Linux `cargo fmt --check`, `cargo clippy --all-targets --all-features -- -D warnings`, `cargo test --workspace --all-features` → **1,134 Pass, 0 failed, 5 ignored** (`a_network_only_logger_runs_and_closes_without_files`, `a_failed_network_thread_degrades_only_that_output` 포함).
- **미확인(정적 확인만 수행):** `observer.rs:395-409` 선점 주입 재현, `tests/network-heap` 강제 `stale_l1` 재현, GitHub Actions `51649223902` 원시 로그(`{n:?}`의 `stale` 값), MSRV 1.85·Miri·macOS/Windows 실실행.
- **범위 밖 후속 관찰(별도 검토 권장):** 전수 감사 과정에서 [loss_file.rs:583-584](../../../crates/dot-logger/src/logger/loss_file.rs#L583-L584)가 `stats.failed.store(true, Ordering::Release)` **뒤에** `stats.dropped.fetch_add(1, Ordering::Relaxed)`를 실행하는 반면 [logger/tests.rs:1514-1517](../../../crates/dot-logger/src/logger/tests.rs#L1514-L1517)이 `OutputLosing` 감지 직후 같은 스냅샷에서 `loss_file_dropped > 0`을 단언하는 선점·메모리 순서 창을 확인했다(`stale` 범위 밖이나 `dropped.fetch_add`를 `failed.store` 앞으로 옮기면 해소).

## 8. 3차 재확인 (`c706733f..c2e7d265`, 2026-12-25)

- **대상:** `git diff c706733f..c2e7d265` (`7030d326` RV-510~513 및 `loss_file.rs` 순서 수정, `49595498` Miri `control/tests.rs` 신규 변경, `c2e7d265` 문서·처리담당 기록).
- **판정:** **Pass** (신규·잔여 지적 **P1 0건, P2 0건, P3 0건**; 상태 **Resolved**).

### 8.1 지적 4건(`RV-510`~`RV-513`) 및 `loss_file.rs`·신규 변경(`49595498`) 확인

- **RV-510 (`7030d326`, [observer.rs:387-425, 506-508, 543-576](../../../crates/dot-logger/src/routing/observer.rs#L387-L425), [CHANGELOG.md:355-357](../../../CHANGELOG.md#L355-L357)):** `self.entries.is_full()` 확인을 페이로드 복사·계수 앞(389줄)으로 올리고, `stats.record(&stats.copied, len)`(411줄)을 `self.entries.push(...)`(412줄, `rtrb` Release) 앞으로 옮겼다. 이제 `stats.copied` Release → `entries.push` Release → 네트워크 스레드 `pop` Acquire → L2 `taken` Release 순서가 성립해 신선한 읽기(`!stale`)에서 `copied >= taken` 불변식이 메모리 순서로 보장된다. `backlog()` 주석 갱신, `Drop` 가드(`Clear`)를 갖춘 회귀 시험 `a_record_is_counted_before_the_reader_can_take_it`(패닉 시 이중 차용 없음), `CHANGELOG.md` 기록까지 확인했다.
- **RV-511 (`7030d326`, [tests/network-heap/src/tests.rs:267-278](../../../tests/network-heap/src/tests.rs#L267-L278)):** `!n.stale && n.observed.observed.records >= sent && n.ring.ring_pending.records == 0`을 만족하는 신선한 `n`을 받아 `gap.records > 0`·`subscriptions.is_conserved()`를 단언하도록 수정해 조기 탈출 및 단발 `stale` 위험을 해소했다.
- **RV-512 (`7030d326`, [network.rs:14-15, 132-133](../../../crates/dot-logger/src/logger/network.rs#L14-L15), [logger/mod.rs:545-546](../../../crates/dot-logger/src/logger/mod.rs#L545-L546)):** `RingCounts`·`NetworkHealth` rustdoc에 `ring`이 L1·L2 합성이므로 `!stale`일 때만 보존식이 성립함을 명시하고, `NetworkReport.counts`의 `stale is false`도 `finalized` 최종 보고 기준으로 정확히 한정했다.
- **RV-513 (`7030d326`·`c2e7d265`, [tc_015_wire_compat.rs:118-127, 472-476, 528](../../../crates/dot-logger-client/tests/tc_015_wire_compat.rs#L118-L127), [EV-189](../verification_evidence.md#ev-189)):** `tc_015_wire_compat.rs`의 `until`이 `!network.stale` 신선한 `NetworkHealth`를 반환하도록 통일하고 단발 `health()` 2곳을 제거했다. `EV-189`에 CI `51649223902` 실패 시 `stale: true` 사실과 `RV-510~513`·`loss_file`·Miri 조치를 반영했다.
- **7.3절 `loss_file.rs` (`7030d326`, [loss_file.rs:583-585](../../../crates/dot-logger/src/logger/loss_file.rs#L583-L585)):** `stats.dropped.fetch_add(1, Ordering::Relaxed)`를 `stats.failed.store(true, Ordering::Release)` 앞으로 옮겨 `OutputLosing` 감지 시 `loss_file_dropped > 0` 인과 순서를 맞췄다.
- **신규 변경 `49595498` ([control/tests.rs:206-207, 463](../../../crates/dot-logger/src/control/tests.rs#L206-L207)):** `setup_with`의 `history_retention`을 60 s → 24 h로 늘리고(`setup_with` 호출처는 128·465줄 2곳뿐이며 60 s 만료 의존 시험 없음), Miri에서만 `mark_while_writing`의 `window`를 `window.min(64)`로 제한했다(일반 빌드 검출력 변화 없음, Miri `window = 64`에서도 `accepted = 96`, `lead = 1`, `reserve = 0/2`, `Busy` 재개 경로가 정상 동작).

### 8.2 실행 검증 및 경계

- **직접 실행 확인:** `flock /tmp/dot-logger-measure.lock` 하 Linux `cargo fmt --check`, `cargo clippy --all-targets --all-features -- -D warnings`, `cargo test --workspace --all-features` → **1,135 Pass, 0 failed, 5 ignored** (`a_record_is_counted_before_the_reader_can_take_it`, `reconnects_and_saturated_subscriptions_keep_the_heap_bounded`, `tc_015_wire_compat` 포함).
- **미확인(정적 확인만 수행):** MSRV 1.85, Miri 8 seed 실실행, macOS/Windows 러너 실실행(브랜치 CI로 확인 예정).
