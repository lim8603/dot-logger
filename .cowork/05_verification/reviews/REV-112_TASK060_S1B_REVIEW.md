# REV-112 — TASK-060 S1b `idle_wait` 기본값 500 µs 독립 리뷰

| 항목 | 내용 |
|---|---|
| 일자 / 리뷰어 | 2026-12-22 / Antigravity (독립 리뷰 전용 세션 `0a3f4ad9`, `orca_session_id:0a3f4ad9-4eb0-451b-aa1b-a028a8f92eaa`) |
| 대상 | [요청서](REV-112_REQUEST.md), 브랜치 `feature/task-060-s1b-idle-wait`의 코드 `44ed1fa8..38a8006c` (`38a8006c`) 및 문서 `44ed1fa8..4e4b9f55` (`13f6e32b`·`4e4b9f55`), [logger/budget.rs](../../../crates/dot-logger/src/logger/budget.rs), [tc_015_config.rs](../../../crates/dot-logger/tests/tc_015_config.rs), [throughput/src/args.rs](../../../tests/throughput/src/args.rs), [CHANGELOG.md](../../../CHANGELOG.md), [interface_contract.md](../../03_design_artifacts/interface_contract.md), [TASK-060.md](../../04_implementation/tasks/TASK-060.md), [runs.jsonl](../perf_runs/task060-s1-2026-12-22/runs.jsonl) (`idle-*`·`load-*` 9줄) |
| 종합 판정 | 최초 **Conditional** (P1 0건, P2 0건, P3 2건). 1차 재확인 **Pass** — 신규·잔여 P1 0건, P2 0건, P3 0건 (§5) |
| 상태 | **Closed** (2026-12-22) — RV-448~449 조치 확인(1차 재확인 Pass, `0cc95ce8`·`40919853`), 브랜치 CI `51044242946` 19/19로 위임 수락 |

## 1. 요약정리

제품 코드 변경(`Budget::new()` `idle_wait: Duration::from_micros(500)`)과 기본값 회귀 시험(`the_default_worker_waits_are_the_documented_ones`), 하네스 도움말, API §18.4는 깔끔하며 **P1·P2 결함은 0건**이다.

- **잔존 기본값·1 ms 하한 점검:** 저장소 전체 `idle_wait`/`1 ms` 전수 검색 결과, 남은 1 ms 코드 두 곳은 모두 의도된 별도 경로로 확인했다 — [host.rs:254](../../../crates/dot-logger/src/logger/host.rs#L254)는 종료 뒤 Writer 반환을 기다리는 Reaper의 지수 백오프 바닥(`max(1 ms)` → 100 ms), [logger/mod.rs:1877](../../../crates/dot-logger/src/logger/mod.rs#L1877)은 switch 호출자 측 polling 주기(1 ms). 다른 크레이트·예제·README에 1 ms 기본값 잔존 없음.
- **원자료 대조:** [runs.jsonl](../perf_runs/task060-s1-2026-12-22/runs.jsonl) 21~29번 줄(`idle-*` 15 s 4건, `load-*` 20 s 5건) 및 기존 8·14·15·17·19번 줄 전수 검산 결과, 유휴 CPU(`2.0%`·`3.4%`·`6.9%`·`10.9%`), 부하 거절(`65·48·55`, `0·0·0`, `0(1회)`, `0·0·0`), 부하 host CPU(`4.0~4.3%`, `5.0~5.1%`, `7.4%`, `8.9~9.1%`)가 표 및 CHANGELOG와 모두 일치한다. 위생(개인정보·UUID 0건) 및 `/dev/shm/t060-s1` 정리 확인.

다만 Pass 전 정리할 **P3 2건**이 확인되었다:
- **RV-448 (P3):** [budget.rs:233-237](../../../crates/dot-logger/src/logger/budget.rs#L233-L237) rustdoc과 [CHANGELOG.md:312-316](../../../CHANGELOG.md#L312-L316)에 OS 타이머 해상도(`std::thread::sleep`이 Windows·macOS에서 요청값보다 길게 잘 수 있음)와 Linux 실측 조건이 빠져 있음.
- **RV-449 (P3):** [TASK-060.md:72-78](../../04_implementation/tasks/TASK-060.md#L72-L78) 같은 불릿 안의 이전 문장(`"유휴 CPU는 재지 않았다"`, `"기본값 65·48건(2회)"`)과 바로 아래 새 비교 표(`유휴 CPU 4종`, `65 · 48 · 55` 3회, `1,000 µs(기본)`)가 서로 모순됨.

| 확인 항목(요청서 §1) | 독립 결과 |
|---|---|
| §1.1 기본값·1 ms 전제 잔존 | 코드·시험·예제·타 크레이트·README 전수 검색 완료. `host.rs:254`(Reaper 바닥 1 ms)와 `logger/mod.rs:1877`(switch 호출자 1 ms)은 무관한 정상 동작. 잔존 누락 0건. |
| §1.2 표·CHANGELOG vs 원자료 | `runs.jsonl` 9줄(21~29번) + 기존 5줄 수치 100% 일치, 위생 깨끗함. 단 `TASK-060.md:72-78` 이전 문장과 새 표 간 모순 정리 필요(**RV-449**). |
| §1.3 Windows·macOS 500 µs 수면 설명 | Windows 기본 15.6 ms(최소 ~1 ms 틱, EV-128) · macOS timer coalescing에서는 `thread::sleep(500 µs)`가 요청보다 길게 자므로 실제 지연·유휴 CPU가 Linux 실측(3.4%)과 다르게 나타남. `budget.rs` rustdoc과 `CHANGELOG.md`에 한 문장 보완 필요(**RV-448**). |

## 2. 파일 변경표

| 구분 | 파일 | 내용 |
|---|---|---|
| 생성 | 이 리뷰 문서 | REV-112 독립 판정 및 검증 근거 |
| 수정 | [project_state.md](../../06_evolution/project_state.md) | 미처리 리뷰 및 코드리뷰 현황에 REV-112 Open 등록(세션 `0a3f4ad9`) |
| 검토 | [logger/budget.rs](../../../crates/dot-logger/src/logger/budget.rs), [tc_015_config.rs](../../../crates/dot-logger/tests/tc_015_config.rs), [throughput/src/args.rs](../../../tests/throughput/src/args.rs) | `idle_wait` 기본값 `500 µs`·rustdoc, 기본값 회귀 시험, 하네스 도움말 |
| 검토 | [CHANGELOG.md](../../../CHANGELOG.md), [interface_contract.md](../../03_design_artifacts/interface_contract.md), [TASK-060.md](../../04_implementation/tasks/TASK-060.md), [runs.jsonl](../perf_runs/task060-s1-2026-12-22/runs.jsonl) | 공개 변경점, API §18.4, 값별 비교 표, `idle-*`·`load-*` 9줄 원자료 |

## 3. 클래스(타입) 변경표

`struct`/`enum`/`trait` 공개 시그니처 변경 없음(`Budget::new()` 기본값 `1 ms` → `500 µs` 및 rustdoc 변경만).

## 4. 리뷰 포인트

| ID | 중요도 | 위치·계약 | 문제 | 처리 제안 | 처리담당 판정 | 상태 |
|---|---|---|---|---|---|---|
| RV-448 | P3 | [crates/dot-logger/src/logger/budget.rs:233-237](../../../crates/dot-logger/src/logger/budget.rs#L233-L237), [CHANGELOG.md:312-316](../../../CHANGELOG.md#L312-L316) | ① `budget.rs` rustdoc이 `a record can wait this long`이라 적어 OS 타이머 해상도(Windows 1~15.6 ms 틱, macOS timer coalescing)로 `thread::sleep(500 µs)`가 요청보다 길게 잘 수 있음을 밝히지 않음(`logger/mod.rs:1877` 선례), ② `CHANGELOG.md`의 유휴 CPU `3.4 % vs 2.0 %`에도 Linux(15 s 1회) 측정 조건 및 OS 타이머 해상도 의존성이 빠져 있음 | ① `budget.rs` `idle_wait` rustdoc에 OS 수면 해상도 한계(`std::thread::sleep`이 Windows·macOS에서 요청값보다 길게 잘 수 있음) 한 문장 추가, ② `CHANGELOG.md` 유휴 CPU 문장에 Linux 측정 조건 및 OS 타이머 해상도 안내를 짧게 덧붙인다 | 수용 — 조치 확인 (§5) | Resolved |
| RV-449 | P3 | [.cowork/04_implementation/tasks/TASK-060.md:72-78](../../04_implementation/tasks/TASK-060.md#L72-L78) | 같은 불릿 안에서 74줄은 `"이 부하에서의 값이고 유휴 CPU는 재지 않았다"`고 적고 바로 다음 75줄에 유휴 CPU 4종 표를 두었으며, 72줄의 `"기본값 65·48건(2회)"`와 표의 `1,000 µs(기본) \| 65 · 48 · 55`(3회)가 서로 어긋남 | 72·74줄의 구 서술을 새 표와 일치하게 정리하고(3회 측정·유휴 미측정 문구 제거), 표의 `1,000 µs(기본)`도 `(변경 전)` 등으로 맞춘다 | 수용 — 조치 확인 (§5) | Resolved |

### RV-448 — `budget.rs` rustdoc·`CHANGELOG.md`의 OS 타이머 해상도 및 실측 환경 안내 보완

**[리뷰어]**
1. [crates/dot-logger/src/logger/budget.rs:233-237](../../../crates/dot-logger/src/logger/budget.rs#L233-L237)의 `Budget::idle_wait` rustdoc은 `a record can wait this long in its slot before the worker sees it`이라고 설명하지만, 실제 대기는 `std::thread::sleep`([host.rs:799, 1369](../../../crates/dot-logger/src/logger/host.rs#L799))이다. Windows(기본 15.6 ms, 최소 1 ms 틱, EV-128)와 macOS(timer coalescing)에서는 500 µs 요청이 실제 더 긴 수면으로 올림되므로, 유휴 CPU도 Linux처럼 오르지 않는 대신 슬롯 회수 단축 효과 역시 OS 해상도에 묶인다. [logger/mod.rs:1877](../../../crates/dot-logger/src/logger/mod.rs#L1877)(`A thread sleep can last longer than asked`)처럼 OS 타이머 해상도에 따른 실제 수면 상한을 한 문장 명시한다.
2. [CHANGELOG.md:314-316](../../../CHANGELOG.md#L314-L316)의 `An idle logger with one file output uses about 3.4 % of a core instead of 2.0 %`도 Linux RT 측정치(15 s 1회)이며 Windows·macOS에서는 OS 타이머 해상도에 따라 수면 길이와 유휴 CPU가 달라짐을 짧게 밝혀 과장/오해를 막는다.

**[처리담당]** 수용(`0cc95ce8`). rustdoc과 CHANGELOG에 실제 수면이 시스템 타이머 해상도에 따라 길어질 수 있음과 Linux 측정·표본 수를 적었다. 구체적인 틱 값(15.6 ms 등)은 이 저장소에서 재지 않았고 Rust std·OS 버전에 따라 달라 적지 않았다.

### RV-449 — `TASK-060.md` 원인 2 불릿 내 구 서술과 비교 표의 내부 모순 정리

**[리뷰어]** [TASK-060.md:72-78](../../04_implementation/tasks/TASK-060.md#L72-L78)에서:
- 74줄: `"이 부하에서의 값이고 유휴 CPU는 재지 않았다."` — 바로 아래 75~81줄에 `idle-1000/500/200/100` 유휴 CPU 측정 표가 추가되어 정면 모순된다.
- 72줄: `"거절은 기본값 65·48건(2회)"` — 아래 표에서는 `65 · 48 · 55`(3회)이며, 83줄에서 기본값을 500 µs로 결정했으므로 표의 `1,000 µs(기본)`도 `(변경 전)` 등으로 통일한다.

**[처리담당]** 수용. 구 서술(2회·유휴 미측정)을 지우고 표를 기준으로 맞췄다. 표의 1,000 µs는 「변경 전 기본」, 500 µs는 「새 기본」으로 적었다. 후속 의견(증거 기록)은 회귀가 끝나면 EV-179로 남긴다.

### 후속 의견 (Pass를 막지 않음)

- [EV-178](../verification_evidence.md#ev-178)은 S1 기준 `20 s × 20회`로 머물러 있다. S1b(`38a8006c`)와 추가 9줄(총 29줄)·전체 회귀 결과를 S1b 머지 전에 `EV-178` 보강 또는 `EV-179`로 남기면 검증 추적성이 완결된다.

### 독립 실행 및 검증 경계

- **독립 실행 확인 (모두 통과):**
  - `git diff --check 44ed1fa8..4e4b9f55` → 공백 오류 0건.
  - `cargo +1.96.0 fmt --check` → 통과.
  - `cargo +1.96.0 clippy --workspace --all-targets --all-features -- -D warnings` → 경고 0건.
  - `RUSTDOCFLAGS="-D warnings" cargo +1.96.0 doc --no-deps --workspace --all-features` → 경고 0건.
  - `cargo +1.96.0 test` — `tc_015_config`(27/27, `the_default_worker_waits_are_the_documented_ones` 포함)·`tc_015_golden`(4/4)·`dot-logger-throughput`(25/25) Pass.
  - `cargo +1.85.0 test` — `tc_015_config`(27/27)·`tc_015_golden`(4/4) Pass.
  - `runs.jsonl` 21~29번 줄(`idle-*`·`load-*` 9건) 및 기존 5건 전수 검산, 위생 검사(0건), `/dev/shm/t060-s1` 정리 확인.
- **미실행/미확인:** 워크스페이스 전체 회귀·feature 23개 행렬·Miri(진행 중인 개발 세션 회귀 및 브랜치 CI에 위임), Windows·macOS 실측 수면/유휴 CPU, 20 s/15 s 실험 재현 실행.

## 5. 1차 재확인 (2026-12-22)

대상 `e5ce17bc..40919853`(주석·CHANGELOG `0cc95ce8`, 작업 문서·처리담당 답변 `40919853`, 브랜치 `feature/task-060-s1b-idle-wait`). **Pass — 신규·잔여 P1 0건, P2 0건, P3 0건.**

- **RV-448 (Resolved):** [budget.rs:237-238](../../../crates/dot-logger/src/logger/budget.rs#L237-L238) rustdoc에 `A thread sleep can last longer than asked; how much depends on the system's timer resolution.`을, [CHANGELOG.md:315-318](../../../CHANGELOG.md#L315-L318)에 `(one 15 s run each). Both were measured on Linux; on Windows and macOS the real sleep, and so both effects, depend on the system's timer resolution.`을 반영(`0cc95ce8`). 이 저장소에서 실측하지 않은 구체 틱 수치를 넣지 않은 판단도 근거 원칙에 부합한다.
- **RV-449 (Resolved):** [TASK-060.md:72-80](../../04_implementation/tasks/TASK-060.md#L72-L80)에서 구 서술(2회·유휴 미측정)을 정리하고 Linux 측정 및 Windows·macOS 타이머 해상도 안내, `1,000 µs(변경 전 기본)` / `**500 µs(새 기본)**` 표기를 표와 일치시켰다(`40919853`).
- **1차 재확인 독립 실행:** `git diff --check e5ce17bc..40919853`(0건), `cargo +1.96.0 fmt --check`, `RUSTDOCFLAGS="-D warnings" cargo +1.96.0 doc --no-deps -p dot-logger --all-features`(경고 0). 코드 로직 변경 없음(주석·문서만).
- **미실행/미확인:** 진행 중인 전체 회귀(종료 후 EV-179 예정) 및 브랜치 CI.
