# Verification Evidence

> 검증 근거 인덱스 — 테스트, 리뷰, NFR, 릴리즈 readiness 근거를 한곳에서 요약하고 연결한다

---

## 목적

이 문서는 Verify 단계에서 생성되는 근거를 **게이트 판정용 canonical 인덱스**로 정리한다.

- 세션 로그나 개별 Task 문서에 흩어진 검증 근거를 빠르게 복원한다
- Gate 4, Gate 5 판정 시 "무엇이 검증되었고 어디에 근거가 있는가"를 한 번에 보여 준다
- 원본 로그, 스크린샷, 외부 리포트를 이 문서에 복제하지 않고 **요약 + 위치 링크**만 유지한다
- TDD처럼 테스트량이 누적되는 프로젝트에서도, 이 문서는 로그 저장소가 아니라 **신뢰 가능한 증거 인덱스**로 유지한다

---

## 문서 정보

| 항목 | 내용 |
|------|------|
| 관련 Intent | INT-001 |
| 관련 Milestone | MS-001~009 |
| 관련 Test Strategy | `test_strategy.md` |
| 관련 Test Case | `test_case.md` |
| 버전 | 2026-11-21 / EV-001~111 |

---

## 운영 원칙

- 증거의 유효 범위는 **대상 commit/빌드·실행일·환경/구성·시나리오**로 명시한다. 명령/절차와 결과 위치를 연결하고, 실행 주체가 AI인지 Human인지 구분한다. dirty 작업 트리면 변경 범위도 남긴다.
- 전체 테스트 개수나 로컬 Pass를 제품 전체/다른 환경의 Pass로 확장하지 않는다. 설정·권한·배포물 변경은 선언, 소비 코드, 실제 사용 환경까지 이어지는 경로를 확인한다. 예: 설정 scope 변경이면 단일/다중 workspace와 설치 후 reload 경로 중 영향을 받는 것을 검사한다.
- 관련 코드·계약·환경이 달라지면 이전 Pass는 이력으로 보존하고 현재 판정은 재검증 또는 미검증으로 표시한다. 관련 없는 변경 때문에 전체 테스트를 반복하지 않는다.
- CI/수동 검증을 연기하면 **마지막 검증 revision, 미검증 범위, 담당, 재실행 시점/조건**을 `Open Evidence Gaps`에 남긴다. 비용 때문에 연기한 검증도 Pass로 바꾸지 않는다. 공유 상태에는 공백 ID와 링크만 둔다.
- Task 완료·프로젝트 건강 상태·릴리즈 준비 상태를 구분한다. Green은 Gate 통과 증거가 아니다. 게이트는 해당 대상과 필수 범위의 유효한 근거로 판단하고, 수용한 예외는 승인자·이유·후속 조건을 기록한다.
- 검증 결과나 이월 조건이 바뀐 실행 사이클 종료 시 관련 EV/GAP와 현재 Gate 요약을 갱신한다. 과거 Gate 판정은 버전/날짜를 표시해 현재 판정과 구분한다.

- 이 문서는 Verify/Release 판정의 **증거 요약 인덱스**다.
- 상세 절차와 기대 결과는 `test_strategy.md`, `test_case.md`, `review_checklist.md`, 관련 `TASK-*` 문서에서 관리한다.
- 원본 실행 로그, 외부 리포트, 측정 결과 원문은 원래 위치에 두고, 이 문서에는 무엇을 입증하는지와 위치만 적는다.
- 가능하면 Gate 4, Gate 5 항목은 `EV-*` ID로 추적한다.
- 근거가 아직 부족하면 삭제하지 말고 `Open Evidence Gaps`에 남긴다.

---

## 근거 영역 요약

INT-001 / 2026-11-21 / Build·Verify. MS-001~006·008·009 Done, MS-007 In Progress(TASK-025 S4, TASK-024·026 남음). 현재 HEAD 회귀·종단 확인은 [EV-110](#ev-110), 일정 판정은 [EV-089](#ev-089), 성능 근거는 [EV-064](#ev-064)~[EV-070](#ev-070)·[EV-097](#ev-097)~[EV-105](#ev-105), UPS 시뮬레이션은 [EV-043](#ev-043)이다. native·3 OS·24h·실사용처는 Not Run(GAP-004, TASK-024·026). Gate 판정은 [quality_gate](quality_gate.md#dot-logger-gate-45-판정--2026-11-21).

## Evidence Index

<a id="ev-001"></a>
### EV-001 — TASK-002 구성·공개 API·도구체인·의존성

- 대상: 코드 커밋 `5f8cee9`. `ace6d1a` 위 작업 트리에서 검증한 소스와 commit blob의 SHA-256이 일치함을 세션 마감 시 확인했다. 기계 판독 결과·소스 SHA-256(비공개 원시 근거: `imported_context/task_002_2026-10-26/results.json`)에 각 소스/manifest·lock/CI/script의 검증 대상 hash를 기록했다.
- 실행: 2026-10-26 / AI / Ubuntu 26.04.1 x86_64 / 개발 Rust 1.96.0·MSRV 1.85.0 / 실제 R1·로봇 수락 환경 아님.
- TDD: API 미구현 Red(비공개 원시 근거: `imported_context/task_002_2026-10-26/red-missing-api.log`), 잘못된 구성 수락 Red(비공개 원시 근거: `imported_context/task_002_2026-10-26/red-behavior.log`) 후 최소 검증 구현. 최종 구성 테스트 13개, 전체 feature 의존성 probe 6개, 불변 구성 compile-fail doctest 1개 Pass. feature별 활성 probe 수는 다르다.

| 범위·명령 | 결과·원문 |
|---|---|
| `python3 scripts/check-feature-matrix.py --toolchain 1.96.0` | 16 조합·독립 public consumer·core에 네트워크/압축 의존 없음 Pass / 로그(비공개 원시 근거: `imported_context/task_002_2026-10-26/features-1.96.0.log`) |
| 같은 script `--toolchain 1.85.0` | 16 조합·consumer·doctest Pass / 로그(비공개 원시 근거: `imported_context/task_002_2026-10-26/features-1.85.0.log`) |
| `cargo fmt --all --check` | Pass |
| `cargo clippy --workspace --all-targets --all-features --locked -- -D warnings` | 1.96.0 Pass(비공개 원시 근거: `imported_context/task_002_2026-10-26/clippy-1.96.0.log`), 1.85.0 Pass(비공개 원시 근거: `imported_context/task_002_2026-10-26/clippy-1.85.0.log`) |
| `RUSTDOCFLAGS='-D warnings' cargo doc --workspace --all-features --no-deps --locked` | 1.96.0 Pass(비공개 원시 근거: `imported_context/task_002_2026-10-26/rustdoc.log`) |
| `cargo audit --no-fetch --deny unsound --json` / cargo-audit 0.22.2 | 최종 결과(비공개 원시 근거: `imported_context/task_002_2026-10-26/audit.json`): 취약점 0·unsound 0·unmaintained 1(`paste`, GAP-005). DB `a78282a1414d6c28cc228c4eae3570451affb0dc`, 2026-10-26 갱신 |
| Cargo metadata·lock·기존 dot-probe 비교 | 외부 177개 라이선스/버전 목록(비공개 원시 근거: `imported_context/task_002_2026-10-26/dependencies.json`), license metadata 누락 0. 배포 라이선스/고지 완료 판정은 아님 |

MCAP 0.25.0 선택 zstd 경로의 취약점 3·zstd-safe unsound 10건은 Human 승인 ADR-010의 MCAP 0.26.0 적용 후 해소됐다. Tokio unsound 1건은 1.51.6 patch로 해소했다. 과거 선택 기준과 변경 근거는 ADR-009·010/세션 로그에 보존한다.

유효 범위는 TASK-002의 시작 전 구성/API·의존성 호환뿐이다. runtime `build`·수집·worker 적용·실제 파일 API·실제 할당 상한·내구성·종료는 후속 Task다. TC-001의 CLI 대조/실행 자원 정리와 다른 TC·실장비는 이 결과로 Pass 처리하지 않는다. 로컬 결과와 아래 native CI 결과의 환경 범위를 구분한다.

### native CI — 2026-10-27

- GitHub: [비공개 저장소](https://github.com/lim8603/dot-logger) / [Rust contracts](https://github.com/lim8603/dot-logger/actions/runs/40504484501) / run `40504484501`, attempt 1, push 이벤트 / 최종 `success`. 기존 main 이력 7개 커밋을 보존했다.
- 대상: `24522e78b668a0e052232bb0857cc4962c00f95a`. 코드·테스트·workflow·manifest/lock·script의 SHA-256이 기존 로컬 검증 revision `5f8cee9140f0784e528b7c45ccff9150b1b1f35a`와 모두 일치함을 확인했다. 문서 이력만 추가된 revision이다.
- 실행 주체: AI가 게시·결과 수집, GitHub hosted runner가 실제 실행. 실행 metadata·step 결과·소스/log SHA-256(비공개 원시 근거: `imported_context/task_002_native_ci_2026-10-27/results.json`)과 각 원본 job 로그를 보존했다.

| 조합 / rustc host | 결과 | 근거 |
|---|---|---|
| contracts (windows-2025, 1.85.0) / `x86_64-pc-windows-msvc` | Pass — 16 feature·consumer·clippy·rustdoc, fmt는 1.96.0 | [job](https://github.com/lim8603/dot-logger/actions/runs/40504484501/job/122190178028) · 원본 로그(비공개 원시 근거: `imported_context/task_002_native_ci_2026-10-27/contracts-windows-2025-1.85.0.log`) |
| contracts (macos-14, 1.96.0) / `aarch64-apple-darwin` | Pass — 16 feature·consumer·clippy·rustdoc, fmt는 1.96.0 | [job](https://github.com/lim8603/dot-logger/actions/runs/40504484501/job/122190178126) · 원본 로그(비공개 원시 근거: `imported_context/task_002_native_ci_2026-10-27/contracts-macos-14-1.96.0.log`) |
| contracts (ubuntu-24.04, 1.85.0) / `x86_64-unknown-linux-gnu` | Pass — 16 feature·consumer·clippy·rustdoc, fmt는 1.96.0 | [job](https://github.com/lim8603/dot-logger/actions/runs/40504484501/job/122190178216) · 원본 로그(비공개 원시 근거: `imported_context/task_002_native_ci_2026-10-27/contracts-ubuntu-24.04-1.85.0.log`) |
| contracts (ubuntu-24.04, 1.96.0) / `x86_64-unknown-linux-gnu` | Pass — 16 feature·consumer·clippy·rustdoc, fmt는 1.96.0 | [job](https://github.com/lim8603/dot-logger/actions/runs/40504484501/job/122190178235) · 원본 로그(비공개 원시 근거: `imported_context/task_002_native_ci_2026-10-27/contracts-ubuntu-24.04-1.96.0.log`) |
| contracts (windows-2025, 1.96.0) / `x86_64-pc-windows-msvc` | Pass — 16 feature·consumer·clippy·rustdoc, fmt는 1.96.0 | [job](https://github.com/lim8603/dot-logger/actions/runs/40504484501/job/122190178270) · 원본 로그(비공개 원시 근거: `imported_context/task_002_native_ci_2026-10-27/contracts-windows-2025-1.96.0.log`) |
| contracts (macos-14, 1.85.0) / `aarch64-apple-darwin` | Pass — 16 feature·consumer·clippy·rustdoc, fmt는 1.96.0 | [job](https://github.com/lim8603/dot-logger/actions/runs/40504484501/job/122190178345) · 원본 로그(비공개 원시 근거: `imported_context/task_002_native_ci_2026-10-27/contracts-macos-14-1.85.0.log`) |
| audit / Ubuntu 24.04·Rust 1.96.0·cargo-audit 0.22.2 | Pass — `cargo +1.96.0 audit --deny unsound`, 취약점/unsound 0·기존 paste 경고 1 | [job](https://github.com/lim8603/dot-logger/actions/runs/40504484501/job/122190177723) · 원본 로그(비공개 원시 근거: `imported_context/task_002_native_ci_2026-10-27/audit.log`) |

6개 구성 작업과 audit 총 7개 작업 Pass. GAP-004는 이 hosted native CI 범위에서 Closed다. Windows Server 2025는 Windows 11 수락을 대신하지 않으며 Ubuntu hosted 환경도 PREEMPT_RT·실제 장비/성능/UPS 수락 근거가 아니다. GAP-001·002·005는 유지한다. TASK-002는 Human 구현 리뷰·기존 로컬 Pass·이 native CI를 근거로 Done이다.

결과 문서·원본 로그만 추가하는 후속 `docs(cowork)` 커밋은 `[skip ci]`로 게시한다. 코드·테스트·CI·lock의 검증 hash는 유지되므로 관련 없는 문서 변경으로 동일 검사를 반복하지 않는다.

### Human 구현 리뷰 — 2026-10-27

사용자가 TASK-002 요약보고 후 「승인하고」로 구현 리뷰를 승인했다. 대상 구현은 `5f8cee9`, 로컬 검증은 위 EV-001이다. GitHub MCP 연결·본인 계정 저장소 생성·업로드도 요청했다. native CI는 같은 날 위 7개 작업 Pass로 완료했고 GAP-004를 hosted native CI 범위에서 Closed로 갱신했다.

<a id="ev-002"></a>
### EV-002 — TASK-003 소형 수집·예약·일반 대기

- 대상: base `3cab15f5298fefa1bd985267f1a32c8238a53053` 위 dirty 작업 트리. capture 모듈/통합 시험·고정 오류 resource·공개 consumer·test-only allocator guard·workspace/lock/script 변경. 결과·20개 소스/manifest SHA-256(비공개 원시 근거: `imported_context/task_003_2026-10-27/results.json`)으로 검증 내용을 고정했다. 외부 의존성 pin은 변경하지 않았다.
- 코드 커밋: `8f8d2dc51583463ca4912cf9a68f5976f7ba982f`. EV-002의 20개 소스/manifest SHA-256과 commit blob 일치를 확인했다. Human 구현 리뷰는 2026-10-27 「승인」으로 완료됐다.
- 실행: 2026-10-27 / AI / Ubuntu 26.04.1 x86_64 / Rust 1.96.0·MSRV 1.85.0. 실제 R1·PREEMPT_RT 환경이 아니다.
- TDD: capture API 부재 Red(비공개 원시 근거: `imported_context/task_003_2026-10-27/red-missing-api.log`), 포화/deadline 잘못된 수락 Red(비공개 원시 근거: `imported_context/task_003_2026-10-27/red-behavior.log`), 확장 동작 Red(비공개 원시 근거: `imported_context/task_003_2026-10-27/red-extended.log`) → 최소 구현·리팩토링 → 최종 workspace all-features Green(비공개 원시 근거: `imported_context/task_003_2026-10-27/green-final.log`).
- 제품 코드: [`capture`](../../crates/dot-logger/src/capture/mod.rs), [고정 입력/결과 타입](../../crates/dot-logger/src/capture/types.rs). [소형 통합 시험](../../crates/dot-logger/tests/tc_002_capture.rs) 16개, [private 경계](../../crates/dot-logger/src/capture/tests.rs) 2개, 신규 수명 compile-fail 4개, [allocator guard](../../tests/rt-allocation/src/tests.rs) 1개 Pass. 기존 구성·의존성 회귀도 통과했다.

| 범위·명령 | 결과·원문 |
|---|---|
| `python3 scripts/check-feature-matrix.py --toolchain 1.96.0` | 16 feature·독립 public consumer 수집 왕복·core 의존 격리·allocator guard Pass / 로그(비공개 원시 근거: `imported_context/task_003_2026-10-27/features-1.96.0.log`) |
| 같은 script `--toolchain 1.85.0` | 같은 범위 Pass / 로그(비공개 원시 근거: `imported_context/task_003_2026-10-27/features-1.85.0.log`) |
| `cargo fmt --all --check`, `git diff --check` | Pass / fmt(비공개 원시 근거: `imported_context/task_003_2026-10-27/fmt.log`) |
| `cargo +<version> clippy --workspace --all-targets --all-features --locked -- -D warnings` | 1.96.0 Pass(비공개 원시 근거: `imported_context/task_003_2026-10-27/clippy-1.96.0.log`), 1.85.0 Pass(비공개 원시 근거: `imported_context/task_003_2026-10-27/clippy-1.85.0.log`) |
| `RUSTDOCFLAGS='-D warnings' cargo +<version> doc --workspace --all-features --no-deps --locked` | 1.96.0 Pass(비공개 원시 근거: `imported_context/task_003_2026-10-27/rustdoc-1.96.0.log`), 1.85.0 Pass(비공개 원시 근거: `imported_context/task_003_2026-10-27/rustdoc-1.85.0.log`) |

수락/포화·동등 취급·명시/채널/레벨 중요도·입력 mutation 불영향·생산자별 FIFO·2생산자 8,000건 동시 수집·고정 metadata·채널/schema/크기 오류·필터 생략·일반 deadline/재개/close·예산 경계·sequence 소진/카운터 wrap을 검증했다. Important bytes는 Normal 미소비 슬롯 수 × 최대 슬롯 bytes를 제한해 보호한다. envelope/bytes는 safe rtrb chunk API로만 접근하며 bytes 게시 후 envelope 게시, bytes 반환 후 envelope 반환 순서를 유지한다.

allocator guard는 TLS의 실제 할당/해제 감지 보정 후 소형 수락·거절·생략·close·마지막 borrowed 핸들 소멸 구간 **0 allocation / 0 deallocation**을 확인했다. owner 최종 해제는 일반 경로에서 실제 deallocation을 확인했다. instrumentation의 `GlobalAlloc` unsafe는 독립 test-only package의 해당 모듈에 한정하며 제품 crate의 `unsafe_code = forbid`는 그대로다. 저장소 예열은 메모리 잠금/실제 RT 지연 합격을 뜻하지 않는다.

유효 범위는 소형 ingress다. `CaptureReceipt`는 입력 인수만 나타내며 최종 SessionOwner/build·원본 pool/loan·fanout·완료 window·sync/실제 shutdown·파일 API·p99·장비/전원 검증은 미실행이다. TC-002 전체와 Gate 4/5를 Pass로 바꾸지 않는다. 원본 메모리 순서 모델은 TASK-004다. Human 리뷰는 2026-10-27 「승인」으로 완료됐다. 아래 변경분 native CI·audit도 Pass다. TASK-002의 기존 Pass는 해당 revision의 이력으로 유지하며 GAP-004는 현재 변경분까지 hosted native CI 범위 Closed다.

### TASK-003 native CI — 2026-10-27

- [Rust contracts](https://github.com/lim8603/dot-logger/actions/runs/40512793054) / run `40512793054`, attempt 1, push 이벤트 / 최종 `success`.
- 대상 `2b90b3e63b9684c24b9c6f4d7e2c713713b452a9`와 코드 `8f8d2dc51583463ca4912cf9a68f5976f7ba982f`의 20개 소스/manifest SHA-256이 EV-002 로컬 검증 내용과 일치한다. 승인 후 소스 변경은 없다.
- 실행 주체: AI가 게시·결과 수집, GitHub hosted runner가 실제 실행. metadata·step 결과·소스/log SHA-256(비공개 원시 근거: `imported_context/task_003_native_ci_2026-10-27/results.json`)과 7개 원본 job 로그를 보존했다.

| 조합 | 결과 | 근거 |
|---|---|---|
| audit | Pass — 취약점/unsound 0·paste 유지보수 경고 1(GAP-005) | [job](https://github.com/lim8603/dot-logger/actions/runs/40512793054/job/122218654106) · 로그(비공개 원시 근거: `imported_context/task_003_native_ci_2026-10-27/audit.log`) |
| contracts (macos-14, 1.85.0) | Pass — 16 feature·consumer·할당 감시·clippy·rustdoc; 개발 Rust는 fmt 포함 | [job](https://github.com/lim8603/dot-logger/actions/runs/40512793054/job/122218654641) · 로그(비공개 원시 근거: `imported_context/task_003_native_ci_2026-10-27/macos-14-1.85.0.log`) |
| contracts (macos-14, 1.96.0) | Pass — 16 feature·consumer·할당 감시·clippy·rustdoc; 개발 Rust는 fmt 포함 | [job](https://github.com/lim8603/dot-logger/actions/runs/40512793054/job/122218654675) · 로그(비공개 원시 근거: `imported_context/task_003_native_ci_2026-10-27/macos-14-1.96.0.log`) |
| contracts (ubuntu-24.04, 1.85.0) | Pass — 16 feature·consumer·할당 감시·clippy·rustdoc; 개발 Rust는 fmt 포함 | [job](https://github.com/lim8603/dot-logger/actions/runs/40512793054/job/122218654773) · 로그(비공개 원시 근거: `imported_context/task_003_native_ci_2026-10-27/ubuntu-24.04-1.85.0.log`) |
| contracts (ubuntu-24.04, 1.96.0) | Pass — 16 feature·consumer·할당 감시·clippy·rustdoc; 개발 Rust는 fmt 포함 | [job](https://github.com/lim8603/dot-logger/actions/runs/40512793054/job/122218654848) · 로그(비공개 원시 근거: `imported_context/task_003_native_ci_2026-10-27/ubuntu-24.04-1.96.0.log`) |
| contracts (windows-2025, 1.85.0) | Pass — 16 feature·consumer·할당 감시·clippy·rustdoc; 개발 Rust는 fmt 포함 | [job](https://github.com/lim8603/dot-logger/actions/runs/40512793054/job/122218654800) · 로그(비공개 원시 근거: `imported_context/task_003_native_ci_2026-10-27/windows-2025-1.85.0.log`) |
| contracts (windows-2025, 1.96.0) | Pass — 16 feature·consumer·할당 감시·clippy·rustdoc; 개발 Rust는 fmt 포함 | [job](https://github.com/lim8603/dot-logger/actions/runs/40512793054/job/122218654649) · 로그(비공개 원시 근거: `imported_context/task_003_native_ci_2026-10-27/windows-2025-1.96.0.log`) |

6개 구성 작업과 audit 총 7개 작업 Pass. TASK-003 Done·GAP-004 Closed(hosted native CI 범위). Windows Server 2025는 Windows 11, Ubuntu hosted는 PREEMPT_RT/실장비 수락을 대신하지 않는다. 원본 풀·회수/메모리 순서 모델·분배/완료·파일·p99·전원 차단 검증은 잔여다. GAP-001·002·005와 Gate 4/5 Not Ready를 유지한다.

<a id="ev-003"></a>
### EV-003 — TASK-004 원본 풀·수명·반환

- 대상: base `d5759c24990bf3a328b3aec2a311b6cfec26aa49` 위 dirty 작업 트리. pool·capture 연동·원본 시험/allocator guard·scope 예제·package lint·CI/feature script 변경. 기계 판독 결과·24개 소스/manifest SHA-256(비공개 원시 근거: `imported_context/task_004_2026-10-27/results.json`)으로 검증 대상을 고정했다. Cargo.lock·외부 dependency는 변경하지 않았다.
- 코드 커밋 `4a9ae56b71768579a20f65b6d50b14bd6f4aab0f`와 EV-003의24개 source/manifest SHA-256이 일치한다. Human 구현 리뷰·게시 요청은 2026-10-27 승인됐다.
- 실행: 2026-10-27 / AI / Ubuntu 26.04.1 x86_64 / Rust 1.96.0·MSRV 1.85.0 / 검증 전용 Miri nightly-2026-10-26. 실제 R1·PREEMPT_RT 수락 환경이 아니다.
- TDD: 원본 API 부재 Red(비공개 원시 근거: `imported_context/task_004_2026-10-27/red-missing-api.log`), 회수 미구현 Red(비공개 원시 근거: `imported_context/task_004_2026-10-27/red-behavior.log`), 범위 밖 generation alias Red(비공개 원시 근거: `imported_context/task_004_2026-10-27/red-generation.log`) 후 구현·리팩토링 → 최종 workspace Green(비공개 원시 근거: `imported_context/task_004_2026-10-27/green-final.log`).
- 코드: [원본 풀/공개 guard](../../crates/dot-logger/src/pool/mod.rs), [원자 상태·UnsafeCell Safety 경계](../../crates/dot-logger/src/pool/storage.rs), [생산자별 혼합 ingress](../../crates/dot-logger/src/capture/mod.rs). [원본 통합 시험](../../crates/dot-logger/tests/tc_002_pool.rs) 17개, 신규 storage 경계 4개, 신규 compile-fail 7개, [원본 allocation guard](../../tests/rt-allocation/src/tests.rs) 1개 Pass. 기존 소형·구성·의존성 회귀도 Pass다.

| 명령·범위 | 결과·근거 |
|---|---|
| `python3 scripts/check-feature-matrix.py --toolchain 1.96.0` | 16 feature·독립 consumer·기존/원본 allocator guard·scoped_capture 예제 Pass / 로그(비공개 원시 근거: `imported_context/task_004_2026-10-27/features-1.96.0.log`) |
| 같은 script `--toolchain 1.85.0` | 같은 범위 Pass / 로그(비공개 원시 근거: `imported_context/task_004_2026-10-27/features-1.85.0.log`) |
| `cargo +<version> clippy --workspace --all-targets --all-features --locked -- -D warnings` | 1.96.0 Pass(비공개 원시 근거: `imported_context/task_004_2026-10-27/clippy-1.96.0.log`), 1.85.0 Pass(비공개 원시 근거: `imported_context/task_004_2026-10-27/clippy-1.85.0.log`) |
| `RUSTDOCFLAGS='-D warnings' cargo +<version> doc --workspace --all-features --no-deps --locked` | 1.96.0 Pass(비공개 원시 근거: `imported_context/task_004_2026-10-27/rustdoc-1.96.0.log`), 1.85.0 Pass(비공개 원시 근거: `imported_context/task_004_2026-10-27/rustdoc-1.85.0.log`) |
| `MIRIFLAGS='-Zmiri-strict-provenance -Zmiri-many-seeds=0..8' cargo +nightly-2026-10-26 miri test -p dot-logger --lib --test tc_002_pool --locked` | 8 seeds × lib 6개(기존2·신규4)+원본17개 Pass / 로그(비공개 원시 근거: `imported_context/task_004_2026-10-27/miri.log`) |
| `cargo fmt --all --check`, `git diff --check` | Pass / fmt(비공개 원시 근거: `imported_context/task_004_2026-10-27/fmt.log`) |

원본 거절/생략은 동일 slot·generation·pointer·내용의 Loan을 반환한다. 대여 단계부터 Normal의 Important bytes 점유를 막고, 수락 뒤 `try_take_raw`의 불변 reader는 같은 payload pointer를 사용한다. `try_read`의 일반 복사 경로는 별도다. Queued/InUse/Loaned는 회수하지 않고 마지막 guard/borrow 종료 뒤 ReturnPending만 한정 스캔으로 Free로 바꾼다. 원본과 소형은 한 FIFO/sequence를 사용하며 물리 원본 payload·슬롯 metadata·큐 예산을 중복 계산하지 않는다.

원본 allocator guard는 대여·거절·생략·포화된 반환 알림·reader Drop·마지막 RT handle Drop 구간 **allocation/deallocation 0/0**, owner 일반 Drop의 실제 deallocation을 확인했다. 사전 할당/예열은 page locking이나 실제 RT 지연 합격을 뜻하지 않는다. generation+state를 한 atomic word로 비교하고, 범위 밖/stale/중복 token을 차단하며 소진 시 Retired로 유지한다. workspace forbid는 유지하되 dot-logger package만 deny/private pool-storage allow로 설정했다. Sync/UnsafeCell 접근은 해당 모듈에 격리했고 나머지 RT 경로에 callback/I/O/잠금/무한 재시도를 넣지 않았다. 이 unsafe 예외도 Human 구현 리뷰에 포함한다.

Miri는 [공식 사용법](https://github.com/rust-lang/miri#using-miri)과 [다중 seed 실행](https://github.com/rust-lang/miri#testing-multiple-different-executions)에 따라 실행했다. 위 Pass는 실행한 입력/seed의 해석 결과이며 모든 interleaving의 완전한 모델 검사나 soundness 증명이 아니다. 신규 raw-memory CI job에도 동일 명령을 넣었으나 이 변경분 native CI는 미실행이다.

**dot-probe 수명 검토:** 현재 process/control/safety의 'static spawn과 shutdown join 경로를 읽기 전용으로 조사했다. 관측 revision·4개 파일 SHA-256은 results.json에 보존했다. borrowed Producer의 직접 주입에는 생성부/run entry point 변경이 필요하다. [scoped_capture 예제](../../examples/scoped_capture.rs)는 owner를 가진 'static 관리 host 내부의 scoped RT worker·join→drain/reclaim→owner Drop을 두 Rust에서 실제 실행했다. 실제 앱 연결/실장비 검증은 TASK-026이며 dot-probe 파일은 수정하지 않았다. T1은 미도래다.

유효 범위는 원본 풀·입력 수집·수명/반환과 수명 prototype이다. fanout·대상별 완료/이력·파일/durability·실제 shutdown·실제 dot-probe 어댑터·p99/장비/전원 수락은 미실행이다. Human 리뷰 승인·native CI 대기·변경분 native CI 대기(기존 6개 OS/Rust + audit + raw-memory = 8개 job)이며 TC-002 전체·MS-002·Gate 4/5를 Pass로 바꾸지 않는다. 새 RustSec audit은 미실행이고 외부 dependency pin은 동일하다.

### TASK-004 native CI 시도·계정 사유 차단 — 2026-10-27

- 코드 `4a9ae56b71768579a20f65b6d50b14bd6f4aab0f`·승인 문서 `0cafb5cc669475478bd04d891f165dea59cfb713` 게시 후 [run 40520558735](https://github.com/lim8603/dot-logger/actions/runs/40520558735), attempt 1, push 이벤트 / GitHub 결론 failure.
- 6개 OS/Rust + audit + raw-memory 총 **8개 job 모두 runner_name 비어 있음·steps 0개**다. 공통 failure annotation은 최근 account payments 실패 또는 spending limit 증액 필요를 안내한다. 둘 중 실제 계정 원인은 확정하지 않았다. 원본 run/job/check annotations(비공개 원시 근거: `imported_context/task_004_native_ci_2026-10-27/failure.json`)·분류/24개 source hash/다음 조건(비공개 원시 근거: `imported_context/task_004_native_ci_2026-10-27/results.json`)을 보존했다.
- CI 대상과 EV-003 source/manifest 24개 hash 일치. 시험 실행 전 인프라 차단이므로 제품/native 시험·fresh audit·CI Miri는 **Not Run / Not Verified**다. 첫 job 로그 API는 404(blob 없음)였고 실행 로그를 생성하지 않는다. 기존 로컬/Miri Pass·Human 승인은 유지한다.
- TASK-004는 In Progress·GAP-004 Open으로 남긴다. Human이 GitHub Billing & plans의 결제/한도 조건을 확인한 뒤 동일 workflow를 재실행해 8개 job을 확인한다. 계정/과금 설정을 변경하지 않았고 원인이 그대로인 재시도는 하지 않았다. TASK-003의 마지막 native Pass는 기존 revision의 이력이다.

<a id="ev-004"></a>
### EV-004 — TASK-005 분배·출력 격리·예산

- 대상: base `0f2ad6e` 위 dirty 작업 트리. routing/·capture peek/등록 metadata·Output resource·독립 consumer·allocator 계측·raw-memory CI recipe. 기계 판독 결과·27개 source/manifest SHA-256(비공개 원시 근거: `imported_context/task_005_2026-10-28/results.json`)으로 소스 범위를 고정했다. 외부 dependency/Cargo.lock·private pool/storage unsafe 경계·RT producer/loan API는 변경하지 않았다.
- 실행: 2026-10-28 / AI / Ubuntu 26.04.1 x86_64 / Rust 1.85.0·1.96.0 / Miri nightly-2026-10-26. R1·PREEMPT_RT·native Windows/macOS 환경이 아니다.
- TDD: API 부재는 보조 기록(비공개 원시 근거: `imported_context/task_005_2026-10-28/red-missing-api.log`)이며, 실제 분배 미구현 Red(비공개 원시 근거: `imported_context/task_005_2026-10-28/red-behavior.log`) → 최소 분배 구현, 불충분한 small copy 예산 Red(비공개 원시 근거: `imported_context/task_005_2026-10-28/red-boundaries.log`) → startup 거절, byte quantum을 단일 최대 payload로 자른 문제 Red(비공개 원시 근거: `imported_context/task_005_2026-10-28/red-byte-quantum.log`) → credit cap 수정, 실제 풀과 다른 설정 Red(비공개 원시 근거: `imported_context/task_005_2026-10-28/red-pool-layout.log`) → concrete small/raw slots·slot bytes 등록 대조 → Green/회귀를 확인했다.
- 코드: [`routing/`](../../crates/dot-logger/src/routing/)·[`tc_003_routing.rs`](../../crates/dot-logger/tests/tc_003_routing.rs). 초기 route revision·required/optional 고정, FIFO·record/byte deficit·turn 한도, 대상별 queue/retry/active IO slots/bytes·시도/age·명시 drop/expiry/cancel, raw 공유/마지막 guard 회수, small copy/shared metadata 제한을 검증했다. 짧은 event 버퍼는 작업을 남기며 `fault`는 이전 event prefix와 실패 head를 보존한다.

| 명령·범위 | 결과·근거 |
|---|---|
| `cargo +1.96.0 test --workspace --locked` | 분배 통합19·신규 compile-fail3 포함 기존 회귀 Pass / Green(비공개 원시 근거: `imported_context/task_005_2026-10-28/green-final.log`) |
| `python3 scripts/check-feature-matrix.py --toolchain <version>` | 각16 feature·capture→routing→target guard 독립 consumer·기존 RT guard·scoped 예제 Pass / 1.85.0(비공개 원시 근거: `imported_context/task_005_2026-10-28/features-1.85.0.log`), 1.96.0(비공개 원시 근거: `imported_context/task_005_2026-10-28/features-1.96.0.log`) |
| `cargo +<version> clippy --workspace --all-targets --all-features --locked -- -D warnings` | 두 Rust Pass / 1.85.0(비공개 원시 근거: `imported_context/task_005_2026-10-28/clippy-1.85.0.log`), 1.96.0(비공개 원시 근거: `imported_context/task_005_2026-10-28/clippy-1.96.0.log`) |
| `RUSTDOCFLAGS='-D warnings' cargo +<version> doc --workspace --all-features --no-deps --locked` | 두 Rust Pass / 1.85.0(비공개 원시 근거: `imported_context/task_005_2026-10-28/rustdoc-1.85.0.log`), 1.96.0(비공개 원시 근거: `imported_context/task_005_2026-10-28/rustdoc-1.96.0.log`) |
| `cargo +<version> test -p dot-logger-rt-allocation --locked -- --nocapture` | 두 기존 RT guard 0/0; 신규 일반 분배 구성/생성→포화256회/512건→최종 해제 요청 bytes peak2368 / 예약2816 / 잔여0 / 1.85.0(비공개 원시 근거: `imported_context/task_005_2026-10-28/allocator-1.85.0.log`), 1.96.0(비공개 원시 근거: `imported_context/task_005_2026-10-28/allocator.log`) |
| `MIRIFLAGS='-Zmiri-strict-provenance -Zmiri-many-seeds=0..8' cargo +nightly-2026-10-26 miri test -p dot-logger --test tc_003_routing --locked` | 19 통합 ×8 seeds Pass, cross-thread 원본 guard 유지/최종 회수 포함 / Miri(비공개 원시 근거: `imported_context/task_005_2026-10-28/miri-routing.log`) |
| `cargo fmt --all --check`, `git diff --check` | Pass / fmt(비공개 원시 근거: `imported_context/task_005_2026-10-28/fmt.log`), diff(비공개 원시 근거: `imported_context/task_005_2026-10-28/diff-check.log`) |

물리 원본 풀은 미사용/ReturnPending 포함 raw 예약 한 번이며, output별 보유 원인(논리 bytes/refs)을 별도로 보고한다. 소형 payload는 일반 경로에서 한 번 복사해 공유하고 최종 guard 후 bytes/header 예약을 반환한다. 큐/retry/진행 IO를 합산하므로 reader가 FIFO에서 꺼내도 예산을 우회하지 않는다. 계측 peak는 해당 구성이 System allocator에 요청한 bytes이며 allocator 내부 metadata/rounding·RSS·page cache·실제 worker 비용의 측정이 아니다. Miri는 실행한 입력/8 seeds의 검사이며 모든 interleaving/메모리 안전성의 완전한 증명이 아니다.

후속: `Enqueued`는 FIFO 진입뿐이다. 완료 window/수락 예산 통합·sync·실제 shutdown·파일 writer·실제 앱/장비 검증은 TASK-006 이후다. raw IO guard를 취소/기한으로 강제 무효화하지 않으며 queued cancel/expiry 배출은 reader 구동이 필요하다. 전역 shared slots/small copy bytes 고갈은 입력을 지연할 수 있어 보편적 성능 격리 보장은 아니다. TC-003 전체·MS-002·Gate4/5 Pass로 승격하지 않는다.

Human 구현 리뷰는 2026-10-28 「승인」으로 완료됐다. native CI/fresh audit Not Run. 사용량 소진이 확인돼 계정 조회/차단 재시도 없이 로컬 검증만 수행했다. raw-memory recipe에 `--test tc_003_routing`을 추가했으나 hosted 실행 증거는 아니다. 공개 전환/계정 변경/commit/push도 수행하지 않았다. TASK-004 native 검증 이월 상태와 승인은 유지한다.

<a id="ev-005"></a>
### EV-005 — TASK-006 완료 추적·명시 sync·종료

- 대상: base `0f2ad6e` 위 dirty worktree(승인된 TASK-005 + TASK-006). 결과·36개 source/manifest SHA-256 및 EV-004 이후 변경 목록(비공개 원시 근거: `imported_context/task_006_2026-10-28/results.json`)으로 고정했다. 신규 completion/control·tracked capture/routing feedback·독립 consumer/allocator·CI recipe가 대상이다. 기존 EV-004 source(비공개 원시 근거: `imported_context/task_005_2026-10-28/results.json`)는 당시 승인 revision의 이력으로 보존한다. private pool/storage unsafe·dependency/Cargo.lock은 변경하지 않았다.
- 실행: 2026-10-28 / AI / Ubuntu 26.04.1 x86_64 / Rust 1.85.0·1.96.0 / Miri nightly-2026-10-26. 실제 R1·PREEMPT_RT·Windows/macOS native 환경이 아니다.
- TDD: API 부재 보조 기록(비공개 원시 근거: `imported_context/task_006_2026-10-28/red-missing-api.log`), seq 공백/완료 게시 미구현 Red(비공개 원시 근거: `imported_context/task_006_2026-10-28/red-behavior.log`), deadline shutdown 미구현 Red(비공개 원시 근거: `imported_context/task_006_2026-10-28/red-control.log`), 동일 target sync IO 중첩 Red(비공개 원시 근거: `imported_context/task_006_2026-10-28/red-overlapping-sync.log`) 및 명시 무라우팅 기록의 이력 age Red(비공개 원시 근거: `imported_context/task_006_2026-10-28/red-unrouted-age.log`) 후 구현/분리·실패 경계·회귀 검증.
- 통합: 완료12·control14 = **신규26개**, private publication 경계2개·신규 guard 수명 compile-fail2개. window 포화/미완료 미재사용·sequence·동일 loan 거절/skip·Written+SyncFailure·capability·고정 range/page/permit·timeout/cancel·이력 age/retire/수량 대조·feedback Busy·stale Drop·명시 barrier/frozen cutoff·동일 target 직렬화·sync/session/epoch/generation·기한 중 IO·대여 loan·normal slot 포화 중 shutdown slot·close/record 경합을 검사했다.

| 명령·범위 | 결과·근거 |
|---|---|
| `cargo +1.96.0 test --workspace --locked` | 신규 완료/제어25·경계2·compile-fail2 및 기존 구성/소형/원본/분배 회귀 Pass / workspace(비공개 원시 근거: `imported_context/task_006_2026-10-28/workspace.log`) |
| `python3 scripts/check-feature-matrix.py --toolchain <version>` | 두 Rust 각16 feature·독립 tracked consumer·기존/신규 allocator guard·scoped 예제 Pass / 1.85.0(비공개 원시 근거: `imported_context/task_006_2026-10-28/features-1.85.0.log`), 1.96.0(비공개 원시 근거: `imported_context/task_006_2026-10-28/features-1.96.0.log`) |
| `cargo +<version> clippy --workspace --all-targets --all-features --locked -- -D warnings` | 두 Rust Pass / 1.85.0(비공개 원시 근거: `imported_context/task_006_2026-10-28/clippy-1.85.0.log`), 1.96.0(비공개 원시 근거: `imported_context/task_006_2026-10-28/clippy-1.96.0.log`) |
| `RUSTDOCFLAGS='-D warnings' cargo +<version> doc --workspace --all-features --no-deps --locked` | 두 Rust Pass / 1.85.0(비공개 원시 근거: `imported_context/task_006_2026-10-28/rustdoc-1.85.0.log`), 1.96.0(비공개 원시 근거: `imported_context/task_006_2026-10-28/rustdoc-1.96.0.log`) |
| `cargo +<version> test -p dot-logger-rt-allocation --locked -- --nocapture` | 기존 소형/원본·신규 tracked RT guard **allocation/deallocation 0/0**. 구성/생성부터 query+sync128회·shutdown/최종 해제 요청 bytes **peak11570 / concrete 예약14962 / 잔여0**. 기존 routing 반복 포화 guard도 Pass / 1.85.0(비공개 원시 근거: `imported_context/task_006_2026-10-28/allocator-1.85.0.log`), 1.96.0(비공개 원시 근거: `imported_context/task_006_2026-10-28/allocator-1.96.0.log`) |
| `MIRIFLAGS='-Zmiri-strict-provenance -Zmiri-many-seeds=0..8' cargo +nightly-2026-10-26 miri test -p dot-logger --lib --test tc_002_pool --test tc_003_routing --test tc_003_completion --test tc_003_control --locked` | lib8 + raw17 + routing19 + completion12 + control14 = **70 tests ×8 seeds =560** interpreted tests Pass / Miri(비공개 원시 근거: `imported_context/task_006_2026-10-28/miri.log`) |
| `cargo fmt --all --check`, `git diff --check` | Pass / fmt(비공개 원시 근거: `imported_context/task_006_2026-10-28/fmt.log`), diff(비공개 원시 근거: `imported_context/task_006_2026-10-28/diff-check.log`) |

유효 범위: bounded metadata admission/receipt/query・단계별 확인과 제어 coordinator다. writer 대역의 명시 acknowledgment로 capture→routing→Written→sync→shutdown을 실행했고 completion 조회만으로 sync가 시작되지 않음을 검증했다. 진행 중 IO/loan·피드백·반납이 남으면 Incomplete이며 deadline 뒤 같은 owner로 cleanup하고 실제 접근이 끝나기 전 메모리를 해제하지 않는다. Closed에도 대상 실패/불명·deadline 미준수가 보고될 수 있어 is_success를 별도로 확인한다. 앱 thread join은 애플리케이션 scoped host 책임이다.

물리 원본은 기존 raw 예약 한 번이며 completion/control metadata는 승인된 control 분할, routing refs/copies/feedback은 output 분할에 들어간다. controller 연결은 유일하고 metadata allocations 해제 후 lease를 반환한다. allocator 결과는 해당 시험의 요청 bytes이며 allocator 내부 metadata/rounding·RSS·OS caches·실제 worker 비용의 증거가 아니다. Miri도 실행한 입력/seed의 해석 검사이며 모든 interleaving이나 soundness의 완전한 증명이 아니다.

미실행: 실제 파일 IO/OS sync/rename·backend worker 기동·기록/복구·장비 durability/지연/처리량·Windows/macOS/PREEMPT_RT native·fresh audit. actual file adapter는 TASK-007 이후다. TC-003의 runtime 설정 변경/실제 worker/장비 경합, TC 전체·MS-002·Gate4/5 Pass로 승격하지 않는다. Human 리뷰는 2026-10-28 「승인, 커밋 푸쉬하고 세션 마무리해줘」로 승인됐다. native CI Not Run(사용량 소진·재확인 불필요 지시 유지). 동일 차단 재시도·계정/공개 변경은 하지 않았다. 승인 후 코드 커밋·초기 인증 차단과 해소·게시 완료는 아래 게시 기록에 보존한다. TASK-004/005 기존 구현 승인은 유지한다.

<a id="ev-006"></a>
### EV-006 — TASK-001~006 설계 대조·자가 리뷰

- 요청: 2026-10-28 Human 「이번 세션은 TASK-006까지 설계된대로 구현되었는지 체크 및 자가 리뷰」. 수정 구현·commit/push는 수행하지 않았다.
- 대상: `7253ee986bc3229f37dea0208f83e040fb7e01bc`. EV-005의 36개 source/manifest SHA-256이 현재 작업 트리와 전부 일치한다. 기존 EV-001~005의 실행 이력과 Human 승인은 보존하며, 새로 발견한 반례를 현 구현의 미해결 결함으로 추가한다.
- 방법: TASK-001~006·ADR-008·도메인/데이터/인터페이스 계약을 구성·수집·풀·분배·완료·제어 코드와 대조했다. 기존 feature/Miri 시험은 소스가 같아 반복하지 않았다. 신규 반례 3개만 격리한 git archive 복사본에서 Rust 1.85.0/1.96.0으로 실행했다. 원본 제품 코드·기존 제품 테스트·의존성·CI는 변경하지 않았다.
- 근거: 실행 요약·hash(비공개 원시 근거: `imported_context/self_review_task_001_006_2026-10-28/results.json`), 재현 실행기(비공개 원시 근거: `imported_context/self_review_task_001_006_2026-10-28/reproduce.py`), 공개 API 반례(비공개 원시 근거: `imported_context/self_review_task_001_006_2026-10-28/review_regressions.rs`), 분배 interleaving 반례(비공개 원시 근거: `imported_context/self_review_task_001_006_2026-10-28/review_routing.rs`). 실행 결과는 **두 Rust 각각 3개 계약 assertion 실패**이며, 제품 합격 시험으로 집계하지 않는다.

| 범위 | 대조 결과 |
|---|---|
| TASK-001 | 승인된 설계·ADR·실행 Task/검증 범위 연결 확인. 설계 기준선은 유지한다. |
| TASK-002 | 예산 합·overflow·quota·required capability·CPU 검증과 구현 경계 일치. 기존 EV-001 유지. |
| TASK-003 | 소형 복사·FIFO·중요 예약·레벨 매핑·일반 deadline 경로 확인. tracked 통합에서는 RV-002로 예약 보호가 깨진다. |
| TASK-004 | 동일 loan 반환·borrowed owner·generation/state·무해제 반환/유한 reclaim·private unsafe 경계 확인. 추가 결함은 확인하지 못했으며 기존 Miri는 모든 interleaving의 증명이 아니다. |
| TASK-005 | 유한 스케줄/출력/retry·공유 원본과 복사 예산 확인. TASK-006에서 연결한 completion feedback에 RV-001이 존재한다. |
| TASK-006 | bounded query/history·명시 sync·guard 유지·전용 shutdown slot 구현 확인. 아래 P1 3건으로 설계 충족 판정 보류. |

| ID / 우선순위 | 위치·계약 | 재현·영향·수정 검토 방향 |
|---|---|---|
| RV-001 / P1 | `completion/mod.rs:422` terminal 전이 검사, `routing/mod.rs:252` feedback; 인터페이스 §3.3·4.2·13.2 | 대상 FIFO 게시 후 `finish`의 Enqueued 반영 전에 writer가 IoFailure를 보고하면, 뒤늦은 Enqueued 확인이 InvalidTransition이 된다. feedback head가 남아 다음 turn도 같은 fault로 신규 분배를 중단한다. private 재현은 실제 submit→writer report→finish helper를 순서대로 구동해 가능한 동시 실행을 결정적으로 선택한다. 생산 코드 함수는 바꾸지 않았다. 실패 사실을 보존하면서 앞선 enqueue 확인의 역전 도착을 처리해야 한다. |
| RV-002 / P1 | `completion/mod.rs:572`, `capture/mod.rs:519`; 인터페이스 §9.2(모든 병목 자원의 Important 예약 보호) | PrioritizeImportant·input slots=8·Important reserve=2·completion window=2 구성을 허용한다. Normal 2개 수락 뒤 입력 예약이 남아 있어도 Important가 CompletionCapacity로 거절된다. 완료 예약에 중요도 분할/Normal 제한도, 이를 보장하는 구성 검사도 없다. 같은 producer의 미완료 Normal이 중요 완료 공간을 소진하지 못하도록 구성·수락 알고리즘을 검토해야 한다. |
| RV-003 / P1 | `control/mod.rs:479` queued sync 만료, `:334` Closing 거절, `:705` 종료 조건; 인터페이스 §10·13.2 | completion=Synced인 필수 대상에 Written 후 shutdown을 시작하고 sync가 시작되기 전에 deadline에 도달한다. 명령은 EXPIRED지만 receipt는 Pending이다. ingress/output/IO/loan/feedback 모두 0이어도 반복 cleanup은 Incomplete이고 next_sync는 None, 새 request_sync는 Closing이다. 같은 owner에서 후속 정리할 상태 전이가 없다. 성공을 꾸미지 않고 미완료 sync를 실패/불명으로 종결하거나, 안전한 후속 sync/cleanup 경로를 제공해야 한다. |
| RV-004 / P2(문서) | `README.md:4` | 현재 구현 설명이 TASK-002 구성 검증 단계에 머물러 TASK-003~006과 다르다. 현재 범위·미구현 파일/worker를 구분해 후속 문서 정렬이 필요하다. 이번 리뷰에서는 원문을 수정하지 않았다. |

판정: **설계대로 구현 완료라고 볼 수 없음 — P1 3건 미수정**. TASK-006 및 MS-002는 In Progress 유지, TASK-007 신규 개발 전에 결함 수정/회귀 검증을 권고한다. 기존 Human 승인을 취소하거나 설계를 변경한 것은 아니다. RV-002의 공개 구성/수락 의미, RV-003의 종료 결과 전이는 승인된 계약을 지키는 수정안을 먼저 구체화한다. 새 범위/계약 변경이 필요하면 H/J 기준을 적용한다.

미검증: 실제 파일/OS sync/worker·Windows/macOS/PREEMPT_RT native·실장비 성능/장애/전원 차단은 종전과 같다. GitHub 계정/사용량 조회·CI 실행/재시도·fresh audit는 수행하지 않았다. T1/T2 미도래, Gate 4/5 Not Ready 유지.

후속: 위 EV-006은 수정 전 `7253ee9`의 리뷰 이력이다. Human 수정/회귀 착수 지시 후 RV-001~004를 수정했고 현 결과는 EV-007을 따른다.

<a id="ev-007"></a>
### EV-007 — TASK-006 자가 리뷰 결함 수정·회귀

- 승인 범위: 2026-10-28 Human 「지금 수정과 회기 검증 진행해도 되겠어?」에 따른 RV-001~004 수정·회귀 착수. 수정분 Human 구현 리뷰·commit/push 승인을 대신하지 않는다.
- 대상: `7253ee9` 위 dirty worktree. 37개 source/manifest SHA-256·환경·명령·결과(비공개 원시 근거: `imported_context/task_006_review_fixes_2026-10-28/results.json`)로 고정한다(기존 EV-005의36개+README). completion/capture/control·회귀 시험·consumer·README가 변경됐으며 private pool/storage unsafe·dependency/lock·CI는 유지한다. EV-005/006의 과거 hash/판정은 보존한다.
- TDD: 정식 회귀 시험에서 feedback Red(비공개 원시 근거: `imported_context/task_006_review_fixes_2026-10-28/red-feedback.log`), Important Red(비공개 원시 근거: `imported_context/task_006_review_fixes_2026-10-28/red-priority.log`), shutdown Red(비공개 원시 근거: `imported_context/task_006_review_fixes_2026-10-28/red-shutdown.log`)를 먼저 확인했다. 환경/컴파일 실패가 아닌 계약 assertion 실패다. 수정 후 각 시험과 영향 회귀가 Pass했다.

| 결함 | 수정·회귀 결과 |
|---|---|
| RV-001 | 실패/폐기/불명을 유지하면서 늦게 도착한 Enqueued 사실만 병합한다. paused metadata→writer 실패→feedback 배출→다음 기록 분배까지 확인. 이후 Written/Synced의 terminal 덮어쓰기는 계속 거절한다. |
| RV-002 | producer별 R=max(small Important slots, raw Important slots), W≥R 검사. Normal은 다음 R개 cyclic slot의 재사용 가능성을 확인한 뒤 기존 단발 CAS로 수락한다. W=R은 Important 전용, TreatEqually의 R=0 유지. 원형 빈 hole/32회 wrap·소형/원본·동일 loan 반환·RT0/0을 확인했다. |
| RV-003 | 시작 전 만료된 전용 shutdown sync만 실제 자원/feedback·선행 일반 sync 정리 후 유한 cursor로 미확인 Synced를 Unknown 처리한다. Written·Expired·deadline 실패를 보존하고 같은 owner로 실패 Closed에 도달한다. 늦은 raw write/일반 sync 성공과 일반 요청 expiry 후 재요청을 검증했다. |
| RV-004 | README를 현재 코어/대역 writer와 실제 파일/worker 미구현 범위에 맞췄다. 오래된 audit 결과도 날짜를 명시했다. |

신규9개 = 완료 private1·완료 통합3·제어 통합4·allocator1. 현재 완료 통합15·제어18·lib9다. 전체 소비자 검증 중 기존 독립 consumer의 Important16/완료창8 불일치를 새 구성 검사에서 발견했다. 초기 실패(비공개 원시 근거: `imported_context/task_006_review_fixes_2026-10-28/features-1.85.0-initial.log`)를 보존하고 예제 window32/work_per_poll32로 정렬한 뒤 전체 검사했다.

| 명령·범위 | 결과·근거 |
|---|---|
| `python3 scripts/check-feature-matrix.py --toolchain <version>` | Rust1.85.0/1.96.0 각각16 feature·독립 consumer·scoped 예제·allocator 회귀 Pass / 1.85(비공개 원시 근거: `imported_context/task_006_review_fixes_2026-10-28/features-1.85.0.log`), 1.96(비공개 원시 근거: `imported_context/task_006_review_fixes_2026-10-28/features-1.96.0.log`) |
| `cargo +<version> clippy --workspace --all-targets --all-features --locked -- -D warnings` | 두 Rust Pass / 1.85(비공개 원시 근거: `imported_context/task_006_review_fixes_2026-10-28/clippy-1.85.0.log`), 1.96(비공개 원시 근거: `imported_context/task_006_review_fixes_2026-10-28/clippy-1.96.0.log`) |
| `RUSTDOCFLAGS='-D warnings' cargo +<version> doc --workspace --all-features --no-deps --locked` | 두 Rust Pass / 1.85(비공개 원시 근거: `imported_context/task_006_review_fixes_2026-10-28/rustdoc-1.85.0.log`), 1.96(비공개 원시 근거: `imported_context/task_006_review_fixes_2026-10-28/rustdoc-1.96.0.log`) |
| `cargo +<version> test -p dot-logger-rt-allocation --locked -- --nocapture` | 두 Rust6개 Pass. 기존/신규 Important small/raw admission·거절·마지막 RT handle Drop allocation/deallocation0/0. query/sync128회 requested peak11586 / concrete14978 / 최종 잔여0, routing512 records peak2656/output3168/잔여0 / 1.85(비공개 원시 근거: `imported_context/task_006_review_fixes_2026-10-28/allocator-1.85.0.log`), 1.96(비공개 원시 근거: `imported_context/task_006_review_fixes_2026-10-28/allocator-1.96.0.log`) |
| `MIRIFLAGS='-Zmiri-strict-provenance -Zmiri-many-seeds=0..8' cargo +nightly-2026-10-26 miri test -p dot-logger --lib --test tc_002_pool --test tc_003_routing --test tc_003_completion --test tc_003_control --locked` | lib9+raw17+routing19+completion15+control18 =78×8 seeds(624) Pass / Miri(비공개 원시 근거: `imported_context/task_006_review_fixes_2026-10-28/miri.log`) |
| `cargo +1.96.0 fmt --all --check`, `git diff --check` | Pass / fmt(비공개 원시 근거: `imported_context/task_006_review_fixes_2026-10-28/fmt.log`), source/문서 diff 검사 |

유효 범위: 로컬의 선언된 코어/대역 경로이며 RV-001~004 수정·회귀를 확인했다. Normal RT 경로에는 R개 상태 조회가 추가됐고 실제 p99는 미검증이다. 만료 shutdown의 Unknown은 실제 접근이 모두 끝난 뒤의 최종 정리 결과이며 성공 sync가 아니다. allocator 수치는 요청 bytes이며 allocator 내부/RSS/OS cache를 포함하지 않는다. Miri는 실행한 경로/seed의 해석 검사이며 모든 interleaving 증명이 아니다.

미실행/잔여: 수정분 Human 리뷰·native CI·fresh audit·실제 파일/OS sync/rename·worker·장비 RT/throughput/전원 차단. 사용량/과금 조회·차단 재시도·commit/push는 하지 않았다. GAP-006은 로컬 수정/회귀 범위에서 Closed, GAP-004 및 TASK-006/MS-002 In Progress·Gate4/5 Not Ready는 유지한다.

후속 게시·마감: Human 「커밋 푸쉬하고 세션 마무리」에 따라 코드 `16f58de`을 origin/main에 push하고 원격 ref를 확인했다. EV-007의37개 source/manifest hash는 commit blob과 일치한다. 코드 게시 기록(비공개 원시 근거: `imported_context/task_006_review_fixes_2026-10-28/publication.json`)에 관측 ref와 범위를 남겼으며 `.cowork` 문서는 별도 마감 커밋으로 관리한다. `[skip ci]`를 사용했고 검증 소스가 같아 제품 시험은 반복하지 않았다. 커밋/push 승인은 수정분 Human 구현 리뷰나 native Pass를 대신하지 않는다. `.agents/skills/code-review/SKILL.md`는 별도 추가된 사용자 파일로 이번 작업에서 제외·보존했다.

<a id="ev-008"></a>
### EV-008 — TASK-006 후속 개선 검토·종료 경합 리뷰

- 요청: 2026-10-29 Human 「리뷰 개선 검토부터 하고 TASK-006 검토 진행하자」. 제품 수정 없이 기존 제안과 TASK-006을 검토했다.
- 대상: 제품 코드 `16f58de` 및 현재 작업 트리. EV-007의 source/manifest 37개 SHA-256이 모두 일치한다. 기존 전체 matrix/Miri/allocator는 반복하지 않았고 RV-001~004 수정·로컬 Pass 이력을 유지한다.
- 실행·환경·대상 hash(비공개 원시 근거: `imported_context/task_006_followup_review_2026-10-29/results.json`), 격리 재현 스크립트(비공개 원시 근거: `imported_context/task_006_followup_review_2026-10-29/reproduce.py`), 재현 테스트(비공개 원시 근거: `imported_context/task_006_followup_review_2026-10-29/review_tests.rs`), fixture(비공개 원시 근거: `imported_context/task_006_followup_review_2026-10-29/review_support.rs`).

| 발견 / 우선순위 | 위치·계약 | 재현·영향·수정 검토 방향 |
|---|---|---|
| RV-005 / P1 | `control/mod.rs:337` 열림 검사와 `:359` 명령 게시, `:738` Closed 판정. 인터페이스 §10·13.2의 종료/IO 계약 | 다른 스레드의 `request_sync`가 열림 검사 후 게시 전에 정지 → `begin_shutdown(sync_files=false)`가 빈 세션에 Closed 성공 → 요청 재개로 토큰 생성 → `next_sync`가 새 SyncWork 발급 → `poll_shutdown`은 sync_in_flight=1인데도 Closed를 유지한다. ControlOwner는 공유 참조로 동시 호출 가능하며 아직 슬롯에 게시되지 않은 제어 요청을 shutdown이 추적하지 않는다. 일반 sync 요청의 진입·게시와 shutdown close/최종 정리를 함께 순서화해야 한다. 검사 한 번 추가만으로는 마지막 검사와 게시 사이의 경합을 제거하지 못한다. |

격리 복사본에 `cfg(test)` 일시정지 hook만 추가해 열림 검사 직후의 합법적인 스케줄을 고정했다. hook은 상태를 바꾸지 않으며 두 scoped thread가 실제 공개 API를 호출한다. 원본 제품 소스·기존 제품 테스트는 수정하지 않았다. hook을 이용한 결정적 실행 순서의 반례이며 무수정 바이너리의 자연 발생 빈도나 모든 interleaving을 측정한 결과는 아니다.

| 새 검증 | 결과 |
|---|---|
| Rust 1.85.0 / 1.96.0 `cargo +<version> test --locked -p dot-logger --lib review_ -- --nocapture --test-threads=1` | 각 exit101, **계약 assertion 실패 1개**. 순차적인 Closed 후 요청 거절 시험과 레이아웃 관측은 각각 Pass(2 Pass/1 Fail). 빌드 오류와 구분한다. 1.85(비공개 원시 근거: `imported_context/task_006_followup_review_2026-10-29/review-1.85.0.log`), 1.96(비공개 원시 근거: `imported_context/task_006_followup_review_2026-10-29/review-1.96.0.log`) |

이전 세션 #004 개선 제안의 검토 결과:

| 제안 | 현재 판단 |
|---|---|
| 채널 LUT | capture classify와 completion reserve 모두 채널 선형 탐색이 있다. 유한 탐색 자체는 무대기 위반이 아니고 p99 영향은 미측정이다. 채널 ID는 임의 u32이므로 전체 ID 직접 인덱스 LUT를 곧바로 도입하지 않는다. 내부 채널 인덱스 재사용/압축 매핑 등을 부하·메모리 측정 후 비교한다. Normal의 R개 runway 탐색도 비용에 포함한다. |
| RecordSlot 정렬 | 두 Rust의 현재 x86_64 환경에서 size40/align8, 별도 할당 TargetCell은 size16/align8을 관측했다. false sharing 가능성은 있지만 영향은 미측정이다. RecordSlot 정렬만으로 cell 배열 공유까지 해결하지 못하며, 정렬 시 슬롯당 증가분·전체 control 예산과 함께 TASK-022 장비에서 비교한다. |
| CaptureError 세분화 | 제안의 미등록 채널 사례는 현재 코드에 해당하지 않는다. classify가 InvalidInput으로 먼저 거절하고 tracked 생성이 고정 route/channel 대응을 검증한다. CompletionCapacity는 실제 예약 부족/일시 게시 경합의 기존 계약이다. 공개 enum 변경을 요구할 재현 근거가 없어 현 단계에서는 보류한다. |
| poll_shutdown 계약 | 반환은 bool이 아니라 ShutdownPoll이며 Closed도 실패 보고일 수 있다. 현재 rustdoc·인터페이스 §13.2에 dispatcher/readers/writers 구동과 timeout 후 계속 정리가 이미 설명되어 있다. 고정 2회 호출로 끝나는 계약은 아니다. 반복 구동 예제 추가는 P3 문서 보강 후보다. |

판정: **Reject — RV-005 P1 미수정으로 TASK-006 최종 구현 승인 권고를 보류**한다. RV-001~004 수정의 유효성이나 과거 Human 승인을 취소한 것은 아니다. TASK-006/MS-002는 In Progress, TASK-007은 미착수, Gate4/5 Not Ready다. RV-005 수정·회귀가 다음 시작점이다.

미실행: 새 제품 수정/전체 회귀·native CI·과금/사용량 조회·fresh audit·실제 파일/worker/장비 검증·commit/push. T1/T2는 미도래다. GAP-006은 과거 수정 범위에서 Closed 유지, 새 결함은 GAP-007로 분리한다.

<a id="ev-009"></a>
### EV-009 — TASK-006 RV-005 수정·회귀

- 승인: 2026-10-29 Human 「수정 진행하고, TASK-006 변경사항 보고할때 수정반영사항 같이 보고하자」. RV-005 수정·검증을 실행하고 기존 RV-001~004 반영사항을 함께 보고한다. 최종 구현 리뷰 승인·commit/push 지시를 대신하지 않는다.
- 대상: 제품 기준 `16f58de` 위 작업 트리. 제품 변경은 `control/mod.rs`와 새 `control/tests.rs`이며, private unsafe·RT 수집 경로·dependency/lock·CI recipe는 유지한다. source38개 hash·환경·명령·결과(비공개 원시 근거: `imported_context/task_006_rv005_fix_2026-10-29/results.json`)를 검증 시작/완료 시 대조했다. EV-007/008은 수정 전 대상/판정 이력으로 보존한다.
- TDD: 정식 private 반례2개가 수정 전 두 Rust에서 `shutdown closed before an admitted sync request was published` assertion으로 실패했다(1.85 Red(비공개 원시 근거: `imported_context/task_006_rv005_fix_2026-10-29/red-1.85.0.log`), 1.96 Red(비공개 원시 근거: `imported_context/task_006_rv005_fix_2026-10-29/red-1.96.0.log`)). 최소 수정 후 두 Rust Green, 이후 오류 반환·Busy/Closing을 보강해 최종 private 회귀3개다. 초기 Red 테스트의 배치/줄번호와 최종 보강본은 다르다.

수정: `SyncSubmission` RAII가 일반 sync의 진입부터 게시/오류 반환까지 단발 CAS·원자적 bool로 표시한다. 진입 표시 → 열림 확인 → shutdown close → 정지 확인을 SeqCst로 순서화한다. close 전 열림을 확인한 호출은 게시/반환이 끝나기 전 shutdown 범위 동결/최종 정리를 막는다. 동시 일반 요청은 기존 Busy, close 이후 요청은 Closing이다. 모든 반환 경로에서 표시를 해제하며 잠금 대기·동적 할당·재시도 루프·새 오류 enum은 추가하지 않았다. 실제 IO guard·요청 slot·deadline/만료 정리 계약은 유지한다. test-only scheduler는 스레드별로 등록하고 cfg(test) 밖에서는 제거된다.

| 검증 | 결과·근거 |
|---|---|
| 두 Rust 각16 feature·독립 consumer·scoped 예제 | Pass. capture→routing→Written→명시 sync 대역→shutdown 종단 소비자 유지 / 1.85(비공개 원시 근거: `imported_context/task_006_rv005_fix_2026-10-29/features-1.85.0.log`), 1.96(비공개 원시 근거: `imported_context/task_006_rv005_fix_2026-10-29/features-1.96.0.log`) |
| clippy workspace/all-targets/all-features `-D warnings`·rustdoc `-D warnings`·fmt | 두 Rust clippy/rustdoc 및1.96 fmt Pass / 명령·로그는 results.json |
| 신규 private3개 | 게시 중 Closing 유지→실제 sync IO 종료 후 Closed 성공, 게시 중 deadline의 Incomplete 유지→만료 게시 후 실패 Closed, 검증 실패 호출의 표시 해제→IO 없이 Closed 성공. 동시 Busy·close 중/후 Closing도 확인 |
| 기존 완료15·제어18·원본17·분배19 및 다른 계약 | 두 Rust features 회귀 Pass. RV-001~004 회귀·guard/token/epoch·same-owner timeout·ordinary expiry·exact-fit/1-byte 부족·실제 source partition 대조 포함 |
| Miri strict-provenance·8 seeds | lib12+raw17+routing19+completion15+control18=81×8(648) Pass / 로그(비공개 원시 근거: `imported_context/task_006_rv005_fix_2026-10-29/miri.log`) |
| RT/일반 allocator | 두 Rust6개 Pass. tracked/Important small/raw·거절/Drop allocation/deallocation0/0. query/sync128회 requested peak11586 / concrete14978 / 최종 잔여0. routing512개 peak2656/output3168/최종 잔여0 / 1.85(비공개 원시 근거: `imported_context/task_006_rv005_fix_2026-10-29/allocator-1.85.0.log`), 1.96(비공개 원시 근거: `imported_context/task_006_rv005_fix_2026-10-29/allocator-1.96.0.log`) |

F-11 소비자 목록과 검증 범위는 작업 로그(비공개 세션 로그: `session_logs/session_2026-10-29_001.md`)에 기록했다. `request_sync/next_sync/poll/snapshot/release`, 일반/전용 shutdown 요청, 기존 timeout/IO/loan/feedback, 독립 consumer·예제·메모리 계측/예산 경계를 실제 회귀로 확인했다. 사용자 요청에 따라 TASK-006 상세의 RV-001~005 수정 반영표를 함께 갱신했다.

자가 리뷰: **Conditional — RV-005 로컬 수정·회귀 Pass**, GAP-007은 이 범위에서 Closed다. 최종 수정분 Human 구현 리뷰/native·실제 파일/worker/장비 검증은 남아 TASK-006/MS-002 In Progress·Gate4/5 Not Ready를 유지한다. Miri는 실행한 경로/seed의 검사이며 모든 interleaving이나 실제 RT 성능 증명이 아니다. 유한 채널 탐색/정렬은 측정 후 검토하고 근거 없는 공개 오류 enum 확대는 보류한 EV-008 판단을 유지한다.

미실행: hosted native CI·fresh audit·실제 파일/OS sync/worker·장비 성능/전원 차단·commit/push. CI/계정/과금 조회나 차단 재시도는 하지 않았다. 원본 명령 출력은 `.log.gz`에 보존하고 `.log`는 줄 끝/EOF 공백만 정규화한 읽기용 뷰다. 각각의 hash는 results.json에 있다.

최종 AI 검토(동일 날짜): Human 「다음단계로」에 따라 RV-001~005와 종료/오류/guard 수명 계약을 재검토했다. source38개·artifact·원본 압축 로그 hash 및 기록된10개 명령의 exit0을 대조했고 같은 시험은 반복하지 않았다. 추가 P1/P2는 확인하지 못했다. Conditional/로컬 구현 승인 권고를 유지하며 최종 Human 승인과 native·실장비 검증을 대신하지 않는다. 제품 변경 없이 검토 결과와 TASK-007 첫 실패 시험 준비만 TASK-006/공유 상태/기존 작업 로그에 기록했다.

<a id="ev-010"></a>
### EV-010 — TASK-007 MCAP 봉투·writer·인덱스

- 승인: Human 「승인」으로 TASK-006 RV-001~005 최종 구현 리뷰 및 native 이월 상태의 TASK-007 개발 진행을 승인했다. TASK-006은 native 잔여로 In Progress이며 TASK-007 구현 승인은 별도다. commit/push 지시는 아니다.
- 대상: 작업 트리의 source46개/환경·명령·결과(비공개 원시 근거: `imported_context/task_007_2026-10-29/results.json`). 기존 EV-009 수정분을 보존하고 storage6개·저장 시험/fixture2개를 추가했다. routing/control/lib·독립 consumer·allocator를 변경했으며 dependency/lock·private unsafe·CI recipe는 유지했다. README도 실제 파일 구현 범위로 정렬한 최종 source46개를 검증했다.
- TDD: 새 API Red(비공개 원시 근거: `imported_context/task_007_2026-10-29/red-api.log`) 후 stub이 컴파일되는 동작 Red2개(비공개 원시 근거: `imported_context/task_007_2026-10-29/red-behavior.log`)를 확인했다. 소유권/coverage Red2개(비공개 원시 근거: `imported_context/task_007_2026-10-29/red-ownership.log`)는 같은 대상 writer 중복과 새 파일의 과거 미확인 sync 대체를 검출했다. 수정 후 모두 Pass, 최종 저장 통합13개다. 최종 오류 검토의 Red2개(비공개 원시 근거: `imported_context/task_007_2026-10-29/red-final-review.log`) 후 CompletionError::Expired 보존과 u32 초과 metadata 구성 거절을 보강했다.

| 검증 | 결과·범위 |
|---|---|
| u64/u128 봉투·시각·schema | full receipt, u32 초과/MAX sequence, mono MAX·wall 역행·signed source/domain, 두 schema version·u32 MAX channel, unknown opaque payload, malformed length/major·음수 real·u32 metadata 상한 거절, 성공한 파일 쓰기 뒤 CompletionError::Expired 분리 Pass |
| 독립 판독 | MCAP Rust reader + 별도 바이트 scanner의 record bounds·chunk CRC/min/max·message index offset 대조, protoc 생성 FileDescriptorSet 및 envelope_v1 golden, CRC32 알려진 벡터·손상/잘린 데이터 확인 Pass |
| 실제 파일 write/flush/sync·종료 | 8MiB 단일 record/작은 chunk target, safe offset 미공개/완전 chunk만 공개, closed footer 포함 실제 File::sync_all→completion/shutdown, sync 실패 Written 보존, 이전 세그먼트 미확인 sync 차단 Pass |
| 자원·오류 | 대상별 writer 하나, 공유 output 총량·finished index lease 유지/해제, exact-fit/1-byte 부족·overflow, record/chunk 상한·상한 거절의 file 불변, flush 실패 Poisoned/이전 safe 유지, Drop 비성공/추가 IO 없음 Pass |
| 두 Rust 각16 features·독립 consumer·예제 | Pass. consumer는 실제 파일 생성→write→finish→sync→shutdown을 구동 / 1.85(비공개 원시 근거: `imported_context/task_007_2026-10-29/features-1.85.0.log`), 1.96(비공개 원시 근거: `imported_context/task_007_2026-10-29/features-1.96.0.log`) |
| clippy/rustdoc/fmt | 두 Rust workspace/all-targets/all-features clippy 및 rustdoc `-D warnings`,1.96 fmt Pass / 명령·로그는 results.json |
| Miri | 기존 lib12+raw17+routing19+completion15+control18=81×8=648, 새 봉투2×8=16, 합664 Pass. 파일 통합11개는 일반 로컬 실행 / core(비공개 원시 근거: `imported_context/task_007_2026-10-29/miri-core.log`), codec(비공개 원시 근거: `imported_context/task_007_2026-10-29/miri-codec.log`) |
| allocator7 | 두 Rust Pass. 저장 max256B/8MiB·각129 records/chunks의 peak104824/8493176 bytes ≤ 예약232064/17008768, 최종 잔여0. 기존 RT0/0, query/sync128회 peak11602/concrete14994/잔여0, routing512개 peak2672/output3184/잔여0 / 1.85(비공개 원시 근거: `imported_context/task_007_2026-10-29/allocator-1.85.0.log`), 1.96(비공개 원시 근거: `imported_context/task_007_2026-10-29/allocator-1.96.0.log`) |

메모리 예약은 MCAP0.26의 descriptor/maps/index와 Vec 성장·summary 복사를 수량 상한으로 보수적으로 잡고 실제 requested-byte peak와 대조했다. chunk payload는 direct seek로 쓰며 encoder scratch 복사는 예산에 포함한다. 원본 입력/사용자 sink 버퍼·allocator 내부·OS page cache/RSS는 위 측정 밖이다. 실제 sync 호출 성공을 전원 차단 후 내구성이나 지연 목표 달성으로 확대하지 않는다.

자가 리뷰 Conditional — 로컬 구현/회귀 Pass, Human 구현 리뷰/native·실장비 잔여다. TASK-007/MS-003 In Progress·TC-004 부분 실행·Gate4/5 Not Ready를 유지한다. 자동 회전/보존·directory metadata sync·복구/active reader·제품 압축·worker 기동·OS 교환/golden 이전 major 호환은 후속 Task다. MCAP 형식 근거는 [공식 명세](https://mcap.dev/spec), upstream 메모리 동작은 고정된0.26 registry 소스를 확인했다. `paste` 유지보수 경고(GAP-005)는 그대로이며 fresh audit/계정·과금 조회/CI 재시도·commit/push는 하지 않았다. source/원본 압축 로그 hash는 results.json으로 고정한다.

Human 승인 후속(2026-10-29): TASK-006 RV-001~005 최신 수정분과 native 이월 상태 TASK-007 진행은 승인됐다. TASK-007 EV-010 구현 리뷰는 대기다.

세션 마감(2026-10-29): Human 「세션 마무리해줘」에 따라 EV-010 source46개/검사11개 및 artifact·원본 로그 hash 일치를 재확인하고 시험은 반복하지 않았다. F-11 소비자별 종단 검증 결과는 위 근거와 최신 로그에 유지한다. TASK-006 Human 승인/native 잔여, TASK-007 Human 구현 리뷰/native 대기, TASK-008 미착수다. 상태/개인 인덱스/로그를 동기화했으며 세션 종료를 TASK-007 승인이나 commit/push 지시로 해석하지 않았다.

<a id="ev-011"></a>
### EV-011 — TASK-007 리뷰 RV-006~010 수정·회귀

- 승인: Human 「코드리뷰 받은 내역을 확인하고 수정하자는 말이였어」로 이전 리뷰의 수정 범위·방향을 승인했다. 최신 구현의 최종 Human 리뷰와 native 검증 승격은 별도다.
- 대상: source46개·환경/명령/결과·로그 hash(비공개 원시 근거: `imported_context/task_007_review_fixes_2026-10-29/results.json`). 시작 전 EV-010 source46/46 일치를 확인했고 그중8개를 수정했다(README·storage mod/writer·control·completion private tests·저장 통합·consumer·allocator). dependency/lock·private unsafe·RT 구현·CI recipe는 유지했다. 최종 matrix/Miri 검증의 source46 hash가 현재 소스와 일치한다.
- TDD: API Red(비공개 원시 근거: `imported_context/task_007_review_fixes_2026-10-29/red-api.log`)는 인터페이스 미존재를 확인했다(동작 증명 아님). 컴파일되는 기존 동작 호환 stub에서 동작 Red(비공개 원시 근거: `imported_context/task_007_review_fixes_2026-10-29/red-behavior.log`)를 확인했다. 최초 harness의 dispatcher 턴 수/두 writer 예산 문제는 정정했고, 배치 chunk Red(비공개 원시 근거: `imported_context/task_007_review_fixes_2026-10-29/red-batch.log`)·SyncWork 반환 Red(비공개 원시 근거: `imported_context/task_007_review_fixes_2026-10-29/red-sync.log`)로 실제 결함을 분리했다. 기존 Busy 매핑 Red(비공개 원시 근거: `imported_context/task_007_review_fixes_2026-10-29/red-busy-mapping.log`) 뒤 공통 매핑/재시도를 회귀했다. 초기 실패 로그도 삭제하지 않고 보존한다.

| 검증 | 결과·범위 |
|---|---|
| RV-006 배치/예약 | 4개 delivery가 max_chunks=1에서 단일 완전 chunk·Written을 만든다. 부분 append 거절은 prefix를 보존해 명시 flush/report하고, flush 실패에서는 Written을 보고하지 않는다. 비어 있지 않은 channel/chunk 쌍 상한을 min(records,chunks×channels)로 제한한다.128채널·10만records/chunks 설정의 예약109987328bytes(설정 산술 시험, 10만건 장비 부하 결과 아님) |
| RV-007/008 sync 소유권·Busy | active/finished 모두 잘못된 target→원 work 반환→올바른 writer 재시도→Synced Pass. IO 실패는 work None·Failed이며 Written 보존. private metadata UPDATING에서 공통 Busy·work 보존 후 재시도 Pass. query permit2개 포화에도 직접 coverage poll은 독립 동작하며, 이전 리뷰의 permit 포화 원인 설명을 정정함 |
| RV-009 버퍼/오류/파일 | 명시 write_buffer_bytes(0=direct)를 공유 예산에 포함.128×64B 레코드의 File write 호출962→9(4KiB), short write3bytes는8268회, 세 파일 바이트 동일·독립 CRC/index/scanner 일치. seek/flush 전 배출·safe offset·Interrupted/부분 IO 실패·Poisoned·buffered Drop 무IO Pass. syscall/장비 처리량·지연 목표를 검증한 것은 아님 |
| RV-010 보고 재시도 | 단일/배치 Written 보고 Busy를 private 스케줄로 재현. 배치는 appended/written/reported=2/2/1로 보존하며 report-only 재시도 뒤 파일 레코드2개·중복 없음 Pass. rustdoc/README/기준 계약 동기화 |
| 저장/기존 회귀 | 저장 통합21개(기존13+새8)·private Busy2개, 실제 file/footer sync와 종료·8MiB·golden·독립 판독·Drop·예산 경계 Pass. 저장 파일 통합19개는 일반 로컬 실행 |
| 두 Rust 각16 features·consumer·예제 | Pass / 1.85(비공개 원시 근거: `imported_context/task_007_review_fixes_2026-10-29/features-1.85.0.log`), 1.96(비공개 원시 근거: `imported_context/task_007_review_fixes_2026-10-29/features-1.96.0.log`). 독립 consumer는2 records→배치1chunk→finish→실제 sync→shutdown을 구동함 |
| clippy/rustdoc/fmt | 두 Rust workspace/all-targets/all-features clippy 및 rustdoc -D warnings,1.96 fmt Pass. 명령/로그는 results.json |
| Miri | lib14+raw17+routing19+completion15+control18=83×8=664 Pass. 새2개 private storage Busy 시험은 메모리 sink로 배치/버퍼/active·finished 경로를 실행 / 로그(비공개 원시 근거: `imported_context/task_007_review_fixes_2026-10-29/miri-core.log`). 변경 없는 봉투2개는 EV-010 Miri 근거를 재사용함 |
| allocator7 | 두 Rust Pass. 버퍼 포함256B/8MiB 각129records/chunks peak108926/8497278 ≤ 예약236160/17012864bytes.128채널·4096records sparse/dense peak2454992/611808 ≤ 예약5838400bytes. 최종 잔여0, 기존 RT0/0·routing/query/sync 메모리 회귀 Pass / 1.85(비공개 원시 근거: `imported_context/task_007_review_fixes_2026-10-29/allocator-1.85.0.log`), 1.96(비공개 원시 근거: `imported_context/task_007_review_fixes_2026-10-29/allocator-1.96.0.log`) |

RV-006~010은 로컬 수정 범위에서 해결했다. AI 최종 검토 **Conditional** — 추가 P1/P2 미확인, 최신 구현 Human 리뷰/native(GAP-004)·실장비 검증은 잔여다. 호출자가 batch 크기/보고 지연·buffer/chunk 용량을 명시하며 제품 기본값·처리량/내구성 수락은 TASK-022 후속이다. TASK-007/MS-003 In Progress·TC-004 부분 실행·Gate4/5 Not Ready를 유지한다. 원본 로그는 `.log.gz`, `.log`는 줄 끝/EOF 공백을 정규화한 뷰이고 각각 hash를 보존한다. fresh audit·CI/과금 조회·commit/push는 하지 않았다.

게시·세션 마감(2026-10-29): Human 「커밋 푸쉬하고 세션 마감해줘」로 소스 `c932ee48e0911ed53ed4de7ef28f9a1b559fa9b0`를 origin/main에 게시했다. source46개/검증10개 exit0·원본/압축/뷰 로그20개·artifact3개 및 해당 commit blob46개의 SHA-256 일치를 재확인했으며 소스가 같아 시험은 반복하지 않았다. 게시 기록(비공개 원시 근거: `imported_context/task_007_review_fixes_2026-10-29/publication.json`)을 보존하고 `.cowork` 마감 문서는 소스와 별도 커밋한다. [skip ci]로 자동 CI 실행을 피했으며 native/장비·Human 최신 구현 리뷰는 잔여다.

<a id="ev-012"></a>
### EV-012 — TASK-008 회전·순환·이벤트 보호

- 승인: 2026-10-30 Human 「승인, TASK-008 진행하자.」로 TASK-007 EV-011 최신 구현/REV-008을 승인하고 native GAP-004 이월 상태의 TASK-008 착수를 승인했다. TASK-007은 native 대기로 In Progress, REV-008 Closed다.
- 대상: `c932ee4` 게시 소스를 기준으로 한 현재 작업 트리. source49개·환경/명령/결과·원본 로그 hash(비공개 원시 근거: `imported_context/task_008_2026-10-30/results.json`), 재현 script(비공개 원시 근거: `imported_context/task_008_2026-10-30/verify.py`). 기존46개 중 README/storage mod·writer/allocator를 수정하고 catalog·retention·보존 통합3개를 추가했다. dependency/lock·RT 입력·원본 unsafe·CI recipe는 유지했다. 소스는 미게시다.
- TDD: API Red(비공개 원시 근거: `imported_context/task_008_2026-10-30/red-api.log`)는 API 부재 컴파일 실패(동작 증명 아님), 행동 Red(비공개 원시 근거: `imported_context/task_008_2026-10-30/red-behavior.log`)는 컴파일되는 append 미구현에서 첫 회전/보호 행동 실패다. unlink 뒤 directory sync 실패 Red(비공개 원시 근거: `imported_context/task_008_2026-10-30/red-delete.log`)에서 stale catalog를 확인하고 RV-011을 수정했다. 테스트 fixture 중요도·오류 enum payload·shutdown API/수락 경계 기대값과 allocator 관측 밖 FileStore 해제의 음수 delta는 harness 정정이다.

| 범위·검증 | 결과·근거 |
|---|---|
| bytes/time/count/index | 각 한도에서 trigger record 유실 없이 회전. 별도 index bytes 상한과 chunk 상한, 독립 MCAP 판독·CRC/summary·u64 receipt 보존. file/index bytes는 pinned MCAP의 보수적 상한이며 최적 파일 크기/지연 보장 아님 |
| 회전·실패 | chunk/footer→file sync→rename→directory sync→catalog. sync/rename/directory 실패는 미공개·Poisoned. unlink 실패는 기존 catalog 보존, unlink 성공 뒤 directory sync 실패는 live catalog에서 제외·Poisoned |
| 세 보존 모드 | 연속은 disk bytes/age/count에서 삭제 없이 정지. 순환은 oldest unprotected closed만 삭제. active/event/read pin으로 확보 불가 시 Capacity. 매 admission 전 fresh free-space port 관측·disk reserve 검사 |
| 이벤트·핀 | pre/post 요청과 실제 retained mono extents·과거 부족/post 대기를 구분. overlap unique bytes·active full-file reserve·향후 post append quota 거절·명시 해제/만료. 핀 count/bytes/deadline·만료 후 실제 release 전 삭제 금지 |
| 저장 보존 통합15개 | 로컬 로그(비공개 원시 근거: `imported_context/task_008_2026-10-30/green-e2e.log`). Unix 실제 파일1개·메모리 port14개. 전용 namespace 재사용 거절·역행 record mono·독립 reader·Drop 무IO·producer sequence 중복·잘못된 입력/기한·부분 배치 prefix·원 retention cause 보존 |
| control 종단 | 3개 delivery→세그먼트3개→Written→잘못된 target work 반환→원래 log 재시도→active/directory sync→Synced→shutdown. directory sync 실패는 Synced Failed·Written 보존. shutdown의 Written 계약과 별도 Synced 실패 관측을 구분 |
| 두 Rust 각16 features | Pass / 1.85(비공개 원시 근거: `imported_context/task_008_2026-10-30/features-1.85.0.log`), 1.96(비공개 원시 근거: `imported_context/task_008_2026-10-30/features-1.96.0.log`). 기존 단일 파일 independent core consumer의 실제 finish/sync/shutdown·예제와 신규 external API integration을 포함 |
| clippy/rustdoc/fmt | 두 Rust workspace/all-targets/all-features clippy·rustdoc -D warnings,1.96 fmt Pass. 상세 명령은 results.json |
| Miri | lib14+raw17+completion15+control18+routing19+retention14=97×8=776 Pass(strict provenance). 6개 program 각각 seed0..7 및 48개 성공 summary를 대조 / 로그(비공개 원시 근거: `imported_context/task_008_2026-10-30/miri-core.log`). 실제 파일1개는 일반 실행이고 Miri로 확대하지 않음 |
| allocator8 | 두 Rust Pass / 1.85(비공개 원시 근거: `imported_context/task_008_2026-10-30/allocator-1.85.0.log`), 1.96(비공개 원시 근거: `imported_context/task_008_2026-10-30/allocator-1.96.0.log`). 신규256B/8MiB peak14451/16791504 ≤ 예약105696/25270752, 최종 잔여0·기존 RT allocation/deallocation0/0. host port/OS cache는 별도 |

자가 리뷰 [REV-009](reviews/REV-009_TASK-008.md)는 RV-011 로컬 수정·회귀 Pass로 **Resolved / Conditional**이다. 추가 미해결 P1/P2는 현재 검토에서 확인하지 못했다. Human 최종 구현 리뷰/native GAP-004·실제 장비 성능/내구성·OS 교환·호스트 free-space probe 실측은 잔여다. 표준 FileStore는 Unix directory sync만 구현하고 미지원 OS는 Unsupported로 명시 거절한다. 다른 OS adapter·재기동/복구 TASK-009·active reader TASK-010·worker/dot-probe는 후속이다. TASK-008/MS-003 In Progress·TC-005 부분 실행·Gate4/5 Not Ready를 유지한다.

source49개와 matrix/Miri source hash 일치·검사10개 exit0을 확인했다. `.log.gz`는 실행 원본, `.log`는 줄 끝/EOF 공백만 정규화한 뷰이며 각각 hash를 고정했다. fresh audit·CI/계정/과금 조회·차단 재시도·commit/push는 하지 않았다.

로컬 커밋·세션 마감(2026-10-30): Human 「커밋하고 세션 마무리하자」에 따라 소스 `e6669ac0b4ab1e6ee824e4b571afbd25e49295e7`를 로컬 커밋했다. source49개/commit blob49개·검사10개 exit0·원본/압축/뷰 로그16세트와 artifact hash 일치를 재확인했다. 커밋 기록(비공개 원시 근거: `imported_context/task_008_2026-10-30/commit.json`)을 보존하며 소스와 마감 문서는 분리 커밋한다. 소스가 같아 시험을 반복하지 않았다. 푸시는 요청되지 않아 수행하지 않았고 TASK-008 Human 최종 구현 리뷰/native·장비는 잔여다.

<a id="ev-013"></a>
### EV-013 — TASK-008 REV-010 지적 처리

- 승인/대상: 2026-10-30 Human 「프로젝트 브리핑해주고, 리뷰 지적사항 처리하고, TASK-008 요약 보고해줘.」. 로컬 TASK-008 소스 `e6669ac` 위 REV-010 조치 작업 트리. source49개·환경·명령·결과/로그 hash(비공개 원시 근거: `imported_context/task_008_review_fixes_2026-10-30/results.json`), 재현 script(비공개 원시 근거: `imported_context/task_008_review_fixes_2026-10-30/verify.py`). 변경은 catalog/retention/보존 통합3파일이며 dependency/lock·RT 입력·unsafe 경계·feature 구성은 동일하다. commit/push·최종 구현 승인은 이 요청에 포함하지 않는다.
- RV-012: 유실 pin은 catalog 생존 중 삭제 보호/slot을 계속 보유한다. 만료/Drop은 실제 IO 종료를 증명하지 않으므로 승인된 삭제 금지 계약을 유지한다. `ReadPin` `must_use`와 API/기준 문서에 유실·오류/취소 시 책임을 명시하고 TASK-010 리더 수명 관리·안전한 고립 회수 조건 검토에 연결했다. 위험 자체의 완전 해소나 강제 회수 구현으로 보지 않는다. pin-baseline(비공개 원시 근거: `imported_context/task_008_review_fixes_2026-10-30/pin-baseline.log`)은 수정 전부터 Green인 계약 검증이다.
- RV-013 TDD: 회전 append의 host probe 3회/기대2회 Red(비공개 원시 근거: `imported_context/task_008_review_fixes_2026-10-30/red-probe.log`) 후 회전 없는 append만 별도 `room`을 호출했다. 회전의 사전 검사2회는 유지하고 중복1회를 제거했다. 다음 일반 append의 reserve 거절·동일 record 재시도·독립 MCAP 판독까지 Green(비공개 원시 근거: `imported_context/task_008_review_fixes_2026-10-30/green-retention.log`)이다. callback 호출 수 검증이며 실제 syscall 비용/장비 처리량 측정은 아니다.
- RV-014: session 경로의 실제 디렉터리 검사/symlink 거절 의도와 trusted namespace 배타적 관리 전제를 rustdoc에 명시했다. 동시 경로 교체 방지를 제공한다고 주장하지 않는다. 문서 전용 형식적 테스트는 추가하지 않았다.

| 범위 | 최종 결과 |
|---|---|
| 보존 통합 | 17개 Pass(기존15+신규2). 실제 Unix 파일1개 포함. 회전/이벤트/핀·reserve·IO 실패·multi-segment control/종료 회귀 |
| Rust 1.85.0·1.96.0 | 각 core/all-features workspace 테스트·독립 consumer·scoped_capture 예제 Pass. optional feature/의존 변경이 없어 이번 수정은 이 두 구성으로 검사했으며 각16조합을 재실행했다고 표시하지 않음 |
| allocator | 두 Rust workspace의 allocator8개 Pass, 기존 RT allocation/deallocation 0/0 가드 및 보존 예약/최종 반환 회귀 유지 |
| clippy/rustdoc/fmt | 두 Rust workspace/all-targets/all-features clippy `-D warnings`·rustdoc `-D warnings`, 1.96 fmt Pass |
| Miri | nightly-2026-10-26 strict provenance, retention16개×seed0..7=128회 Pass. seed8개·성공16개 summary8개를 대조함. 실제 파일1개는 일반 Linux 실행이며 Miri에서 제외 |
| 근거 일치 | 최종 검사14개 exit0, regression/Miri/source49개 hash가 같고 작업 중 소스 변경 없음. 초기 fmt 줄바꿈 실패와 포맷 전 성공 로그는 `pre-format/`에 보존하고 최종 포맷 소스로 확정. `.log.gz`는 원본, `.log`는 후행 공백/EOF만 정규화한 뷰 |

[REV-010](reviews/REV-010_TASK-008_CODE_REVIEW.md)은 RV-012 현 계약 유지/위험 명시·TASK-010 연결, RV-013/014 수정·검증으로 **Resolved / Conditional**이다. [REV-009](reviews/REV-009_TASK-008.md)도 Resolved를 유지하며 Human 최종 구현 리뷰 전 Closed로 올리지 않는다. native GAP-004·실장비/전원/OS 교환·host probe 실측·fresh audit는 미실행이다. 유실 pin의 실제 리더 반환/회수 조건은 TASK-010 미착수 후속이다. TASK-008/MS-003 In Progress·TC-005 부분 실행·Gate4/5 Not Ready를 유지한다. 기존 EV-012/Miri776은 수정 전 검증 이력이며 이번 Miri 범위는 보존128회다.

<a id="ev-014"></a>
### EV-014 — TASK-009 중단 복구·IO 장애

- 승인/대상: 2026-10-30 Human 「커밋 푸쉬 후, 다음 테스크 진행」으로 TASK-008 조치 소스7102d93/문서bf3acf0를 origin/main에 게시한 뒤 TASK-009를 구현했다. TASK-008 최종 Human 리뷰·REV-009/010 Resolved·native GAP-004는 유지한다. TASK-009 대상은 `bf3acf0` 위 작업 트리다. source51개·환경/명령/결과·원본 로그 hash(비공개 원시 근거: `imported_context/task_009_2026-10-30/results.json`), 재현 script(비공개 원시 근거: `imported_context/task_009_2026-10-30/verify.py`). 소스 변경은 recovery/fault_storage 신규2개와 storage mod/writer·allocator/CI recipe/README다. dependency/lock·RT 입력·unsafe 경계는 동일하다.
- TDD: 컴파일되는 recovery API stub에서 8개 행동 실패·1개 기존 입력 거절 Pass를 확인한 Red(비공개 원시 근거: `imported_context/task_009_2026-10-30/red-recovery.log`) 후 prefix/CRC/IO/예산을 구현했다. 자가 리뷰 RV-015는 final sync가 cancel 표시를 게시한 뒤 성공이 반환되는 반례 Red(비공개 원시 근거: `imported_context/task_009_2026-10-30/red-cancel-sync.log`) 후 sync 뒤 재검사로 해결했다. 초기 harness unused import/let-and-return lint는 정정·로그 보존했고 별도 제품 결함으로 세지 않는다.

| 범위·검증 | 최종 결과·유효 범위 |
|---|---|
| 원본 보존·완전 prefix | 불변 read-only source·독립 empty sink. chunk 전체 길이/opcode·nonzero CRC·schema/channel 선행 참조·metadata/봉투/sequence·time bounds 검증 뒤에만 재작성. 손상 chunk의 앞선 메시지도 제외하고 뒤 바이트 재동기화 없음 |
| 보고/형식 | source length·검증/복사 chunk 끝·제외 suffix와 stop 원인·수량. 손실 메시지와 교체된 index/summary bytes를 혼동하지 않음. opaque payload/full-width receipts/선택 사용자 schema·새 표준 summary/보조 인덱스 독립 판독. 새 파일 sync를 과거 프로세스의 completion 응답으로 복원하지 않음 |
| IO·공개 순서 | capability→create→복구/file sync→close→rename→directory sync. write/flush/sync/rename/directory/unsupported 주입, raw OS 원인 및 선행 prefix 유지. 실패 시 catalog 성공/암묵 retry/delete 없음. Unix 실제 파일 원본 바이트 불변·독립 output·기존 active 경로 거절 |
| 고갈·취소·격리 | source/record/chunk·공유 메모리·출력 record/chunk 한계. 취소 초기/최종 sync 도중 도착·비어 있지 않은 output·source IO 실패·앞선 검증 prefix 보고. ENOSPC(로컬 raw OS28 주입)는 해당 대상 IoFailure로 보고하면서 다른 대상 Written/후속 capture 수락 유지. 실제 매체 고갈/다른 OS errno 실측과 구분 |
| 복구 통합19개 | 최종 로그(비공개 원시 근거: `imported_context/task_009_2026-10-30/green-recovery-final.log`) Pass, 일반 Linux 실제 FileStore1개·대역18개. 실제 파일1개는 Miri에서 제외 |
| 두 Rust 각16 features | 1.85.0·1.96.0 각16조합·독립 core consumer·scoped_capture 예제 Pass. 1.85(비공개 원시 근거: `imported_context/task_009_2026-10-30/features-1.85.0.log`), 1.96(비공개 원시 근거: `imported_context/task_009_2026-10-30/features-1.96.0.log`) |
| lint/doc/fmt | 두 Rust workspace/all-targets/all-features clippy `-D warnings`·rustdoc `-D warnings`, 1.96 fmt Pass |
| allocator9 | 두 Rust Pass. 신규 복구 256B/8MiB payload peak21386/33572214 ≤ writer+복구 예약213776/50543888 bytes, 최종 잔여0. 기존 RT allocation/deallocation0/0 가드 유지. source/sink adapter·allocator 내부·OS cache는 별도 |
| Miri | nightly-2026-10-26 strict provenance, lib14+raw17+completion15+control18+routing19+retention16+fault_storage18=117×8=936 Pass. program7×seed0..7·성공 summary56개/936회를 대조. 원본 뷰(비공개 원시 근거: `imported_context/task_009_2026-10-30/miri-core.log`). 실제 파일/8MiB allocator 시험은 Miri 범위가 아님 |
| 근거 일치 | 검사10개 exit0·matrix/Miri/최종 source51개 hash 일치. `.log.gz`는 원본, `.log`는 후행/EOF 공백만 정규화한 뷰. 최종 소스가 같아 성공 후 시험을 반복하지 않음 |

[REV-011](reviews/REV-011_TASK-009.md)은 RV-015 로컬 해결·회귀 Pass로 **Resolved / Conditional**이다. TASK-009 검증 당시 작업 트리는 후속 세션 마감/게시 요청으로 소스 5bbb45c을 커밋했고 source51개와 일치한다. Human 최종 구현 리뷰·native GAP-004·실제 장비/전원/OS 교환·host free-space adapter 실측은 잔여다. host가 원래 session/revision·동일 순서의 등록과 source 불변성을 보장해야 한다. 자동 startup directory 발견/기존 namespace 재개·active reader TASK-010·worker/StorageDegraded 계측 TASK-014는 별도 후속이다. TASK-009/MS-003 In Progress·TC-005 부분 실행·Gate4/5 Not Ready를 유지한다. 새 native CI recipe에는 retention/fault_storage Miri 범위를 추가했으나 CI/계정/과금 조회·차단 재시도·fresh audit는 하지 않았다.

<a id="ev-015"></a>
### EV-015 — TASK-009 REV-012 P3 권고 조치

- 승인/대상: 2026-10-30 Human 「프로젝트 진행현황 확인하고, 새 리뷰 지적사항 처리하고, TASK-009 짧게 요약보고해줘」. `5b49ea7` 위 dirty 작업 트리, EV-014 source51개 중 `storage/recovery.rs`만 변경했다. 소스51개·환경/명령/결과·로그 SHA-256(비공개 원시 근거: `imported_context/task_009_review_fixes_2026-10-30/results.json`)·재현 script(비공개 원시 근거: `imported_context/task_009_review_fixes_2026-10-30/verify.py`).
- 변경: RV-016 메시지 replay `get(22..)` 경계 확인, RV-017 `matches_text`의 고정64바이트 스택 포맷·encoding 원본 바이트 비교. 공개 계약/형식/예약 산식·의존/lock·RT/unsafe 경계는 동일하다. 기능 결함 수정이 아닌 리팩토링으로 기존 통합 시험을 사용했고 형식적인 Red/새 테스트는 만들지 않았다.

| 범위·명령 | 결과·유효 범위 |
|---|---|
| Rust 1.85.0·1.96.0 `cargo test --workspace --all-features --locked -- --nocapture` | 각각201 Pass(복구 통합19·allocator9 포함, doctest17 포함). 불변 원본/완전 prefix·손상/CRC/참조 거절·취소/IO/실제 Unix FileStore·선택 schema/receipt·독립 판독 회귀 |
| 두 Rust `cargo clippy --workspace --all-targets --all-features --locked -- -D warnings` | Pass |
| 1.96.0 `cargo fmt --all --check` | Pass |
| allocator | 두 Rust에서 복구256B/8MiB peak21386/33572214 ≤ 예약213776/50543888 bytes, 최종 잔여0. 기존 RT 할당/해제0/0 가드 Pass |
| 근거 일치 | 검사5개 exit0, 시작/완료 source51개 동일. EV-014와 차이는 recovery.rs 한 파일 |

[REV-012](reviews/REV-012_TASK-009_DEEP_REVIEW.md) RV-016/017 수용·Resolved. Human 최종 구현 리뷰·native GAP-004·장비/전원/OS 교환은 잔여이며 TASK-009/MS-003 In Progress·Gate4/5 Not Ready를 유지한다. 현재 변경은 feature 분기/unsafe를 건드리지 않아 이 영향 회귀를 적용했다. EV-014의16-feature matrix/rustdoc/Miri936은 이전 소스의 이력으로 보존하며 이번 변경에서 다시 실행했다고 표시하지 않는다. native CI/계정 조회·차단 재시도·fresh audit·commit/push는 수행하지 않았다.

<a id="ev-016"></a>
### EV-016 — TASK-010 시간·채널 조회와 active snapshot

- 승인/대상: 2026-10-30 Human 「승인, 커밋 푸쉬하고 다음 작업 진행하자.」로 TASK-009 최신 구현·REV-011/012 Closed 및 소스5c60399/문서74fc9ba origin/main 게시 후 착수. TASK-008 최종 Human 리뷰·선행 native GAP-004는 별도 유지한다. 대상은 `74fc9ba` 위 dirty 작업 트리의 source53개·환경/명령/로그 hash(비공개 원시 근거: `imported_context/task_010_2026-10-30/results.json`), 실행 script(비공개 원시 근거: `imported_context/task_010_2026-10-30/verify.py`)·결과 대조 script(비공개 원시 근거: `imported_context/task_010_2026-10-30/consolidate.py`)다. query/통합2개 신규, storage pin/검증 helper·lib/consumer/allocator/CI recipe 변경. dependency/lock·RT 수집/거절/Drop·unsafe는 동일하다.
- TDD: 미구현 API에서 행동 Red6개(비공개 원시 근거: `imported_context/task_010_2026-10-30/red-query.log`) 후 구현했다. RV-018 만료 복원(비공개 원시 근거: `imported_context/task_010_2026-10-30/red-expiry.log`)·RV-019 blob Gone(비공개 원시 근거: `imported_context/task_010_2026-10-30/red-blob-expiry.log`)·RV-020 frame Limit(비공개 원시 근거: `imported_context/task_010_2026-10-30/red-frame-limit.log`)는 각각 컴파일되는 반례 Red 후 조치했다. fixture의 clock/source 축 범위·shared offset·Cursor 이름 충돌, missing docs/Debug/scan tuple/clippy 정리는 harness/구현 정리이며 별도 제품 결함으로 세지 않는다. 대체 실행은 interim*에 보존하고 아래 최종 실행과 구분한다.

| 범위·검증 | 결과·유효 범위 |
|---|---|
| frozen complete prefix | 고정 session/revision·등록·독립 read-only source/유한 segment·safe offset0/완전 chunk·CRC/schema/channel/봉투·producer 순서 검증. 미완성/후속 chunk 비노출, 손상/상한 실패 시 부분 snapshot 없음 |
| 필터/순서·원본 | mono/real/명시 source domain ticks·채널/최소 level·반개구간. 역행/동시각 deterministic tie, page metadata+inline bytes/count 상한. 큰 원본은 blob 위치/길이·bounded read, 다른 snapshot/범위/만료는 Gone, cursor는 identity/Expired, 과거 now로 만료 복원 없음 |
| 읽기 수명/예산 | active pin이 회전/만료 뒤에도 삭제를 막음. 실제 reader Drop 중에도 pin slot이 남는 것을 검사하고 close 뒤에만 반환. 오류/취소/만료·pin slot 재사용·shared external 포화/누적 read·모든 예약 반환 검증. low-level pin 분실/forget의 강제 회수 없음 |
| query9·retention19·fault19 | 최종 두 Rust matrix에서 Pass. fake source/read lifecycle/기존 IO 회귀이며 실제 Unix FileStore 복구1개는 fault19에 포함 |
| 두 Rust 각16 features | Rust1.85/1.96 각각16조합·독립 core API consumer·예제 Pass. consumer는 실제 파일에 기록→sync→독립 descriptor로 query/receipt/payload 확인까지 수행 |
| clippy/rustdoc/fmt | 두 Rust workspace/all-targets/all-features clippy·rustdoc -D warnings 및1.96 fmt Pass |
| allocator10 | 두 Rust Pass, query256B/8MiB peak11143/25176199 ≤ external 예약110776/67217592 bytes, 최종 잔여0. 기존 RT 할당/해제0/0·복구/보존 예산 가드 유지 |
| Miri | nightly-2026-10-26 strict provenance, lib14+raw17+completion15+control18+routing19+retention18+fault18+query9=128×8=1024 Pass. 8 programs×seed0..7·64개 성공 수량 summary를 대조. 실제 파일/8MiB allocator 시험은 Miri 범위가 아님 |
| 근거 일치 | 최종 matrix9+Miri1=검사10개 exit0, 두 실행/현재 source53개 동일. `.log.gz`는 원본, `.log`는 후행/EOF 공백만 정규화한 뷰이며 각 hash는 results.json |

현재 closed 파일도 bounded data-section scan으로 query index를 재구성하며, 표준 summary를 이용한 scan 생략 최적화는 미구현이다. 파일 prefix 불변성/정확한 독립 descriptor·원래 등록은 host 계약이고 clock 변환·OS IO 강제 취소를 제공하지 않는다. 실제 p95/IO 간섭·native/다른 OS/전원/장비·replay/remote/CLI는 잔여다. source/sink host buffer·allocator 내부·OS cache는 logger 예약 밖이다. [REV-013](reviews/REV-013_TASK-010.md)는 RV-018~020 조치·최종 회귀 Pass로 Resolved/Conditional이다. Human 최종 구현 리뷰 전 Closed로 올리지 않으며 TASK-010/MS-004 In Progress·TC-006 부분 실행·Gate4/5 Not Ready를 유지한다. native CI/계정 조회·차단 재시도·fresh audit·TASK-010 commit/push는 수행하지 않았다.

<a id="ev-017"></a>
### EV-017 — TASK-010 REV-014 정렬 재사용·API 안내 보강

- 대상: 기준 HEAD `89e33eb` 위 미커밋 작업 트리, 제품 변경은 `query/mod.rs`와 `tc_006_query.rs`다. 명령·exit code·소스/로그 SHA-256(비공개 원시 근거: `imported_context/task_010_review_fixes_2026-10-30/results.json`)에 검증 대상 파일52개의 hash를 고정했다. 이전 EV-016은 당시 source53개에 대한 이력이다.
- 실행: 2026-10-30 / AI / 로컬 Linux x86_64 / Rust1.85.0·1.96.0, Miri nightly-2026-10-26. native/장비 수락 환경은 아니다.
- REV-014 RV-021: 동일 Query(축/from/to/channel/최소 level)의 order를 재사용하고 다른 질의는 같은 예약 버퍼에서 재구성한다. rebuild 직전 무효화, 정렬·생존 검사 성공 뒤 캐시 게시. immutable rows·snapshot identity·cursor 위치·원본 재읽기/예산 차감·취소/만료 의미를 보존한다. 추가 heap cache나 `sort_by_cached_key`를 도입하지 않는다. 고정 `Option<Query>`는 기존 65536B 기본 여유 안이며 allocator peak는 동일하다.
- RV-022/023: `Payload::Inline`은 해당 Page 전용 좌표이며 같은 Page record로 `Page::inline`을 사용하도록 rustdoc/계약을 보강했다. `read_bytes`는 모든 source safe_offset 합계의 초기 scan 차감+후속 inline/blob 재읽기 합계이며 반복 호출도 다시 차감한다.
- 기능 보존 리팩토링이므로 신규 실패 동작을 만들지 않았다. 새 교차 cursor 회귀를 수정 전 baseline에서도 통과시킨 뒤 구현했다. 초기 signed 시간축 상한을 잘못 준 fixture 실패는 `harness-invalid-bounds.log`에 구분 보존하며 제품 Red로 세지 않는다.

| 검증 | 결과·유효 범위 |
|---|---|
| query/retention | query10+retention19 Pass. 모든 필터 변경/빈 결과·이전 cursor 재개·동일 Query 새 cursor·취소 복귀/만료 역행·원본 바이트 회귀. reader close/error/cancel/expiry/회전 기존 통합 경로 포함 |
| 두 Rust 각 core/all-features workspace | Pass. 중간 feature 조합 14개씩은 이번 내부 변경에서 반복하지 않았으며 EV-016의 이전 전체16조합 이력을 현 소스의 재실행으로 표시하지 않는다 |
| 독립 실제 파일 API consumer | 두 Rust Pass — 기록/sync/독립 read-only descriptor 조회·receipt/원본 대조 |
| clippy/rustdoc/fmt | 두 Rust workspace/all-targets/all-features clippy·rustdoc `-D warnings`, 1.96 fmt Pass |
| allocator10 | 두 Rust Pass. query256B/8MiB peak11143/25176199 ≤ 예약110776/67217592B, 잔여0. 기존 RT 할당/해제0/0 유지 |
| Miri | Pass — query10+retention18=28×8=224, strict provenance seed0..7. 실제 파일 retention1개는 기존 Miri 제외 계약 유지 |

[REV-014](reviews/REV-014_TASK-010_CODE_REVIEW.md) RV-021~023은 로컬 조치/검증 Pass로 Resolved다. 원본 로그는 `.log.gz`, `.log`는 줄 끝/EOF 공백만 정규화한 뷰이며 각각의 hash를 results.json에 기록했다. 실제 CPU 처리량·p95/IO 간섭은 측정하지 않았으며 native GAP-004·장비·fresh audit·commit/push는 미실행이다. 변경 없는 pool/control/routing unsafe 영역의 Miri 전체 반복은 하지 않았다. TASK-010/MS-004 In Progress, Human 구현 리뷰 대기·Gate4/5 Not Ready를 유지한다.

<a id="ev-018"></a>
### EV-018 — TASK-011 mono 재생·유한 prefetch·시간/취소 제어

- 대상: TASK-010 소스1972649·문서f92dd17 게시 후 작업 트리. 신규 `replay/mod.rs`, `tc_006_replay.rs`; query의 crate-private 1건 page/검증된 buffer 접근, lib export·retention/실제 파일 consumer/allocator·native recipe 변경. 검사 명령·소스54개/로그 SHA-256(비공개 원시 근거: `imported_context/task_011_2026-10-30/results.json`)에 고정한다.
- 실행: 2026-10-30 / AI / 로컬 Linux x86_64 / Rust1.85.0·1.96.0, Miri nightly-2026-10-26. 실제 장비 수락 환경은 아니다.
- TDD: 미구현 replay import/API Red 뒤 첫 가상시계4개 Green. 자가 리뷰 RV-024(늦은 소비 중 배속 변경 후 후속 간격 붕괴)·RV-025(blob IO 오류 뒤 terminal 정리 누락)의 행동 Red2개→수정→회귀 Green. 잘못된 invalid-seek fixture는 원 query.to가 u64::MAX+1이라 u64::MAX seek가 유효했던 harness 오류로 구분하며 제품 Red로 세지 않는다.

| 범위·검증 | 결과·유효 범위 |
|---|---|
| replay10 | mono/tie 순서·leading gap/빈 선택 End·0.5/1/2배속·pause/resume·host now 역행·late consumer·배속 변경 중 overdue·checked deadline overflow, seek의 세대/미전달 폐기/paused/End 재개·이전 blob 세대/잘못된 range 거절·1건 prefetch/반복 blocked IO 차감 없음·누적 read 상한/오류/취소/만료/stop 예약 반환 |
| query10·retention19 | 기존 snapshot 페이지/정렬/blob 계약 회귀, custom reader Drop 중 pin을 반환하지 않는 것을 검증. 기존 reader 수명 시험에 replay 정상/IO/취소/expiry 4경로를 추가해 실제 close 이후만 pin slot/예약 재사용 |
| 두 Rust 각16features | Pass — 16조합·독립 actual-file consumer·예제/allocator. consumer는 파일 기록/sync→독립 read-only descriptor→query 후 Replay로 receipt/inline payload2건과 End/stop/예약 반환을 대조 |
| clippy/rustdoc/fmt | 두 Rust workspace/all-targets/all-features clippy·rustdoc `-D warnings`, 개발1.96 fmt Pass |
| allocator10 | 두 Rust Pass — query 후 replay256B/8MiB·blocked poll16회·bounded blob256B, peak11143/25176199 ≤ 예약110776/67217592B, 잔여0. RT 할당/해제0/0 유지. Replay는 Snapshot의 버퍼/예약을 공유하고 추가 heap prefetch queue를 만들지 않음 |
| Miri | Pass — query10+replay10+retention18=38×8=304, strict provenance seed0..7. 프로그램3개/seed별 성공 summary24개 대조. 실제 FileStore 시험1개는 기존 Miri 제외 |

[REV-015](reviews/REV-015_TASK-011.md) RV-024/025 조치·최종 검사10개 exit0로 Resolved다. source54개는 matrix/Miri/현재 hash가 일치하며 `.log.gz`는 원본, `.log`는 후행/EOF 공백 정규화 뷰로 각 hash를 기록했다. prefetch1건·동기식 borrowed frame/세대 제어는 로컬 범위이며 외부 adapter의 이미 복사/전송한 record를 실제 취소했다고 주장하지 않는다. 원본의 누락 건수를 시간 간격에서 추정하지 않고 빈/종료 선택을 End로 보고한다. End는 마지막 blob read를 위해 snapshot을 유지하고 stop/Drop·terminal 오류에서 실제 reader close 후 반환한다. 현재 배속은 양수 u32 유리수, 제어 전환은 정수 media ns로 내림하며 실제 timer가 아니다.

native GAP-004·다른 OS·실제 timer 지터/처리량/p95·수집 IO 간섭/장비·remote/live/CLI·fresh audit·TASK-011 commit/push는 미실행이다. TASK-011/MS-004 In Progress·TC-006 하위 검증만 완료하며 Human 리뷰와 Gate4/5 Not Ready를 유지한다. 기존 unsafe pool/control/routing을 변경하지 않아 해당 Miri 전체는 반복하지 않았다.

<a id="ev-019"></a>
### EV-019 — TASK-011 REV-016 반입·방어적 정리/진단 API

- 승인/대상: 2026-10-31 Human의 프로젝트 브리핑·리뷰 반입 및 처리·TASK-011 요약 요청. HEAD `50190f1`(재생 소스 `ccecf4a`) 위 미커밋 작업 트리의 `replay/mod.rs`·`tc_006_replay.rs` 2파일 변경이다. 명령/환경·source54개/로그 SHA-256(비공개 원시 근거: `imported_context/task_011_review_fixes_2026-10-31/results.json`)·재현 script(비공개 원시 근거: `imported_context/task_011_review_fixes_2026-10-31/verify.py`) 참조.
- 실행: 2026-10-31 / AI / 로컬 Linux x86_64 / Rust1.85.0·1.96.0, Miri nightly-2026-10-26. 실제 수락 장비가 아니다.
- RV-026: 현 불변식 `anchor_host <= due <= now`와 `late=now-due`에서 지적된 checked_add overflow는 불가능하다. 결함 주장은 성립하지 않으며 방어적으로 fail→stop 정리만 통일했다. 상한 근처 늦은 전달과 다음 deadline 한도의 예약 반환 시험은 수정 전에도 Pass(baseline(비공개 원시 근거: `imported_context/task_011_review_fixes_2026-10-31/baseline-host-limit.log`)); 이를 결함 Red로 세지 않는다.
- TDD: RV-027/028의 접근자·Display·REALTIME·Debug 부재 compile Red(비공개 원시 근거: `imported_context/task_011_review_fixes_2026-10-31/red-public-diagnostics.log`) → 구현 후 Green. 공개 진단과 host 경계 시험 2개를 추가했다.

| 범위·검증 | 결과·유효 범위 |
|---|---|
| 두 Rust workspace/all-features | Pass — replay12·query10·retention19 및 기존 전체 단위/통합/doc·allocator10. actual file replay core consumer도 각 별도 실행 Pass |
| clippy/rustdoc/fmt | 두 Rust workspace/all-targets/all-features clippy·rustdoc `-D warnings`, 개발1.96 fmt Pass |
| allocator | 두 Rust RT 할당/해제0/0 유지, query/replay256B·8MiB peak11143/25176199 ≤ 예약110776/67217592B·잔여0 |
| 영향 Miri | replay12×8=96 Pass, strict provenance seed0..7. 병렬 출력의 `passed/failed` 8개 summary 대조 |

검사10개 exit0·검사 전후 source54개 hash 일치. `.log.gz` 원본과 `.log` 후행/EOF 공백 정규화 뷰를 각각 hash로 기록했다. [REV-016](reviews/REV-016_TASK-011_CODE_REVIEW.md) Open→In Progress→Resolved 뒤 2026-10-31 Human 최종 구현 승인으로 REV-015/016·RV-024~028을 Closed로 마감했다. 신규 unsafe/RT/의존성·lock/feature 구성 변경0이며 현 API 소비 경로(poll·배속/seek/pause·blob·종료, 실제 파일 consumer, 예약/RT guard)를 회귀했다. 16 feature 조합과 query/retention Miri 전체는 영향이 없어 반복하지 않았으며 이전 EV-018 범위와 구분한다.

native GAP-004·다른 OS·장비/실제 timer·remote/live/CLI·fresh audit·커밋/푸시는 미실행이다. TASK-011은 Human 최종 구현 승인·REV-015/016 Closed이며 TASK-011/MS-004 In Progress·Gate4/5 Not Ready·TASK-008/010 Human 최종 리뷰 대기를 유지한다.

<a id="ev-020"></a>
### EV-020 — TASK-011 REV-017 반입·배속 비교/오류 진단·MSRV 유지

- 요청/대상: 2026-10-31 Human 「프로젝트 브리핑하고, 리뷰 반입하고, 승인 해야 하는 업무 보고해줘」. HEAD `97463bc`(기존 재생 소스c6cc5a5) 위 미커밋 작업 트리. query/mod.rs·replay/mod.rs·tc_006_replay.rs 3파일 변경. 명령/환경·source54개/로그 SHA-256(비공개 원시 근거: `imported_context/task_011_final_review_fixes_2026-10-31/results.json`)·재현 script(비공개 원시 근거: `imported_context/task_011_final_review_fixes_2026-10-31/verify.py`).
- 실행: AI / 2026-10-31 / 로컬 Linux x86_64 / Rust1.85.0·1.96.0·Miri nightly-2026-10-26. 현재 PC의 제품 성능 수락 시험과 구분한다.
- TDD: `is_equivalent` API 부재 compile Red(비공개 원시 근거: `imported_context/task_011_final_review_fixes_2026-10-31/red-speed-equivalence.log`), 오류 Display 행동 Red(비공개 원시 근거: `imported_context/task_011_final_review_fixes_2026-10-31/red-error-display.log`) → 최소 구현 Green. 두 테스트를 추가했다. RV-029는 경고/호환 정렬로 형식적 실패 테스트를 만들지 않았다.

| 검증 | 결과·유효 범위 |
|---|---|
| 두 Rust workspace all-features | Pass — replay14·query10·retention19 및 기존 단위/통합/doc·RT allocator10. 배속 비율과 u32 최대 교차곱/성분 보존, 원인별 메시지·IO 분류/텍스트 보존 검증 |
| 실제 파일 consumer | 두 Rust core Pass — 실제 기록/sync→query/replay·종료·예약 반환 |
| clippy/rustdoc/fmt | 두 Rust workspace/all-targets/all-features `-D warnings`·rustdoc `-D warnings`, 1.96 fmt Pass |
| allocator | 두 Rust RT 할당/해제0/0. query/replay256B·8MiB peak11143/25176199 ≤ 예약110776/67217592B·잔여0 |
| 영향 Miri | replay14 단일 seed·strict provenance Pass. `RUSTFLAGS=-D deprecated`로 query 예약 호출의 nightly 경고 처리도 확인. 기존 EV-019의 8 seeds와 구분 |

검사10개 exit0·검사 전후 source54개 hash 일치. `.log.gz` 원본과 `.log` 정규화 뷰 hash를 보존한다. [REV-017](reviews/REV-017_TASK-011_FINAL_REVIEW.md) RV-029~031 Resolved·추가 조치 Human 승인 대기. RV-029는 표준 라이브러리 소스 근거로 MSRV1.85가 지원하지 않는 try_update 전환 대신 한 함수의 deprecation 억제를 수용했다. RV-030은 Eq 성분 비교와 set_speed 동작 유지, RV-031은 오류 variant·terminal 처리/QueryError 표시·원 IO를 유지한다. 새 H/J 설계 결정·ADR 승격 대상은 없다.

native GAP-004(공개 후 T3), PC 성능/실제 timer·UPS 시뮬레이션·다른 OS·fresh audit·commit/push는 미실행. RT/unsafe·의존성/lock/feature 구성 변경 없음. 16 feature 조합·기존 unsafe 영역 전체 Miri는 영향이 없어 반복하지 않았다. TASK-008/010 최종 구현 리뷰·TASK-022 수치 프로필 잔여, TASK-011/MS-004 In Progress·Yellow·Gate4/5 Not Ready 유지. 기존 EV-018/019 Human 승인은 이번 추가 조치의 승인으로 확대하지 않는다.

<a id="ev-021"></a>
### EV-021 — TASK-022 local-pc-v1 프로필 준비·읽기 전용 사전 점검

- 요청: 2026-10-31 Human 「승인, 다음작업 진행하자」. TASK-008 EV-012/013·TASK-010 EV-016/017·TASK-011 EV-020 최종 구현 승인, REV-009/010/013/014/017 Closed. 기존 source54개 hash가 EV-020과 일치해 성공 시험을 반복하지 않았다.
- 준비 대상: [local-pc.toml](../../test-profiles/local-pc.toml)·[사전 점검 script](../../scripts/check-test-profile.py)·[TASK-022 초안](../04_implementation/tasks/TASK-022.md). 관측(비공개 원시 근거: `imported_context/task_022_profile_2026-10-31/preflight.json`)·점검/소스/참조 hash(비공개 원시 근거: `imported_context/task_022_profile_2026-10-31/checks.json`)·선언 결과(비공개 원시 근거: `imported_context/task_022_profile_2026-10-31/plan.json`)·준비 미충족 결과(비공개 원시 근거: `imported_context/task_022_profile_2026-10-31/require-ready.json`).
- 범위: AI / 현재 Linux generic / 읽기 전용 환경·공간/CPU/도구 관측, 프로필 선언 검증. run 디렉터리/시험 데이터 생성·부하·설정 변경/도구 설치·제품 성능/RT/UPS·native CI·commit/push 없음.
- 문서 첫 검토: 장비 방식은 확정됐으나 P0 도구·기한/합성 작업량·저장 경로/cap·CPU/SMT·RAM2배 실행량이 비어 있는 상태를 확인하고 Draft에 구체화했다. 제품 결함 Red 또는 성능 합격으로 세지 않는다.
- 점검: 기본 선언 exit0(Valid/NotRun), `--require-ready` exit2(승인·RT 부팅·성능 harness·실앱 통합·UPS adapter 잔여). 기간60초/RAM2배 미달, 메모리 합계 불일치, CPU 중복, 최소RAM 조건 약화, UPS 전달지연 예산 초과의 5개 부정 입력을 각각 exit1로 거절했다. 체크가 범용 스키마/모든 malformed 입력을 검증한다고 주장하지 않는다.
- 관측: generic7.0.0-42·CPU2↔10/3↔11 SMT·`/data/build` ext4 noatime·여유341,256,384,512B. 선언 P3 본측정 payload123,867,955,200B, 실제 MemTotal2배119,500,521,472B 이상. 예열/metadata/active 포함168,550,023,168B ≤ cap171,798,691,840B, cap+reserve240,518,168,576B ≤ 현재 여유다. 실제 실행 전에 재검사하며 OS cache/앱 메모리를 logger 예산 밖에서 별도 기록한다.

**판정은 프로필 준비 완료·수치 기준 Draft·제품 시험 Not Run이다.** 장비/UPS 방법은 ADR-011 승인 유지, 새 기한/작업량·경로/자원 한도 확정은 Human 검토 대상(J). TASK-022 In Progress, OQ-002/GAP-001 프로필 확정·실측·GAP-004 공개 후 이월 유지. TC-012/TC-011·P0~P6 합격이나 R1 성능 달성 근거가 아니다.

EV-021 후속 — 2026-10-31 Human의10ms 요청으로 합성 control 주기/기한을10ms, 연산500µs 유지로 조정했다. 새 선언/hash/준비 점검(비공개 원시 근거: `imported_context/task_022_profile_2026-10-31/control-10ms-checks.json`)에서 Valid exit0·require-ready exit2를 확인했다. 기존 checks.json의 프로필 hash는 20ms 스냅샷(비공개 원시 근거: `imported_context/task_022_profile_2026-10-31/profile-control20ms.toml`)과 대응하며 현재 프로필 hash는 새 근거를 따른다. 실제 dot-probe 설정·제품 소스는 수정하지 않았다. 전체 프로필 Draft·제품 성능/RT/UPS NotRun 유지.

EV-021 수치 승인 — 2026-10-31 10ms 주기 조정 보고 후 Human 「승인」으로 local-pc-v1 Approved를 반영했다. 승인 스냅샷/hash·사전 점검(비공개 원시 근거: `imported_context/task_022_profile_2026-10-31/approval-checks.json`)에서 선언 Valid exit0·require-ready exit2, pending에서 승인 대기 제거를 확인했다. 이전 Draft/20ms·10ms 검증 근거는 각각 당시 스냅샷과 대응하며 현재 프로필 hash는 승인 근거를 따른다. 제품 실행 NotRun·TASK-022 In Progress·선행 harness/실앱 통합/UPS adapter·RT 부팅·GAP-004 공개 후 이월은 유지한다. 앞선 Draft/수치 검토 대기는 승인 전 이력이다.

<a id="ev-022"></a>
### EV-022 — TASK-012 bounded gRPC·수신 ACK·host 관리·TLS

- 요청/대상: 2026-10-31 Human 「권장대로 진행」, HEAD `97463bc` 위 기존 승인 변경을 보존한 미커밋 작업 트리. remote 모듈/서버·native DTO/receiver·proto·external ledger 공유·TLS feature/lock edge·독립 consumer/allocator 및 feature/proto 검사. 소스70개/검사11개/로그 SHA-256(비공개 원시 근거: `imported_context/task_012_2026-10-31/results.json`)·재현 script(비공개 원시 근거: `imported_context/task_012_2026-10-31/verify.py`).
- 실행: AI / 2026-10-31 / 로컬 Linux x86_64 / Rust1.85.0·1.96.0 / Miri nightly-2026-10-26. PC 정량 수락 프로필/P4 LAN 성능 시험과 구분한다.
- TDD: 공개 API 부재 Red(비공개 원시 근거: `imported_context/task_012_2026-10-31/red-public-api.log`)→native API/구현. 자가 점검 RV-032 malformed auth·RV-033 stale generation·RV-034 reply Vec capacity·RV-035 blob 요청 범위 초과의 행동 Red→조치→Green을 보존했다. [REV-018](reviews/REV-018_TASK-012.md) 참조. 초기 두 차례 성공 실행은 interim-before-reply-capacity/interim-before-blob-range에 분리하고 현재 최종70 source만 현재 근거로 사용한다.

| 검증 | 결과·범위 |
|---|---|
| 두 Rust 각16feature | Pass — core/remote/DB/tracing/zstd 조합, 네트워크 없는 독립 core consumer·remote native consumer·예제·RT allocator core10/remote11 |
| 원격 전용13개 | unit10+public3 Pass. 실제 gRPC8MiB32조각·CRC/인계 뒤 ACK·ACK 전 Pending/미확인 종료 Unknown·Gap 범위/reason·읽기/관리 권한·TLS·malformed auth/버전·TTL/offset/checksum/세대·command timeout 후 실제 owner permit 유지·reply encoded/capacity/요청 길이 |
| 실제 파일/host bridge | OS File write/flush된 complete chunk→독립 read-only snapshot Query blob capability→ReadBlob3bytes·Replay pause·Completion 관측. 실제 수신 ACK 뒤 remote Complete, 미확인 종료는 Unknown, 두 경우 파일 Written 유지 |
| 정적·문서·schema | 두 Rust workspace/all-targets/all-features clippy/rustdoc `-D warnings`,1.96 fmt Pass. proto9message83field/tag/type/modifier 대조 및 설치 protoc compile Pass |
| requested-byte 계측 | remote hub 초기화+receiver256B/8MiB peak5744/8655984 ≤ 합계 예약2668288/27833344B·잔여0. 기존 RT 할당/해제0/0 유지. TLS/HTTP2/runtime 전체 heap/RSS·OS cache/host buffers는 별도 headroom이며 이 계측 범위 밖 |
| 영향 Miri | public3+receiver2+hub1=6×8 seeds=48 Pass·strict provenance. 성공 summary24개 대조. 소켓/TLS/File는 native 로컬이며 Miri로 확대하지 않음 |
| dependency/feature 경계 | package/version 집합 변경0, lock 변경 근거(비공개 원시 근거: `imported_context/task_012_2026-10-31/dependency-edges.json`)의 tonic→tokio-rustls·rustls→log edge만 활성화. core consumer에 tokio/tonic/네트워크/압축 미필수 |

검사11개 exit0·검사 전후 source70개 hash 일치. `.log.gz`는 원본, `.log`는 후행/EOF 공백 정규화 뷰로 각각 hash를 기록한다. [REV-018](reviews/REV-018_TASK-012.md) RV-032~035 Resolved·Human 최종 구현 리뷰 대기. Task/MS는 In Progress·Yellow·Gate4/5 Not Ready 유지. 승인된 §14/ADR-007·009 정책 구체화이며 새 ADR은 만들지 않았다.

native GAP-004 공개 후(T3), 다른 OS·실제 LAN/정량 timer/전체 RSS·PC 성능/UPS·dot-probe/운영 보안 정책·TASK-013 CLI/SDK·TASK-016/017 등 관리 backend·fresh online audit·commit/push는 미실행이다. 서버의 테스트 실행은 종료했고 상시 데몬/실제 배포를 수행하지 않았다. 기존 unsafe pool/control/routing 전체 Miri는 변경 영향이 없어 반복하지 않았다.

<a id="ev-023"></a>
### EV-023 — TASK-012 REV-019 연결 포화·credential 비교·receiver 수명 보강

- 대상: 소스 `ca1694a6f93a8fe5f6f93bc86b346bcdbc1583f6`. source70개/검사9개/hash(비공개 원시 근거: `imported_context/task_012_review_fixes_2026-10-31/results.json`)·재현 script(비공개 원시 근거: `imported_context/task_012_review_fixes_2026-10-31/verify.py`)·commit blob70개 일치(비공개 원시 근거: `imported_context/task_012_review_fixes_2026-10-31/commit.json`). EV-022는 이전 형상의 이력이다.
- 실행: 2026-10-31 / AI / 로컬 Linux x86_64 / Rust1.85.0·1.96.0 / Miri nightly-2026-10-26. PC 성능/RT/UPS 수락 실행이 아니다.
- TDD: 고정 크기 Credential primitive 부재 compile Red, 기존 포화 경로에서 즉시 자기 wake1회 행동 Red → 각각 Green. 기능 시험을 타이밍 공격 측정/constant-time 증명으로 세지 않는다.
- 변경: 초과 연결 거절 후10ms timer wake, bind 시 고정256B credential 정규화·subtle2.6.1 bytes/길이 비교, 연결별 receiver/gate 한도·예산 수명 지침. 기존 lock package/version 집합 그대로, remote 전용 subtle 직접 edge1개만 추가했다.
- 결과: 두 Rust각16feature·core/remote 독립 consumer·RT allocator core10/remote11·프로토콜9message83field·clippy/rustdoc `-D warnings`·fmt Pass. 새 회귀3개(포화/credential/gate), 기존 소켓/TLS/관리·ACK/파일/완료 회귀 포함. 영향 Miri receiver3×8=24 + credential1=25 Pass. Miri의 기존 wire native dead_code 경고2개는 socket 테스트 제외에 따른 것이며 native 경고0과 구분한다.
- 원본 로그 `.log.gz`와 공백 정규화 뷰 `.log` hash, source 검사 전후 동일을 결과 JSON에 보존했다. 기존 unsafe 전체 Miri는 변경 영향이 없어 반복하지 않았다.
- 수락: Human 기존 로컬 구현 승인·마감 위임을 근거로 검증 뒤 AI 수락. REV-018/019 Closed, TASK-012는 로컬 Human 리뷰 완료/native·실측 잔여로 In Progress다. TASK-013 착수 승인 유지.
- 미검증: native 공개 후(T3)·다른 OS·PC 성능/RT/UPS/LAN/RSS·실제 dot-probe/운영 backend·전체 인증 시간 특성. Gate4/5 Not Ready 유지.

<a id="ev-024"></a>
### EV-024 — TASK-013 착수·클라이언트 연결별 수신 수명 API

- 대상: 소스 `86b50ef41f6bb35193b4b9605af360dc27964159`, 새 dot-logger-client crate와 workspace/lock 등록. source74개/검사12개/log hash(비공개 원시 근거: `imported_context/task_013_start_2026-10-31/results.json`)·검증 script(비공개 원시 근거: `imported_context/task_013_start_2026-10-31/verify.py`)·commit blob74개 일치(비공개 원시 근거: `imported_context/task_013_start_2026-10-31/commit.json`). 외부 package/version은 그대로이며 로컬 workspace package1개만 추가했다. TASK-012 코드 조치 근거는 EV-023을 유지하고 현재 통합 workspace snapshot은 EV-024다.
- 실행: 2026-10-31 / AI / 로컬 Linux x86_64 / Rust1.85.0·1.96.0 / Miri nightly-2026-10-26. 실제 client transport/CLI·성능/RT/장비 수락 실행이 아니다.
- TDD: 공개 ClientReceiver/ClientError/ReceiverConfig 부재 compile Red → 통합3개 Green. 재연결 후 old fragments/ready handoff/ACK 거절·서버 ID 재사용·외부 old owner 실제 종료까지 예약 보존·동일 연결 세대/consumer 거절·잘못된/중복/다른 연결 거절·잔여 예약0을 확인했다.
- 결과: 두 Rust workspace all-features·client no-default·독립 core consumer·clippy/rustdoc `-D warnings`·fmt Pass. workspace에 기존 core/remote·소켓/TLS/ACK/파일/allocator11 회귀가 포함된다. metadata graph에서 독립 core consumer와 기본 client가 Tokio/tonic/HTTP/압축/tracing/subtle을 요구하지 않음을 확인했다. 영향 client Miri3×8seeds=24 Pass(strict provenance), 검사 전후 source74개 불변. 원본 gzip/공백 정규화 뷰 hash를 별도 보존했다.
- 개발 자가 점검 [REV-020](reviews/REV-020_TASK-013_RECEIVER_START.md) Pass·위임된 첫 단위 수락/마감 Closed. TASK-013/MS-004 In Progress·Gate4/5 Not Ready 유지. 상위 Task 완료 체크를 채우지 않는다.
- 미구현/미검증: 실제 client socket/재연결·endpoint/TLS/token/버전·요청/stream transport·CLI JSON/exit/Ctrl-C·query→replay/오프라인 파일/예제/dot-probe. raw ACK 추출 후 실제 연결로 보내는 경쟁/수명은 transport 구현에서 검증해야 한다. native 공개 후(T3)·PC 성능/RT/UPS/LAN/RSS/다른 OS는 별도다.

<a id="ev-025"></a>
### EV-025 — TASK-013 native client/CLI·오프라인·취소/ACK 사용자 경로

- 대상: 소스 `6863268d591fcd1440d2020129f40136949ceff3`, source92개/검사15개/로그 hash(비공개 원시 근거: `imported_context/task_013_2026-10-31/results.json`)·재현 script(비공개 원시 근거: `imported_context/task_013_2026-10-31/verify.py`)·commit blob92개 일치(비공개 원시 근거: `imported_context/task_013_2026-10-31/commit.json`). EV-024는 첫 수신 수명 단위의 이전 형상이다. 기존 core/unsafe 제품 소스 변경0이다.
- 실행: 2026-10-31 / AI / 로컬 Linux x86_64 / Rust1.85.0·1.96.0 / Miri nightly-2026-10-26. 다른 OS/native/장비 수락을 뜻하지 않는다.
- TDD: transport 공개 API 부재와 CLI exit/JSON 행동 Red 후 구현. 개발 자가 점검 RV-039~045의 사전 입력 검사·등록 중복·모순/불량 완료 응답·재생 generation·일반 파일·인증 env·Gone 분류 Red→Green을 [REV-021](reviews/REV-021_TASK-013_CLIENT_CLI.md)에 보존했다.

| 검증 | 결과/범위 |
|---|---|
| 두 Rust 각16feature·선택 core/client 그래프 | Pass — core/remote/DB/tracing/zstd·독립 실제 파일 consumer/remote consumer·RT allocator core10/remote11. CLI를 포함한 workspace metadata 대신 선택 normal/build graph를 검사해 격리 유지 |
| 두 Rust workspace·기본 client | Pass — client codec1/기존 수신수명3/transport7·별도 CLI process10과 기존 core/소켓/TLS/파일/완료 회귀. client 기본 feature에서 네트워크 강제 없음 |
| 실제 transport | 8MiB32조각·CRC·인계 전 Pending/후 ACK·Gap/consumer 거절/disconnect Unknown·인계 뒤 취소 AckUnknown, TLS/Read/Manage/비밀값 비노출, 실제 host Command 취소 뒤 permit 유지/완료 후 재사용 |
| CLI 실제 사용자 경로 | 버전 NDJSON/고정 exit0/2/3/4·원래 read-only 파일 Query/Blob→remote Replay start/pause/resume/seek/stop·offline query/timed replay·실제 Ctrl-C/정리·출력 cap·stdout 성공만 ACK/닫힌 파이프 Unknown·독립 복구/source bytes 불변·등록 검증/Gone 표시 |
| clippy/rustdoc/fmt·schema | 두 Rust -D warnings Pass·fmt Pass. 서버/client 두 사본 각각9message83field·protoc Pass. SDK 예제 all-targets compile·CLI JSON 선언 예제 유효 |
| 영향 Miri | strict provenance·8seeds: 기존 수신 수명3×8=24+codec1×8=8, 총32 Pass. 실제 socket/TLS/process/OS file/signal은 native 로컬 실행이며 Miri 범위 밖 |
| cached audit/의존 | cargo-audit0.22.2 `--no-fetch --deny unsound --json` exit0, 캐시 DB1378 advisory·취약점0/unsound0·기존 paste 경고1. DB last-commit/updated는 출력 null, fresh online update 미실행. 기존 package/version 교체0, CLI 로컬1개·외부6개(anstyle1.0.14/clap4.6.6/clap_builder4.6.6/clap_lex1.1.0/errno0.3.14/signal-hook-registry1.4.8) 추가·MIT OR Apache-2.0 선언/MSRV 근거 결과 JSON |

검사 전후 source92개 동일·commit blob92개 일치. 원본 `.log.gz`와 공백 정규화 `.log`의 hash를 구분한다. 코드리뷰 기준의 개발 자가 점검 REV-021은 위임된 AI 로컬 수락으로 Closed다. Task 목록의 12열 헤더/데이터 대 13열 구분선 오류를 12열로 수정했고 UTF-8·26개 Task 보존·실제 Markdown 렌더 table0→1/헤더12/데이터312 cell을 확인했다. 원본/수정 hash·renderer 근거(비공개 원시 근거: `imported_context/task_013_2026-10-31/task-registry-repair.json`)를 보존했다. Git/원격 동기화는 세션 로그를 따른다.

미실행/후속: GitHub 공개 후(T3) native·다른 OS/실제 dot-probe 화면/운영 보안·TASK-016/017 관리 backend·fresh advisory update·LAN/RSS/PC 성능/RT/UPS/24h. CLI의 Unavailable/Unsupported와 file sync/namespace sync 구분을 유지한다. TASK-013은 로컬 구현 완료/native 잔여로 In Progress, MS-004/Gate4·5 미완료다. 후속 TASK-014 자동 착수 없음.

<a id="ev-026"></a>
### EV-026 — REV-022 client/CLI·server 오류 및 구독 대기 조치

- 형상: `eb39cb2`, source92개·검사14개·로그 hash(비공개 원시 근거: `imported_context/rev_022_fixes_2026-10-31/results.json`)·재현 script(비공개 원시 근거: `imported_context/rev_022_fixes_2026-10-31/verify.py`)·commit blob92개 일치(비공개 원시 근거: `imported_context/rev_022_fixes_2026-10-31/commit.json`).
- TDD: transport/CLI Red6개(비공개 원시 근거: `imported_context/rev_022_fixes_2026-10-31/red.json`) → Green. handoff 사전 거절·유휴 local next owner 보존·Corrupt/과대응답 진단·tail preflight·정확 limit·host Command Drop 불명 표시. 추가 실제 TCP 분할 대기 만료/재대기 후 CRC/ACK 검증.
- 2026-10-31 로컬 Linux / Rust1.85.0·1.96.0 각각16feature/consumer·workspace·기본 client·clippy/rustdoc -D warnings, fmt·CLI 예제 검사14개 exit0. transport11·CLI13·수신수명3·codec1, 영향 Miri strict provenance8seeds×4=32 Pass. dependency/lock·wire 두 사본·core unsafe 변경0.
- [REV-022 §8](reviews/REV-022_TASK-013_INDEPENDENT_REVIEW.md#8-조치검증-및-위임-수락--2026-10-31-011) RV-046~055 로컬 조치/판정 수락 및 Closed. RV-049 최적화는 TASK-022 실측 뒤, RV-053 서버 lease 초과 유휴/재구독 연속성은 TASK-020 화면 수락 후속이다. heartbeat/lease wire 변경은 하지 않았다.
- 기존 승인을 재요청하지 않고 AI 위임 수락한다. native 공개 후(T3)·실앱/장기 tail/LAN/RSS/PC/RT/UPS/24h·구버전 바이너리 교차 검증·Gate4/5는 잔여다. cached audit는 dependency 불변으로 기존 EV-025를 재사용하며 fresh audit는 수행하지 않았다.

<a id="ev-027"></a>
### EV-027 — TASK-014 고정 계측·유한 이력·대상별 결과

- 형상: `3164f0d`, source97개/검사14개/로그 hash(비공개 원시 근거: `imported_context/task_014_2026-10-31/results.json`)·재현 script(비공개 원시 근거: `imported_context/task_014_2026-10-31/verify.py`)·디스크/commit blob97개 일치(비공개 원시 근거: `imported_context/task_014_2026-10-31/commit.json`). 제품 unsafe/외부 dependency/lock·wire 변경0.
- TDD: telemetry API 부재 compile Red(비공개 원시 근거: `imported_context/task_014_2026-10-31/red.json`) → TC-009 로컬6개 Green. small/raw 제출·대여 실패·skip/reject·배출 후 수량·retired target·동시 조회·reset/301ring·시간 누락/foreign session·control 부족. 포화 private1개, allocator2개 추가(활성 수집·Drop/표본 할당0/해제0, enable live/peak<=추가 control 예약·1024회 이력 재할당0).
- 2026-10-31 로컬 Linux / Rust1.85.0·1.96.0 각각16feature/독립 consumer/workspace·기본 client·clippy/rustdoc -D warnings, fmt·overhead fixture debug128 smoke 검사14개 exit0. Miri nightly-2026-10-26 strict provenance8seeds×(TC-009 6+포화1)=56 Pass. 초기 allocator 시험의 drop_non_drop lint는 기존 프로젝트 방식으로 정리했으며 실패 로그/당시 results를 before-lint-fix-*로 보존했다.
- [REV-023](reviews/REV-023_TASK-014_TELEMETRY.md) 개발 자가 점검 Pass·기존 위임에 따른 AI 로컬 수락/Closed. 검증 근거는 위의 코드·파일/명령·환경 범위이며 MS-005/TC-009 전체 완료가 아니다.
- 미실행: 기본 계측 완료 처리량 비용≤5%·계측 포함 RT 지연·PC 실측/프로필·LAN/RSS/장기 부하·다른 OS/native 공개 후T3·실앱/자동1초 worker·원격 runtime metrics backend. fixture debug128은 실제 성능 수락이 아니며 수치는 로그의 smoke 이력이다. 용량/예측·추정 오차·설정 변경/비교/간편 점검은 TASK-015~017 및 관련 Task다. Gate4/5 Not Ready를 유지한다.

<a id="ev-028"></a>
### EV-028 — TASK-015 여유·병목·보존 리포트

- 대상: 소스 `95a63a6f94c1985a3b43bbde32e5134dcdebbdd1`. source100개/검사13개·명령/환경·로그 SHA-256(비공개 원시 근거: `imported_context/task_015_2026-10-31/results.json`)·재현 script(비공개 원시 근거: `imported_context/task_015_2026-10-31/verify.py`)·commit blob 대조(비공개 원시 근거: `imported_context/task_015_2026-10-31/commit.json`). dependency/lock·RT/unsafe·wire 변경0.
- TDD: API 부재 compile Red→리포트14개, 후속 session clock/독립 quota·u64 horizon 초과/AtLimit·Estimated provenance assertion Red→Green. 실제 window→report 통합1개(계측 suite7개), 관리 build1024회 할당0/해제0 추가1·공개 core/remote consumer 회귀. [개발 자가 점검 REV-024](reviews/REV-024_TASK-015_REPORT.md) RV-056~059 조치 후 위임 로컬 수락/Closed.
- 두 Rust1.85.0/1.96.0 각각16feature/독립 consumer/기존 RT allocator·workspace/all-features·core-client·clippy/rustdoc -D warnings, fmt 검사13개 exit0. Miri nightly-2026-10-26 strict provenance8seeds×(report14+telemetry7)=168 Pass. 최종 source hash 불변·commit blob 일치. 첫 MSRV clippy의 closure 불필요 borrow는 공통 Copy 표현으로 조치하고 최종 소스 전체를 재검증했다. 실패 원본은 before-lint-fix에 보존한다.
- 보고 계약: session/revision/epoch/실제 구간·환경/부하/target/boundary 보존, 검증 profile 일치/유효성·미측정/포화/만료·Stale provenance, 손실 안정 큐 Overloaded·의도적 skip 분리. bytes/slots·출력정지·filesystem free/reserve와 output quota·순환 보존/실제 retained span을 구분한다. 정수 유리수·signed 순증가율·ns 올림·AtLimit/NoGrowth/BeyondRange를 사용한다. 원래 관측과 가정을 함께 유지한다.
- 합성 정확도: 4개 일정 증가율×5/13/60초의12조합에서 독립1초 step simulation과 buffer/disk 예측 오차≤20%를 확인했다. 이는 모델 산술 검증이며 실제 PC/RT IO 예측 오차 수락이 아니다. 파일시스템 여유 변화와 gross 실제 writes/deletes·물리 점유/원본 참조 유지의 출처/동일 구간·overflow 검증 및 capacity evidence는 호스트 책임이다.
- 게시: 소스 95a63a6 origin/main push 및 원격 HEAD 일치(비공개 원시 근거: `imported_context/task_015_2026-10-31/source-push.json`) 확인. 소스/검증 문서는 별도 커밋이며 [skip ci]를 유지했다. native 실행·공개 전환/CI 조회를 수행하지 않았다.
- 미실행: 실제 capacity benchmark·물리 gauge/지연 수집/자동 worker·CLI runtime metrics backend·실앱, PC/RT 실제 예측 오차≤20%/계측 비용≤5%·LAN/RSS/UPS/장기 부하·다른 OS/native 공개 후(T3)·fresh audit. TASK-015/MS-005 In Progress·TC-009 전체·Gate4/5 미완료를 유지한다.

<a id="ev-029"></a>
### EV-029 — REV-025 계측 거절 범주·리포트·이력 복구 정정

- 형상: `9fecaae`, source101개/검사14개·로그 hash(비공개 원시 근거: `imported_context/rev_025_fixes_2026-10-31/results.json`)·재현 script(비공개 원시 근거: `imported_context/rev_025_fixes_2026-10-31/verify.py`)·commit blob101개 일치(비공개 원시 근거: `imported_context/rev_025_fixes_2026-10-31/commit.json`). dependency/lock·unsafe·wire 변경0.
- 권한/범위: Human 상세 브리핑 뒤 「권고대로 진행」, 기존 구현·검증·리뷰 마감·게시 위임. 공개 CaptureCounts/Report 범주 추가·history_len 반환형 정정을 API§15/데이터/README에 반영했고 새 기술·소유권·장기 불가역 결정이 없어 ADR 추가 없음. TASK-016은 Planned/미착수.
- TDD: Red2개(비공개 원시 근거: `imported_context/rev_025_fixes_2026-10-31/red.json`) — TooLarge만으로 Observed Overloaded, poison reset 뒤 sample 실패 → Green. 실제 small/raw/acquire의 용량/계약/수명 분리·raw 재시도·전체 총계/차분/reset·합산 포화·정상 자원 부하/pressure·Stale/invalid 진단을 검증했다. 수집 즉시 판정의 범주 store1개·CounterCell128B·RT 할당/해제0을 유지한다. 이력 Sample 크기 증가는 기존 checked control 예약과 allocator live/peak 검사로 포함한다.
- RV-061은 리뷰 제안③으로 수락: 새 공개 sample/target 이력 없이 호스트 유한 이력·실제 양끝/identity/boundary 대조·checked terminal 차분/최종 pending·누락/Busy/overflow 거절 절차를 문서화했다. 실제 0~11초 window(요청10초)에 target10 complete2/failed1/dropped1/unknown1/pending2·ingress6·다른 target 미혼합을 연결 시험했다. 호스트는 입력 identity와 계측 시점을 책임지고 concurrent 근접 시점 혼합은 유지한다.
- 로컬 Linux7.0.0-42-generic / Rust1.85.0·1.96.0 각각16feature·공개 core/remote consumer·workspace/all-features·기본 client·clippy/rustdoc -D warnings·fmt 검사14개 exit0. TC-009 계측10개/리포트15개·telemetry unit3개, Miri strict provenance8seeds×28=224 Pass. F-11 소비자(small/raw/acquire/일반 재시도·counter/window/report·consumer·allocator/예제) 회귀와 source hash 불변 확인.
- [REV-025](reviews/REV-025_TASK-014-015_INDEPENDENT_REVIEW.md) RV-060/062 수용·RV-061 대안 수용, Open→In Progress→Resolved 후 기존 위임으로 로컬 수락/Closed. 시도 부하율은 accepted+rejected_capacity이며 재시도 중복을 포함해 고유 입력/손실량으로 주장하지 않는다. acquire/계약/수명 거절은 분자 제외.
- 게시: 소스 9fecaae origin/main push 및 원격 HEAD 일치(비공개 원시 근거: `imported_context/rev_025_fixes_2026-10-31/source-push.json`) 확인. 문서는 별도 커밋으로 게시하며 [skip ci] 유지, CI/계정/과금 조회·native 실행·공개 전환은 수행하지 않았다.
- 미실행: native 공개 후T3·다른 OS, PC/RT 실제 성능/계측 비용≤5%/예측 오차≤20%, 물리 gauge/자동 worker·CLI runtime backend·실앱/장기 tail/LAN/RSS/UPS/24h·fresh audit. TASK-014/015/MS-005·TC-009 전체·Gate4/5는 미완료 유지.

<a id="ev-030"></a>
### EV-030 — TASK-016 revision 설정 변경·전후 비교

- 대상: 소스 `0247f3ed03e98f09c90d128c6c1537064aa5a53a`. source102개·검사10개/명령·환경·로그 SHA-256(비공개 원시 근거: `imported_context/task_016_2026-11-01/results.json`) · 검증 script(비공개 원시 근거: `imported_context/task_016_2026-11-01/verify.py`) · commit blob102개 SHA-256 일치(비공개 원시 근거: `imported_context/task_016_2026-11-01/commit.json`). 2026-11-01 / AI / 현재 Linux PC·generic kernel. dependency/lock·unsafe·wire 변경0.
- TDD: publication stub의 Conflict/부분 producer ack/old Delivery Busy 3개 runtime Red(비공개 원시 근거: `imported_context/task_016_2026-11-01/publication-red.log`) → Green. 전환 표본 Observed 오인 runtime Red(비공개 원시 근거: `imported_context/task_016_2026-11-01/transition-red.log`) → RevisionTransition/혼합 Window 금지 Green. Compare는 API 부재 compile Red(비공개 원시 근거: `imported_context/task_016_2026-11-01/compare-api-red.log`) 후 관측 rate/입력·측정 조건/미제공/Stale 차이를 검증했다.
- 설정13개·비교3개·실제 MCAP 단일 revision writer roundtrip1개·RT allocator1개 추가. 기존 수락 route/완료 보존·raw 실제 guard·동일 loan·sampling/Important·idle/부분 적용·이전 capture 후 enable·scope 재대여 위상·잘못된 patch/control 부족·재시작/닫힘/u64 최대·실제 여러 생산자5세대 변경·동일 base 동시 apply 성공1/Conflict1을 확인했다. 실제 수집 before20→after10+skip10과 Report/Snapshot 비교를 연결했고 CPU 절감을 추정하지 않았다.
- Rust1.96.0/MSRV1.85.0 각각16feature·독립 core/remote consumer/기본 client 의존 격리·RT allocator15개·예제, workspace/all-features·clippy/rustdoc -D warnings, fmt **검사10개 exit0**. Miri nightly-2026-10-26 strict provenance8seeds×(lib17+routing19+설정13+비교3+계측10)=**496 Pass**. 검증 중 source102개 hash 불변·commit blob 일치. 새로운 RT 변경 적용/skip/raw/계약 거절/handle Drop 할당/해제0.
- [개발 자가 점검 REV-027](reviews/REV-027_TASK-016_CONFIG_COMPARE.md) Pass·미해결 P1/P2/P3 없음·기존 위임 로컬 수락/Closed. [API §15.2](../03_design_artifacts/interface_contract.md#152-task-016-로컬-설정-변경전후-비교--2026-11-01)의 두 bank·bounded 회수/ack·Conflict/Busy·Normal sampling·기존 target route, 전환/비교 provenance 계약을 확인했다. 신규 핵심 기술/ADR/프로토콜 변경 없음.
- 게시: 소스 0247f3e origin/main push 및 원격 HEAD 일치(비공개 원시 근거: `imported_context/task_016_2026-11-01/source-push.json`) 확인. 문서는 별도 [skip ci] 커밋으로 게시하며 공개/CI/계정/과금 조회나 native 실행은 하지 않았다.
- 미실행: 원격 ApplyConfig/Compare 운영 backend·CLI runtime 연결/자동 worker·실앱, 실제 PC/RT 지연·계측 비용≤5%/오차≤20%, native 공개 후T3/다른 OS·fresh audit·UPS/24h·장기 부하. 단일 revision MCAP 전환은 호스트가 명시 구동한다. TASK-016/MS-005·TC-009 전체·Gate4/5는 미완료다. native 이월은 면제가 아니다.

<a id="ev-031"></a>
### EV-031 — REV-028 반입 조치·TASK-017 S1 계획/예산 착수

- 일자/실행자: 2026-11-01 #004 / AI. 대상: review 조치 `b060c69` + 계획 API `75c609619a1c0a735412b2f10b36064ce9fffe68`. 변경 Rust7개는 현재 commit blob SHA-256과 일치. 명령/결과·대상 hash(비공개 원시 근거: `imported_context/task_017_start_2026-11-01/results.json`).
- REV-028 RV-063/064: 실제 `Producer::apply_pending_config()`의 유휴 worker 호출·잔여 old 자원 조건, compare 안정 Window/새 baseline 사용 지침을 rustdoc/API §15.2에 반영. 전환 표본·혼합 구간 거절→안정 before/after Report·Comparison 종단과 인접/겹침 경계17개 Pass. 로직 변경 없이 문서·시험 보강, REV-028 Closed.
- TASK-017 S1: `diagnostics::CheckPlan`·명시 예산/메모리 계산 선언·경로 문법·신규 physical write allowance를 API 부재 Red(exit101/E0432)→Green 신규5개로 구현. 무부하/운영 파일 불변·directory 미생성, 시간/쓰기 선도달·reserve/취소·u64 경계·수신자 없음/loopback/remote 미측정 선언 검증. 경로 소유권/실제 메모리 예약·IO 실행 증명이 아니며 결과 Pass/Validated 성능을 생성하지 않음.
- 검증 환경: 현재 Ubuntu PC, 개발 Rust1.96.0, MSRV1.85.0, lock 변경 없음. `cargo test --workspace --all-features --locked`329개(문서 시험 포함), 관련22개 Rust1.96/MSRV1.85 각각 Pass. `cargo fmt --all --check`, workspace/all-targets/all-features clippy -D warnings, workspace rustdoc -D warnings Pass. 명령5개 exit0; 로그 원문은 .log.gz, 읽기용 공백 정규화 뷰는 .log에 보존. Miri는 S1에 unsafe/동시성 변경 없어 추가 실행하지 않았다.
- 수락: [REV-028](reviews/REV-028_TASK-016_INDEPENDENT_REVIEW.md) 반입 조치와 [REV-029](reviews/REV-029_TASK-017_PLAN_START.md) 개발 자가 점검의 S1만 기존 위임으로 수락/Closed. 독립 리뷰/Task 전체 완료로 확장하지 않는다. 기존 소비자(수집/완료/라우팅·MCAP·조회/재생·원격/client/CLI·RT allocator)는 workspace 종단 회귀로 확인했다. 기존 게이트/불변식 강화는 없고 additive 계획 API다.
- 미구현/미검증: TASK-017 S2의 실제 명시 run·전용 경로 배타 소유·부하 재현/실제 physical IO·drain/sync/close/cleanup·최종 범위/Pass/Fail/Aborted/Inconclusive, CLI/runtime/원격 backend 및 실앱/PC/RT 비용/오차·UPS·장기/native(T3)/다른 OS·fresh audit. TC-010 Partial·Task/MS In Progress·Gate4/5 Not Ready 유지.

<a id="ev-032"></a>
### EV-032 — TASK-017 S2 실제 합성 파일 실행·동기화·정리

- 대상/실행자: 소스 `5d3349bd3a4b5e398e0064cd4a061759fd6f725d`, 2026-11-01 #005 / AI / 현재 Ubuntu PC. 명령7개·Red witness·source4개 SHA-256/commit blob 일치(비공개 원시 근거: `imported_context/task_017_run_2026-11-01/results.json`). 무압축 product MCAP 한 파일/한 채널·calling worker1이며 생산 capture/라우팅/원격 부하 검증이 아니다.
- TDD: run API 부재 compile Red, 기록 뒤 공간 관측/시계 오류가 prefix footer를 생략하는 반례 assertion Red, 교체된 출력 경로가 synced로 집계되는 반례 assertion Red → 최소 구현/수정 Green. 원본은 .log.gz, 공백 정규화 뷰는 .log로 보존했다.
- 실제 파일15개: 임시 directory/file create_new·기존 운영 bytes 불변·완료/예산 선도달/취소·초기 reserve/관측 오류·진행 중 관측/시계 오류 뒤 prefix finish/sync·공간 급감 footer 실패·경로/symlink/identity 변경·foreign file cleanup 거절·메모리/identity/workers/workload 거절·unsupported receiver/network 무실행·실제 단조 시계. 실제 MCAP prefix/완성 파일의 독립 읽기·payload/revision 및 writer 예산 원복 확인.
- 내부3개: 짧은 쓰기/부분 OS 오류·seek 재쓰기를 포함한 actual Write bytes·cap/reserve backstop·원 OS/sync 오류 보존. 신규 unsafe/RT/원자 연산·dependency/lock/wire 변경 없음. [API §15.4](../03_design_artifacts/interface_contract.md#154-task-017-s2-로컬-합성-파일-점검--2026-11-01).
- 최종 검증: Rust1.96.0 workspace/all-features **347개(문서 시험 포함)**, core lib/S1/S2 관련 **40개**, MSRV1.85.0 관련 **40개**, fmt·workspace all-targets/all-features clippy -D warnings·workspace rustdoc -D warnings Pass. Miri nightly-2026-10-26 strict provenance 내부3종×8seeds=**24 Pass**. 검사7개 exit0·source4개 commit blob/hash 일치. 실제 OS IO 시험은 Miri로 대체하지 않는다.
- 수락: [REV-030](reviews/REV-030_TASK-017_FILE_RUN.md) 개발 자가 점검 Pass/신규 미해결 RV 없음·기존 위임 S2 로컬 수락/Closed. scope는 synthetic file write/finish/sync/close/정리다. written/synced/실제 Write bytes/파일 길이·원래 stop과 최종 outcome·primary/settlement/cleanup 원인을 보존하며 네트워크/장비 capacity Profile/생산 완료 ACK를 만들지 않는다.
- 미구현/미검증: S3 운영 OS free probe·Report/profile/CLI/runtime/원격 backend·실제 capture/라우팅/receiver/실앱, PC/RT 비용/오차/처리량·UPS/장기·native(T3)/다른 OS·fresh audit. 기능 fixture의 공간 값은 제어된 입력이며 실제 디스크 성능/space/자원 수락 증거가 아니다. trusted namespace 외부 변경/panic/kill 후 자동 복구/정리는 보장하지 않는다. Task/MS In Progress·TC-010 Partial·Gate4/5 Not Ready 유지.

<a id="ev-033"></a>
### EV-033 — TASK-017 S3 로컬 운영 host·Report/profile·CLI 연결

- 소스: `f4ff74d5c3e2cb7c0140e6d64567691541437ae5`, source101개 commit blob/hash 일치·검사24개 exit0. 커밋 대조(비공개 원시 근거: `imported_context/task_017_s3_2026-11-01/commit.json`).

- 일자/실행자: 2026-11-01 #006 / AI / 현재 Ubuntu PC generic kernel. 명령/소스 hash·결과(비공개 원시 근거: `imported_context/task_017_s3_2026-11-01/results.json`)·검증 script(비공개 원시 근거: `imported_context/task_017_s3_2026-11-01/verify.py`)·[REV-031](reviews/REV-031_TASK-017_CHECK_HOST.md) 개발 자가 점검 Closed. [API §15.5](../03_design_artifacts/interface_contract.md#155-task-017-s3-로컬-운영-hostcli-연결--2026-11-01).
- TDD: host API/handle_command 부재 compile Red → Green. 공간 probe 중 시각/취소 도래 뒤 새 record 수락(RV-066) 및 CLI Inconclusive exit0(RV-067) assertion Red → Green. 운영 source session과 전용 check session의 과도한 동일성 검사(RV-068)도 별도 session 보존 반례 Red→Green으로 조치했다. Red witness5개를 같은 근거 폴더에 보존했다.
- 신규10개: core host3·산술1·느린 probe1·실제 CLI5. 무부하 preview·실제 statvfs/파일·원 Report/profile 보존/foreign 거절·만료 유지·고정 슬롯/새 ID·run 단일 사용, read/manage 권한·응답 부족 pre-IO/ID 유지·remote timeout pacing 취소 후 actual settlement·기존 namespace 보존·결과별 exit를 검증했다. 최소 server message5120B와 source profile 포함 JSON의 실제 TCP/CLI 종단 확인.
- 최종 검증: Rust1.96 workspace/all-features357개(문서 시험 포함), core/no-default-features288개, MSRV1.85 workspace/all-features357개 Pass. fmt·workspace all-targets/all-features clippy -D warnings·rustdoc -D warnings·protobuf/prost/protoc Pass. Miri nightly-2026-10-26 strict provenance 관리 수명/공간 산술2종×8seeds=16 Pass. 실제 OS IO/PC 기능 시험을 Miri 성능 수락으로 바꾸지 않는다. 전체16 feature matrix는 이번 회차에 반복하지 않았으며 core/전체 feature/실제 remote CLI 경로를 회귀했다.
- Linux ordinary-path safe rustix1.1.4(std/fs)·linux-raw-sys0.12.1 추가, 기존 package 버전 교체/own unsafe/RT 경로 변경0. audit 실행 DB2295466c(2026-10-30), lock dependency190개·취약점0·unsound0·기존 paste 유지보수 경고1(GAP-005)이다. 실제 capacity/profile 생성·native CI를 실행하지 않았다.
- 게시: 소스f4ff74d origin/main 게시·원격 HEAD 일치(비공개 원시 근거: `imported_context/task_017_s3_2026-11-01/source-push.json`), 검증/수락 문서는 별도 [skip ci] 커밋.
- 수락: 기존 위임으로 S3 로컬 운영 연결 단위만 수락. 원래 session/revision/epoch/window/conditions·profile 유효구간과 실제 파일 결과를 분리한다. source null/만료를 합성 capacity로 채우지 않고 네트워크/점검 capacity Unavailable을 유지한다. 응답 완료 전까지 Command/permit·실제 IO 소유권 유지, 결과 Vec capacity=len·pre-IO response 상한 확인.
- 미구현/미검증: 생산 capture/routing/실제 수신자 ACK·dot-probe/실앱, PC/RT 처리량/비용≤5%·추정 오차≤20%, UPS/장기/native(T3)/다른 OS. 자동 host worker/결과 저장소/daemon·restart exactly-once는 제공하지 않는다. Task/MS In Progress·TC-010 Partial·Gate4/5 Not Ready·FR-015/TASK-018 미착수 유지.

## 검증 수락 환경·시점 갱신 — 2026-10-31

Human 승인 [ADR-011](../03_design_artifacts/adrs/ADR-011_local_pc_simulated_ups_verification.md): 현재 PC 실측을 실제 장치 테스트 대체 근거로 수락하고, 실물 UPS 없이 시뮬레이션 결과로 판정한다. GitHub native는 공개 완료 후 진행한다. 환경 관측(비공개 원시 근거: `imported_context/verification_policy_2026-10-31/environment.json`)은 PC 사양/실행 커널 확인이며 성능/UPS 시험 Pass가 아니다.

실행7.0.0-42-generic(CONFIG_PREEMPT_RT 미설정), 설치7.0.0-38-realtime(CONFIG_PREEMPT_RT=y)을 구분한다. 일반/RT 시험은 실제 부팅 커널별로 기록하고 RT 행은 부팅 확인 뒤 실행한다. UPS 모의 시간축·전체 약3초/지연/순위/오류·실제 sync/중단/복구를 '시뮬레이션 수락'으로 판정한다. 이전 실물 장비/UPS 필수 조건은 ADR-011 범위에서 갱신하며 기존 EV의 과거 실행/미실행 이력은 보존한다.

TASK-022 환경/프로필 준비를 시작했다. 아직 수행하지 않은 실제 시계/성능/24h·UPS 시뮬레이션과 native를 Pass로 바꾸지 않으며 Task 완료/Gate4·5는 개별 실행 근거로 판단한다. 이번 변경은 문서/환경 조사이고 제품 소스·시험은 변경/재실행하지 않았다.

## Gate 판정 메모

2026-11-21 현재: [quality_gate의 Gate 4·5 판정](quality_gate.md#dot-logger-gate-45-판정--2026-11-21)을 따른다. 아래는 2026-10-31 당시 기록이다.

Gate 4/5: Not Ready — 구현/실제 환경 검증 전. Gate 3는 quality_gate.md의 설계 판정을 따른다.

<a id="ev-034"></a>
## EV-034 — TASK-017 S3 생산 모듈·실앱 export snapshot 연결

- **판정:** 로컬 단일 snapshot 실행 Pass·기존 위임 수락, [REV-032](reviews/REV-032_TASK-017_ROUTED_BRIDGE.md) Closed. [API §15.6](../03_design_artifacts/interface_contract.md#156-task-017-s3-생산-모듈dot-probe-export-snapshot-연결--2026-11-01)·[TASK-017](../04_implementation/tasks/TASK-017.md). S3/Task/MS/TC 전체·Gate4/5 미완료.
- **대상/환경:** 2026-11-01 #007 AI·현재 Linux PC/generic kernel·Rust1.96/MSRV1.85. 소스 hash/실행 명령/결과(비공개 원시 근거: `imported_context/task_017_routed_2026-11-01/results.json`)의 base/source commit과6개 source hash로 변경 단위를 고정한다. core/RT/unsafe·dot-probe 제품 코드 변경 없음.
- **Red→Green:** 지원 모듈 부재·소비 수락 후 ACK 불명 관측 API 부재 compile Red(exit101) → 신규7개 통합 Pass. 실제 raw capture receipt → Router Delivery → 실제 TCP/gRPC 조립 → 1슬롯 큐 try_send → ACK 게시/원 receipt Complete·raw 회수1·외부 예약0. 큐 포화/연결 종료 Unknown, 이미 인계 뒤 연결 종료도 데이터 보존/AcknowledgementUnknown·미완료를 검증했다. 수신자 없음/취소/시간 부족 무수집·형태/64KiB 입력 한계·원문 불변·multi-chunk 포함.
- **실앱 source:** dot-probe `269d34838fe98a6cba47facaf2ccc7a45e3343b8`의 `robot-serve`를 빌드/실행, 격리 data 경로/loopback ephemeral lower axis·기존 `PROBE_TICK_REPORT` 사용, SIGTERM 종료0. export1618B·SafetyThread120/ControlThread60/battery_main24 ticks. 실제 원문(비공개 원시 근거: `imported_context/task_017_routed_2026-11-01/app_ticks.json`)을 읽어 원문 동일/accepted1/ack1/완료/raw 회수1/외부0을 확인했다. tick 수·overruns0은 그 snapshot의 내용이며 logger 비용/장비 수락 값이 아니다.
- **검증:** workspace/all-features364개, MSRV workspace364개, fmt/clippy(-D warnings)/rustdoc(-D warnings)/protocol·client core 의존 격리 Pass. 실제 preview(없는 path/무접근)0·실제 export run0, 미존재 source/사용법 오류4. 검사11개 exit0 또는 기대 exit4. 결과/로그는 위 JSON과 인접 파일에 보존한다.
- **수락 한계:** 별도 실행 export snapshot/loopback ACK 예제다. CheckHost/RunCheck는 EV-033 file backend를 유지하며 routed 운영 backend 등록·상시 in-process capture/화면·off/on 비교·TASK-020/026 전체 적용은 후속(T1 미도래). logger budget16MiB·슬롯1·2초 admission/3초 settlement 선언은 전체 RSS/OS IO hard deadline이 아니다. freshness/boot identity·capacity/network/RSS Unavailable, LAN·PC/RT 비용/오차·UPS/장기·native(T3)/다른 OS·새 Miri 실행을 Pass로 바꾸지 않는다.

<a id="ev-035"></a>
## EV-035 — TASK-017 고정 routed RunCheck·원 source/CLI 연결

- **판정:** 로컬 기능 구현/시험 Pass·기존 위임 수락, [REV-033](reviews/REV-033_TASK-017_ROUTED_HOST.md) Closed. [TASK-017](../04_implementation/tasks/TASK-017.md)·[API §15.7](../03_design_artifacts/interface_contract.md#157-task-017-고정-routed-runcheck--2026-11-01). 로컬 기능 잔여 처리 완료이며 통합/환경 수락이 남아 Task In Progress·TC-010 Partial·Gate4/5 Not Ready 유지.
- **대상/환경:** 2026-11-01 #008 AI·Linux7.0.0-42-generic·Rust1.96/MSRV1.85. 명령/원문/소스 hash·commit(비공개 원시 근거: `imported_context/task_017_host_2026-11-01/results.json`)에서 최종 검사(`checks`)와 자가 점검 전/중 보조 검사(`pre_review_checks`)를 구분한다. 소스 `bb1df93`의109개 hash/commit blob 일치 확인. RT/원자성/unsafe·wire·dot-probe 제품 코드 변경 없음. 기존 고정 serde_json을 client remote 선택 의존으로 사용한다.
- **Red→Green:** routed API 부재 compile Red; RV-069 호스트 시계가2초 넘었는데 accepted1인 실패 → capture/handoff 직전 원 clock admission 검사로 accepted0/Inconclusive·TimeBudget. RV-070 최초 errno13 소실 → 원 OS 오류/Observation·Fail·from/to None·수집0. raw/구독/소비 큐의 bounded 소유권·원 receipt·실제 종료를 확인했다.
- **최종 검사:** Rust1.96 및 MSRV1.85 workspace/all-features **각374개**(문서 시험 포함), fmt/clippy(all-targets/all-features 및 core-only `-D warnings`)/rustdoc/protocol Pass. 신규 client7개·CLI3개, 기존 bridge7개·file/CLI/RT allocator 회귀 포함. 선택 의존 격리·무경로 preview0·없는 입력 run4·실앱 host/기존 bridge run0도 최종 코드에서 확인했다. 자가 점검 전/중 두 Rust16 feature 조합은 보조 이력이며 최종 코드의374개 회귀와 구분한다. 새 Miri/native 실행은 없음.
- **원 source·권한·정리:** 고정 File/Routed 슬롯·단일 사용 ID, 원 Report/profile·foreign 조건/target/network/worker/boundary·메모리 요구량 검증. Read plan/Manage run, reply headroom 부족 시 무실행/ID 보존, remote waiter timeout 후 무수집/Aborted·native evidence·재사용 Gone. 기존 file scope/실제 free probe·전용 경로·운영 파일 불변도 회귀했다.
- **실제 앱:** dot-probe269d348의 robot-serve를 빌드·격리 data/loopback ephemeral peer로2초 실행, SIGTERM/wait exit0. 새 원문1627B(비공개 원시 근거: `imported_context/task_017_host_2026-11-01/app_ticks.json`)→`dot_probe_check`의 CheckHost/실제 raw/routing/TCP 큐/ACK에서 accepted1/ack1/Complete·raw회수1/external0/physical write0. 기존 명시 bridge도 같은 입력으로 Pass. 앱 저장소는 clean 유지, 첫 적용 완료가 아니며 T1 미도래.
- **한계/미수락:** host-selected≤64KiB 단일 snapshot/loopback scope·2초 admission·logger16MiB+보수 host headroom=backend24MiB·예제 허용32MiB이며 RSS/OS IO hard limit·capacity/LAN 측정이 아니다. source freshness/boot identity·capacity/network/RSS Unavailable 유지. 지속 앱/기존 화면/off-on은 TASK-020/026의 선행 작업, PC/RT 비용/오차·UPS/장기는 TASK-021~024 통합 harness/RT 부팅, native/다른 OS는 공개 완료(T3) 조건이 남아 있다. Task 완료 기준을 삭제하거나 Pass로 대체하지 않는다.

<a id="ev-036"></a>
## EV-036 — REV-034 P3 등록 상수·메모리 rustdoc 조치

- **판정:** [REV-034](reviews/REV-034_TASK-017_INDEPENDENT_REVIEW.md) RV-071/072 수용·Closed, 기존 위임 로컬 수락. 소스 `6cc91bb`.
- **변경:** SnapshotCheck::TARGET_ID/REQUIRED_MEMORY_BYTES 공개, trait/bridge/예제 공유. 16MiB logger+8MiB input/JSON/receiver/runtime=24MiB와 RSS/OS hard cap 아님을 rustdoc에 명시. 문서/상수 변경이며 신규 동작 재현 시험은 추가하지 않았다.
- **검증:** 명령/로그/소스3개 commit blob 대조(비공개 원시 근거: `imported_context/rev_034_fixes_2026-11-01/results.json`). Rust1.96 workspace/all-features374개, MSRV1.85 routed_host7개, fmt/clippy(all-targets/all-features -D warnings)/rustdoc·없는 경로 무부하 plan Pass. 독립 컴파일 bridge 경로는 최종 lint/회귀에서 확인했다.
- **한계:** TASK-017 로컬 기능/운영 계약은 동일. 지속 실앱/화면·실측·UPS/장기/native(T3)·TC/MS/Gate4/5 후속 유지.

<a id="ev-037"></a>
## EV-037 — TASK-019 S1 유한 InfluxDB v2 write·충돌/불명

- **판정:** S1 로컬 구현/검증 Pass·위임 수락, [REV-035](reviews/REV-035_TASK-019_INFLUX_WRITE.md) RV-073/074 Closed. TASK-019 In Progress·MS-006 In Progress·TC-008 Partial. [API §14.6](../03_design_artifacts/interface_contract.md#146-task-019-s1-influxdb-v2-유한-write--2026-11-01).
- **대상/환경:** 2026-11-01 #010 AI·현재 Linux generic PC·Rust1.96/MSRV1.85. 소스 `03c6c35`·소스107개 hash/commit blob 대조·명령/로그(비공개 원시 근거: `imported_context/task_019_2026-11-01/results.json`). bytes1.12.1은 기존 lockfile의 선택 직접 의존이며 버전 변경 없음. RT/unsafe·기존 file/routing/completion 구현 변경 없음.
- **Red→Green:** 기능 부재 compile Red(exit101), RV-073 같은 value field의 이종 수치 충돌 위험을 타입별 key 기대 시험으로 실패→integer/float/boolean/event 분리 후 통과. RV-074는 실제 body owner/Arc 예약·Weak 단일 slot으로 수명 검토를 보강했다.
- **검증:** 신규 TCP/입력/상한10개+body 수명1개. Rust1.96/MSRV1.85 workspace/all-features 각385개, 개발 Rust16 feature 조합·독립 core consumer·RT allocator·MSRV influx-only·fmt/clippy(-D warnings)/core·client API rustdoc(-D warnings) Pass. 전체 회귀 뒤 테스트만 실제 진행 timeout+취소/시각 재사용 검증으로 확장했으며 두 Rust 해당10개·fmt/clippy를 최종 재실행했다. 생산 source는 동일하며 results.json이 검사 범위를 구분한다.
- **계약 확인:** 새 독점 namespace/고정 session·device/channel/schema·원 real ns/receipt, equal/older 시각을 producer/batch 간 거절. preflight 실패는 상태/IO 변경 없음, 시도한 Unknown은 high-water 유지. 동일 encoded retry·partial422/연결 종료/timeout/진행 취소 Unknown·처음401 Rejected·204 API ACK·Retry-After overflow/TTL·입력/공유 budget/encoded body 상한·민감 header/redirect 차단을 확인했다. transport body clone이 local owner Drop 뒤 예약4096B를 유지하고 마지막 Drop 뒤0으로 반환하는 순수 수명 시험 포함.
- **미실행/다음:** 실제 DB 배포 버전 pin·제한 수치 query/실제 write-query·기존 DB/재시작 충돌 탐지·Router Delivery/DatabaseAcknowledged와 파일 장애 격리 계측·실앱/PC/RT/RSS/성능/native는 미완료. out-of-order도 보수 거절하며 timestamp를 변조하지 않는다. HTTP/TLS/runtime/OS 메모리는 별도 headroom, 원격 rollback·DB disk 내구성 보장 아님. Miri/native 새 실행 없음. S2 실제 DB 검증, S3 Delivery/파일 연결을 다음 시작점으로 둔다. TC/MS 전체·Gate4/5 Not Ready 유지.

<a id="ev-038"></a>
## EV-038 — TASK-019 S2 제한 수치 query·OSS2.9.1 실제 DB

- **판정:** S2 로컬 구현/실제 DB 기능 대조 Pass·기존 위임 수락, [REV-036](reviews/REV-036_TASK-019_NUMERIC_QUERY.md) RV-075 Closed. [TASK-019](../04_implementation/tasks/TASK-019.md)·[API§14.7](../03_design_artifacts/interface_contract.md#147-task-019-s2-제한-수치-query실제-db-검증--2026-11-01). S3/통합·Task/MS/TC 전체와 Gate4/5 미완료.
- **형상/환경:** 2026-11-01 #011 AI·현재 Linux generic PC·Rust1.96/MSRV1.85. 소스 `966d832`, 명령/로그·소스111개 hash/commit blob 대조(비공개 원시 근거: `imported_context/task_019_query_2026-11-01/results.json`). 기존 serde_json1.0.154 선택 직접 edge만 추가, version 교체 없음. RT/자체 unsafe·기존 file/routing/completion 구현 불변, query 예약 helper는 기존 ledger를 재사용한다.
- **DB pin/수명:** OSS2.9.1 Linux amd64 `influxdb@sha256:a66a9e8b2c93f58bec088c17ff5876540caa095436df5a66e908bdbdb6a36205`, health v2.9.1 확인. 자기 소유 loopback 임시 port·tmpfs·2CPU/512MiB/128pids container, random setup credential/child env, token 비저장·로그 redaction, 모든 수행 실패/성공의 cleanup0·마지막 task container 잔여0. 개발 Rust 실제 환경(비공개 원시 근거: `imported_context/task_019_query_2026-11-01/final-live-1.96/environment.json`)·MSRV 실제 환경(비공개 원시 근거: `imported_context/task_019_query_2026-11-01/final-live-1.85/environment.json`). 기존 DB/volume/운영 설정 업그레이드나 외부 서비스 배포 아님.
- **Red→Green:** query API 부재 compile Red, 실제 plain Flux 응답은 annotation이 없어 live3개 Corrupt Red. JSON explicit datatype/group/default dialect로 수정 후 두 Rust 실제 DB각3개 Pass. 기본 응답과 최종 schema를 synthetic CSV 원문/읽기용 뷰로 보존했다. 결과 제약을 낮추거나 typed 검증을 생략하지 않았다.
- **최종 검사:** Rust1.96/MSRV1.85 workspace/all-features 각각394 Pass·실제 DB3개 명시 ignore, 별도 harness에서 각3개 Pass. 신규 query TCP/입력/상한/취소9개 포함. 개발 Rust16 feature 조합·독립 core consumer/RT allocator·MSRV influx-only·fmt/clippy(-D warnings)/core-client API rustdoc(-D warnings)/diff Pass. 소스/committed blob111개 동일, Miri/native 새 실행 없음.
- **기능 관측:** 원 numeric int/float/bool·receipt/session·Unix ns, i64 MIN/MAX·u64 MAX/u32 MAX 정확 대조. 채널/time/session scope·empty range·global max_rows+1/응답 bytes·동일 authority 공유 budget·결과/HTTP body 수명을 확인했다. late error/foreign/type/duplicate/out-of-range/NaN·chunked 초과/truncation·진행 취소/요청 timeout/전체 TTL은 부분 성공을 반환하지 않는다. 실제 DB duplicate write가 기존 integer field를 병합하는 동작을 확인했으며 adapter는 같은/과거 timestamp를 사전 거절한다. 실제 type conflict partial은 Unknown/재시도 없음이며 valid bool 행·원 receipt는 조회에서 남아 있었다.
- **한계/다음:** S3 원 Delivery/projection·DatabaseAcknowledged/Unknown 및 원본/진행 IO 수명·DB 실패의 파일 영향 계측은 미구현/미검증. fresh/exclusive namespace 의무와 별도 writer/재시작 collision 조사 미지원 유지. 조회 상한은 application 결과/대기 예산이며 DB engine CPU/RAM/IO hard cap·원격 rollback/DB disk 내구성 아님. 다른 버전/OS·실앱·PC/RT/RSS/성능/native(T3)는 잔여다.

<a id="ev-039"></a>
## EV-039 — TASK-019 S3 원 Delivery·DB 완료·로컬 파일 격리

- **판정:** S3 로컬 기능/파일 영향 관측 Pass·위임 수락, [REV-037](reviews/REV-037_TASK-019_ROUTED_COMPLETION.md) RV-076~078 Closed. S1/S2/S3 로컬 기능 완료, TASK-019 In Progress·TC-008 Partial·MS-006/Gate4/5 미완료. [API§14.8](../03_design_artifacts/interface_contract.md#148-task-019-s3-원-deliverydb-완료파일-격리--2026-11-01).
- **형상/환경:** 2026-11-01 #012 AI·현재 Linux generic PC·Rust1.96/MSRV1.85. 소스 `86b1f67`·최종12개 명령/원문·소스114개 hash/commit blob 대조(비공개 원시 근거: `imported_context/task_019_routed_2026-11-01/results.json`). 신규 의존성/RT/자체 unsafe·core routing/completion 제어 로직·제품 remote transport 변경 없음. completion과 client proxy는 시험 코드만 보강했다.
- **원본/완료:** 명시 schema ID/version·I64Le/F64Le/BoolByte/Utf8Event·원 target/session/초기 revision, metadata.real_ns/receipt/bytes 불변. host 일반 worker의 동기 한 건 처리·private runtime 실제 IO 정리 뒤 DeliveryAttempt 반환. 원 guard·native 결과/정해진 Update·게시/소유권 수명을 유지하고 Busy는 publish만 재시도한다. nested runtime/foreign target 미시도 guard만 복구, terminal guard 복구 금지. ACK→DatabaseAcknowledged, rejection/Unknown/초기 cancel/schema failure·미게시 Drop을 분리했다.
- **Red→Green:** API 부재 compile Red; terminal recovery 계약 Red→Err(Self) 유지(RV-076), 초기 cancel+bad scalar가 AdapterFailure인 Red→decode/runtime/HTTP 전 NotSent/Dropped(Cancelled)(RV-077). 최초 MSRV 회귀에서 기존 proxy 자식 미합류/예약40976384B 잔여를 관측(RV-078), 양 방향 join 뒤 기존0 검사 유지·두 Rust각5회/최종 전체 Pass. 실패 원문은 results.json의 pre_fix_evidence로 보존한다.
- **파일 영향 관측:** paired 조건/수치(비공개 원시 근거: `imported_context/task_019_routed_2026-11-01/file-isolation.json`)·원문 뷰(비공개 원시 근거: `imported_context/task_019_routed_2026-11-01/routed.log`). DB route off와 stall/saturation에서 같은 원본6건을 실제 MCAP에 기록, 각각6건/3508B·원 payload/receipt/schema/mono·real ns/순서·Written 완료 대조. DB stalled1/raw8B·추가5건 Capacity drop을 명시하면서 file 마감/독립 read가 DB 취소/응답보다 먼저 완료됨을 확인했다. DB cancel 뒤 local socket EOF/runtime 종료→Unknown 게시→Attempt Drop/raw 회수1. file phase ns는238318/off·203995/stalled의 단일 쌍 기능 관측으로 지연/처리량 우월·비용≤5%/RT 수락이 아니다.
- **최종 검사:** 신규 routed6+private completion Busy1 포함 Rust1.96/MSRV1.85 workspace각401 Pass/실제 DB4개 명시 ignore. 16 feature/독립 core consumer·RT allocator·MSRV influx-only·fmt/clippy/core-client API rustdoc(-D warnings)·diff Pass. 실제 OSS2.9.1 digest pin harness각4개 Pass/cleanup0: 원 capture→DB ACK/원 completion→query identity/ns와 실제 DB type failure(400/422·시도1)→Unknown/원본 회수 포함. 개발 Rust 환경(비공개 원시 근거: `imported_context/task_019_routed_2026-11-01/final-live-1.96/environment.json`)·MSRV 환경(비공개 원시 근거: `imported_context/task_019_routed_2026-11-01/final-live-1.85/environment.json`). 새 Miri/native 실행 없음.
- **수락 한계/다음:** shared raw pool이 모두 고갈되면 수집도 거절될 수 있어 완전한 간섭 격리를 주장하지 않는다. OS/DNS/local blocking cleanup은 TTL 뒤 실제 종료까지 기다릴 수 있으며 remote rollback/DB disk 내구성/전체 RSS cap 아님. dot-probe 지속 앱/화면/설정·PC/RT/RSS/정량 성능·UPS/장기·다른 OS/native(T3)는 잔여. 다음 개발 후보 TASK-020, 선택 TASK-018은 FR-015 별도 승인 대기로 미착수다.

<a id="ev-040"></a>
## EV-040 — TASK-020 S1 일반 경로 tracing/log 입력

- **판정:** S1 로컬 기능 Pass·위임 수락. [REV-038](reviews/REV-038_TASK-019_INDEPENDENT_REVIEW.md) P3 두 건 rustdoc 보강 Closed(`73edb7a`), [REV-039](reviews/REV-039_TASK-020_TRACING_INPUT.md)/RV-081 Closed. TASK-020/MS-006 In Progress·TC-007 전체 Partial·Gate4/5 Not Ready.
- **대상/환경:** 2026-11-01 #014 AI·현재 Linux generic PC·Rust1.96/MSRV1.85. 소스 `1b6efe0`·명령/소스/로그 hash·commit 대조(비공개 원시 근거: `imported_context/task_020_s1_2026-11-01/results.json`). 기존 ADR-009 tracing/log 선택 feature 안의 구현, dependency 버전/lock·기존 core/RT/unsafe/원자성 변경 없음.
- **Red→Green:** API 부재 Red(비공개 원시 근거: `imported_context/task_020_s1_2026-11-01/red.log`) exit101 뒤 신규8개 Green. 초기 MSRV E0716(비공개 원시 근거: `imported_context/task_020_s1_2026-11-01/msrv-initial-failure.log`)은 예제/시험의 format_args를 같은 호출에서 소비하도록 수정했다.
- **검증:** 두 Rust workspace각392개+doctest17개 Pass, 실제 DB4개는 기존대로 ignore. 각각16 feature 조합·독립 core/default client 의존 graph·RT allocator15개/remote15개, fmt/clippy(-D warnings)/rustdoc(-D warnings)·새 예제 두 Rust 실행 Pass. 검사 결과(비공개 원시 근거: `imported_context/task_020_s1_2026-11-01/checks.json`).
- **동작:** 실제 scoped Subscriber의 5수준·own fields/숫자·bool text·target/JSON escape/Unicode/C0, 정확 길이/모든 짧은 prefix 거절, Debug/Display 오류 및 swallowed overflow를 확인했다. 원 schema/time/importance/receipt·Capacity/Closing·Skipped/slot/schema 경계를 native 수집으로 대조했다. 새 훅은 caller scratch만 빌리고 전역 설치·queue/worker/IO/retry를 만들지 않는다. 입력 수락을 출력 완료로 해석하지 않는다. [API §14.9](../03_design_artifacts/interface_contract.md#149-task-020-s1-일반-경로-tracinglog-입력--2026-11-01).
- **미실행/다음:** S2 로그/수치/합성 raw의 파일·DB·구독/조절 비교, S3 구독 종료/재연결 불연속 예제, TASK-026 실제 지속 앱/화면, PC/RT/비용/성능/UPS/장기/native(T3) 미완료. 새 Miri·실제 DB·다른 OS 검증은 실행하지 않았다. 사용자 formatter의 CPU/시간/할당·재귀는 host 일반 경로 책임이며 이 byte 상한을 RT 안전으로 선언하지 않는다.

<a id="ev-041"></a>
## EV-041 — TASK-020 S2 합성 입력 실제 출력·설정 비교 예제

- **판정:** S2 로컬 기능 Pass·위임 수락, [REV-040](reviews/REV-040_TASK-020_PIPELINE.md)/RV-082 Closed. TASK-020/MS-006 In Progress·TC-007 전체 Partial·Gate4/5 Not Ready. [API§14.10](../03_design_artifacts/interface_contract.md#1410-task-020-s2-유한-통합설정-비교-예제--2026-11-01).
- **대상/환경:** 2026-11-01 #015 AI·현재 Linux generic PC·Rust1.96/MSRV1.85. 소스 `4584629`·소스/commit blob·명령/로그 hash/기능 JSON(비공개 원시 근거: `imported_context/task_020_s2_2026-11-01/results.json`). 제품 core/client src·unsafe/wire 변경 없음. 새 client feature는 기존 선택 경로만 enable, log/mcap dev edges만 추가·lock 버전/checksum 동일.
- **Red→Green:** shared module 부재 compile Red(exit101), JSON source session/epoch/조건 누락 RV-082 Red(Null) 뒤 원 Snapshot 식별자를 출력해 Green. 일반4개·실제 DB1개가 같은 example support를 검증한다.
- **검증:** 두 Rust workspace각396개+doctest17개 Pass·실제 DB5개 일반회귀 ignore. 각각 고정 OSS2.9.1 harness의 core4+pipeline1 및 실제 CLI Pass/cleanup0. Rust1.96(비공개 원시 근거: `imported_context/task_020_s2_2026-11-01/final-live-1.96/environment.json`)·MSRV(비공개 원시 근거: `imported_context/task_020_s2_2026-11-01/final-live-1.85/environment.json`). client default/remote/MSRV default·독립 core/default graph·fmt/clippy/rustdoc(-D warnings), CLI plan0/실제 정상0/DB미달3/env부재4 확인. 새 core 변경이 없어 기존 EV-040의 core16 조합 근거는 유지하고 재실행하지 않았다.
- **관측:** before 생성30/수락30/skip0·파일/수신30·DB20, after 동일 생성30/수락15/skip15·파일/수신15·DB할당0. revision별 닫힌 MCAP 독립 읽기45·실제 소비 큐45·DB 원 numeric receipt/real ns/value10·raw회수20·actual close 후 external0. DB transport 실패에서도 파일/수신45 유지, 마지막 소비 큐 Full은 미ACK/Unknown1·파일45 유지다. 단순 Ok(report)를 Pass로 해석하지 않고 전체 경계/query/정리를 is_complete로 확인한다.
- **한계/다음:** 합성 session 시계 창0~10s/11~21s의 기능 증거다. 실제 HTTP/ACK/신규 입력 기한만 Instant를 쓴다. DB route off로 fanout/workload가 달라 Comparison은 IncomparableConditions이고 CPU/RSS/capacity/RT를 추정하지 않는다. 순차 호스트라 DB 지연과 독립된 지속 파일 처리율 수락이 아니다. S3 화면 불연속·TASK-026 지속 앱/화면·PC/RT/UPS/장기/native(T3) 미완료, 새 Miri 미실행.

<a id="ev-042"></a>
## EV-042 — TASK-020 S3 화면 구독 불연속·유한 수신 이력

- 대상: `a48b80d`·검증파일134개/commit blob SHA-256 일치. 명령·형상·원본/뷰 로그 hash(비공개 원시 근거: `imported_context/task_020_s3_2026-11-02/results.json`), checks(비공개 원시 근거: `imported_context/task_020_s3_2026-11-02/checks.json`), [리뷰 REV-041](reviews/REV-041_TASK-020_TAIL_SCREEN.md). 2026-11-02 / AI / Ubuntu x86_64·Rust1.96.0/MSRV1.85.0. 제품 core/client src·wire·의존/lock 불변.
- TDD: module 부재 Red(비공개 원시 근거: `imported_context/task_020_s3_2026-11-02/red.log`)·renderer 부재 Red(비공개 원시 근거: `imported_context/task_020_s3_2026-11-02/red-render.log`)→신규8개 Green. RV-083은 큰 schema ID JSON panic Red(비공개 원시 근거: `imported_context/task_020_s3_2026-11-02/red-identity.log`)→hex ID·큰 정수/시각 문자열·source clock 구조 보존 Green으로 조치/Closed.
- 실제 loopback: local wait 뒤 동일 구독 record2건, lease TimedOut 보류 뒤 next None·종료, 명시 새 TCP/구독 record1건, overflow transfer2 Gap, 취소 종료. ACK3·구독2·종료표시2·Gap1·실제 runtime/server/receiver owner 정리 뒤 external0. history full/연결 종료의 실제 미ACK→Unknown·예약0도 확인했다. ACK unknown 행 보존은 화면 모델 시험이며 이번에 새 transport ACK fault 주입은 하지 않았다.
- 화면: 종료/새 구독은 새 segment·이전 선 연결 금지·누락 건수 Unknown, 구독 내 Gap만 inclusive transfer 범위와 새 span. local/server TimedOut의 같은 코드만으로 출처를 단정하지 않는다. 화면≤64행(실행32)·payload64B/행·종료 전용1행·수신1슬롯, 시나리오 대기10초·서버 정리 관측2초·개별SDK250ms·lease1500ms. 선언8MiB/external4MiB와 별도 JSON/runtime/OS/RSS를 구분한다.
- 회귀: Rust1.96(비공개 원시 근거: `imported_context/task_020_s3_2026-11-02/workspace.log`)·MSRV1.85(비공개 원시 근거: `imported_context/task_020_s3_2026-11-02/msrv.log`) workspace각421 Pass(실제DB5개 일반회귀 ignore), client default/remote·fmt/clippy(-D warnings)/rustdoc(-D warnings)·default normal/build graph Pass. CLI plan0/run0/invalid4/stdout-full4. 렌더링은 ACK 뒤이므로 출력 실패가 기존 ACK를 취소하지 않는다. 소스 불변의 기존 DB/S2 기능 근거 EV-041을 유지하며 실제DB·새 Miri는 반복하지 않았다.
- 유효 범위: S3 합성 source/실제 loopback의 유한 화면 예제. 실제 지속 dot-probe/화면·장기 무손실 tail/재구독 복원·LAN/RSS/PC/RT/UPS/정량 성능/native(T3)는 미실행. S1~S3 로컬 수락·REV-041 Closed, TASK-020 In Progress·TC-007 Partial·MS-006/전체 Gate4/5 Not Ready 유지. 다음 구현 TASK-021, TASK-018 별도 FR-015 승인 대기.

<a id="ev-043"></a>
## EV-043 — TASK-021 긴급 계획·현재 PC UPS 시뮬레이션 수락

- **판정:** S1~S3 로컬 구현·UPS 시뮬레이션 합격(ADR-011의 승인된 대체 판정), [REV-042](reviews/REV-042_TASK-021_UPS_SIMULATION.md)/RV-084/085 Closed. 실물 UPS는 완료 필수 입력이 아니다. native T3/실앱·장기/RT 전체 검증은 별도 이월, Task/MS·Gate4/5 전체 완료를 뜻하지 않는다.
- **대상/환경:** source `3a82ce3`·검증파일139개 commit blob SHA-256 일치, 2026-11-02 AI·현재 Ubuntu generic7.0.0-42·`/data/build` ext4. 실행 환경(비공개 원시 근거: `imported_context/task_021_2026-11-02/environment.json`), 명령/형상/원본·뷰 로그 hash/결과(비공개 원시 근거: `imported_context/task_021_2026-11-02/results.json`), [API§16.1](../03_design_artifacts/interface_contract.md#161-task-021-로컬-긴급-제어ups-시뮬레이션--2026-11-02). core/선택 feature 분리·Cargo.lock/의존 버전/unsafe/wire는 유지한다.
- **TDD/리뷰:** module/API 부재 Red→구현, lifecycle queued sync/수신 전 poll Red→Green, 실제 파일 경로 부재 Red→Green. RV-084는 Barrier로 report 중3초→500ms 단축을 재현(Red(비공개 원시 근거: `imported_context/task_021_2026-11-02/red-report-race.log`)) 후 최종 cutoff 재관측으로 수정. RV-085는 `/tmp` tmpfs를 실제 SSD 수락에서 제외하고 명시 trusted-parent의 ext4로 재검증했다. 예제 부모 인자 변경 후 두 workspace·최종 프로필을 다시 실행했다.
- **제어/수명:** 기본 off의 전용 heap 예약/전이0, startup rank/ID/byte/control 예산, 알람 후 최종 snapshot quota0·사전 수락 raw/input frozen 범위, 원 발생→수신/안전여유·중복/가장 이른 deadline·180초 지원, optional 신규 작업 취소·일반 queued sync Expired·동일 정상 종료 coordinator·진행 IO/원본 guard 실제 수명·미관측/초과/실패/Expired 보존을 검증했다.
- **회귀:** 두 Rust1.96/MSRV1.85 workspace각434 Pass(DB5개 일반회귀 ignore), 각각 core16 features·독립 core/default/remote consumer·RT allocator·fmt/clippy(-D warnings)/rustdoc(-D warnings) Pass. TC-011 통합11·control 경합1·할당1 신규, notify/RT 거절 할당·해제0/0. Miri strict provenance seeds0..7: non-IO TC-01110×8 + control4×8=112 Pass. interleaved stdout의 passed/failed 수치로 합산했다. CLI plan0/run0/invalid4.
- **실제 ext4 프로필:** Rust1.96(비공개 원시 근거: `imported_context/task_021_2026-11-02/profile.log`)·MSRV1.85(비공개 원시 근거: `imported_context/task_021_2026-11-02/profile-msrv.log`). 각각8/64MiB×전달0/50/250/1000ms, 원점→차단3초·여유200ms·rank1/2=48/16MiB(64MiB 행). 두 도구체인16조건 모두 보호 완료·각8원 receipt/metadata/source clock/bytes의 복구 일치·sync10→20·actual close 후 output 예약0. 원점→보호/정리 관측 최대1.803017545초<2.8초. 단일 순차 보호 부하 실측이며 P3 동시 부하/보편적인 시간 보장이 아니다.
- **중단/실패/복구:** 각 프로필 실행의 child는 실제 sync 후 writer destructor 없이 exit17·잘린 꼬리를 남긴다. parent 사전 영속 oracle→새 read-only source/독립 create_new 복구에서8건과 제외 꼬리를 확인하고 source bytes 불변/과거 completion 미복원을 검증했다. 작은 파일 회귀의 ENOSPC/sync 실패·더 이른/늦은 기한은 partial, 실제 sync/raw guard는 기한 후 실제 종료까지 유지한다. 소유 child의 kill/wait와 고정 소유 파일 정리도 명시한다.
- **미실행:** 물리 전원 소실 내구성은 관측하지 않았으며 필수 입력도 아니다. 실제 UPS/OS 드라이버 연결·지속 dot-probe(TASK-026)·P0~P6/RT/24h/통합·다른 OS/native(T3)는 별도 후속이다. 다음 구현 TASK-026, TASK-018은 FR-015 별도 범위 승인 대기다.

<a id="ev-044"></a>
## EV-044 — TASK-016 운영 backend(status·apply·compare) 로컬 수락

- **판정:** 로컬 기능 범위 Pass, [REV-044](reviews/REV-044_TASK-016_OPERATIONS_BACKEND.md) Closed(P3 3건 문서 처리). 실제 dot-probe 화면 연동·PC/RT 비용/오차·native(T3)는 별도다. Task/MS·Gate4/5 완료를 뜻하지 않는다.
- **대상/환경:** source `7f9fbd5`(base `ebe9909`)·변경 18개 파일 commit blob SHA-256 기록, 2026-11-03 AI·현재 Ubuntu generic 7.0.0-42. 명령/결과/hash(비공개 원시 근거: `imported_context/ops_backend_2026-11-03/results.json`), [API§15.8](../03_design_artifacts/interface_contract.md#158-운영-backendstatusapplycompare--2026-11-03). Cargo.lock 불변(serde_json 1.0.154를 `remote` feature 선택 의존에 추가), unsafe 추가 없음.
- **TDD:** transport 왕복 시험은 새 오류 variant/Status report 부재 컴파일 Red→구현. CLI 종단 시험은 status metrics가 버려지는 Red(`metrics.schema` Null)→구현. core operations 시험은 모듈 작성 후 실행했으며 첫 실행에서 용량 초과·window 기준 표본 기대값을 바로잡았다(동작이 아닌 시험 입력 수정).
- **검증:** Rust1.96/MSRV1.85 workspace 각 440 Pass(5 ignore, 기존 DB 회귀), 두 toolchain feature matrix(core 16조합·독립 consumer·RT allocator) Pass, fmt/clippy(-D warnings)/rustdoc(-D warnings) Pass, Miri strict provenance seeds0..7 `tc_009_operations` 4×8 Pass. 신규: transport 1·wire 단위 보강·core operations 4·CLI 종단 1.
- **종단 범위:** 실제 loopback gRPC·Manage token·`OperationsHost`·실제 `ConfigUpdates`/`Telemetry`·CLI 바이너리. status metrics(Observed window·snapshot 목록)·Conflict exit3·적용 revision2·idle producer Busy exit3·memory RestartRequired exit2·invalid exit2·compare Decrease/Unavailable cpu·없는 ID Gone exit3·적용 후 posted revision2를 확인했다. 세 거절에는 `posted_host_io`가 없다.
- **사전 존재 불안정:** `transport::next_timeout_during_partial_tcp_frame_retains_decoder_and_record`가 변경 전 HEAD에서도 5/40 실패(서버 종료 직후 예약 40,976,384B 잔존). 최종 실행에서는 통과했다. GAP-008로 추적한다.
- **미실행:** 실제 dot-probe 화면/지속 앱(TASK-026), 자동 1초 sampling worker(host 책임), CPU/메모리/지연 실측, PC/RT·native(T3).

<a id="ev-045"></a>
## EV-045 — GAP-008 서버 종료 뒤 hub 예약 지연 반환 수정

- **판정:** 로컬 Pass. GAP-008 Closed. 원격 서버 수명 계약을 보강한 것이며, LAN·RSS·native(T3) 수락을 뜻하지 않는다.
- **대상/환경:** 소스 `d001931`(base `b330818`), 변경 1개 파일 `server.rs`. 2026-11-03 AI, 현재 Ubuntu generic 7.0.0-42. 명령/결과/hash(비공개 원시 근거: `imported_context/gap008_2026-11-03/results.json`), [API 원격 GAP-008 수정](../03_design_artifacts/interface_contract.md).
- **원인:** tonic 0.13.1 graceful shutdown은 연결 future만 기다린다. hyper가 HTTP/2 stream마다 따로 실행하는 task는 `RpcService`·`SubscriptionStream`을 통해 hub의 `Arc<Shared>`(전체 adapter 예약 40,976,384B)를 연결 종료 뒤에도 잠시 보유했다. 임시 진단 결과, 전체 파일 실행 60회 중 3회에서 `drop(hub)` 직후 예약이 남아 있었고 모두 1ms 안에 0이 됐다. 누수가 아니라 `serve` 반환과 실제 해제 사이의 순서 문제다. 시험만 대기하도록 고치면 host가 serve 직후 같은 예산으로 hub를 다시 만들 때 Limit을 받는 문제가 남으므로 서버를 수정했다.
- **수정:** 서버가 만드는 service와 구독 stream이 보내지 않는 drain sender clone을 보유한다. `serve`는 Ok 반환 전에 receiver가 None이 될 때까지(마지막 clone Drop까지) 기다린다. host Command·오류 반환·future 취소 동작은 바뀌지 않는다.
- **TDD/재현:** 결정적 Red는 실행 스케줄 경합이라 만들 수 없어, 기존 시험을 통계적 Red로 사용했다. 전체 transport 파일(12개 시험) 기준 순차 실행은 수정 전 5/100 실패 → 수정 후 0/200, 4개 동시 실행은 같은 조건에서 수정 전 19/200(전부 40,976,384B 잔존) → 수정 후 0/200.
- **검증:** fmt·clippy(-D warnings)·rustdoc(-D warnings)·Rust 1.96/MSRV 1.85 workspace 각 440 Pass(5 ignore, 기존 DB 회귀)·두 toolchain feature matrix exit0.
- **미실행:** Miri(네트워크/Tokio 경로 대상 아님), LAN·실앱·native(T3).

<a id="ev-046"></a>
## EV-046 — TASK-023 S1 P0 기준선 harness·결과 판정 로컬 구현

- **판정:** 로컬 구현 Pass. 정식 P0~P5 측정·off/on 3회·RT는 NotRun이며 성능 합격 근거가 아니다.
- **대상/환경:** 소스 `c9ea04a`(base `8e682f1`), 변경 4개 파일(제품 코드 변경 없음). 2026-11-03 AI, 현재 Ubuntu generic 7.0.0-42, governor powersave(관측만). 명령/결과/hash(비공개 원시 근거: `imported_context/task_023_s1_2026-11-03/results.json`), [TASK-023 S1](../04_implementation/tasks/TASK-023.md#단계별-실행--2026-11-03-003).
- **의존:** Linux dev-dependency로 기존 rustix 1.1.4에 `thread`/`time` feature만 추가했다. 새 crate·Cargo.lock 변경·unsafe는 없고, 제품 normal 그래프는 std/fs 그대로다.
- **TDD:** 모듈 부재 컴파일 Red → 판정 규칙·release 회계·histogram·P0 writer(회전·sync·reserve 중단·pacing·oracle)·제어 루프·주기 보정 10개 Green.
- **검증:** fmt·clippy(-D warnings)·rustdoc(-D warnings)·Rust 1.96/MSRV 1.85 workspace 각 450 Pass(5 ignore)·feature matrix 두 toolchain exit0. MSRV matrix 첫 시도는 `/data/build` ENOSPC(링크 단계)로 실패했고 Human 승인 cache 정리 후 재실행 Pass.
- **smoke:** 보정 3회 control 1.95~2.05M(508~524µs)·safety 778~786k(≈199µs). logger off 5초 control/safety miss0. reserve 미만 디스크에서 P0 `Stop::Reserve`·처리량 `Incomplete` 거절. 정리 후 5초 P0 실제 쓰기 5,033,164,800B read-back 일치·정리, 수락 5.35초 대비 durable 20.69초(243MB/s). 대용량 삭제 직후라 측정값으로 쓰지 않는다.
- **미실행:** logger on 경로(S2), 정식 120초×3·P5·계측 비용(S3), RT 행, native(T3).

<a id="ev-047"></a>
## EV-047 — TASK-027 S2 facade·기본 worker 로컬 구현

- **판정:** 로컬 구현 Pass. logger on 성능·RT·native(T3)는 NotRun이며 성능 합격 근거가 아니다.
- **대상/환경:** 소스 `04a7cfa`(capture 분해)·`1e651b4`(logger), base `4475a13`. 2026-11-05 AI, 현재 Ubuntu generic 7.0.0-42(RT 아님), Cargo.lock 변경 없음. 명령/결과/hash(비공개 원시 근거: `imported_context/task_027_s2_2026-11-05/results.json`), [REV-046](reviews/REV-046_TASK-027_S2_FACADE.md), [API §18](../03_design_artifacts/interface_contract.md#18-기본-실행-계층facade-계약안--2026-11-05).
- **TDD:** `dot_logger::logger` 부재 컴파일 Red(E0432) → capture 분해 후 회귀(tc_013 제외) 450 Pass → facade 구현 → TC-013 F1·F4~F8 7개, rt-allocation F2/F3 2개 Green. F1은 30회 반복 모두 통과. F4·F5·F7은 구현 뒤 작성이라 돌연변이(Drop 종료 처리·`io_failed` 표시 끄기)로 F5·F7이 실패함을 확인했다.
- **확인한 계약:** support 코드 없이 builder→start→`'static` thread의 `try_log`→shutdown이 최종 sync·파일 게시까지 Closed·`is_success`, 독립 MCAP 판독으로 원 payload 200건 일치(F1). `try_log` Capacity 거절·raw loan·shutdown 뒤 Closing 할당 (0,0)(F2). Writer Drop 세 순서 모두 할당·해제 (0,0)(F3). 만료 기한 → Incomplete → `pending.wait` → Closed(실패 판정, 기록 보존)(F4). 디렉터리 소실 → `io_failed`·실패 판정(F5). 손실 값 누락 목록·메모리 부족 partition/부족량, 디렉터리 미생성(F6). shutdown 없는 Drop이 기한 안에 sync·게시(F7). 조회 오류 3종(F8).
- **검증:** fmt·`git diff --check`·clippy 1.96(-D warnings)·workspace rustdoc(-D warnings)·Rust 1.96/MSRV 1.85 workspace 각 460 Pass(5 ignore, 기존 DB 회귀)·feature matrix 두 toolchain 16조합 exit0. MSRV 1.85 clippy는 기존 `adapters/tracing.rs:121` needless_lifetimes 1건으로 exit101이며 변경 전 HEAD에서도 같다(GAP-010).
- **미실행:** worker panic 자동 시험(GAP-009), Miri(새 unsafe 없음·필드 이동만), logger on 성능(TASK-023 S2), RT 행, native(T3).

<a id="ev-048"></a>
## EV-048 — TASK-027 S3a health·선택 계측·CPU 고정·worker panic 시험

- **판정:** 로컬 구현 Pass. telemetry 비용·logger on 성능·RT·native(T3)는 NotRun이다.
- **대상/환경:** 소스 `691f937`, base `5f7de8b`. 2026-11-07 AI, 현재 Ubuntu generic 7.0.0-42(RT 아님), Cargo.lock 변경 없음(rustix `thread` feature만 추가). 명령/결과/hash(비공개 원시 근거: `imported_context/task_027_s3a_2026-11-07/results.json`), [REV-047](reviews/REV-047_TASK-027_S3A_HEALTH.md), [API §18.9](../03_design_artifacts/interface_contract.md#189-s3a-구현-반영--2026-11-07).
- **TDD:** F9~F11 작성 → `Health`·`health()`·`telemetry()`·`worker_cpus` 부재 컴파일 Red → 구현 → Green. F11은 같은 프로세스의 병렬 시험 worker thread가 섞여 처음 실패했고, 별도 binary(`tc_013_affinity`)로 분리해 해결했다. 돌연변이 2종(host 사망 뒤 command 수신단 유지, 출력 실패 표시 전부 제거)으로 GAP-009 host 시험과 F9가 실패함을 확인했다.
- **확인한 계약:** `health()` Running·출력별 `since_sync`(첫 sync 전 `None`, 1.5초 유휴에도 갱신)(F9). 출력 디렉터리 소실 → `Failed(IoPoisoned)`, continuous 8 MiB 보존 가득 → `Degraded(RecordsFailed)`·실패 기록 수, shutdown 실패 판정(F9). telemetry 꺼짐 `None`, 켜면 1초 표본 accepted 30 = 실제 30(F10). `worker_cpus` Required → host·IO thread `Cpus_allowed_list`가 지정 CPU, `affinity = Some(true)`. 미허용 CPU는 `InvalidCpu` 거절·namespace 없음(F11). IO worker panic → 수락 `Closing`·`Failed(WorkerFailed)`·보고 `worker_failed`/`io_failed`·실패 판정, shutdown 뒤 writer Drop. host panic → `shutdown`이 1초 안에 `WorkerFailed`(GAP-009).
- **검증:** fmt·`git diff --check`·clippy 1.96/1.85(-D warnings, 둘 다 exit0)·rustdoc(-D warnings)·Rust 1.96/MSRV 1.85 workspace 각 470 Pass(5 ignore, 기존 DB 회귀)·feature 16조합 두 toolchain 32/32·TC-013 두 binary와 logger unit 20회 반복 20/20. rt-allocation F2/F3 포함.
- **미실행:** Linux 외 CPU 고정 경로(대상 미설치, 코드 검토만), 검증 통과 뒤 Required 적용 실패(재현 수단 없음), telemetry 비용·logger on 성능(TASK-023 S2/S3), RT 행, native(T3).

<a id="ev-049"></a>
## EV-049 — TASK-027 S3b tracing 선택 연결

- **판정:** 로컬 구현 Pass. 다중 thread tracing 처리량·RT·native(T3)는 NotRun이다.
- **대상/환경:** 소스 `bbc0b28`, base `797ecc8`. 2026-11-07 AI, 현재 Ubuntu generic 7.0.0-42(RT 아님), Cargo.lock 변경 없음. 명령/결과/hash(비공개 원시 근거: `imported_context/task_027_s3b_2026-11-07/results.json`), [REV-048](reviews/REV-048_TASK-027_S3B_TRACING.md), [API §18.10](../03_design_artifacts/interface_contract.md#1810-s3b-tracing-선택-연결--2026-11-07).
- **TDD:** F12 3개 작성 → `tracing()`·`tracing_dropped` 부재 컴파일 Red → 구현 → 2 Pass 1 Fail. 같은 thread의 중첩 `tracing` 이벤트는 tracing이 자체로 sink에 전달하지 않아, 실제 교착 경로인 `log` 재진입으로 시험을 고친 뒤 3 Pass. 돌연변이 2종(재진입 가드 제거 → 교착 timeout, shutdown 회수 제거 → `writers_outstanding` 1)으로 검출을 확인했다.
- **확인한 계약:** tracing만 선언한 logger에서 INFO 이상 `tracing` 이벤트 2건과 WARN `log` 1건이 원 level·JSON(target·필드·메시지)으로 기록되고 DEBUG/TRACE는 제외. shutdown이 살아 있는 sink의 writer를 회수해 `is_success`·`writers_outstanding` 0, 이후 이벤트는 panic 없이 버림. 128B slot 초과 1건과 formatting 중 `log` 재진입 1건을 교착 없이 버려 `tracing_dropped = 2`, 바깥 이벤트는 기록. 미선언 logger는 `Unknown`·`None`.
- **검증:** fmt·`git diff --check`·clippy 1.96/1.85 exit0·rustdoc·Rust 1.96/MSRV 1.85 workspace 각 473 Pass(5 ignore, 기존 DB 회귀)·feature 16조합 두 toolchain 32/32·F12/facade 20회 반복 20/20.
- **미실행:** 시험 프로세스의 global 설치(`with_default`·직접 `log::Log` 호출로 대체), 다중 thread 처리량, RT 행, native(T3).

<a id="ev-050"></a>
## EV-050 — TASK-027 S3c remote 선택 연결

- **판정:** 로컬 구현 Pass. 구독자 영향 처리량·외부 TLS listener·RT·native(T3)는 NotRun이다.
- **대상/환경:** 소스 `d595122`, base `d1b4b26`. 2026-11-07 AI, 현재 Ubuntu generic 7.0.0-42(RT 아님), Cargo.lock 변경 없음. Human 결정 3건(관측용 사본·상태 조회만·기본값+명시). 명령/결과/hash(비공개 원시 근거: `imported_context/task_027_s3c_2026-11-07/results.json`), [REV-049](reviews/REV-049_TASK-027_S3C_REMOTE.md), [API §18.11](../03_design_artifacts/interface_contract.md#1811-s3c-remote-선택-연결--2026-11-07).
- **TDD:** F13 작성(client crate, 실제 gRPC) → `remote`·`remote_with`·`StartError::Remote` 부재 컴파일 Red → 구현 → shutdown이 멈춘 클라이언트 때문에 15초 뒤 `Unresponsive`(RV-110) → 2초 유예 후 runtime 중단으로 조치 → Green. tap을 끄는 돌연변이에서 구독 수신 TimedOut 실패 확인.
- **확인한 계약:** loopback 기본 listener·`remote_addr`. 구독자가 첫 output이 쓴 5건을 원 channel·payload로 수신·handoff ACK. GetStatus revision 1(telemetry 켜면 `dot_logger.status.v1` report), ReadBlob은 Unsupported. 구독 중(클라이언트 runtime 정지) shutdown이 4초 미만에 Closed·`is_success`, stream 종료·listener 닫힘. 큰 한도는 `Budget{Total}` 거절, 사용 중 포트는 `StartError::Remote`이고 두 경우 모두 디렉터리 없음.
- **검증:** fmt·`git diff --check`·clippy 1.96/1.85 exit0·rustdoc·Rust 1.96/MSRV 1.85 workspace 각 477 Pass(5 ignore, 기존 DB 회귀)·feature 16조합 두 toolchain 32/32·F13/TC-013 binary 10회 반복 10/10.
- **미실행:** 외부 TLS/token listener를 facade로 띄우는 시험(검증 규칙은 기존 `ServerConfig::validate`·TASK-012 시험), 구독자가 파일 쓰기 처리량에 주는 영향, RT 행, native(T3).

<a id="ev-051"></a>
## EV-051 — TASK-027 S3e api-consumer facade 경로·feature matrix

- **판정:** 로컬 Pass. TASK-027 S3(S3a~S3c·S3e) 로컬 마감 근거. 성능·RT·native(T3)는 NotRun이다.
- **대상/환경:** 소스 `46e833a`, base `3de7cd9`. 2026-11-07 AI, 현재 Ubuntu generic 7.0.0-42(RT 아님), Cargo.lock 변경 없음. 명령/결과/hash(비공개 원시 근거: `imported_context/task_027_s3e_2026-11-07/results.json`).
- **확인한 계약:** 독립 소비 crate가 support 없이 builder→start→일반 `std::thread::spawn` 안의 `try_log` 10건→`health()` Running→shutdown Closed·`is_success`·required complete 10을 수행한다. remote feature에서는 `.remote(ServerConfig)` 한 줄로 loopback listener가 뜬다. 기존 TC-001 기본 consumer의 network/runtime/tracing 의존 격리는 유지된다.
- **검증:** `scripts/check-feature-matrix.py` 1.96.0·1.85.0 모두 exit0. 이 스크립트는 remote protocol 검사, 16조합 `cargo test -p dot-logger`, consumer 의존 격리, api-consumer 기본·remote, rt-allocation 기본·remote, scoped_capture 예제를 포함한다. S2 EV-047에서 미실행으로 남았던 스크립트 실행도 이것으로 해소된다. fmt·clippy 두 toolchain exit0.
- **미실행:** api-consumer의 tracing 연결(소비자에 tracing crate를 추가하게 되므로 제외, tc_013_tracing이 대신), RT 행, native(T3).

<a id="ev-052"></a>
## EV-052 — TASK-028 S1 정확 partition 배정·preset·plan

- **판정:** 로컬 구현 Pass. preset 예산의 실측(IO 정지 흡수)·auto preset(S2)·RT·native(T3)는 NotRun이다.
- **대상/환경:** 소스 `c92fb98`(S1a)·`d23de85`(S1b), base `f74997d`. 2026-11-07 AI, 현재 Ubuntu generic 7.0.0-42(RT 아님), Cargo.lock 변경 없음. Human 결정 3건(API §19.1). 명령/결과/hash(비공개 원시 근거: `imported_context/task_028_s1_2026-11-07/results.json`), [REV-050](reviews/REV-050_TASK-028_S1_PRESET.md), [API §19.3](../03_design_artifacts/interface_contract.md#193-s1-구현-반영--2026-11-07).
- **TDD:** F14 Red(고정 1/4 분할 때문에 보고값 4,209,633B로도 control 0으로 거절) → core 예약 공식 추출·정확 배정 → Green. F15 컴파일 Red → `Sizing`·`Preset`·`plan()` → Green. slot 여유 돌연변이(1.25→1.0)에서 F15 4/5 실패 확인.
- **확인한 계약:** 보고된 메모리 요구량이 정확하고 충분(F14, 다중 writer·raw·출력 2개·telemetry 형태 포함). `Preset::control(1000)`이 quota 1250×256B·sync 1초·종료 3초·메모리 = 요구량+10%를 채우고 시작·기록 100건·성공 종료. 사용자 메모리·sync 주기 유지와 `preset_filled` 목록. 부하 대비 메모리 부족은 plan·start 모두 같은 `required`로 거절, 파일 없음. `sensor(30, 8MiB)` raw 38 slot, `black_box(100)` sync 100ms·250 slot, custom 혼합 Sizing과 preset 조정(F15). plan은 결정적이고 파일을 만들지 않는다.
- **검증:** fmt·`git diff --check`·clippy 1.96/1.85 exit0·rustdoc·Rust 1.96/MSRV 1.85 workspace 각 483 Pass(5 ignore, 기존 DB 회귀)·`scripts/check-feature-matrix.py` 두 toolchain exit0.
- **미실행:** S2 auto preset, preset 예산의 실제 IO 정지 흡수 측정(TASK-023 S2/S3), RT 행, native(T3).

<a id="ev-053"></a>
## EV-053 — REV-051 조치(RV-120~127)

- **판정:** 로컬 조치 Pass. REV-051 Closed(2026-11-07 Human 「승인」). RT 커널 행·native(T3)·TASK-023 실측은 NotRun.
- **대상/환경:** 소스 `559f2b9`, base `491e1e2`. 2026-11-07 #003 AI, 현재 Ubuntu generic 7.0.0-42(RT 아님), uid 1000, Cargo.lock 변경 없음. [REV-051](reviews/REV-051_FACADE_PRESET_PERF_INDEPENDENT_REVIEW.md), [API §19.4](../03_design_artifacts/interface_contract.md#194-rev-051-조치-반영--2026-11-07), [ADR-012 구현 보강](../03_design_artifacts/adrs/ADR-012_facade_owned_writer_handles.md).
- **TDD(8건 모두 Red 확인 후 Green):** RV-120 reaper 판정 순수 함수 결정적 Red(push 후 Producer 생존을 반납 완료로 판단) → `is_abandoned` 기준·`Arc<CaptureCore>`를 반환 상태로 이동. RV-121 `batch_wait=0` 유휴 대기 0ns Red → 보류 배치 기준 대기. RV-122 host 내부 시작 실패 뒤 같은 주소 재bind 3/3 `AddrInUse` Red → writer 반납 후 host join. RV-123 `Duration::MAX`·preset `u128`·remote 기본 한도 패닉 3건 Red → 포화/checked·`InvalidBudget`. RV-124 slot 64B→64KiB에도 worker 증가 0 Red → `facade_bytes`. RV-125 단위 Red·F9 `io_failed` Red(settle 수정 뒤에도 sync barrier 경로로 true) → 파일 자체 오류만 IO 장애. RV-126·RV-127 컴파일 Red → prelude/`EncodeError`·`records_for`.
- **확인한 계약:** RT 쪽 `Writer` drop 할당·해제 0(F3, rt-allocation 18건). 실패한 `start()`는 listener를 닫은 뒤 반환(0.00s). 무한 기한으로 시작·종료·Drop 성공. 넘치는 quota·preset은 오류로 거절. F14 정확 요구량 유지. 보존 한도는 `io_failed=false`·Degraded, 실제 파일 장애(F5)는 `io_failed=true`. `perf_baseline --payload 0`은 사용법 오류 exit 4.
- **검증:** fmt·clippy 1.96 `-D warnings` exit0·rustdoc `-D warnings` exit0(병렬 실행 첫 회에 기존 CLI bin/lib 문서 파일명 충돌 경고와 함께 1회 실패, 단독 재실행 Pass)·Rust 1.96 workspace 493 Pass(5 ignore, 기존 DB 회귀; 신규 10)·MSRV 1.85 workspace 493 Pass·clippy 1.85 exit0·`check-feature-matrix.py` 1.96/1.85 exit0·api-consumer Pass(`9437184 bytes reserved`)·경쟁 민감 묶음(rt-allocation·logger 단위·tc_013_facade·facade_remote) 20회 반복 20/20.
- **미실행:** TASK-023 S2/S3 실측(RV-121·RV-124 효과 포함), RT 커널 행, native(T3).

<a id="ev-054"></a>
## EV-054 — TASK-023 S2a·S2b facade 경로 측정 도구와 제품 발견 조치

- **판정:** 로컬 구현 Pass(측정 도구·조치 4건). 정식 측정은 NotRun(S3). 발견 ⑥(기록 수 회전 시 보존 segment 개수 상한)은 Open — Human 결정 대기.
- **대상/환경:** 소스 `e399357`(S2a)·`91fd057`(도구)·`b2584c6`(①)·`9898031`(②)·`764abde`(③)·`edea00f`(④)·`9cf009a`(⑤). 2026-11-07 #003 AI, Ubuntu generic 7.0.0-42(RT 아님), governor powersave, `/data/build`(NVMe ext4, 여유 834 GB). Human 결정 2건(S2a 출력 순서 지정, S2b ③~⑤ 권고안). [API §18.12·§19.5](../03_design_artifacts/interface_contract.md#195-task-023-s2b-조치-반영--2026-11-07).
- **측정 도구:** `write_logger`(공유 `StorageWorkload` → facade 공개 API만 사용, 기록 s → 채널 s % channels → 파일 s % files, P0 writer = logger IO 스레드, 생산자는 `LoggerLoad`), `verify_logger`(`SequenceOracle`: 각 seq 1회·올바른 파일·채널·(생산자, 파일)별 증가·정확한 payload·파일당 기록 수), `LatencyHistogram`(ns 로그-선형, 분위수 ≤1/8 상향), `call_cost`(T4: `try_log`·encode·미리 인코딩한 `try_record_small`·memcpy·시계), CLI `--p1`/`--p1-max`/`--p1-cost`. P0 회전 256 MiB·16,384건. 관측 불가 값(쓰기 호출·sync 횟수)은 `None`, 실패 보고는 `Unsuccessful`.
- **제품 발견과 조치(모두 Red 확인 후 Green):**
  - ① 부분 라우팅 출력의 sync coverage가 범위 밖 구간 > window에서 즉시 실패, Expired 거절 → 최신 window만 조회·Expired 통과(`b2584c6`, F16 재현). 돌연변이: window 제한이 재현을 고정, Expired 허용은 60초 이상 쉰 생산자 경우의 논증(시험 없음).
  - ② `Delivery`가 공유 기록을 target 허가보다 먼저 놓아 필수 target에 `Capacity` 폐기(400k 무제한 실행당 3,490~12,168건) → 필드 순서 교체, `#[cfg(test)]` 해제 순서 단위 시험(`9898031`). 수정 후 3/3 폐기 0.
  - ③ IO batch(256)가 slot(16)보다 커서 처리량이 slot/batch_wait로 붕괴(10만 건 70초) → batch = min(값, 기록 예산/2), `Plan::batch_records`(`764abde`). 2만 건 약 1.5초.
  - ④ 연속 부하에서 주기 sync가 11초간 발급 0회·만료 → 보고 실패 → 발급 조건을 "cutoff까지 ingress를 떠났고(`taken`) 이 target으로 간 기록이 Written 이상"으로, 최신 window·(target, 생산자) watermark(`edea00f`). F6: 1.5초 연속 부하 중 마지막 1초 안에 sync 성공·폐기 0·성공 종료. Written 경계가 없는 target은 기존 조건.
  - ⑤ facade segment 16,384건 회전 → P0도 같은 기록 수로 회전(`9cf009a`).
  - ⑥(Open) 기록 수 회전으로 segment가 작아지면 보존 segment 개수 상한(보존 바이트 / segment 바이트 + 2)에 먼저 걸려, continuous는 `failed`(256 MiB·4파일·8생산자 smoke에서 1,048,576건 중 393,216건), ring은 설정 용량보다 훨씬 일찍 삭제한다.
- **부수 정리:** RV-127 때 어긋난 `throughput` 주석 위치 복원(`e399357`), GAP-009 파일 기반 단위 시험 2건 Miri 제외(실시간 시계, `9898031`).
- **smoke(측정 아님, powersave):** `--p1-cost` 256B 20만 회 `try_log` p50 143·p99 175·p99.9 1,023 ns, encode p50 31 ns, `try_record_small` p50 63·p99 87 ns, memcpy p50 21 ns, 시계 쌍 21 ns(T4 입력: 복사 ≈ 시계 오버헤드 수준). P0 256 MiB·256B·4파일 736.6 MB/s 판독 1,048,576건 일치. logger 같은 조건은 ⑥으로 Unsuccessful.
- **검증:** fmt·clippy 1.96/1.85 exit0·rustdoc exit0·workspace 1.96/1.85 각 507 Pass(5 ignore 기존 DB)·feature matrix 1.96 exit0·Miri lib 26(2 ignore)·tc_003 completion 15·control 18·routing 19 Pass.
- **미실행:** 발견 ⑥ 조치, S2c(P2 raw·P3 혼합), S3 정식 측정, RT, native(T3).

<a id="ev-055"></a>
## EV-055 — TASK-023 S2b 발견 ⑥~⑧ 조치

- **판정:** 로컬 조치 Pass. S2b 완료(발견 ①~⑧ 조치). 정식 측정은 NotRun(S3).
- **대상/환경:** 소스 `c7a086a`(⑥)·`511c75b`(⑦⑧), base `d6ce5a6`. 2026-11-07 #003 AI, Ubuntu generic 7.0.0-42(RT 아님), powersave, `/data/build` NVMe ext4. Human 결정 ⑥ 「권고대로」. [API §19.5](../03_design_artifacts/interface_contract.md#195-task-023-s2b-조치-반영--2026-11-07).
- **⑥ 보존 segment 개수:** 작은 기록의 segment는 16,384건 이전에 기록당 상한 추정(payload + 2,560B)으로 닫혀 8 MiB segment가 실제 약 400 KB였다. storage 공용 `smallest_rotated_segment` = min(segment × 31/2,560, 16,384 × 31B)로 facade `max_segments`를 계산(catalog 예약은 예산 포함). F18 Red(64 MiB continuous·8B 20만 건 중 167,430건 failed, 파일 10개) → Green. 시간 회전(60초)·종료로 닫히는 더 작은 segment는 계산 밖(저속 장기 기록은 개수 상한에 걸릴 수 있음).
- **⑦ 완료 보고 Busy 포기:** IO 스레드가 Busy 보고를 1,024 yield 뒤 포기 → 쓴 기록이 Unknown(부하 겹친 반복 약 1/60). 시간 제한 1초(yield → 50 µs sleep) `retry_busy`, 단위 시험 Red→Green(Miri는 가상 시계 때문에 인내 시간 1시간으로 시험).
- **⑧ 마지막 segment `.active` 잔존:** IO 루프가 `finish`를 `stop`보다 먼저 읽어 종료 경쟁 시 확정 누락(약 1/60). 읽는 순서 교체(host는 finish → stop 순서로 Release 저장). 결정적 시험 없음, 부하 반복 8×15 = 120회 실패 0(수정 전 60회 중 1), tc_013 facade·routing·preset 4×8씩 실패 0.
- **smoke(측정 아님):** P1 무제한 256 MiB·256B·4파일·IO 2·생산자 8·채널 16: logger 73.7 MB/s(약 28.8만 건/s), 판독 1,048,576건 일치, 파일 64개(각 16,384건), failed·dropped·unknown 0, sync 정상, `try_log` 수락 p50 239·p99 511·p99.9 895 ns, `Capacity` 거절 30,142,555회. 같은 조건 P0 956.4 MB/s → 효율 7.7%(작은 기록 무제한에서 logger dispatch가 병목, S3 분석 대상).
- **검증:** fmt·clippy 1.96/1.85 exit0·rustdoc exit0·workspace 1.96/1.85 각 509 Pass(5 ignore)·feature matrix 1.96 exit0, 1.85는 4회 중 1회 실패(로그 미보존, 원인 미상)·3회 exit0·Miri CI 묶음 lib 27(2 ignore)·tc_002/003/005/006·fault_storage Pass.
- **미실행:** S2c(P2 raw·P3 혼합), S3 정식 측정·병목 분석, RT, native(T3). 1.85 matrix 1회 실패 원인.

<a id="ev-056"></a>
## EV-056 — REV-052 조치(RV-128~130)

- **판정:** 로컬 조치 Pass. REV-052 Resolved(Close는 Human 승인 대기). 정식 성능 측정·RT·native(T3)는 NotRun.
- **대상/환경:** 소스 `a4b9bcb`(RV-128·129)·`2af2dce`(RV-130), base `f25e464`. 2026-11-08 #001 AI, Ubuntu generic 7.0.0-42(RT 아님), powersave, `/data/build` NVMe ext4. Cargo.lock 변경 없음. [REV-052](reviews/REV-052_SYNC_BOUNDARY_PERF_REVIEW.md), [API §19.6](../03_design_artifacts/interface_contract.md#196-rev-052-조치-반영--2026-11-08).
- **TDD:** RV-129 `tc_003_control` 부분 범위 2건·Enqueued 완료 기준 1건 Red → Green(겹침·역순 보호 1건). RV-128 `tc_004_storage` 시간 만료·window 재사용·역방향(finished 파일이 이후 파일 기록을 대신) 3건 Red(잘못된 `Ok`) → Green. `tc_005_retention` Drop 부채 시험은 Drop 기록을 끈 돌연변이에서 Red 확인. RV-130 `tc_012_performance` 5건 컴파일 Red → Green.
- **확인한 계약:** Written 기준 target에서 다른 파일의 미동기화 기록(만료·재사용 포함)을 새 파일이나 이전 finished 파일이 대신 sync해도 barrier가 성공하지 않고 work가 반환된다. 해당 파일이 sync하면 부채가 해소되고 다른 파일이 다시 그 범위를 덮을 수 있다. sync 없이 Drop된 log의 범위는 계속 거절된다. 부분 범위 barrier가 앞쪽 미기록 공백을 건너뛰지 않고, Enqueued 기준 target은 쓰기 전 만료로 발급되지 않는다. F16 부분 라우팅·F6 연속 부하 주기 sync·facade 회귀 유지. 측정에서는 control 쪽 setup을 100 ms 지연해도 control origin = 부하 start이고 paced 부하 수락 구간이 유지되며, 일찍 끝난 부하는 `NotConcurrent`로 판정된다.
- **smoke(측정 아님):** `--p0` 3초 10 MB/s·4KiB·4파일: skew 0, 중첩 2,999.18/3,000 ms, tail 11.5 ms, 판독 7,324건 일치. `--p1` 같은 조건·생산자 4: skew 0, 중첩 2,998.33/3,000 ms, tail 24.7 ms, 완료 7,324건.
- **검증:** fmt·clippy 1.96 `-D warnings` 경고 0·Rust 1.96/MSRV 1.85 workspace 각 522 Pass(5 ignore, 기존 DB; 신규 13)·CI Miri 묶음(nightly-2026-10-26, strict provenance, seed 0..8: lib 27(2 ignore)·tc_002_pool·tc_003_routing/completion/control(22)·tc_005_retention(19, 파일 기반 1건 기존 Miri 제외)·fault_storage·tc_006_query/replay) cargo exit 0·실패 0.
- **미실행:** rustdoc 전용·feature matrix 스크립트, 정식 S3 측정(예열 분리 포함), RT, native(T3).

<a id="ev-057"></a>
## EV-057 — TASK-023 S2c 혼합 workload 도구·raw facade 경로와 RV-128 정정

- **판정:** 로컬 구현 Pass(S2c 도구, `Channel::metadata`, RV-128 정정). 정식 측정 NotRun(S3). 발견 ⑨(32생산자·16파일 소형 소비 병목 → 주기 sync 만료)은 Open.
- **대상/환경:** 소스 `11f44d9`(RV-128 정정)·`8313fc4`(`Channel::metadata`)·`b85ee9b`(도구), base `64964e2`. 2026-11-08 #001 AI, Ubuntu generic 7.0.0-42(RT 아님), powersave, 16 CPU, 측정 디렉터리 `/home`(NVMe ext4, 여유 835 GB). Human 결정 「메타데이터 헬퍼」. [API §18.3·§19.6](../03_design_artifacts/interface_contract.md#196-rev-052-조치-반영--2026-11-08).
- **TDD:** F19(`tc_013_facade`, raw loan → 채널 파일 판독) 컴파일 Red → `Channel::metadata` → Green. RV-128 정정 `an_unrouted_record_before_the_file_never_needs_a_proof` Red(`InvalidRecord`) → Green. 도구 `tc_012` 4건(혼합 배치·일정 규칙, P0 혼합 판독, logger 혼합/raw·P0 비율, P2 전부 대용량) 컴파일 Red → Green.
- **도구:** `LargeRecords{bytes, every, streams}` — 기록 s는 `s % every == 0`이면 대용량, stream `(s/every) % streams`, 파일 `stream × files / streams`. `payload_of`·`file_of`·`due_ns`(전역 일정: 이전 기록 payload / 제시 속도)를 P0·logger·두 oracle이 함께 쓴다. logger는 stream j를 전용 raw 생산자 j(`writer_with` + `with_raw`)·채널 `file_of`에서 `producer()` loan으로, 소형은 나머지 생산자에서 `try_log`로 보낸다. raw 수락 호출 지연은 별도 히스토그램. CLI `--p0-mix`/`--p1-mix`(P2: 소형 0/s).
- **smoke(측정 아님, 3초, control/safety 동시, 모두 LoadWindow skew 0·중첩 ≥99.8%):**
  - P2 4×8 MiB×30/s(4파일·IO 4): P0 975 MB/s·tail 0.10초·판독 360건 일치. logger 성공, raw 360건 수락 p50 1.7·p99 7.2 µs, tail 0.14초, 거절 0.
  - P3 P2 + 256B×10만/s(32생산자·16파일·128채널·IO 8): P0 988 MB/s·tail 0.14초·판독 300,360건 일치·miss 0. logger는 판독 300,360건·payload 일치·폐기 0이나 **tail 15.9초·`sync_failed` → Unsuccessful**, Capacity 거절 1,080만 회. `plan` 요구량 1,571,105,168 B(1 GiB 예산은 start 전 거절).
  - 소형만 10만/s(같은 32·16·128·IO 8): 거절 0인데 tail 11.8초(소비 약 2만 건/s), `sync_failed`.
- **발견 ⑨(Open):** 32생산자·16파일 구성에서 소형 기록 소비가 약 2만 건/s(S2b 8생산자·4파일은 약 29만 건/s)로, backlog가 주기 sync 기한(4×주기+1초 = 5초)보다 길어지면 sync가 발급 전에 만료되어 `sync_failed`가 된다. 이분 확인: 변경 전 `f25e464`·`a4b9bcb` 빌드도 내구화 13~17초로 같은 속도(2회씩). `sync_failed`는 `2af2dce` 이후 빌드에서만 나타났는데, 제품 코드는 같고 부하 시작 시점만 다르다(공통 Gate). 원인 분석·조치는 S2d.
- **검증:** fmt·clippy 1.96/1.85 경고 0·rustdoc 경고 0·Rust 1.96/MSRV 1.85 workspace 각 529 Pass(5 ignore 기존 DB)·`tc_012` 27(두 toolchain).
- **미실행:** Miri(이번 변경분: control 정정·도구), feature matrix, 발견 ⑨ 분석, S3, RT, native(T3).

<a id="ev-058"></a>
## EV-058 — TASK-023 S2d 발견 ⑨ 조치(완료 장부 전체 sweep)와 짧은 시험

- **판정:** 로컬 조치 Pass. 발견 ⑨ Closed(로컬). S2d smoke 기록(측정 아님). 정식 측정 NotRun(S3).
- **대상/환경:** 소스 `5511eb3`, base `caf113d`. 2026-11-08 #001 AI, Ubuntu generic 7.0.0-42(RT 아님), powersave, 16 CPU, `/home` NVMe ext4.
- **원인 분석:** `/proc` 스레드 CPU 표본 — 소형 10만/s·32생산자·16파일 drain 중 `dot-logger-host` 100%, IO 8개 합 8%. 임시 계측(커밋 안 함): 부하 중 `turn` 1회 약 3.2 ms에 약 250건(약 7.7만 건/s), 종료 중 `poll_shutdown` 1회 약 70 ms(누적 29초). facade가 `reconcile_per_turn = window × writers`(32 × 8,192 = 262,144 slot)로 두어 turn·종료 poll마다 완료 장부 전체를 sweep했다. 실험: sweep = window만으로 수락 4.7→3.0초(일정대로)·내구화 17.8→5.0초·거절 2,149만→0·sync 성공. 종료 poll 10 ms 제한은 추가 효과 없음 → 미적용. `perf_event_paranoid=4`·`ptrace_scope=1`로 perf/gdb 표본은 쓰지 않았다.
- **조치:** turn당 reconcile = writer 1개 window(장부 전체는 writers turn마다 1회). reconcile은 버려진 delivery를 Unknown으로 확정하는 용도뿐이라 결과 의미는 같고 확정 지연만 writers turn으로 늘어난다. `control.work_per_poll`은 유지.
- **TDD:** `logger::tests::a_dispatcher_turn_reconciles_one_writer_window_not_the_whole_table` Red(262,144 ≠ 8,192) → Green.
- **smoke(측정 아님, control/safety 동시, LoadWindow 모두 동시 판정 통과, miss 0):**
  - 소형만 10만/s(32·16·128·IO 8) 3초: 수락 3.0초·내구화 4.6초·거절 0·sync 정상(이전 17.8초·실패).
  - P3 3초: logger 성공 762 MB/s·tail 1.08초(이전 Unsuccessful). P2 3초: 966 MB/s·tail 0.13초.
  - P3 20초: P0 1,023 MB/s·tail 0.18초·판독 2,002,400건. logger 성공 969 MB/s(P0 대비 약 95%)·tail 1.31초(3초 실행과 비슷, backlog 누적 없음)·판독 2,002,400건 일치·거절 0. `try_log` p50 639 ns·p99 3.3 µs·p99.9 12.3 µs, raw `try_record_raw` p50 1.5 µs·p99 5.1 µs. control 최대 응답 2.7 ms, safety 2.7 ms.
- **검증:** fmt·clippy 1.96/1.85 경고 0·workspace 1.96/1.85 각 530 Pass(5 ignore 기존 DB)·CI Miri 묶음(`caf113d` 기준, seed 0..8) cargo exit 0·실패 0(이번 변경은 facade 설정 1줄이라 Miri 묶음 범위 밖).
- **미실행:** S3 정식 측정(예열 10초·120초×3·off/on, RAM 2배 이상 총량), P5 동시 조회, 계측 비용, RT, native(T3). 1.3초 종료 tail의 구성(종료 sync·finish) 분석.

<a id="ev-059"></a>
## EV-059 — TASK-023 S3 준비: 발견 ⑩ 조치, 장시간 운전 기준, 도구

- **판정:** 발견 ⑩ 로컬 조치 Pass. S3 정식 측정 NotRun(두 번 중단). 발견 ⑪ Open.
- **대상/환경:** 소스 `db68360`(예열·telemetry·스크립트)·`5eacfa3`(⑩)·`34b19dc`(harness 오류 보고)·`0937a25`(장시간 기준 도구). 2026-11-08 #001 AI, Ubuntu generic 7.0.0-42, RAM 55 GiB, Crucial T500 1TB(DRAM 탑재·동적 pSLC 캐시), `/home` ext4.
- **발견 ⑩(조치):** `WriterBudget::reserve`가 공유 출력 장부 CAS를 1회만 시도해 경합 시 `Busy` → 고른 부하에서 여러 출력이 동시 회전할 때 `SegmentLog::open` 실패·출력 poisoned(120초 S3 1회차 logger 5건 중 4건 실패, 빈 `.active`). 실제 값으로 재판정하는 lock-free 재시도. 단위 시험 8스레드×2만 회 `Busy` 106,544 → 0, 70초 P1 8×4 재실행 700만 건 일치. 1.96/1.85 각 534 Pass, clippy 0.
- **발견 ⑪(Open) — 장시간 대용량 logger 격차:** 2회차 S3에서 P3 logger 130초 분량을 290초에 수락(441 MB/s, 같은 회차 P0 996 MB/s). 진단: IO 스레드 대부분 D 상태 `jbd2_log_wait_commit`·`rq_qos_wait`, CPU 비포화. 회전 수(16,384→262,144건)·sync 간격(1→10초)·IO 스레드(8→16) 변경 효과 없음. raw만(P2) 60초 logger 413 MB/s vs 같은 시각 P0 654 MB/s. 장시간 기준 dry-run(4 GiB 무제한): P2 logger 377 vs P0 817 MB/s(46%), P3 393 vs 784(50%). **효율 목표 0.8 미달 — 다음 분석 대상.**
- **장비 상태:** P0 P2가 같은 날 1,023 → 757 → 654 MB/s로 하락(동적 SLC 캐시 소진). 리뷰 자료: 2TB 모델은 캐시 뒤 약 500 MB/s(TechPowerUp), 1TB 캐시 300 GB 이상(ssd-tester).
- **Human 결정(요구 §12.4 개정):** 장시간 운전 기준 S(캐시 소진 후 지속 쓰기, P0로 측정), 정상 부하 = min(1 GB/s, 0.6 × S)·sync 만료는 실패, 효율 = 무제한 logger ≥ 0.8 × 무제한 P0(손실 없으면 sync 만료는 보고). P4·P5 이월, P1 대표 3조합.
- **기록:** 중단된 실행 결과 `perf_runs/s3-2026-11-08-aborted/`(⑩), `perf_runs/s3-2026-11-08/`(⑪ 발견 전 1회차 일부).
- **미실행:** S3 정식 측정, ⑪ 원인 분석, RT, native(T3).

<a id="ev-060"></a>
## EV-060 — TASK-023 S3 발견 ⑪ 분석 1차: 회전 sync 가설 기각

- **판정:** 진단 실험(제품 무수정). 가설 「256 MiB 회전마다의 파일·디렉터리 fsync가 원인」 기각. ⑪ Open 유지 — 재현 조건 미확정.
- **대상/환경:** 소스 `dcf2851` + 진단 변형 2종(로컬 빌드만, 소스 원복): `nosync`(segment 게시 시 파일 fsync·디렉터리 fsync 생략), `1gib`(segment 상한 256 MiB → 1 GiB, P0 파일 한도 동일). 2026-11-09 AI, generic 7.0.0-43, `/home` = nvme1n1 Crucial T500 1TB. P2 무제한(8 MiB raw, 4 stream/4 file/4 writer), `systemd-run --user -p MemoryMax=…`로 페이지 캐시 흡수를 제한.
- **쓰기 증폭 없음:** 4 GiB 쌍의 장치 기록 바이트 P0 4.302 GB, logger 4.305 GB.
- **빠른 장치(SLC 여유)에서 logger ≈ P0:** MemoryMax 4G, 8 GiB — logger 2.94 GB/s, P0 3.10 GB/s(95%). MemoryMax 2G의 60%는 logger 버퍼 1 GiB가 같은 cgroup의 페이지 캐시와 경쟁한 측정 왜곡.
- **fsync 호출:** 대상당 2 GiB에 logger 26회(회전 9 × 2 + 주기·종료) 대 P0 10회.
- **소진 후 A/B(MemoryMax 4G, 12 GiB × 8, 두 바퀴):** 소진 188 GB, 19초(약 100 GB)에서 급락, 안정 구간 S ≈ 1.67 GB/s(EV-059의 650 MB/s 상태보다 얕음). 결과 MB/s — P0 1,443 / 2,828, logger 기본 2,762 / 2,700, nosync 1,752 / 2,088, 1gib 2,004 / 2,203. 회전 sync를 없애거나 줄여도 개선이 없고, 대기는 `balance_dirty_pages`로 옮겨갈 뿐(장치 한계). 같은 조건 P0가 수 분 사이 2배 차이 — 장치 상태 표류가 크다.
- **남은 후보:** EV-059와 다른 조건은 ① 페이지 캐시 무제한(RAM 55 GiB, dirty 한도 약 11 GB) ② 수 TB 기록 뒤의 더 깊은 소진(약 650 MB/s) ③ 순서 표류 — EV-059의 비교는 모두 P0를 먼저 실행한 단일 쌍이었다.
- **쓰기량:** 이 분석 전체 약 370 GB(T500, Human 승인 범위 400~450 GB 안). 원자료 `perf_runs/f11-2026-11-09/`.

<a id="ev-061"></a>
## EV-061 — TASK-023 S3 발견 ⑪ 분석 2차: P3 격차는 생산자 바쁜 대기와 host 스레드 상한

- **판정:** ⑪ 원인 규명. P2(raw만)는 격차 없음(EV-060). P3 무제한 격차는 ① 측정 도구 결함(조치) ② 제품 host 스레드 처리 상한(Open, Human 판단 필요)으로 나뉜다.
- **대상/환경:** 소스 `fc7692c`, 2026-11-09 AI, T500 `/home`(SLC 여유 상태), `MemoryMax=8G`. P3 무제한 = 소형 256 B + raw 8 MiB 혼합, 32 생산자·16 파일·8 writer·128 채널.
- **관측:** P3 무제한 4~8 GiB logger 1.10~1.47 GB/s vs P0 3.00~3.15 GB/s(35~49%), 생산자 Capacity 재시도 4천만~5천만 회. 5 ms 상태 샘플링: host 스레드 R 99%이나 tick 기준 CPU 약 50%(실행 대기), IO 스레드 76% 유휴 sleep. 원인 ① — 거부된 생산자 32개가 `yield_now`로 16코어를 점유해 host 스레드가 CPU를 빼앗김.
- **조치 ①(도구):** load 생산자의 Capacity 재시도를 50 µs sleep(`RETRY_BACKOFF`)으로 변경. 재시도 약 60만 회로 감소, logger 1.56~1.88 GB/s. clippy 0. 호출 비용 측정(단일 스레드)은 그대로.
- **원인 ②(Open):** backoff 뒤 host 스레드가 부하 구간 대부분 CPU 100%, IO 스레드 47% 유휴 → 단일 host 스레드의 분배 상한 약 17.5만 기록/s(P3 혼합 약 1.75 GB/s, P0의 55~60%). 요구 P3(1 GB/s + 소형 10만/s)는 약 1.75배 여유로 충족하지만, 빠른 장치에서 무제한 효율 0.8은 미달한다. P1 32×16 20초는 23.8 MB/s(93%, 거부 0)로 정상 — 3초 dry-run의 65%는 시작 구간 왜곡.
- **EV-059 재해석:** P3 441 MB/s는 ①이 주원인으로 보인다. P2 격차는 메모리 상한 조건에서 재현되지 않았고, P0를 먼저 실행한 단일 쌍의 장치 상태 표류 가능성이 크다(EV-060).
- **쓰기량:** 2차 분석(dry-run 약 25 GB 포함) 약 125 GB(T500). 11-09 누적 약 495 GB로, 1차 분석 때 알린 400~450 GB를 넘었다.

<a id="ev-062"></a>
## EV-062 — TASK-023 S3 발견 ⑪ 3차: host 장부 훑기 제거, 남은 한계는 파이프라인 대기

- **정정(EV-063):** 아래 ① 게이트는 실제 흐름에서 효과가 없었다 — 보고를 마친 IO guard도 marker를 해제하지 않고 drop해 세대가 기록마다 올랐다. 「host R 99% → 52~66%」는 SSD 잡음 범위의 관측이다.
- **판정:** host 장부 훑기 제거 로컬 Pass. P3 무제한 처리량 개선은 측정 잡음(±30%) 안이라 미확인. ⑪ Open — 남은 한계는 host CPU가 아니라 파이프라인 대기·용량.
- **대상/환경:** 작업 트리(`c5d7295` + 아래 변경), 2026-11-09 AI, T500 `/home`, `MemoryMax=8G`, P3 무제한 4~8 GiB.
- **host 시간 분해(진단 계측 빌드, 4 GiB·41.3만 건):** 완료 장부 `reconcile` 624~631 ms(약 37%), `control.poll` sync 적용 훑기 459~488 ms(약 28%), 실제 분배 412~420 ms(기록당 약 1.0 µs). turn당 이벤트 256 → 4096은 효과 없음(1.70~1.79 vs 1.80~1.83 GB/s).
- **조치(TDD):** ① reconcile을 `AbandonMarker` 발동 세대로 게이트 — 세대가 바뀌었을 때만 window 한 바퀴, 갱신 중이라 놓친 버려진 slot이 있으면 한 바퀴 더. 새 시험 3(Red 1: 「버려진 delivery 없이는 훑지 않는다」). ② `control.poll`이 cell word로 적용 대상 칸만 receipt 조회·poll(`awaits_sync`, 의미 동일). API §19.5 갱신.
- **검증:** fmt·clippy 1.96/1.85 `-D warnings` 0, workspace 1.96/1.85 각 540 Pass(신규 3), Miri(nightly-2026-10-26, strict provenance) completion lib 8·control lib 4·tc_003_completion 15·tc_003_control 22 Pass.
- **효과:** host 상태 R 99% → 52~66%(나머지는 할 일 없는 1 ms sleep). P3 무제한 처리량 변경 전 1,196/1,968 vs 후 1,454/1,755 MB/s(같은 조건 P0 2,921) — 잡음 범위.
- **남은 한계(Open):** 생산자 거부 약 27.5만 회(소형 20.3만·raw 획득 7.2만)인데 host·IO 스레드는 약 45% sleep. IO 배치 대기 기본값(256건·10 ms)과 유휴 대기 1 ms 때문에 기록이 slot을 오래 점유하는 것으로 보인다. 진단 1회: `idle_wait` 100 µs에서 1,834 MB/s(기본 1,376), `batching` 1 ms만으로는 변화 없음. 4 GiB 실행은 잡음이 커 판정에 반복·장시간 실행이 필요하다.
- **쓰기량:** 3차 약 90 GB(T500). 11-09 누적 약 585 GB.

<a id="ev-063"></a>
## EV-063 — TASK-023 S3 발견 ⑪ 4차: 게이트 정정, tmpfs 측정, 남은 상한

- **판정:** reconcile 게이트 정정 로컬 Pass. ⑪ 정리 — 남은 logger 상한은 장치 지속 속도와 요구 처리량보다 높다. 정식 판정은 축소 S3.
- **대상/환경:** `f48805d` + 아래 변경, 2026-11-09 AI. 측정은 tmpfs(`/dev/shm`, SSD 쓰기 0, 진단 빌드의 예약 0). P3 무제한 8 GiB.
- **결함:** EV-062 게이트는 `AbandonMarker` drop마다 세대를 올렸는데, IO guard는 Written 보고 뒤에도 marker를 해제하지 않고 drop하므로 세대가 기록마다 올라 훑기가 계속됐다. 계측: turn 2.39 s 중 visit 1.05 s, finish 약 0.16 s, 나머지 약 1.16 s가 reconcile.
- **조치(TDD):** drop 시 그 칸이 같은 기록이고 경계 미확인일 때만 세대 증가. 새 시험 1(Red: 「보고된 delivery drop은 훑기를 시작하지 않는다」). marker를 `&Registry`·기록 번호·생산자(u32)·target(u16)으로 압축해 크기를 유지(그대로 두면 `Delivery`가 커져 clippy `result_large_err`). 완료 장부 target 수 상한 65,535 검증 추가.
- **검증:** fmt·clippy 1.96/1.85 `-D warnings` 0, rustdoc `-D warnings` 0, workspace 1.96/1.85 각 541 Pass(신규 1), Miri(nightly-2026-10-26, strict provenance) completion lib 9·control lib 4·tc_003_completion 15·tc_003_control 22·tc_003_routing 19 Pass.
- **효과(tmpfs, 3회 교차):** P3 logger 2,495~2,508 → 2,598~2,599 MB/s(+4%), 생산자 거부 약 67만 → 34만 회. host R 60%·IO R 50%로 둘 다 포화되지 않음.
- **대기 설정 영향 작음(tmpfs, 각 3회):** 기본(배치 256건·10 ms, 유휴 1 ms) 2,578~2,587, 유휴 100 µs 2,597~2,605, 배치 1 ms 2,641~2,693, 유휴 100 µs+배치 1 ms 2,658~2,683, 유휴 20 µs+배치 200 µs 2,658~2,676 MB/s — 최대 약 3%. 기본값은 바꾸지 않는다. EV-062의 SSD 1회 관측(유휴 100 µs +33%)은 잡음이었다.
- **남은 상한:** tmpfs에서 logger P3 약 2.6 GB/s(P0 4.07, 64%), P2 3.72 GB/s(P0 7.26, 51%). 원인 미규명(host·IO 비포화). 이 PC의 SSD 지속 속도 S ≈ 1.67 GB/s와 요구 P3(1 GB/s + 10만/s)보다 높으므로, 소진 상태의 SSD 효율 판정에는 장치가 먼저 한계가 된다. SLC 여유 상태의 무제한 효율은 0.8 경계일 수 있다.
- **쓰기량:** 4차 SSD 0(tmpfs). 11-09 누적 약 585 GB.
- **Human 결정(2026-11-10 「1」):** ⑪을 「알려진 상한·비차단」으로 둔다. S3 앞에 조치하지 않고 축소 S3를 실행한다. 근거: 정식 판정은 캐시 소진 상태에서 하고 이때 장치(S ≈ 1.67 GB/s)가 먼저 한계이며, 상한 2.6 GB/s가 효율 0.8을 깨는 조건은 지속 P0 > 약 3.25 GB/s(R1 1.5 GB/s 장비 아님)다. 원인 미규명 사실은 유지한다. 재개 조건은 이월 T5. S3 해석 시 효율 행 P0가 S보다 뚜렷이 높으면(캐시 회복) ⑪ 상한과 분리해 보고한다.

<a id="ev-064"></a>
## EV-064 — TASK-023 S3 축소 정식 실행 1회차

- **판정:** 실행 완료(실패 기록 0). P1·제어 Pass, P2/P3 정상 부하는 처리량·무손실·miss 0·sync 기한 Pass(단 raw 획득 Capacity 다수 — 판정 보류), P2 효율 Pass, **P3 효율 미달(0.8)**, 계측 비용 판정 불가. 발견 ⑪의 비차단 전제(「소진 상태에서는 장치가 먼저 한계」)는 P3에서 성립하지 않았다 — **T5 트리거 ① 도래.**
- **대상/환경:** 소스 `b96a2b8`(제품 `30608c3`, dirty false), 2026-11-10 21:27~22:07 AI, generic 7.0.0-43, rustc 1.96.0, RAM 55.6 GiB, `/home` = `nvme0n1` Crucial T500 1TB(재부팅으로 장치 이름 변경, 11-09의 `nvme1n1`), `memory.max` M = 8 GiB, 60초·예열 10초·가벼운 행 3회. 원자료 `perf_runs/s3-2026-11-10/`.
- **S:** 11초(피크 2.65 GB/s)에 급락, 안정 구간 **S = 1.544 GB/s**(누적 120 GB). 정상 부하 = 0.6 × S = 926 MB/s(8 MiB × 110/s), 무거운 행 60초.
- **정상 부하(1회):** P2 P0 921 / logger 922 MB/s(100%), P3 P0 945 / logger 937 MB/s(99%). 제어·안전 miss 0, sync 만료 없음, 판독 7,700·7,007,700건 일치, tail 0.03 / 0.71 s. **raw 획득 `try_acquire` Capacity:** P2 115.9만·P3 28.6만 회(`try_record_raw`·`try_log` 거절 0). 도구는 50 µs 뒤 재시도해 손실은 없지만, harness raw pool 8 slot(64 MiB ≈ 70 ms 분량)이 소진 상태 SSD의 IO 지연 동안 반복 고갈된 것이다. 요구 §12.5 「선언된 예산 이내의 입력은 수락 거절 없이」에 해당하는지는 Human 판단(풀 사이징 문제인지 제품 결함인지).
- **효율(무제한 2 × M, ABBA):**

  | 행 | rep1(P0 먼저) | rep2(logger 먼저) | 평균 |
  |---|---|---|---|
  | P2 P0 / logger | 1,032 / 1,006 MB/s (97.5%) | 1,440 / 1,346 (93.5%) | **95.5% Pass** |
  | P3 P0 / logger | 1,114 / 870 (78.1%) | 1,773 / 962 (54.3%) | **66.2% 미달** |
  | P3 logger + telemetry(rep2) | — | 1,358 (76.6%) | — |

  P3 logger 870~1,358 MB/s는 S의 56~88%로 장치 지속 속도보다 낮다. 같은 조건 P0도 S의 72~115%로 표류한다. P3 logger 거절은 `try_log` Capacity 약 123만·raw 획득 약 70만 회. tmpfs 상한(2.6 GB/s, EV-063)보다 훨씬 낮으므로 SSD 지연과 slot 점유가 맞물린 한계로 보인다(원인 미규명).
- **계측 비용:** telemetry on이 off보다 41% 빠름 — 한 번씩의 17 GB 실행이라 장치 표류가 비용보다 크다. **판정 불가.**
- **P1(256 B × 10만/s, 3회):** 1×1 100.0%, 8×4 99.9%, 32×16 98.6%(tail 0.84 s). miss 0, 거절 0~3건, 판독 700만 건 일치. `try_log` p99 767~1,663 ns·p99.9 1.8~3.8 µs.
- **T4 입력:** 256 B `try_log` p99 159 ns, 복사 p50 21 ns = 시계 p50 21 ns(3회 동일). 복사 비용이 시계 오버헤드와 구분되지 않으므로 **T4 미도래.**
- **제어 off:** miss 0(3회).
- **쓰기량:** 장치 카운터 기준 584 GB(T500). 예고 범위 0.5~0.7 TB 안.
- **미실행/잔여:** P3 효율 원인(T5), 정상 부하 raw 획득 거절의 판정, 계측 비용 재측정, P4·P5(이월), RT, native(T3).

<a id="ev-065"></a>
## EV-065 — TASK-023 S3 1회차 후속 진단: P3 효율 재현 안 됨, raw 획득 거절은 풀 사이징, 계측 비용 2.5%

- **판정:** ① EV-064의 P3 효율 미달은 같은 조건 ABBA에서 재현되지 않았다(logger/P0 103%) — 장치 상태 표류가 비율을 지배한다. logger 원인 미달이 확인되지 않아 **T5 트리거 ①은 미확정**(AI 판단, Human 확인 대기). ② 정상 부하 raw 획득 거절은 harness raw 풀(스트림당 8칸)의 사이징 문제 — `sensor` preset 크기(35칸)에서 0. ③ 계측 비용 2.5% **Pass**(≤5%).
- **대상/환경:** 제품 `30608c3`, 2026-11-10 22:30~22:41 AI. SSD = T500 `nvme0n1`, `MemoryMax=8G`. tmpfs 측정은 예약 0 진단 빌드(소스 원복, EV-063과 같은 방식). 원자료 `perf_runs/s3-2026-11-10-diag/`.
- **③ 계측 비용(tmpfs P3 무제한 8 GiB, off/on ABBA × 2):** off 2,630~2,660(평균 2,643), on 2,552~2,598(평균 2,578) MB/s. 범위가 겹치지 않는다. 포화 처리량 기준 비용 2.5%.
- **① P3 무제한 16 GiB, SSD(P0 → raw8 → raw35 → raw35 → raw8 → P0):** P0 1,835 → 1,002 MB/s(2.5분 사이 45% 하락), logger raw8 1,415·1,509, raw35 1,579·1,330. logger 평균 1,458 / P0 평균 1,418 = **103%**. raw 깊이 효과는 잡음 안(tmpfs에서도 +5%). EV-064 행까지 합친 P3 평균은 logger 1,278 / P0 1,431 = 89%. 한 쌍 17 GB 실행의 비율은 이 SSD에서 0.54~1.4로 흔들린다 — 효율 0.8 판정에는 반복 ABBA가 필요하다.
- **② 정상 P2(926 MB/s, 20초 + 예열 5초, ① 직후 소진 상태):** raw 8칸 — `try_acquire` Capacity 47,337회, raw 35칸(`Preset::sensor(28 Hz, 8 MiB)`: ⌈28 × 1 s × 1.25⌉) — **0회**. 두 경우 모두 처리량 920·921 MB/s, 제어·안전 miss 0. 이 SSD의 IO 정체가 290 ms(8칸 분량)를 넘는 일이 잦고, preset의 흡수 1초가 이를 덮는다. 제품 결함이 아니라 harness가 preset보다 작은 풀을 쓴 것이다.
- **쓰기량:** SSD 149 GB(T500). 11-10 누적 약 733 GB.
- **Human 결정(2026-11-10 「a」) — S3 마감:** 추가 SSD 쓰기 없이 판정한다. P3 효율은 EV-064·065 P3 10회 합산 89% Pass(장치 표류 큼 주석), 정상 부하 raw 획득 거절은 harness 사이징 문제(P3에도 같은 원인으로 판단). `run-perf-s3.sh` raw 풀을 `Preset::sensor` 크기(⌈hz × 1.25⌉, 메모리 예산 증액)로 수정, tmpfs dry-run 13조건 Pass(raw 38칸, 거절 0). T5는 Human 결정으로 조사(다음 세션, tmpfs·SSD 쓰기 0).

<a id="ev-066"></a>
## EV-066 — T5 조사: ⑪ 상한은 IO 경로의 바이트당 비용과 공유 자원 경합, 새 발견 ⑫ 종료 drain 장부 훑기

- **판정:** ⑪ 원인 규명(조사 범위). 단일 결함이 아니다. ① logger IO 스레드가 payload 바이트당 P0 writer의 약 2.5~3배 CPU를 쓴다(encode 복사·CRC 2회·커널 쓰기 비용 증가·같은 스레드의 소형 기록). ② hot IO 스레드를 늘려도 바이트당 비용이 함께 올라 합계가 약 3 GB/s에서 멈춘다 — 메모리 대역폭·SMT 같은 공유 자원 경합(하드웨어 카운터 없이 자원은 미확정). host·CPU 배치·raw 깊이는 원인이 아니다. **새 발견 ⑫(제품 결함, Open):** 종료 중 host turn마다 `poll_shutdown`이 완료 장부 전체를 두 번 집계해 drain을 굶긴다.
- **대상/환경:** 제품 `d883d5f`, 2026-11-11 18:02~18:23 AI(Human 시간 상한 45분). tmpfs `/dev/shm`만 사용, SSD 쓰기 0. 진단 빌드 `/data/build/target-diag{,2,3,4}`(예약 0, 변경은 빌드 직후 원복). `perf_event_paranoid=4`라 perf 대신 `/proc` 스레드 표본(0.2 s)과 gdb 스택 사용. 원자료 `perf_runs/t5-2026-11-11/`.
- **재현:** P3 무제한 12 GiB(raw 4 스트림) logger 2.72~2.86 GB/s, P0 4.08~4.15 GB/s(66~67%) — EV-063과 같다.
- **기각:** CPU 배치(worker 4코어 고정/생산자 분리/고정 없음/worker 16개) 2.72~2.85 GB/s로 차이 없음. raw 8 → 32칸: hot IO 84% → 96% 포화, 처리량 +3~7%. host는 부하 중 40~72%로 비포화.
- **스레드 분해(4 스트림):** raw 파일 4개를 맡은 IO 스레드 4개가 부하 중 83~87%, 나머지 4개 15~18%. hot IO 비용 user 0.60 + sys 0.60 s/GiB. P0는 raw 파일이 writer 2개에 몰리며 그 2개가 약 98%로 user 0.07 + sys 0.42 s/GiB. CRC off 진단: hot IO user 0.61 → 0.50 s/GiB, 처리량 +9%(2.71 → 2.96). 경로 확인: mcap 0.26 seek 모드는 chunk 버퍼 복사가 없고(`ChunkMode::Direct`), 압축 없음에서도 uncompressed·compressed CRC 계층이 같은 바이트를 두 번 훑는다. Sink는 64 KiB 이상 쓰기를 직접 보낸다. `encode_record`는 payload를 Envelope 버퍼로 1회 복사한다.
- **확장(raw 8 스트림):** P0 6.88~6.89 GB/s(hot writer 4개)로 오르지만 logger는 0.92 GB/s(13%). accepted 3.69 s·durable 13.9 s — 입력 뒤 10초 drain 동안 host 100%, IO 약 5%. gdb 표본 4회 모두 host가 `ControlOwner::poll_shutdown` → `Completion::selected_totals`(생산자 × window × target `observe`, 이 조건 약 200만 회 × 2). drain 중 집계를 건너뛴 진단 빌드: 8 스트림 3.04~3.07 GB/s, 4 스트림 2.79~2.86 GB/s(+3%, drain 0.45 → 0.3 s). 같은 빌드에서 hot IO 8개 모두 80~87%인데 합계는 +8%뿐이고, IO 비용이 1.56 → 2.04 s/GiB(+31%)로 오른다(P0는 0.52 → 0.57). 여기에 CRC off를 더하면 3.05 → 3.35 GB/s(+10%).
- **해석:** logger는 바이트당 메모리를 약 2배 더 지나간다(fill·encode 복사·CRC 2회·커널 복사 vs fill·커널 복사). 이 PC의 8 MiB memcpy 대역폭은 스레드 수와 무관하게 18~23 GB/s에서 포화한다. 이 때문에 동시 IO가 늘수록 바이트당 비용이 오른다. 다만 CRC 제거 효과(+10%)가 순수 대역폭 모델 예측보다 작아 SMT 공유 등이 섞였다고 본다.
- **조치 후보(미착수, Human 판단):** ⑫ 종료 집계를 drain이 끝났을 때·기한 경과 때만 수행(TDD, 판정 의미 유지, 효과 4 스트림 +3%·raw 스트림이 많을 때 큰 폭). 중복 CRC 제거(+9~10%, 압축 없음일 때 chunk CRC 한 번 — mcap 옵션/형식 영향 검토 필요). Envelope 복사 제거(형식·mcap 쓰기 API 변경 필요, 효과 미측정). 상한 수치(이 PC 약 3 GB/s)는 요구 P3(1 GB/s + 10만/s)와 10GbE 1줄(1.25 GB/s)보다 높다.
- **쓰기량:** SSD 0(tmpfs). 진단 빌드 산출물만 `/data/build`(HP EX950).

<a id="ev-067"></a>
## EV-067 — ⑫ 종료 drain 장부 훑기 조치, 중복 CRC·Envelope 복사 효과 측정

- **판정:** ⑫ 조치 로컬 **Pass**(`236ef59`). 중복 CRC 1회화 효과 +4~9%, Envelope 복사 1회 비용 −21~24%(제거 효과 추정 상한 +37~45%) — 둘 다 미적용, Human 판단.
- **Human 결정(2026-11-11):** ① ⑫ 「진행」 ② 중복 CRC 「아직 배포된 게 아니니 제거」 ③ Envelope 복사 「효과 측정」.
- **⑫ 조치(TDD):** host가 drain 중 매 turn `poll_shutdown`을 불러 매번 완료 장부 전체를 2회 집계했다. crate 내부 `ControlOwner::poll_shutdown_when_due(now, dispatcher, incomplete_due)` 추가 — 종료 가능(drain 비어 있음·생산자 호출 0)·이미 Closed·(`incomplete_due`이고 기한 경과)일 때만 집계, 아니면 `None`(Closing). 닫힘 판정은 집계한 poll에서만 한다. 공개 `poll_shutdown`은 매 호출 집계를 유지(공통 본문 `drive_shutdown`), 비용 안내를 문서화. facade host는 Incomplete를 보낸 뒤에는 `incomplete_due = false`. 긴급 경로는 보고서를 밖으로 내보내므로 바꾸지 않았다. 새 시험 2(Red 1: 「drain 중 집계하지 않는다」 — 기존 동작은 매번 집계), 집계 횟수는 crate 내부 시험 전용 thread-local 카운터. API §13.2 문구 갱신.
- **검증:** fmt·clippy 1.96.0/1.85.0 `--all-targets --all-features -D warnings` 0, rustdoc `-D warnings` 0, workspace 1.96.0/1.85.0 각 543 Pass(신규 2), Miri(nightly-2026-10-26, strict provenance) control·completion lib 15·tc_003_completion 15·tc_003_control 22 Pass.
- **효과(tmpfs, P3 무제한 12 GiB, 수정 후 소스 진단 빌드):** raw 8 스트림 0.92 → 3.00·3.01 GB/s, 4 스트림 2.70·2.70 GB/s(EV-066 기준선 2.72~2.86과 잡음 범위).
- **중복 CRC:** dot-logger 복구는 chunk CRC를 필수로 쓴다(`recovery.rs` — 0·불일치 거절). mcap 0.26 옵션으로는 chunk CRC를 켠 채 1회로 줄일 수 없다(uncompressed·compressed `CountingCrcWriter` 2겹, `write.rs:1669·1710`). 압축 없음일 때 compressed CRC 계층을 빼고 uncompressed CRC를 재사용하는 mcap 패치(파일 바이트·CRC 값 동일) 진단: 4 스트림 2.94·2.80(+4~9%), 8 스트림 3.11·3.14(+4%). 적용하려면 mcap 포크(vendor + `[patch.crates-io]`) 또는 upstream 반영이 필요하다.
- **Envelope 복사:** `encode_record`에 payload 복사 1회를 더한 진단: 4 스트림 2.13·2.13(−21%), 8 스트림 2.29·2.29(−24%). 복사 1회 ≈ 0.1 s/GB 합산. 같은 비용을 빼는 선형 외삽은 4 스트림 3.7·8 스트림 4.3 GB/s(+37~45%)로 상한 추정이며, 메모리 경합이 비선형이라 실제 효과는 더 작을 수 있다. 제거에는 Envelope 헤더와 payload를 나눠 쓰는 mcap 쓰기 경로(형식 또는 API 변경)가 필요하다.
- **원자료:** `perf_runs/t5-2026-11-11/`(`runs-ev067.jsonl`). 쓰기량 SSD 0.

<a id="ev-068"></a>
## EV-068 — 무압축 MCAP chunk CRC 1회 계산(vendor mcap 0.26.0)

- **판정:** 로컬 **Pass**(`6187768`). 파일 바이트와 CRC 값은 그대로이고 처리량은 +4~6%다. Envelope 복사는 이월 T6로 등록했다.
- **Human 결정(2026-11-11 「권고대로」):** ② 중복 CRC — mcap 패치를 vendor하고 ADR-010을 개정한다. ③ Envelope 복사 — 형식·API 변경이 필요하므로 착수하지 않고 측정값과 함께 이월 백로그에 둔다.
- **변경:** `vendor/mcap-0.26.0`(crates.io 원본 `src/`·README, manifest는 예제·시험·벤치 대상과 dev-dependencies만 제거), `single-crc.patch`(write.rs 2곳), `VENDORED.md`(출처·MIT·패치·보안 확인 방식). workspace `exclude = ["vendor"]`, `[patch.crates-io] mcap`. `Cargo.lock`은 mcap의 출처·checksum 두 줄만 바뀌었다. ADR-010 개정 1, 기술 스택 갱신.
- **시험:** `fault_storage::uncompressed_chunks_keep_exact_chunk_and_data_section_crcs`(완성 파일 chunk 3개 CRC와 data section CRC를 독립 CRC로 대조) — 출력이 같은 성능 변경이라 Red가 성립하지 않으며, 패치 전후 모두 Pass. 상류 시험(패치본 vs 원본, 1.96.0): 결과 동일 — lib 130 Pass, 패키지에 없는 fixture 때문에 통합 시험 7개는 양쪽 모두 실패.
- **검증:** fmt·clippy 1.96.0/1.85.0 `--all-targets --all-features -D warnings` 0, rustdoc `-D warnings` 0, workspace 1.96.0/1.85.0 각 544 Pass(신규 1).
- **효과(tmpfs, P3 무제한 12 GiB, ⑫ 수정만 있는 빌드와 교차 2회):** raw 4 스트림 2.62·2.68 → 2.76·2.78 GB/s(+4~6%), 8 스트림 2.98·2.97 → 3.13·3.15 GB/s(+5%).
- **별건 — 보안 검사:** `cargo audit --deny unsound`가 **RUSTSEC-2026-0486**(rustix 1.1.4, xattr 함수 unsound, 2026-10-27 공지)로 실패한다. HEAD(`7b9f046`, 변경 전)에서도 같으므로 이번 변경과 무관하다. dot-logger는 xattr 함수를 쓰지 않는다(statvfs·affinity만). workspace 고정이 `=1.1.4`이고 1.1.6이 있다 — 고정 갱신은 Human 판단. `paste` 유지보수 경고(GAP-005)는 그대로다.
- **원자료:** `perf_runs/t5-2026-11-11/runs-ev068.jsonl`. SSD 쓰기 0.

<a id="ev-069"></a>
## EV-069 — rustix 1.1.4 → 1.1.6(RUSTSEC-2026-0486)

- **판정:** 로컬 **Pass**. `cargo audit --deny unsound` 실패 해소.
- **Human 결정(2026-11-11 「올려올려」):** workspace 고정을 같은 계열 수정판으로 올린다.
- **변경:** `Cargo.toml` `rustix = "=1.1.6"`, `Cargo.lock`은 rustix 버전·checksum만 바뀌었다(다른 패키지 변동 없음). dot-logger는 문제의 xattr 함수를 쓰지 않는다(statvfs·affinity만).
- **검증:** fmt·clippy 1.96.0/1.85.0 `--all-targets --all-features -D warnings` 0, rustdoc `-D warnings` 0, workspace 1.96.0/1.85.0 각 544 Pass, `scripts/check-feature-matrix.py` 1.96.0/1.85.0 각 17조합 Pass, `cargo audit --deny unsound`(cargo-audit 0.22.2) 취약점·unsound 0 — `paste` 유지보수 경고 1(GAP-005)만 남음.

<a id="ev-070"></a>
## EV-070 — TASK-023 RT 행: generic FIFO / PREEMPT_RT FIFO 제어 대조

- **판정:** 로컬 **Pass** — 두 커널 모두 control(FIFO 70, 10 ms 주기·500 µs 작업)·safety(FIFO 80, 200 µs 작업) deadline miss 0·skipped 0·다른 CPU 실행 0, off 3회와 P1·P3 logger on 모두. 요구 「추가 miss 0(off 대비)」 충족. 이 PC 합성 control의 결과이며 실제 앱 WCET·장기 결과가 아니다.
- **조건:** 같은 바이너리(`/data/build/.../perf_baseline`, 20:12 빌드, 이후 소스 변경 없음)·같은 스크립트 `scripts/run-perf-rt.sh` 기본값(60초·예열 10초·off 3회), 경로 `/home/lim8603/s3-data`(T500 `nvme1n1`), S = 1.544 GB/s, cgroup memory.max 8 GiB, governor powersave(변경 안 함), mlockall. generic `7.0.0-43-generic`(20:12~20:20, git `d6fc344` 이전 HEAD) / RT `7.0.0-38-realtime`(`/sys/kernel/realtime`=1·`CONFIG_PREEMPT_RT=y`, 20:42~20:50, git `98cadcc` clean). RT 커널 패치 수준이 generic보다 낮다(38 vs 43).
- **RT 부팅:** `rt-boot.sh once` → 데스크톱 inhibitor가 `reboot`를 거절(로그 기록) → 데스크톱 메뉴로 재시작. 첫 RT 부팅(20:30)은 Human이 모르고 GNOME에서 재시작해 측정 없이 generic으로 돌아갔고(커널 이상 없음, journal 확인), 두 번째 예약(20:38)으로 RT 부팅 후 부하가 load 1.0 아래로 내려간 뒤 측정. 전 과정 `perf_runs/rt-boot/boot.log`.

| 행 | 루프 | generic wake p50 / p99 / max | RT wake p50 / p99 / max | generic response p99 / max | RT response p99 / max |
|---|---|---|---|---|---|
| control off ×3 | control | <512 / <1024 µs / 0.99~1.37 ms | <512 / <1024 µs / 1.00~1.35 ms | <2048 µs / 2.27~2.33 ms | <2048 µs / 1.87~2.26 ms |
| control off ×3 | safety | <512 / <1024 µs / 0.89~1.37 ms | <512 / <1024 µs / 1.00~1.35 ms | <1024 µs / 1.19~1.68 ms | <2048 µs / 1.47~1.80 ms |
| P1 32×16 on | control | <16 / <64 µs / 108 µs | <8 / <32 µs / 25 µs | <2048 µs / 2.01 ms | <1024 µs / 1.20 ms |
| P1 32×16 on | safety | <16 / <64 µs / 132 µs | <8 / <16 µs / 19 µs | <512 µs / 760 µs | <512 µs / 321 µs |
| P3 정상 on | control | <64 / <256 µs / 732 µs | <64 / <128 µs / 576 µs | <2048 µs / 2.11 ms | <2048 µs / 1.68 ms |
| P3 정상 on | safety | <64 / <256 µs / 732 µs | <64 / <128 µs / 575 µs | <1024 µs / 1.01 ms | <1024 µs / 1.19 ms |

- **부하:** P1 25.41 / 25.39 MB/s, P3 940.7 / 941.6 MB/s(요구 926 MB/s + 소형 10만/s), 둘 다 거절 0·sync 기한 초과 없음(generic / RT).
- **유휴 cyclictest(진단, 1 ms 간격, P80, control·safety CPU):** generic 평균 4·5 µs / 최대 619·776 µs, RT 평균 4·4 µs / 최대 228·148 µs.
- **해석:** RT는 부하 중 꼬리를 줄였다(P1 wake 최대 108·132 → 25·19 µs, P3 732 → 576 µs). 유휴 off 행 wake는 두 커널 모두 256~511 µs 중앙·최대 약 1~1.4 ms로 같다 — 커널 선점이 아니라 10 ms 주기 유휴 사이 깊은 CPU idle 상태 복귀로 추정(부하 중에는 오히려 짧다, `/dev/cpu_dma_latency` 쓰기 권한 없음, powersave). 10 ms deadline 대비 response 최대 2.33 ms로 여유가 크다. 주기 응답을 더 줄여야 하면 C-state 제한·governor가 커널보다 먼저다(Human 판단, 미착수).
- **원자료:** `perf_runs/rt-generic-2026-11-11/`·`perf_runs/rt-rt-2026-11-11/`(`runs.jsonl`·`cyclictest.txt`·`calibration.json`·`progress.txt`·`device-writes.txt`). SSD 쓰기 T500 generic 70.4 GB + RT 약 70.5 GB(RT는 부팅 뒤 장치 누적, 상한).


<a id="ev-071"></a>
## EV-071 — TASK-028 S2 auto preset: calibrate·프로필·preset 반영·CLI, T500 정확도

- **판정:** 로컬 **Pass**. 정확도 수락(추정 지속 ≤ 1.2 × S3 S = 1.853 GB/s) 3회 모두 충족 — 최대 1.467 GB/s(S의 95%), 과대평가 없음.
- **Human 결정(2026-11-11):** 착수 질문 3건 모두 권고안 — 짧은 측정 + 보수 추정(순간 × 0.5, 수락 ≤ 1.2 × S), JSON, 흡수 시간·메모리·부하 경고([API §19.8](../03_design_artifacts/interface_contract.md#198-task-028-s2-auto-preset-계약--2026-11-11)).
- **변경(TDD):** core 선택 feature `calibrate`(`dep:serde_json`, 새 의존성 없음) — `calibrate::{Calibration, Profile, Host, Fact, WriteMeasurement, Stop, Estimate, CalibrateError, ProfileError}`. `Sizing::profile(&Profile)`(feature 조건), facade `PlanWarning`·`Plan::warnings`. CLI `dot-logger calibrate --directory --output [--write-limit --time-limit-ms --disk-reserve]`(기존 파일이면 측정 전 Conflict, 기본 제한 시간 = 측정 시간 + 120초). `scripts/check-feature-matrix.py`에 calibrate 단독·전체 조합 추가.
- **Red:** `tc_013_calibrate` 컴파일 실패 9건(모듈·`PlanWarning`·`Sizing::profile`·`Plan::warnings` 없음), CLI 시험 exit 2(`calibrate` 미지원).
- **시험:** F19·F20 10개(`tc_013_calibrate`), host 단위 2개(빈 root → Unavailable·RT 파일 없음 = false, CPU 목록 파싱), CLI 1개.
- **검증:** fmt, clippy 1.96.0/1.85.0 workspace `--all-targets --all-features`·core `--no-default-features` `-D warnings` 0, rustdoc `-D warnings` 0(기존 `output filename collision` 경고만, HEAD에서도 동일), workspace 1.96.0/1.85.0 각 559 Pass(HEAD 546 + 신규 13), `check-feature-matrix.py` 1.96.0/1.85.0 Pass(16조합 + calibrate 2조합). unsafe·동시성 변경 없음 → Miri 미실행.
- **T500 정확도(release CLI, 기본 4 GiB·15초·reserve 1 GiB, `/home/lim8603/s3-data` = `nvme1n1` ext4, generic 7.0.0-43, 2026-11-11 22:06:49~22:06:56):**

  | 회 | 4 GiB 시간 | 순간(Observed) | 추정 지속(Estimated) | S3 S 대비 | sync 최대 | 쓰기 호출 최대 | 흡수 |
  |---|---|---|---|---|---|---|---|
  | 1 | 2.76 s | 1.558 GB/s | 0.779 GB/s | 50% | 431 ms | 9.9 ms | 0.86 s(→ preset 1 s 유지) |
  | 2 | 1.46 s | 2.934 GB/s | 1.467 GB/s | 95% | 703 ms | 4.6 ms | 1.41 s |
  | 3 | 1.51 s | 2.849 GB/s | 1.424 GB/s | 92% | 750 ms | 2.8 ms | 1.50 s |

  세 회 모두 쓰기 한도로 정지, 측정 파일 없음. 1회차만 순간값이 절반 — 장치 상태 표류(EV-060·065와 같은 현상). 짧은 측정의 순간값은 최대 2.93 GB/s로 S의 1.9배라 지속값을 그대로 쓰면 90% 과대평가였다. 흡수는 sync 최대(1초분 dirty page flush)가 지배해 1.4~1.5 s로 preset 1 s보다 길어진다 — EV-065의 「290 ms 넘는 정체가 잦음」과 같은 방향.
- **한계:** 측정 시점 snapshot이며 보장이 아니다. ×0.5는 이 PC 1대의 S3 결과로만 확인했다(다른 장치는 미확인). 부하 경고는 preset을 쓰는 writer의 선언 부하만 본다(writer별 quota writer 제외).
- **원자료:** `perf_runs/calibrate-2026-11-11/`(`run{1,2,3}.json` 프로필, `.stdout.jsonl`, `device-writes.txt`). SSD 쓰기 T500 12.89 GB.
- **미시험:** 취소는 시작 전 취소만 시험했다. 측정 도중 취소(블록마다 확인, 정리 경로는 같은 `Probe` Drop)는 자동 시험이 없다.
- **Human 승인(2026-11-11 「승인」):** S2 구현·리뷰 포인트 4건(×0.5 근거 1대, 흡수가 sync 최대로 1.4~1.5배, 부하 경고는 preset writer만, CLI 기본 제한 시간)을 수락.

<a id="ev-072"></a>
## EV-072 — REV-053 조치: 완료 장부 훑기 단일 소유·비 Linux calibrate·core-only rustdoc

- **판정:** 로컬 **Pass**. RV-131~133 모두 수용·조치([REV-053](reviews/REV-053_COMPLETION_CALIBRATION_REVIEW.md)), Human 리뷰 대기. 커밋 `71e5a72`.
- **RV-131(P1) 변경:** `Completion::reconcile`에 진입 claim(`Registry.sweeping`, 비대기 CAS + Drop guard)을 두어 세대·잔여량·재훑기 표시·cursor를 한 호출만 갱신한다. 겹친 호출은 0을 반환한다(문서 계약 「최대 `limit`」 안). 새 abandonment 세대는 claim 밖에서도 `abandons`에 남아 다음 호출이 훑기를 시작한다. 제어 바이트 산식은 `size_of::<Registry>()`를 그대로 쓰므로 별도 변경이 없다. [API §19.7](../03_design_artifacts/interface_contract.md#197-task-023-s2d-조치-반영--2026-11-08).
- **RV-131 Red → Green:** 리뷰어 순서(window 2, A가 잔여량 저장 직전 정지 → seq3 재사용·버림 → B 정리 → A 재개)를 test-only thread-local hook + Barrier 2개로 고정한 `completion::tests::a_stale_sweep_cannot_erase_a_new_abandonment`. 수정 전 `got Err(CompletionCapacity)`, 수정 후 seq5 수락·Unknown 2건.
- **RV-132(P2) 변경:** 비 Linux `Host` 대체 값을 제네릭 `none<T>()`로 바꾸고 `parse_cpus`를 Linux 한정으로 묶었다. 측정 성공 시험(F19 4개·CLI 1개)은 Linux 한정, 비 Linux 대체 경로 시험 2개를 추가했다(`Io(Unsupported)`·파일 없음, CLI exit 4·기존 프로필 Conflict 유지).
- **RV-132 Red → Green:** `cargo +nightly-2026-10-26 check -Zbuild-std=std,panic_abort --target {x86_64-apple-darwin, x86_64-pc-windows-msvc} -p dot-logger --features calibrate,tracing-adapter --all-targets`(`RUSTFLAGS=-D warnings`) — 수정 전 E0308 8건(리뷰 수와 같음), 수정 후 두 타깃 모두 경고 0. 첫 수정 후 비 Linux 전용 `unused import: Stop`도 이 검사로 찾아 정리했다. **한계:** 타입 검사만 했고 실행은 하지 않았다. CLI 크레이트와 `remote`·`influxdb`·`compression-zstd`는 C 의존성(ring·zstd-sys)이 이 PC의 교차 컴파일러로 빌드되지 않아 교차 검사를 하지 못했다 — native CI(T3, GAP-004)에서 확인한다.
- **RV-133(P3) 변경:** `Sizing::absorb` 문서의 feature 조건 링크를 코드 표기로 바꿨다. CI `contracts` job에 core-only rustdoc 단계를 추가했다. `RUSTDOCFLAGS='-D warnings' cargo doc -p dot-logger --no-default-features --no-deps`: 수정 전 exit 101(`unresolved link to Self::profile`) → exit 0. all-features rustdoc도 exit 0.
- **회귀:** fmt Pass, clippy 1.96.0 workspace `--all-targets --all-features` `-D warnings` 0, workspace 테스트 1.96.0·1.85.0 각 **560 passed**(559 + 신규 1)·5 ignored(기존 외부 DB). Miri(`-Zmiri-strict-provenance -Zmiri-many-seeds=0..8`): `--lib completion::` 10개 × 8 seeds Pass, reconcile을 부르는 `tc_003_completion`·`tc_003_routing`·`tc_003_control`(15·19·22개) × 8 seeds Pass(32초). 비 Linux 신규 시험 2개는 Linux에서 제외되어 실행 횟수에 들지 않는다.
- **미실행:** 성능 측정(정리 경로 비용 변화는 겹치지 않을 때 CAS 1회·store 1회), native, `check-feature-matrix.py`(feature 경계 변경 없음).
- **Human 승인(2026-11-12 「승인」):** RV-131~133 조치와 리뷰 포인트 3건(겹친 호출 0 반환, 비 Linux CLI 교차 검사 T3 이월, 비 Linux calibrate CLI exit 4 유지)을 수락. REV-053 Closed.

<a id="ev-073"></a>
## EV-073 — TASK-029 S1·S2: 접점 표면 가드·레시피 L1~L3

- **판정:** 로컬 **Pass**. 커밋 `681acd7`. 2026-11-12 Human 「승인」.
- **Human 결정(2026-11-12):** 계수 단위 「이름 있는 항목」, 감지 도구 「rustdoc JSON + 스크립트」([API §20.1](../03_design_artifacts/interface_contract.md#201-human-결정--2026-11-12)), L1 개념 초과 해소 「`Shutdown::is_success()` 추가」([§20.3](../03_design_artifacts/interface_contract.md#203-s1s2-구현-반영--2026-11-12)).
- **Red:** ① 가드 첫 실행 — snapshot·레시피 없음으로 실패. ② 첫 L1 — 29줄·7개념(`> 20`·`> 6`) 실패. 줄은 rustfmt가 펼친 체인·struct literal·끝 주석 때문이었고, 표현을 줄여 20줄로 맞췄다. 개념 7은 API 추가로 해소. ③ L3 tracing +7(인자 폭 61 > 60으로 펼쳐짐) → `use tracing::Level`로 +3. ④ `Shutdown::is_success` 단언 추가 시 E0599 2건 → 구현 후 `tc_013_facade` 16 Pass. ⑤ 표면 가드가 `is_success` 추가를 차이로 탐지(이후 bless). 첫 diff 출력은 같은 줄이 다른 타입에 있으면 숨기는 버그가 있어 `difflib` unified diff로 고치고, 오래된 snapshot 사본으로 두 추가 줄이 보이는 것을 확인.
- **결과(현재):** facade 이름 있는 항목 30/60, snapshot 301줄. L1 20줄·6개념, L2 40줄·7개념(`capture::Importance` 포함), L3 tracing +3줄·7, L3 remote +5줄·7. 금지 항목 0. 네 레시피 모두 exit 0(L2 「1030 records synchronized」 = pose 1000 + 프레임 30, remote는 loopback 임의 port). 레시피 1회 실행 쓰기 합계 약 8 MB(tmpfs `TMPDIR`).
- **회귀:** fmt Pass, clippy 1.96.0·1.85.0 workspace `--all-targets --all-features` `-D warnings` 0(레시피 포함), workspace 테스트 1.96.0·1.85.0 각 560 passed·5 ignored, rustdoc core-only·all-features `-D warnings` 0. CI에 `integration-surface` job 추가(native 실행은 T3).
- **한계:** 줄 계수는 줄 단위 휴리스틱(최상위 `struct`/`enum`/`#[derive]`·`impl ... Record for` 블록 제외)이다. snapshot의 타입 표기는 rustdoc JSON을 그대로 옮긴 것이라 `crate::` 경로·`&Self` 표기가 섞인다. nightly rustdoc JSON에서만 나는 `redundant_explicit_links` 경고 1건(위치 미표시, `logger/mod.rs` 모듈 문서로 추정)은 stable rustdoc `-D warnings`에서 나지 않아 남겨 두었다. 레시피는 이 PC(Linux)에서만 실행했다.

<a id="ev-074"></a>
## EV-074 — TASK-029 S3: quickstart·README 축소·계약 상세 rustdoc 이동

- **판정:** 로컬 **Pass**. 커밋 `a2f0dce`. 2026-11-12 Human 「승인」.
- **변경:** README 250 → 136줄(한국어). 빠른 시작(L1 레시피 전문)·레시피 표(한도·현재 값)·두 계층 안내·feature·다른 예제·개발 명령·검증 범위만 남겼다. 모듈별 계약 문단(설정·수집·분배·sync/종료·storage 단일 파일/회전·보존/복구·운영 계측/리포트/capacity·InfluxDB write/query/routed·tracing 입력·UPS 긴급 저장)은 해당 모듈 rustdoc에 영문으로 옮겼다(코드 주석 영문 규칙, 11개 파일 +224줄). crate 문서에 두 계층·quickstart·레시피 표·feature 표를 추가했다. quickstart는 `include_str!`로 L1 레시피 파일을 `no_run` doctest로 넣어 항상 컴파일된다. 가드는 README 블록(`<!-- recipe:l1_file.rs -->`)이 레시피 파일과 같은지 확인한다.
- **확인:** README 블록을 한 글자 바꾸면 가드 FAIL(「README.md block differs」), 되돌리면 Pass. README 상대 링크 12개 대상 존재. 옛 README 앵커를 참조하는 문서 없음. CLI 명령 이름은 `args.rs` 실제 목록과 대조(「점검」 표기를 실제 명령 이름으로 정정).
- **회귀:** fmt Pass, clippy 1.96.0 `-D warnings` 0, workspace 테스트 1.96.0·1.85.0 각 561 passed(560 + quickstart doctest)·5 ignored, rustdoc core-only·all-features `-D warnings` 0(기존 `output filename collision` 경고만), 가드 Pass.
- **한계:** 옮긴 문서는 기존 한국어 README 서술을 번역·정리한 것이며 계약 의미를 새로 정하지 않았다. 계약 원문 기준은 계속 `interface_contract.md`다.

<a id="ev-075"></a>
## EV-075 — TASK-029 S4: dot-probe 형태 facade 예제·support 감소 기록

- **판정:** 로컬 **Pass**. 커밋 `975858a`. TASK-029 S1~S4 로컬 완료, 2026-11-12 Human 「승인」.
- **Human 결정(2026-11-12 「facade 예제 추가 + 기존 유지」):** `dot_probe_pipeline`의 InfluxDB 경로·설정 변경 전후 비교는 facade에 경로가 없어 통째로 옮기지 않는다. facade만 쓰는 dot-probe 형태 예제를 추가하고 pipeline은 고급 경로 참고 예제로 유지한다. DB·설정 변경의 facade 편입은 TASK-026(실제 적용)에서 필요성을 보고 판단한다. `dot_probe_tail`(클라이언트 화면 구독 경계)·`dot_probe_bridge`·`dot_probe_check`(제품 진단 모듈 재사용, support 4줄)는 소비처 배선 support가 없어 대상이 아니다.
- **변경:** `examples/dot_probe_facade.rs`(`dot-logger` 예제, feature `remote`·`tracing-adapter`). tracing 로그·1 kHz 관절 상태(사용자 `Record`, 48 B)·30 Hz 256 KiB 카메라 프레임(raw loan)을 파일로 기록하고 loopback gRPC 서버를 연다(`dot-logger tail`로 구독 가능). writer별 거절 수를 세고 종료 보고와 `Shutdown::is_success()`로 판정한다. README 예제 표에 추가.
- **실행:** exit 0, 「synchronized 2062 records; rejected control 0, camera 0」(관절 2000 + 프레임 60 + 로그 2), 파일 1개 16 MB(tmpfs `TMPDIR`, 실행 뒤 삭제), 약 2초.
- **줄 수(§18.6 계수 규칙, 가드와 같은 함수):** facade 예제 68줄(원문 107줄)·support 0줄. `dot_probe_pipeline` 예제 37줄 + support 889줄(원문 996줄, 2026-11-04 기준값 「약 1,000줄」). **범위가 같지 않다:** pipeline은 InfluxDB route·설정 변경 전후 비교·파일/DB 결과 검증 보고까지 포함하고, facade 예제는 파일·로그·raw·원격 구독 경로만 다룬다. 금지 항목(support·`unsafe`·사용자 수명·`thread::scope`·메모리 분할) 0.
- **회귀:** fmt Pass, clippy 1.96.0·1.85.0 workspace `--all-targets --all-features` `-D warnings` 0, workspace 테스트 1.96.0·1.85.0 각 561 passed·5 ignored, 가드 Pass.
- **한계:** 구독 쪽 수신 확인은 예제에 넣지 않았다(클라이언트 구독은 async runtime·구독 예산이 필요하고 viewer는 MS-009 TASK-031 범위). 원격 copy 경로 자체는 TC-013 F13(EV-050)이 검증한다.

<a id="ev-076"></a>
## EV-076 — REV-054 조치: 표면 snapshot 계약 조건·레시피 개념 import 해석

- **판정:** 로컬 **Pass**. RV-134·135 모두 수용·조치([REV-054](reviews/REV-054_INTEGRATION_GUARD_REVIEW.md)). 2026-11-12 Human 「승인」 → REV-054 Closed. 커밋 `a536486`. 제품 Rust 코드 변경 없음(가드 스크립트·snapshot·CI만).
- **Red:** 새 자가 시험 `scripts/test_check_integration_surface.py` 18개 중 17개 실패·오류 — 최소 crate(고정 `nightly-2026-10-26` rustdoc JSON) 계약 변경 10종(상위 제약 `'static`, 연관 상수 `u64→u32`, 연관 타입 제약, 기본 구현 제거, impl 제약·where·대상 타입, 고유 impl 제약, 비공개 필드 추가, type alias 대상)이 모두 같은 snapshot. 본문만 변경은 동일(의도대로 Pass). 개념 시험은 별칭·`self as` import를 「cannot resolve」로 처리하고 모듈 import 변이본을 0개념으로 계산.
- **변경:** API §20.4 참조. snapshot 301 → 314줄 — 추가 줄은 `Channel<T>` 고유 impl 머리줄 2개·비공개 필드 표시 11개, 바뀐 줄은 trait impl의 `for 대상`·제약 표기와 `const SCHEMA: Schema`. 제품 API 자체의 변화가 아니라 표기 확장이며 이름 있는 항목 30/60은 그대로다.
- **Green:** 자가 시험 18/18 OK(약 2초). 리뷰어 제품 JSON 변이(`Record` bounds에 `'static`, `Copy for Channel`에 `where T: 'static`) 차이 감지 True. 전체 가드 `python3 scripts/check-integration-surface.py` Pass — 30항목·314줄, L1 20줄/6개념·L2 40줄/7개념·L3 tracing +3/7·remote +5/7(계수 불변), 레시피 4개 실행 exit 0, README 일치. CI `integration-surface` job에 자가 시험 단계 추가.
- **미실행:** cargo fmt/clippy/test·Miri — Rust 소스 변경이 없어 반복하지 않았다(직전 REV-054 리뷰 실행 561 Pass 유지). CI job 원격 실행은 T3(native).
- **한계:** 개념 계수는 정규식 기반 경로 해석이다. 지역 `mod`·매크로 생성 경로·문자 리터럴 `'"'`은 해석하지 않으며(레시피 금지 항목·관례상 없음), 지역 변수가 binding 이름과 같아도 `::` 경로만 보므로 영향이 없다. snapshot은 rustdoc JSON format 61에 묶여 있고, 새 항목 종류는 실패로 드러난다. 상수 기본값·discriminant·`#[must_use]` 등 동작 의미 속성은 여전히 snapshot에 넣지 않았다.
- **Human 승인(2026-11-12 「승인」):** 조치와 리뷰 포인트 4건(snapshot 301→314줄 표기 확장, 범위 밖 추가 표기, 레시피 glob import 금지, 정규식 경로 해석 한계)을 수락.

<a id="ev-077"></a>
## EV-077 — TASK-030 S1: 표준 MCAP export·facade schema descriptor

- **판정:** 로컬 **Pass**(GUI 도구 판독 제외). 커밋 `3cbd1b2`. Human 리뷰 대기.
- **Human 결정(2026-11-12):** 착수 4건 + 구현 중 발견 2건(facade descriptor 경로 없음 → `Schema::descriptor`, 타입 이름 → `payload_schema_name` 채널 metadata) 모두 권고안. [API §21.1](../03_design_artifacts/interface_contract.md#211-human-결정--2026-11-12).
- **Red:** `tc_014_standard`·`fault_storage` 컴파일 실패 4종(`storage::standard` 없음, `PayloadSchema.name` 없음, `Schema::descriptor` 없음). CLI 시험 `export --standard` → exit 2(`invalid_input`). 구현 후 f5는 chunk 한도 초과를 「truncated」로 분류해 실패 → `ChunkTooLarge`·`ChunkBufferTooLarge`를 `RecordTooLarge`로 매핑해 Green.
- **변경:** [API §21.2](../03_design_artifacts/interface_contract.md#212-s1-구현-반영--2026-11-12). 새 `storage/standard.rs`·`record_meta.proto`/`.bin`, `PayloadSchema.name`·writer metadata·복구 검증, facade `Schema::descriptor`·`payload_schema()`·예산 계수, CLI `export --standard`, README CLI 목록. 표면 snapshot +1줄(`const fn descriptor(..)`), 이름 있는 항목 30/60 그대로, 레시피 계수 불변.
- **시험:** `tc_014_standard` F1~F6 — ① facade 파일(protobuf `test.Pose` + descriptor 없는 `vendor-blob`) export: 사용자 채널 schema 이름·encoding·descriptor 원문, payload 원문, `sequence` 하위 32비트, `log_time`=`publish_time`=real, 메타 110건 필드를 테스트 쪽 독립 prost 정의로 대조, descriptor 없는 채널 schemaless ② 2/3에서 자른 1 MB 파일 → 검증된 앞부분만·`truncated` 보고 ③ 일반 MCAP 거절 ④ 메타 topic 충돌 거절 ⑤ 한도 초과 거절 ⑥ 취소. `fault_storage` 복구 시험에 `name` 추가(복구 수락). CLI 1개(새 파일·덮어쓰기 거절 exit 3·비 dot-logger exit 2 후 출력 없음·`--standard` 필수).
- **독립 판독(저장소 밖):** facade 임시 예제(실행 뒤 삭제)로 기록 → release 아닌 dev CLI `export --standard` exit 0. ① MCAP 명세만으로 짠 stdlib Python 판독기(vendor `mcap` crate와 별개 코드): magic·header profile `''`·schema 2개·채널 2개·메시지 10건·chunk CRC 일치. ② 파일에서 꺼낸 schema 바이트 = `pose.fds`, `protoc 3.21.12 --decode=test.Pose`가 payload를 x 0.5/y -0, x 1.5/y -1로 디코딩, `--decode=dot_logger.RecordMeta`가 channel 2·sequence·mono·real(=log_time)·revision·level 디코딩.
- **회귀:** fmt Pass, clippy 1.96.0·1.85.0 workspace `--all-targets --all-features` `-D warnings` 0, core-only clippy 0, workspace 테스트 1.96.0·1.85.0 각 **568 passed**(561 + 신규 7)·5 ignored, rustdoc all-features·core-only `-D warnings` 0(기존 `output filename collision` 경고만), 표면 가드 Pass(자가 시험 포함 bless 1줄).
- **미실행:** Foxglove/Lichtblick GUI 판독(이 세션에 GUI 없음), 공식 `mcap` Python 라이브러리 대조(이 PC에 pip 없음, 시스템 패키지 설치는 하지 않음), `check-feature-matrix.py`(feature 경계 변경 없음 — `standard`는 core), 큰 파일 export 시간·메모리 측정, native(T3). Miri — unsafe·동시성 변경 없음.
- **한계:** 출력은 무압축이다. 여러 segment는 파일마다 따로 export한다(병합 없음). real 시각이 뒤로 가면 표준 도구의 `log_time` 정렬이 기록 순서와 달라진다(메타 `mono`로 복원). ~~descriptor 없는 채널과 protobuf 외 encoding은 표준 도구에서 raw bytes로 보인다.~~ **2026-11-13 정정:** 확인 없이 쓴 예측이었고 틀렸다. Foxglove는 모르는 message encoding(`vendor-blob`)을 raw bytes로 보여 주지 않고 해당 토픽만 `Unsupported encoding` 오류로 표시한다(Human 판독). 나머지 토픽 판독과 처리 방식 결정은 TASK-030 S1 리뷰에서 기록한다. **2026-11-15:** 처리 방식 Human 「권고대로」 — 원문·encoding 유지, 한계를 API §21.2·[TASK-030](../04_implementation/tasks/TASK-030.md)에 기록. CLI summary `records:0`은 결함 아님 — 공통 summary `records`가 출력한 `record` 줄 수라 export는 항상 0(`Output::finish`), CLI README에 의미 추가. 판독 파일은 같은 절차로 재생성(pose 300·blob 10, export `messages: 310`). **Foxglove 판독(Human, 2026-11-15):** `robot/pose` `test.Pose` 300건·`.x`/`.y` float32, `_dot_logger/meta` `dot_logger.RecordMeta` 310건·전 필드(source 하위 포함) 인식, `robot/blob`만 `Unsupported encoding`(수락한 한계). S1 Done. Lichtblick·공식 Python `mcap` 대조는 미실행.

<a id="ev-078"></a>
## EV-078 — 2026-11-13 완료 기준 변경: 커버리지 기준선·공백 시험 2건·Task 전수 판정

- **판정:** 로컬 **Pass**. Human 결정(2026-11-13): 「실사용처 테스트는 마지막에 진행은 하겠지만, 일정 판단에 두지 말고, 일정 판단은 유닛테스트 케이스 커버리지, 실제 로깅 사용 사례 조사 등을 통해서 마무리」·「바뀐 기준으로 TASK도 완료처리 할 껀 완료처리하고 전수 갱신」·「커버리지 도구는 필요한건 알아서 설치」. 기준은 [quality_gate](quality_gate.md#2026-11-13-taskms-완료-기준-변경--human-결정).
- **도구:** rustup component `llvm-tools`(toolchain 1.96.0, LLVM 22.1.2), `cargo-llvm-cov 0.9.1`(`cargo install --locked`, 사용자 `~/.cargo/bin`). 전역 rustup default는 바꾸지 않았다.
- **커버리지 기준선:** `cargo llvm-cov --workspace --all-features` — 시험 546 passed·0 failed(doctest 제외, `#[ignore]` 5개 미실행). 라인 **91.15%**(18,826 / 미실행 1,667), 함수 90.92%(1,796 / 163), 리전 88.27%(28,005 / 3,284). 85% 미만 파일의 미실행 줄을 직접 보고 분류했다 — [TASK-033](../04_implementation/tasks/TASK-033.md#커버리지-기준선과-공백-분류--s1-2026-11-13). 요약: `Display`·`Debug`·const fn 같은 비동작 줄이 다수이고, 실제 동작 공백은 CLI remote `blob`·`completion`·`replay` 명령과 blob payload 출력, facade `Skipped`(설정 변경 뒤), client `diagnostics/bridge.rs`의 검증·취소 분기다.
- **공백 시험 추가(Red는 변이로 확인):** ① `tc_013_facade::f8_channel_from_another_logger_is_rejected_and_never_stored` — 세션 검사를 끈 변이에서 실패. ② `tc_013_calibrate::f19_cancellation_during_measurement_stops_and_removes_the_probe` — TASK-028의 「측정 도중 취소」 잔여. 루프 취소 검사를 끈 변이에서 `Ok(Profile)`(512 MiB, tmpfs)로 실패. 두 변이 모두 원복했고 `git diff`로 제품 코드 무변경을 확인했다.
- **회귀:** fmt Pass, clippy 1.96.0·1.85.0 workspace `--all-targets --all-features -D warnings` 0, workspace 테스트 1.96.0·1.85.0 각 **570 passed**(568 + 신규 2)·0 failed·5 ignored.
- **Task 전수 판정:** Done 22건(TASK-004~017·019~023·027~029). 잔여 소유처는 native·다른 OS → TASK-024(T3, GAP-004), 실사용처 → TASK-026(MS-007로 이동, 마지막 단계), P4·P5·원격 포화 회복(RV-049) → 이월 T7, S3d → T4. 신규 TASK-033(사용 사례 조사·커버리지 판정). MS-002~006·008 Done.
- **미실행/한계:** 커버리지에는 doctest·`#[ignore]` 성능 시험·examples 실행이 들어가지 않는다. 분기(branch) 커버리지는 nightly 전용이라 재지 않았다. 미분류 파일 6개는 TASK-033 S3에서 분류한다. native·장기·실사용처 시험은 계속 Not Run이다.

<a id="ev-079"></a>
## EV-079 — TASK-033 S2·S3: 사용 사례 조사, UC↔TC 대응, 공백 시험, 작은 ring 결함 수정

- **판정:** 로컬 **Pass**. S3 기능 공백 4건은 Human 결정 대기([TASK-033](../04_implementation/tasks/TASK-033.md#human-결정-요청--s3-기능-공백-2026-11-15)).
- **S2:** 12개 시스템의 1차 출처에서 UC 31개(비공개 원시 근거: `imported_context/research_2026-11-15_logging_use_cases.md`)를 정리했다. 핵심 2건은 원본 소스를 다시 읽어 일치를 확인했다.
- **S3 대응:** 대응 9, 일부 19, 기능 없음 3(UC-18·23·29). 「일부」 중 5개는 core에는 있지만 facade에 노출되지 않은 경우다. 핵심 주장 3건(파일 안 손실 기록 없음, facade `max_events: 0`, `.compression(None)`)은 코드에서 직접 확인했다. S1 분류 정정: facade `Logged::Skipped`는 시험 공백이 아니라 도달할 수 없는 경로다.
- **공백 시험:** 16개 신규, 1개 확장. 구현이 이미 있어서 Red는 시험마다 제품 코드 변이로 확인했고 모두 원복했다. 목록과 변이는 TASK-033 「S3 공백 시험 추가」에 있다.
- **결함 수정:** facade `Retention::ring`이 8~16 MiB 미만이면 시작 뒤 회전할 수 없어 기록 대부분이 실패했다. Pose 30,000건 중 `failed=26743`이었고, 16 MiB부터는 0이다. 수정 후에는 2 × segment 미만을 시작 전에 `StartError::Retention`으로 거절한다. Red는 수정 전 15 MiB ring이 시작되는 것으로 확인했다(`f24`).
- **회귀(1.96.0·1.85.0):**
  - fmt Pass. clippy workspace `--all-targets --all-features --locked -D warnings` 0.
  - workspace 테스트 각 **586 passed**(570 + 16)·0 failed·5 ignored.
  - rustdoc all-features·core-only `-D warnings` Pass.
  - 표면 가드 자가 시험 Pass, NFR-008 integration guard Pass(공개 시그니처 변경 없음).
- **커버리지:** S3 시작 전 라인 91.17%(18,826 / 미실행 1,662). S3 종료 재측정 라인 **92.40%**(18,284 / 1,389)·함수 92.08%·리전 89.50%, 시험 565 passed(doctest·ignore 제외). 같은 범위(옮긴 client `diagnostics` 597줄 제외) 비교로는 91.73% → 92.40%.
- **후속(같은 날):** 결정 반영 — client `diagnostics`를 `examples/support/dot_probe`로 이동(`3a554ac`): clippy 1.96/1.85, feature matrix 16조합, 영향 시험 Pass. CLI query 플래그 시험 추가(`8703459`): 채널 무시·real→mono 변이로 Red 확인. 정정: facade 무할당(UC-01)은 `tests/rt-allocation`에 이미 있었고, facade 제한 시간 대기(UC-02)는 core와 같은 경로였다.
- **미실행:** `check-feature-matrix.py`(feature 경계 변경 없음), Miri(unsafe·동시성 변경 없음), native(T3).
- **쓰기량:** 시험 데이터는 /tmp(tmpfs) MiB 단위다. ring 재현 probe는 크기 5개로 각 약 4 MiB였고 실행 뒤 삭제했다.

<a id="ev-080"></a>
## EV-080 — TASK-033 S4: 경미 분기 시험과 목표치 1~3 충족

- **판정:** 로컬 **Pass**. Human 승인 목표치(2026-11-15, [quality_gate](quality_gate.md#2026-11-13-taskms-완료-기준-변경--human-결정)) 기준 1~3 충족. 기준 4(TASK-034·035 뒤 재측정)는 남았다.
- **변경:** 시험 22개 신규·3개 확장(core 8, CLI 14+3). 제품 코드 변경 없음. 변이로 Red를 확인했고 원복했다. 목록과 사유는 [TASK-033 「S4 경미 분기 처리」](../04_implementation/tasks/TASK-033.md#s4-경미-분기-처리--2026-11-15).
- **회귀(1.96.0·1.85.0):** fmt Pass, clippy workspace `--all-targets --all-features --locked -D warnings` 0, 테스트 각 **611 passed**·0 failed·5 ignored, rustdoc Pass, NFR-008 guard Pass.
- **커버리지:** 라인 **93.56%**(미실행 1,178)·함수 92.93%·리전 90.88%. 라인 85% 미만 파일 6개는 모두 비동작·도달 불가(TASK-034)·OS 결함 주입 필요로 분류했다.
- **미실행:** Miri(unsafe 변경 없음), native(T3).

<a id="ev-081"></a>
## EV-081 — TASK-034 S2·S3: facade 중요도·시작 시 level·이벤트 보존

- **판정:** 로컬 **Pass**. Human 결과 확인 대기. ① 실행 중 변경은 TASK-030 S2 저장 ADR 뒤로 미뤘다(API §22.8, 로컬 WIP 브랜치 `36c1724`).
- **커밋:**
  - `a543432` ③ 중요도: `Channel::important`·`ChannelOptions::important_from`·`WriterQuota::important`·`PlanWarning::NoImportantReserve`·`Level` 재수출
  - `67fa480` 시작 시 level: `ChannelOptions::minimum`
  - `fa72a1a` ② 이벤트 보존: `Retention::events(EventWindow)`·`Logger::{mark_event, release_event}`·`EventMark`·`EventError`, README 절
- **Red:** f25~f36. 신규 API라 시험을 먼저 써서 컴파일 실패를 확인했다(E0432·E0599). 그 뒤 구현을 일부러 깨는 변이로 단언 실패도 확인했다(예: 중요 예약 미전달 → f28이 20/20 실패, core 보호 생략 → f32~f34 실패, 실패 mark rollback 생략 → f34 실패).
- **결정성:**
  - f28 포화 시험: core completion runway가 예약분을 보장해서 타이밍에 기대지 않는다. 20회 반복 모두 Pass.
  - 이벤트 시험: `try_log_at`으로 창 안 시각을 지정하고 주기 sync 두 번을 기다린다. 5회 반복 모두 Pass.
- **회귀(1.96.0·1.85.0):**
  - fmt Pass. clippy workspace `-D warnings` 0.
  - workspace 테스트 각 **625 passed**·0 failed.
  - rustdoc Pass. feature matrix 16조합 Pass. rt-allocation 18 Pass(`.important()` 포함).
  - NFR-008 guard Pass: 이름 있는 항목 **34/60**, 레시피 L1 20줄·6개념 / L2 40·7 / L3 +3·+5로 변화 없음.
- **쓰기량:** 이벤트 시험 약 45 MiB, /tmp(tmpfs).
- **미실행:** Miri(unsafe·원자 순서 변경 없음), native(T3).

<a id="ev-082"></a>

## EV-082 — REV-055 RV-136~140: export·이벤트 실패 경로 보강

- **판정:** 로컬 **Pass**(2026-11-16). RV-136~140 전부 수용·조치·위임 수락, REV-055 **Closed**. 새 저장 형식·TASK-034 실행 중 변경·native 범위 승격 없음.
- **대상:** 기준 `c34df94`, 조치 소스 `3e6dcb5`. TASK-030 S1·TASK-034 S2c 후속. Ubuntu PC / Linux `7.0.0-43-generic` x86_64, `rustc 1.96.0 (ac68faa20)`·MSRV `1.85.0 (4d91de4e4)`. 제품 RT 경로·unsafe·원자 순서 변경 없음.
- **수정:**
  - RV-136: vendor `LinearReader`의 무압축 chunk 내부 길이/짧은 header/크기 불일치 방어, CRC 0도 완전한 chunk를 한도 내 선로드·레코드 파싱한 뒤 반출. 압축·해제 크기 상한. CLI `ExportCleanup`은 실패·취소·unwind에서 생성 출력을 정리하고 성공 때 해제.
  - RV-137: 모든 출력에 전송·성공 전송 수만큼 응답 수거, rollback은 worker 실패 flag를 우회해 살아 있는 출력까지 전달. timeout/disconnect에도 `worse` 우선순위 유지. 실패 배출 진입 시 marks·대기 reply 제거.
  - RV-138: 새 mark와 주기 batch 쓰기 전에 만료 정리. turn 시각 공유로 시간 역전 방지.
  - RV-139: descriptor의 Envelope 참조/빈 이름/단독 이름 거절, 재등장 Channel 전체 일치 확인.
  - RV-140: `SegmentLog`의 schema.name capacity 정리를 `SegmentWriter`와 정렬. 모든 export 오류의 출력 폐기·metadata map 합계 상한 한계를 명시.
- **Red→Green:** 신규 **14개**(standard f13~f18 6개, facade f37 1개, logger 내부 5개, CLI unit 1개·통합 1개). 수정 전 standard 5개·logger 응답/rollback 3개 실패를 확인했다. host 만료 순서·실패 배출·mark 진입 만료·CLI 가드 생략 변이 4개도 의도한 assertion Red를 확인하고 원복했다. 손상 chunk 시험은 CRC 0/비영 × body 오류/길이 초과/짧은 header/물리적 잘림 8조건에서 앞의 완전한 chunk 1개만 반출하는지 확인한다. f18은 zstd CRC 유무 왕복과 해제 크기 상한을 확인한다.
- **회귀 명령·결과(1.96.0·1.85.0):**
  - `cargo +<version> test --workspace --all-features --locked`: 각 **639 passed·0 failed·5 ignored**(외부 DB 시험). RT allocator 19개 포함.
  - `cargo +1.96.0 fmt --all --check`, vendor reader 별도 `rustfmt --check`: Pass.
  - `cargo +<version> clippy --workspace --all-targets --all-features --locked -- -D warnings`: 두 버전 Pass.
  - `RUSTDOCFLAGS='-D warnings' cargo +<version> doc --workspace --all-features --no-deps --locked` 및 `doc -p dot-logger --no-default-features --no-deps --locked`: 두 버전 Pass.
  - `python3 scripts/check-feature-matrix.py --toolchain <version>`: 두 버전 각각 16 feature 조합 + calibrate 단독/전체(18구성) + 독립 consumer/allocator·예제 Pass.
  - `python3 scripts/test_check_integration_surface.py`: 18개 Pass. `python3 scripts/check-integration-surface.py`: Pass, facade 이름 있는 항목 **34/60**, L1~L3 레시피 계수·README 일치, 공개 표면 변경 없음.
- **vendor 검증:** cached crates.io 전체 `mcap` 패키지에 현 vendor `src/`를 덮고 `cargo +1.96.0 test --offline --lib --all-features`: **131 Pass**. 저장소 vendor manifest에 없는 dev 의존/fixture를 제품에 추가하지 않았다. 상류 통합 fixture 미포함 이슈는 기존 EV-068과 같고 이번에는 lib만 실행했다.
- **F-11 소비자:** 정상 descriptor·schemaless·summary 반복·손상/잘림/CRC 0·한도 경계 export → tc_014_standard; CLI 신규 파일/충돌/실패 정리·손상 chunk/불일치 summary → CLI 통합 및 Drop 가드 unit; 이벤트 다중 출력/worker 실패/queued reply·만료/회전 → logger 내부·facade f32~f37; core 보존/복구·조회/재생 → tc_005_retention·fault_storage·tc_006_query/replay. 모두 위 workspace 회귀의 실제 파일·라우팅 경로로 확인했다.
- **미실행·한계:** native/다른 OS(T3, TASK-024), 장기(TASK-024), 실앱(TASK-026)은 기존 이월. Miri는 unsafe·원자 순서 변경이 없어 이번에 재실행하지 않음. GUI·대용량 export 시간/최대 메모리는 TASK-030의 기존 미실행 범위. CRC 0은 checksum 없이 구조만 검증한다. 누적 metadata map의 새 합계 예산은 추가하지 않았다. 커버리지는 이번에 재측정하지 않았으며 EV-080의 93.56%는 TASK-034 이전 수치다. Task/MS Done·Gate4/5 승격 근거로 대신하지 않는다.

<a id="ev-083"></a>
### EV-083 — TASK-030 S2 A native 단일 형식 전환

- **판정:** 로컬 **Pass** / 2026-11-16. A 구현·회귀·위임 수락 완료, REV-056 **Closed**. TASK-030 S2 전체 Done은 아니다. A native writer/reader·같은 revision query/recovery·구형 경로 정리 범위다. REV-056 개발 자가검토.
- **대상:** 기준 `8fa742d`, 제품 소스 `ecc00e0`. Ubuntu PC / Linux `7.0.0-43-generic` x86_64, 개발 Rust 1.96.0·MSRV 1.85.0 고정. RT 수집·unsafe·원자 순서·vendor·dependency 변경 없음.
- **구현:** profile `dot-logger/standard/1`, 원문 payload/user schema + 같은 chunk의 인접 RecordMeta pair. dot_logger.file에 session/revision/target/실제 log sequence/producer·channel 수와 loss unavailable. native borrowed reader, query 직접 payload offset, 공통 chunk 선검증·recover 재작성, 사용자당 물리 Message index 예약64→128B. Envelope codec/proto/FDS/golden 및 S1 converter/API/CLI 삭제, 구형 판독·선택 API·wrapper 없음. 기록·보존·복구·조회·재생·성능/UPS·client pipeline 소비 경로를 전환했다.
- **TDD/회귀 보강:**
  - 첫 TC-015 2개가 수정 전 profile `dot-logger/1`·chunk당 Message 1건으로 assertion Red → native 쓰기 후 Green.
  - RV-141: 파일 producer 수가 usize::MAX이고 caller bound도 클 때 `capacity overflow` 패닉 재현 → Vec 할당 전에 isize byte 폭 거절 → Green.
  - RV-142: file channel 두 개의 product ID 중복을 통과시키는 파일 재현 → writer/reader가 등록 제약을 공유하도록 수정 → Green.
  - RV-143: 물리 index 예약을 늘렸지만 RetentionConfig 생성 최소 한도가 구형1088B로 남아 첫 append가 빈 파일 회전과 예산 초과를 만들 수 있었다. 1151B(새 최소1152B−1) 생성 거절 시험에서 Red → 공통 native 최소값으로 검사 → Green.
  - RV-144: dot_logger.file의8개 고정 필드인데 generic MCAP map 임시 할당 전 자체 크기 제한이 없었다. 긴 숫자 표현을 수락하는 Red를 확인하고 body≤1KiB·최대8개 borrowed key/value로 파싱한다. schema/channel의 조작된 u32 길이를 먼저 borrowed Fields로 검사해 file-controlled 대용량 할당을 막는다. 다량 unknown map key의 임시 메모리도 고정 제어 예약 안에 제한한다.
  - TC-015 총11개: independent MCAP 물리 payload/인접성·oversize pair 분리 금지·두 번째 물리 쓰기 실패에서 Written/safe offset 비노출·Drop 무IO, 같은 low32 sequence/시각의 다른 producer·전체 u64/importance/source, borrowed payload/파일 identity, caller limits/구형 profile, 마지막 pair의 metadata channel/seq/log/publish/참조 손상(비영 CRC 재계산), zero CRC/불일치/누락 pair/잘린 suffix, extreme length·producer sequence 역전, root duplicate/1KiB 고정 크기/할당 폭, 예약 topic/schema·중복 product channel.
  - TC-014 native facade 2개: user `test.Pose`를 독립 prost 모델로 100건 기대값과 디코딩 대조, schemaless blob10건 원문, FDS/encoding, 메타 전 필드·중요도/source 보존. 보존/복구·query/blob/replay·완료 Busy/expiry·DB/file·facade event·tracing·remote 등 기존 통합 시험은 새 판독으로 유지.
  - 전체 개수 639 → 630: 구형 전용23개(Envelope2·export core16·CLI4·cleanup unit1) 제거, native11·보존 최소예산1·미지원 export CLI1·일반 terminal summary cap unit1 추가/이관. 기능 자체를 제거한 converter의 보안 시험은 이력(EV-082)이며 새 경로 성공으로 재사용하지 않는다. 원본 snapshot/recipe 표면을 바꾸지 않았다. 마지막 인덱스 최소값 수정과 IO 실패 시험 보강 뒤 두 Rust workspace/clippy/docs/18구성을 최종 재실행해 모두 Pass.
- **최종 검증 명령·결과(모두 Pass):**
  - `cargo +<1.96.0|1.85.0> test --workspace --all-features --locked`: 각 **630** passed·0 failed·5 ignored(외부 DB), RT allocator19 포함.
  - `cargo +1.96.0 fmt --all --check`, 두 Rust `clippy --workspace --all-targets --all-features --locked -- -D warnings`, `RUSTDOCFLAGS='-D warnings' cargo +<version> doc --workspace --all-features --no-deps --locked` 및 core-only rustdoc. workspace doc는 Cargo의 lib/bin 동일 출력명 충돌로 첫 병렬 실행이 IO 오류였으며 `--jobs 1` 직렬 재실행 Pass(Cargo 경고에 명시된 issue6313, 제품 소스 변경 없음).
  - `python3 scripts/check-feature-matrix.py --toolchain <version>`: 각16 feature 조합 + calibrate 단독/전체(18구성), 독립 consumer/RT allocator·예제.
  - 전체 feature matrix는 두 Rust 각18구성 Pass다. 이후 마지막 Metadata 크기·borrowed 길이 검사를 보강한 최종 소스에서 두 Rust workspace/clippy/docs와 TC-015(11개)를 각각18구성 모두 재실행해 Pass. 이 마지막 변경은 read.rs와 해당 시험뿐이며 feature별 분기는 없다.
  - `python3 scripts/test_check_integration_surface.py`, `python3 scripts/check-integration-surface.py`: self-test18 Pass, facade34/60·표면 snapshot·L1~L3 레시피 Pass. 제품 소스/fixture160개 SHA-256이 최종 검증 시작/종료에서 동일하다. 저장소 PRIVATE를 gh로 확인해 T3 미도래, 게시 커밋은 [skip ci]로 native CI를 실행하지 않는다.
- **자가검토/한계:** native product metadata/descriptor는 고정 예약, caller metadata는 max_metadata_bytes로 분리, 입력 prefix와 u16 channel 수로 제한된 NativeReader 등록과 명시 producer bound를 문서화했다. loss는 모든 파일에서 unavailable이며 0을 만들지 않는다. B revision 회전/source별 query/recovery/manifest v2, C loss(TASK-035), D runtime WIP(TASK-034), E 커버리지/일정 판정이 남는다. 현재 단일 revision query/recovery와 manifest v1은 B에서 직접 갱신한다.
- **미실행:** native/다른 OS(T3, TASK-024)·24h/전원 차단(TASK-024)·실앱(TASK-026), native 파일 GUI 재판독·정량 성능/커버리지 재측정. Miri는 unsafe·원자 변경 없어 미재실행. source-copy 제거로 T6의 구현 원인은 해소했지만 과거 +37~45% 추정 달성이나 새 처리량을 주장하지 않는다. max-payload 여유분 등 일부 보수 예약은 유지한다. 큰 raw 성능 smoke의 명시 memory 64→80MiB는 늘어난 두 MCAP index 예약을 수용하기 위한 fixture 변경이며 64MiB에서 수락한다고 주장하지 않는다. Gate4/5·Task/MS 전체 수락 조건은 변경하지 않았다.


<a id="ev-084"></a>
### EV-084 — TASK-030 S2 B revision 회전·source별 조회/복구·manifest v2

- **판정:** 로컬 **Pass** / 2026-11-17. B 구현·검증·위임 수락 완료, [REV-057](reviews/REV-057_REVISION_STORAGE_B.md) **Closed**(RV-145 수정·회귀). TASK-030 S2 전체·MS-009·Gate4/5 완료는 아니다.
- **대상/환경:** 기준 `509ac01` → 제품 소스 `91ac496`·최종 상한 시험 `63a9c87`. Ubuntu PC / 실제 Linux `7.0.0-43-realtime` x86_64, Rust 1.96.0·MSRV 1.85.0. 기존에 부팅된 RT 커널이며 재부팅/커널 설정 변경이나 RT 지연·처리량 측정은 하지 않았다. GitHub PRIVATE 확인으로 T3 미도래, 게시에는 `[skip ci]`를 사용한다.
- **구현:** single active writer의 다음 Delivery revision 경계 회전(r1→r2→r1→r2), 같은 router/target budget 검증·고급 append_with_budget·live Delivery 파생, SegmentInfo revision/예약 폭·receipt/file sequence/event/pin/FileLedger 유지. 실패 전 발행 prefix를 RetentionBatchError written/reported에 보존한다. source별 revision/sequence Snapshot·receipt 중복/필수 file identity 검증, recovery 원본 sequence와 새 store sequence 대조, SDK source revision·CLI manifest v2/status·여러 파일 독립 복구/전체 파일·바이트·기록 상한을 연결했다. 구형 v1 adapter는 없다.
- **TDD/자가검토:** 실제 delivery의 두 번째 revision이 InvalidRecord(appended1/written0/reported0)로 거절되는 Red → 회전 구현 Green. 기존 전역 revision Snapshot은 CorruptData Red → source별 검증 Green. 다중 파일 CLI recovery는 invalid_input Red → v2 Green. 추가 발견 RV-145는 Header-only nonzero source가 정상 빈 조회로 끝나는 Red(exit0→기대4) → query CorruptData·recover InvalidRecord/partial Green. TDD 기록(비공개 원시 근거: `imported_context/task_030_s2b_2026-11-17/tdd.json`)·Header Red 원본(비공개 원시 근거: `imported_context/task_030_s2b_2026-11-17/identity-red.log`).
- **시나리오:** `tc_016_revision.rs` **8개**(실제 교차 delivery·원 receipt/파일 identity/query·sync work, create/header/첫 pair fault의 published prefix, 고급 budget·다른 router/invalid/중복 거절, capacity 뒤 기존 active 재사용, event/pin 경계 보호·해제, 새 create 실패 뒤 poison/Drop 무IO, 교차 revision의 중복 receipt 거절). CLI **4개 신규**(v2 실파일 query/replay/blob·v1/잘못된 identity 거절, source별 recovery와 no-overwrite, 전체 바이트/기록·뒤 파일 손상/완료 prefix, Header-only query/recover). 기존 가짜 sequence로 같은 파일을 중복 등록한 query 시험은 실제 sequence 위조 거절로 정리하고 정상 병합은 실제 회전 파일로 검증했다. API consumer·remote/query/replay·UPS·allocator fixture는 실제 standalone sequence 0과 source_sequence에 맞췄다.
- **최종 검사(모두 exit0):**
  - Rust 1.96.0·1.85.0 각각 `cargo test --workspace --all-features --locked`: **642 passed·0 failed·5 ignored**(외부 DB). RT allocator19 포함. 기존630에서 신규12 추가이며 기존 시험 개수 삭제 없음.
  - 각 Rust `clippy --workspace --all-targets --all-features --locked -- -D warnings`, `RUSTDOCFLAGS=-D warnings` workspace `doc --all-features --no-deps --locked --jobs 1`와 core-only rustdoc Pass.
  - 각 Rust `scripts/check-feature-matrix.py --toolchain <version>`: **16 feature 조합 + calibrate 단독/전체 = 18구성**, 독립 core/remote consumer·RT allocator·scoped_capture 예제 Pass. 이것은 native/다른 OS CI 실행 근거가 아니다.
  - fmt, integration guard self-test18·facade 표면 **34/60**·레시피 L1 20줄/6개념·L2 40/7·L3 제한 Pass. nightly guard의 기존 redundant link 경고는 남고 고정 두 Rust의 strict rustdoc는 Pass다.
  - `MIRIFLAGS=-Zmiri-strict-provenance cargo +nightly-2026-10-26 miri test -p dot-logger --test tc_016_revision --test tc_006_query --locked`: **20 Pass**, 기본 seed 1회. 새 unsafe/원자 순서 변경은 없으며 기존 전체 Miri를 다시 실행했다고 주장하지 않는다.
- **근거 위치:** 검증 명령·결과/압축 원본(비공개 원시 근거: `imported_context/task_030_s2b_2026-11-17/`)의 `<toolchain>-results.json`·`.log.gz`, `common-results.json`, `miri-results.json`, `final-doc-results.json`, `final-bounds-results.json`. source175개 SHA-256과 제품 commit blob 일치를 commit.json(비공개 원시 근거: `imported_context/task_030_s2b_2026-11-17/commit.json`)으로 확인했다. 최초 검사 후 실행 코드 변경 없이 storage 모듈 문서 주석을 보완해 final-doc(fmt·두 Rust strict workspace doc)을 추가했다. 기존 CLI 복구 시험에는 전체 파일 수·누적 기록 수 상한을 추가했고, 두 Rust에서 해당 CLI 시험·clippy를 final-bounds로 확인했다(전체 시험 개수 변화 없음). 최종 source175개 blob은 `63a9c87`와 일치한다. 시작/최종 source hash 차이와 그 범위는 `source-check-notes.json`에 명시했다.
- **한계/다음:** loss는 unavailable(0으로 해석 금지). 다음 C TASK-035 S2 collector/checkpoint → D TASK-034 실행 중 설정 WIP → E 통합·TASK-033 커버리지/UC 재측정이다. 기존 TASK-034 결과 Human 확인 대기는 유지한다. GUI 재판독·정량 성능/커버리지 재측정·다른 OS/native T3·24h·실앱은 미실행이며 각각 TASK-024·026/해당 Task에 유지한다. API §23.2와 Task/MS 목록에 구현 범위를 반영했다.

<a id="ev-085"></a>
### EV-085 — TASK-035 S2 C 손실 누적 checkpoint·별도 조회/복구

- **판정:** 로컬 **Pass** / 2026-11-17. C 구현·검증·위임 수락 완료, REV-058 **Closed**. 승인된 ADR-013 §3의 C 로컬 구현 단위이며 TASK-030·035 전체·MS-009·Gate4/5 완료는 아니다. 개발 리뷰는 [REV-058](reviews/REV-058_LOSS_CHECKPOINT_C.md)(RV-146~148 모두 Closed)다.
- **대상/환경:** `5215b78` 이후 counter/native loss·core/facade/client/CLI·fixture. Ubuntu PC의 기존 `7.0.0-43-realtime` 커널, Rust1.96.0·MSRV1.85.0, Miri nightly-2026-10-26 고정. 재부팅/전역 toolchain/에디터 설정 변경 없음. GitHub PRIVATE를 확인했고 공개 후 T3·공개 전 T2는 미도래다.
- **실행 자료:** 원본/종료값/명령/해시(비공개 원시 근거: `imported_context/task_035_s2_2026-11-17/`). `final-1.96.0-results.json`·`final-1.85.0-results.json`이 최종 제품 소스의 전체/정적/doc/18 feature 결과다. 첫 전체 각664 이후 RV-148 CLI 시험을 더하고 제품의 사용자/control quota 경계를 수정해 최종 각665로 재실행해 Pass했다. 제품 `5be17b5`과 최종156개 source SHA/commit blob이 모두 일치한다. 최초 `source-sha256.txt`와 최종 `source-sha256-final.txt`를 구분한다. attempt1/중간 실행을 최종 Pass에 대신 사용하지 않는다.

| 검증 | 최종 결과/근거 |
|---|---|
| 두 Rust workspace all-features | 1.96.0/1.85.0 각665 Pass·5 ignored |
| 두 Rust 18 feature 구성·독립 consumer/allocator·예제 | 각18 구성·독립 소비 경로·allocator(default19/remote20) Pass |
| fmt·clippy all-targets/all-features·strict workspace/core rustdoc | 두 Rust clippy/strict docs·fmt Pass |
| 표면/레시피 | common: self-test18·facade34/60·레시피 가드 Pass. 새 공개 이름은 advanced loss/query에 있고 facade 표면 수 증가 없음 |
| Miri strict provenance | loss 단위4 + TC-017 13(파일 기반 facade 제외)=17 Pass. 마지막 max_records0 control-only 변경은 baseline TC1 재실행 Pass. 최초 isolation 실행은 REALTIME clock 미지원으로 종료, disable-isolation 추가 후 실제 wall-clock 경로 검증 |
| RT/메모리 | loss-enabled tracked admission/거절/raw/Drop allocator0/free0. counter bank 사전 예약 이내. checkpoint storage peak19,574/reserve186,080, loss query/summarize peak50,792/reserve398,080 requested bytes·최종 반환0(시험 구성) |
| 독립 형식 검사 | 기존 독립 MCAP reader의 사용자/meta/control 분리·payload/receipt 보존, protoc FileDescriptorSet decode exit0(1422B·고정 enum). GUI decode 성공으로 대신하지 않음 |

- **TDD/새 시험:** 최초 loss API/module 부재 compile Red → telemetry off retry3/반복 output report1 Green. 신규 loss 단위4·TC-017 14·CLI4·allocator1(총23) 및 기존 native/query/replay/retention·consumer 회귀. ID0/None, raw 대여·schema/encode/Policy/NoRoute/Deadline·Unknown, 동시 target report256개/4thread·반복 terminal, telemetry reset 후 epoch 보존, count/index 포화·coalesce·reserved final·exact control budget, malformed 후반 control의 앞 pair 반출0, 원래 loss 보존 복구·미완성 part·overflow/observer 감소·다중 출력 replica 비합산, control-only quota와 source target 대조, outstanding writer·전 출력 실패의 미확인 꼬리를 대조한다.
- **자가검토 조치:** RV-146은 주기 control의 retention index 상한 누락, RV-147은 CRC 정상 observer 변조 수락, RV-148은 사용자 quota0 뒤 control-only 파일 거절/Limit의 IO 오분류다. 각각 Red 원본·Green을 보존했다. 일반 output atomic 포화 RMW와 producer 단독 store를 구분하고 신규 unsafe0, phase 게시 뒤 channel index 읽기·guard 내 최초 terminal 집계를 검토했다. 상세는 REV-058이다.
- **구현 계약:** [API §23.3](../03_design_artifacts/interface_contract.md#233-손실-누적-checkpoint-c-구현--2026-11-17). session 누적·64행/8192B part·K=ceil(N/64)·L≥2K, user max_records와 별도 control part/count/chunk/bytes/index·final 예약. telemetry off인 facade도 수집한다. native report observer는 원 file target과 일치하며 같은 sequence/다른 출력은 explicit target으로 구분한다. loss-only API/CLI는 사용자 payload/가짜 receipt를 만들거나 fanout을 replay하지 않는다. 복구는 현재 bank를 다시 찍지 않고 원래 보고를 보존한다. max_records0은 양수 control allowance가 있을 때 control-only를 허용하고 실제 user append는 IO 전 거절한다.
- **해석 제한:** 시도·skip·assignment·Unknown을 고유 메시지 손실로 합산하지 않는다. 관측 구간은 counter_epoch monotonic이며 user record clock/실제 발생 시각과 다르다. MCAP header wall time을 별도 보존한다. complete part 집합 밖 최신값·포화·observer 감소는 exact delta를 만들지 않는다. Closed만으로 quiescence를 주장하지 않고 전 출력 고장/마지막 성공 보고 뒤 RAM-only 변화는 미관측이다.
- **성능/후속:** 새 physical index 예약을 반영해 4출력 perf fixture64→80MiB로 조정했다. 기존 처리량/지연 수치의 승계가 아니며 이번 단위는 정량 호출 비용·성능 목표의 Pass가 아니다. 다음 D TASK-034 runtime WIP 통합 → E native GUI의 user/meta/loss 판독·counter 전후 호출 비용·전체 통합/커버리지/UC 판정. TASK-030·035 전체 In Progress, TASK-034 기존 결과 Human 확인 대기·다른 OS/native T3·24h·실앱 TASK-024·026 및 Gate4/5 미완료는 유지한다.

<a id="ev-086"></a>

### EV-086 — REV-059 복구 완결·손실 관측·종료 경계·등록 검증 조치

- **판정:** 로컬 **Pass** / 2026-11-17. RV-149(P1)·RV-150/151(P2)·RV-152(P3) 모두 수용·수정·자가검토·위임 수락, [REV-059](reviews/REV-059_NATIVE_REVISION_LOSS_REVIEW.md) **Closed**. TASK-030/034/035 전체 완료로 확대하지 않는다.
- **대상/환경:** 기준 `0c82bcf`, 제품·시험 `ca89b69`(12개 파일). 현재 Ubuntu PC·고정 Rust1.96.0/MSRV1.85.0·Miri nightly-2026-10-26. 전역 설정·커널·외부 공개 상태 변경 없음.
- **실행 자료:** 명령·종료값·원본 압축 로그·193개 source SHA(비공개 원시 근거: `imported_context/rev_059_fixes_2026-11-17/results.json`). source-sha256.txt의 193개 파일은 제품 commit blob과 일치한다. 최초 Red 및 MSRV clippy comparison_chain 실패와 최종 결과를 구분해 보존했다. strict docs/표면 가드는 마지막 if→match 스타일 정리 전의 동일 공개 선언에 대한 결과이고 두 최종 Rust 전체 시험/clippy·loss Miri는 정리 후 실행했다.

| 검증 | 결과 |
|---|---|
| Rust1.96.0·1.85.0 workspace all-features | 각각 **672 passed·0 failed·5 ignored**(외부 DB), RT allocation20 포함 |
| 두 Rust workspace all-targets/all-features clippy -D warnings | Pass. MSRV comparison_chain을 match로 정리한 최종 실행 |
| fmt --all --check·git diff --check | Pass |
| Rust1.96.0 strict workspace all-features/core-only rustdoc | Pass(Cargo의 기존 lib/bin 문서 출력 경로 중복 경고는 rustdoc 오류와 구분) |
| NFR-008 표면·레시피 | 34/60·L1 20줄/6개념·레시피4개 실행 Pass, 공개 선언 변경 없음 |
| Miri strict provenance/disable-isolation | loss 단위5·capture 종료 watermark1·general deadline1 = **7 Pass**. 전체 interleaving 증명은 아님 |

- **RV-149:** source chunk 단위 사용자 수·loss part·출력 chunk target/초기 등록/control flush 여유 선검사. Limit은 앞선 prefix를 완결하고 sync한다. root peek 손상은 InvalidRecord, CLI 성공/부분 prefix도 원 target을 보고한다. 재현 시험은 count1/3·chunk1·작은 출력 target·정확 경계·파일 summary/sync·fanout의 앞선 두 Baseline 보존을 확인한다.
- **RV-150:** 회전 파일 Baseline을 이번 읽기 시작으로 제한. 초기 replica만으로 delta를 만들지 않으며 유효성·최신 complete Quiescent로 꼬리를 확인한다. CLI time window는 checkpoint 전체 part 그룹에 적용한다. 실제 sequence1 파일·전 출력 실패·감소/중복/최신 incomplete·part 사이 경계를 대조했다.
- **RV-151:** pre-submit 실패·Deadline이 ActiveCall 진입 후 SeqCst closing을 검사한다. facade가 초기 및 encode 겹침 종료를 Closing으로 반환하고 종료 뒤 counter가 불변임을 확인했다. 기존 RT no-allocation 경로 유지, 새 unsafe 없음.
- **RV-152:** NativeReader 초기 스캔의 중복 Schema/Channel ID·이름 불일치·user의 control schema 참조 거절, 복구 caller schema.name capacity 정렬. new() 시점의 거절을 시험한다.
- **새 시험/범위:** 7개 신규 및 기존 시험 확장(665→672). 기존 record quota 시험의 미완결/NeedRotation 기대를 완전 prefix/Limit 기대에 맞춰 수정했다. 반환 오류·원본 보존·취소/IO 실패·query/replay/retention·CLI·allocator 회귀를 포함한다.
- **미실행/후속:** feature/dependency 경계를 바꾸지 않아 18-feature matrix는 재실행하지 않았다. GUI user/meta/loss·counter 전후 호출 비용·최종 커버리지/UC는 D 이후 E에서 확인한다. native 공개 후 T3·TASK-024/026·Gate4/5 미완료를 유지한다. 다음은 TASK-034 runtime WIP36c1724의 D 통합이다.

<a id="ev-087"></a>

### EV-087 — TASK-034 runtime 설정·native/loss 통합(D)

- **판정:** 로컬 **Pass** / 마감일 2026-11-18(착수 11-17). 승인된 ADR-013 D·API §22/23의 구현 단위. [REV-060](reviews/REV-060_RUNTIME_CONFIG_D.md)의 RV-153/154를 조치·자가검토·위임 수락하여 Closed로 마감했다. D 로컬 Done. E GUI/호출 비용/최종 커버리지와 Task 전체는 후속이다.
- **대상/환경:** 기준 `22e21f9`, 보관 WIP `36c1724`를 현재 native 저장/loss에 맞춰 적용. 제품 `3254b81`(15개 파일). 고정 Rust1.96.0·MSRV1.85.0·Miri nightly-2026-10-26, 현재 Ubuntu PC. 커널/전역 toolchain/에디터 설정·저장소 공개 상태 변경 없음.
- **실행 자료:** 명령·종료값·Red/최종 로그·source SHA(비공개 원시 근거: `imported_context/task_034_runtime_d_2026-11-18/results.json`). API 부재 Red·WIP busy/lock Red·표면 snapshot Red 및 최초 clippy alias 정리 전 실패를 최종 Pass와 분리한다. feature 미지정 remote 실행0건은 Pass 근거로 세지 않는다. 194개 source SHA가 제품 commit blob과 일치한다. feature matrix는 마지막 f44/문서 보강 전에 시작했고 제품 동작은 같으며 최종 두 전체684 및 별도 default f44가 보강분을 포함한다.

| 검증 | 결과 |
|---|---|
| Rust1.96.0·1.85.0 workspace all-features | 각각 **684 passed·0 failed·5 ignored**(외부 DB), RT allocation20 포함 |
| 두 Rust 18 feature 구성·독립 core/client consumer·allocator·예제 | 각18 구성·독립 consumer·default19/remote20 allocator·예제 Pass |
| 두 Rust workspace all-targets/all-features clippy -D warnings | Pass |
| fmt·git diff --check·strict196 workspace all-features/core-only rustdoc | Pass. 기존 Cargo lib/bin 문서 경로 경고와 nightly rustdoc 경고는 제품 strict rustdoc 오류와 구분 |
| 표면/레시피 | 승인된 ConfigError·set_channel/refresh snapshot 추가로 **35/60**, L1 20줄/6개념·L2 40/7·L3 +3/+5·README/레시피 실행 Pass |
| Miri strict provenance/disable-isolation | `tc_009_config_update` **13 Pass**. publication·whole revision·guard 수명·거절/메모리 경계를 검증한 범위이며 모든 동시 실행 증명은 아님 |

- **새 시험:** 11개 + 공개 rustdoc1개(672→684). facade f38~f44(7), logger 내부3, remote client1(각 telemetry off/on), rustdoc1. 기존 allocator f2에 refresh·새 정책 Skipped의 allocator0/free0를 추가했다. WIP minimum 옵션·과거 helper의 중복은 제거했고 이전 이벤트/손실/종료 조치를 보존했다.
- **로컬/파일:** level 상향/복원·동일 정책 no-op·sample_every3/Important 우회·Invalid·idle Busy→refresh→성공·untaken/tracing/반납 ack. native 파일별 Metadata와 사용자 RecordMeta revision 일치, r1/r2/r3 payload 보존, control topic 충돌은 namespace 생성 전 거절. 같은 session/epoch의 Policy 생략6건이 파일 회전 뒤에도 누적·차분6·quiescent tail로 남는다.
- **원격:** telemetry off/on 모두 route InvalidInput·memory RestartRequired·stale base Conflict·미ack Busy·Applied2. 그 뒤 로컬 게시3과 실제 user0/r1·user2/r2·user3/r3를 확인했다. 게시 응답을 파일 sync 완료로 해석하지 않는다.
- **자가검토 조치:** RV-153 pending을 None turn에서 버리는 WIP 결함은 단일 Option slot·종료/기한 우선 확인·추가 요청 Busy로 수정했다. RV-154의 blocking ack는 try_lock과 관리 turn 재시도로 수정했다. 사용자 소유 writer를 대신 ack하지 않으며 public refresh만 RT 경로다. core required()와 facade의 두 live bank 사전 예약을 공유한다. 새 unsafe0·RT allocation/free/I/O/lock/retry 추가0.
- **미실행/후속:** E GUI native user/meta/loss 판독·counter 추가 전후 호출 비용·TASK-033 최종 커버리지/UC 판정은 남았다. TASK-030/034/035·MS-008/009 In Progress, TASK-024/026 마지막 단계·native 공개 후 T3·Gate4/5 미완료를 유지한다.

<a name="ev-088"></a>

<a id="ev-088"></a>
### EV-088 — ADR-013 E 최종 통합·native GUI·호출 비용

- 2026-11-18. 제품 `3254b81`, tracing 회귀 시험 `e69aee3`. 재현 자료 및 원시 로그(비공개 원시 근거: `imported_context/adr_013_e_2026-11-18/README.md`), [REV-061](reviews/REV-061_ADR_013_E.md) Closed. TASK-030/034/035를 기존 위임 범위에서 최종 수락했다.
- Rust 1.96.0·1.85.0에서 각각 **685 passed, 0 failed, 5 ignored**(외부 DB). 두 Rust 각각 18개 feature 조합과 독립 consumer, allocator RT 20건. 두 Rust clippy, fmt, rustdoc 전체·기본, Miri 설정 적용 13건, facade 표면 35/60·레시피 통과. 파일 fault·query·replay·facade·tracing·표준·native·revision·loss 9개 스위트 별도 실행에서 134건 통과. 처음 feature 조합 실행의 `/tmp` 공간 부족은 디버그 심볼과 증분 빌드를 끈 전용 target에서 재실행해 해소했다.
- Foxglove Desktop 3.5.0에서 facade가 쓴 native revision 2 파일을 직접 열었다. Topics에서 `robot/pose` 10건, `_dot_logger/meta` 10건, `_dot_logger/loss` 12건을 확인했다. Raw Messages에서 `x=51, y=-7`, 같은 시각의 `sequence=11, revision=2`, 채널 1의 `INTENTIONAL_SKIP / POLICY=3`을 대조했다. 원본 파일과 세 화면은 판독 자료(비공개 원시 근거: `imported_context/adr_013_e_2026-11-18/README.md#native-mcap-판독`)에 있다.
- 수집 호출 비용은 AMD Ryzen 7 H 255, CPU 2, Linux `7.0.0-43-realtime`, `powersave`, Rust 1.96.0 release 환경에서 측정했다. 도입 직전 `5215b78`과 현행 `3254b81`를 같은 `--p1-cost`로 12짝 비교했다(예열 1짝 제외, 256B, 경로별·실행당 수락 30,000회). 수치는 실행별 분위수의 중앙값이다.

| 호출 | p50 전 → 후 | p99 전 → 후 |
|---|---:|---:|
| facade `try_log` | 143 → 159 ns | 175 → 191 ns |
| `Producer::try_record_small` | 63 → 87 ns | 95 → 111 ns |
| 시계 쌍 대조 | 21 → 21 ns | 21 → 21 ns |

- 동일 현행 코어에서 손실 카운터만 끄고 켰을 때, Accepted·Capacity·Policy skip의 반복별 짝 차이 중앙값은 모두 절댓값 0.8 ns 미만이었다(256회 묶음, 경로당 1,500짝×3). 두 커밋 비교에는 런타임 설정과 native worker 변경도 포함된다. 파일 worker를 동반한 p99는 실행 간 편차가 컸다. 호출 비교는 이 호스트의 합성 부하 결과이며 native 전체 처리량·메모리·다른 환경의 지연은 별도 검증 범위다.
- REV-061의 tracing 시험은 포매터가 lock을 쥔 상태의 설정 게시, 패닉 뒤 poisoned lock의 revision 적용, 정상 Warn 기록 저장을 검증한다. 잠금을 기다리는 변이는 timeout, poisoned lock을 건너뛰는 변이는 후속 변경 Busy로 실패했다. 제품 변경 없이 기존 구현에서 통과했다.

<a name="ev-089"></a>

<a id="ev-089"></a>
### EV-089 — TASK-033 S4 최종 커버리지·UC 일정 판정

- 2026-11-18. EV-088로 TASK-030·034·035를 수락한 뒤 동일 checkout `e69aee3`에서 `cargo +1.96.0 llvm-cov --workspace --all-features --locked --json`을 다시 실행했다. 최종 결과는 라인 **93.69%**(19,760/21,091), 함수 **92.67%**(1,871/2,019), 리전 **91.08%**(28,952/31,788)다. 통합 회귀와 병행한 첫 측정은 93.71%·92.67%·91.11%였다. 승인 하한 92%·92%·89%를 두 번 모두 충족했다.
- [TASK-033](../04_implementation/tasks/TASK-033.md)의 라인 85% 미만 파일 5개를 분류했다. 경합·패닉 복구 시험을 더한 tracing sink는 87.16%다. 승인 분류 규칙에 따라 미처리 실제 동작 공백 0건. 구현된 동작이 있는 범위 내 사용 사례 28/28의 대응 시험을 확인했다. 최종 LCOV와 집계는 재현 자료(비공개 원시 근거: `imported_context/adr_013_e_2026-11-18/README.md`)에 보존했다.
- 기준 1~4 Pass로 TASK-033과 MS-007의 일정 판정을 마쳤다. MS-007 인수·장기/native·실사용처 검증과 Gate 4·5는 계속 미완료다.

<a name="ev-090"></a>

<a id="ev-090"></a>
### EV-090 — `.logger` 예약 토픽과 native `standard/2`

- 2026-11-18. 제품 `aaf8bdc` 및 [ADR-013 개정](../03_design_artifacts/adrs/ADR-013_native_standard_loss_revision_storage.md#예약-토픽과-파일-프로필-개정--2026-11-18). [REV-062](reviews/REV-062_DOT_LOGGER_NAMESPACE.md) Closed. 판독 화면·샘플·원시 로그(비공개 원시 근거: `imported_context/dot_logger_namespace_2026-11-18/README.md`).
- Rust 1.96.0·1.85.0 workspace all-features 각 **685 passed, 0 failed, 5 ignored**(외부 DB). 기본 기능의 저장·조회·재생·복구 시험 86건, 두 Rust clippy, fmt, rustdoc, facade 표면 35/60·레시피 통과. RecordMeta protobuf descriptor를 재생성해 기존 바이트와 일치함을 확인했다.
- 변경 전 Red에서 새 예약 토픽 충돌 허용, 새 토픽 미검출, `standard/2` 부재를 확인했다. 현행에서는 profile과 `dot_logger.file.format_version=2`, 메타·손실 토픽·등록 충돌, NativeReader·LossReader의 이전 profile 거절을 검증했다.
- 호스트 `.logger/session.json`으로 CLI validate/query/replay/loss/recover를 실행했다. 복구 전후 조회에서 사용자 기록 10건·채널 1 Policy 누적 3건이 일치했다. EV-088의 실제 `standard/1` 파일은 query/loss에서 `unsupported`(exit 2), recover에서 실패(exit 4, `published=false`, 기록 0, 빈 출력 파일)였다.
- Foxglove Desktop 3.5.0에서 `.logger/meta` 10건과 `.logger/loss` 12건을 나열했다. Raw Messages 표현식 `".logger/meta"`에서 sequence 11·revision 2, `".logger/loss".counts[9]`에서 채널 1의 Policy 생략 3건을 확인했다.

<a id="ev-091"></a>
### EV-091 — TASK-031 S1 viewer 호환성 조사

- 2026-11-18, 기준 `47f6706`, Ubuntu Linux 7.0.0-43-realtime x86_64, Node 24.22.2. EV-090 샘플(비공개 원시 근거: `imported_context/dot_logger_namespace_2026-11-18/dot-namespace.mcap`)의 SHA-256은 `ba1d16fe7e35783949b1eac6088c8d27996100123f73b3ec765bcf02d4c0886c`이다. Lichtblick Web v1.31.0 [릴리즈](https://github.com/lichtblick-suite/lichtblick/releases/tag/v1.31.0)의 `lichtblick-web.tar.gz`(SHA-256 `53e82b04c887cba89e6cb382128943929c13eedce5e80578f4a11c98cb5610df`)를 headless Chromium 159.0.8154.6에서 루프백으로 호스팅했다.
- **루프백 WS Pass:** Node fixture(`ws 8.23.0`, `@mcap/core 2.4.0`, Playwright 1.65.1)가 원본 MCAP의 schema/channel과 각 토픽 마지막 protobuf 메시지 바이트로 advertise/subscribe를 제공했다. 두 협상 이름 `foxglove.websocket.v1`·`foxglove.sdk.v1` 각각에서 Lichtblick이 채널 ID 1·2·3을 구독했다. Raw Messages에서 `robot/pose` x=51·y=-7, `.logger/meta` sequence 11, `.logger/loss` Policy 누적 3을 확인했다. SDK v1 실험은 같은 최소 메시지 집합의 협상·판독 확인이다.
- **Lichtblick 원본 MCAP 직접 재생 Fail:** Topics는 `robot/pose` 10·`.logger/meta` 10·`.logger/loss` 12를 나열했다. 첫 Chunk Index의 시각이 `0/0`이고 message index map이 비어 있다. Statistics의 메시지 범위는 `1794997329083676855..1794997330087073937` ns(약 1초)다. [MCAP 규격](https://mcap.dev/spec#chunk-index-op0x08)은 메시지 없는 청크에 시각 0을 지정한다. [Lichtblick v1.31.0](https://github.com/lichtblick-suite/lichtblick/blob/v1.31.0/packages/suite-base/src/players/IterablePlayer/Mcap/McapIndexedIterableSource.ts#L48)은 전체 Chunk Index 최솟값을 사용한다. 원본 파일을 열면 1970년부터 2026년까지로 시간 범위를 계산해 `Failed to initialize message preloading`을 표시한다.
- **대조 파일 재생 Pass:** `@mcap/core 2.4.0` Writer로 진단용 사본을 생성해 메시지가 없는 청크 인덱스를 없앴다. 다시 읽어 schema/channel/metadata와 32개 Message의 시간·payload가 모두 동일함을 대조했다. Lichtblick은 사본에서 첫 `robot/pose` x=42·y=-7을 표시했다. 제품 파일 재생 개선은 S3에 남았다.
- **전송 crate 독립 컴파일 Pass:** `tokio-tungstenite =0.30.0`(`default-features = false`, `handshake`)과 Tokio 1.51.6의 임시 crate에서 `accept_hdr_async` 사용을 `cargo +1.85.0 check`와 `cargo +1.96.0 check --locked`로 컴파일했다. 해당 임시 lock의 `cargo audit --no-fetch`는 exit 0이다.
- **후속:** 제품 gRPC→WS, Foxglove 실시간, 포화·취소·자원 반환·P4/P5, 원본 Lichtblick 파일 재생 개선과 원격 Query/Replay는 S2/S3에서 다룬다. 제품 workspace/lock 또는 EV-090 원본 파일의 변경은 없다.

<a id="ev-092"></a>
### EV-092 — TASK-031 S2 실시간 viewer 로컬 검증

- **대상:** 제품 `b319fe1`, [ADR-014](../03_design_artifacts/adrs/ADR-014_viewer_live_websocket.md), Ubuntu Linux 7.0.0-43-realtime x86_64. [REV-063](reviews/REV-063_TASK_031_LIVE_VIEWER.md) Closed. 제품 Rust 라이브러리 코어와 wire 정의 변경 없음.
- **TDD 및 포화/수명:** 제품 진입점이 없던 상태에서 TCP/gRPC→WebSocket 통합 시험이 컴파일 단계에서 Red였다. Green에서 실제 gRPC 호스트와 WS의 subprotocol·Origin 거절, 광고·구독·원문 바이트·Unix ns, upstream Gap/복구, 종료 Unknown·재연결, 구독 취소와 viewer 종료 시 서버 구독 반환을 확인했다. 스키마 버전 불일치는 미지원·Unadvertise·ACK 없음으로 관측했다. 하나의 공유 gRPC 구독에서 느린 대상의 바이트 상한을 채워도 다른 대상은 계속 수신/ACK했다. 모든 대상이 가득 찬 기록은 ACK하지 않았고 재연결 후 수신했다. 마지막 소유자 종료 후 호스트 예약 0을 확인했다.
- **실제 GUI Pass:** `cargo build --locked -p dot-logger-viewer --bins --examples`의 `live_host`와 viewer 실행 파일을 서로 다른 루프백 포트에 띄웠다. Lichtblick Web 1.31.0(Chromium 159.0.8154.6)의 Foxglove WebSocket으로 접속해 Raw Messages에서 JSON `robot/pose` x=51·y=-7을 판독했다.
- **회귀:** `cargo +1.85.0 test --locked --workspace --all-features`, `cargo +1.96.0 test --locked --workspace --all-features` 각각 688 Pass, 0 실패, 외부 DB 5 ignored. Viewer 3건 및 예제 빌드 통과. 두 Rust `clippy --locked --workspace --all-targets --all-features -- -D warnings`, `fmt --all --check`, `git diff --check` 통과. cached `cargo audit --no-fetch`는 기존 `paste 1.0.15` 경고 1건, 취약점/unsound 0. `cargo tree --locked -p dot-logger-viewer -e normal --depth 1`에서 프로젝트 직접 의존은 client만 확인했다.
- **미실행:** Foxglove Desktop 3.5.0 실시간은 격리 프로필의 로그인 화면까지 확인했다. LAN 내구/성능의 P4·P4-bulk·P5와 정량 포화 회복은 T7, native GitHub 실행은 T3다. SDK 프로토콜·Query/Replay·Lichtblick 원본 MCAP 재생은 이 판정에 포함되지 않는다.

<a id="ev-093"></a>
### EV-093 — TASK-031 S3 MCAP 파일 재생 호환

- **대상:** 제품 `4be7240`, Ubuntu x86_64, Lichtblick Web 1.31.0/Chromium 159.0.8154.6. 등록 전용 청크가 남는 조건을 TC-017 baseline 시험에서 Red로 재현했다. 새 파일은 Schema/Channel을 data section에 기록해 청크마다 실제 Message index를 갖는다. TC-015의 등록 검증은 두 배치를 읽고 중복·위조 길이·잘못된 스키마를 검증한다. [(MCAP 배치 규격)](https://mcap.dev/spec#use-of-chunk-records) · [REV-064](reviews/REV-064_TASK_031_MCAP_COMPATIBILITY.md)
- **GUI Pass:** 수정 writer를 사용한 `dot-logger-viewer --example live_host`의 새 MCAP `0.mcap`을 Lichtblick Raw Messages에서 직접 열어 `robot/pose` x=51·y=-7을 확인했다. CLI `recover --manifest <EV-090의 session.json> --output <새 경로> --json`의 기존 파일 복구 사본도 직접 열어 첫 pose x=42·y=-7을 확인했다.
- **원본 대조:** `@mcap/core 2.4.0`으로 EV-090 원본 및 CLI 사본의 header, schema·channel, file Metadata와 CRC 검증한 32개 Message(사용자 10·RecordMeta 10·LossReport 12)의 payload/sequence/시각을 대조해 일치했다. Message index 없는 청크 1→0이다. 원본 SHA-256은 EV-091과 같다. 기존 파일의 직접 재생 문제는 해당 Lichtblick 릴리즈에서 계속 재현된다.
- **회귀:** 두 Rust `cargo test --locked --workspace --all-features --no-fail-fast` 각 689 Pass, 0 실패, 외부 DB 5 ignored. 두 Rust workspace all-features/all-targets Clippy `-D warnings`와 fmt 통과. NativeReader/LossReader가 기존 EV-090 파일의 10/12건을 판독하는 회귀를 추가했다.
- **원격 경계:** `host_bridge_queries_real_file_replays_and_preserves_completion` 및 기존 seek/generation 회귀는 통과했다. 원격 호스트의 replay handle과 수신 스트림을 결합하는 제품 계약은 결정 대기다. Foxglove 실시간·T7 LAN 실측은 후속이다.

<a id="ev-094"></a>
### EV-094 — TASK-031 S3 Query/ReadBlob 원격 재생

- **대상:** `bc51394`, Ubuntu x86_64, [ADR-014 S3 개정](../03_design_artifacts/adrs/ADR-014_viewer_live_websocket.md#s3-기록-재생-개정--2026-11-18), [REV-065](reviews/REV-065_TASK_031_QUERY_REPLAY.md). 제품 경로는 client의 기존 TCP/TLS/Read 권한을 사용한다.
- **통합:** 시험을 먼저 작성했을 때 viewer 재생 진입점이 없어 Red였다. Green에서는 실제 TCP/gRPC·WS에서 무구독 Query 없음, 이동 후 늦은 최초 페이지와 blob 응답 폐기, 동일 스냅샷에서 커서 재시작과 여러 페이지, partial blob 조립, 종료 및 viewer 소켓 정리를 검증했다. 속도 변경은 현재 위치를 보존하며 늦은 전송 이후에는 기록 간격을 유지한다. 잘못된 범위·0 배속은 기존 제어값을 보존한다.
- **사용자 경로:** EV-090의 원본 `dot-namespace.mcap`을 테스트 Query 호스트의 실제 `Snapshot`으로 읽었다. 호스트 페이지당 1개, inline 0, viewer `--replay-blob-bytes 4`. 빌드한 viewer를 Lichtblick Web 1.31.0/Chromium 159.0.8154.6으로 열어 pose 끝 값 x=51·y=-7, 터미널 `speed 1/4` 및 처음 위치 `seek` 후 x=42→51 재생을 확인했다.
- **독립 WS 수신:** 같은 원본에서 두 번 모두 10개 protobuf 메시지 x=42~51과 mono 시각 일치. 1/1 평균 프레임 간격 101.3 ms, 1/4에서 401.9 ms를 루프백에서 관측했다. TC-012 LAN/P4/P5 실측 판정은 별도다.
- **회귀:** Rust 1.85.0·1.96.0 `cargo test --locked --workspace --all-features` 각각 **692 Pass, 0 실패, 5 ignored**. 양쪽 `clippy --locked --workspace --all-targets --all-features -- -D warnings`와 fmt·문서 링크 검사 통과. Foxglove Desktop 연결과 T7 LAN/동시 쓰기는 미실행이다. 제품 기본 facade의 Query/ReadBlob은 Unsupported 상태다.

<a id="ev-095"></a>
### EV-095 — REV-066 조치와 등록·viewer 회귀

- **대상:** 제품 `b016fe8`, Ubuntu x86_64, 2026-11-18 #005. [REV-066](reviews/REV-066_RUNTIME_NAMESPACE_VIEWER_REVIEW.md) RV-156~159를 수정하고 위임 범위에서 수락했다.
- **Red:** 기존 코드의 즉시 재구독은 feeds 1에서 거절됐고, 두 채널의 큐 상태 중 하나가 유실됐다. 280 KiB ReadBlob 요청은 256 KiB로 축소됐다. 복구는 등록 누락 EOF를 `EndOfInput`으로 처리했고 native 판독은 필수 제어 채널이 없는 파일을 열었다. Pinned nightly의 strict rustdoc은 중복 링크로 실패했다.
- **Green:** 실제 TCP/gRPC·WS에서 같은 채널 구독 재사용, 다른 채널 전환·반납, 채널별 상태, 은퇴 시 Unsupported·광고 회수, 재생 만료 후 새 snapshot, 정상 채널의 계속 재생과 큰 ReadBlob·부분 응답을 확인했다. 등록 시험은 EOF·DataEnd·첫 청크·중복·늦은 등록·제어 채널과 사용자 metadata를 다룬다.
- **종단 회귀:** NativeReader·LossReader, Query·비교·재생, CLI·manifest 복구를 작업 공간에서 확인했다. EV-090 기존 등록 배치 파일(비공개 원시 근거: `imported_context/dot_logger_namespace_2026-11-18/README.md`)의 CLI query/replay는 각 10건, loss는 12 parts, recover는 `DataEnd`로 사용자 10건·손실 12건을 별도 복구했다. 원본 SHA-256은 EV-090과 일치했다.
- **품질 검사:** 1.96.0·1.85.0 `cargo test --workspace --all-features --locked --no-fail-fast` 각 **696 Pass, 0 실패, 외부 DB 5 ignored**. RT 할당 20건, viewer 8건 포함. 양쪽 workspace all-targets/all-features Clippy `-D warnings`, strict rustdoc, fmt 및 표면 가드(35/60, L1~L3) 통과. `nightly-2026-10-26`의 core strict rustdoc도 통과했다.
- **잔여:** 작업자 실패와 원격 ApplyConfig가 같은 관리 턴에 교차하는 조건은 코드 순서와 기존 종료/설정 회귀로 확인했다. Foxglove Desktop 연결 및 T7 LAN 정량 실측은 TASK-031에 남긴다.


<a id="ev-096"></a>
### EV-096 — TASK-031 Foxglove Desktop 실시간과 원격 기록 재생

- **판정 및 환경:** Pass, `8f931f8`의 제품 코드, Ubuntu x86_64 `7.0.0-43-realtime`, Rust 1.96.0, Foxglove Desktop 패키지 3.5.0. 로그인된 일반 프로필에서 loopback WebSocket을 열었다.
- **실시간:** `live_host`의 실제 facade → gRPC Subscribe → `dot-logger-viewer` → Foxglove WebSocket의 Raw Messages에서 `robot/pose`의 x=51·y=-7을 읽었다.
- **기록 재생:** EV-090 원본 MCAP을 Query 호스트의 `Snapshot`으로 읽었다. 페이지당 1건·inline 0, viewer의 blob 요청은 4바이트 단위였다. 최초 x=51·y=-7을 확인한 뒤 터미널에서 `speed 1/4`와 처음 위치의 `seek`를 실행했다. 첫 x=42부터 마지막 x=51까지 y=-7을 표시했다. 첫 값에서 마지막 값까지 GUI 관측 4,012ms.
- **근거:** 화면과 표시값(비공개 원시 근거: `imported_context/task_031_t7_2026-11-19/README.md#foxglove-desktop`).

<a id="ev-097"></a>
### EV-097 — T7 P3 시작 회귀·동시 조회 진단·루프백 포화 회복

- **환경:** `3b24681`, Rust 1.96.0 release, Ubuntu x86_64 `7.0.0-43-realtime`의 SCHED_OTHER, Crucial T500 1 TB ext4. 기존 P3 진입점 `perf_baseline --p1-mix`로 32생산자·16출력·128채널·IO 8 스레드, raw 8 MiB × 110/s와 소형 256 B × 100,000/s, 10초 예열·60초 측정 부하를 사용했다.
- **시작 회귀:** `8f931f8`에서 `plan()` 이후 `Storage(Storage(InvalidConfig))`로 시작 실패했다. 초기·최종 손실 체크포인트의 청크·인덱스 예산을 활성 파일 검사와 같은 계산으로 반영했다. 축소 회귀와 대표 구성 시작이 통과했다. [REV-067 RV-160](reviews/REV-067_TASK_031_T7_STORAGE.md#rv-160)
- **P3 부하 판정 미달:** 예열 포함 70초분 수락에 129.39초, 최종 동기화 포함 132.09초(430.79 MB/s). 제어 루프 miss 7회, 안전 루프 0회. 예열 포함 기록 7,007,700건은 닫힌 1,263개 파일을 별도 판독해 전부 일치했다. 원자료와 명령은 실측 자료(비공개 원시 근거: `imported_context/task_031_t7_2026-11-19/README.md#p3p5`)를 따른다. [REV-067 RV-161](reviews/REV-067_TASK_031_T7_STORAGE.md#rv-161)
- **P5 지연 진단:** 쓰기 세션에서 먼저 닫힌 `perf/005`가 속한 파일의 고정 snapshot을 Query 호스트에서 열었다. 클라이언트 1개가 1 Hz로 요청하고 응답 payload 전체를 대조했다. 한 페이지 630건·262,080바이트(메타데이터 포함). 쓰기 프로세스의 `wchar`가 응답 전후에 늘어난 12건의 p50 4.16ms·p95 5.39ms, 목표 200ms 이내. P3 수락률 미달로 정식 P5는 미수락이다.
- **포화 회복:** 실제 loopback gRPC·WS 20회에서 upstream Gap 표시 p95 98.91ms, 새 기록 offer→WS 수신 p95 0.83ms, 수신 ACK p95 4.90ms, 구독 취소 후 hub 해제 p95 3.99ms. RV-049의 연결 한도 1·동시 초과 연결 16 조건 12회에서 초당 88.85–89.93건 거절, 서버 스레드 CPU 약 1–2%, 초과 연결이 모두 종료된 뒤 기존 연결을 해제하고 신규 기록 ACK까지 p95 55.36ms. 두 시험 모두 종료 후 관리 예약 0B.
- **품질 검사:** Rust 1.85.0·1.96.0 workspace all-features 각각 **697 Pass, 실패 0, 외부 DB 5 ignored**. 양쪽 all-targets/all-features Clippy `-D warnings`, fmt 및 diff 검사 통과. 원자료와 재현 명령(비공개 원시 근거: `imported_context/task_031_t7_2026-11-19/README.md`)
- **잔여:** 두 번째 승인 LAN 장비와 접속 정보가 필요해 P4·P4-bulk를 실행하지 않았다. 기준 TCP와 제품 양쪽의 실제 LAN 수신 확인, P3 부하 미달의 원인 분리와 정식 P5가 남았다.

<a id="ev-098"></a>
### EV-098 — RV-161 손실 저장 조치와 P3·P5 재측정

- 제품 `59cffc5`는 checkpoint의 protobuf part를 청크당 최대 3개 묶는다. 일반 경로의 인코딩 가능한 part 최대치를 디스크 예약에 쓰고, facade는 baseline·final 외 두 주기 관측을 위한 part·청크·인덱스를 예약한다. 기존 파일의 보고 단위와 신규 묶음 청크를 모두 판독한다. [REV-067](reviews/REV-067_TASK_031_T7_STORAGE.md#rv-161)
- EV-097과 같은 Crucial T500 1 TB ext4, Ubuntu `7.0.0-43-realtime`의 SCHED_OTHER, release Rust 1.96.0을 사용했다. 32생산자·16출력·128채널·IO 8 스레드에 8 MiB 원본 110건/s와 256 B 기록 100,000건/s를 공급했다. 60초 측정 전 10초 예열을 수행했다. 4초 조치 후와 별도 cgroup 제한 없는 60초 회차는 final 청크 수를 생성 시점에 계산하도록 정리하기 전의 초안을 사용했다. 원자료·명령(비공개 원시 근거: `imported_context/task_031_t7_2026-11-19/README.md#rv-161-재측정`)
- **4초 비교.** 예열 1초 포함 수락 9.11 → 5.00초, 최종 sync까지 12.15 → 6.41초, 파일 135 → 69개, 수락 재시도 409,539 → 0회. 두 회차에서 각각 500,550건을 판독 대조했다.
- **별도 cgroup 제한 없는 60초 회차.** 예열 포함 수락 70.00초, 종료 반환 71.13초, 제어·안전 loop miss 0. 50회 쓰기 겹침 조회 p95 4.87ms. 닫힌 787개 파일의 기록 7,007,700건을 별도 판독으로 대조했다.
- **8 GiB cgroup 60초 회차.** 예열 포함 수락 76.93초, 종료 반환 77.82초, 제어·안전 loop miss 0. 예열 뒤 조회 45건 중 쓰기 바이트 증가와 겹친 40건은 p95 4.72ms. 페이지 630건·262,080 B의 사용자 payload와 닫힌 760개 파일의 기록 7,007,700건을 대조했다. 해당 환경의 P3 부하 미달로 정식 P5는 보류한다.
- 60초 두 회차 모두 순차 자동 판독이 10분 기한을 맞지 못했다. 기록이 끝난 뒤 병렬 판독으로 ID·순서·파일·채널·payload를 대조했다. 자동 로그에서 최종 수락 재시도 횟수와 주기 sync 결과는 확보하지 못했다. 재현 도구의 판독 대기 기한은 20분으로 늘렸다. 판독 결과(비공개 원시 근거: `imported_context/task_031_t7_2026-11-19/rv161/`)
- 8 GiB 회차에서 출력별 첫·마지막 32개 파일의 loss part 1,069,358개가 청크 356,524개에 저장됐다. 청크당 헤더와 MCAP Message framing으로 생긴 부가 바이트는 part당 80.00 → 47.34 B였다. 주기 관측으로 표본당 part 수가 달라졌으므로 part당 비용을 비교했다. 표본 원자료(비공개 원시 근거: `imported_context/task_031_t7_2026-11-19/rv161/cgroup-loss-sample.jsonl`)
- 신규 시험에서 여러 part가 같은 청크에 저장돼야 한다는 검사의 Red와, report·청크 한도가 걸릴 때 원본 청크 전체를 채택하거나 제외하는 복구 검사의 Green을 확인했다. Rust 1.85.0·1.96.0 workspace all-features 각각 699 Pass·5 ignored. 양쪽 Clippy `-D warnings`, fmt·diff 검사, 실시간 시계 접근을 허용한 Miri의 복구 경계 시험을 통과했다.
- 같은 8 GiB 제한에서 P0와 제품 쓰기를 대조해 장치·writeback 지연과 남은 제품 비용을 분리한다. LAN P4·P4-bulk에는 두 번째 승인 장비가 필요하다.

<a id="ev-099"></a>
### EV-099 — T7 Ubuntu·Windows LAN 도구와 연결 확인

- Ubuntu x86_64 `7.0.0-43-realtime`에서 유선 1 GbE full-duplex와 MTU 1500을 확인했다. Windows x64는 Intel Wi-Fi 6 AX201 160 MHz의 같은 LAN에 연결됐다. Windows가 보고한 1.2 Gbps는 PHY 링크 속도다. 이 환경의 측정 범위는 실제 두 호스트이며 R1의 10 GbE 조건은 별도로 남는다.
- Windows가 Ubuntu 시험 포트에 직접 TCP 접속해 `dot-logger LAN ready`를 읽었다. Windows native Rust 1.96.0에서 `dot-logger-client --features remote` release 빌드가 통과했다.
- `c647e69`의 [LAN 시험 예제](../../crates/dot-logger-client/examples/lan_probe.rs)는 소형 256 B를 10,000건/s로 공급하고, 대용량 8 MiB는 최대 4건을 진행 중에 유지한다. 수신 측에서 전체 payload와 순서를 검증하고 ACK를 보낸다. gRPC는 제품의 TLS·read 인증·수신 handoff를 사용하며, 기준 TCP는 같은 payload와 수신 확인을 사용한다. 송신 측 동일 시계로 offer부터 ACK까지를 관찰했다.
- Ubuntu release 루프백에서 소형 500건, 대용량 gRPC 8건, TCP 8건의 대조와 ACK를 확인했다. Rust 1.85.0 check, Rust 1.96.0 Clippy와 원격 클라이언트 47건 회귀가 통과했다.
- 첫 LAN TCP 기준 실행은 180초 내 측정 클라이언트 연결이 없어 종료했다. P4·P4-bulk 수치는 Windows 측정 예제와 임시 TLS 자격 파일을 준비한 뒤 수집한다.

<a id="ev-100"></a>
### EV-100 — T7 P4 부하 루프백 재현과 서버 TCP_NODELAY 대조

- Windows에 LAN 기준 TCP 수신을 다시 요청했다. 브리지 송신함의 재개 메시지는 최초 접근이 확인되지 않았고, 두 번째 TCP 리스너도 180초 안에 측정 클라이언트가 연결하지 않아 종료했다.
- Ubuntu에서 `c647e69`의 TLS gRPC와 같은 검증용 receiver로 소형 60,000건을 10,000건/s로 공급했다. 기준 3회에서 ACK 2,279~2,809건, Gap 57,191~57,721건, 확인된 ACK p99 3.73~5.01초를 관찰했다. 송신 측 ACK·Gap과 수신 측 검증 건수가 서로 일치했다.
- 입장이 허용된 서버 소켓에만 `TCP_NODELAY`를 설정한 임시 빌드는 소형 2회에서 각각 60,000건 전부 ACK, Gap 0건, p99 3.04~4.93ms였다. 같은 receiver 바이너리, TLS 자격, 레코드·부하를 사용했다.
- 대용량 gRPC는 모든 회차에서 8 MiB 64건을 검증하고 ACK했다. 기준 3회는 226.95~228.19 MB/s, 임시 빌드 2회는 211.72~213.86 MB/s였다. 같은 호스트의 TCP 기준 1회는 4,808.25 MB/s였다. LAN에서는 TCP 기준과 두 서버 빌드를 같은 두 장비에서 대조해야 한다. 명령과 원자료(비공개 원시 근거: `imported_context/t7_lan_2026-11-19/README.md`)
- 기준과 임시 빌드 모두 TC-007의 세 하위 시험을 통과했다. 임시 빌드는 TLS 권한, 수신 확인, 단절 Unknown, 포화 후 새 연결을 포함한 원격 모듈 시험 15건도 통과했다.

<a id="ev-101"></a>
### EV-101 — RV-161 8 GiB P0 대조와 손실 checkpoint 바이트 분리

- **환경:** 제품 `a35c513`(코드 `59cffc5` 이후 동일), Rust 1.96.0 release, Ubuntu `7.0.0-43-realtime` SCHED_OTHER, Crucial T500 1 TB ext4. EV-098과 같은 P3 부하와 `MemoryMax=8G` scope를 사용했다. 판독 대조는 생략했다. 기록 정확성의 근거는 EV-098의 7,007,700건 대조다.
- **P0 대조:** 예열 포함 70초분의 수락은 P0 70.12초, 제품 71.75초였다. 최종 sync tail은 0.03초와 1.35초, 제어·안전 miss는 모두 0이었다. durable 처리량은 946 MB/s와 902 MB/s(95.3%)였다. 장치 기록은 P0 66.67 GB, 제품 89.63 GB로 제품이 34% 많았다.
- **추가 바이트 원인:** 10초 회차의 닫힌 파일 121개(13.03 GB)에서 `.logger/loss`가 3.16 GB(24.2%)였다. checkpoint 하나는 행 639,616개·7.9 MB이며 0이 아닌 행은 없었다. 출력 범주 589,824행(92%)은 모든 출력이 16개 target의 생산자×채널 카운터를 함께 싣기 때문에 생긴다. 파일당 약 26 MB이고, 60초 회차의 파일 약 760개에서 약 20 GB로 장치 기록 차이의 대부분이다.
- **판단:** EV-098의 76.93초 미달은 장치 상태 표류와 dense 손실 checkpoint의 34% 추가 기록이 겹친 결과로 본다. 같은 시각의 P0는 offered 속도를 유지했다. 제품 지연은 1.75초다. 0이 아닌 행만 기록하면 정상 부하에서 payload 대비 추가 기록이 약 3%(meta·인덱스·요약)로 줄어들 것으로 추정한다. 저장 형식 변경은 ADR-013 D2 개정 사항이다. 원자료(비공개 원시 근거: `imported_context/task_031_t7_2026-11-19/rv161-p0/README.md`)

<a id="ev-102"></a>
### EV-102 — T7 LAN P4·P4-bulk 실측과 ACK 왕복 병목

- **환경:** Ubuntu 유선 1 GbE 송신·서버와 Windows Wi-Fi(AX201, 링크 817 Mbps) 수신을 같은 LAN에 두었다. `a35c513`의 `lan_probe`, Rust 1.96.0 release, 임시 TLS·읽기 토큰을 썼다. Windows→Ubuntu RTT는 평균 2 ms(1–6 ms)였다.
- **P4-bulk:** 8 MiB 64건을 모두 검증·ACK했다. TCP 기준 114.12 MB/s, gRPC 기준 빌드 85.13 MB/s(74.6%), 서버 `TCP_NODELAY` 대조 빌드 84.45 MB/s(74.0%)다. 목표 ≥80%에 미달한다. `TCP_NODELAY`는 대용량 처리량에 영향이 없었다.
- **P4 소형:** 256 B를 10,000건/s로 보냈다. 기준 빌드는 두 번 모두 5.2초 안에 수신 측이 `Disconnected`로 끊겼다. 대조 빌드는 ACK 3,797건·Dropped 56,203건, ACK p50 2.15 s·p99 2.58 s였고 8.6초에 끊겼다. 목표(ACK p99 ≤100 ms)에 미달한다.
- **원인:** ACK는 초당 약 440건이었다. 클라이언트 `handoff`가 기록마다 단항 Ack RPC의 응답을 기다리므로 처리량이 약 1/RTT로 제한된다. EV-100의 루프백 통과는 RTT가 짧았기 때문이다. 이를 고치려면 원격 ACK 계약(ADR-009·ADR-014)을 바꿔야 한다. 원자료(비공개 원시 근거: `imported_context/t7_lan_2026-11-21/README.md`)

<a id="ev-103"></a>
### EV-103 — RV-161 손실 checkpoint 0 행 생략과 P3·P5 판정

- **변경:** 제품 `abaeb0c`. [ADR-013 개정](../03_design_artifacts/adrs/ADR-013_native_standard_loss_revision_storage.md#손실-checkpoint-0-행-생략-개정--2026-11-21)에 따라 새 checkpoint는 `version=2` part만 쓴다. part는 0이 아니거나 overflow인 행만 싣고, 덮는 등록 행 구간(`rows_end`/`rows`)을 함께 기록한다. 완전한 checkpoint에 없는 키는 같은 session·epoch에서 관측된 키에 한해 0 표본으로 비교하며, 이렇게 채운 표본도 호출자의 행 상한에 포함한다. 예약은 dense 최악값을 그대로 쓴다. 판독·복구는 `version=1` dense report와 이전 descriptor를 계속 받는다.
- **TDD:** 새 `sparse`·`LossRange`·v2 필드가 없는 상태에서 단위 시험 3건이 컴파일에 실패하는 것(Red)을 확인한 뒤 구현했다. 0 행 생략과 구간 연속성, 버전·구간·part 상한 거절, 생략 키 0 비교와 행 상한을 검사한다. 통합 시험에는 채널 70개에서 거절해 checkpoint가 64 + 6행 두 part로 나뉘는 fixture를 추가했다. 완전 복구에서는 70개 키 모두 정확한 delta가 나오고, report 한도로 끊긴 복구에서는 정확한 delta가 없으며, 묶음 청크는 통째로 채택하거나 제외함을 확인했다. dense part 수를 전제로 한 기존 기대값(tc_013 1건, tc_017 4건, CLI 2건)은 개정 의미에 맞게 갱신했다.
- **품질 검사:** Rust 1.85.0·1.96.0 workspace all-features 각각 **702 Pass, 실패 0, 외부 DB 5 ignored**. 양쪽 all-targets Clippy `-D warnings`와 fmt 검사를 통과했다. 실시간 시계 접근을 허용한 Miri(nightly-2026-10-26)에서 손실 단위 시험 9건이 통과했다.
- **P3:** EV-101과 같은 8 GiB 제한·P3 부하에서 예열 포함 70초분을 70.0005초에 수락했다. tail 0.60초, 제어·안전 miss 0, 수락 재시도 거절 0. 기록 7,007,700건과 payload 66.39 GB를 실행 안에서 판독 대조했다. framing은 25.90 GB(EV-097)에서 0.94 GB로 줄었다. 판독을 생략한 회차의 장치 기록은 67.58 GB로, P0 66.67 GB보다 1.4% 많다.
- **P5:** 같은 쓰기 실행에서 닫힌 파일 한 페이지(630건·262,080 B)를 1 Hz로 45회 조회했다. 45회 모두 쓰기와 겹쳤고 p95 5.03 ms·최대 5.43 ms로 목표 200 ms를 충족했다. 원자료(비공개 원시 근거: `imported_context/task_031_t7_2026-11-19/rv161-p0/README.md#0-행-생략-반영-후--2026-11-21`)

<a id="ev-104"></a>
### EV-104 — 묶음·파이프라인 ACK(ADR-015) 구현과 LAN P4 재측정

- **변경:** 제품 `c0f23bb`. `AckRequest`에 묶음 항목을 추가했다. 서버는 묶음을 순서대로 적용하다 첫 실패에서 멈추고, 구독 창보다 긴 묶음은 적용 전에 거절하며, 단건 형식도 계속 받는다. 클라이언트 `handoff`는 ACK를 대기열에 넣고 바로 반환한다. 대기열은 진행 중인 RPC가 없을 때, 64건이 찼을 때, 또는 `next` 대기 중 5 ms가 지나면 RPC 하나로 보낸다. 동시 RPC는 최대 4개다. `flush`는 모든 확인을 기다리고, 실패는 이후 호출에서 `AcknowledgementUnknown`으로 보고한다. 서버는 입장한 소켓에 `TCP_NODELAY`를 설정한다. CLI `tail --limit`, 화면 tail, dot-probe bridge, LAN 예제는 확인 보고 전에 `flush`한다.
- **TDD:** 서버 묶음 Ack 시험(창 초과 거절·순서 적용과 첫 실패 중단·단건 호환)과 클라이언트 `flush` 시험(64건 × 4회 확정, 연결 종료 뒤 `AcknowledgementUnknown`)이 각각 컴파일 실패하는 것(Red)을 확인했다. 클라이언트 시험 3건과 CLI 시험 1건은 handoff 직후 확정을 기대하고 있어 `flush` 또는 서버 확인 대기로 바꿨다. Rust 1.85.0·1.96.0 workspace all-features 각각 **704 Pass, 실패 0, 5 ignored**. 양쪽 Clippy `-D warnings`와 fmt를 통과했다. client·CLI·viewer 시험 15회 반복에서 실패는 0이었다.
- **루프백:** 소형 60,000건이 모두 ACK됐고 p99는 3.00 ms였다. 대용량은 214.62 MB/s였다. `TCP_NODELAY` 없이 측정한 중간 빌드에서는 Dropped 10,832건, ACK p50 115.65 ms였다.
- **LAN P4 소형:** Ubuntu 유선 → Windows Wi-Fi에서 256 B를 초당 10,000건 보냈다. 60,000건 모두 검증·ACK됐고 Dropped 0, ACK p99 10.86 ms로 목표(≤100 ms)를 충족한다. 수정 전에는 초당 약 440건에서 끊겼다(EV-102).
- **LAN P4-bulk:** 대용량 4회 모두 64건을 검증·ACK했고 52.14–92.30 MB/s였다. 같은 시간대 TCP 기준이 43.44–110.10 MB/s로 흔들려 쌍별 비율이 76–136%에 걸쳤다. 각 경로의 최고값 비교는 81%다. 이 Wi-Fi 환경에서는 ≥80% 기준을 안정적으로 판정할 수 없다. 원자료(비공개 원시 근거: `imported_context/t7_lan_2026-11-21/README.md#묶음파이프라인-ack-뒤--2026-11-21`)

<a id="ev-105"></a>
### EV-105 — 유선 LAN P4-bulk와 하드웨어 CRC-32

- **환경:** Ubuntu 유선 1 GbE 송신과 Windows 유선 USB GbE(192.168.0.20) 수신을 같은 LAN에 두었다. Windows Wi-Fi는 연결이 끊긴 상태였고, 192.168.0.136으로 가는 경로는 이더넷 하나였다. Ubuntu는 모든 회차에서 `ss`로 상대 주소 192.168.0.20을 기록했다. RTT는 1 ms 미만이었다. Rust 1.96.0 release `lan_probe`와 새 임시 TLS를 썼다.
- **ADR-015 빌드(`c0f23bb`):** TCP 115.55–116.88 MB/s로 안정적이었다. gRPC 대용량은 77.15–82.51 MB/s, 쌍별 66.8–70.6%로 ≥80%에 미달했다.
- **원인:** 원격 chunk checksum과 파일 CRC가 바이트 단위 테이블 CRC(이 PC 607 MB/s)를 썼다. 8 MiB 기록마다 송·수신 CRC에 약 28 ms가 들어 직렬 처리 시간 대부분을 차지했다. 루프백 기록당 ACK p50은 154 ms, 4건 창에서 처리량은 약 215 MB/s였다.
- **조치(`328b861`):** `crc_update`를 crc32fast 1.5.3으로 바꿨다. 이 버전은 MCAP가 이미 잠근 것이며, 바꾼 뒤 lockfile에는 `dot-logger`의 의존 관계 한 줄만 추가됐다. 같은 PC에서 38,121 MB/s였다. 교체 전에 비트 단위 기준 구현과 비교하는 시험(표준 검사값, 길이·분할·임의 상태)을 넣어 기존 구현에서 Green을 확인했다. Rust 1.85.0·1.96.0 각 **705 Pass, 실패 0, 5 ignored**, Clippy `-D warnings`·fmt·Miri(CRC 시험) 통과. 루프백 대용량은 215 → 784 MB/s, 수신 user CPU는 1.35 → 0.43 s였다.
- **P4-bulk Pass:** 같은 유선 환경에서 TCP 115.81–117.81 MB/s, gRPC 115.89–116.42 MB/s, 쌍별 98.8–100.5%로 ≥80%를 충족했다. **P4 소형**은 60,000건 ACK, p99 4.12 ms다. 모든 회차에서 Dropped·Unknown은 0이었다. 원자료(비공개 원시 근거: `imported_context/t7_lan_2026-11-21/README.md#유선-lan--2026-11-21`)

<a id="ev-106"></a>
### EV-106 — REV-069 조치: ACK 실패 유지·구독 창 묶음 상한·손실 part 경계·tail 확인 수

- **변경:** 제품 `0a9bc4d`. [REV-069](reviews/REV-069_T7_STORAGE_REMOTE_ACK_CRC_REVIEW.md) RV-163~165 조치.
  - 클라이언트는 ACK 실패나 보내지 못한 ACK 폐기를 플래그로 유지해 이후 모든 `flush`를 `AcknowledgementUnknown`으로 보고한다.
  - `settle_one`은 RPC가 완료된 뒤에만 대기열에서 꺼낸다.
  - 서버는 묶음 ACK를 해당 구독의 협상 창으로 적용 전에 제한한다.
  - 손실 checkpoint v2의 가득 찬 part는 뒤따르는 0 행을 흡수해 part 수가 `max(1, ceil(M/64))`가 된다.
  - 판독과 `summarize`는 비최종 part 64행과 구간 폭을 검사한다.
  - `RemoteSubscription::acknowledged()`(추가형 공개 API)와 CLI `tail`의 모든 종료 경로가 서버 확인 수를 보고한다.
  - writer의 분할 예측을 `append`와 맞췄다.
  - `lan_probe`는 `commands: 4`를 쓰고, 수신 Gap이 있으면 오류로 끝난다.
- **TDD:** 새 시험 6건과 수정 시험 3건.
  - 수정 전 코드에서 Red를 확인했다: transport 단위 3건(`Ok(())` 반환), 서버 묶음 시험(전역 창 8, 앞 항목 선확인), 손실 part 수(64행에서 2 part), 짧은 비최종 part decode, CLI `deadline` 경로(`acknowledged` 0).
  - 구간 폭 검사는 변이로 Red를 확인했다.
  - 기존 손실 시험 1건은 writer가 만들 수 없는 단일 part 모양을 쓰고 있어, 기대값을 `CorruptData`로 바꾸고 의도는 마지막 part 누락 시험으로 옮겼다.
- **결과:**
  - Rust 1.85.0·1.96.0 workspace all-features 각 **711 Pass, 실패 0, 5 ignored**.
  - 양쪽 Clippy `-D warnings`, fmt, strict rustdoc, 통합 표면 검사(NFR-008) 통과.
  - client lib·transport, CLI `remote_tail`, core remote 시험을 10회 반복해 실패 0.
- **범위:** 파일 형식은 그대로다. 판독은 `abaeb0c`이 쓴 빈 후행 part(`end == rows`)를 계속 받는다. EV-104·105의 LAN 수치는 `commands: 1`(ACK RPC가 사실상 하나씩 진행) 조건에서 이미 목표를 충족했으므로 다시 측정하지 않았다.

<a id="ev-107"></a>
### EV-107 — TASK-032 S2 viewer 내장 대시보드(상태 화면)

- **변경:** 제품 `c876395`.
  - `dot-logger-viewer --dashboard ADDR`가 loopback HTTP로 내장 페이지와 `/api/status`(`dot_logger.viewer.dashboard.v1`)를 제공한다.
  - poller는 GetStatus를 1초에 한 번 이하, 한 번에 하나만 보낸다. 마지막 성공 보고와 최근 실패 사유·시각을 분리해 보관한다.
  - HTTP는 `httparse`(이미 잠김)로 GET만 받는다. Host·Origin·본문·머리 크기·동시 연결에 한도를 두고, CSP 등 보안 헤더를 붙인다.
  - `live_host` 예제는 telemetry를 켠다. 외부 crate 수는 그대로(203)다.
- **TDD:** 동작 없는 stub에서 새 시험 5건이 모두 실패(Red)하는 것을 확인한 뒤 구현해 Green이 됐다.
  - 값 상태 보존(Unavailable·Stale를 숫자로 바꾸지 않음), 빈 보고는 `no_runtime_metrics_backend`.
  - 권한 거절·끊김·시간 초과·Unsupported·schema 불일치·비상태 응답 뒤에도 마지막 값과 그 시각을 유지하고, 사유·시각을 따로 기록.
  - HTTP 경계: 외부 Host 403, 빈 Host 400, 외부 Origin 403, POST 405, 본문 400, 404, 9 KB 머리 431. 거절 응답에는 상태가 없다.
  - 실제 hub: 보고 → 권한 거절 → 호스트 종료 순서에서 마지막 값을 유지했다.
  - 구현 중 머리 크기 검사가 끝 표시 위치를 보지 않던 결함을 시험이 잡아 고쳤다.
- **결과:**
  - Rust 1.85.0·1.96.0 workspace all-features 각 **716 Pass, 실패 0, 5 ignored**.
  - 두 버전의 Clippy `-D warnings`, fmt, strict rustdoc, 통합 표면 검사 통과. viewer 시험 10회 반복 실패 0.
- **브라우저:** headless Firefox(geckodriver)로 `live_host`에 연결해 정상, 상류 실패, viewer 무응답을 캡처했다. 근거(비공개 원시 근거: `imported_context/task_032_s2_2026-11-21/README.md`)
- **범위:** 브라우저 렌더링은 자동 시험이 아니라 수동 확인이다. Compare·PlanCheck 화면은 S3다.

<a id="ev-108"></a>
### EV-108 — TASK-032 S3 대시보드 snapshot 비교·계획 미리보기

- **변경:** 제품 `97ece7f`.
  - `GET /api/compare?before=&after=`, `GET /api/plan?id=`가 `dot_logger.viewer.request.v1`을 돌려준다. 호스트 보고서를 그대로 담거나 이름 있는 실패 사유를 담는다.
  - 상류 작업자 하나가 1초 상태 조회와 대기열(4개)의 조회를 한 번에 하나씩 처리한다. 전송 계열 오류에서만 다시 연결한다.
  - 화면에 snapshot 비교와 계획 미리보기를 추가했다(읽기 전용).
  - 실제 `OperationsHost` 데모 `operations_host` 예제를 추가했다.
- **TDD:** 동작 없는 stub에서 새 시험 3건이 실패(Red)하는 것을 확인했고 구현 뒤 Green이다.
  - 응답 문서: 보고서 원문 통과, Gone·Unsupported·권한 거절·schema 불일치·계획 대신 결과·비보고 응답은 실패이며 일부 보고서를 담지 않음.
  - ID 검사: 누락·숫자 아님·음수·중복·빈 값·u64 초과는 400. 상류가 닿지 않으면 이름 있는 실패.
  - 실제 hub: GetStatus를 300 ms 붙잡는 동안 Compare가 상류에 도착하지 않음(슬롯 1개). 이어서 Compare(1, 2)의 보고서가 그대로 전달됨. PlanCheck Unsupported 뒤 같은 연결에서 다음 PlanCheck 성공.
  - 구현 중 시험 하나가 stub에서 끝나지 않는 대기를 갖고 있어, 전체 기한을 두도록 고쳤다.
- **결과:**
  - Rust 1.85.0·1.96.0 workspace all-features 각 **719 Pass, 실패 0, 5 ignored**.
  - 두 버전의 Clippy `-D warnings`, fmt, strict rustdoc, 통합 표면 검사 통과. viewer 시험 10회 반복 실패 0.
- **브라우저:**
  - 실제 호스트: Compare 성공(차이 −0.200 /s), PlanCheck unsupported, 없는 snapshot은 gone.
  - PlanCheck 성공 화면: 실제 JS에 고정 응답을 넣은 하네스로 확인했다. 근거(비공개 원시 근거: `imported_context/task_032_s3_2026-11-21/README.md`)
- **범위:** 실제 원격 `CheckHost` 데모는 없다. 브라우저 렌더링은 수동 확인이다.

<a id="ev-109"></a>
### EV-109 — REV-070 대시보드 조치

- **변경:** 제품 `007b25c`. [REV-070](reviews/REV-070_TASK_032_DASHBOARD.md) RV-166~170 조치.
  - `RemoteConfig::checked_endpoint()`를 추가하고 `connect`와 문법 검사를 공유했다. 범위를 넘는 포트도 이제 거절한다.
  - viewer는 시작 전에 상류 주소를 검사하고, 대시보드에는 검증된 authority만 표시한다.
  - `status.v1` 구조 타입을 검사한다.
  - Host는 포트가 없으면 80으로 보고, IPv6는 괄호가 필요하다.
  - GetStatus는 이전 요청 종료 1초 뒤에 보낸다.
  - JS는 렌더링 실패 뒤에도 갱신을 계속하고, 조회는 최신 요청만 반영한다.
- **TDD:**
  - Rust 새 시험 5건이 stub 또는 수정 전 코드에서 Red였다: client `checked_endpoint`, viewer 표시 주소, 구조 타입, Host 파싱, 느린 연결 뒤 간격(43 ms).
  - RV-170은 "RPC 시작 + 1초" 구현에서도 3.5 ms로 실패해 "종료 + 1초"로 바꿨다.
  - JS 두 건은 수정 전·후 JS를 같은 브라우저 하네스로 비교했다(갱신 2회에서 멈춤 → 6회, 늦은 결과가 덮음 → 최신 유지). 근거(비공개 원시 근거: `imported_context/rev_070_2026-11-21/README.md`)
- **결과:**
  - Rust 1.85.0·1.96.0 workspace all-features 각 **724 Pass, 실패 0, 5 ignored**.
  - 두 버전의 Clippy `-D warnings`, fmt, strict rustdoc, 통합 표면 검사 통과. viewer·client 시험 10회 반복 실패 0.
  - viewer는 잘못된 `--upstream` 세 가지를 리스너를 열기 전에 원문 없이 거절했다. `live_host` 연결은 정상이다.

<a id="ev-110"></a>
### EV-110 — TASK-025 S4 최종 회귀·종단 확인과 CI 정합 조치

- **대상:** main `987fdb9`(2026-11-21 공개 준비 이력 정리 뒤 HEAD)와, 이 EV에서 고친 `proto/logger.proto`·`.github/workflows/ci.yml`. 제품 Rust 소스는 바꾸지 않았다. 환경은 이 PC(Ubuntu, generic 7.0.0-43, x86_64), 빌드 디렉터리 `/data/build/target`. AI 실행.
- **GitHub CI와 같은 검사 묶음:**
  - Rust 1.96.0·1.85.0 workspace all-features 각 **724 Pass, 실패 0, 5 ignored**(외부 DB). 두 버전 Clippy `-D warnings`, fmt, strict rustdoc(workspace·core 전용) 통과.
  - feature 조합 검사(16조합, calibrate 단독·전체, 독립 core consumer, RT 할당 guard): 1.85.0 492초·1.96.0 407초 통과. `dot-logger-api-consumer` 실행 통과.
  - 통합 표면 검사와 그 자체 시험 통과. `cargo audit --deny unsound` 통과(`paste` 유지보수 경고 1건, GAP-005).
  - Miri(CI 범위: lib + 통합 시험 8개, strict provenance, seed 0..8): 조치 후 종료 코드 0, 753초. 시험 바이너리 9개 × seed 8개에서 실패 seed 0(출력이 섞여 결과 줄은 72개 중 57개만 파싱됐고 그 안에서 1,248 Pass·실패 0). lib은 실제 파일 IO를 쓰는 `logger::` 17개를 제외한 45개다.
- **종단 경로:** `live_host` → `dot-logger-viewer --dashboard` → CLI. WebSocket과 대시보드가 떴고, `/api/status`가 관측된 수집 지표를 담은 `dot_logger.viewer.dashboard.v1`을 돌려줬다. CLI `status`는 Observed, `tail --limit 10`은 10건 수신·10건 ACK·Gap 0이었다. README 레시피 L1~L3는 통합 표면 검사 안에서 실행됐다.
- **발견 1 — 공개 protobuf 스키마 누락(F-11):** feature 조합 검사의 첫 단계 `check-remote-protocol.py`가 실패했다. ADR-015 묶음 ACK(`c0f23bb`)가 서버·클라이언트 `wire.rs`에 `AckItem`과 `AckRequest.items = 8`을 추가했지만 `proto/logger.proto`에는 넣지 않았다. 그 뒤 회귀에서는 이 스크립트를 돌리지 않아 드러나지 않았다. 스키마로 클라이언트를 만드는 외부 사용자는 묶음 ACK를 쓸 수 없는 상태였다(단건 형식은 호환). 두 정의를 스키마에 추가했고, 검사는 메시지 10개·필드 89개 일치와 protoc 컴파일 통과로 Green이 됐다. `.proto`는 빌드 입력이 아니라 코드 동작은 바뀌지 않는다.
- **발견 2 — CI Miri 설정 낡음:** CI와 같은 플래그의 Miri가 lib 시험에서 두 단계로 실패했다. ① 격리 모드에서 `clock_gettime(REALTIME)` 미지원: 손실 checkpoint(`5be17b5`, 2026-11-17)가 게시 시각을 실제 시계로 기록한다. ② 시계를 허용하면 기본 경로 `logger::` 단위 시험(TASK-027 이후)이 실제 파일과 디렉터리 `fsync`를 써서 Miri 미지원으로 멈춘다. 로컬 EV는 그동안 시계를 허용한 Miri로 일부 시험만 돌렸고 CI 설정은 그대로였으므로, 공개 뒤 첫 CI 실행에서 실패했을 것이다. CI에 `-Zmiri-disable-isolation`을 넣고 lib에서 `logger::`를 제외했다(`-- --skip logger::`). 이 17개는 일반 테스트 작업에서 두 Rust 버전으로 돈다. 제품 동작은 그대로다.
- **환경 주의:** 저장소 안의 `target/`에 13:35에 만든 다른 빌드가 남아 있었다. 그 `live_host`는 지표가 `no_runtime_metrics_backend`로 나왔다. 설정된 빌드 디렉터리(`/data/build/target`)의 현재 빌드로 다시 실행해 위 결과를 얻었다. 판정에는 현재 빌드 결과만 쓴다.
- **판정에 쓰는 범위:** Gate 4 단위·lint·F-11 근거(이 PC 로컬). native·3 OS(GAP-004/TASK-024)·24h·실사용처는 Not Run 그대로다. 원자료: `/tmp/.../s4_reg`(세션 임시, 보관하지 않음).

<a id="ev-111"></a>
### EV-111 — REV-071 조치 뒤 전체 회귀와 종단 확인

- **대상:** main `55e6b1e`(REV-071 조치 커밋 `e12584a`·`07346a9`·`427939b`·`93bbf9e`·`f0d77fa`·`ba23932`·`fe9c648`·`55e6b1e`). 이 PC(Ubuntu generic 7.0.0-43, x86_64), 빌드 디렉터리 `/data/build/target`. AI 실행.
- **CI와 같은 검사 묶음:**
  - Rust 1.96.0·1.85.0 workspace all-features 각 **739 Pass, 실패 0, 5 ignored**(외부 DB). 새 시험 15개 포함.
  - 두 버전 Clippy `-D warnings`(1.85에서 중복 cfg 1건을 찾아 `55e6b1e`로 수정 후 통과), fmt, strict rustdoc(workspace·core 전용).
  - feature 조합 1.96.0 406초·1.85.0 486초, client 기능 없는 시험, 통합 표면 검사와 자체 시험, 원격 프로토콜 검사, `cargo audit --deny unsound`(`paste` 경고 1건).
  - Miri(CI 범위, `--skip logger::` 없이, strict provenance·시계 허용·seed 0..8): 종료 코드 0, 797초, 실패 seed 0. 출력이 섞여 결과 줄 53개를 파싱했고 그 안에서 1,233 Pass·실패 0·77 ignored.
- **종단:** `live_host` → viewer·대시보드 → CLI. 대시보드는 관측 지표를 담은 `dot_logger.viewer.dashboard.v1`, `tail --limit 10`은 10건 수신·10건 ACK·Gap 0. WebSocket 핸드셰이크는 Host `127.0.0.1`·`localhost`이면 101, `evil.example`이면 403(RV-179). 처음 확인에서는 viewer 바이너리가 수정 전 빌드여서 101이 나왔고, 다시 빌드해 확인했다.
- **판정에 쓰는 범위:** REV-071 조치의 로컬 회귀·종단 근거. macOS·Windows 실행(RV-172·184의 실제 효과)은 공개 뒤 T3 native CI에서 확인한다(GAP-004).

### EV-112 — REV-071 보충 조치 뒤 전체 회귀와 비-Linux 교차 Clippy

- **대상:** main `9622e94`(REV-071 보충 조치 `RV-189~192`). 이 PC(Ubuntu 7.0.0-43-realtime 커널로 부팅된 상태, x86_64. 기능 회귀라 성능 행 분류와 무관), 빌드 디렉터리 `/data/build/target`, 교차 검사는 `/data/build/target-cross`. AI 실행.
- **CI와 같은 검사 묶음:**
  - Rust 1.96.0·1.85.0 workspace all-features 각 **741 Pass, 실패 0, 5 ignored**(외부 DB). 새 시험 2개(RV-190·RV-191) 포함.
  - 두 버전 Clippy `-D warnings`, fmt, strict rustdoc(workspace·core 전용), client 기능 없는 시험(시험 0개, 컴파일 확인).
  - feature 조합 1.96.0 359초·1.85.0 442초: 16개 조합·calibrate·독립 core consumer 통과.
  - Miri(CI 범위, strict provenance·시계 허용·seed 0..8): 종료 코드 0, 779초, 실패 줄 0. 출력이 섞여 파싱한 결과 줄 54개 안에서 1,283 Pass·실패 0·88 ignored.
  - 원격 wire·공개 API·의존성 변경이 없어 프로토콜·통합 표면·audit 검사는 다시 돌리지 않았다.
- **비-Linux 교차 Clippy(새 방법):** `aarch64-apple-darwin`·`x86_64-pc-windows-msvc` 대상으로 두 Rust 모두 `clippy --workspace --all-targets --all-features -- -D warnings` 통과. C 의존(`zstd-sys`·`ring`)은 링크하지 않으므로 빈 object를 만드는 대체 컴파일러·archiver로 build script만 통과시켰다. 조치 전 코드(`d0fa039`)는 같은 검사에서 RV-189 ①②의 오류 3개로 실패해 검사가 실제 결함을 잡는 것을 확인했다.
- **판정에 쓰는 범위:** REV-071 보충 조치의 로컬 회귀. 교차 Clippy는 macOS·Windows의 타입 검사·lint 근거일 뿐 실행 근거가 아니다. 실행 시 결함(RV-189 ④ 같은 패닉)과 실제 동작은 공개 뒤 T3 native CI(GAP-004)가 맡는다. 종단 확인은 바뀐 경로(동기화 증명·클라이언트 ACK 오류 종류)가 시험으로 직접 다뤄져 다시 하지 않았다.

### EV-113 — T3 native CI 첫 실행(공개 전환 직후)

- **대상:** main `ae22f9d`, GitHub Actions `Rust contracts` 수동 실행 run `44907519022`(2026-11-21 13:10~13:42 UTC). 저장소 public 전환 직후 T3 트리거로 실행했다.
- **통과:** contracts `ubuntu-24.04` × Rust 1.85.0·1.96.0(feature 조합·독립 consumer, client·CLI·viewer 시험, Clippy, rustdoc), integration-surface, audit, raw-memory(Miri).
- **실패 — Windows 2개(`windows-2025` × 1.85.0·1.96.0):** feature 조합 단계의 `tc_008_influx_query`에서 시험용 가짜 HTTP 서버가 `WouldBlock`(os error 10035)으로 패닉했다. Windows에서는 `accept()`로 받은 소켓이 리스너의 non-blocking 설정을 물려받는다(Linux는 물려받지 않음). 제품 코드가 아니라 시험 하네스 결함이다. 같은 패턴 5곳(`tc_008_influx_query`·`tc_008_influx_routed` 2곳·`tc_008_influxdb` 2곳)에 `set_nonblocking(false)`를 넣었다. 예제 `lan_probe`는 이미 처리하고 있었다.
- **미실행 — macOS 2개:** `macos-14` 러너 이미지가 더 이상 지원되지 않아 2초 만에 취소됐다("The configuration 'macos-14-arm64-us-default' is not supported"). CI 행렬을 `macos-15`로 바꿨다.
- **판정에 쓰는 범위:** Linux native CI 통과 근거. Windows·macOS는 위 수정 뒤 재실행 결과로 판정한다(GAP-004 유지).

### EV-114 — TASK-036 배포 가능화 회귀와 T3 두 번째 실행

- **대상:** TASK-036 작업 트리(`d9d8b1f` 위: MCAP 별칭 crate `dot-logger-mcap`, `[patch]` 제거, 의존성 `^` 범위, 외부 소비자 검사, macOS RT 할당 시험 3개 ignore). 이 PC(Ubuntu 7.0.0-43-realtime, x86_64), `/data/build/target`. AI 실행.
- **재현과 해소:** 워크스페이스 밖 소비자(`scripts/check-external-consumer.py`: `tests/api-consumer` 프로그램을 lockfile 없이 path 의존으로 빌드·실행)가 수정 전 `E0599`(`WriteOptions::chunk_registrations` 없음)로 실패했고, 수정 뒤 1.96.0·1.85.0 모두 `run`·`run --features remote`·`check --features full` 통과. lockfile 없이 183개 패키지를 Rust 1.85 호환 최신 버전으로 해석했다.
- **lockfile:** 바뀐 항목은 `mcap 0.26.0`(registry) → `dot-logger-mcap 0.1.0`(path) 하나. 다른 의존성 버전 변경 없음. MCAP 소스는 바꾸지 않아 출력 바이트도 같다.
- **CI와 같은 검사 묶음:** 두 Rust 각 **741 Pass, 실패 0, 5 ignored**. 두 버전 Clippy `-D warnings`(Linux와 macOS·Windows 교차), fmt, strict rustdoc, client 기능 없는 시험, 통합 표면, audit(`paste` 경고 1), feature 조합(1.96.0 496초·1.85.0 552초), CI 범위 Miri(796초, 실패 0, 파싱된 결과 줄 43개에서 1,082 Pass·88 ignored).
- **디스크 주의:** 첫 회귀는 `/data/build` 100%(오래된 `target/debug` 419 GB)로 `No space left on device`·링커 Bus error가 나 무효였다. `target/debug`를 비우고 처음부터 다시 실행한 결과가 위 값이다.
- **T3 두 번째 실행(run `44910448346`, `d9d8b1f`):** contracts `windows-2025` 두 개 **Pass**(EV-113 하네스 수정 효과), Linux 두 개·audit·integration-surface·raw-memory Pass. `macos-15` 두 개는 RT 할당 시험 3개(`storage_encoder_…`, `enabled_telemetry_…`, `telemetry_preallocation_…`)가 실패했다. 관찰 구간에서 64바이트 1회 할당이 남는다. macOS의 std `Mutex`는 처음 잠글 때 pthread mutex(64바이트)를 힙에 만들고(Linux futex·Windows SRWLock은 할당 없음), 해당 경로가 `telemetry::counters` history와 `storage::FileLedger`의 `Mutex`를 잠근다. 모두 관리 경로이며, 무할당 회계는 Tier 1(Linux) 계약이다(NFR-007 Tier 2는 RT SLA 제외). 세 시험을 macOS에서만 이유를 적어 `ignore`했다. 제품 코드는 바꾸지 않았다.
- **판정에 쓰는 범위:** TASK-036 로컬 회귀, Windows native CI 통과. macOS 판정은 이 변경을 푸시한 뒤의 CI 실행으로 한다(GAP-004).

### EV-115 — TASK-036 S5 잠금 예열 회귀와 T3 세 번째 실행

- **T3 세 번째 실행(run `44914448830`, `378c6ba` — macOS 할당 시험 3개 ignore 판):** contracts 6개(Linux·Windows·`macos-15` × 1.85.0·1.96.0, Linux 행의 새 외부 소비자 단계 포함), audit, integration-surface 모두 Pass. 세 OS 모두에서 contracts가 처음 통과했다. raw-memory도 Pass(마감 직후 확인) — 이 실행의 9개 작업 전부 통과.
- **S5 대상:** 작업 트리(`378c6ba` 위): `crate::sync::warm_mutex`로 core std `Mutex` 9개 생성 시 예열, 예약 회계 3곳에 `MUTEX_BYTES`(Apple 64, 그 밖 0), macOS ignore 3개 해제, 단위 시험 1개. 이 PC(Ubuntu 7.0.0-43-realtime, x86_64). AI 실행.
- **로컬 회귀:** 두 Rust 각 **742 Pass, 실패 0, 5 ignored**. RT 할당 가드 19개 Pass(Linux는 `MUTEX_BYTES` 0이라 회계 변화 없음). Clippy `-D warnings`(Linux와 macOS·Windows 교차, 두 버전), 외부 소비자 두 버전, 통합 표면, audit, strict rustdoc, feature 조합(1.96.0 468초·1.85.0 550초), CI 범위 Miri(787초, 실패 0, 파싱된 결과 줄 57개에서 1,346 Pass·88 ignored). fmt는 `mod` 정렬 1건을 고친 뒤 통과.
- **판정에 쓰는 범위:** Linux 로컬 회귀. macOS에서 예열이 첫 잠금 할당을 없애는지는 S5 푸시 뒤 CI의 macOS RT 할당 시험으로 판정한다(GAP-004).

### EV-116 — T3 네 번째 실행: macOS 잠금 예열 확인

- **대상:** main `a0fcfcf`(TASK-036 S5 잠금 예열, macOS ignore 해제), GitHub Actions `Rust contracts` push 실행 run `44919471193`(2026-11-21 15:29~16:09 UTC). 2026-11-22 AI가 결과와 job 로그를 확인했다.
- **결과:** 9개 작업 모두 Pass — contracts 6개(`ubuntu-24.04`·`windows-2025`·`macos-15` × 1.85.0·1.96.0), audit, integration-surface, raw-memory(Miri).
- **macOS RT 할당 시험:** `macos-15` 두 job(1.85.0·1.96.0)의 로그에서 `storage_encoder_indexes_and_finish_remain_within_shared_output_reservations`, `enabled_telemetry_capture_rejection_skip_raw_and_handle_drop_do_not_allocate`, `telemetry_preallocation_and_rotating_history_stay_inside_control_reservation`가 ignore 없이 `ok`(job마다 feature 조합·전체 시험에서 각 2회). 두 job 모두 `FAILED`·`panicked` 0줄이고, ignored는 외부 DB 시험 5종(`real_v2_*` 4종·`real_db_*` 1종)뿐이다. EV-114의 64바이트 첫 잠금 할당이 예열로 관찰 구간 밖으로 옮겨졌고, 예약 회계(`MUTEX_BYTES` 64)가 macOS에서도 시험 상한 안에 든다.
- **참고:** 모든 job에 Node.js 20 지원 종료 경고(`actions/checkout@v4`·`actions/setup-python@v5`가 Node 24로 강제 실행)가 있었다. 결과에는 영향이 없다.
- **판정에 쓰는 범위:** TASK-036 S5의 macOS native 확인, T3 native CI(GAP-004)의 최신 소스 3 OS × 2 Rust 통과 근거. 다른 OS 사이의 파일 생성·읽기 교환과 24h·전원 차단은 이 실행의 범위가 아니며 TASK-024에 남는다.

### EV-117 — Node 24 CI 액션과 v0.1.0 릴리즈 커밋 CI

- **Node 24 액션(`9d8bdd3`, run `44966535824`):** `actions/checkout@v5`·`actions/setup-python@v6`(둘 다 `action.yml` `using: node24` 확인)로 올린 뒤 9개 작업 모두 Pass. 모든 job의 annotation에서 Node.js 20 지원 종료 경고가 사라졌고, macOS arm64 러너 대기열 안내만 남았다.
- **릴리즈 커밋(`f124f19`, run `44966993272`, 2026-11-22 00:30~01:11 UTC):** `CHANGELOG.md` 추가·README 설치 예시 `tag = "v0.1.0"`·검증 절 갱신. 9개 작업 모두 Pass(contracts 3 OS × 2 Rust, audit, integration-surface, raw-memory).
- **판정에 쓰는 범위:** TASK-037 S2. 이후 날짜 확정 커밋은 `CHANGELOG.md`·작업 문서만 바꾸므로(`[skip ci]`) 이 실행이 태그 커밋의 코드 근거다.
- **태그 소비자(2026-11-22, TASK-037 S3):** 주석 태그 `v0.1.0`(`e870bc1`)과 GitHub pre-release를 만든 뒤, 워크스페이스 밖 임시 프로젝트가 `dot-logger = { git = …, tag = "v0.1.0", default-features = false }`로 `tests/api-consumer`를 Rust 1.96.0에서 `run`·`run --features remote` 모두 통과했다(lock 출처 `?tag=v0.1.0#e870bc1`, `dot-logger-mcap` 포함, 24초). 임시 빌드 출력은 지웠다.

### EV-118 — TASK-024 S2-P 외부 경보 → 3초 뒤 강제 종료 정전 모의

- **방식(2026-11-22 Human 지시):** 실물 UPS 대신 프로세스 밖 구동기가 기록 중인 프로세스에 경보를 보내고, 정확히 3초 뒤 SIGKILL한다. EV-043은 프로세스가 경보를 스스로 만들고 sync 뒤 스스로 종료(exit 17)했는데, 이번에는 경보와 종료가 모두 밖에서 오고 종료 시점에 프로세스의 협조가 없다.
- **대상/환경:** `crates/dot-logger/examples/soak.rs`(`fe6f705`, 실행 바이너리는 fmt 정리 전 같은 논리), facade `Logger` 경로. 이 PC RT 커널 `7.0.0-43-realtime`, `DOT_LOGGER_PERF_RT=fifo`(제어 스레드 CPU 2·SCHED_FIFO 70·메모리 잠금), T500 ext4(`/home/lim8603/s3-data`), 링 1 GiB. 2026-11-22 10:40 KST 무렵 AI 실행.
- **부하:** TASK-024 대표 부하 — 10 ms 제어 루프(합성 작업 500 µs, 주기 보정)에서 256 B 기록 5,000건/s, 64 KiB 프레임 10건/s(zero-copy loan). 실측 쓰기 약 2.55 MB/s.
- **절차:** `soak power <parent> 15,30,45,60,75,90` — 매회 자식 `soak run`을 띄우고 지연 뒤 stdin으로 `alarm`을 보낸다. 자식(호스트 앱 역할)은 생산자를 멈추고 수락 개수를 출력한 뒤 남은 예산(3초 − 200 ms − 경과)으로 `Logger::shutdown`을 하고 종료하지 않고 대기한다. 구동기는 경보 3,000 ms 뒤 SIGKILL하고, 남은 `.mcap` 전부를 `NativeReader`·`LossReader`로 읽어 경보 시점 수락 기록 전부를 index·payload 패턴으로 대조한다.
- **결과: 6/6 Pass.** 모든 회차에서 kill 시점에 자식이 살아 있었고(3,000 ms), 생산자 정지 18~40 ms, `shutdown` 성공 확인 41~63 ms(예산 2,759~2,781 ms). 경보 전 수락 기록 59,900~434,800건(제어)·150~900건(프레임)이 누락·중복·손상 0으로 모두 파일에 있었다. 파일 4~27개, 읽기 실패·잘린 파일 0, 손실 보고 23~144개에서 0이 아닌 행 0. 거절 0, 제어 루프 deadline miss 0, 최악 응답 673~1,082 µs(기한 10 ms).
- **판정에 쓰는 범위:** 외부 경보 뒤 3초 안에 facade가 수락 기록 전부를 파일에 쓰고 동기화를 마치며, 그 뒤의 강제 종료가 그 기록을 해치지 않는다는 근거. SIGKILL은 OS 페이지 캐시를 버리지 않으므로 물리 전원 소실 내구성은 관측하지 않았다(`shutdown` 성공은 fsync 완료를 뜻하지만 디스크 캐시·전원 동작은 장비별이다, ADR-011 A-4). 고급 경로의 순위별 `notify_power`는 EV-043 범위에 그대로 있다. 원시 결과는 이 PC `/home/lim8603/s3-data/power-2026-11-22/power.jsonl`.

### EV-119 — TASK-024 S1 OS 간 파일 교환(Linux·Windows·macOS)

- **대상:** `crates/dot-logger/examples/os_exchange.rs`(`4ee4996`)와 CI `exchange-write`·`exchange-read`(Rust 1.96.0, release). 수정 커밋 `9f687dd`·`ad11ba3` 위의 run `44987267000`(2026-11-22 04:57~05:38 UTC).
- **기록 세트:** facade로 두 채널 — `exchange/fixed`(256 B, schema id·version 3, `jsonschema` descriptor 포함, Info, Normal) 30,000건, `exchange/blob`([u8] 512~4,096 B, Warn, Important) 10,000건. 시계는 고정값(mono·real 모두 쓰기 순서에서 계산)이라 세 OS가 같은 내용을 쓴다. 회전으로 OS마다 파일 4개.
- **결과: 9/9 Pass.** 세 OS가 각각 쓰고(4개 파일, 40,000건), 세 OS 각각이 세 OS의 출력 모두를 `NativeReader`로 기록 단위 대조했다 — 채널 등록(topic·schema id/version·encoding·descriptor·이름), payload 바이트, mono/real 시계, level, importance, session, 중복·누락 0. 손실 보고는 Linux 19·Windows 16·macOS 38개 모두 0인 행만, 일반 MCAP reader(`mcap::MessageStream`)의 topic별 개수도 세 OS 모두 같았다(`.logger/meta` 40,000, fixed 30,000, blob 10,000).
- **발견과 수정:** 첫 실행(run `44974563161`)에서 facade 파일 출력이 macOS·Windows에서 `start()`부터 `Unsupported`였다(여유 공간 조회 Linux 전용, Windows 디렉터리 동기화). [ADR-009 개정 2](../03_design_artifacts/adrs/ADR-009_storage_transport_toolchain.md#개정-2--macoswindows-파일-출력2026-11-22)로 `diagnostics::available_bytes`(Unix statvfs·Windows `fs4`)와 Windows 디렉터리 동기화 생략(NTFS 저널링)을 넣었다(`9f687dd`). 이어 run `44985700707`에서 드러난 Miri의 FFI 시험·Windows의 없는 경로 의미·calibrate Linux 전용 계약을 `ad11ba3`에서 정리했고, debug 쓰기가 Windows에서 `Capacity`로 거절돼 교환 작업은 release·속도 절반으로 바꿨다.
- **판정에 쓰는 범위:** 같은 기록의 OS 간 읽기/교환(ADR-006 결정 5, Tier 2 크로스 파일 판독)의 실행 근거. 성능·장기·전원은 범위 밖이다. 같은 run의 `contracts (ubuntu-24.04, 1.85.0)`는 이 변경과 무관한 `f19_reserve_shrinks_the_write_limit`(여유 공간을 두 번 재는 사이 병렬 시험이 파일을 지우면 깨질 수 있음)로 실패해 해당 job만 재실행했고 재실행은 Pass였다 — run 전체 Success. 이 시험은 간헐 실패로 보고, 24h 뒤 견고하게 고친다(project_state 다음 시작점).

### EV-120 — TASK-024 S4 24시간 soak(RT, T500)

- **대상:** `crates/dot-logger/examples/soak.rs`, HEAD `7ab23f5`에서 release 빌드(sha256 `342e6d0e87e13b62…`). 커널 `7.0.0-43-realtime`, 제어 스레드 SCHED_FIFO 70·CPU 2·`mlockall`. 출력 T500(루트 파일 시스템) `/home/lim8603/s3-data/soak-24h-2026-11-22`, 링 보존 16 GiB, 60초 표본 1,440개. 2026-11-22 16:57:23 → 2026-11-23 16:57 KST(86,400초).
- **부하:** facade 256 B 기록 5,000건/s(10 ms 주기 제어 루프, 매 주기 500 µs 합성 작업을 `calibrate_periodic`으로 보정) + 64 KiB 원본 대여 10건/s. 약 2.56 MB/s, 24h SSD 쓰기 약 220 GB.
- **실행 결과(`soak.jsonl` end):** `success: true`. 제어 431,970,050건·프레임 864,001건, 거절 0·0, deadline miss 0/8,639,401 주기, 최악 응답 1,940 µs(기한 10 ms). 셧다운 `Closed`, 기한 초과 없음, 총 432,834,051건 완료·failed/dropped/unknown 0, worker·IO 실패 없음, `soak.err` 비어 있음.
- **자원:** 디스크는 링이 찬 뒤(약 1.9시간) 16.86~16.88 GB(15.71~15.72 GiB ≤ 16 GiB), 파일 2,009~2,015개. fd는 5개로 유지되고 회전 순간 6개로 잡힌 표본이 1,440개 중 5개(모두 다음 표본에서 5). RSS는 시작 31,732 KiB, 링이 찬 직후 32,288 KiB, 종료 직전 32,616 KiB(2시간 단위 증가 100·40·4·16·8·4·0·8·8·4·4 KiB, 감소 없음, 변화 56번 모두 4~144 KiB 단위). 셧다운 뒤 RSS 19,608 KiB.
- **읽기 대조(2026-11-23, `soak verify <dir> 431970050 864001 --ring`):** Pass. 파일 2,009개 모두 읽힘(torn·unreadable 0), payload 손상 0·중복 0·외부 기록 0. 남은 기록은 제어 32,834,940건·프레임 65,671건(각각 마지막 약 1.82시간)이고 빠진 것은 앞부분(링 삭제)뿐, 중간 빈 곳 0. 손실 보고 10,582개 모두 0인 행. 대조는 16초·최대 RSS 43 MB(페이지 캐시에서 읽음).
- **RSS 원인 진단(2026-11-23, 1시간):** 24h 표본이 VmRSS 하나뿐이라 heap과 파일 매핑을 가르지 못해, soak에 카운팅 전역 할당기(살아 있는 바이트·표본 사이 최솟값·호출 수, `System` 위임)·RssAnon/RssFile·glibc `mallinfo2`·종료 전 `malloc_trim(0)`을 넣고(하네스 전용 `#[allow(unsafe_code)]`) 같은 부하·RT 설정으로 `/dev/shm`(링 256 MiB, SSD 쓰기 0)에서 3,600초 실행했다. 웹 조사(glibc arena 단편화 사례)도 같은 구분법을 권한다. 결과:
  - 살아 있는 heap의 표본 사이 최솟값이 360초부터 끝까지 13,065,088 B(또는 13,095,128 B)로 **바이트 단위까지 평평**했다. 회전(시간당 약 1,200번)·기록(1,800만 건)마다 몇 바이트만 새어도 보였을 것이다 → 누수 아님.
  - RSS는 360초 뒤 29,744 KiB로 고정(RssFile 4,164 KiB 고정, RssAnon 25,580 KiB). glibc arena 크기도 4,493,312 B로 고정이고, 그 안에서 in_use가 3.31 → 3.60 MB로 늘고 free가 같은 만큼 줄었다(스레드 캐시·단편화 재배치). `malloc_trim(0)`은 88 KiB를 돌려줬다.
  - 해석: 24h의 느린 RSS 증가는 glibc 할당기가 빈 조각을 들고 있다가 가끔 arena 끝 페이지를 새로 쓰는 것으로 보며(`mlockall`이라 새로 닿은 페이지가 모두 RSS에 잡힌다), Rust heap 증가는 없다. 24h 설정(링 16 GiB·파일 2,009개)의 heap을 직접 잰 것은 아니지만 코드 경로와 회전 빈도가 같다.
  - 부수 관측: 할당기 호출 초당 약 13,100번. 어느 스레드인지는 [TASK-039](../04_implementation/tasks/TASK-039.md)에서 확인한다. 진단 실행도 거절·miss 0, 최악 1,467 µs.
- **판정(S4 기준): Pass(AI 판정, S5 Human 리뷰).** 정상 부하 손실 0·추가 deadline miss 0·디스크 ≤ 링 상한·fd 증가 없음·회전 파일 전부 읽기 대조 Pass. RSS는 22시간 +328 KiB(1%)이고 원인이 누수가 아닌 할당기 보유로 확인돼 "증가 추세 없음"을 충족한 것으로 본다.
- **원시 결과:** [perf_runs/task024-2026-11-22](perf_runs/task024-2026-11-22/) — `soak-24h.jsonl.gz`(sha256 원본 `8b846ae0bf262981…`), `soak-24h-verify.json`, `soak-rss-diag-1h.jsonl`, EV-118 `power-s2p.jsonl`, S3 `soak-rehearsal-10min.jsonl`. 데이터 파일(16 GB)은 2026-11-23 지웠다.
- **범위:** RT 커널 한 대의 기록·회전 부하 장기 실행 근거. 요구의 "회전·조회·전송 포함" 중 조회·전송 동시 실행은 [TASK-040](../04_implementation/tasks/TASK-040.md)에 남는다. generic 커널 장기 행은 미실행. 물리 전원 소실은 범위 밖(EV-043·EV-118).

### EV-121 — TASK-038 calibrate 시험 견고화와 RUSTSEC-2026-0592 조치

- **TASK-038(`84d247b`):** `f19_reserve_shrinks_the_write_limit` 간헐 실패(EV-119)의 원인은 시험이 여유 공간을 잰 뒤 `Calibration::run`이 다시 재는 사이에 다른 쓰기가 남는 공간을 바꾸는 것이다. 재현: 수정 전 바이너리를 `/tmp`(tmpfs)에 4 MiB 파일을 쓰고 지우는 백그라운드 프로세스 4개와 함께 1,000번 실행 → 18번 실패(`bytes <= 2 MiB`). 병렬 시험만으로는 300번 중 0번. 수정: 디스크에 쓰는 시험 6개가 한 잠금을 잡고, 판정을 `run`이 본 여유 공간(`host().free_bytes`) − reserve와 정확히 같은지로 바꾸고, 여유를 16 MiB로 넓혔다. 같은 조건에서 단독 1,000번·바이너리 전체 300번 실패 0. 1.85·1.96 clippy·시험 Pass.
- **RUSTSEC-2026-0592(`f30ae5a`):** run `45179903965`의 audit이 새 공지(`url` 2.5.8, 중첩 `blob:` URL에서 `Url::origin()` 스택 오버플로)로 실패했다. `url` 2.5.9(`form_urlencoded` 1.2.3)로 lock만 갱신, MSRV 1.63이라 1.85 유지. 1.85·1.96 `check --workspace --all-targets --all-features` Pass, 로컬 `cargo audit --deny unsound`는 허용된 `paste` 경고 1개만 남음. 워크스페이스 전체 시험(1.96, all features) 743 Pass·0 Fail·5 ignored.
- **관찰:** 같은 날 첫 전체 실행에서 `dot-logger-cli` `cli_tail_acks_only_after_successful_stdout_handoff`가 종료 코드 단정(cli.rs:1133)에서 1번 실패했고, 단독 20번·CLI 바이너리 전체 15번·전체 재실행에서는 재현되지 않았다. `url`과 무관한 타이밍 간헐 실패로 보고 TASK-038에서 추적한다.
- **CI:** `84d247b` run `45179903965`(audit 외 진행 중), `f30ae5a` run `45181597098` 결과는 다음 세션에서 확인한다.

### EV-122 — REV-072 조치(RV-193~201)

- **대상:** `156bd68`(코드)와 같은 세션의 문서 커밋. 이 PC(Ubuntu, 7.0.0-43-realtime 부팅 상태, x86_64), 빌드 `/data/build/target`, 교차 검사 `/data/build/target-cross`. AI 실행, 2026-11-23 #002.
- **판정:** 9건 모두 수용. RV-196은 같은 사유로 잠긴 시험(tc_017 facade 1, calibrate f20, CLI revision 4)까지 넓혔고, RV-201의 내부 `version` 지정은 MS-010 3단계로 이관. RV-193·194는 문서 정렬(동작 변경 없음). 항목별 내용은 [REV-072](reviews/REV-072_POST_GATE4_PLATFORM_SOAK_S2_REVIEW.md) §4 C.
- **Red → Green:**
  - RV-197: `x86_64-unknown-linux-musl` 대상 `cargo build --example soak`이 조치 전 `undefined reference to mallinfo2 / malloc_trim`으로 링크 실패 → 조치 후 Pass. (`clippy`는 링크하지 않아 조치 전에도 통과하므로 판정에 쓰지 않음.)
  - CI 실패 재현: `f30ae5a` run `45181597098`의 macOS·Windows `contracts`가 Clippy 단계에서 실패했다. 조치 전 HEAD를 `aarch64-apple-darwin` 교차 Clippy로 돌리면 `tc_013_calibrate.rs:23 function disk is never used`(`84d247b` TASK-038이 추가한 도우미를 쓰는 시험이 모두 Linux 전용). RV-196의 f20 가드 해제 뒤 macOS·Windows 교차 Clippy Pass.
  - RV-195: 시험이 모든 OS에서 없는 경로 `NotFound`를 단정(Windows 실행은 CI).
- **로컬 회귀:** 두 Rust(1.96.0·1.85.0) 각 **743 Pass, 실패 0, 5 ignored**(워크스페이스 all features). Clippy `-D warnings` 두 버전(Linux)과 1.96.0 macOS·Windows 교차, fmt, strict rustdoc, `api-consumer --features remote` 실행, 통합 표면 검사(README 레시피) Pass. `clean-build-cache.sh` 인자 거절 3종·정상 dry-run 확인. Linux는 `MUTEX_BYTES` 0이라 RV-199로 예약이 바뀌지 않는다.
- **판정에 쓰는 범위:** 교차 Clippy는 타입 검사·lint 근거일 뿐이다. macOS·Windows에서 새로 켜진 facade·CLI·소비자·RT 할당 시험의 실행, 외부 소비자 3 OS, Windows `available_bytes` 동작은 CI run `45186126649`가 맡는다.
- **CI:** run `45186126649`(`156bd68`)에서 새로 켠 시험 중 macOS·Windows f11(worker CPU는 Linux 전용)·Windows f9(디렉터리 sync 실패 주입, Windows는 디렉터리 sync 없음)가 실패 → `00f53cd`에서 해당 플랫폼으로 한정. run `45189880533`에서 Windows f15 시간 기준(약 24 s > 10 s) → `4721903`, run `45195150611`에서 macOS f15(11~12 s) → `2a63fd8`에서 Linux만 단정. 모두 플랫폼 차이이며 제품 결함 없음. 최종 확인 run `45197725224`(`9c868a6`, S2 하네스 포함)은 macOS `contracts` 두 작업이 viewer `last_lease_can_be_replaced_at_the_feed_limit` 5초 초과로 실패했다. 위의 「제품 결함 없음」과 달리 이것은 RV-199 조치가 만든 제품 회귀(macOS viewer 실시간 구독 전부 거절)였다 → [EV-124](#ev-124).

<a id="ev-124"></a>
### EV-124 — RV-199 뒤 macOS viewer 실시간 구독 회귀 수정

- **대상:** 이 세션의 코드 커밋. 이 PC(Ubuntu, 7.0.0-44-realtime 부팅 상태, x86_64), 빌드 `/data/build/target`, 교차 검사 `/data/build/target-cross`. AI 실행, 2026-11-24 #001.
- **증상:** CI run `45197725224`(`9c868a6`) macOS-15 `contracts` 1.85.0·1.96.0이 「Client, CLI and viewer tests」 단계에서 `tests::last_lease_can_be_replaced_at_the_feed_limit` 하나로 실패(`tests.rs:114` `subscriptions()`의 5초 `Elapsed`). Ubuntu·Windows는 Pass. 이 PC에서는 단독 60회·3 CPU 묶음 20회 모두 Pass(시험 1회 약 10 ms)로 재현되지 않아 타이밍 문제가 아니라 플랫폼 차이로 봤다.
- **원인:** `156bd68`(RV-199)이 `Reassembler::new` 예약에 `MUTEX_BYTES`(Apple 64 B, 그 밖 0)를 더했다. viewer `Bridge::new`는 `LiveBudget`을 `feeds × records × (record_bytes + 1024)`로 딱 맞게 잡으므로, macOS에서는 첫 구독부터 예약이 64 B 모자라 `Limit`으로 거절되고 재시도만 반복한다. 시험만이 아니라 macOS viewer의 실시간 구독이 모두 실패하는 제품 회귀다(v0.1.0 이후 미릴리즈 변경이라 배포본에는 없음). EV-122 회귀는 Linux에서만 돌아 `MUTEX_BYTES`가 0이었다.
- **조치:** 예약량 공식을 코어 한 곳에 두고 공개했다 — `Reassembler::reservation_bytes(records, max_record_bytes)`(`new`가 같은 함수 사용), client `ReceiverConfig::reservation_bytes()`. viewer는 `feeds × limits.reservation_bytes()`로 `LiveBudget`을 잡는다(`e20aef4`). 자가 점검에서 viewer `Options::validate`의 256 MiB 상한도 같은 페이로드 공식 사본임을 찾아 `Options::live_bytes` 하나로 검증과 예약을 묶었다(`641929c`). `LiveBudget::new` 문서에 이 크기 산정법을 적고 CHANGELOG Added에 기록. 그 밖에 예약량을 밖에서 맞춰 잡는 사용처는 없다(나머지 시험·CLI는 MiB 단위 여유 예산). 코딩 규칙에 「예약량 변경 시 밖의 사용처 확인, 코어가 예약량 함수를 공개」를 더했다.
- **Red → Green(Linux에서 macOS 조건 모사):** `MUTEX_BYTES`를 임시로 64로 바꾸고(확인 뒤 원복, diff 없음) 조치 전 `bridge.rs`로 viewer 시험 → `last_lease_can_be_replaced_at_the_feed_limit` FAILED, `tests.rs:114:6`, 5.00 s(CI와 같은 증상). 조치 후 같은 조건에서 23 Pass.
- **새 시험(모든 OS에서 의미 있음):** core `receiver_reservation_bytes_match_what_a_receiver_reserves`(공개 함수 값 = `new`가 실제 잡는 양, 잘못된 입력·넘침 거절), client `budget_sized_from_reservation_bytes_admits_exactly_that_many_receivers`(그 크기의 `LiveBudget`이 수신기를 정확히 N개 받고 N+1번째는 `Limit`).
- **로컬 회귀:** 두 Rust(1.96.0·1.85.0) 각 **745 Pass, 실패 0, 5 ignored**(워크스페이스 all features, 743 + 새 시험 2). client 기능 없는 시험, Clippy `-D warnings` 두 버전 × Linux·macOS·Windows 교차(빈 object 대체 컴파일러·archiver, MSVC `-out:` 형식 포함), fmt, strict rustdoc(전체·core 단독), 통합 표면 자가시험·검사 Pass. feature 조합 검사는 로컬에서 돌리지 않았다(변경이 `remote` 모듈 안이라 CI에 맡김).
- **같은 유형 점검:** 코어 `reserve()` 호출 12곳 중 hub·writer·query·recovery는 공개 예약량 함수와 같은 값을 쓰고, CLI·시험도 그 함수를 쓴다. influxdb 예약에는 잠금이 없어 플랫폼에 따라 값이 바뀌지 않는다. 공식을 밖에서 베낀 곳은 viewer뿐이었다.
- **CI:** run `45365551552`(`e20aef4`)은 macOS 1.85.0이 러너 미배정(「The job was not acquired by Runner … even after multiple attempts」, 시험 단계 미실행)으로 cancelled, 나머지 15개 Pass. run `45370553005`(`641929c`)은 **16개 작업 모두 Pass** — macOS 1.85.0·1.96.0 `contracts`에서 viewer 시험 포함 통과. → REV-072 Closed, TASK-038 Done(2026-11-24 위임 수락).
- **판정에 쓰는 범위:** macOS 실행 근거는 이 커밋의 CI run이다. 로컬 모사는 `MUTEX_BYTES` 값만 바꾼 것으로 Apple std `Mutex` 동작 자체를 재현하지 않는다.

<a id="ev-123"></a>
### EV-123 — TASK-024 S2 장애 주입(F1~F5)

- **대상·환경:** 하네스 `examples/soak.rs`(S2 옵션·`inspect`)와 `scripts/soak-faults.py`(같은 세션 커밋), 제품 코드는 `4721903` 기준(S2 동안 제품 변경 없음). 이 PC(Ryzen 7 H 255, `7.0.0-43-realtime`, `powersave`), RT 설정(제어 스레드 FIFO 70·CPU 2·mlock), 대표 부하(EV-120과 같음: 제어 256 B 5,000/s, 프레임 64 KiB 10/s). 2026-11-23 23:17~23:43 KST, AI 실행. 결정 D1=Docker·D2=tc_008 갈음·D3=현재 동작 기록(2026-11-23 Human), F1의 권한 있는 보조 컨테이너는 Human 승인. 판정 결과는 [perf_runs/task024-s2-2026-11-23](perf_runs/task024-s2-2026-11-23/README.md).
- **공통:** 모든 시나리오에서 제어 루프 deadline miss **0**(최악 응답 677~1,822 µs, 주기 10 ms), 살아 있는 heap 증가 최대 7.6 MB(F1 제한 중 버퍼)이고 끝에는 기준선 +1 MiB 안으로 돌아옴.

| # | 장애 | 결과 | 핵심 수치 |
|---|---|---|---|
| F1 | 느린 파일(Docker, T500 쓰기 1 MiB/s 186 s, `io.max` 실행 중 전환) | **Pass** | 제한 중 거절 제어 492,790(`SubmissionRejected/CompletionCapacity`)·프레임 1,394(`AcquireRejected/Capacity`) = 손실 보고 합계, 제한 전 거절 0, 해제 뒤 배출 후 거절 멈춤, `SyncOverdue` 관측, `failed_records` 0, 파일 빈칸 0(수락 972,210건), 종료 성공 |
| F2a | 느린 구독자 8 s 정지 × 3(프레임 채널) | **Pass** | Gap: 같은 스트림 유지·gap 이벤트 229·재개 뒤 계속 수신. Disconnect: 정지 중 끊김(CLI `outcome: unknown`, exit 3). 파일 손실·거절 0 |
| F2b | 120 s 정지 | **Pass** | 두 정책 모두 재개 뒤 끊김(`unknown`), 재접속 뒤 수신. 파일 손실 0 |
| F3a | 공간 부족(probe, tmpfs 512 MiB) | **Pass** | 압박 중 자기 닫힌 파일 전부 삭제 → 실패 562,774건 = 손실 보고 `OutputFailed/Adapter` = 파일 빈칸(제어 561,650 + 프레임 1,124). 채움 삭제 뒤 실패 멈춤, 출력은 실패 아님, 상태 `Degraded(RecordsFailed)` 고착, 종료 `is_success() == false`(설계대로) |
| F3b | 실제 ENOSPC(tmpfs inode 고갈, 바이트 여유 370 MiB) | **Pass**(현재 동작 기록, D3) | 장애 2 s 안에 `Failed(IoPoisoned)`, inode를 돌려줘도 고착, RT 수락 계속(제어 1,485,000건), 실패 1,193,131건 = 종료 보고 `totals.failed` = `required.failed` |
| F4 | 네트워크(socat 프록시) | **Fail 1항목** | kill: 구독자가 즉시 `io_or_transport`(exit 4)로 끝나고 재접속 뒤 수신. **조용한 정지(SIGSTOP 15 s): 구독자가 감지하지 못함** — 클라이언트·서버 모두 keepalive가 없고 CLI는 명령 기한(`--timeout-ms`)에만 의존. 재개 뒤에는 서버가 이미 닫은 구독이 `unknown`으로 끝남. 파일 손실 0 |
| F4-DB | DB 단절 | 미실행(D2) | DB 장시간 단절은 실행하지 않았고 tc_008 단기 가짜 서버 시험(멈춤·포화·타임아웃)으로 갈음. facade에는 DB 출력이 없다 |
| F5 | 경보 없는 SIGKILL 6회(7~37 s) → 읽기 → 재시작 | **Pass 6/6** | 복구된 제어 기록이 sync 하한보다 많고(예: 37 s — 하한 164,950 ≤ 복구 175,100 ≤ 상한 177,754) 모두 0부터 빈칸 없음, 닫힌 파일 온전, 찢어진 `.active` 0(페이지 캐시 유지), 같은 디렉터리 재시작 시 새 세션·정상 종료. **범위(2026-11-26 REV-073 RV-204):** SIGKILL은 페이지 캐시를 남기므로 이 결과는 프로세스 종료 뒤 읽을 수 있는 데이터의 관측이다. 「sync 하한」은 직전 sync 완료 전 수락 수(큐에 남은 기록 포함)라 느슨한 추정이며, 마지막 완료 sync의 내구성을 단정하지 않는다. 당시 하네스는 sync 시각을 stdout 수신 시각으로 역산하고 SIGKILL 종료 코드를 확인하지 않았다(이후 수정) |

- **설계와 달라진 점:** [TASK-024 §하네스 구현](../04_implementation/tasks/TASK-024.md#하네스-구현2026-11-23--설계와-달라진-점) — F3b는 바이트 경합 대신 inode 고갈, F5는 `NativeReader`로 `.active` 읽기, 구독자는 프레임 채널.
- **사고(같은 날):** 첫 하네스가 tmpfs를 chroot 밖 경로에 마운트해 F3a·F3b 디버그 채움이 호스트 루트(T500)에 들어갔다(여유 16 MiB까지, 이어 832 GB 파일로 100%). 즉시 삭제(`fallocate`라 데이터 쓰기 없음). 수정 뒤 채우기 직전 같은 chroot 안에서 tmpfs·크기를 확인하고, 본 실행 동안 루트 여유는 851,764~852,216 MiB(F1의 의도된 쓰기만).
- **관측(기능 논의 안건):** ① 원격 구독의 조용한 단절 감지 없음(keepalive) ② `IoPoisoned` 뒤 RT 수락 지속·세션 내 회복 없음 ③ `Degraded(RecordsFailed)` 고착이 `SyncOverdue`를 가림 ④ 외부 공간 압박 시 링이 자기 이력을 모두 지움 ⑤ 재시작 시 `.active` 자동 복구 없음 ⑥ CLI `tail` 종료 결과가 `Gone`·초과 끊김을 `unknown`으로만 보고 ⑦ (CI) Windows에서 짧은 대기가 타이머 해상도로 늘어 작은 슬롯 설정의 처리량이 낮음(tc_013_preset f15 약 24 s).

<a id="ev-125"></a>
### EV-125 — TASK-039 스레드별 할당 경로(대표 부하)

- **대상·환경:** `examples/soak.rs`(이 세션 커밋, 하네스 전용 변경), 제품 코드 `641929c`. 이 PC(`7.0.0-44-realtime`), `DOT_LOGGER_PERF_RT=fifo`(제어 스레드 FIFO 70·CPU 2·mlock), 출력 `/dev/shm`(링 256 MiB, SSD 쓰기 0), 대표 부하(EV-120과 같음). 2026-11-24 #001 AI 실행. `soak run /dev/shm/task039 300 10 256`.
- **계측:** 카운팅 할당기가 스레드마다 첫 호출 때 슬롯(const thread local)과 OS tid를 잡고 할당·해제 수와 바이트를 정적 배열에 센다(할당기 안 할당 없음). 표본이 `/proc/self/task/<tid>/comm`으로 이름을 붙인다. soak 제어·프레임 스레드에 `soak-control`·`soak-frame` 이름을 붙였다.
- **결과(20~300 s, 280초 구간):**

| 스레드 | 할당 | 해제 | 평균 크기 | 비고 |
|---|---|---|---|---|
| `soak-control`(RT, `try_log` 5,000건/s) | **0** | **0** | — | 시작 18회는 보정·스레드 준비 |
| `soak-frame`(RT, 64 KiB 대여 10건/s) | **0** | **0** | — | 시작 1회 |
| `dot-logger-host` | 2,803,189(10,011/s) | 280 | 304 B | `routing::take_shared` — 기록마다 페이로드 복사본(`Box<[u8]>`)과 `Arc<SharedPayload>` |
| `dot-logger-io` | 884,334(3,158/s) | 3,062,940(10,939/s) | 841 B | 쓰기 배치·MCAP chunk. host가 만든 공유 페이로드를 쓰고 난 뒤 해제 |
| soak 메인 | 11,050(39/s) | 9,228 | 89 B | 하네스 표본(`/proc` 읽기) |

  실행 `success: true`, 거절 0, deadline miss 0/29,700, 최악 응답 1,049 µs. 분포는 REV-072 §5A 정적 분석(host 약 10,010/s·IO 약 3,100/s)과 맞다. 같은 계측의 첫 300초 실행도 같은 값(host 10,011/s, RT 0)이었다.
- **회귀 판정 추가:** 제어·프레임 스레드가 보정을 마치고 정상 루프에 들어갈 때(`heap::rt_begin`) 기준을 잡고, 부하를 멈추기 전에 증가분을 읽어 end 줄 `rt_heap`에 남긴다. 0이 아니면 `run`이 실패한다(경보 모드 제외). Red: 제어 루프에 임시 `vec![0_u8; 8]` → 20초 실행이 `rt_heap` 할당·해제 1,699회로 실패(exit 4). Green: 원래 코드 0·0, 성공. 1.0.0 직전 24h 재실행(T8)에도 이 판정이 들어간다.
- **판정:** 제어 경로(`try_log`)와 원본 대여 경로는 대표 부하에서 heap을 쓰지 않는다 — NFR-001 숨은 지연 원인 없음. 할당은 RT가 아닌 host·IO 스레드뿐이고 `SharedLedger` 예산 한도 안이다.
- **host·IO 할당 감축 제안: 지금은 하지 않음.** RT가 아닌 스레드에서 초당 약 1.3만 회(CPU 대략 0.1~0.2%)이고, 24h RSS 변화(+1%)는 할당기 보유로 확인됐다(EV-120). 재검토 조건: TASK-042 지연 분포에서 host 처리 속도가 `try_log` 거절에 영향을 줄 때, 또는 할당기 없는 대상 지원 요구가 생길 때(T4 slot 직접 encode와 함께 본다).
- **검사:** fmt, clippy `-D warnings`(1.96.0·1.85.0, `-p dot-logger --all-targets --all-features`), musl 대상 soak 빌드(RV-197) Pass.
- **원시 결과:** [perf_runs/task039-2026-11-24](perf_runs/task039-2026-11-24/) — `alloc-threads-300s.jsonl`, `rt-heap-red-20s.jsonl`, `rt-heap-green-20s.jsonl`.

### EV-126 — TASK-040 조회·전송을 섞은 4시간 실행(RT, T500)

- **대상·환경:** 제품 코드 `641929c`(하네스 `29c302e`). 이 PC(`7.0.0-44-realtime`), `--rt`(제어 FIFO·mlock), 링 16 GiB를 T500(`~/s3-data/task040-2026-11-24`)에. 대표 부하(EV-120과 같음: 256 B 5,000건/s + 64 KiB 10건/s). 2026-11-24 22:43~2026-11-25 02:43 KST, 14,400 s. SSD 쓰기 약 30 GB(페이로드 27.9 GB + 틀). `scripts/soak-mixed.py ... --seconds 14400 --ring-mib 16384 --sample-s 60 --events 1800,9000,7200 --reader-s 300 --status-s 60 --rt`.
- **동시 경로(S0 결정):** ① 다른 프로세스(`soak reader`)가 300 s마다 닫힌 파일을 새것부터 통째로 읽어 대조 ② CLI `tail` 2개(제어 채널 메타데이터, 프레임 채널 원본) + GetStatus 60 s마다 ③ `mark_event` 30분마다(창 ±30 s, 보호 9,000 s, 홀수 번째는 7,200 s 뒤 `release_event`). 링은 약 1.9시간 뒤 가득 차 나머지 약 2시간은 삭제·조회·구독이 겹쳤다.
- **결과 — 13개 판정 중 12 Pass, 1 Fail(하네스 크기 오류):**

| 항목 | 결과 |
|---|---|
| 기록 | 제어 71,965,050·프레임 144,001, 거절 0, deadline miss 0/1,439,301, 최악 응답 1,462 µs. 종료 보고 `Closed`, 완료 72,109,051 = 기록, 실패·drop·unknown 0 |
| RT 스레드 heap | 제어·프레임 할당·해제 0·0(EV-125 판정) |
| 디스크·메모리 | 최대 16,878,991,624 B ≤ 링 17,179,869,184 B. RSS 38,796 → 39,616 KiB(첫 시간 뒤 평평), fd 고정 |
| 외부 조회 | 48회 모두 온전: 파일 73,385개·614.8 GB 읽음, 찢김·손상·외부 기록·파일 안 빈칸·손실 행 0. 열기 전에 사라진 파일 80(링 삭제 경합, 정상), 읽는 중 삭제 0. 여유 공간 최소 873 GB |
| 원격 구독 | 제어 3,245,124건 수신(나머지는 gap — CLI가 5,000건/s를 다 받지 못함, TASK-024 S2와 같음), 지연 p50 12.9·p99 16.4·최대 24.6 ms, 재접속 약 217 ms. 프레임 143,823건, gap 0, 지연 p50 12.2·p99 14.4·최대 25.9 ms, 재접속 약 299 ms, 정상 재시작 96회 |
| 상태 조회 | 239회 모두 응답, p50 4.7·최대 6.1 ms |
| 이벤트 보호 | 표시 7·해제 2 모두 수락 |
| 남은 기록 | 파일 2,013개 온전. 제어 = 빈칸 없는 꼬리(39,373,855~끝) + 섬 1개(35,809,272~36,119,946) — 표시 4(7,200 s, 35,965,000 ± 150,000)의 창과 겹침. 표시 1·3은 해제, 2는 보호 만료로 지워졌고 5~7은 꼬리 안 |
| **구독 예상 밖 종료** | **Fail 1건** — 제어 `tail` 첫 세션이 478,530건에서 `outcome: limit`(exit 3)로 끝남 |

- **Fail 원인:** 하네스가 준 `--max-output-bytes 256 MiB`(CLI 출력 상한)에 닿았다. gap 줄은 기록마다 하나로 묶이지 않아(첫 세션 gap 630,866줄 > 기록 478,530) `--limit 500000`으로는 상한을 막을 수 없다. 리허설 3에서 잰 줄 크기(기록 약 412 B, gap 약 112 B)로 첫 세션 출력이 약 267.9 MB = 상한 268.4 MB − 예약 512 B와 맞는다. CLI는 문서대로 동작했고 제품 결함이 아니다. 구독자는 다시 붙어 계속 받았다(재시작 7회, 나머지는 `record_limit` 정상 종료와 실행 끝 서버 종료).
- **조치(`b389360`):** 출력이 상한에 닿아 `limit`로 끝난 세션은 재시작으로 세고(`output_cap_ends`), 그 밖의 `limit` 종료(서버 구독 한도 등)는 계속 예상 밖으로 판정한다. 세션마다 출력 바이트와 요약을 남기고 제어 `--limit`을 200,000으로 낮췄다. 리허설 3(`/dev/shm` 20분, 링 1 GiB, 이벤트 300/600/300 s): 13개 모두 Pass, 제어 200,000건 세션 112,697,431 B `record_limit` 정상 종료, 상한 종료 0.
- **판정:** 조회·구독·상태·이벤트 보호를 링 삭제와 함께 4시간 돌려도 기록 손실·거절·miss·RT heap 사용이 없고, 다른 프로세스가 읽은 파일과 남은 파일이 모두 온전하며, 보호한 창만 섬으로 남는다. 4시간 재실행은 하지 않는다 — 실패 항목은 하네스 판정 크기 오류이고 고친 하네스로 1.0.0 직전 24h(T8)를 돌린다. 「회전·조회·전송 포함 24시간」은 T8이 충족한다. DB 내보내기는 facade에 출력이 없어 제외(기능 논의 안건).
- **관찰(기능 논의 안건 근거):** CLI 출력 상한 도달과 서버 구독 한도가 모두 `outcome: limit`·exit 3이라 호출자가 출력 바이트를 세야 구분된다 — 이미 올린 「원격 구독 실패 원인 구분」 안건의 CLI 쪽 사례.
- **원시 결과:** [perf_runs/task040-2026-11-24](perf_runs/task040-2026-11-24/) — `result.json`, `soak.jsonl`, `reader.jsonl`, `tail-frame.jsonl`, `tail-control-summaries.jsonl`(제어 `tail` 원본 379 MB는 gap 줄뿐이라 요약만), `rehearsal3-20min-result.json`. 링 데이터 16 GiB는 판정 뒤 삭제했다(EV-120과 같음).

### EV-127 — CI 시간 의존 시험 2건 수정

- **증상:** `76aa6c1` 수동 CI(run `45395881870`)의 ubuntu 1.85.0에서 `a_closed_connection_with_queued_acks_reports_unknown_not_disconnected`가 `Err(Disconnected)`, `29c302e` push CI(run `45406299114`)의 같은 작업에서 `f17_continuous_load_keeps_periodic_syncs_and_drops_nothing`이 마지막 sync 경과 531 ms(> 500 ms)로 실패. 나머지 15개 작업은 Pass.
- **원인 1(client):** `handoff`는 진행 중인 ACK RPC가 없으면 ACK를 바로 보낸다. 루프백에서는 `disconnect` 전에 서버가 확인할 수 있고, 그러면 확인 안 된 ACK가 없으니 `Disconnected`가 맞는 답이다. 시험이 ACK가 아직 대기 중이라고 가정했다. 제품 동작은 맞다.
- **원인 2(f17):** 제품의 늦음 기준은 `4 × sync_every + 1 s`(시험 설정에서 1.2 s)인데 시험은 500 ms를 요구했다. 속도 제한 없는 부하에서 sync 한 번은 직전 sync 뒤 쓴 양을 디스크가 내리는 시간이 걸린다(공유 CI 러너 약 0.5 s). 최근 CI 이력에서 첫 실패.
- **조치(`3245c20`):** client 통합 시험은 `AcknowledgementUnknown`, 또는 서버가 ACK를 확인했을 때(`acknowledged() == 1`)만 `Disconnected`를 허용한다(`next`·`handoff` 둘 다). 새 unit 시험 `next_on_a_closed_connection_reports_unsettled_acks_as_unknown`이 서버 없이 대기 중·진행 중·확인됨 세 경우를 고정해 RV-191 판단을 확인한다. f17은 부하 중 sync가 계속 완료되는지와 마지막 sync 경과가 늦음 기준(1.2 s) 안인지를 본다. 첫 수정은 연속 표본 사이 경과가 줄어든 횟수로 완료를 셌는데, `3245c20` CI(run `45455884515`) Windows 1.96.0에서 표본이 드물어 「완료 0」으로 실패했다(이전 판정은 Windows에서 통과 — sync는 일어났다). `9852f96`에서 표본마다 마지막 sync 완료 시각(표본 시각 − 경과)을 구해 가장 늦은 것이 부하 0.5 s 뒤인지 보도록 고쳤다. Red: sync 주기 10 s → 실패. 표본 사이 400 ms 지연(드문 표본 모의) → Pass. 예전 결함(빈 큐를 기다리다 만료)은 부하 중 완료가 없어 실패한다.
- **검사:** client 전체(`--all-features`) Pass, 통합 시험 5회 반복 Pass, `tc_013_facade` 43 Pass, fmt, clippy `-D warnings`(1.96.0 workspace, 1.85.0 `dot-logger`·`dot-logger-client`). `9852f96` 뒤 f17 5회 반복·`tc_013_facade` 43 Pass, clippy 두 Rust. **CI `9852f96`(run `45470146947`): 16개 작업 모두 Pass**(3 OS × 2 Rust contracts·exchange·audit·raw-memory·integration-surface).
- **후속(`77d4d81`, 2026-11-25):** 과거 CI 실패 이력을 다시 보다가 같은 가정(ACK가 아직 미확인)을 한 시험 2건을 더 고쳤다. `stream_end_with_unsettled_acks_reports_unknown_not_a_clean_end`는 2026-11-23 Windows CI(run `45179903965`)에서 실제로 실패했다 — 두 ACK가 먼저 확인되면 미확인이 없으니 `next`가 서버 종료(`Err(Remote(Gone))`)를 알리는 게 맞다(100 ms 지연으로 재현). `pipelined_handoffs_…`의 `flush`도 마지막 ACK가 끊기 전에 확인되면 `Ok`가 맞다(예전 단정은 지연을 넣으면 실패). 둘 다 「ACK가 모두 확인됐을 때만 정상 종료·`Gone`·`Ok` 허용, 아니면 `AcknowledgementUnknown`」으로 바꿨다. 강제 지연 실행·평소 20회·client/CLI/viewer 전체(두 feature 구성)·fmt·clippy 두 Rust Pass.
- **후속(`1795bc1`, 2026-11-25):** `e595dd0` CI(run `45610049980`) Windows 1.85.0 shard 0에서 `f32_a_marked_event_window_survives_ring_deletion`이 `mark_event()` → `Err(Failed)`로 실패. IO 스레드는 표시 요청을 자기 턴 사이에만 처리하고, 공유 CI 디스크에서 sync 하나가 문서화된 응답 한도(`4 × sync_every + 1 s`, 시험 설정 1.08 s)를 넘을 수 있다 — 문서대로의 `Failed`(출력은 정상). facade 이벤트 시험의 표시를 보조 함수로 바꿔, `Failed`이고 모든 출력이 정상일 때만 최대 5번 다시 묻는다(출력 실패·다른 오류·계속되는 시간 초과는 그대로 돌려줌). 검증: 첫 표시 응답을 임시로 1.5 s 늦추면 직접 호출은 CI와 같은 자리에서 실패하고 보조 함수는 통과(지연은 되돌림). facade 43개 5회 Pass, fmt·clippy 두 Rust.

### EV-128 — CI 실행 시간 단축(151분 → 56분)

- **측정(run `45470146947`):** 전체 2시간 31분. Windows contracts 150.8분(1.85.0 95.7분) — 그중 「feature 조합」 단계 143.3분: 18개 조합마다 약 8분(빌드 1~2분 + 시험 약 6분), 시험 시간의 거의 전부가 `tc_013_facade`(Linux 약 5 s, Windows 371 s). Miri(raw-memory) 65.0분 — 그중 29.8분이 unit 시험 하나 `storage::reserve_tests::concurrent_reservations_within_the_limit_never_report_busy`(스레드 8 × 20,000회 × seed 8).
- **Windows 원인 측정(임시 브랜치 `ci-probe-windows`, 측정 뒤 삭제):** 느린 시험을 단독·직렬로 실행: f18 153 s·f32 134 s·f34 98 s·f33 72 s·f20 24 s·preset f15 15 s. facade 전체 직렬 456 s·병렬 379 s — 경합이 아니라 대기 시간에 묶인다. 작은 기록·링 회전 시험이 host·IO의 짧은 대기(`idle_wait` 1 ms·`batch_wait` 10 ms)가 Windows 타이머 해상도로 길어져 느리다(f18은 슬롯 4,096개에서도 약 1,300건/s). 기능 논의 안건 「Windows·macOS 짧은 대기 해상도」의 근거로 붙였다.
- **조치(`42a033a`) — 검증 범위 유지:** ① `check-feature-matrix.py --shard K/N`(K, K+N, … 번째 조합; protocol 검사는 shard 0, 소비자 검사는 마지막 shard). Windows는 3개 병렬 작업으로 나누고 나머지 단계(fmt·외부 소비자·client/CLI/viewer·clippy·doc)는 OS·Rust마다 한 번(Windows는 shard 1). 모든 조합이 모든 OS·Rust에서 그대로 돈다. 로컬에서 shard 2/3(6개 조합 + 소비자) Pass, 잘못된 shard 거부 확인. ② 위 Miri 시험만 Miri에서 300회(native 20,000회 유지). Red: 예전 결함(CAS 경합 패배를 `Busy`로 보고)을 넣으면 Miri seed마다 `Busy` 약 2,000건으로 실패. Green: seed 8개 약 7 s.
- **결과(run `45584562699`, `42a033a`): 19개 작업 모두 Pass, 56분.** Windows shard 26.5~56.0분, macOS 32~39분, Linux 19~21분, raw-memory 65.0 → 23.0분. 작업 수 16 → 19.
- **남은 것:** 가장 긴 작업은 여전히 Windows(대기 해상도). 근본 조치는 제품 쪽이라 기능 논의에서 다룬다.

- **판정 보강(2026-11-26, REV-073 RV-205·206):** 이 실행의 판정은 당시 하네스 기준이다. 이후 `soak-mixed.py`는 워커 예외·생존 기간·최소 호출/회차 수, 두 채널 꼬리, 종료 때 보호 중인 창 전체 보존, 손실 판독 오류를 판정에 넣었다. T8 24h 재검증은 보강된 판정으로 한다.

<a id="ev-129"></a>
### EV-129 — TASK-042 `try_log` 지연 분포(RT/generic × `powersave`/`performance`)

- **대상·환경:** 하네스 `perf_baseline --latency`(`0012ef8`, [TASK-042 S1](../04_implementation/tasks/TASK-042.md#s1-하네스--2026-11-25)), 라이브러리·하네스는 네 실행 모두 같다 — ①② `0012ef8`(`dirty: true`는 추적 안 한 `__pycache__`), ③-a `826fb47`, ③-b `cc52ff2`. 그 사이 변경은 머리줄 EPP 기록(`e595dd0`)·`rt-boot.sh generic`(`5f06969`)·facade 시험(`1795bc1`)뿐이다. 이 PC(ADR-011) AMD Ryzen 7 H 255, SMT·boost on, `7.0.0-44-realtime`·`7.0.0-44-generic`, Rust 1.96.0 release. 측정 스레드 `SCHED_FIFO` 70·CPU 2·mlock, 기록은 `/dev/shm` 링 1 GiB(쓰는 프로세스가 tmpfs·여유 확인). J의 IO 부하는 같은 logger의 두 번째 출력(SSD 디렉터리, ③-b는 `/data/db`)에 고정 안 한 `SCHED_OTHER` 스레드가 64 KiB × 100건/s(약 6.5 MB/s).
- **실행:** ① RT·`powersave`(EPP `balance_performance`)·② RT·`performance` 2026-11-25, ③-a generic·`powersave` 2026-11-25, ③-b generic·`performance` 2026-11-26. 각 45개 행(15행 × 3회), 모두 성공, 제어 루프 놓침 0(IO 부하 포함). 각 약 27분, SSD 쓰기 약 2.4 GB(측정 뒤 삭제).
- **집계:** 행마다 3회 분위수의 중앙값, 최대는 3회 중 최대. M은 회차마다 writer들의 중앙값(최대는 writer 최대). 히스토그램 오차 ≤ 1/32. 호출 시간은 앞뒤 시계 두 번(p50 약 20 ns)을 포함한다. 단위 ns, 칸은 p50 / p99 / p99.99 / 최대. J 10 ms는 회차당 6,000주기라 p99.99가 사실상 회차 최대다(1 kHz는 60,000주기).

| 행 | ① RT·`powersave` | ② RT·`performance` | ③-a generic·`powersave` | ③-b generic·`performance` |
|---|---|---|---|---|
| H 16 B | 295 / 527 / 5,631 / 43,851 | 223 / 367 / 3,903 / 41,857 | 327 / 503 / 5,119 / 103,209 | 231 / 351 / 3,519 / 109,401 |
| H 64 B | 287 / 527 / 5,631 / 41,246 | 251 / 367 / 3,967 / 42,338 | 335 / 503 / 5,247 / 86,820 | 263 / 367 / 3,647 / 42,147 |
| H 256 B | 287 / 543 / 5,631 / 53,950 | 251 / 375 / 4,031 / 49,361 | 327 / 527 / 5,375 / 154,576 | 263 / 375 / 3,711 / 122,739 |
| C1 식은 캐시 256 B | 751 / 1,695 / 7,039 / 17,201 | 767 / 1,407 / 6,655 / 19,466 | 735 / 1,503 / 9,983 / 41,145 | 831 / 1,311 / 6,271 / 8,476 |
| C2 드문 호출 1 kHz | 863 / 1,119 / 5,375 / 17,993 | 543 / 783 / 6,655 / 18,654 | 863 / 1,087 / 17,407 / 19,846 | 511 / 735 / 15,871 / 19,566 |
| R `Capacity` 거절 | 91 / 111 / 815 / 4,629 | 91 / 101 / 847 / 5,029 | 91 / 111 / 295 / 19,059 | 91 / 111 / 703 / 79,636 |
| R 레벨 skip | 101 / 101 / 1,247 / 14,206 | 101 / 101 / 1,183 / 4,679 | 101 / 101 / 735 / 11,761 | 101 / 101 / 751 / 9,548 |
| M writer 1개 | 295 / 543 / 5,375 / 31,759 | 211 / 367 / 3,903 / 32,159 | 303 / 503 / 5,375 / 32,828 | 251 / 351 / 3,711 / 33,562 |
| M writer 4개 | 379 / 575 / 5,695 / 49,591 | 263 / 387 / 4,031 / 36,648 | 379 / 567 / 4,991 / 33,049 | 263 / 395 / 3,455 / 41,566 |
| M writer 8개 | 383 / 559 / 6,015 / 36,217 | 263 / 383 / 4,159 / 38,180 | 379 / 543 / 5,119 / 42,789 | 263 / 383 / 3,487 / 136,099 |
| J 10 ms 깨어남 0건 | 44,031 / 135,167 / 140,444 / 141,925 | 23,039 / 112,639 / 118,701 / 124,293 | 46,079 / 135,167 / 147,559 / 315,647 | 23,039 / 112,639 / 134,692 / 383,225 |
| J 10 ms 깨어남 50건 | 45,055 / 135,167 / 137,520 / 140,636 | 23,039 / 112,639 / 116,096 / 116,916 | 46,079 / 135,167 / 139,295 / 202,996 | 23,039 / 112,639 / 116,828 / 127,145 |
| J 10 ms 깨어남 50건+IO | 45,055 / 135,167 / 138,093 / 139,605 | 23,039 / 112,639 / 116,732 / 117,332 | 46,079 / 135,167 / 184,930 / 217,256 | 23,039 / 112,639 / 116,669 / 195,844 |
| J 10 ms 50건 묶음 | 14,591 / 28,671 / 36,838 / 89,655 | 11,519 / 17,919 / 102,389 / 106,216 | 14,335 / 32,255 / 46,356 / 104,223 | 11,775 / 22,015 / 31,107 / 34,657 |
| J 10 ms 50건 묶음+IO | 14,847 / 23,551 / 40,274 / 42,107 | 12,031 / 14,591 / 23,744 / 26,318 | 14,847 / 33,791 / 100,475 / 108,871 | 11,775 / 14,079 / 29,945 / 30,238 |
| J 1 kHz 깨어남 0건 | 4,607 / 6,271 / 27,135 / 88,466 | 3,007 / 4,479 / 32,767 / 63,070 | 4,479 / 6,783 / 34,815 / 209,699 | 2,943 / 4,479 / 35,839 / 91,174 |
| J 1 kHz 깨어남 50건 | 4,735 / 7,295 / 30,207 / 45,548 | 3,135 / 5,247 / 27,647 / 39,735 | 4,479 / 6,143 / 23,551 / 41,709 | 2,943 / 4,351 / 25,087 / 67,357 |
| J 1 kHz 깨어남 50건+IO | 4,863 / 6,911 / 27,647 / 48,798 | 3,135 / 5,503 / 28,671 / 71,709 | 4,479 / 6,015 / 24,063 / 51,936 | 2,943 / 4,735 / 28,159 / 728,929 |
| J 1 kHz 50건 묶음 | 17,407 / 24,063 / 104,447 / 156,168 | 11,007 / 15,103 / 92,159 / 116,675 | 17,407 / 23,551 / 86,015 / 126,874 | 11,007 / 14,591 / 86,015 / 115,582 |
| J 1 kHz 50건 묶음+IO | 17,919 / 24,575 / 96,255 / 117,867 | 11,519 / 17,919 / 104,447 / 146,219 | 17,919 / 24,575 / 92,159 / 133,736 | 11,007 / 15,359 / 94,207 / 144,407 |

- **판정:** 완료 기준 4개 충족 — README 「Verification」에 조건·방법이 붙은 요약 5행(H·C1·J, D3), 최대·식은 캐시 포함, 기록 유무에 따른 깨어남 분포(0건 = 50건), 원시 결과·재현 명령(아래).
- **커널:** 호출 p50·p99·p99.99는 두 커널이 거의 같고 차이는 최대다 — H 최대는 RT 41~54 µs, generic은 6개(크기 3 × governor 2) 중 5개가 85~155 µs(나머지 42 µs). M writer 8개도 generic `performance`만 136 µs. 반면 M writer 1·4개는 두 커널 모두 32~50 µs, C1은 generic `performance` 최대가 RT보다 낮다(8.5 대 19.5 µs) — 2~3배는 모든 행이 아니라 H 중심의 차이다. 거절 경로 최대도 RT 5 µs, generic 19~80 µs. 10 ms 루프 깨어남 최대 RT 117~142 µs, generic 127~383 µs. 1 kHz 깨어남(IO)은 ③-b 2회째에 한 번 729 µs(나머지 42·91 µs, 놓침 없음).
- **governor:** `powersave`에서 호출 p50이 15~45 %, p99가 약 40 % 높다(H·M, 두 커널). 10 ms 깨어남 p50은 44~46 → 23 µs(긴 idle 뒤 깊은 C-state). 호출 최대는 governor와 무관하다.
- **관찰 — 50건 묶음의 꼬리(원인은 [EV-130](#ev-130): 이 PC의 주기적 코어 감속, dot-logger 무관):** 1 kHz 루프에서 약 1,000주기에 한 번, 50건 처리에 75~115 µs가 걸린다(p50 11~17 µs, p99.9 74~98 µs). 네 조건 모두 같아 커널 선점이 아니라 프로세스 안(IO worker와의 경합, SMT 짝 CPU 10에 오는 스레드 등) 또는 하드웨어 요인으로 보인다. 한 건 최대(H)보다 크다. 10 ms 루프의 묶음 p99.99가 회차에 따라 19~106 µs로 흔들리는 것도 같은 사건이 6,000주기 안에 걸렸는지의 차이다. 처음 README에 원인 미확인으로 적었고, 같은 날 분석으로 고쳤다.
- **관찰 — 레벨 skip 약 100 ns:** 걸러지는 호출도 시계 두 번을 먼저 읽는다(TASK-042 S1 관찰). 기능 논의 후보.
- **측정 중 외부 요인(③-b):** sshd 기록 없음, NIC(`enp4s0`) 인터럽트는 CPU 15만. 큰 최대는 회차마다 고르게 나와 단일 사건이 아니다.
- **재현:** `cargo build --release -p dot-logger --example perf_baseline` 뒤 `CARGO_TARGET_DIR=<target> RT_EXPECT=realtime|generic GOVERNOR_EXPECT=powersave|performance scripts/run-latency.sh /dev/shm <SSD 디렉터리> <출력> 3 60`. 커널 전환은 ADR-011 절차(`scripts/rt-boot.sh generic|once|back`), governor 전환·원복은 Human sudo([TASK-042 ③ 실행 절차](../04_implementation/tasks/TASK-042.md)).
- **원시 결과:** [perf_runs/task042-2026-11-25](perf_runs/task042-2026-11-25/) — `rt-powersave.jsonl`·`rt-performance.jsonl`·`generic-powersave.jsonl`·`generic-performance.jsonl`(첫 줄 실행 머리줄: 커널·cmdline·governor·EPP·boost·SMT·CPU·git·dirty).

- **공개 해석 정정(2026-11-26, REV-073 RV-209):** README 지연 문단을 관측 범위로 좁혔다. 숫자는 그대로다(재측정 없음). ① 「`try_log` 비용이 아니다」 → 「이 PC에서 느린 주기가 코어 감속과 겹치며 꼬리를 감속 때문으로 본다. 그 주기 안에서 기록이 더하는 몫은 재지 않았고, warm 최대에도 같은 감속이 섞였을 수 있다」. ② 10 ms p99.99는 6,000표본 중 마지막 표본, 즉 회차 최대다. ③ 「기록이 깨어남 지연을 바꾸지 않는다」 → 10 ms 루프에서 네 조건 모두 기록 0건·50건·SSD 부하의 깨어남 p50·p99가 같았다는 관측으로 한정. 1 kHz의 p99 차이(RT `performance` 4.479 / 5.247 / 5.503 µs)는 기록 때문인지 판정할 자료가 없다고 명시. ①②의 RT 원시 머리줄 `dirty: true`는 위 대상·환경에 적은 추적 안 한 `__pycache__`이고, 지금은 `.gitignore`에 있다.

<a id="ev-130"></a>
### EV-130 — EV-129 50건 묶음 꼬리 원인: 이 PC의 주기적 코어 감속(dot-logger 무관)

- **질문(Human 2026-11-26 「원인 분석 먼저」):** EV-129에서 1 kHz 루프 50건 묶음이 약 1,000주기에 한 번 75~115 µs(p50 11~17 µs)로, 네 조건(RT/generic × governor 2) 모두에서 나왔다. README에는 「원인 미확인」으로 공개했다.
- **도구(`perf_baseline` 진단, 시험 `latency_rows_time_every_requested_call_by_outcome` 보강):** `DOT_LOGGER_PERF_SLOW_US`를 주면 J 행이 호출마다 시간을 재고, 기준을 넘은 묶음의 주기·시각·seq·묶음 시간·가장 느린 호출과 위치·2 µs 넘는 호출 수·그 주기의 깨어남과 계산(메모리 거의 없는 50 µs 연산) 시간을 미리 할당한 배열(4,096개)에 남긴다. 기준 0으로 모든 주기가 기록되는지 시험한다.
- **조건:** `7.0.0-44-generic`, `powersave`/EPP `balance_performance`, FIFO 70·CPU 2·mlock, `/dev/shm` 링 1 GiB, 1 kHz·일 50 µs·주기당 50건, 30~60 s. 원시 결과 [perf_runs/task042-diag-2026-11-26](perf_runs/task042-diag-2026-11-26/)(실행 목록 README). SSD 쓰기는 IO 부하 행 2개 약 0.8 GB(삭제).

| 실행 방식 | 실행 | 응답 p99.9 | 응답 최대 | 묶음 p99.9 | 묶음 최대 |
|---|---|---|---|---|---|
| 포그라운드(AI 세션이 작업 중) | 10회 — 진단 켬/끔, 원래 바이너리, IO 행 뒤, SMT 짝 강제/제외, 77 °C, 캐시 훑기(CPU 6·CPU 2) | 155~167 µs | 168~366 µs | 31~44 µs | 39~62 µs |
| 백그라운드(세션 대기, 원래 측정과 같음) | 6회 — 전체 회차, 단독 3, CPU 6 busy, CPU 2 SCHED_IDLE busy | 368~573 µs | 388~619 µs | 83~110 µs | 109~148 µs |

- **느린 주기의 모양:** 한 호출이 멈추는 것이 아니라 50건이 모두 약 4배 느리고 첫 호출이 가장 느리다(가장 느린 호출 3~7 µs). 같은 주기의 **계산이 50 µs → 중앙값 470 µs(약 9배)**, 깨어남 4 → 19 µs. 메모리를 거의 쓰지 않는 연산까지 느려지므로 코어 자체가 느려진 것이다. 대부분 600 ms 간격(예: 주기 561·1161·1761·2361·…)이다.
- **dot-logger가 아닌 근거:** ① 원래 측정에서 **기록 0건** 1 kHz 행의 응답 p99.9가 네 조건 모두 475~507 µs(p99 79~124 µs) — 같은 감속이 기록 없이도 있다. ② 계산 구간이 9배 느려진다. ③ 커널·governor·CPU 2 사용률(SCHED_IDLE busy로 100 %)·다른 코어 부하와 무관하다.
- **기각한 가설:** kcompactd 압축(부팅 뒤 compaction·migrate 카운터 0), 열(77 °C 직후 포그라운드에서 없음), SMT 짝 CPU 10의 다른 작업(강제해도 600 ms 사건 없음, 백그라운드에서는 CPU 10이 비어 있어도 있음), 다른 코어나 CPU 2의 캐시 훑기(재현 안 됨), 앞선 행이 남긴 상태(같은 순서를 포그라운드로 재현해도 없음, 백그라운드 단독에서 있음), 사용률이 낮아 클럭이 내려감(CPU 2를 100 %로 해도 남음).
- **남은 것:** 정확한 기전은 모른다. 이 PC는 CPU·내장 GPU가 한 SoC(Ryzen 7 H 255, Radeon 780M)이고 fclk·socclk·mclk가 동적이다. 기계가 쉬는 동안의 SoC 펌웨어·전원 관리(클럭 전환, SMI 등)로 추정한다. 가리려면 루트 실험이 필요하다(GPU `power_dpm_force_performance_level=high`, GFXOFF 끄기, BIOS 전원 설정) — Human 판단. 다른 PC에서 같은지는 모른다.
- **판정:** EV-129 50건 묶음 꼬리는 dot-logger 호출 비용이 아니라 측정 PC의 주기적 코어 감속(약 600 ms마다 약 0.5 ms, 약 9배)이 묶음에 걸린 것이다. 감속이 없는 실행에서 1 kHz 50건 묶음 p99.9는 31~36 µs, 최대 39~62 µs(generic·`powersave`, 진단 끔 a3·c1: 32~35 µs·48~54 µs). README 문구를 이에 맞춰 고쳤다. EV-129의 다른 행(H·C1·R·M)은 짧은 실행이라 영향이 작지만 같은 백그라운드 조건이었다 — 최대값에는 이 감속이 섞였을 수 있다.
- **측정 절차 교훈:** 이 PC의 지연 측정은 실행 방식(세션 작업 중/대기)에 따라 꼬리가 달라진다. 이후 측정은 조건에 실행 방식을 기록하고, 응답 시간(기록 0건 행)으로 감속 사건 유무를 함께 본다.


<a id="ev-131"></a>
### EV-131 — REV-073 조치: 장애·혼합·지연 하네스 판정, 러너·부팅 스크립트 입력, README 지연 해석

- **대상:** [REV-073](reviews/REV-073_HARNESS_AND_LATENCY_REVIEW.md) RV-202~212(P1 1·P2 7·P3 3) 전부 수용·조치. 커밋 `7224a60`(RV-202)·`bc14a50`(203·204)·`4dab67e`(205·206)·`ee9e47e`(207·208·211·212)·`9f7de65`(209)·`6caa227`(210). 제품 라이브러리 코드 변경 없음 — 하네스(`soak-faults.py`·`soak-mixed.py`·`examples/soak.rs`·`examples/support/perf/latency.rs`)·러너(`run-latency.sh`)·부팅 스크립트(`rt-boot.sh`)·클라이언트 단위 시험·README 문단·CI 자가 시험 단계.
- **검출력(Red → Green 또는 변이):** `scripts/test_soak_harness.py` 21건(CI `integration-surface`에 단계 추가) — F3 경로 인수(공백·glob), 공통 필수 검사·F2a Gap·F5 sync 시각, 혼합 워커 timeout·예외·조용한 `tail` 종료, 꼬리·보호 창·reader 범위. tc_012 `latency_rows_end_when_a_measuring_thread_fails`(M 오프라인 CPU·J 패닉, 수정 전 60 s 초과). 클라이언트 `handoff_on_a_closed_connection_reports_unsettled_acks_as_unknown`(변이 Fail). 러너 행 필터 5경우·사전 검사 3경우, `rt-boot.sh` dry-run 7경우.
- **짧은 실제 실행(`/dev/shm`, SSD 쓰기 없음):** F5 1회(`--no-rt`, 7 s) Pass — SIGKILL 인식, sync 6회, 하한 4,950 ≤ 복구 15,100. 혼합 2분(링 2 GiB, `--events 40,60,20`, reader 20 s, status 10 s) Pass — 보호 중 창 1개 온전, 상태 12회, reader 6회차 85 파일, 손실 판독 오류 0. 링 256 MiB로 잘못 잡은 첫 혼합 실행은 기록 실패 202,313건을 새 판정이 Fail로 잡음(시험 조건 오류).
- **회귀:** 로컬 Rust 1.96.0·1.85.0 workspace all-features 각 **750 Pass·실패 0·5 ignored**, 두 Rust workspace Clippy(all targets/features, `-D warnings`)·fmt Pass. **CI run `45822618242`**(`e2e30fa`, workflow_dispatch — 푸시 HEAD가 `[skip ci]`라 수동 실행) **19/19 Pass**(2026-11-26 12:45~13:35 UTC), 새 자가 시험 단계 성공.
- **범위·한계:** 장시간 soak·F3 채움·재부팅·지연 재측정은 하지 않았다. 기존 EV-123(F1~F5)·EV-126(혼합 4h)·EV-129(지연)는 당시 판정이며 각 EV에 보강 사실을 적었다. T8 24h 재검증은 보강된 판정으로 한다. README 지연 표 숫자는 변경 없음.
### EV-132 — TASK-045 S1: InfluxDB OSS 2.9.1 실DB 기준선 재실행(두 Rust)

- **대상:** `0d6be49`(REV-073 조치 뒤, 제품 코드 변경 없음). 마지막 실DB 실행은 2026-11-01(TASK-019·020, EV-037 무렵).
- **실행:** `python3 scripts/check-influxdb.py --pipeline-example --toolchain {1.96.0, 1.85.0}` — digest 고정 `influxdb@sha256:a66a9e8b…6a36205`(health v2.9.1), loopback 임시 포트·tmpfs 일회용 컨테이너. 2026-11-27 17:49, 빌드 캐시 사용으로 각 11 s·30 s.
- **결과(두 Rust 같음):** `tc_008_influx_live` **4 Pass**(타입·나노초 왕복, ACK/실패 완료 식별, 부분 타입 실패 → Unknown·유효 행 유지, 중복 병합 ≠ 원본 보존) · `dot-logger-client` `pipeline` 실DB 시험 **1 Pass** · `dot_probe_pipeline` CLI `functional_pass: true`(파일·원격 각 45 확인, 숫자 조회 10, DB 완료 20/20, Unknown 0). 실행 뒤 남은 컨테이너 0.
- **원시 근거(비공개):** `imported_context/task_045_s1_2026-11-27/{1.96.0,1.85.0}/`(environment.json·live.log·pipeline-*.log·protocol.csv).
- **범위·한계:** Linux amd64 일회용 DB 기능 확인이며 성능·native OS 수락이 아니다. InfluxDB 3 Core는 TASK-046, 장시간 단절은 TASK-047.
### EV-133 — TASK-045 S2~S5: `influxdb_write` 예제·하네스 `--example`·문서

- **대상:** `crates/dot-logger/examples/influxdb_write.rs`(신규, `required-features = ["influxdb"]`)·`scripts/check-influxdb.py --example`·README(Integrations 줄·feature 표·예제 표)·`adapters::influxdb` rustdoc·CHANGELOG Unreleased. 제품 라이브러리 동작 변경 없음(rustdoc 문단만).
- **Red(S2):** 하네스에 `--example` 추가 — 설정 환경 변수 없이 실행하면 사용법·종료 코드 2, 설정하면 종료 0과 `read back N/N numeric points`(N > 0)를 요구. 예제가 없을 때 하네스 Fail(`must print usage and exit 2`), 잔여 컨테이너 0.
- **Green(S3):** OSS 2.9.1 일회용 DB에서 두 Rust(1.96.0·1.85.0) 모두 Pass — `write: Acknowledged after 1 attempt(s), HTTP 204, 4 points`, `read back 3/3 numeric points`, 사용법 경로 종료 2, 잔여 컨테이너 0. 원시 근거(비공개) `imported_context/task_045_s3_2026-11-27/`. 환경 변수는 `INFLUX_HOST`·`INFLUX_ORG`·`INFLUX_BUCKET`·`INFLUX_TOKEN`, 로그의 토큰은 하네스가 가림.
- **D2 근거(줄 수):** 예제 189줄(주석·빈 줄 제외 166). 그중 `QueryBudget`을 얻기 위한 세션 계획(`SessionConfig` → `validate`)이 28줄로, 쓰기·조회와 무관한 준비 비용이다 — facade DB 출력 기능 논의 안건의 근거.
- **회귀(로컬):** 두 Rust workspace all-features 각 **750 Pass·실패 0·5 ignored**(EV-131과 같음), Clippy(all targets/features, `-D warnings`)·rustdoc(`-D warnings`)·fmt·`check-integration-surface.py` Pass.
- **CI:** CI run `45969430420`(`a9082bc`) 19/19 Pass(2026-11-27 08:55~09:39 UTC) — 예제 컴파일 포함.
- **범위·한계:** CI는 예제를 컴파일만 한다(실DB 실행은 하네스). InfluxDB 3 Core는 TASK-046.
### EV-134 — TASK-046: InfluxDB 3 Core 3.12.3 호환 범위(쓰기 동일·Flux 조회 없음)

- **대상:** `scripts/check-influxdb.py --server v3`(신규 모드), `adapters::influxdb` rustdoc 서버 버전 표, README feature 표, `tc_008_influx_live` 머리 주석, CHANGELOG. 제품 동작 변경 없음.
- **고정(S0):** `influxdb@sha256:9eb55d1873ea629e497179cc465d1d345a78f4bce5c5bc318d3d3ac0b8647022`(`3-core`, 3.12.3, 이미지 생성 2026-11-20). `influxdb3 serve --object-store file`을 tmpfs(256 MiB, `mode=1777`)에, 헬스만 인증 해제, 관리자 토큰은 HTTP `POST /api/v3/configure/token/admin`, DB는 `/api/v3/configure/database`. 루프백 임시 포트·CPU 2·512 MiB·pids 256, 토큰은 로그에서 가림.
- **결과(두 Rust 1.96.0·1.85.0 같음, 하네스 판정 Pass):**
  - live 4개 모두 **쓰기 단언은 통과하고 Flux 조회 단계에서 `Http(404)`로 실패**(roundtrip Acknowledged, 부분 실패 Unknown·400·1회, 중복 병합 쓰기, routed 완료 보고).
  - SQL 대조: `i64` 최대·최소, 불리언, 실수, 따옴표 이벤트, `u32`·`u64` 최대 receipt, 연속 ns 시각(0~4 ns 간격), 태그 `channel`·`device` 그대로. 중복은 v2처럼 병합(값 9, 원 receipt).
  - **차이:** 타입 충돌이 섞인 배치는 유효 행까지 저장되지 않음(v2는 유효 행 유지). `Writer`는 둘 다 `Unknown`이라 계약 위반 아님.
  - `influxdb_write` 예제: 쓰기 `Acknowledged`(HTTP 204, 4점) 뒤 `query_numeric` `Http(404)`로 종료 1. SQL에 4행이 값 그대로.
  - 없는 bucket으로 쓰면 v3가 DB를 자동 생성(S0, 수동 확인), `org`는 무시.
- **검출력:** v3 판정 함수에 변형 6종 — 조회 전 실패(404 → 500), 저장값 변경, 부분 배치 유효 행 저장, 예제 비확인, ns 1 차이 — 모두 Fail, 변형 없음 Pass. 처음 1.85 실행에서 패닉 줄 형식 차이(스레드 번호 없음)로 거짓 Fail이 났고 정규식을 고친 뒤 Pass. ns 비교는 초 경계를 넘어도 맞게 정수 ns로 계산.
- **회귀:** v2 모드(`--example --pipeline-example`) Pass, fmt·두 Rust rustdoc(`-D warnings`)·Clippy·`check-integration-surface.py`·자가 시험 Pass. 잔여 컨테이너 0.
- **원시 근거(비공개):** `imported_context/task_046_s1_2026-11-27/`, `task_046_s2_2026-11-27/{1.96.0,1.85.0}/`(environment.json·live.log·example*.log·protocol.jsonl·sql-dump.jsonl), `task_046_s2_v2_2026-11-27/`.
- **CI:** CI run `45976241015`(`e097c61`) 19/19 Pass(2026-11-27 09:44~10:39 UTC).
- **범위·한계:** Linux amd64 일회용 DB 기능 확인. v3 조회(SQL/InfluxQL) 지원은 기능 논의 안건(MS-012 M3). InfluxDB 3 Enterprise·Cloud는 미확인.
### EV-135 — TASK-047: InfluxDB 장시간 단절(멈춤·재기동·경로 단절) 장애 주입

- **대상:** `7584cfb`(soak `run --influx`, `soak-faults.py` f6a/b/c, 판정 자가 시험 12개). CI run `45990805261`(`762e384`) 19/19 Pass.
- **설정(D1~D3 2026-11-27 Human 「권고대로」):** 대표 부하(제어 256 B 5,000건/s + 프레임 64 KiB 10건/s, 링 256 MiB, `/dev/shm`) 옆에 앱 스레드 DB 작업자(채널 2개 각 100 Hz, 100 ms 배치, `request_timeout` 2 s·시도 2회·TTL 5 s, 밀린 점은 건너뛰고 집계). DB는 `influxdb@sha256:a66a9e8b…`(2.9.1), 데이터 `/dev/shm` 바인드(stop/start 뒤 유지), 고정 루프백 포트. RT 모드(SCHED_FIFO), 커널 7.0.0-44-realtime, governor `powersave`, AI 세션 백그라운드 대기(EV-130 조건). SSD 쓰기 약 0.
- **실행:** 2026-11-27 20:32~21:33, 시나리오마다 앞 5분 → 장애 10분 → 뒤 5분(각 1,222 s). 그 전에 짧은 실행(장애 2분)으로 하네스 확인: `--no-rt` 1회(f6a 판정 오류 발견·수정), RT 재실행 f6a Pass.

| 장애 | 판정 | 장애 중 완료 배치 | 걸친 배치 | 회복 | DB 대조 | DB 작업자 |
|---|---|---|---|---|---|---|
| f6a `docker pause`(조용한 단절) | **Pass** | Unknown 142(호출당 4.2 s = 2회 × 2 s + 0.2 s) | Acknowledged 1(재개 직후 응답) | 0.12 s | Ack 점 누락 0, 보고 밖 점 0. Unknown 점 7,060개는 실제 저장됨 | 호출 6,343, Ack 6,201, 건너뜀 105,724점, Busy 0 |
| f6b `docker stop`→`start`(재기동) | **Pass** | Unknown 2,976(연결 거부, 호출당 약 0.2 s) | Unknown 1 | 0.45 s | 누락 0, 보고 밖 0, Unknown 저장 0 | 호출 9,174, Ack 6,192, 건너뜀 0 |
| f6c `network disconnect`(경로 단절) | **Pass** | Unknown 2,976(즉시 거부) | Acknowledged 1 | 0.12 s | 누락 0, 보고 밖 0 | 호출 9,176, Ack 6,196, 건너뜀 0 |

- **세 장애 공통:** 제어 주기 놓침 0, 제어·프레임 수락 거절 0, RT 스레드 heap 할당·해제 0, 파일 failed 0·구멍 0·찢긴 파일 0, 종료 성공, heap 증가 49~76 KB(한도 16 MiB 안), 데이터 재기동 뒤 유지(f6b 장애 전 Ack 점 모두 존재).
- **관찰:** ① 연결 거부(f6b·f6c)도 `Writer`는 `Unknown`으로 보고한다(요청 전송 전 거부를 `NotSent`로 구분하지 않음, 보수적). ② 조용한 단절(f6a)에서 시간 초과로 `Unknown`이 된 점 중 일부가 재개 뒤 실제 저장됐다 — `Unknown` 계약(「저장 여부 모름」) 그대로. ③ `network disconnect`는 Docker 사용자 공간 프록시 때문에 시간 초과가 아니라 즉시 거부로 나타난다.
- **판정 오류 수정(S2):** 「장애 중 *시작한* 배치는 Ack 아님」은 재개 직후 응답한 재시도를 잘못 셌다 → 「장애 중 *완료된* 배치」로 고치고 걸친 배치는 따로 기록(Red→Green 시험 추가).
- **원시 근거(비공개):** `imported_context/task_047_s2_2026-11-27/`(짧은 실행), `task_047_s2_rerun_2026-11-27/`, `task_047_s3_2026-11-27/{f6a,f6b,f6c}/`(soak JSON 줄·`batches.jsonl`·`result.json`).
- **범위·한계:** 고급 경로 `Writer`를 앱 스레드에서 쓰는 형태(facade DB 출력 없음). InfluxDB 3 Core 장애는 미실행. 장시간 단일 장애 1 h(D2-B)는 하지 않았다.
## Open Evidence Gaps

| ID | 미검증 범위/마지막 revision | 담당·다음 조건 | 상태 |
|---|---|---|---|
| GAP-001 | ADR-011 현재 PC/UPS 방법 및 local-pc-v1 수치 프로필 Human 승인(EV-021). generic 관측·RT 설치 구분, 제품 실측은 NotRun | AI, 선행 harness·실앱 통합/UPS adapter 준비 및 RT 부팅/capability 확인 뒤 해당 행 실행 | Open — 실행 준비/실측 잔여 |
| GAP-002 | TASK-002/003 로컬/native Pass·TASK-004~011 로컬 Pass/Human 승인. TASK-012/013 EV-026·TASK-014/015 EV-029·TASK-016 EV-030까지 로컬 수락·REV-001~027 Closed. REV-028 조치·TASK-017 S1/S2 EV-031/032·REV-029/030 Closed, EV-033~035 file/고정 routed host·생산/실앱 snapshot 수락, 지속 실앱/통합 실측/native TC 수락 잔여. TASK-019 S1/S2/S3 EV-037~039 write/query·원 Delivery/완료·로컬 파일 격리 수락, 실앱/정량 성능/환경·native 잔여. TASK-020 S1~S3 EV-040~042 로컬 수락, TASK-021 EV-043 로컬 구현/UPS 시뮬레이션 수락. 지속 실앱/환경/장기·native 후속 | AI. 2026-11-13 완료 기준 변경으로 기능 Task는 Done(EV-078). 남은 실사용처는 TASK-026, 장기는 TASK-024, native는 GAP-004 | Open — 실사용처·장기 잔여 |
| GAP-003 | 프로젝트 toolchain/lock/MSRV·로컬 feature 검증은 EV-001로 확인. 전역 default는 불필요 | AI, dependency 변경 시 동일 검사 재실행 | Closed — 로컬 toolchain 범위; native는 GAP-004 |
| GAP-004 | TASK-004 0cafb5c run40520558735의8job 실행 전 차단, 마지막 native Pass TASK-003 2b90b3e. TASK-004~017·019~021의 최신 변경 native는 Not Run. 2026-10-31 ADR-011로 저장소 공개 완료 후 실행하는 승인된 이월 | AI, 소유 Task: TASK-024(2026-11-13 통합). T3: GitHub 공개 완료 확인 시 당시 source hash 고정·6 contracts+audit+raw-memory 실행/확인. 공개 전 CI/계정/과금 조회·차단 재시도 없음. 공개 전 준비/로컬 검증 진행 허용 | Closed — T3 native CI 범위(2026-11-22). [EV-113](#ev-113)~[EV-116](#ev-116): 하네스·러너 수정 뒤 `a0fcfcf`(run `44919471193`)에서 contracts 3 OS × 2 Rust·audit·integration-surface·raw-memory 9개 모두 Pass, macOS ignore 없음. 다른 OS 사이 파일 교환과 24h·전원 차단은 TASK-024에 남는다 |
| GAP-005 | MCAP 간접 build 의존 `paste` 1.0.15 유지보수 중단 RUSTSEC-2024-0436; 로컬 및 2026-10-27 native CI 감사에서 동일 경고 1개 확인 | AI, TASK-007 의존성 재검토 또는 수정 upstream 출현 시 재검사. 취약점·unsound 검사는 계속 실패 조건 유지 | Open |
| GAP-006 | EV-006 자가 리뷰 RV-001~004는 EV-007 수정·신규9개/두 Rust16 features·Miri78×8·RT0/0 회귀 Pass. 수정 전 Red·과거 승인/시험 이력은 보존 | AI, 수정분 Human 리뷰/native(GAP-004) 후속. 현 소스 hash는 EV-007 | Closed — 로컬 수정/회귀 범위 |
| GAP-008 | `next_timeout_during_partial_tcp_frame_retains_decoder_and_record` 간헐 실패(서버 종료 직후 hub 예약 40,976,384B 잔존)는 hyper stream task가 serve 반환 뒤 handle을 보유한 순서 문제였다. EV-045 `d001931`에서 serve가 서버 측 handle 해제까지 대기하도록 수정했고, 4개 동시 실행 기준 19/200 → 0/200 | AI, 재발 시 같은 부하 방법으로 재측정 | Closed — 로컬 수정/회귀 범위 |
| GAP-009 | TC-013 F5의 worker panic 절반: host/IO panic 처리는 `1e651b4`에 구현했지만 주입점이 없어 자동 시험이 없었다(RV-094). `691f937`에서 crate 내부 `#[cfg(test)]` 주입 flag로 host·IO panic 시험을 추가했고, host 사망 시 shutdown이 기한까지 기다리던 문제(RV-100)도 고쳤다(EV-048) | AI, 공개·feature hook 없음 유지 | Closed — 로컬 시험 범위 |
| GAP-010 | Rust 1.85 clippy `-D warnings`가 기존 `adapters/tracing.rs:121` needless_lifetimes 1건으로 실패했다. `691f937`에서 lifetime 생략으로 정리해 1.85/1.96 clippy 모두 exit0(EV-048) | AI | Closed |
| GAP-011 | ADR-015 묶음 ACK 뒤 공개 `proto/logger.proto`에 `AckItem`·`AckRequest.items`가 없었다(`c0f23bb` 이후). 회귀에서 `check-remote-protocol.py`를 돌리지 않아 놓쳤다 | AI, 원격 wire 변경 시 feature 조합 검사(protocol 검사 포함)를 회귀에 넣는다 | Closed — [EV-110](#ev-110) 스키마 보완 |
| GAP-012 | CI Miri 작업이 실행 불가였다: 손실 checkpoint의 실제 시계(`5be17b5` 이후)와 기본 경로 `logger::` 시험의 실제 파일·디렉터리 fsync. 로컬 EV는 시계 허용 Miri로 일부만 돌렸다 | AI, CI 설정·Miri 대상 변경 시 로컬에서 같은 명령으로 확인 | Closed — [EV-110](#ev-110) 시계 허용·`logger::` 제외, CI 범위 seed 8개 통과 |
| GAP-007 | EV-008 RV-005 P1은 EV-009에서 일반 sync 진입/게시와 shutdown 순서화 수정·정식 회귀3개·두 Rust 각16 features/consumer/예제·Miri81×8·RT0/0 Pass | AI, 최종 수정분 Human 리뷰/native(GAP-004) 후속. 수정 전 반례와 source38개 근거 보존 | Closed — 로컬 수정/회귀 범위 |


## TASK-005/006 승인·게시 완료 — 2026-10-28

Human 「승인, 커밋 푸쉬하고 세션 마무리해줘」로 TASK-006 구현 리뷰·게시·세션 종료를 승인했다. 코드 `550185fe2e9812910f4ef3fa7db6b231f4538256`의36개 source/manifest blob은 EV-005와 일치한다. TASK-005 승인은 앞선 요청으로 유지한다. `.cowork/`는 소스와 분리 커밋하며 `[skip ci]`로 CI 자동 실행을 피한다. 초기 HTTPS 인증 차단은 Human의 gh 설치·브라우저 승인 후 OS keyring 인증과 Git credential helper 연결로 해소했다. `git pull --ff-only origin main` 성공 후 코드·승인 문서 `b3a0ca6759da9acaa915f6d844b3ed268bab642a`를 push했고 `git ls-remote origin refs/heads/main`으로 같은 원격 HEAD를 확인했다. 인증 상태 확인은 게시를 위한 것이며 사용량/과금/visibility/CI 조회나 차단 재시도는 하지 않았다. 원격 게시 성공은 native 검증 Pass/면제의 근거가 아니며 GAP-004는 유지한다.


게시 전 형식 검사(2026-10-28): 새 EV-004/005 `.log`는 줄 끝 공백/EOF 빈 줄만 정규화한 읽기용 뷰다. 정확한 실행 원본은 인접 `.log.gz`에 byte-for-byte 보존했고 각 results.json의 raw_log_archives에 원본/압축 hash를 기록했다. source/시험 의미·결과는 바꾸지 않았다.

2026-10-30 Human 「커밋 푸쉬 후, 다음 테스크 진행」에 따라 EV-013 소스 `7102d93`를 커밋했다(source49개/commit blob hash 일치). `.cowork` 문서와 분리해 게시하며 TASK-009 후속 착수는 승인됐다. TASK-008 최종 구현 리뷰·REV-009/010 Resolved·native GAP-004는 유지한다.

세션 마감 — 2026-10-30: Human 「세션 마무리해줘」 및 「커밋 푸쉬도 해줘」에 따라 TASK-009 소스 `5bbb45c`를 커밋했다. EV-014 source51개/commit blob 및 검사10개 근거가 일치하여 시험을 반복하지 않았다. `.cowork` 검증/마감 문서6626690와 분리해 origin/main 게시 완료했으며, 구현 Human 승인·Resolved 리뷰·native/장비 이월 상태는 유지한다. 커밋 근거(비공개 원시 근거: `imported_context/task_009_2026-10-30/commit.json`).

2026-10-30 후속 승인: Human 「승인, 커밋 푸쉬하고 다음 작업 진행하자.」로 TASK-009 최신 구현·EV-015 조치 승인, REV-011/012 Closed. 소스 `5c60399`은 EV-015 source51개와 commit blob hash가 일치하며 동일 성공 시험을 반복하지 않았다. 커밋 대조(비공개 원시 근거: `imported_context/task_009_review_fixes_2026-10-30/commit.json`). native GAP-004·실장비 검증은 남으며 TASK-010 후속 개발 진행 승인은 검증 면제가 아니다.

후속 커밋 — 2026-10-30: Human 「커밋해줘」에 따라 TASK-010 소스 `4a54bcf`를 로컬 커밋했다. EV-016 source53개와 commit blob hash가 일치하여 기존 성공 시험을 반복하지 않았다. 커밋 대조(비공개 원시 근거: `imported_context/task_010_2026-10-30/commit.json`). 문서는 소스와 분리 커밋하며 푸시는 하지 않는다. 커밋 요청을 최종 구현 승인으로 해석하지 않고 REV-013 Resolved·Human 리뷰/native·장비 대기와 세션 종료 상태를 유지한다. 위 미커밋/commit 미실행 문장은 검증·마감 당시 이력이다.

2026-10-30 후속 지시 「커밋 푸시하고 다음 작업 시작하자」: EV-017 소스 `1972649` 로컬 커밋·source52개 commit blob hash 일치 확인, 동일 성공 시험은 반복하지 않았다. 문서는 별도 커밋·[skip ci] 게시하며 TASK-011 개발 진행은 승인됐다. 이 지시를 별도 최종 구현 리뷰 승인으로 확대하지 않아 REV-013/014 Resolved·native/장비 대기는 유지한다.

세션 마감·게시 — 2026-10-30: Human 「커밋, 푸쉬해주고 세션마무리」에 따라 TASK-011 소스 `ccecf4a`를 origin/main 게시했다. EV-018 source54개·검사10개 exit0·로그19개 원본/뷰 hash 및 모든 commit blob hash 일치를 확인해 성공 시험을 반복하지 않았다. 커밋 대조(비공개 원시 근거: `imported_context/task_011_2026-10-30/commit.json`)·소스 게시 근거(비공개 원시 근거: `imported_context/task_011_2026-10-30/push.json`). 검증/마감 문서는 별도 커밋·[skip ci]로 게시하며 위 commit/push 미실행 설명은 검증 당시 이력이다. REV-015 Resolved·TASK-011/MS-004 In Progress·Human 리뷰/native GAP-004·장비·Gate4/5 Not Ready를 유지한다.

2026-10-31 Human 「승인」: 구현 계약 설명 후 TASK-011의 EV-018/019 구현/조치를 최종 승인했다. REV-015/016 Closed·Human 리뷰 체크 완료. 현재 source54개는 EV-019 hash와 일치해 시험을 반복하지 않았으며 native GAP-004/장비/실제 timer 검증·Gate4/5 Not Ready를 유지한다. 신규 변경은 미커밋·미게시이며 커밋/푸시·다음 Task 착수는 수행하지 않았다.

## 세션 마감·게시 — 2026-10-31

리뷰 조치 소스 `c6cc5a58f192f438f608ac926afa7152a9d551f9`를 origin/main에 게시·원격 hash 일치 확인했다. EV-019 commit blob 대조(비공개 원시 근거: `imported_context/task_011_review_fixes_2026-10-31/commit.json`)에서 source54개가 검증 hash와 일치하며 검사10개 exit0/Miri96·로그12쌍 원본/뷰 hash를 재확인해 시험을 반복하지 않았다. 소스 게시 근거(비공개 원시 근거: `imported_context/task_011_review_fixes_2026-10-31/push.json`). 이전 미커밋/commit·push 미실행 표기는 당시 이력이다.

REV-015/016 Closed·TASK-011 Human 승인·ADR-011 수락/이월을 유지한다. 현재 PC/UPS 시뮬레이션 시험은 아직 미실행, TASK-022는 프로필 준비 In Progress다. native는 공개 완료 후(T3) 실행하며 공개/CI 조회·재시도·커널 변경/재부팅은 수행하지 않았다. Task/MS·Yellow·Gate4/5 Not Ready는 그대로다. 검증/마감 문서는 소스와 별도 커밋·[skip ci]로 게시하고 최종 문서 HEAD/원격 일치는 세션 로그에 기록한다.

## TASK-008/010/011 최종 구현 승인 — 2026-10-31

Human 「승인, 다음작업 진행하자」로 직전 승인 보고 3묶음을 수락했다. EV-012/013·EV-016/017·EV-020 관련 REV-009/010/013/014/017과 해당 RV를 Closed로 마감하고 Task Human 리뷰 체크를 완료했다. 앞선 EV 본문의 Human 대기 표시는 이력이다. 낮은 pin 유실/forget의 강제 회수 없음과 실제 reader 종료 뒤 반환·현재 PC 실측/UPS·native 공개 후(T3) 검증 경계를 수락한 것이며 Task/MS 전체·Gate4/5 완료는 아니다.

## TASK-012 세션 마감·게시 — 2026-10-31

Human 세션 마감 및 커밋/푸시 요청으로 소스 `d63fdea0f26efb700abcfd33ef678b3775e020b7`를 origin/main에 게시했다. EV-022 source70개/검사11개·Miri48·원본/뷰16쌍 hash 및 commit blob70개 일치를 재확인해 성공 시험은 반복하지 않았다. 커밋 근거(비공개 원시 근거: `imported_context/task_012_2026-10-31/commit.json`)·소스 게시 근거(비공개 원시 근거: `imported_context/task_012_2026-10-31/source-push.json`). 앞선 미커밋/미게시 표기는 검증 당시 이력이다. 검증/승인/마감 문서는 별도 [skip ci] 커밋으로 게시하고 최종 문서 HEAD와 두 상태 파일의 원격 blob 일치는 세션 로그에 기록한다.

REV-018 Resolved·TASK-012 최종 구현 Human 리뷰 대기, Task/MS In Progress·Yellow·Gate4/5 Not Ready와 TASK-022 수치 승인/제품 성능 NotRun을 유지한다. native/CI는 공개 후(T3), 실제 LAN/전체RSS/운영 backend/CLI·실앱/PC 실측/UPS는 후속이다. 상시 서버·새 Task·배포·계정/과금/CI 조회나 차단 재시도는 수행하지 않았다.

- 현재(2026-11-01 #008): TASK-017 고정 routed RunCheck·원 source/CLI 권한·시계/취소·실제 exporter host 실행은 EV-035/REV-033 Closed로 수락. 로컬 기능 잔여 완료, Task In Progress/통합·환경 수락 대기는 유지.

<a id="ev-136"></a>
### EV-136 — v0.1.1 릴리즈 커밋 CI·태그·태그 소비자(TASK-041)

- **릴리즈 커밋(`ed2b66a`, run `46141876909`, 2026-11-28 11:52~12:43 UTC):** CHANGELOG `[0.1.1]`·README 설치 태그·검증 절, 버전 0.1.1(워크스페이스·`dot-logger-mcap`), MCAP 헤더 `library` = `dot-logger/<crate 버전>`. **19/19 Pass** — contracts(ubuntu·macOS 각 2 Rust, Windows 2 Rust × 3 shard), audit, integration-surface, raw-memory, exchange-write/read 3 OS.
- **로컬(같은 변경, 푸시 전):** Rust 1.96.0 all-features fmt·Clippy(`-D warnings`) Pass, 750 Pass·실패 0·5 ignored(EV-133과 같음).
- **태그·pre-release:** 주석 태그 `v0.1.1`(태그 객체 `1cb14a7`, 커밋 `ed2b66a` — CI를 통과한 커밋 그대로, 날짜 확정 커밋 없음), [GitHub pre-release](https://github.com/lim8603/dot-logger/releases/tag/v0.1.1), 본문 = CHANGELOG `[0.1.1]` 절. Human 「CI 통과하면 진행해」(2026-11-28).
- **태그 소비자:** 워크스페이스 밖 임시 프로젝트(edition 2024, lock 없음)가 `dot-logger = { git = …, tag = "v0.1.1", default-features = false }`로 `tests/api-consumer`를 Rust 1.96.0에서 `run`·`run --features remote` 모두 통과(lock 출처 `?tag=v0.1.1#ed2b66a`, `dot-logger`·`dot-logger-mcap` 0.1.1, 25초). 임시 빌드 출력은 지웠다.
- **범위:** 성능·장시간은 새로 재지 않았다. 0.1.1 검증 범위의 장시간·장애 근거는 EV-119·120·123·126(코드 `641929c` 이후 바뀐 제품 코드는 RV-199 회계·헤더 문자열·InfluxDB 문서뿐).

<a id="ev-137"></a>
### EV-137 — TASK-048 S1 레거시 골든(MS-013 단계 0)

- **대상:** `crates/dot-logger/tests/tc_015_golden.rs`(4개), `crates/dot-logger-client/tests/tc_015_golden_tap.rs`(2개). 제품 코드 변경 없음. 기준 revision `ed2b66a`(v0.1.1). MS-013 단계 1·2는 이 두 파일을 **수정하지 않고** 통과해야 한다.
- **골든 항목:**

| MS-013 §7 항목 | 시험 | 고정한 것 |
|---|---|---|
| `Plan` 산식 | `golden_plan_of_representative_configurations` | 대표 구성 6개(L1 preset, 명시 예산·출력 3·index 라우팅·raw/Important writer, 부분 예산·IO 2·batching, 이벤트 창·telemetry·level 분류, L1 + remote 기본 한도, L1 + tracing)의 `Plan` 값 전부(메모리 7구획·`required_bytes`·sync·drop·batch·quota·preset 채움·경고). 필드를 펼쳐 비교해 `Plan`·`MemoryBudget`에 필드가 늘어도 깨지지 않는다. Apple 값은 따로 둔다 — 처음에는 로컬에서 `MUTEX_BYTES`를 64로 바꿔 계산했으나 CI `cfe5d42`(run `46148849024`)의 macOS 두 작업이 실패(나머지 17개 Pass): macos-15 **arm64**에서는 잠금 64 B 외에 구획 몇 개가 8~19 B 더 크다(예: L1 `control` +8·`output` +10, `required`가 출력 수에 따라 +16~+32). 원인 추정 대신 임시 브랜치(`tmp/golden-macos-plan`, ci.yml을 macOS 출력 작업 하나로 바꿈, run `46153238514`, 확인 뒤 브랜치 삭제)에서 두 Rust 모두 같은 6개 값을 읽어 넣었다. Intel Mac 값은 고정하지 않음 |
| 출력 ID·내구성 | `golden_output_ids_namespaces_and_durable_routing` | 출력 ID = 파일 선언 순서 1부터, 네임스페이스 `<dir>/<32자 hex session>/<id>`(같은 base 2개 + 다른 base), 각 파일 `FileInfo.target`·session·sequence 0부터·revision/producers/channels, 손실 보고 `observer` = 출력 ID, 라우팅(`[0]`·`[2,1]`·기본)대로 기록, 성공 뒤 `.active` 0·CRC 통과, `totals`·`required` 기록 300·할당 600·완료 600·실패/drop/unknown/pending 0 |
| sync/barrier | `golden_periodic_sync_covers_every_file_output` | 주기 sync가 라우팅 0인 출력까지 모든 파일 출력에 미침(`since_sync` 모두 `Some`), 빈 출력도 세그먼트를 게시 |
| 시작 실패 정리 | `golden_start_failure_at_a_later_output_removes_earlier_namespaces` | 뒤 출력의 여유 공간 하한 실패(`Storage(Capacity)`) 때 앞 출력이 만든 네임스페이스를 같은 base·다른 base·3출력 배치에서 모두 지움(base 비어 있음). bind 실패·host 시작 실패 뒤 listener 닫힘은 기존 `facade_remote` f13이 고정 |
| tap 범위 | `golden_tap_copies_only_what_the_first_file_output_wrote` | `remote()` 구성(C5): 구독자는 첫 파일 출력에 쓰인 기록만 순서대로 받고, 출력 1에만 라우팅된 채널은 받지 않음 |
| 부분 쓰기 tap prefix | `golden_tap_copies_the_written_prefix_of_a_failed_batch` | 연속 보존 가득 참: 받은 기록 = 파일 기록의 순서 있는 prefix, 실패 기록은 받지 않음, 파일 기록 + 실패 = 보낸 수, `io_failed` 거짓 |

- **발견(기존 결함, 수정 안 함):** 보존 가득 참(`AdapterFailure`)이고 `appended > written`이면 `settle`이 flush 뒤 `written..appended`를 Written으로 확정해 파일에 남기지만, tap은 `refs[..error.written]`만 받는다(`logger/host.rs` `write_batch`). 실측: 파일 0~121, 구독자 0~119, 실패 70(122~191) — **구독자가 파일에 있는 기록 2건을 Gap 없이 놓친다.** 골든은 지금 동작과 고친 동작을 모두 허용하는 불변식(prefix)으로 고정했다. → 2026-11-28 Human 「지금 고쳐줘」로 수정([EV-138](#ev-138)).
- **돌연변이 확인:** `FACADE_LOCKS`·`MUTEX_BYTES`를 잠시 바꾸면 `Plan` 골든이 구성마다 차이를 보이며 실패(되돌림 뒤 `git status`는 새 시험 2개만).
- **회귀(로컬):** 두 Rust(1.96.0·1.85.0) workspace all-features 각 **756 Pass·실패 0·5 ignored**(이전 750 + 골든 6). 골든은 all-features·no-default-features 모두 Pass, tap 골든 3회 반복 Pass(4~10 s). Clippy(all targets/features, no-default-features, `remote`만, `-D warnings`)·fmt Pass.
- **정정(REV-084 RV-275, 2026-11-29):** `golden_periodic_sync_covers_every_file_output`은 모든 파일 출력의 sync **도달**만 고정한다. barrier 앞 기록이 확인되기 전에 sync가 먼저 끝나거나 출력 사이 작업 순서가 바뀌어도 최종 파일·상태가 같으면 통과한다. facade에는 barrier 경계를 관측할 API가 없으므로, barrier 접두 범위·순서는 기존 `tc_003_control`(sync barrier)·`tc_004_storage`(RV-128·129)가 지킨다. 단계 1·2는 이들도 수정 없이 통과해야 한다(TASK-049 S2). MS-013 §7 단계 0 골든 문구를 이에 맞춰 정정했다.

<a id="ev-138"></a>
### EV-138 — tap flush 꼬리 결함 수정(EV-137 발견, 2026-11-28 Human 「지금 고쳐줘」)

- **결함:** 보존 가득 참(`AdapterFailure`)으로 배치가 일부 실패하면 `settle`이 flush 뒤 `written..appended`를 Written으로 확정해 파일에 남기지만, `write_batch`는 tap에 `refs[..written]`만 넘겼다 → `remote()` 구독자가 파일에 있는 기록을 Gap 없이 놓침(실측 2건, EV-137).
- **Red:** `facade_remote` `f13_tap_copies_every_record_the_file_holds_after_a_full_retention` — 8건씩 속도 조절, 「수신 + 실패 = 보낸 수」까지 대기, 끝에 수신 = 파일 기록. 수정 전 2건이 끝내 오지 않아 구독 lease 만료로 실패(10.2 s).
- **수정:** `logger/host.rs` — `settle`이 파일이 가진 앞쪽 기록 수(`done`)를 돌려주고, `write_batch` 오류 경로는 `settle` 뒤 `tap.offer(&refs[..done])`. 성공 경로 불변.
- **CI:** `2017ae3` run `46153930518` 19/19 Pass(2026-11-28 14:17~15:19 UTC) — macOS `Plan` 실측값(`46bbf0e`, run `46153456990` 19/19)과 tap 수정 포함.
- **Green:** 새 시험 3회 Pass(각 4.0 s), tap 골든 2개 Pass(prefix 불변식은 두 동작 모두 허용, 주석만 갱신). 두 Rust workspace all-features 각 **757 Pass·실패 0·5 ignored**, Clippy Pass. CHANGELOG Unreleased Fixed.

<a id="ev-139"></a>
### EV-139 — TASK-048 S2 spike ①②⑤: 복사 observer·복사 예산·route 경우표(MS-013 §5.1)

- **대상:** 로컬 spike 브랜치 `spike/task-048-s2-observer` `8b4d7f3`(기준 `aee1c01`, **병합·push 안 함**). 제품 브랜치 코드 변경 없음. spike 내용: `Route.observe: Option<u32>`, `routing/observer.rs`(단일 생산자·소비자 바이트 링 `rtrb<u8>`, 항목 머리 24 B), `Router::with_observer` → `ObserverReader`(`Send`), 분배 안 복사·턴당 복사 예산·스위치 원자 읽기·L1 계수(`observed = copied + ring_full + copy_budget_dropped + switched_off`, `output_failed`는 네트워크 스레드가 없어 제외), tracked target 0 허용(observer가 있을 때만, Router·completion `Registry` 둘 다), observer-only 기록은 `NoRoute` 없이 입구 종결. 보유 턴 계측은 spike 전용 feature `spike-probe`(`SharedPermit`에 태어난 턴 기록). 시험 `crates/dot-logger/tests/spike_048_observer.rs` 8개(크기 출력 1 포함).
- **① 판정 — 합격:**
  - **보유 턴 0:** observer-only 기록 25건(raw 64 B 20 + 소형 5), 링 소비자 정지 상태에서 `SharedPayload` 최대 보유 턴 = **0**(`spike-probe`), 턴 끝 `live_records` 0.
  - **raw 회수:** raw 2 슬롯으로 10회 반복(소비자 정지) — 매번 다음 턴 `reclaimed` 2, 생산자 `Capacity` 없음.
  - **K12(tracked target 0):** `CaptureOwner::new_tracked`·`enable_loss_tracking`·`ControlOwner::new`·`Router::with_observer` 시작 성공. core 이벤트 0(`Unrouted` 없음), loss bank 행 합 0, `totals.pending` 0. **관찰:** `ShutdownReport.totals.records`는 observer-only 기록을 `assigned` 0으로 센다(예: records 1·assigned 0) — facade 보고가 `records − complete`를 손실로 읽으면 안 된다(단계 2 보고 산식 주의).
  - **sync:** 파일 target 0에서 `request_sync(scope, &[])`는 오류(`InvalidConfig`) → facade가 주기 sync를 **생략해야** 한다(설계 `Plan.sync_every = 0`과 일치). `begin_shutdown(sync_files: true)`는 sync 없이 즉시 `Closed`·`is_success()`.
  - **네트워크 단절 중 종료:** 링이 찬 채(복사 2·`ring_full` 23) `begin_shutdown` → `Closed`·`is_success()`.
  - **격리:** 파일 1개 + 전 채널 observe, raw 2 슬롯, 파일 `queue_slots` 1·재시도 없음, 파일은 3턴에 1건만 소비(포화) — 링 소비자 「실행」 대 「정지」에서 턴별 `(records, reclaimed, events, backpressured)`·drop 이벤트·파일 기록 순서가 **동일**.
- **② 판정 — 합격:** 시작 때 `copy_bytes_per_turn` < 가장 큰 기록(63 < 64)이나 `ring_bytes` < 머리 + 가장 큰 기록이면 `InvalidConfig`. 턴 예산 64 B에서 64 B raw 2건 → 파일은 2건 모두, 네트워크는 1건 복사·1건 `copy_budget_dropped`(64 B), 다음 턴 예산 초기화. 링 1항목 남음 → 다음 기록 `ring_full`, 파일 영향 없음. 스위치 끔 → `switched_off`(1건·1 B), 복사 0, 파일 영향 없음. L1 보존식 건수·바이트 성립.
- **⑤ 판정 — 합격:** ① 구성 전체 출력 0(target 0·observe 없음)은 `Registry`·`Router::new` 모두 거절 그대로, 구성되지 않은 observer를 가리키는 route도 거절. **혼합 구성**(파일 target 10, 채널 7 = ④, 채널 8 = ② `targets=[]`·`observe=None`, 채널 9 = ⑤): 채널 8의 이벤트(`Unrouted` 2)·`NoRoute` 2·raw 회수가 observer 없는 구성과 **같음**(RV-260). 채널 7 `NoRoute` 0·이벤트 0. 채널 9는 이벤트·완료 셀이 파일 10뿐이고 Written 보고로 `Complete`, 링에 1회 복사. ③ facade 빈 선택 `InvalidOutputs`는 core 밖이라 기존 `tc_013_routing`(L130) 그대로 Pass.
- **기존 동작(spike 브랜치 회귀):** workspace, `spike-probe`를 뺀 모든 feature: **764 Pass·실패 1·5 ignored**(= 757 − 골든 1 + spike 8). 실패 1은 아래 F1. `tc_003_routing` 빈 route 시험 포함 나머지 불변. `spike-probe`를 켜면 `SharedPermit` +16 B × `shared_records`로 `tc_004_storage` 예산 정확 맞춤 시험 5개가 추가로 실패(계측 때문, 제품 경로 아님 — 예산 +64 B로 바꾸면 26/26 Pass 확인 뒤 되돌림). Rust 1.96.0만, Clippy(`dot-logger` all-targets + `spike-probe`) Pass.
- **F1 발견 — 골든 `Plan`과 설계의 충돌(Human 판단 필요):** `golden_plan_of_representative_configurations`가 구성 **6개 모두**에서 실패(`remote`·`tracing-adapter`를 켠 실행 — 기본 feature 실행에서는 `l1_remote`·`l1_tracing`이 컴파일되지 않아 처음에 「4/6·두 구성 변화 없음」으로 잘못 적었고, GPT 세션 교차 검토 지적으로 정정). 바뀐 값은 예약 바이트뿐이다 — `total`·`output` +97, `required` +88(L1·부분 예산·이벤트·L1 + remote), `total`·`output` +106, `required` +96(L1 + tracing), `required` +104(명시 3출력, 고정 총예산). `control`을 포함한 나머지 구획과 `sync_every`·`drop_deadline`·`batch`·`quota`·`filled`·`warnings`는 6개 모두 동일. `total`·`output`이 `required`보다 큰 것은 자동 예산의 여유 올림이 반영된 것. 원인은 `Router::required`가 `size_of::<Route>()` × route 수와 `size_of::<Router>`·`size_of::<Dispatcher>`를 예약에 넣기 때문이다. `Route`는 32 → 40 B(`Option<u32>`), Router는 `Option<Observer>`, Dispatcher는 `Option<&mut Observer>`만큼 커진다. 그래서 MS-013 §6의 `Route.observe`(공개 필드) 설계로는 TASK-048 S1 규칙 「단계 1·2는 골든을 **수정하지 않고** 통과」를 만족할 수 없다. 내부 표현으로 `Route` 크기를 유지해도 Router·Dispatcher 필드 증가(≥ 16 B)는 남는다.
- **F1 교차 검토(2026-11-29, 같은 프로젝트 GPT 세션):** A안(단계 1 observer 도입 때 `required`·`total`·`output` 기대값 1회 갱신) 권고로 의견 일치. 추가 조건 제안: 기대값은 제품 `size_of` 산식을 재사용하지 말고 고정값으로 두되 타입별 크기 차이 × 수량과 예산 파급(고정 총예산은 그대로, 자동 총예산은 필요량과 여유 올림을 각각 대조)을 독립 리뷰에 남김. `control`은 `Registry::required` 등에서 실제 차이가 입증될 때만 포함(spike의 `RoutePlan.observe`는 control에 들어가지만 이번 6개 구성에서 차이 0). 나머지 필드·비교 방식·다른 골든·기존 회귀는 그대로. 새 값은 macOS arm64 포함 CI 두 Rust로 확인. 최종 바이트는 spike 수치가 아니라 단계 1 후보에서 확정.
- **기타 한계(단계 1로 넘김):** observe는 초기 route에서 고정(설정 갱신 revision별 observe 미구현 — 단계 1은 revision bank에 둘 것), 링 예약을 메모리 예산에 넣지 않음(단계 2 external), `Registry::matches`가 observe를 비교하지 않음, 링 쓰기가 `write_chunk`(0 채움) + 바이트 반복 복사(H6 측정 전 `copy_from_slice`로 바꿀 것), 보유 턴 계측은 단계 1에서 crate 안 `cfg(test)` 단위 시험으로 옮겨 제품 크기에 영향이 없게 할 것.
- **쓰기량·시간:** tmpfs·SSD 측정 없음(빌드·시험만, 각 실행 1분 이내).
- **정정(REV-084 RV-276, 2026-11-29):** 파일 0의 `request_sync(scope, &[])`는 `is_err()`만 단언했다(오류 종류 `InvalidConfig`는 코드를 읽어 적은 것). `sync_files: true` 시험은 `Closed` 변형만 단언했고, `is_success()`는 `sync_files: false` 시험에서만 확인했다. 격리 시험은 분배 뒤 결과만 비교했고 입구 호출 결과(RT `Capacity`)는 버렸다. 관찰 자체는 유효하다. 직접 단언은 TASK-049 S4(입구 결과)·TASK-050 S4(sync 생략·observer-only 보고 산식·즉시 성공)로 넘긴다.

<a id="ev-140"></a>
### EV-140 — TASK-048 S3 spike ③: 전송 스위치 명령 CAS·제어 영역(MS-013 §5.6)

- **대상:** 로컬 spike 브랜치 `spike/task-048-s2-observer` `d0fd480`(S2 `8b4d7f3` 위, **병합·push 안 함**). 제품 코드 변경 없음. `crates/dot-logger/tests/spike_048_switch.rs` — §5.6 명령 프로토콜의 독립 모델. 들어 있는 것:
  - 명령마다 상태 셀 하나(`u64` = 태그 + epoch). 모든 결과는 `Pending`(또는 `Committed`)에서 나가는 CAS 한 번으로 정해진다.
  - host 처리 순서 ①~⑦: 커밋 CAS → observe 변경·표시(제어 영역 −1)·receipt 기록 → **epoch 게시를 마지막에** → `Applied`.
  - 호출자: 기한 취소 CAS, `Committed` 유예 100 ms.
  - 셀을 host 밖에서 종결하는 근거는 host 전용 `host_exited` 하나다. host.rs처럼 `catch_unwind` 밖에서, 반환·unwind가 모두 끝난 뒤 세운다. 대기자는 깨우기 신호를 받고, 보조로 10 ms마다 다시 확인한다.
  - `switch_status`의 epoch 판별, 명령 자리 5개(큐 4 + 처리 중 1), 종결 이력 8개, 제어 영역 K = 4.
  - host 각 단계(결정 전·커밋 CAS 직전·커밋 뒤·epoch 게시 전·게시 뒤)에 멈춤·panic 훅(1회용).
  - 모든 `set()` 반환에서 「기한 + 100 ms + 일정 여유 40 ms」 이내를 단언.
- **판정 — S3 종료 조건 6개 모두 합격(시험 12개):**

| S3 조건 | 시험 | 결과 |
|---|---|---|
| §5.6 결과표 경로별 결과 하나 | `s3_every_path…`, `s3_deadline_paths…` | ⑤ 변경 `Ok{epoch 1, changed}`, ② 같은 상태 `Ok{changed: false}`(CAS, 효과 0), ③ 제어 영역 K개 소진 뒤 `Busy`·미적용(네트워크가 1자리 회수하면 다음 변경 성공), ① `closing`·`worker_failed` → `Closing`, ④ host가 먼저 기한 초과를 봄 → `Cancelled`(호출자는 `Timeout`), 호출자 기한 → `Timeout`·이후 host 재개해도 효과 0 |
| CAS 직후 host 정지 → 기한 + 100 ms 반환·재개 뒤 효과 1회 | `s3_host_stalls_right_after_commit_cas…` | 기한 50 ms에서 `Err(Committed{id, 1})`(유예까지 대기, ≥ 150 ms·상한 안), 그동안 효과 0·`status = Committed`, host 재개 → `Applied{1}`·효과 정확히 1 |
| 같은 상태 응답과 취소 경합의 결과 하나 | `s3_same_state…race`, `s3_change…race`, `s3_caller_cancel_inside_the_host_decision_window…` | 무작위 3,000회 × 2(10회 반복): 같은 상태 Ok 약 2,985·Timeout 12~17, 변경 Ok 약 2,780·Timeout 208~230. 반환값과 셀 최종 상태가 늘 일치하고 효과는 Applied일 때만 생긴다. 결정적 판(host가 판정한 뒤 자기 CAS 직전에 멈춘 사이 호출자가 취소): 셀은 `Cancelled` 그대로, 효과·epoch 0 |
| 커밋 전 host 종료 → `WorkerFailed`·효과 0 | `s3_host_exit_before_commit…` | 기한 5 s인데 200 ms 안에 `WorkerFailed`. host가 죽은 뒤 넣은 명령도 50 ms 안에 `WorkerFailed`. 효과 0 |
| epoch 게시 전후 host 종료 → `HostFailed`/`Applied` | `s3_host_exit_before_epoch…`, `s3_committed_returned_then_host_dies…` | 게시 전 panic → `Err(HostFailed{id, 1})`, `status = HostFailed`, epoch 0. observe는 이미 바뀜(§5.6 문서대로 부분 효과). 게시 뒤 ⑦ 전 panic → `Ok(Applied)`. `Committed`를 받은 뒤 host가 죽은 경우 `switch_status`: 커밋 뒤 → `HostFailed`, 게시 뒤 → `Applied`(두 번 조회해도 같음) |
| IO panic(`worker_failed`만) 중 `Committed` → host가 `Applied` | `s3_io_panic_sets_only_worker_failed…` | host가 커밋 뒤 멈춘 사이 `worker_failed`를 세움 → 60 ms 뒤에도 셀은 `Committed`(호출자가 바꾸지 않음), host 재개 → `Ok(Applied)`·효과 1. 이어서 낸 새 명령 → `Closing` |
| (보관) 미종결 5개 → `Busy`, 이력 교체 → `Unknown`·epoch 판별 | `s3_five_unterminated…`, `s3_history_eviction…` | 처리 중 1 + 큐 4에서 6번째 요청이 5 ms 안에 `Busy`, 풀리면 5개 모두 종결. 명령 9개 뒤 첫 명령은 `Unknown`, 현재 epoch ≥ 그 명령의 e → 게시 완료로 판별 |

- **검출력(돌연변이 4개, 확인 뒤 되돌림):** 각각 시험 1개 이상이 실패했다 — ① host가 커밋을 CAS 대신 store로 함 ② host가 ②를 store로 함 ③ 호출자가 `worker_failed`도 종료 증거로 씀 ④ `switch_status`가 epoch 판별 없이 `HostFailed`. ①·②는 처음에 무작위 경합 시험만으로는 **살아남았다**: host가 셀을 확인한 뒤 CAS하기 전의 틈이 좁기 때문이다. 결정적 훅 시험을 추가한 뒤에 잡혔다.
- **반복:** 12개 시험 10회 연속 Pass(각 약 1.0 s). Clippy(`-D warnings`)·fmt Pass. Rust 1.96.0, Linux RT 커널, AI 세션 작업 중 실행.
- **단계 4로 넘기는 것:**
  - **결정적 시험 훅 필요:** host 쪽 「판정 뒤 자기 CAS 직전」·「커밋 직후」·「epoch 게시 직전·직후」 네 곳에 시험 빌드 전용 멈춤·panic 훅을 둔다. 무작위 경합만으로는 CAS 누락을 잡지 못한다(위 ①·②).
  - **receipt 게시 순서:** ②는 `Applied` CAS 전에, ⑤는 epoch 게시 전에 receipt를 Release로 기록해야 한다. 호출자와 `host_exited` 정산자는 `Applied`를 본 뒤에만 receipt를 읽는다.
  - **취소된 셀:** 호출자가 취소에 이기면 큐에서 그 셀을 빼서 자리를 비운다. host는 꺼낸 셀이 이미 종결이면 건너뛴다. `Cancelled`는 이력에 넣지 않는다(조회 대상 아님).
  - **반환 상한 시험:** 여유 40 ms를 두고 단언했다. RT·CI 환경의 여유 값은 단계 4에서 정한다.
- **한계:** 모델은 host.rs·observer 링·표시 frame·wire와 연결하지 않았다. 제어 영역은 계수기로, 표시 소비는 `net_consume`으로 흉내 냈다. 링 일련번호 fence·구독 큐 순서·End frame은 단계 4 시험 목록(§5.6)에 그대로 남는다.
- **쓰기량·시간:** 디스크 측정 없음, 시험 실행 각 1분 이내.
- **모델 결함 정정(REV-084 RV-272, 2026-11-29):** host가 종결 셀의 처리 자리를 먼저 비우고 따로 이력에 넣어, 그 사이 `switch_status`가 `Unknown`을 낼 수 있었다. spike `6a2cdfe`에서 이력에 먼저 넣고 자리를 비우도록 바꾸고 결정적 시험 `s3_status_has_no_gap_while_a_command_moves_to_the_history`를 추가했다. 이전 순서로 되돌리면 이 시험이 실패한다. 시험 13개, 5회 반복 Pass. MS-013 §5.6 보관 문구를 「이력 먼저」로 정정했다. 단계 4 시험은 TASK-052 S1로 넘긴다.

<a id="ev-141"></a>
### EV-141 — TASK-048 S4 spike ④: 호출자 감독 종료(MS-013 §5.9)

- **대상:** 로컬 spike 브랜치 `spike/task-048-s2-observer` `86084cc`(S3 `d0fd480` 위, **병합·push 안 함**). 제품 코드 변경 없음. `crates/dot-logger/tests/spike_048_shutdown.rs` — §5.9의 독립 모델. 들어 있는 것:
  - **호출자:** 첫 보고를 기한 + `REPORT_GRACE`까지 받는다(모델 300 ms, 제품 5 s). 결과는 `Closed`·`Incomplete{pending}`·`Unresponsive(pending)`·`WorkerFailed` 넷. `pending.wait(timeout)`이 있다.
  - **host 루프:** 1 ms 턴. 기한을 넘긴 첫 턴에 기한 보고를 1회 보내고, 그 뒤로는 `Closed`만 보낸다. 끝난 스레드는 `is_finished`일 때만 join한다. 봉인은 `try_lock`으로만 시도하고 실패하면 다음 턴에 다시 한다. `NetworkFinalized` 없이 끝난 네트워크 스레드는 감독 정산한다. 끝난 IO 스레드의 셀이 `Pending`이면 `Failed`로 보조 CAS한다.
  - **IO 스레드:** core Closed 뒤 `finish`, 직후 `at`을 읽고, 정리까지 `catch_unwind` 안에서 마친 다음 **셀 CAS를 마지막 동작으로** 한다. panic이면 `worker_failed`·`io_failed`, `drain_failed`를 거쳐 `Failed`.
  - **네트워크·tap 스레드:** 정상 종료, `NetworkFinalized` 없는 panic, 계수 확정 뒤 멈춤, 취소 신호까지 정지, tap 리스너 정지 지연.
  - **보고 판정:** §5.9의 `files_late: Option<bool>`·`files_complete()`·`files_settled()`·`is_lossless()` 식을 그대로 옮겼다.
  - **멈춤 지점:** IO는 `drain_failed` 안·셀 CAS 직전·직후, host는 시작 전, 네트워크는 계수 확정 뒤.
  - 모든 `shutdown()` 반환에서 「기한 + `REPORT_GRACE` + 여유 40 ms」 이내를 단언.
- **판정 — §7 단계 0 ④ 목록 10개 모두 합격(시험 13개):**

| ④ 항목 | 시험 | 결과 |
|---|---|---|
| 무보고 host 정지 → 기한 + `REPORT_GRACE`에 `Unresponsive` | `s4_silent_host…` | 수신 상한(≥ 400 ms)에서 `Unresponsive(pending)`. host 재개 뒤 첫 `wait` = 늦게 쓴 기한 보고(`written_at` ≥ 기한, core 기한 실패로 확정), 다음 `wait` = `Closed`. 기한 보고 1회 |
| core Closed 뒤 `finish` 실패 → 파일 실패 | `s4_finish_failure…` | 한 IO 스레드가 맡은 두 출력 중 하나만 실패해도 셀 `Failed`·`io_failed`, `files_complete()` 거짓·`files_settled()` 참 |
| core Closed 뒤 기한을 넘긴 `finish` 성공 → `files_late` | `s4_late_finish…` | 기한 보고: `files_late = None`·미확정 → `Closed`: `Some(true)` → 성공 아님 |
| `finish` 대기 중에도 host 기한 보고 1회 | 위와 `s4_silent_host…` | 두 경우 모두 `deadline_reports` = 1, 이후는 `Closed`뿐 |
| 봉인 잠금 실패 턴 → `finalized = false` | `s4_seal_lock_miss…` | 시험이 hub 잠금을 쥔 채 기한 → 기한 보고 `finalized: false`. host는 막히지 않고 턴마다 재시도한다. 잠금을 놓으면 정산, 취소된 스레드 join → `Closed`(finalized·reclaimed 참) |
| 발행 셀 기록 전 IO 정지 → `files_late = None`·최종 성공 | `s4_io_stall_between…` | 기한 보고: 셀 `Pending`·`None`·미확정. 재개 → `Published{at ≤ 기한}` → `Closed` 성공(늦게 도착해도 지연이 아님) |
| `NetworkFinalized` 없는 네트워크 스레드 panic → host 정산·join·`Closed` | `s4_network_panic…` | `Closed`(finalized·reclaimed 참), 파일 성공, `worker_failed` 거짓(격리). 정산은 **스레드가 끝난 그 턴**(기한 전)에 일어남 |
| 회수 지연 → `finalized` 참·`reclaimed` 거짓 | `s4_reclaim_delay…` | 기한 보고 `finalized: true, reclaimed: false`, 파일 판정은 이미 성공 확정. `wait(50 ms)` = `Unresponsive`, 스레드가 끝나면 `Closed` |
| `finish` 전 IO panic → 셀 `Failed`·IO 회수 뒤 `Closed` | `s4_io_panic_before_finish…` | `drain_failed` 중 기한 보고: 셀은 아직 `Pending`이지만 `io_failed`로 실패 확정(`files_settled()` 참). 재개 → 셀 `Failed` → `Closed` |
| 모드 4종의 `Closed` 조건과 보고 값 | `s4_four_modes…` | **파일만:** `network`·tap 없음, `is_lossless() = files_complete()`. **파일 + tap:** 리스너 정지 지연 중 `Incomplete`(`tap_done: false`, 파일 판정은 성공) → `Closed`. **혼합:** 둘 다 채움. **네트워크만:** 셀 없음, `files_late = Some(false)`, `files_settled()`·`files_complete()`·`is_lossless()` 참 |

- **추가 행(§5.9 시험 목록):**
  - **RV-268:** 마지막 `finish` 뒤 정리 단계에서 panic이 나면 성공이 보고됐다가 실패로 바뀌는 일이 없다(기한 보고부터 실패 확정). IO 스레드 2개 중 하나만 늦으면 `None`.
  - 셀 게시 뒤 회수가 늦으면 기한 보고·최종 보고 모두 성공이고, `Closed`만 늦어진다(판정은 단조).
  - core가 끝내 닫히지 않으면 실패로 확정되고, `wait`는 `Unresponsive`.
  - host가 panic하면 기한 전에 `WorkerFailed`.
  - host 턴 지연으로 기한 보고가 기한 + 100 ms에 와도 수신 상한 안이면 `Incomplete` 행(도착 시각은 판정에 쓰지 않음).
- **검출력(돌연변이 6개, 확인 뒤 되돌림):** 6개 모두 시험 1개 이상이 실패했다.
  - M1 셀 CAS를 정리 전에 함
  - M2 `files_late`를 보고 작성 시각으로 판정
  - M3 기한 보고를 매 턴 보냄
  - M4 봉인을 `lock()`으로 기다림
  - M5 IO join을 블로킹으로 함
  - M6 네트워크 스레드가 끝나도 정산하지 않음 — 처음에는 **살아남았다**. 기한 턴의 정산 경로가 늦게나마 같은 결과를 내기 때문이다. 「정산이 기한 전에 끝남」 단언을 추가한 뒤 잡혔다.
- **반복:** 13개 시험 10회 연속 Pass(실행마다 60 s 제한, 각 약 0.45 s). Clippy(`-D warnings`)·fmt Pass. **관찰:** 돌연변이 확인 중 M6 상태 파일로 돈 실행 1회가 끝나지 않아 중단했다(명령 연결 오류로 돌연변이가 남은 상태였음, 파일은 백업으로 복구해 확인). 같은 상태로 3회 다시 돌렸을 때는 재현되지 않았고 원인은 확인하지 못했다. 단계 2 종료 시험은 실행마다 시간 제한을 둔다.
- **단계 2로 넘기는 것:**
  - **host 루프는 막히지 않아야 한다:** join은 `is_finished`, 봉인은 `try_lock`, 발행 셀은 이벤트 없이 직접 읽기. M4·M5가 이를 깨면 바로 수신 상한 실패가 났다.
  - **결정적 훅:** IO 스레드에 `drain_failed`·셀 CAS 직전·직후, 네트워크 스레드에 계수 확정 뒤, host에 턴 지연.
  - **시각 단언:** 「네트워크 실패는 스레드가 끝난 턴에 정산」처럼 다른 경로가 결과를 가릴 수 있는 곳에는 시각을 단언한다(M6).
  - **모델에서 시험하지 못한 것:** host의 보조 CAS(IO 스레드가 셀 CAS 없이 끝난 경우). 모델의 IO 스레드는 모든 경로에서 CAS하므로, 단계 2에서 조기 반환을 주입해 시험한다.
- **한계:** L1 고정·`loss_file` 스레드·`Detached`의 자원·실제 hub 봉인·위치 정산 계수는 모델에 없다. 이들은 §5.4 시험(단계 2)으로 남긴다. 시간 값은 모델용으로 줄였다(기한 100 ms, 유예 300 ms).
- **쓰기량·시간:** 디스크 측정 없음, 시험 실행 각 1분 이내.
- **모델 결함 정정(REV-084 RV-270, 2026-11-29):** 네트워크 스레드가 `NetworkFinalized` 없이 끝난 턴에 봉인 잠금을 못 잡으면, 회수 분기는 다시 시도하지 않고 기한 경로에서야 정산했다(회수 직후부터 기한까지 재시도 공백). spike `6a2cdfe`에서 회수와 정산을 따로 추적해 매 턴 재시도하도록 고치고, 결정적 시험 `s4_seal_miss_on_the_reclaim_turn_is_retried_before_the_deadline`(panic → join → 잠금 경합 → 기한 전 정산)을 추가했다. 이전 동작으로 되돌리면 실패한다. 시험 14개, 5회 반복 Pass. MS-013 §5.9 문구에 재시도를 명시했다. **보강(RV-279):** 처음 판의 시험은 40 ms 고정 보유라 이전 동작도 스케줄에 따라 통과할 수 있었다. `7f109c0`에서 봉인 실패(`try_lock` 거절)를 관측한 뒤 잠금을 풀도록 바꿨다. 이전 동작은 panic 지연 5 ms·55 ms 모두에서 실패한다(10회 반복 Pass).
- **한계 정정(REV-084 RV-271):** 모델의 `is_lossless()`는 파일 성공 + `network.finalized`만 본다. 손실 계수(cut·unacked 등)와 L1 고정이 없어, 실패로 정산한 상태도 무손실로 판정할 수 있다. 위 「§5.9 식을 그대로 옮겼다」는 파일 판정(`files_late`·`files_complete()`·`files_settled()`)과 모드별 완료 조건에 한정한다. 실제 무손실 계약은 TASK-050 S4에서 정상 무손실과 손실 동반 확정 두 경우로 검증한다.

<a id="ev-142"></a>
### EV-142 — TASK-048 S5 H6 1차 판정(MS-013 §8.2 H6 프로필, NFR-009)

- **대상:** 로컬 spike 브랜치 `spike/task-048-s2-observer` `6b1d755`(**병합·push 안 함**).
  - spike 전용 환경 변수 `DOT_LOGGER_SPIKE_OBSERVE=<MiB>`가 있으면 facade host가 `Router::with_observer`로 **모든 채널을 observe**한다. 링 64 MiB, 턴당 복사 예산 = `bytes_per_turn`.
  - 소비 스레드 1개가 링을 계속 비우며 payload마다 crc32를 계산한다 — 「구독 1개 정상 수신」의 대용이다. hub·gRPC·인코딩은 없다.
  - 하네스는 `examples/h6.rs`. 쓰기 직전 같은 프로세스에서 tmpfs·여유 공간 ≥ 4 GiB를 단언한다.
- **프로필(§8.2):**
  - 같은 하네스의 결정적 입력이다. writer 2개: 256 B 제어 기록과 64 KiB raw 프레임, soak 비율 5,000 : 10 /s에 배율 k.
  - quota 고정: 소형 16,384 슬롯, raw 64 슬롯. memory 512 MiB, IO 스레드 1개.
  - 파일 출력 1개: `/dev/shm`(tmpfs), ring 2 GiB, `sync_every` 100 ms, drop 3 s.
  - 무손실 = 60 s 동안 `Capacity` 거절 0 && `is_success()` && `complete == assigned`.
- **환경:** Linux 7.0.0-44-realtime, 16 CPU, governor `powersave`, affinity 없음, Rust 1.96.0 release. **AI 세션 작업 중 실행**(EV-130의 대기 중 사건 없음 조건). SSD 쓰기 0(tmpfs만, 빌드 산출물 제외). 측정 시간 약 13분.
- **P(파일만):**
  - 10 s 탐색: k = 40·45·50·55는 무손실, 60은 거절 1, 80은 7, 100은 86,073.
  - 60 s 확인: k = 50·55·58 무손실.
  - → **P = k 58 = 112.25 MB/s·290,580 건/s**(60에서 10 s 안에 거절이 나므로 경계는 58~60).
- **H6 판정 — 합격(go 권고):**

| 기준(H6, 2026-11-28 승인) | 파일만 | 파일 + observer | 판정 |
|---|---|---|---|
| 0.8P(k 46.4) 60 s 무손실 | — | 거절 0·`complete == assigned`·89.80 MB/s, 복사 13,947,840건·5.39 GB, `ring_full`·`copy_budget_dropped` 0 | **합격** |
| (참고) P(k 58) 60 s | 무손실 112.25 MB/s | **무손실** 112.25 MB/s, 복사 17,434,800건, `ring_full` 0 | P에서도 무손실 |
| 포화 처리량 감소 ≤ 10%(60 s × 3회 교대) | 209.54·208.89·210.57 MB/s(평균 209.67), 412,831 건/s | 199.05·199.21·198.65 MB/s(평균 198.97), 392,222 건/s | **−5.10%(바이트)·−4.99%(건수)**, 합격 |

  - 포화 실행은 6회 모두 `is_success()`이고 `complete == assigned`였다. observer 쪽은 L1 보존식이 성립했다(관측 = 복사, `ring_full` 0).
  - 회차 사이 흩어짐: 파일만 ±0.8 MB/s, observer ±0.3 MB/s로 감소폭(약 10.7 MB/s)보다 작다.
- **해석과 한계(S6·단계 5로 넘김):**
  - 네트워크 쪽은 대용(링 비우기 + crc32)이다. 실제 hub 분배·protobuf 인코딩·gRPC 송신은 네트워크 스레드에서 돌므로 dispatcher 복사 비용과는 별개다. 하지만 CPU·메모리 대역 경합은 더 커질 수 있다 → **확정 판정은 단계 5**(MS-013 §7).
  - spike 링 쓰기는 `write_chunk`(0 채움) + 바이트 반복 복사라 최적화되지 않았다. 제품 구현(`copy_from_slice`)이 이보다 느려질 이유는 없다.
  - 포화에서는 두 writer가 모두 최대로 돌아 소형·대형 비율이 soak 비율이 아니다(바이트 기준 약 50 : 50).
  - 링 64 MiB는 메모리 예산 밖이다(spike).
  - `powersave`·RT 커널 한 대의 측정이다.
- **S5 남은 항목(이번 실행 밖):** legacy tap 처리량 기준선(gRPC 구독자 필요), Windows·macOS 새 스레드 대기 방식의 깨우기 측정(CI 필요).
- **근거 범위 정정(REV-084 RV-273, 2026-11-29):**
  - **입력 순서·비율:** 두 writer가 각자 시계와 번호로 부하를 만들므로, 채널을 합친 입력 순서는 두 구성에서 같다고 단언할 수 없다. 포화에서 크기 비율도 같다고 할 수 없다.
  - **처리량 산출:** 처리량은 수락 바이트를 지정 시간으로 나눈 값이다. 완료는 종료 뒤 `complete == assigned`로만 확인했고, 60 s 동안의 파일 완료율을 직접 잰 것은 아니다.
  - **판정 방식:** 판정은 `Incomplete`에서도 내부 보고를 꺼내 `FacadeReport::is_success()`로 봤다. `Shutdown` 변형은 기록하지 않았다(종료 4~92 ms, 기한 30 s).
  - **P의 의미:** P = k 58은 「60 s를 통과한 가장 높은 표본」이다. k 60의 10 s 단발 거절이 그 위의 지속 가능한 속도를 배제하지는 않는다.
  - **유지되는 것:** −5.1%와 go 권고는 **로컬 복사 비용의 1차 비교 근거**로 유지한다. 확정은 TASK-053(위 조건을 하네스에 반영)이다.

<a id="ev-143"></a>
### EV-143 — TASK-048 S5 잔여(legacy tap 기준선·K11 깨우기)와 S6 마감 회귀

- **G0 기록:** ~~2026-11-29 Human 「S6까지 진행하면 … 독립리뷰요청」을 G0 go로 기록~~ → 아래 「G0 기록 정정」(REV-084): Human 확인 대기.
- **legacy tap 기준선(§8.2 공통 관측점, 로컬 spike `bfa5fa1`):**
  - 하네스: `crates/dot-logger-client/examples/tap_baseline.rs`. H6와 같은 프로필·tmpfs(쓰기 직전 같은 프로세스에서 단언)에 `remote()` 기본 한도를 켠다.
  - 구독자: 루프백 gRPC 구독 1개. `ReceiverConfig.records` 64가 기본 `subscription_bytes` 4 MiB가 64 KiB 프레임에 허용하는 최대다. 128 이상은 서버가 `InvalidInput`으로 거절한다.
  - 수신 방식: 단일 스레드 tokio runtime에서 `next` → `handoff`(ACK)를 기록마다 한다.
  - ①~④: 생성 = RT 수락, 구독자 고유 기록(payload seq 비트셋)·바이트·중복·Gap, writer 종료 뒤 마지막 수신까지 시간.

| 실행 | 결과 |
|---|---|
| 10 s 탐색 | k 0.1·0.5·0.7·0.9 무손실, k 1은 5 s 안에 Gap 5 |
| **60 s k 0.9** | **무손실**: 270,540건 모두 수신, 중복·Gap 0, 1.74 MB/s, 배출 10 ms |
| 60 s k 0.8 | 무손실, 1.55 MB/s, 배출 5 ms |
| 60 s 포화 | 파일 쪽 176.2 MB/s(성공)에 구독자 **11.8 MB/s·44,053 건/s**, Gap 18,179,410건(11,544,204 frame), 중복 0 |

  - **해석:** 이 프로필에서 legacy tap의 무손실 상한(k 0.9 ≈ 4,500 건/s)은 파일 P(k 58)의 약 1/65다. 포화 수신도 파일의 약 1/15다. 기록마다 frame·ACK 창 64가 돈다. 소형 기록이 많은 혼합에서 네트워크 경로의 기록당 비용이 지배적이다(EV-105의 대용량 784 MB/s와 대조).
  - 병목 위치(서버 구독 송신·hub 잠금·client 기록당 `block_on`·ACK RPC)는 **분해하지 않았다** → 위험 K14(MS-013 §9.1)로 등록하고 단계 2·5로 넘긴다.
- **K11 깨우기(macOS·Windows CI):**
  - 임시 브랜치 `tmp/task048-wake`(`9d7738a`)는 ci.yml을 macOS·Windows 작업 하나씩으로 바꿨다. run `46230900034` 2/2 Pass(2026-11-29 05:51 UTC). 확인 뒤 원격·로컬 브랜치를 삭제했다. spike 커밋이 그 브랜치의 조상으로 잠시 원격에 있었다.
  - 시험: `crates/dot-logger/tests/spike_048_wake.rs`(release, 직렬). 각 400회, 단위 µs, p50/p99/max.

| 방식 | Linux(로컬 RT) | Windows 2025 x86_64 | macOS 15 arm64 |
|---|---|---|---|
| `park_timeout` + `unpark` | 71 / 140 / 159 | **18 / 24 / 31** | **44 / 189 / 4,316** |
| `Condvar` notify | 68 / 137 / 179 | **11 / 22 / 31** | **50 / 221 / 1,927** |
| `sleep(50 µs)` 폴링(게시→관측) | 66 / 122 / 158 | 532 / 550 / 564 | 568 / 746 / 791 |
| `sleep(50 µs)` 실제 | 112 / 196 / 203 | 530 / 551 / 1,021 | 707 / 799 / 3,354 |
| `sleep(200 µs)` 실제 | 263 / 317 / 378 | 529 / 556 / 580 | 2,733 / 2,858 / 3,080 |
| `sleep(1 ms)` 실제 | 1,064 / 1,188 / 1,204 | 1,533 / 1,572 / 1,678 | 11,038 / 13,629 / 13,714 |

  - **판정:** 네트워크 출력 스레드는 **이벤트 깨우기**를 써야 한다. dispatcher가 링에 게시한 뒤 `unpark`(또는 `Condvar`)로 깨우고, 시간 상한 대기는 보조로만 둔다. sleep 폴링은 Windows에서 약 0.5 ms, macOS 러너에서 1 ms 요청이 약 11 ms라 소형 처리량을 묶는다(EV-128과 같은 원인). macOS의 max 값(수 ms)은 공유 CI 러너 잡음으로 보고 p50·p99로 판정했다.
  - 단계 2 S2 설계 입력: 턴마다 게시가 있을 때만 1회 `unpark`해서 기록당 비용을 만들지 않는다.
- **S6 마감 회귀(main `f199166`, 제품 코드는 `2017ae3` 이후 변경 없음):**
  - 두 Rust(1.96.0·1.85.0) workspace all-features 각 **757 Pass·실패 0·5 ignored**.
  - Clippy(1.96.0, workspace all-targets all-features, `-D warnings`) Pass.
  - 마지막 코드 CI는 `2017ae3` run `46153930518` 19/19(EV-138). spike 코드는 main에 없다.
- **쓰기량·시간:** tap 측정은 tmpfs만 썼다(SSD 0), 약 5분. CI 약 3분.
- **근거 범위 정정(REV-084 RV-274·277, 2026-11-29):**
  - **tap 수락 집계:** `generated_accepted`는 두 writer의 수락 합계이고, 생성과 따로 세지 않았다. 거절이 있어도 수락분을 모두 받으면 `tap_lossless`가 참이다.
  - **tap 관측 종료:** 구독자는 writer 종료 뒤 2 s 유휴로 먼저 끝나고, 그 뒤 logger를 종료했다. 그래서 종료 정리에서 나온 배출은 기준선에 없다.
  - **ACK 표현:** `handoff`는 ACK를 등록하고 RPC를 묶을 수 있다. 위 「기록마다 frame·ACK 창 64가 돈다」는 기록마다 RPC가 왕복한다는 뜻이 아니다.
  - **k 0.9의 의미:** 이 하네스(수신 창 64, 기록마다 `block_on(next)`·`block_on(handoff)`)에서 60 s 무손실을 확인한 가장 높은 표본이다. 확정은 TASK-053이다.
  - **K11 표본 수:** 「각 400회」는 게시 시도 수다. 실제 관측 수도 세 OS·네 방식 모두 400이었다(로그의 `n=400`, 합쳐진 알림 0). 다만 시험은 절반 넘게 관측하면 통과하도록 짜여 있다. 실제 링·큐 조건은 TASK-050 S2에서 다시 본다. macOS max 값의 원인은 이 시험으로 확인하지 못했다.
- **G0 기록 정정(REV-084 승인 재검토 의견):**
  - **원문:** Human 원문은 「S6까지 진행하면 현재 TASK에 대한 독립리뷰요청을 작성하고, 리뷰 세션에게 직접 연락하여 리뷰를 요청하고, 리뷰 결과도 직접 리뷰 세션에게 받아서 결과 처리하자」이다.
  - **직접 지시 범위:** S5 잔여·S6·리뷰 요청·결과 처리다.
  - **개발 세션의 해석:** 위 첫 줄의 「G0 go(단계 1 착수 가능)」는 개발 세션의 해석이었다. 그래서 **G0는 「H6 1차 합격(기술 판정) — 단계 1 착수 승인은 Human 확인 대기」로 고친다.** TASK-049 착수 전에 Human에게 확인한다. → **2026-11-29 Human 「승인」**(TASK-048 Done 보고 뒤): G0 go, 단계 1 착수.

<a id="ev-144"></a>
### EV-144 — TASK-049 S1~S4: core 복사 observer(MS-013 단계 1)와 F1 `Plan` 골든 1회 갱신

- **대상:** main 작업 트리(이 EV를 넣은 커밋). S1 계약 API §25.1, S2 `65ba8a1`(내부 출력 모델, 골든·회귀 수정 없이 Pass — 두 Rust 각 757). S3·S4는 이 커밋.
- **구현(S3):**
  - `Route.observe`, `RoutingConfig.observer: Option<ObserverConfig>`, `Router::take_observer()`, `ObserverReader`(`Send + 'static`), `Dispatcher::set_observer_enabled`·`observer_counts`, `Resource::External`, `QueryBudget: Clone`.
  - 링은 항목 링(`CapturedRecord`, `ring_records` + 제어 자리 5)과 payload 바이트 링 두 개다. payload를 먼저 게시하고 항목을 게시한다.
  - 예약(payload + 항목 영역 + 링 머리·계수기 + `Box<Observer>`)은 external 장부에서 Router 수명 동안 잡는다.
  - observe는 설정 갱신 bank(revision·채널별)에 있고, patch는 configured observer ID만 허용한다. observe만 바꿔도 route 변경으로 세고, Some → None은 정보 손실이다.
  - completion `RoutePlan.observe`·`Registry::matches` 대조, ④ 기록은 손실 cause 없이 종결한다.
  - 파일 0 구성은 observer가 있을 때만 시작한다(Router·Registry).
  - spike(EV-139)와 다른 점: observer 설정이 별도 생성자가 아니라 `RoutingConfig` 안에 있다(bank·Registry 검증을 위해). revision별 observe를 구현했다. 링 쓰기는 `write_chunk` + `copy_from_slice`다.
- **시험:**
  - `tests/tc_015_observer.rs` 10개(S1 Red: 새 API 없이 컴파일 오류 19개 → S3 Green):
    - ① 출력 0·미구성 observer·다른 ID 거절
    - 링·턴 예산 < 최대 기록 거절
    - external 예약 초과 → `BudgetExceeded{External}`, Router drop 뒤 `used_bytes()` 0
    - ④ 파일 0: 시작·이벤트 0·raw 2 슬롯 10회 회수·loss 0·`totals.records` 20/`assigned` 0/`pending` 0·`request_sync(&[])` = `Err(InvalidConfig)`(직접 단언)·`sync_files: true` 종료 `is_success()`(직접 단언)
    - ②④⑤ 한 구성: ② 채널이 observer 없는 구성과 같음·④ `NoRoute` 0·⑤ 파일 셀만·링 순서 = 분배 순서
    - 턴 예산 드롭·payload 부족·항목 부족 `ring_full`·스위치 끔·L1 보존식·reader와 dispatcher 계수 일치
    - 짧은 버퍼는 항목을 소비하지 않음·reader 스레드 이동
    - revision별 observe(1 관측 → 2 미관측 → 3 observer-only에서 `NoRoute` 0)·잘못된 patch ID `InvalidPatch`·observe-only 변경의 `changed_routes`·`information_loss`
    - Registry·Router observe 불일치 → `InputsMismatch`
    - **격리(S4):** raw 2 슬롯·Important/Normal·파일 포화. reader 실행 대 정지에서 **입구 호출 결과**(RT `Capacity` 포함, 도달 단언)·턴별 결과·drop·파일 기록 순서가 동일하고, 링 쪽 결과는 실제로 다름(공허하지 않음 단언)
  - `routing/observer_tests.rs`(crate 안 `cfg(test)`): 파일 출력이 멈춘 채 다른 기록을 쥐고 reader도 멈춘 상태에서 observer-only `SharedPayload` 최대 보유 턴 = **0**.
- **F1 `Plan` 골든 1회 갱신(2026-11-29 Human 승인 조건, TASK-048 Human 확인 사항):**
  - **타입 크기(Linux x86_64, 변경 전 → 후, 임시 probe로 측정 뒤 제거):**
    - `Route` 32 → 40 B(+8, route마다)
    - `Router` 240 → 304 B(+64: `Option<Box<Observer>>` + `Option<ObserverReader>`)
    - 설정 갱신 `State` 256 → 296 B(+40: bank 두 개의 observe 슬라이스 머리 + observer ID)
    - 채널당 bank observe 플래그 2 B(+2n)
    - `Dispatcher` 208 B·completion `RoutePlan` 32 B·`Registry` 224 B는 그대로
  - **산식:** Δ`required` = 64 + 40 + 10n(n = 채널·route 수), Δ`control` = 40 + 2n이다. 자동 총예산은 Δ`total` = Δneed + ⌈10% 여유⌉ 차이이고 그 차이는 `output`으로 간다. 고정 총예산은 `total` 불변, `output`이 control 증가만큼 줄어든다.
  - **Linux(이 PC, 두 Rust 같음):**

| 구성 | n | Δrequired | Δcontrol | Δoutput | Δtotal |
|---|---|---|---|---|---|
| l1_control_1khz | 1 | +114 | +42 | +84 | +126 |
| explicit_three_outputs(고정 총예산) | 3 | +134 | +46 | −46 | 0 |
| partial_budget_io_threads | 1 | +114 | +42 | +83 | +125 |
| events_telemetry | 1 | +114 | +42 | +83 | +125 |
| l1_remote | 1 | +114 | +42 | +83 | +125 |
| l1_tracing | 2 | +124 | +44 | +93 | +137 |

  - **macOS arm64:** 임시 브랜치 `tmp/task049-golden-macos`(`aef3674`, 확인 뒤 원격·로컬 삭제)에서 ci.yml을 macOS 골든 작업만으로 바꿨다. run `46242386563`(골든 불일치로 의도된 실패)에서 1.85.0·1.96.0 실측값이 같았고, 차이도 같은 산식이었다(required +114·+124·+134, control +42·+44·+46).
  - **갱신 방식:** 6개 구성 모두 **바이트가 아닌 필드(input·raw·external·worker·sync·drop·batch·quota·filled·warnings)가 같음**을 스크립트로 단언한 뒤, 기대값을 실측 고정값으로 바꿨다(Linux·Apple 각 6). 제품 `size_of` 산식을 기대값에 쓰지 않았다. 비교 방식·다른 골든·기존 회귀는 그대로다.
- **회귀:**
  - 두 Rust(1.96.0·1.85.0) workspace all-features 각 **768 Pass·실패 0·5 ignored**(757 + 통합 10 + 단위 1). `-p dot-logger --no-default-features` Pass.
  - Clippy(workspace all-targets all-features, `dot-logger` no-default-features, `-D warnings`) Pass.
  - `check-external-consumer.py`(1.96.0) Pass, `check-integration-surface.py` Pass(facade 표면 불변).
  - 리터럴 갱신: 컴파일러 오류 위치에만 `observe: None`·`observer: None`을 넣었다(23개 파일). 공유 파일이 경로를 바꿔 중복 보고되어 생긴 중복 삽입은 제거했다.
- **남은 것(S5):** CI(3 OS × 2 Rust·exchange·audit·Miri), dot-probe 빌드 영향 목록, 단계 1 단독 독립 리뷰.

<a id="ev-145"></a>
### EV-145 — TASK-049 REV-085 조치(core observer 단독 리뷰, Conditional P1 1·P2 4·P3 3)

- **대상:** 이 EV를 넣은 main 커밋(코드와 문서). 이전 코드 `8dbe850`.
- **조치:**

| ID | 조치 | 시험 |
|---|---|---|
| RV-280(P1) | `Registry`가 observer ID를 보관하고, `Registry::matches`가 observer 유무·ID를 대조한다. `enable_config_updates`(이미 `matches`를 거침)와 `Router::new`가 함께 막힌다. 그래서 「bank만 observer를 아는」 구성이 시작하지 않는다 | `observer_must_agree_across_registry_config_banks_and_router`: Registry 없음 + bank 있음 → `Untracked`, Router에만 있음 → `InputsMismatch`, Registry 있음 + Router 없음 → `InputsMismatch` |
| RV-281 | 링 예약을 두 끝이 공유하는 `Arc<Shared>`로 옮겼다. 마지막 끝이 사라질 때 반환한다(rtrb backing과 같은 수명). 예약에 공유 상태와 `Box<Observer>` 크기를 포함한다 | `the_reservation_lives_until_both_ring_ends_are_gone`: reader 마지막·Router 마지막 두 순서 |
| RV-282 | `Router::new`가 `budget.limit_bytes() == memory.external_bytes`를 확인한다(다르면 `InvalidConfig`). 계약에 「세션당 장부 하나를 복제해 공유」를 명시 | `a_ledger_from_another_plan_is_refused` |
| RV-283 | 입구 등록은 선택 target 0일 때만, 등록 때 확정한 채널 인덱스로(`State::observed_at`) bank를 읽는다. 파일 target이 있는 기존 경로의 추가 조회는 0 | 기존 회귀(경우표 ②④⑤·revision 시험 Pass) |
| RV-284 | L1 계수에 seqlock(기록 하나의 `observed`+결과를 한 구간으로)을 둔다. `ObserverReader::counts()`는 3회 시도 뒤 직전 일관 스냅샷을 돌려주므로 늘 보존식을 만족한다. dispatcher 쪽 값은 정확하다. `backlog()`의 표본 의미를 계약에 적음 | `a_concurrent_reader_sees_ordered_intact_records_and_conserved_snapshots`: 소비자 스레드의 스냅샷 모두 보존, 끝 스냅샷 = 정확값 |
| RV-285 | 검증 책임 분담을 API §25.1에 명시: 정체성·일관성은 세 곳, 크기·예산은 Router만 | 문서 |
| RV-286 | 0 B 기록으로 항목 영역만 채워 `ring_records`개 뒤 `ring_full`(제어 자리 보존). 다른 스레드 소비자로 67 B payload 영역 wrap·FIFO(`accepted_seq` 증가)·내용 무결성 3,000턴. 격리 시험이 입구 결과를 실제 오류 변형(`Capacity` 등)·`accepted_seq` 그대로 비교 | `the_entry_area_keeps_its_control_slots`, 위 동시 시험, 격리 시험 개정 |
| RV-287 | TASK-049 목표와 CHANGELOG에 breaking 범위(필드 2·변형 1)와 추가 API(`QueryBudget: Clone`·`Debug` 포함)를 적음 | 문서 |

- **검출력(돌연변이 4개, 확인 뒤 되돌림):** 각각 3회 실행에서 시험 1개 이상 실패 — `matches`의 observer 대조 제거, 제어 자리 보존 제거(`<= CONTROL_SLOTS` → `== 0`), seqlock 없는 reader 계수, 장부 한도 확인 제거.
- **골든 `Plan`:** 다시 바뀌지 않음(`Registry` 224 B·`Router` 304 B 그대로, 임시 probe로 측정). F1의 1회 갱신은 `8dbe850` 그대로다.
- **회귀:** 두 Rust(1.96.0·1.85.0) workspace all-features 각 **773 Pass·실패 0·5 ignored**(768 + 5). `tc_015_observer` 15개 10회 연속 Pass. Clippy(all-features, `dot-logger` no-default-features, `-D warnings`) Pass.
- **후속 조치(조치 확인에서 나온 RV-288~290, 2026-11-29):**
  - **RV-288:** reader 캐시 `Mutex`를 공유 상태 안의 원자값 12개로 바꿨다. 첫 잠금 할당(Apple 64 B)이 예약 밖에 생기지 않는다. reader·Router 크기는 그대로다.
  - **RV-289:** 동시 시험을 신호 기반으로 바꿨다. 1단계는 reader가 기다리는 동안 `ring_full`까지 채우고, 2단계는 출발 신호 뒤 매 반복 양보한다. 종료 뒤 남은 항목도 같은 검증을 거친다. `taskset -c 0`(CPU 1개) 6/6, 일반 6/6 Pass.
  - **RV-290:** `Registry::matches`가 route마다 observe ID = observer ID를 확인한다. 같은 observer ID + 다른 route ID → `enable_config_updates` `Untracked` 단언을 추가했다. 대조를 지우는 돌연변이에서 실패한다.
  - **회귀:** 두 Rust 각 773 Pass, Clippy Pass, 골든 불변.
  - **RV-291:** 동시 시험을 다시 보강했다.
    - 1단계 채움 루프에 상한(1,000 턴)을 두었다.
    - 2단계는 복사 바이트가 링을 8바퀴(8 × 67 B) 돌 때까지 진행한다. 링이 차면 reader 진행(소비 수 증가)을 제한 시간(10 s) 안에서 기다린다.
    - reader가 링 끝에서 나뉜 기록 수를 직접 세어 ≥ 1을 단언한다.
    - 결과: `taskset -c 0` 8/8, 일반 8/8, 1.85.0 Pass. reader가 나뉜 payload의 뒷조각을 버리는 돌연변이에서 「intact payload」 단언이 실패한다.
  - **RV-292:** `done`을 drop guard(`DoneOnDrop`)로 세운다. 정상 종료와 producer panic 모두에서 reader가 끝나고 `thread::scope`가 반환한다. reader 루프 전체에도 제한(20 s)을 두었다. `go` 직후 producer panic을 주입한 판은 매달리지 않고 1 s 안에 실패로 끝났다(주입 되돌림). 정상 판은 CPU 1개 8/8·일반 8/8 Pass.


<a id="ev-146"></a>
### EV-146 — TASK-049 S5 CI 발견: macOS 예산 정확 맞춤 시험과 Router 크기, `Plan` 골든 최종값

- **발견:** CI run `46242856341`(`8dbe850`)의 macOS 1.85.0·1.96.0에서 `tc_004_storage` 5개가 실패했다.
  - 대상: `an_expired_written_record…` 등 SegmentWriter 두 개가 출력 예산을 정확히 나눠 쓰는 시험.
  - 오류: `Budget { required: 126208, available: 126184 }`, 24 B 부족.
  - 원인: Linux는 여유가 남았지만 Apple은 구조체 크기가 달라 원래 여유가 약 40 + 8k B(k = route 수)뿐이었다. Router +64 B·route +8 B가 그 여유를 넘었다.
  - 이후 커밋(`73417f4`·`06ba9fd`·`7c7dc2c`·`3bc8cdb`)도 Router 크기가 같아 같은 결과가 예상되어 진행 중 실행 5개를 취소했다. `73417f4`의 Linux 동시 시험 실패는 RV-289에서 이미 고친 이전 판이다.
- **조치(시험은 수정하지 않음 — TASK-049 S2 조건 「`tc_004_storage` 수정 없이」):**
  - Router가 observer 두 끝을 **상자 하나**(`observer::Slot { observer, reader }`)에 담는다.
  - Router 240 → 256 B(+16, `u128` 정렬)로, 이전 +64에서 줄었다. `take_observer`는 상자 안 reader를 꺼낸다. 예약은 `Slot` 크기를 센다.
- **확인:**
  - 임시 브랜치 `tmp/task049-golden-macos-2`(run `46247081057`, 확인 뒤 원격·로컬 삭제)의 macOS arm64 1.85.0·1.96.0에서 `tc_004_storage` 26/26 Pass.
  - 로컬 두 Rust 각 773 Pass, Clippy Pass.
- **`Plan` 골든 최종값(F1):**
  - **재조정 경위:** `8dbe850`에서 고친 바이트를 단계 1 최종 후보 값으로 다시 맞췄다. F1 조건은 「단계 1에서 1회, 최종 바이트는 단계 1 후보에서 확정」이다. 단계 1 전(`1091484`) 대비 순변화는 1회이고, 바이트가 아닌 필드는 6개 구성 모두 같다(스크립트 단언).
  - **단계 1 전 대비 순변화(Linux와 macOS arm64 동일 산식):** Δrequired = 16(Router) + 40(설정 bank `State`) + 10n.
    - n=1 구성: +66
    - l1_tracing(n=2): +76
    - explicit_three_outputs(n=3): +86
  - **control:** Δcontrol = 40 + 2n(+42·+44·+46).
  - **자동 총예산 구성:** total·output에 10% 올림 여유가 더해진다(예: l1 total +72~73, output +30~31).
  - **고정 총예산 구성:** total 불변, output −46.
- **기록:** Apple 값 파싱에서 1.85.0 로그의 `failures:` 줄이 기대값과 실측값 사이에 끼어 처음엔 「두 툴체인이 다름」으로 보였다. 구성 이름만 받도록 고쳐 두 툴체인 값이 같음을 확인했다.
- **CI:** `e806590` run `46247359177` **19/19 Pass**(2026-11-29 09:25~10:21 UTC, 3 OS × 2 Rust·exchange·audit·Miri). REV-085 종료 뒤 변경 확인(리뷰 세션, 새 지적 0건).


<a id="ev-147"></a>
### EV-147 — TASK-050 S2: 네트워크 출력 스레드·hub 손실 회계(MS-013 §5.4)·`Health.network`

- **대상:** `27b3016`(코드·API §25.2·TASK-050·CHANGELOG). 이전 `24e45d6`(S1).
- **구현 요약:** hub `ledger` 잠금에서 L2·L3 전이 계수(잠금 순서 ledger → registry → 구독 상태), 칸 seqlock 게시, 항목 시작·offer·항목 끝, 감독 봉인 `try_seal`(멱등). `dot-logger-network` 스레드, host의 이벤트 깨우기(K11), 스레드 실패 격리. 공개 `Health.network`·`Health.durability`와 새 타입 5개. 구현 결정은 [API §25.2](../03_design_artifacts/interface_contract.md#252-facade-네트워크-출력보고종료-task-050-단계-2) 「S2 구현에서 정한 것」.
- **시험(MS-013 §5.4·§8.1 FR-022 행):**

| 시험 | 확인한 것 |
|---|---|
| `ledger_tests::an_item_is_targeted_filtered_offered_sent_and_acknowledged_once` | 항목 시작 직후 `targeted 2 = filtered 1 + offer_pending 1`(건수·바이트), offer 뒤 `offer_pending 0`, 같은 구독 재offer 무효, `sent`·`ack_pending` → `acked`, 구독별 계수 |
| `…a_full_window_is_gap_and_the_client_sees_the_same_count` | 창 1에서 3건 `gap`, client Gap 범위 크기 = 서버 `gap` |
| `…a_copy_that_can_never_fit_is_too_large_and_takes_no_transfer_number` | 창보다 큰 사본은 `too_large`, 다음 사본 전송 번호 1(구멍 없음) |
| `…ending_a_stream_cuts_queued_and_partial_copies_and_leaves_sent_unacked` | `sent` 1 → `unacked`, `partial`(첫 chunk만)·`queued` → `cut` 2, 종료 뒤 늦은 ACK `Gone`·계수 불변 |
| `…a_stream_ending_mid_item_stays_owed_until_the_item_ends` | 항목 도중 끝난 구독은 `offer_pending`에 남고(등식 성립), 항목 끝에서 `not_offered` |
| `…sealing_at_every_step_counts_each_copy_exactly_once_and_freezes_the_counts` | 중단 지점 6곳(항목 시작 전·필터 직후·Gap 직후·`too_large` 직후·offer 성공 직후·항목 끝 직전)마다 봉인 → 누적식·순간값 0·`copied = dispatched + no_subscriber + abandoned`, 봉인 뒤 항목 시작·offer·항목 끝·송신·ACK·가입 모두 거절·계수 불변, 재봉인 멱등, listener 관리 요청은 유지 |
| `…a_busy_ledger_defers_the_seal_to_the_next_turn` | ledger를 쥔 동안 `try_seal` 거짓, 놓은 뒤 참(RV-270) |
| `…a_lapsed_lease_ends_the_stream_with_cut_and_unacked` · `…disconnect_overflow…` | lease 만료·Disconnect 정책 종료의 `cut`·`unacked`·`gap` |
| `…ended_streams_keep_eight_details_and_the_rest_retire_into_the_totals` | 끝난 구독 상세 8개·`retired` 3, 활성 기준 가입 한도 |
| `…a_reader_meeting_a_writer_three_times_gets_the_last_snapshot_marked_stale` | 홀수 seq 고정 시 3회 뒤 마지막 정상 스냅샷 + `stale` |
| `…a_legacy_hub_counts_nothing_and_reserves_no_ledger` | `remote()` hub는 계수 0·ledger 예약 0(C5) |
| `logger::tests::a_failed_network_thread_degrades_only_that_output` | 스레드 panic 주입 → `Degraded(OutputLosing)`·`failed`, 잡힌 항목 `abandoned` 1·`ring_pending` 0, 이후 3건 `output_failed`, 파일 정상·종료 성공 |
| `dot-logger-client/tests/tc_015_network.rs` 6개 | 실제 client로: 수신 순서·내용, 모든 단계 등식(매 `Health` 스냅샷), 파일 전용 채널 미관측, `no_subscriber`→`dispatched`, 이탈 구독 `cut + unacked + acked = 6`·순간값 0, `remote()`만이면 `Health.network = None`, 소형 기록 2,048건 |

- **K11 깨우기:** 1 s 보조 대기 중 300 ms 쉰 뒤 기록 1건 → 3회 모두 500 ms 안에 L2 반영. host의 `network.wake()`를 지운 돌연변이에서 1회차 700 ms로 실패.
- **소형 처리량(Linux, 디버그 빌드, 구독 창 64·32건 묶음마다 ACK flush):** 2,048건 약 250 ms = 약 8,000건/s(3회 7,722~8,514). 성능 판정 아님 — 경로가 막히지 않음을 OS별로 보는 값. Windows·macOS 값은 아래 CI 로그.
- **회귀:** 1.96.0 802 Pass·5 ignored, 1.85.0 802 Pass·5 ignored(이전 783). Clippy(workspace all-features 두 Rust, dot-logger no-default·remote·all-features), rustdoc `-D warnings`(all-features·core-only), fmt, 공개 표면 36 → **41/60**(새 타입 5개·`Health` 필드 2·`OutputLosing`, 제거 0 — diff 확인 뒤 bless).
- **CI:** run `46385920050`(`27b3016`) **19/19 Pass**(2026-11-30 08:55~09:49 UTC, 3 OS × 2 Rust·exchange·audit·Miri). `tc_015_network` 6개가 Linux·macOS 15·Windows 2025 × 1.85.0·1.96.0 여섯 조합 모두 Pass — K11 깨우기(500 ms 상한)와 소형 2,048건(60 s 안·> 100건/s)이 세 OS에서 성립.
- **기록하지 못한 값:** CI는 통과한 시험의 stdout을 남기지 않아 Windows·macOS의 처리량 수치(`records/s`)가 로그에 없다. S2 수락 조건(경로가 막히지 않음)은 위 상한으로 확인했고, OS별 수치는 TASK-053(단계 5 측정)에서 잰다.


<a id="ev-148"></a>
### EV-148 — TASK-050 S2 후속: K14 계측 feature `profiling`(2026-11-30 Human 결정 D안)

- **대상:** 이 EV를 넣은 main 코드 커밋. 이전 `e44c0e3`.
- **구현:** feature `profiling`(dot-logger, dot-logger-client가 전달), core 모듈 `dot_logger::profiling` — 구간 8개(`Section`)·계수 10개(`Counter`), 프로세스 전체 합, `reset()`, SemVer 대상 아님. feature가 없으면 `span`·`add`가 빈 함수(ZST)라 계측 비용 0. hub 잠금은 `Held` 감싸개로 대기·보유 시간과 경합(먼저 `try_lock`, 실패 시 계수 뒤 `lock`)을 잰다. 계약은 [API §25.2](../03_design_artifacts/interface_contract.md#252-facade-네트워크-출력보고종료-task-050-단계-2) K14 행.
- **시험:** `profiling::tests::sections_and_counters_accumulate_and_reset`, `tc_015_network::profiling_measures_every_point_of_the_network_path`(기록 256건에서 구간마다 기록 수 이상 실행·계수 하한). feature-matrix에 `profiling`·`remote,profiling`·전체 3조합 추가 — 로컬 `profiling` 533 Pass, `remote,profiling` 581 Pass.
- **첫 관측(참고값, 판정 아님 — release, 디버그 정보, 이 PC, 구독 1·창 64·16 B 기록 256건·32건마다 ACK flush, AI 세션 작업 중):**

| 구간·계수 | 기록당 |
|---|---|
| `NetworkItem` | 3.3 µs |
| `HubLockHold` / `HubLockWait` | 3.2 µs / 1.4 µs(잠금 구간 기록당 약 5.4회) |
| `ServerChunk` / `ServerEncode` / `ServerAck` | 1.2 µs / 0.05 µs / 0.56 µs(요청당 약 15건) |
| `ClientFrame` / `ClientHandoff` | 0.32 µs / 0.16 µs |
| `HubLockContended` | 1.7회 |
| frame / 기록, ACK 항목 / 요청 | 1.0 / 약 15 |

  - 잠금 보유가 기록당 가장 큰 항목이고 경합이 기록당 1회를 넘는다. 잠금 구간마다 모든 구독 칸(S + 8)을 seqlock으로 다시 쓰는 게시가 주 원인으로 추정된다(미검증). 개선 여부·방법은 TASK-053 측정 뒤(K14).
- **회귀:** 1.96.0·1.85.0 각 804 Pass·5 ignored, Clippy(workspace all-features 두 Rust, dot-logger no-default·remote·profiling·remote+profiling·all), rustdoc `-D warnings`(core-only·all-features·workspace), fmt, 공개 표면 41/60 그대로(`profiling`은 facade 밖).
- **대상 커밋:** `4453fce`(feature), `69cb91e`(CI 디스크 조치).
- **CI 실패와 조치:** `4453fce` run `46398932358`에서 Linux contracts 두 작업 실패(17/19).
  - 1.85.0: feature 조합 뒤 외부 소비자 링크에서 `No space left on device`.
  - 1.96.0: 단계 결과 없이 도중 종료(같은 원인으로 추정, 로그 없음).
  - 원인: Linux는 feature 조합을 한 작업에서 모두 돌고, 조합마다 dot-logger 시험 실행 파일 약 45개가 새 해시로 쌓인다. `profiling` 3조합으로 18 → 21조합이 되자 러너 디스크가 찼다. 코드 결함 아님.
  - 조치(`69cb91e`): `check-feature-matrix.py`가 조합 하나가 끝날 때마다 `cargo clean -p dot-logger`(의존성 캐시 유지). 로컬에서 같은 명령이 조합별로 쌓인 dot-logger 산출물 60.9 GiB를 지웠다(`target/debug` 109 → 50 GB).
- **CI:** `69cb91e` run `46409458450` **19/19 Pass**(2026-11-30 11:27~12:30 UTC). `profiling`·`remote,profiling` 조합과 `profiling_measures_every_point_of_the_network_path`가 Linux·macOS 15·Windows 2025 × 1.85.0·1.96.0에서 Pass.


<a id="ev-149"></a>
### EV-149 — TASK-050 S3: 네트워크 전용 모드(MS-013 §5.8·§5.10)와 S2 게시 결함 정정

- **대상:** `f949b6c`. 이전 `69cb91e`.
- **Red:** 파일 출력 없이 `start()` → host가 IO 스레드 분할(`chunks_mut(0)`)에서 panic, `StartError::WorkerFailed`.
- **구현:** `budget::derive` — 파일 출력이 없으면 `sync_every = ZERO`·필수 아님·IO 스레드 0(worker 구획에서 IO 스택 제외). `resolve` — 주어진 `sync_every`는 `PlanWarning::Unused(Missing::SyncEvery)`, 프리셋이 채운 값은 경고·`preset_filled` 모두 제외. host — IO 스레드 0개, 주기 sync 생략.
- **시험(`tc_015_network_output.rs` 신규 5):**

| 시험 | 확인한 것 |
|---|---|
| `a_network_only_plan_has_no_periodic_sync_and_needs_a_drop_deadline` | `Plan.sync_every = ZERO`, 경고 없음, `drop_deadline` 없으면 `Missing([DropDeadline])` |
| `sync_every_without_a_file_output_is_unused` | 준 값 → `Unused(SyncEvery)`·시작 성공, 프리셋 → `preset_filled`·경고에 없음 |
| `a_network_only_logger_runs_and_closes_without_files` | `directories()` 빈 목록, `Durability::None`, `outputs` 빈 목록, `Running`, `mark_event` → `NotConfigured`, 100건 수락 → L1 `copied + ring_full = 100`·`no_subscriber = copied`(64칸 링 폭주분은 `ring_full`), 종료 `Closed`·성공·`assigned 0` |
| `a_network_only_plan_reserves_no_io_thread` | 같은 구성 + 파일 출력 대비 worker 구획이 IO 스택 2 MiB + 그 출력의 IO 묶음만큼 작음 |
| `a_network_only_budget_boundary_is_exact` | 기본 한도·writer 16개·`message_bytes` 2 KiB 각각 `memory_bytes = required`로 시작·종료, `required − 1`은 `StartError::Budget` — 실행 중 예약이 plan 합계를 넘지 않음 |

- **heap(`tests/network-heap`, 새 시험 패키지 — 계수 global allocator, `tests/rt-allocation`과 같은 방식):**
  - 재연결 1,000회(연결·구독·기록 1건 수신·handoff·종료, 약 1.2 s): 100회 뒤 대비 1,000회 뒤 live heap 증가 **0 B**(상한 512 KiB).
  - 최대 구독 4개가 읽지 않는 동안 1 s 포화(약 14만 건, gap 약 17.8만): 피크 live heap 시작 대비 **+0.6 MB**, 관리 예약 64 MiB + runtime 여유 16 MiB 상한 안. 같은 프로세스의 client 4개 포함.
- **발견한 S2 결함과 정정:** 포화 직후 `Health.network`가 `stale: true`에 값 0이었다.
  - 원인: S2는 잠금 구간마다 합계와 모든 구독 칸(약 420값)을 seqlock 하나로 다시 썼다. 네트워크 스레드가 밀린 링(약 4.6만 항목)을 비우며 구간을 연달아 돌면 읽기 3회가 모두 쓰기와 겹쳤다. 정상 스냅샷을 한 번도 못 얻은 읽기는 기본값 0을 받았다.
  - 정정: 설계(MS-013 §5.4 「각 계수 묶음은 seqlock 게시」)대로 묶음별 seqlock — 합계 묶음 38값 + 칸마다 1개. 바뀐 칸만 다시 쓰고, 읽기 시도마다 짝수 seq를 짧게(최대 4,096 spin) 기다린다. 포화 직후 읽기 `stale: false`.
  - 회귀 시험: `ledger_tests::readers_get_fresh_snapshots_while_the_writer_is_busy` — 쓰기 스레드가 항목을 쉬지 않고 돌리는 동안 읽기 2,000회 모두 보존식 성립, fresh > 10 × stale. 6회 반복(CPU 1개 포함) Pass.
  - K14 부수 효과(release, EV-148과 같은 조건): hub 잠금 보유 3.2 → **2.0 µs/기록**, 네트워크 항목 3.3 → **2.3 µs**.
- **회귀:** 1.96.0·1.85.0 각 **810 Pass**·5 ignored, Clippy(workspace all-features 두 Rust, dot-logger no-default·remote·remote+profiling), rustdoc `-D warnings`(core-only·all-features), fmt, 공개 표면 41/60(변형 `PlanWarning::Unused` 추가만 — diff 확인 뒤 bless). CI에 `dot-logger-network-heap` 시험 추가.
- **CI:** `f949b6c` run `46421455580` **실패** — Windows 1.96.0 shard 1에서 `readers_get_fresh_snapshots_while_the_writer_is_busy`가 fresh 1,744·stale 256으로 문턱 `fresh > 10 × stale`에 못 미침. 보존식은 2,000회 모두 성립했고, 느린 러너에서 읽기·쓰기 겹침이 잦을 뿐 결함은 아니다. 문턱을 `fresh > stale`로 낮춤(`3b1ba5e`, 시험만). S3~S5를 함께 담은 `3b1ba5e` run `46659202182` **19/19 Pass**(2026-12-01, macOS contracts 2개는 러너 부족 취소 뒤 재실행 Pass) — `tc_015_network_output` 5개와 `dot-logger-network-heap`이 3 OS × 2 Rust에서 Pass.


<a id="ev-150"></a>
### EV-150 — TASK-050 S4: 종료 판정(MS-013 §5.9) — 발행 셀·`NetworkReport`·모드별 `Closed`

- **대상:** `c0e07a9`(part 1: host 종료 단계·발행 셀·보고), `29db630`(part 2: 판정표 나머지 행), 시험 기한 수정 `3b1ba5e`. 이전 `f949b6c`.
- **구현 요약:** core Closed 뒤에도 host 루프가 비차단으로 이어진다(IO·네트워크·listener 매 턴 `is_finished` → join, 봉인은 `try_lock`, 기한 보고 1회). IO 스레드마다 발행 셀(`Pending` → `Published{at}`/`Failed`, 마지막 동작 CAS). 보고 `files_closed_at`·`files_late`·`files_complete()`·`files_settled()`·`network_loss()`·`is_lossless()`, `NetworkReport { counts, finalized, reclaimed }`. 네트워크 스레드는 정지 요청 뒤 링을 비우고 ACK를 기다리며, 기한이면 취소된다. 설계와 다른 구현 2곳(`NetworkFinalized` 이벤트 대신 스레드 종료 + host 봉인, 링 종료 표시 대신 정지 플래그)은 [API §25.2](../03_design_artifacts/interface_contract.md#252-facade-네트워크-출력보고종료-task-050-단계-2) 「S4 구현에서 정한 것」.
- **시험(결정적 훅 `hold_io_finish`·`hold_io_cell`(스레드별)·`hold_io_exit`·`hold_host`·`hold_network_exit`·`fail_finish`, 모두 `cfg(test)`):**

| 시험 | 판정표 행·확인한 것 |
|---|---|
| `logger::tests::a_cell_not_yet_written_at_the_deadline_leaves_the_verdict_open` | 셀 기록 전 정지 → `files_late = None`, `files_settled()` 거짓 |
| `…a_published_cell_settles_success_before_the_thread_is_joined` | 셀 게시 뒤 회수 지연 → 기한 보고에서 이미 파일 성공 확정 |
| `…a_publication_after_the_deadline_is_late_even_when_closed` | `finish`가 기한 뒤 → `Closed`여도 `files_late = Some(true)`·실패 |
| `…a_late_host_turn_does_not_change_the_verdict` | host 턴 지연(기한 + 400 ms 해제) → 판정 불변 |
| `…an_io_panic_before_finish_settles_failure_and_still_closes` | `finish` 전 IO panic → host 보조 CAS `Failed`, 실패 확정·`Closed` |
| `…a_file_only_report_has_no_network_side` | 파일만: `network = None`, `is_lossless() = files_complete()` |
| `…a_seal_that_cannot_take_the_lock_is_retried_after_the_deadline_report` | 기한 턴 봉인 잠금 실패 → `finalized` 거짓 → 다음 턴 재시도 → `Closed`(RV-270) |
| `…a_network_thread_not_yet_ended_keeps_the_shutdown_open_after_final_counts` | 계수 확정 뒤 스레드 회수 지연 → `finalized` 참·`reclaimed` 거짓 → `wait` `Unresponsive` → `Closed` |
| `…an_unresponsive_host_returns_at_the_deadline_plus_the_grace` | host 무응답 → 기한 + 5 s에 `Unresponsive`, 이후 `Closed` |
| `…one_late_io_thread_of_two_leaves_the_verdict_open` | IO 스레드 둘 중 하나만 늦음 → 판정 미정(`None`) |
| `…a_failed_publication_of_one_output_fails_the_files_side` | 한 출력만 마지막 발행 실패 주입 → 파일 쪽 실패 확정, 종료는 `Closed` |
| `…a_lingering_tap_client_delays_closed_but_not_the_file_verdict` | 파일 + legacy tap: listener 정지 지연 → `Incomplete`, 파일 판정은 이미 확정 |
| `tc_015_network::a_network_only_shutdown_with_every_copy_acknowledged_is_lossless` | 네트워크만: 모든 사본 ACK → `finalized`·`reclaimed`·`is_lossless()` 참, `files_closed_at = None`·`files_late = Some(false)` |
| `tc_015_network::a_silent_subscriber_is_settled_at_the_deadline` | ACK 없는 구독 → 기한에 취소·정산(`unacked`), 계수 확정 |

  - 실행 중 네트워크 실패 뒤 종료는 S2 시험 `a_failed_network_thread_degrades_only_that_output`이 같은 감독 정산 경로로 확인한다.
  - 돌연변이: 셀 `Pending`을 발행으로 보게 바꾸면 `a_cell_not_yet_written…`이 실패한다.
- **회귀:** part 1 두 Rust 각 818 Pass, part 2 각 824 Pass(모두 5 ignored). Clippy(두 Rust·feature 조합)·rustdoc·fmt, 공개 표면 41 → **42/60**(`NetworkReport`, diff 확인 뒤 bless).
- **CI:** `c0e07a9` run `46424170470`·`29db630` run `46424977665` **실패** — Ubuntu·Windows(두 Rust)에서 붙잡는 종료 시험 6개(`a_cell_not_yet_written…`·`a_published_cell…`·`a_publication_after…`·`a_late_host_turn…`·`an_unresponsive_host…`·`one_late_io_thread_of_two…`). 붙잡지 않은 종료 단계(drain·마지막 sync·`finish`)가 CI 러너에서 시험 기한 200~700 ms를 넘김 — 기한 보고에 `phase: Closing`·`sync_in_flight: 1`. 제품은 늦음·미정을 정확히 보고했고 결함이 아니다. 조치 `3b1ba5e`: 시험 기한 `HELD_DEADLINE = 3 s`(붙잡는 시험 6개, 이유·run 번호 주석, lib 시험 약 8초 늘어남). 제품 코드 변경 없음. `3b1ba5e` run `46659202182` **19/19 Pass**(2026-12-01).


<a id="ev-151"></a>
### EV-151 — TASK-050 S5: 선택 네트워크 손실 요약 파일 `loss_file`(2026-11-30 Human 결정 A안)

- **대상:** `9073a74`, 이전 `29db630`. 계약은 [API §25.2](../03_design_artifacts/interface_contract.md#252-facade-네트워크-출력보고종료-task-050-단계-2) 「S5 `loss_file` 구현」.
- **구현 요약:** `NetworkOutput::loss_file(path, max_bytes)`. 「구간」 = 원인·구독 ID별 시간 구간(Human A안 「권고대로」). host가 10 ms마다 L1(정확값)과 hub 게시값(L2·L3)을 표본으로 읽어 구간을 열고·늘리고·닫는다 — RT·분배·hub 경로 추가 비용 0. 1초 버퍼(최대 1,024 구간, 넘치면 원인별 합침 `loss_file_coarsened`) → 고정 큐 4초분(자리가 없으면 그 1초분 전체 `loss_file_dropped`) → `dot-logger-loss` 스레드가 JSON Lines(`dot-logger.loss.v1`) 기록·`max_bytes`에서 `<path>.1`로 회전. 쓰기 오류는 `Degraded(OutputLosing)`. 기록 스레드 스택·버퍼는 예산에 들어간다.
- **시험:**

| 시험 | 확인한 것 |
|---|---|
| `loss_file::tests::consecutive_growth_is_one_interval_closed_when_it_stops` | 연속 증가는 구간 하나, 멈추면 닫힘 |
| `…growth_of_a_retired_subscription_is_attributed_to_subscription_0` | 퇴역 구독 증가분 → 구독 0 |
| `…a_full_second_merges_by_cause_and_counts_coarsened` | 1,024 초과 → 원인별 합침, 건수·바이트 보존, `coarsened` +1 |
| `…a_second_that_does_not_fit_the_queue_is_dropped_whole` | 큐 부족 → 그 1초분 전체 `dropped` |
| `…the_writer_rotates_at_max_bytes_and_keeps_one_previous_file` | `max_bytes`에서 `.1` 회전, 새 파일에 머리 |
| `logger::tests::the_loss_file_sums_to_the_reported_loss` | 구독 없는 40건: 머리 `dot-logger.loss.v1`, 구간 모두 `no_subscriber`, 구간 `records` 합 = 종료 보고 L2 `no_subscriber` 40, `end ≥ start`, `coarsened`·`dropped` 0. 여러 원인이 섞인 합은 단위 시험(합침·퇴역 구독)이 맡는다 |
| `…a_loss_file_write_error_degrades_the_output` | 쓰기 오류 → `Degraded(OutputLosing)` |
| `…a_stuck_loss_file_writer_delays_only_reclaiming` | 기록 스레드 막힘 → `finalized` 참·`reclaimed` 거짓(`Incomplete`) → 풀리면 `Closed` |
| `…the_loss_file_is_planned_and_validated` | worker 구획 +스택 1개·control 구획 증가, `max_bytes` 1,023은 `InvalidBudget`, 없는 디렉터리 경로는 `start()`에서 `StartError::Io`, `plan()`은 파일을 만들지 않음 |

  - 돌연변이: 회수 조건에서 기록 스레드를 빼면 `a_stuck_loss_file_writer…`가 실패한다.
- **회귀:** 두 Rust 각 **833 Pass**·5 ignored, Clippy(두 Rust·feature 조합)·rustdoc·fmt, 공개 표면 42/60(메서드만 추가).
- **CI:** `9073a74` run `46431221064` **실패** — S4의 붙잡는 종료 시험 6개 때문(EV-150과 같은 원인, S5 시험 실패 없음). `3b1ba5e` run `46659202182` **19/19 Pass**(2026-12-01).


<a id="ev-152"></a>
### EV-152 — TASK-050 S6: 모드별 보장표(NFR-010)·L3 「네트워크 전용」 레시피·외부 소비자

- **대상:** 이 EV를 넣은 main 코드 커밋. 이전 `3b1ba5e`. 제품 코드 변경은 rustdoc 주석뿐(`logger` 모듈 문서·`remote_addr` 문서).
- **NFR-010 보장표:** README 「Outputs and what each guarantees」와 `dot_logger::logger` rustdoc 「Outputs and what each guarantees」에 MS-013 §5.8 네 행(파일만·파일 + `remote()` tap·파일 + 네트워크·네트워크만) × 내구성·종료 기한 안에 끝나는 일·손실을 아는 쪽·`Health::durability`. 네트워크 전용 규칙(`Plan::sync_every = ZERO`·`PlanWarning::Unused`·`drop_deadline` 필요·`directories()` 빈 목록·`EventError::NotConfigured`)과 종료 판정(`is_success()` 파일 쪽, `is_lossless()` 네트워크 포함, 무구독 사본은 손실). facade에는 전원 경보 API가 없어(고급 경로 `control`) §5.8 「UPS 경보 뒤 마감」 열은 facade 문서에서 「종료 기한 안에 끝나는 일」로 적었다. `Health.durability` 보고는 S2(EV-147)·S3(EV-149) 시험이 확인.
- **L3 레시피 `examples/recipes/l3_network.rs`:** L1에서 파일 출력을 `network_output`으로 바꾸고 서버 주소 출력·종료 손실 출력. `check-integration-surface.py` 한도(L1 + 6줄)에 등록 — **26줄 = L1 + 6**, 이름 8개. 실행: 구독 없이 1,000건 → `lost: Some(Volume { records: 1000, bytes: 8000 })`, 종료 `Closed`·`is_success()`. Clippy `unit_arg` 때문에 `Ok(println!(..))` 대신 match 뒤 `Ok(())`.
- **외부 소비자(`tests/api-consumer`, 워크스페이스 밖 프로젝트):** `network_only_contract`(feature `remote`) — 네트워크 전용 `plan().sync_every = ZERO`, `directories()` 빈 목록, `mark_event` → `NotConfigured`, `#[non_exhaustive]` `Durability`를 wildcard 팔로 match, 10건 뒤 `Closed`·`finalized && reclaimed`·`files_late = Some(false)`·`files_closed_at = None`·`files_settled()`·`is_success()`, `no_subscriber` 10·`network_loss()` 10·`is_lossless()` 거짓. `check-external-consumer.py` 1.96.0·1.85.0 모두 Pass(run·run `remote`·check `full`).
- **CHANGELOG:** 「Changed (breaking for facade users)」 맨 앞에 `FacadeReport::is_success()`·`Shutdown::is_success()` 의미 변경(서명 같음, 기한 뒤 발행이면 실패)과 옮겨 갈 방법(`files_late`·`files_settled()`·`is_lossless()`)을 굵게. 「in progress」 표시 삭제, 레시피·보장표 항목 추가.
- **검사:** 공개 표면 **42/60**(변화 없음), NFR-008 guard Pass(레시피 5개 실행), `test_check_integration_surface.py` 18 Pass, rustdoc `-D warnings`(기본·all-features), Clippy `-D warnings`(workspace all-targets all-features, 1.96.0·1.85.0), fmt. nightly JSON 빌드의 `redundant_explicit_links` 경고 3건은 위치 없이 이전부터 나오며 stable `-D warnings`는 통과(이번 변경과 무관).
- **로컬에서 돌리지 않은 것:** 두 Rust 전체 시험·feature 조합·Miri — 제품 코드가 주석만 바뀌어 CI(3 OS × 2 Rust·feature-matrix·Miri)로 확인한다.
- **CI:** `8afddc2` run `46878575775` 19/19 Pass(2026-12-02). 같은 내용을 담은 마감 revision `18f989f` run `46888975192`(`18f989f`) **19/19 Pass**(2026-12-03 — macOS 작업 2개는 러너 부족 취소 뒤 실패 작업만 재실행 Pass).


<a id="ev-153"></a>
### EV-153 — TASK-050 REV-086 조치(RV-293~303)

- **대상:** 이 EV를 넣은 main 코드 커밋. 이전 `8afddc2`(S6). 리뷰 [REV-086](reviews/REV-086_TASK050_STAGE2_REVIEW.md) Conditional(P1 2·P2 8·P3 1) → 11건 모두 수용·조치. 구현 요약은 [API §25.2](../03_design_artifacts/interface_contract.md#252-facade-네트워크-출력보고종료-task-050-단계-2) 「REV-086 조치」 표, 지적별 처리·근거는 REV-086 처리담당 표.
- **새 시험 11개:** `ledger_tests` 4(해제 중 핸들 봉인·poison 구독 봉인·퇴역 칸 재사용·일관 읽기), freshness 시험 재작성, `loss_file::tests` 3(원점 기준선·새 원인 남김 자리·할당 0), `logger::tests` 4(보조 CAS 실패 + 보류 셀·정리 panic·리스너 잠금 중 기한 보고·종료 중 네트워크 실패).
- **돌연변이(수정을 되돌린 빌드, 대상 시험만):** RV-293·294·295·296·297·298·299·301(두 곳) 모두 실패로 검출. RV-298은 처음 시험이 경계에 닿지 않아 살아남았고, 한 원인으로 1,024건을 채우도록 시험을 고친 뒤 검출. RV-302: S2 구조(단일 seqlock·대기 없음) 3/3회 검출, 단언 실패 주입은 즉시 실패 보고. 단일 seqlock + 짧은 대기 조합은 이 시험에서 통과(대기만으로 fresh 유지 — 기록).
- **할당 0(RV-300):** 시험 빌드 전용 스레드별 계수 할당자(`crate::test_alloc`, `unsafe`는 이 시험 전용 모듈에만): 표본 300회(초 경계·마지막 표본 포함) 0회, 회전을 포함한 기록 200줄 0회, hub 일관 읽기 2,000회 0회.
- **회귀:** 1.96.0·1.85.0 워크스페이스 all-features 각 **844 Pass**·5 ignored(이전 833). Clippy `-D warnings`(워크스페이스 all-features 두 Rust, dot-logger no-default·remote·profiling·remote+profiling, 1.85 no-default), rustdoc `-D warnings`(기본·all-features·remote), fmt, 공개 표면 42/60 변화 없음, NFR-008 guard, 외부 소비자 1.96.0, Miri `pool::` 부분(새 할당자 동작 확인).
- **1차 재확인 조치(같은 날, RV-294 잔여·RV-300 잔여·RV-304~306):** host 경로 registry도 `try_lock`, registry `(id, Weak)` 조회(남의 핸들 미승격 — 시험 빌드 불변식), 목록에서 사라진 구독 구간 즉시 닫기, 쓰기 실패 줄 수 집계. 새 시험 4(registry 보유 중 기한 보고 2경로, 조회·해제 경합 300 ms, ID 교체 표본 300회 할당 0, 부분 쓰기). 돌연변이 5종 모두 검출(RV-304 3/3). 두 Rust 각 **848 Pass**·5 ignored.
- **2차 재확인 조치(RV-307·308):** 퇴역 구간 닫기를 표본 처리 맨 앞으로, 회전 머리 실패는 잃은 구간에 넣지 않음. 새 시험 2(12 ID × 6원인 전부 교체 20표본 할당 0, 회전 머리 5 B 실패 `lost` 0), 돌연변이 2종 검출. 두 Rust 각 **850 Pass**·5 ignored.
- **CI:** `9f2c646` run `46882796448`(1차 조치) **Windows contracts 6개 실패** — `sampling_and_writing_allocate_nothing_after_start`의 회전 경로 할당 147회. Windows 표준 라이브러리가 rename·open 때 경로를 UTF-16으로 힙에 바꾼다(호출 안에서 해제, 기록기 버퍼 아님). 시험을 「줄 기록은 모든 OS 0, 회전 경로는 Windows 제외 0」으로 나누고 문서에 예외를 적었다(다음 커밋). `765c8c6`·`8eb05f9`·`debab23` run도 같은 시험을 담아 Windows에서 같은 실패가 예상된다. 수정 커밋 `18f989f` run `46888975192`(`18f989f`) **19/19 Pass**(2026-12-03 — macOS 작업 2개는 러너 부족 취소 뒤 실패 작업만 재실행 Pass) — Windows contracts 6개 포함 전부 Pass, 시험 분리로 실패 해소 확인.


<a id="ev-154"></a>
### EV-154 — TASK-051 S1: `LoggerConfig`·병합·`explain()`(API §25.3)

- **대상:** S1 커밋(로컬, S1 리뷰 REV-088 뒤 push). 이전 `0cbe0ff`(S0 문서).
- **구현:** `logger/config.rs` 새 모듈 — `LoggerConfig`(필드 비공개, `Default`, `Clone` 없음, 비밀을 가린 `Debug`), `PlanSources`(`entries()`·`get()`), `ValueSource`(`Code`·`Config { call }`·`Preset`·`Default`·`Derived`). `LoggerBuilder::config`·`explain`, `StartError::Undeclared`. `Budget`에 비공개 「준 필드」 표시와 `merge`(결정 2: 코드 `budget()`도 필드별). 빌더는 채널·writer **등록**과 정책·quota **대입**(호출 순서 목록)을 나눠 보관하고, `resolve` 앞의 `merge` 단계에서 `Duplicate`(`#` 이름 포함) → `Undeclared` → `InvalidOutputs`(한 옵션의 숫자 + 이름, 설정 안 숫자 index, 교체 뒤 최종 숫자 선택, 선택 참조)를 판정한 뒤 기존 `Missing` → `Conflict` → 예산 검증(RV-318). 출력 교체 표시는 출력 없는 `config()` 뒤에도 남는다. 이름 없는 파일 출력의 출처 키는 `output.file#<N>`(파일 순번).
- **시험(`tests/tc_015_config.rs` 25개, feature 없음):** 출력 교체·유지·추가, 세 호출(유지/교체), 교체 뒤 같은 이름 `Duplicate`, 교체 뒤 숫자 선택 거절(빈 `config()` 뒤에도), 이름 선택이 앞 숫자 선택을 덮음, 설정 안 숫자 index, 한 옵션 혼합(코드·설정), 교체로 사라진 이름 참조, 설정 정책이 코드 출력 이름을 가리킴, `#` 이름 선언(`Duplicate`)·참조(`InvalidOutputs`), 설정 정책·quota가 뒤 등록에도 유지, 뒤 quota 교체(`call = 1`), 코드 이중 등록 `Duplicate`, 미등록 토픽·writer `Undeclared`, budget 필드별 병합·출처, 기본값 명시·`worker_cpus(&[])`도 설정됨, 출처 키 전체·순서(`.` 든 토픽), 한 토픽 필드별 출처, preset 출처, `file#N` 키, 병합 오류가 `Missing`보다 먼저(`plan`·`explain`·`start` 같음, 코드만 쓴 중복 + budget 없음 → `Duplicate`), 같은 내용 같은 `Plan`(코드만 vs 설정), 설정으로 시작·종료, `Debug`.
- **돌연변이(수정을 되돌린 빌드, `tc_015_config`만):** 교체 표시 무시, budget 통째 교체, `minimum` 무조건 대입(생략이 앞 값을 지움), 미등록 검사 삭제, 설정 안 숫자 index 허용 — **5종 모두 검출**.
- **회귀:** 1.96.0 워크스페이스 all-features **875 Pass**·5 ignored(이전 850 + 25). Clippy `-D warnings`(워크스페이스 all-targets all-features 1.96.0·1.85.0, dot-logger no-default·remote·tracing-adapter·remote+profiling, 1.85 no-default), rustdoc `-D warnings`(기본·all-features), fmt. 공개 표면 42 → **45/60**(`LoggerConfig`·`PlanSources`·`ValueSource`, 변형 `Undeclared`, 메서드 `config`·`explain` — diff 확인 뒤 bless, `ConfigFileError`·`ConfigFileErrorKind`는 S2), NFR-008 guard Pass, 외부 소비자 1.96.0·1.85.0 Pass.
- **CHANGELOG:** Added(설정 타입), Changed(breaking, 굵게): `budget()` 필드별 병합, 시작 오류의 이름 문제 우선.
- **CI 흔들림 수정(같은 S1 묶음):** S0 문서 push의 run `47122013354`에서 `contracts (windows-2025, 1.85.0, 0)` 실패 — 기존 `tc_013_facade::f9_health_is_running_and_tracks_periodic_sync_per_output`가 1.5 s 쉰 뒤 **한 번 읽은** `since_sync < 500 ms`를 단언했는데 Windows 러너에서 넘었다(최근 실패 run 40개 안에 이 시험 실패는 없음, 처음 관측). 보호하려는 것은 「쉰 로거도 sync를 계속한다」이므로, 3 s 안에 `since_sync < 500 ms`인 표본이 나오길 기다리는 단언으로 바꿨다(sync가 멈추면 1.5 s 넘게 늙어 시간 초과로 실패). 시험만 변경.
- **회귀(1.85.0):** 워크스페이스 all-features **875 Pass**·5 ignored.
- **REV-088 1차 조치(RV-321~324):** 첫 budget은 준 그대로 보관(`Budget::default()` 단독은 지금처럼 `InvalidBudget`), 설정 대입은 사용자 등록만(tracing 채널·내부 writer는 `Undeclared`), f9는 `Running` + 새 sync 표본을 함께 기다림·실패는 따로 단언, `remote` 시험 3개(혼합 출력 순번·네트워크 전용 `Derived`·`Debug` 비밀 비노출). 새 시험 5개(`tc_015_config` 30개), RV-321·322 수정을 되돌린 빌드에서 각 시험 실패 확인. 두 Rust 각 **880 Pass**·5 ignored, Clippy(두 Rust, no-default·remote·tracing-adapter), 표면 45/60 변화 없음.
- **CI:** S1 리뷰 뒤 push에서 기록.

<a id="ev-155"></a>
### EV-155 — TASK-051 S2: TOML 옵션 파일(feature `config-file`, API §25.3)

- **대상:** S2 로컬 커밋(2026-12-03 #001 마감, push 전 — REV-089 리뷰 뒤 push). 이전 `c5782af`(S1 push).
- **구현:** `logger/config_file.rs` — `LoggerConfig::from_toml_path`(1 MiB + 1바이트 읽기, UTF-8 아님은 `Syntax`·위치, base = 파일 디렉터리)·`from_toml_str(text, base_dir)`, `ConfigFileError`(`kind`·`line`·`column`, 문자 단위 열, 원문·값·경로 미노출, `source()` 없음)·`ConfigFileErrorKind` 13종. `toml` 1.2.3을 `std`·`parse`만으로 쓰고 위치가 붙은 `DeTable`을 스키마 순서로 직접 검사(serde 제외 — §25.3 의존성 표). 순서: 읽기 → 파싱 → 버전 → 스키마 전체(키는 span 순, 출력 표·토큰 항목은 금지 키가 모르는 키보다 먼저, `remote` 없으면 `Unsupported`) → 비밀 읽기(TLS 64 KiB + 1, 토큰 파일 259바이트·258 초과 거절·끝 개행 하나, 환경 변수, 중복 토큰). feature `config-file = ["dep:toml"]`, CI 행렬에 `config-file`·`remote` + `config-file` 추가(21 → 23), 외부 소비자 트리에 `toml` 금지.
- **시험(`tests/tc_015_config_file.rs`, all-features 23개 / `config-file`만 20개):** 최소 파일 = 코드 구성 같은 `Plan`, 파일 기준 상대 경로로 시작·종료, 없는 파일 `Io(NotFound)`, 1 MiB 정확히 받음·+1 `TooLarge`(문자열·파일), 구문·중복 키 `Syntax`·위치, UTF-8 아님 위치, 버전(없음 `MissingKey`, 2·문자열 `Version`, 모르는 키보다 먼저), 위치별 모르는 키, `Type`/`InvalidValue` 구분(float·문자열 문법·단위·음수·맨 정수 시간), 크기·시간 범위(u64 문자열, 넘침), 짝·배타 키, 개수 상한(출력 65·CPU 1,025), `#` 이름, 상대 경로 base 없음, 참조·중복은 병합 몫, 사용자 이름 `secret`·`token` 유효, 금지 키 우선·위치, 문자 열·CRLF, 오류에 센티널 없음, `remote` 없으면 비밀 읽기 전 `Unsupported`. `remote`: 네트워크 출력 plan, 키 규칙(bind·TLS 쌍·limits 9개·토큰 env/path·권한·`value` 금지·17개), 비밀(256 + CRLF/LF 받음, +1·빈 값·짧음·UTF-8 아님·공백 거절, 없는 파일 `SecretUnavailable`·줄, 중복, 미설정 변수, 뒤 스키마 오류 우선, TLS 64 KiB + 1), 환경 변수 토큰.
- **구문 위치 기대값 1건 수정:** 닫히지 않은 배열은 파서가 `[` 바로 뒤(2행 11열)를 보고한다.
- **돌연변이(`tc_015_config_file`만):** 출력 표 금지 키 검사 끔, 비밀 파일을 한 바이트 덜 읽음, float 크기를 `InvalidValue`로, 열을 바이트로 셈, 문자열 1 MiB 상한 끔, 토큰 끝 CRLF 유지 — **6종 모두 검출**.
- **검사:** feature `config-file` 589 Pass, `remote,config-file` 674 Pass(dot-logger만). Clippy `-D warnings`(워크스페이스 all-features 1.96.0·1.85.0, `config-file`·`remote,config-file` 두 Rust), rustdoc `-D warnings`(all-features·`config-file`), fmt. 공개 표면 45 → **47/60**(diff 확인 뒤 bless), 외부 소비자 1.96.0·1.85.0 Pass, `cargo audit` 새 경고 0. lock 새 crate 6개(`toml`·`toml_parser`·`toml_datetime`·`serde_spanned`·`toml_writer`·`winnow`).
- **회귀:** 1.96.0·1.85.0 워크스페이스 all-features 각 **903 Pass**·5 ignored(이전 880 + 23).
- **CI:** main run `47316333532`(`ab617f6`) 19/19(2026-12-04), 브랜치 `47296839484` 19/19 선행.

<a id="ev-156"></a>
### EV-156 — TASK-051 S2: REV-089 조치(RV-325~328)

- **대상:** `8d9f9f8` 위 로컬 커밋(2026-12-04 #001, push 전 — REV-089 재확인 뒤 push). 계약 [API §25.3](../03_design_artifacts/interface_contract.md#253-설정-타입옵션-파일-task-051-단계-3) 오류 순서 행 보강.
- **RV-325(P2) 문서 순서 첫 오류:** `config_file.rs` 스키마 단계를 「표마다 모든 키 검사 → 위치가 가장 작은 오류」로 바꿈(`both`·`all!`·`First`, `Fields`가 첫 모르는 키 위치만 기억해 `done()`에서 비교). 최상위는 `[[output]]` 원소·채널·writer 항목별로 비교. 예외 유지: `Version` 먼저, 출력·토큰 표의 금지 키는 그 표에서 먼저. `MissingKey` 위치는 표 시작, `kind`가 틀리거나 `Unsupported`면 같은 표에서 `name`만 함께 비교.
- **RV-326 비밀 오류 위치:** 참조가 키 위치를 가짐(`env`·`path`·`tls_cert_path`·`tls_key_path`), TLS 빈 인증서·빈 키를 각 키로.
- **시험(`tc_015_config_file.rs`, all-features 23 → 27 / `config-file`만 20 → 21):** 새 4개 — `the_first_schema_error_in_the_document_is_reported`, `network::secret_errors_point_at_the_reference_key`, `network::secrets_and_their_references_are_never_shown`, `network::a_schema_error_opens_no_secret_file`(Unix, FIFO로 열기 관측·대조군). 고친 2개 — 없는 토큰 파일 열(13), 환경 변수 토큰을 자식 프로세스의 합성 변수로(RV-327). 보강 1개 — `counts_are_capped_in_files`에 채널·writer 4,096/4,097, 출력 이름 64/65(RV-328). **Red 확인:** 고치기 전 RV-325·326 시험 3개 실패(`UnknownKey` 3행 대 `Type` 2행, 값 열 19·20 대 키 열 13).
- **돌연변이(7종 모두 검출):** 채널·writer 상한 +1, 출력 이름 상한 +1, 스키마 단계에서 토큰 파일 열기, `LoggerConfig` `Debug`에 TLS 바이트, 같은 곳에 토큰 값, 모르는 키 즉시 반환, 참조 위치를 값으로.
- **검사:** Clippy `-D warnings` 워크스페이스 `--all-targets`(all-features·`config-file`·`remote,config-file`, 1.96.0·1.85.0 — 6조합 경고 0), rustdoc `-D warnings` all-features, fmt, 통합 표면 47/60·NFR-008 Pass. `tc_015_config_accept`(S3, 미커밋)는 이 회귀에서 빼 둠.
- **회귀:** 1.96.0·1.85.0 워크스페이스 all-features 각 **907 Pass**·5 ignored(이전 903 + 4).
- **1차 재확인 후속(`44a4e06`):** 배타 키(`ring`·`continuous`, 토큰 `env`·`path`)도 각 값을 먼저 검사, 틀린 `kind`·`Unsupported` 옆의 `name`은 누락이면 표 시작 `MissingKey`. FIFO 시험은 쓰는 쪽 없이 열기가 막히는 방식(모든 대기 10 s 상한, 대조군은 비차단 쓰기 열기로 열림 확인, 50회 반복 0 실패). 새 시험은 `2a76b0c` 구현에서 실패 확인. 대상 시험 all-features 28·`config-file`만 21. 돌연변이 7종 재검출 — 처음 돌릴 때 스크립트가 원본 복원으로 수정 시각을 되돌려 `-p dot-logger --all-features` 산출물에 돌연변이 빌드가 남았던 것을 고침(워크스페이스 회귀는 따로 빌드되어 영향 없음). 회귀 두 Rust 각 **908 Pass**·5 ignored.
- **CI:** main run `47316333532`(`ab617f6`) 19/19(2026-12-04), 브랜치 `47296839484` 19/19 선행.

<a id="ev-157"></a>
### EV-157 — TASK-051 S3: 같은 앱 + 옵션 파일 3개 수락(FR-020)

- **대상:** 로컬 커밋 `4d3dd63`(2026-12-04 #001, S2 `d721560` 위). 시험 `crates/dot-logger/tests/tc_015_config_accept.rs`(새), 옵션 파일 `tests/fixtures/config/{file_only,network_only,mixed}.toml`(새). 제품 코드 변경 없음.
- **방식:** `app(path)` 하나가 채널 타입(`pose`·`status`)과 writer `w`만 선언하고 `LoggerConfig::from_toml_path`로 나머지를 받는다. 파일만 바꿔 시작 → 채널마다 32건 → `shutdown(5 s)`. 출력 디렉터리 `logs`는 배포가 만든다(파일 출력은 기존 디렉터리가 필요 — 코드와 같음, 첫 실행에서 `Io(NotFound)`로 확인).
- **판정(remote + config-file):** 파일만 — 디렉터리 1·리스너 없음·records/assigned/complete 64/64/64·파일 생김. 네트워크만 — 디렉터리 0·리스너 있음·64/0/0·디스크 기록 0. 혼합(`pose` → disk + net, `status` → net) — 디렉터리 1·리스너·64/32/32·파일 생김. 세 파일 모두 같은 구성을 코드로 쓴 `LoggerConfig`와 `Plan` 같음.
- **remote 없이(config-file만):** 같은 `app()`에서 파일만은 시작·종료 성공, 네트워크만·혼합은 `ConfigFileErrorKind::Unsupported`, 디스크 기록 0.
- **feature 조합 4종:** 없음·`remote`(시험 파일 컴파일 제외, 0개 Pass), `config-file`(2 Pass), `remote,config-file`(4 Pass), all-features 4 Pass. 1.96.0·1.85.0 모두.
- **검출력:** 혼합 파일의 `status`를 `["disk", "net"]`로 바꾸면 혼합 회계(64/64/64)와 `Plan` 비교 2개가 실패.
- **검사:** Clippy `-D warnings`(`config-file`·`remote,config-file`, 두 Rust), fmt. 임시 디렉터리 잔여 0.
- **회귀:** 1.96.0·1.85.0 워크스페이스 all-features 각 **912 Pass**·5 ignored(S2 908 + 4).
- **REV-090 조치(`d96052d`):** RV-329 토픽별 판정 — `status`를 다른 타입·페이로드로, 닫힌 세그먼트 토픽별 수(파일만 32/32, 혼합 32/0)와 네트워크 보고서 observed(네트워크만·혼합 64, 파일만 없음). 혼합 파일 변형 3개(토픽 맞바꿈, `pose` → disk만, `status` → disk + net) 모두 검출. RV-330 용량 재시도 10 s 기한·실패 위치 메시지. RV-331 fixture에 `logs` 사전 생성 안내. 두 Rust 대상 시험 Pass, Clippy 0.
- **리뷰:** [REV-090](reviews/REV-090_REQUEST.md) Conditional(P2 1·P3 2) → 조치 → 재확인 요청. **CI:** main run `47316333532`(`ab617f6`) 19/19(2026-12-04), 브랜치 CI 19/19 선행.

<a id="ev-158"></a>
### EV-158 — TASK-051 S4: 예시·README·rustdoc·CHANGELOG 마감

- **대상:** 로컬 커밋 `c2a6b55`(2026-12-04 #001, S3 `272083e` 위). 제품 동작 변경 없음(rustdoc·doctest만).
- **예시:** `examples/config_file.rs`(feature `config-file`, `crates/dot-logger/Cargo.toml` 등록) + `examples/config/logger.toml`(파일 출력·채널 정책·writer quota·예산, 주석으로 네트워크 출력과 비밀 참조, `logs` 사전 생성 안내). 인자 없으면 임시 디렉터리에 복사하고 `logs`를 만들어 실행·정리. 확인: 1.96.0·1.85.0 정상 종료(임시 잔여 0), 잘못된 파일 `InvalidValue at line 3, column 10`(경로는 앱이 붙임), 네트워크 출력 주석 해제 시 `config-file`만 `Unsupported at line 28, column 8`·`remote` 함께면 정상 종료. `check-feature-matrix.py`가 예시를 실행(3 OS CI).
- **문서:** README 「Option files」 절(병합·값 문법·비밀·오류·예시 실행), feature 표 `config-file`, 예시 표. rustdoc 모듈 설명에 문서 순서 첫 오류 규칙, `LoggerConfig::from_toml_str` doctest(정상 문서 + `UnknownKey` 2행 1열). CHANGELOG Unreleased에 오류 순서·예시.
- **검사:** Clippy `-D warnings` 워크스페이스 `--all-targets`(all-features·`config-file`, 1.96.0·1.85.0) 경고 0, rustdoc `-D warnings`(all-features·`config-file`) 0, fmt, 통합 표면 47/60·NFR-008 Pass(README recipe 블록 1 그대로).
- **회귀:** 1.96.0·1.85.0 워크스페이스 all-features 각 **913 Pass**·5 ignored(912 + doctest 1).
- **REV-091 조치(`9a4e76c`, Conditional P2 1·P3 3):** 예시가 새 디렉터리만 만들고 그것만 지움(종료 미완료면 기다리고 그래도면 남김), 오류 단계·위치·예외 문서화, 파일 + 네트워크 절차(토큰 없음 `SecretUnavailable`·있음 정상 확인), 출력 교체와 숫자 선택 안내. 격리·쓰기 불가 `TMPDIR` 실행 확인. 제품 코드 변경 없음.
- **리뷰:** [REV-091](reviews/REV-091_TASK051_STAGE3_S4_REVIEW.md) 조치 → 재확인 요청. **CI:** main run `47316333532`(`ab617f6`) 19/19(2026-12-04), 브랜치 CI 19/19 선행.

<a id="ev-159"></a>
### EV-159 — TASK-052 S1: 전송 스위치 API·명령 셀(MS-013 §5.6)

- **대상:** 로컬 작업 트리(2026-12-07, `f4d974e` 위). 새 `crates/dot-logger/src/logger/switch.rs`·`switch_tests.rs`, `logger/{host,mod,health,budget,output,config_file,tests}.rs`, `routing/{mod,observer}.rs`, `tests/tc_015_config_file.rs`, 표면 스냅샷, CHANGELOG, [API §25.4](../03_design_artifacts/interface_contract.md#254-전송-스위치-task-052-단계-4) 초안.
- **구현:** 단계 0 spike ③(EV-140) 모델을 제품 코드로 옮겼다. 명령마다 상태 셀(`u64` = 태그 8비트 + epoch 56비트), 큐 4 + 처리 중 1 + 종결 이력 8(이력 먼저, RV-272), 호출자 대기(깨우기 + 10 ms 재확인, `Committed` 유예 100 ms). host는 분배 턴 뒤·종료 처리 앞에서 큐를 비우고(①~⑤), ⑤는 커밋 CAS → observe 상태 → receipt → 게시 상태 → **epoch 마지막** → ⑦. `host_exited`는 `host_main`의 `catch_unwind` 결과 처리 직후(정상·실패·panic 모두). receipt `boundary`는 dispatcher의 생산자별 `taken + 1`. host 쪽 할당 0(용량 고정 큐·이력, receipt 버퍼는 호출자가 생산자 수만큼 확보, `warm_mutex`·condvar 예열). control 예산에 `switch::control_bytes(P)`(네트워크 출력이 있을 때만). 옵션 파일 네트워크 출력에 `enabled`(bool, 기본 참).
- **시험(새 22개):** `switch_tests.rs` 15개 — 결과표 경로별 결과 하나(⑤·②·③ K = 4 모델·①·④·호출자 기한), 커밋 직후 host 정지 → `Committed`(≥ 150 ms, 상한 안) → 재개 뒤 효과 1회, 같은 상태·변경 각각 호출자 취소 경합 3,000회(양쪽 결과 모두 나옴, 반환값 = 셀 최종 상태, 효과는 `Applied`일 때만), 결정적 틈(판정 전·자기 CAS 직전 정지 중 취소 → `Cancelled`·효과 0), 커밋 전 host 종료 → 200 ms 안 `WorkerFailed`, epoch 게시 전·후 종료 → `HostFailed{id, 1}`/`Applied`, `Committed` 반환 뒤 종료 → `switch_status` 판별(두 번 같음), IO panic(닫힘 플래그만) 중 `Committed` → host가 `Applied`·이어 `Closing`, 미종결 5개 → 6번째 5 ms 안 `Busy`, 이력 9번째 → `Unknown` + epoch 판별, 이관 중 조회 공백 없음, ID 1부터·`Busy`는 명령을 만들지 않음, 예약 산식. 실제 host로 facade 5개 — 꺼진 동안 `switched_off` 5 → 켬 `boundary[p] = 6`·뒤 기록 `accepted_seq ≥ 6`·복사 3 → 같은 상태 `changed: false` → 끔 epoch 2·`at_ns` 증가, 이름 규칙(파일 출력·모르는 이름·빈 이름·legacy tap·파일만 → `NotFound`/`None`), `Committed` 뒤 재개 → `switch_status` `Applied`, host panic(epoch 게시 전) → `HostFailed` 1 s 안·`worker_failed`·뒤 명령 `WorkerFailed` 200 ms 안, IO 스레드 panic 중 `Committed` → `Applied`·뒤 명령 `Closing`. 옵션 파일 `enabled` 기본·참·거짓·`Type` 1개, doctest 1개.
- **검출력(돌연변이 7종, 각각 적용 → 시험 → 되돌림):** ① 커밋을 CAS 대신 store ② 같은 상태 응답을 store ③ `host_exited` 정산에서 epoch 판별 제거 ④ 이력 넣기 전에 자리 비우기 ⑤ 경계 `taken`(+1 없음) ⑥ `host_main`에서 `host_exited` 안 세움 ⑦ epoch를 observe 변경보다 먼저 게시 — 모두 시험 1개 이상 실패(①② 결정적 틈 시험, ③ 종료 판별 2개, ④ 이관 공백, ⑤ facade 경계, ⑥ facade host 종료(5 s 대기), ⑦ 게시 전 종료).
- **검사:** fmt, Clippy `-D warnings` 워크스페이스 `--all-targets`(all-features·`remote`·기본, 1.96.0·1.85.0) 0(1.85.0에서 연산자 우선순위 경고 1건 수정), rustdoc `-D warnings`(all-features) 0, 통합 표면 **52/60**·NFR-008 Pass(스냅샷 `--bless`, 새 항목 5개·메서드 3개).
- **회귀:** 1.96.0·1.85.0 워크스페이스 all-features 각 **935 Pass**·5 ignored(913 + 22).
- **feature 행렬:** `check-feature-matrix.py`(1.96.0) **23/23 조합 + 독립 core 소비자 Pass**, 프로토콜 대조 10 메시지·89 필드 일치(22:24~22:37 KST).
- **CI 여유(리뷰 전 조정):** 경합 시험의 기한 분포를 0~3 ms로 넓혀 느린 러너에서도 두 결과가 모두 나오게 했고, facade `Committed` 반환 상한 단언은 기한 + 유예 + 200 ms(350 ms)로 뒀다. 스위치 시험 3회 반복 Pass.
- **남은 것:** ③ 제어 영역 자리 수는 S2(링 제어 영역 K = 4). 시간 단언(유예 하한 150 ms·상한)과 경합 시험의 Windows·macOS 여유는 브랜치 CI로 확인한다.
- **REV-092 조치(2026-12-07, Conditional P1 2·P2 6·P3 3 → RV-336~346 모두 수용):** 호출자 경로 잠금 대기 제거(`lock_until`·즉시 반환·큐 정리는 host와 다음 제출), host 한 턴 = 진입 때 큐 길이만, 닫힘·시각은 명령마다, 공개 `(epoch, enabled)` 한 원자 값, 살아 있는 셀 13개 상한을 할당 전에 확보, Apple condvar 48 B 예약, 표면 스냅샷 재생성(원인: fmt 전 `--bless`), 결정적 취소 시험·시험 대기 상한, hub 게시 활성 구독 수, 문서 정정. 새 시험 7개(스위치 6 + client 실제 구독 1).
  - **돌연변이 12종**(기존 7 + 조치 5: 잠금 대기·턴 무제한·닫힘 한 번 읽기·게시 쌍 분리·입장 없는 할당) — 모두 시험 실패로 검출. 처음에는 8·9가 시험을 멈춰 세워 제한 시간으로만 잡혀서, 결과를 기한 안에 받는 보조 함수와 유한 보충으로 바꿔 실패로 잡히게 했다.
  - **회귀:** 1.96.0·1.85.0 워크스페이스 all-features 각 **942 Pass**·5 ignored. Clippy `-D warnings`(all-features·`remote`·기본 × 두 Rust)·rustdoc 0, 표면 52/60 `--bless` 없이 Pass.
  - **feature 행렬:** 23/23 조합 + 독립 core 소비자 Pass(23:16~23:28 KST).
  - ~~미확인: macOS condvar 48 B 실측~~ → 1차 재확인 조치에서 condvar 자체를 없앴다(아래).
- **REV-092 1차 재확인 조치(2026-12-07, Conditional — 잔여 RV-336·339·340·346 + 신규 RV-347):**
  - RV-336: 호출자 대기를 `park_timeout`(10 ms 재확인)으로 바꾸고 host가 셀 종결·`host_exited` 때 그 셀의 대기 스레드를 `unpark` — 공유 잠금 재획득 경로 없음(condvar·깨우기 잠금 삭제). 제출은 처리 중 자리를 읽지 않는다(큐 ≤ 4면 미종결 ≤ 5). 시험: 호출자가 대기에 들어간 **뒤** 큐·처리 중·이력 잠금을 모두 쥐어도 기한 + 유예 안 `Timeout`.
  - RV-339: ⑤의 receipt `at_ns`를 커밋 뒤 실제 적용 직전에 다시 읽음. 시험: 모델(판정 100 → 적용 101), 실제 host `AfterCommit` 정지 뒤 `at_ns ≥ 풀어 준 시각`.
  - RV-340: 큐 용량과 셀 몫을 할당 전에 판정, 셀은 큐 잠금 아래에서 생성. 시험: 큐 4 + 처리 중 1에서 몫이 남아도 `Busy`·할당 0(`test_alloc`), host 쪽 변경 처리 할당 0.
  - RV-346: §25.4 `SwitchStatus` 판별식(`output_state(name)`의 `Some`), 명령 경로·host 처리(상한은 시작 길이 = 개수)·취소된 셀(host·다음 제출이 치움)·메모리 행.
  - RV-347: `CONDVAR_BYTES` 삭제(condvar 없음). **검증 빈틈 기록:** 앞선 Clippy를 `--workspace`로만 돌려 다른 멤버가 켠 `dot-logger/remote` 때문에 기본 feature 빌드가 검사되지 않았다. 이번에는 `-p dot-logger`(기능 없음·`remote`)도 1.85.0·1.96.0에서 0.
  - **돌연변이 15종**(기존 12 + 대기 중 공유 잠금·판정 시각을 적용 시각으로·입장 판정 전 할당) 모두 시험 실패로 검출.
  - **회귀:** 1.96.0·1.85.0 각 **944 Pass**·5 ignored. 통합 가드 52/60 Pass.
  - **feature 행렬:** 23/23 조합 + 독립 core 소비자 Pass(23:41~23:55 KST).
- **REV-092 2차 재확인 조치(2026-12-08, Conditional — 잔여 RV-336 + 신규 RV-348):**
  - RV-336: 셀 13개를 시작 때 만들어 두고 제출은 빈 셀(`Arc::strong_count == 1`)을 재사용 — 큐 잠금 아래 할당이 없어 할당 지연이 호출자·host로 번지지 않는다. receipt는 원자 필드라 읽기도 잠금 없음. 시험: 성공 제출 할당 0(`a_submit_takes_a_prebuilt_cell_without_allocating`), 기존 `Busy`·host 할당 0, 13개 상한.
  - RV-348: 대기를 `park_timeout`에서 1 ms 재확인(`sleep`)으로 — 호출 스레드의 park 토큰을 쓰지 않는다. 시험: 앱이 미리 `unpark`한 뒤 스위치 호출(`Timeout`) → 앱의 `park_timeout(2 s)`가 즉시 반환(`a_switch_call_keeps_the_callers_park_token`). 돌연변이(대기를 다시 `park_timeout`으로) 검출.
  - **회귀:** 1.96.0·1.85.0 각 **946 Pass**·5 ignored. Clippy `-D warnings`(워크스페이스 all-features, `-p dot-logger` 기능 없음·`remote`, 두 Rust)·rustdoc 0, 통합 가드 52/60 Pass.
  - **feature 행렬:** 23/23 조합 + 독립 core 소비자 Pass(00:03~00:16 KST).
  - **재확인:** 3차 재확인은 Human 지시(2026-12-08 「재리뷰는 다음 세션에서」)로 다음 세션에 요청한다. 이 조치는 재확인 전에 push했다.
- **main CI 실패 조치(2026-12-08, run `47851855730`·`fe095d8` 실패 4개 — macOS contracts 2·audit 1·macOS exchange-read 러너 부족 취소 1):**
  - macOS 두 Rust `the_host_side_settles_a_change_without_allocating` 할당 1건: 시험 전용 `Hooks`의 `armed` 잠금이 예열되지 않아 host `step`의 첫 `hook`이 Apple 첫 잠금 할당. `Hooks` 수동 `Default`(두 잠금 `warm_mutex`). 측정 구간에서 시험 전용 잠금을 잡는 곳은 이 한 곳(`test_alloc` 사용처 3개 파일 대조). 제품 빌드 영향 없음.
  - audit `serde_json` 1.0.154 `RUSTSEC-2026-0649`·`0650` → `Cargo.lock`만 1.0.157(Rust 1.85 호환 최신). 로컬 `cargo audit` 취약점 0·허용 경고 `paste`만.
  - **검사:** fmt, Clippy `-D warnings`(워크스페이스 all-features, `-p dot-logger` 기능 없음·`remote`, 1.96.0·1.85.0) 0, rustdoc 0. **회귀:** 두 Rust 각 **946 Pass**·5 ignored. **feature 행렬:** 23/23 + 독립 core 소비자 Pass(18:10~18:22 KST).
  - **미확인:** macOS 실기 — 이 PC에서는 Apple 잠금 할당이 0 B(`MUTEX_BYTES`)라 재현되지 않는다. 브랜치 수동 CI로 확인한다.
- **REV-092 3차 재확인 조치(2026-12-08, Conditional — 신규 RV-349 P1·RV-350 P2, Human 「호출자 버퍼 방식」):** `4d7d205`.
  - RV-349: 경계를 호출자 버퍼(`boundary: &mut [u64]`, 비었거나 `OutputState::producers` 길이, 그 밖은 `BoundaryLength`)로 — `SwitchReceipt`는 `boundary` 없이 `Copy`. 성공 반환·조회까지 할당 0(스레드 첫 호출에서 예열 없이 측정).
  - RV-350: 기한 + 100 ms 뒤 반환을 `OutputState::late_returns`·`max_late`로 센다. 지연 누적 없음을 시험 2개로(멈춘 호출자 4개 뒤 다음 호출, 400회 연속).
  - **Linux 실측(400회 연속):** 호출 p50 1.065 ms·p99 1.074 ms·최대 1.093 ms, 처음·마지막 100회 p50 같음, 늦은 반환 0.
  - **돌연변이 4종**(영수증 Vec 복사·길이 검사 제거·호출마다 0.1 ms 누적·계수 끔) 모두 검출.
  - **검사:** fmt, Clippy 6조합 0, rustdoc 0, 두 Rust 각 **952 Pass**·5 ignored, feature 행렬 23/23(19:51~20:03 KST), 통합 가드 52/60.
  - **미확인:** macOS·Windows 호출 시간 분포(CI는 단언만, 숫자 출력 없음).
- **REV-092 4차 재확인 조치(2026-12-08, Conditional — 신규 RV-351~353 P2·RV-354 P3):** `534b141`.
  - RV-353: host가 큐·처리 중·이력 잠금을 `try_lock`으로 — 잡혀 있으면 그 턴의 스위치 처리를 건너뜀(분배 계속), 명령은 큐·처리 중 자리에 남아 조회 가능.
  - RV-352: 시험 전용 재확인 지연 주입으로 늦은 반환 계수 1·합산 없음 확인, 측정 지점 문서화. RV-351: 반환값 = 마지막으로 본 셀 상태(유예 뒤 깨어나면 `Ok` 가능)를 문서·시험으로 고정. RV-354: 공개 문서 정정.
  - **돌연변이 5종**(`serve` 큐·처리 중·이력 대기 잠금·계수 연결 끊기·기한 합산) 모두 검출 — 처리 중 자리는 훅 `At::BeforeTake`를 넣은 뒤 검출.
  - **검사:** fmt, Clippy 6조합 0, rustdoc 0, 두 Rust 각 **954 Pass**·5 ignored, feature 행렬 23/23(20:20~20:33 KST), 통합 가드 52/60. 400회 연속(Linux) p50 1.065 ms·p99 1.197 ms·최대 1.226 ms, 늦은 반환 0.
- **REV-092 5차 재확인 조치(2026-12-08, Conditional — RV-355 P1·RV-356·357 P2, RV-351 Human 결정):** `66087ad`.
  - RV-355: `serve`가 빈 큐에서도 매 턴 남은 이관을 마침(포화 재현 시험). RV-356: 기한 판정을 커밋 CAS 바로 앞에서 새 시각으로, 남는 선점 틈은 문서·시험. RV-357: 지연 시험 여유 확대, `sleep(0)` 제거. RV-351: Human 「실패보고가 정확하다면 마지막 상태 반환」 — 늦은 `Ok`도 `late_returns`로(`a_late_ok_is_counted`).
  - **돌연변이 3종**(빈 큐 이관 제거·기한 판정 제거·계수 끊기) 모두 검출.
  - **검사:** 두 Rust 각 **956 Pass**·5 ignored(마지막 시험 추가 전 전체), feature 행렬 23/23(20:45~20:58 KST), 그 뒤 스위치 시험 각 38 Pass·Clippy 0.
- **브랜치 CI 지연 시험 실패(2026-12-08, run `48051466570`):** macOS 두 Rust에서 고정 91 ms 상한 실패(91.4·106.7 ms) → 실측 재확인 길이 기준으로 바꿈(`bc80882`).
- **REV-092 6차 재확인 조치(2026-12-08, Conditional — RV-358~360 P2):** `e708a10`. RV-359 기한 뒤 큐 잠금 획득 시 입장 없음, RV-360 시험 전용 호출자 시계로 크기를 아는 늦은 깨어남·재확인 ≥ 3 단언, RV-358 문구(마지막으로 읽은 상태·계측 경계). 돌연변이 3종(늦은 입장·합산·계수 끊기) 검출. 두 Rust 각 **958 Pass**·5 ignored, feature 행렬 23/23(21:16~21:28 KST). 브랜치 CI run `48056050992`의 Windows 1.85.0 shard 1 실패는 링커 내부 오류(`LNK1000`, `0xc0000006`)로 시험 전 빌드 단계.
- **REV-092 7차 재확인 조치(2026-12-08, Conditional — RV-361·362 P2, RV-363 P3):** `6b9a3c6`. 시험 실행 순서 고정(host 커밋 뒤 시계 앞당김·재확인 ≥ 3, 잠금 재시도 장벽·늦은 획득 = 1), 경합 시험은 `Timeout` 외 거절이면 실패, 기한 0 = 명령 없이 `Timeout`(시험·facade 단언·문서). 6차 기록의 「기한 0 결과 같음」 정정. 돌연변이 2종 검출. 1.85.0 워크스페이스 959 Pass. **간헐 실패 1건 원인 미확인:** 1.96.0 워크스페이스 13회 중 1회 실패(시험 이름 기록 없음), 재현 시도 워크스페이스 11회·lib 15회·스위치 40회 모두 통과.
- **REV-092 8차 재확인 조치(2026-12-08, Conditional — RV-364·365 P2):** `4712b03`. 시계 앞당김은 `Committed` 관측 뒤에만, 적용 자리에서 계수(≥ 3·이동량 일치 단언). 잠금 재시도 보류 훅으로 「실패 → 해제 → 기한 뒤 재시도」 순서 고정. 돌연변이 4종(늦은 입장·합산·계수 끊기·앞당김 0회) 검출. 두 Rust 각 **959 Pass**(전체 로그 보존), feature 행렬 23/23(22:21~22:33 KST), lib 15회 반복 통과.
- **REV-092 9차 조치·10차 Pass(2026-12-08):** `a84d306` 잠금 시험 보류 해제 시점을 재시도 관측 시각 기준으로(RV-366). 두 Rust 워크스페이스 각 959 Pass. 10차 재확인 Pass(신규 0건).
- **최종 브랜치 CI(2026-12-09):** run `48073635741`(`cad8b37`) **19/19 Pass** — macOS·Windows 두 Rust contracts 포함(지연·잠금·기한 0 시험이 macOS 러너에서도 통과). 그 전 run들(`48046527926`·`48051466570`(macOS 지연 시험 실패)·`48055621976`·`48056050992`(Windows 링커 장애)·`48060651992`·`48067238165`)은 실패·취소로 기록. **TASK-052 S1 Done.**
- **main CI(2026-12-09):** run `48088465160`(`fe1a446`) 첫 실행 **실패** — Windows 1.96.0 shard 1 `a_cell_not_yet_written_at_the_deadline_leaves_the_verdict_open`·`a_backup_failed_cell_settles_failure_while_another_is_pending`(`files_late = Some(true)`, 같은 코드의 브랜치 CI는 Pass — 간헐, project_state 후속 ④), macOS 3개 러너 미배정. 실패 작업 재실행 4회 뒤 **19/19 Pass**(04:58 KST).

### EV-160 — TASK-052 S2: 링 제어 영역·hub fence(MS-013 §5.1·§5.6·§5.10)

- **대상:** 로컬 브랜치 `task-052-s2`(2026-12-09, main `6f8e165` 위, 미push). `routing/{observer,types,mod}.rs`, `logger/{switch,switch_tests,host,remote,budget,mod,tests}.rs`, `adapters/remote/{hub,server,mod,ledger_tests,tests}.rs`, `tests/tc_015_observer.rs`, CHANGELOG, [API §25.4 S2 절](../03_design_artifacts/interface_contract.md#254-전송-스위치-task-052-단계-4)·§25.1 `ObserverReader` 행.
- **구현:**
  - 링: 표시를 기록과 같은 entry 링에 넣는다(일련번호 공유). 표시 값은 시작 때 만든 제어 자리 5개(K = 4 + 종료 1 예약)에 둔다. 자리 수는 넣은 수 − 꺼낸 수다.
  - 출력 실패 뒤에는 표시를 넣지 않고 늘 「자리 있음」이다.
  - `ObserverReader::try_next`는 `ObservedItem`(기록·표시)을 돌려준다. 0.2 미배포 API라 시그니처를 바꿨다.
  - host ⑥: observe 상태 → 영수증 → 같은 경계로 표시 → epoch 게시. host `marker_room`은 실제 자리 수를 본다.
  - 네트워크 스레드: 표시를 `hub.take_marker`에 넘긴다. hub는 링 위치 표시를 갱신하고 대상 ID를 모은 뒤 구독마다 배포한다(잠금 순서 ledger → registry → 상태, 할당 0).
  - 구독: 제어 자리 1개, 앞 기록 뒤에만 나감(멀티 chunk 사이 없음), 열린 Gap을 표시 앞에서 닫음, ACK 창 안 씀, 두 번째 표시 → `MarkerOverflow` 종결(이유 보관).
  - 표시 구독의 첫 이벤트는 링 위치 기준 표시다. 유휴 heartbeat는 `age/2`이고, 서버 타이머·wire는 S3다.
  - 예약: 링 제어 자리, 네트워크 버퍼 max(가장 큰 기록, 8P), hub (S + 1) × 자리.
- **시험(새 13개):** 링 4(한 순서·K = 4 자리·출력 실패·버퍼 부족·할당 0), hub 8(링 위치 첫 표시·제자리·멀티 chunk·Gap 먼저·`MarkerOverflow`·미요청 구독 제외·heartbeat·스위치 없는 hub 거절·배포 할당 0·예약), facade 1(실제 링·네트워크 스레드로 OFF·ON 표시가 영수증 값과 함께 제자리 도착, 나중 가입은 링 위치에서 시작 — 30회·20회 반복 통과).
- **시험 작성 중 확인한 설계 동작 두 가지:**
  - (1) 컷오프 = dispatcher 복사 시점이라, OFF 전에 수락됐어도 아직 분배되지 않은 기록은 복사되지 않는다(표시 경계가 이를 알려 줌).
  - (2) 구독 제어 자리가 1개라, 앞 표시가 나가기 전에 다음 변경이 오면 표시 구독이 `MarkerOverflow`로 끝난다. 빠른 연속 변경 때의 결과로 API에 적었다.
- **검출력(돌연변이 8종):**
  - 대상: 자리 검사 제거·⑥ 표시 생략·표시 위치 무시·Gap 안 닫음·overflow 검사 제거·모든 구독 heartbeat·배포 때 복제(할당)·실패 뒤 자리 판정 제거.
  - 결과: 8종 모두 검출. 마지막 1종은 처음에 살아남아, 「표시 4개가 쌓인 뒤 실패」 시험으로 강화한 뒤 검출됐다.
- **검사:** fmt, Clippy `-D warnings` 6조합(워크스페이스 all-features, `-p dot-logger` 기능 없음·`remote`, 1.96.0·1.85.0) 0, rustdoc 0, 두 Rust 워크스페이스 각 **972 Pass**·5 ignored(959 + 13, 전체 로그 보존), feature 행렬 23/23(05:22~05:34 KST), 통합 가드 52/60 Pass.
- **남은 것:** 독립 리뷰 REV-093(요청서 작성, 다음 세션 시작 때 발송 — 2026-12-09 Human 「리뷰는 다음 세션 시작시 보내고」), 브랜치 CI(OS별 시간 여유), wire·서버 heartbeat 타이머·End frame(S3).

### EV-161 — TASK-052 S2: REV-093 최초 지적 조치(RV-367~371)

- **대상:** 로컬 브랜치 `task-052-s2`(2026-12-09, 미push). `routing/{observer,mod}.rs`, `logger/{host,health,tests}.rs`, `adapters/remote/{hub,ledger_tests}.rs`, API §25.1·§25.2·§25.4 S2.
- **조치:**
  - RV-367: 링 안 기록 수 = 복사한 수 − 꺼낸 수로 따로 판정한다. 대기 표시가 기록 자리를 줄이지 않는다.
  - RV-368: host는 기록 또는 표시를 게시한 턴에 네트워크 스레드를 1회 깨운다(스위치 처리 뒤).
  - RV-369: `heartbeat_at`·`ended_by`도 ledger를 먼저 잡는다(hub `state.lock()` 10곳 전수 확인).
  - RV-370: `next_at(waker, now)`로 시각을 주어 판정한다. heartbeat 시험 두 개에서 `sleep`을 없앴고, facade `try_log` 재시도에 상한을 두었다.
  - RV-371: `backlog().records`는 기록만 센다.
- **시험(새 3개, 고친 3개):** 새 시험은 대기 표시 4개에서 기록 2자리, backlog 기록만, 조회가 ledger를 기다리는 동안 상태 비움. 고친 시험은 미요청 구독(ACK·주어진 시각), heartbeat(주어진 시각), facade(OFF 표시만으로 host 깨우기 계수 증가·입구 거절 상한).
- **검출력(돌연변이 8종 — 7종 검출, 1종은 설계상 생존):** 검출은 기록 판정 이전 식, backlog 이전 식, 게시 수에서 표시 제외, `heartbeat_at` ledger 제거, `ended_by` ledger 제거, 모든 구독 heartbeat, 반주기 `>=` → `>`이다. `heartbeat_at` ledger 제거는 두 조회를 한 스레드에서 이어 부른 첫 시험이 놓쳐(뒤 조회가 대신 기다림), 조회별 스레드로 나눈 뒤 검출됐다. 생존 1종(`next`의 lease 판정을 실제 시각으로 되돌림)은 미요청 구독 시험이 ACK로 lease와 무관하게 만든 것이라 맞다.
- **검사:** fmt, Clippy `-D warnings` 6조합 0, rustdoc 0, 두 Rust 워크스페이스 각 **975 Pass**·5 ignored(972 + 3), feature 행렬 23/23(18:25~18:37 KST), 통합 가드 52/60 Pass.
- **1차 재확인 조치(2026-12-09):** RV-372 — 조치 중 `next`가 잠금 전에 시각을 읽게 된 회귀를 되돌렸다(운영 경로는 두 잠금 뒤 시각, 시험만 `next_at`으로 시각 주입). 새 시험 `a_lease_that_lapses_while_waiting_for_the_ledger_sends_nothing`(Gone·`cut` 1·`sent` 0), 돌연변이 1종 검출. RV-370 잔여 — heartbeat 시험 `age` 10 s(실제 시계 ACK 여유 60 ms → 10 s). 검사는 아래 「2차」 줄.
- **2차 검사(18:47~19:02 KST):** fmt, Clippy `-D warnings` 6조합 0, rustdoc 0, 두 Rust 워크스페이스 각 **976 Pass**·5 ignored(975 + 1), feature 행렬 23/23, 통합 가드 52/60 Pass.
- **브랜치 CI run `48277549201`(`be70bb3`) 실패 — 18/19:** `contracts (ubuntu-24.04, 1.85.0, 0)`에서 기존 시험 `a_consistent_read_matches_the_totals_to_the_streams`(REV-086 RV-296, S2 미변경)가 「no consistent read in 2,000 attempts」로 실패. 쉬지 않는 쓰기 스레드와 경쟁하는 읽기가 적어도 한 번 일관된다는 진행 가정이 부하 러너에서 깨진 것이다(제품은 겹친 읽기를 `false`로 정확히 알리고 손실 파일은 그 표본을 건너뜀). 같은 형태의 단정은 저장소에 이것 하나. 조치: 경쟁 중 일관된 읽기는 나올 때마다 합계 검사, 쓰기 스레드를 멈춘 뒤 읽기 1회는 반드시 일관·합계 일치·할당 0(진행 가정 제거). 두 Rust 통과·1.85.0 Clippy 0.
- **REV-093 3차 Conditional(RV-373) 조치:** 경쟁 시험은 첫 게시를 쓰기 스레드 시작 전에 하고, 게시 경계는 시험 전용 훅(`BETWEEN_GROUPS`, 합계 뒤·구독별 값 앞에 게시 1회)으로 결정적으로 검사(`a_publication_inside_a_read_is_never_taken_as_one_sample`, epoch 재확인 제거 돌연변이 검출).
- **결과(2026-12-09):** REV-093 4차 재확인 Pass(Closed). 브랜치 CI run `48292184312`(`2f3da93`) **19/19**. 이전 run `48290810845`(`cdcb05a`)는 새 커밋 dispatch로 동시 실행 취소(실패로 기록, 원인 대체). 두 Rust 각 977 Pass·5 ignored(RV-373 시험 +1). **TASK-052 S2 Done.**
- **남은 것:** main CI 확인, Windows 종료 판정 시험 결정화, S3.

### EV-162 — TASK-052 S2-T: 종료 기한 시험 결정화

- **대상:** 로컬 브랜치 `task-052-s2t`(2026-12-09, main `2d7856f` 위, 미push). `logger/{host,health,remote,tests}.rs`, `control/mod.rs`. 계획 [TASK-052 S2-T](../04_implementation/tasks/TASK-052.md).
- **결정:** 2026-12-09 Human 「기한 시점을 직접 정하게(리뷰 후 별도 단계)」. 계기 main CI `48088465160` Windows 실패(`files_late = Some(true)`·`files_published: false`, 제품 보고는 정확).
- **구현(모두 `cfg(test)`, 제품 경로 변화 0):** `expire_at`(시험이 쓴 기한 시각 — host가 코어 루프·Closed 뒤 루프에서 `min`으로 적용, 코어 `expire_shutdown_for_test`가 `shutdown_deadline`·종료 sync 자리를 `fetch_min`), 준비 신호 `io_reached`·`io_published`·`io_backup`·`core_closed`·`network_at_exit`, `hold_report`(기한 보고를 보내지 않음).
- **시험 10개 변경:** 붙잡는 시험 5개(`shutdown_held`)·늦은 host 턴·리스너 잠금·레지스트리 잠금·네트워크 스레드 종료 대기(300 ms)는 `LONG` 60 s 기한 + 준비 신호 뒤 `expire_at`. 응답 없는 host는 `hold_report` + `hold_host`, 실제 기한 1 s(3 s에서). `HELD_DEADLINE` 상수 제거. 남은 시간 단정은 상한 대기(`BOUND` 30 s)와 기한 + 유예 계약 시험뿐.
- **결정성:** CPU 16개에 바쁜 루프 24개를 건 채 `logger::tests`(`remote`) 10회 반복 → 10/10 통과. 묶음 시간 약 6 s(대부분 기한 + 유예 시험). **미확인:** 이전 코드가 같은 부하에서 실패하는지(비교 실행 안 함), Windows·macOS(브랜치 CI 예정).
- **검출력(돌연변이 3종, 모두 검출):** `files_late` 상수 `Some(false)`, 미게시 칸을 게시로 봄, 실패 칸 무시.
- **같은 가정이 남은 곳:** 통합 시험 `tc_015_network.rs` `a_lingering_tap_client_delays_closed_but_not_the_file_verdict`(300 ms, `cfg(test)` 훅 사용 불가) — 범위 밖, 처리 방법 별도 판단.
- **검사:** fmt, Clippy `-D warnings` 6조합 0, rustdoc 0, 두 Rust 워크스페이스 각 **977 Pass**·5 ignored, feature 행렬 23/23(22:00~22:13 KST), 통합 가드 52/60 Pass.
- **REV-094 최초 Conditional(RV-374~376) 조치:** 호출자 대기 상한 기록·단정(`report_wait`), 보고 도착 시각을 join 전에 기록해 「설정 기한 뒤·상한 안」 단정, 늦은 host 시험은 `host_held` 신호·해제 전 무보고 확인, 봉인 잠금·손실 파일 시험(300 ms)도 `network_seal_tries`·`network_sealed` 준비 신호 + `expire_at`. 돌연변이 4종 중 3종 검출(상한 +3 s, host 정지 무효화, 스레드 종료 시 미봉인), 1종(Closed 뒤 `hold_report` 분기)은 방어 경로라 생존 — REV-094 §5.
- **REV-094 1차 재확인 잔여 RV-374 조치(2026-12-10):** 대기 상한 기록을 `PendingShutdown::wait`의 실제 `recv_timeout` 인자로 옮기고, 무응답 시험에 실제 시간 상한 `기한 + 유예 + 2 s`(`RECEIVE_SLACK`)를 더함. 돌연변이 4종(수신만 +3 s·호출처 ±·수신만 −1 s) 모두 검출. 바쁜 루프 24개 부하 5/5 통과(묶음 최대 6.38 s). 남는 공백: 수신 인자만 2 s 미만으로 늘리는 회귀 — REV-094 §7.
- **REV-094 2차 재확인 잔여 RV-374 조치(2026-12-10):** 실제 시간 상한을 없애고 수신 경계에 시험용 수신기(`ObservedReceiver`·`ReceiveProbe`)를 주입 — 수신 호출이 넘긴 `Duration`을 받고, 요청 시 즉시 `Timeout`. 새 시험 1개(즉시 `Timeout` → `Unresponsive`, 같은 핸들로 `Closed`). 돌연변이 5종(수신만 ±·+3 s, 호출처 +1 s, `Timeout` 변환) 모두 검출, 부하 3/3 — REV-094 §9.
- **REV-094 3차 재확인 RV-377 조치(2026-12-10):** 주입 시험은 `Timeout` 변환과 넘긴 값만 단정, 뒤의 수신은 `Incomplete`도 받아 넘기는 정리 루프(기한 0 임시 재현 3/3 통과) — REV-094 §11.
- **완료(2026-12-10):** REV-094 4차 재확인 Pass → Closed. 로컬 `--workspace --all-features` 978 Pass·5 ignored, Clippy `--all-features` 0. 브랜치 CI `48514515205`(`42472ad`) 19/19(3 OS × 2 Rust·exchange·audit·Miri·integration-surface). main 반영 뒤 main CI `48528004086`(`c5514ae`) 19/19.

### EV-163 — TASK-052 S3: wire(표시·heartbeat·End frame)

- **대상:** 로컬 브랜치 `task-052-s3`(2026-12-11, main `c5514ae` 위, 미push). `proto/logger.proto`, `scripts/check-remote-protocol.py`, `adapters/remote/{hub,ledger,server,wire,mod,ledger_tests,marker_wire_tests}.rs`, `logger/{mod,tests}.rs`, client `{wire,transport,codec}.rs`, CHANGELOG, [API §25.4 S3 절](../03_design_artifacts/interface_contract.md#254-전송-스위치-task-052-단계-4). 계획 [TASK-052 S3](../04_implementation/tasks/TASK-052.md).
- **구현:**
  - wire: `SubscribeRequest.epoch_markers`(9), Frame `epoch_markers`(16, 핸드셰이크 답)·`marker`(17, `EpochMarker`)·`end`(18, `StreamEnd`). kind 3 표시·4 heartbeat·5 End, 이유 1 Shutdown·2 MarkerOverflow·3 Limit·4 Lease. 두 사본의 상수를 `check-remote-protocol.py`가 대조한다(12 messages / 100 fields / 13 codes). client는 S4 전까지 `MARKERS_OFF`.
  - hub: 종결 이유와 종결 직후 그 구독의 `cut`·`unacked`(사본 수)를 한 번 보관. 표시 구독은 End 1회 뒤 `Gone`. 정상 종료는 대기 표시·Gap 먼저, 강제 종료는 즉시. hub 닫힘 뒤 `try_close`가 못 끝낸 표시 구독은 다음 호출에서 자기 종결. 표시 이벤트는 12P wire 바이트만 든다(REV-093 후속 ①, `Box` 복제 제거).
  - 서버: 모드 판정(스위치 없는 hub의 Preferred 평문·Required `UNIMPLEMENTED`·잘못된 값 `INVALID_ARGUMENT`), 표시·heartbeat·End frame, End 뒤 EOF, 표시 구독 타이머 = heartbeat 시각(`next_due`).
  - 시작 검증: 최악 control frame(실제 encoder + gRPC 머리 5 B) ≤ `message_bytes`, 아니면 `InvalidBudget`. 2,048 B에서 생산자 166개(2,043 B, 손계산과 일치)·167개 거절.
- **시험(새 15개, 고친 3개):** hub 7(End 수치 = ledger 값, 후속 ② 초기 표시 전·후 End 위치, 정상 종료의 Gap → 표시 → Gap → End, Limit·Lease, hub 닫힘 뒤 자기 종결, `next_due`, 경계 wire 형태), wire 6(이유 코드, 최악 frame 경계, 실제 gRPC Off/Preferred/Required, 스위치 없는 hub, End → EOF, heartbeat 4개로 `age` 2배 생존), facade 2(생산자 166/167 `plan()`, 실제 종료 End — ACK 없음 `unacked` 2·모두 ACK 0). 고친 것: S2 표시 시험 2곳(경계 wire 형태 해석), `MarkerOverflow` 시험(End 뒤 `Gone`).
- **검출력(돌연변이 11종, 모두 검출):** 강제 종료도 대기 표시 송신, 정상 종료 송신 생략, End 수치 0, Lease 이유 → Shutdown, End 뒤 EOF 없음, 스위치 없는 hub의 Preferred 표시, heartbeat 타이머 없음, gRPC 머리 제외, facade 검사 제거, hub 닫힘 뒤 자기 종결 제거, 핸드셰이크 답 거짓.
- **검사:** fmt, 두 Rust 워크스페이스(`--workspace --all-features`) 각 **993 Pass**·5 ignored(978 + 15, 18:37~18:40 KST). CI와 같은 검사(18:40~19:11 KST, 두 Rust 각각): Clippy `--workspace --all-targets --all-features -D warnings` 0(그 밖에 `-p dot-logger` feature 없음·`remote`, `-p dot-logger-client` 0), client `--no-default-features`·client/CLI/viewer `--all-features`·network-heap Pass, rustdoc `-D warnings`(워크스페이스·core 단독) 0, 외부 소비자 Pass, feature 행렬 23/23(프로토콜 대조 포함). 통합 가드 52/60 Pass(facade 표면 변화 없음)·자가 시험 18개 OK. 프로토콜 대조 음성 시험: client 상수 하나를 바꾸면 「wire code constants differ」로 실패.
- **미확인:** Windows·macOS(브랜치 CI는 리뷰 통과 뒤 push 때). client가 새 frame을 해석하는 경로는 S4라 이번 시험은 서버 frame을 raw gRPC로 확인했다.
- **REV-095 최초 Conditional(RV-378~381) 조치(2026-12-11):**
  - RV-378: Subscribe 전용 codec — encoder `BufferSettings::new(message_bytes, 0)`(frame별 넘김). 같은 입력(2,048 B, chunk 3 + 생산자 166개 표시)이 조각 4개·각 ≤ 2,048 B, 기본 encoder는 4,096 B 초과 한 조각(시험이 차이 구별). API의 「2개 메시지분 상한」을 「서버 코드가 쥐는 양 = 2 × `message_bytes`, HTTP/2 송신 대기열은 §5.10 예약 밖 행」으로 고침. 처리량 영향 미측정(TASK-053).
  - RV-379: 시험 신호 `network_draining`, facade 시험을 종료 drain 경계로 교체(drain 중 ACK 반영 → 마지막 ACK면 `End{0, 0}` / 기한이 먼저면 `End{unacked 1}`·남은 ACK `Gone`·계수 불변).
  - RV-380: 강제 종결도 대기 Gap을 End 앞에 송신, `Disconnect` 넘침 사본은 마지막 Gap. 새 시험(Gap 2 → Gap 3 → End, hub `gap` 2).
  - RV-381: proto 기준표 `// wire-code` 13줄, 검사기가 기준표·중첩 타입 이름까지 대조(`--root`), 자가 시험 7건(`scripts/test_check_remote_protocol.py`, CI `integration-surface`).
  - 검출력: 돌연변이 4종(대기 Gap 생략, `Disconnect` Gap 생략, 문턱 32 KiB, drain 진입 전 봉인) 모두 검출.
  - 검사(19:24~19:57 KST, 두 Rust 각각): 워크스페이스 **995 Pass**·5 ignored(993 + 2), Clippy 4조합(`--workspace --all-features`, `-p dot-logger` 없음·`remote`, client) 0, client·CLI·viewer·network-heap Pass, rustdoc 0, 외부 소비자 Pass, feature 행렬 23/23, 통합 가드 Pass·자가 시험 OK, 프로토콜 자가 시험 7/7.
- **REV-095 1차 재확인 Conditional(RV-378 잔여·RV-382) 조치(2026-12-11):**
  - RV-378: Human 「예약 산식에 포함」 — 구독당 송신 몫 `send_share(M) = 5M + 20`(`RemoteLimits::reservation`). 시험 할당기에 스레드별 최고 바이트(`peak_bytes`), encoder 경로 최고 바이트 시험(M 7가지, 실측 3.0~4.99 M, 몫 이하·2M 초과). 골든 `l1_remote` 1회 갱신(external +393,296 B, preset 10 %; Apple 줄은 산식 계산 — CI 확인 대기).
  - RV-382: End 앞 순서 통일(대기 표시·Gap 먼저, 원인 무관), 초기 표시 전 세 강제 종료 시험, 기존 4개 기대값 수정.
  - 검출력: 몫 4M + 20, 「강제 종결은 대기 표시를 건너뜀」 돌연변이 모두 검출.
  - 검사(20:23~20:56 KST, 두 Rust 각각): 워크스페이스 **997 Pass**·5 ignored(995 + 2), Clippy 4조합 0(골든 주석의 `doc_lazy_continuation` 1건은 고친 뒤 재실행), client·CLI·viewer·network-heap Pass, rustdoc 0, 외부 소비자 Pass, feature 행렬 23/23, 통합 가드 Pass·두 자가 시험 OK. **미확인:** macOS 골든 Apple 줄(산식 계산값 — CI), Windows·macOS 전체.
- **REV-095 2차 재확인 Conditional(RV-378 잔여·RV-383) 조치(2026-12-11):** `SubscribeEncoder`가 쓰기 전에 frame 길이를 정확히 확보(쓰는 도중 두 배 증가·이동 재할당 제거), 몫 `5M + 20` 유지와 상한 근거를 API·`send_share` 주석에 기록. 최고 바이트 시험에 M 2,115 B, 의사난수 혼합 배열 4종(표시·heartbeat·가변 chunk), 리뷰 재현 배열 추가(실측 최대 4.89 M). 돌연변이(정확 확보 제거) 검출. RV-383 API 문구 2곳. 검사는 아래 줄.
  - 검사(21:05~21:38 KST, 두 Rust 각각): 워크스페이스 **997 Pass**·5 ignored(시험 수 불변 — 기존 최고 바이트 시험 확장), Clippy 4조합 0, client·CLI·viewer·network-heap Pass, rustdoc 0, 외부 소비자 Pass, feature 행렬 23/23, 통합 가드 Pass·두 자가 시험 OK. **미확인:** Windows·macOS(Apple 골든 계산값 포함).
- **REV-095 3차 재확인 Conditional(RV-378 잔여) 조치(2026-12-11):** Subscribe 응답 body `CopyData`(DATA 조각 정확 크기 복사, 원본 즉시 해제) + encoder 시작 크기 `M + 5` + 정확 확보 → encoder 버퍼는 늘 혼자 쥔 블록, 커지지 않음. 설계 상한 3(M + 5) + 1 KiB(실측 초과분 최대 490 B, 크기 무관), 예약 몫 `5M + 20` 유지. 시험에 리뷰 재현 배열(4,806 B·생산자 396)과 정확히 M B frame 추가, 돌연변이 3종(복사·정확 확보·시작 크기) 각각 검출. `http-body` 1.1.0 직접 의존성 연결(새 package 없음). 검사는 아래 줄.
  - 검사(21:46~22:20 KST, 두 Rust 각각): 워크스페이스 **997 Pass**·5 ignored, Clippy 4조합 0, client·CLI·viewer·network-heap Pass, rustdoc 0, 외부 소비자 Pass, feature 행렬 23/23, 통합 가드 Pass·두 자가 시험 OK. `cargo audit`: 허용 경고 4개 — `paste` unmaintained(기존)와 **serde·serde_core·serde_derive 1.0.229 yank**(이번 변경과 무관, lock 패키지 변화 없음 — 별도 판단). **미확인:** Windows·macOS(Apple 골든 계산값 포함), 처리량 영향(TASK-053).
- **완료(2026-12-12):** REV-095 5차 재확인 Pass → Closed. 첫 브랜치 CI `48791600725` 실패 16/19(Windows 검사 스크립트 cp1252 읽기, macOS 1개 러너 부족 취소) → `cf12577` 검사 스크립트 UTF-8 명시 → 브랜치 CI `48801228602`(`5f7bb5f`) 19/19(3 OS × 2 Rust·exchange·audit·Miri·integration-surface). macOS `contracts` Pass로 골든 `l1_remote` Apple 줄 산식 계산값 확인. **미확인:** 처리량 영향(TASK-053). main 반영(`fca37c6`) 뒤 main CI `48909476322` 19/19(2026-12-12 11:13 KST).

### EV-164 — TASK-052 S4: client(표시·End·구독 상태)

- **대상:** 로컬 브랜치 `task-052-s4`(2026-12-12, main `fca37c6` 위, 미push). client `transport.rs`·`transport_marker_tests.rs`(새)·`receiver.rs`·`lib.rs`·`Cargo.toml`·`README.md`·`tests/tc_015_network.rs`, 저장소 안 `_` 팔, CHANGELOG, [API §25.4 S4 절](../03_design_artifacts/interface_contract.md#254-전송-스위치-task-052-단계-4). 계획 [TASK-052 S4](../04_implementation/tasks/TASK-052.md). 같은 브랜치에 serde 1.0.230 잠금 갱신(`cccf978`, 2026-12-11 Human 「권고대로」 — `cargo audit` 허용 경고는 `paste`만 남음).
- **구현:**
  - 공개: `EpochMarkers { Off, Preferred, Required }`·`RemoteClient::epoch_markers`·`RemoteSubscription::has_epoch_markers`, `RemoteEvent::Epoch { epoch, enabled, at_ns, boundary }`·`End { reason, server_cut, server_unacked, ack_unknown }`, `EndReason` 4종. `#[non_exhaustive]`: `RemoteEvent`·`ClientError`·`EpochMarkers`·`EndReason`·두 새 변형(Q7). 저장소 안 `_` 팔 7곳(S0 실측 6 + CLI `Failure` 변환 1).
  - 핸드셰이크 답 검사(Required + 거짓 `Unsupported`, Off + 참 `Corrupt`), 경계 12 B 항목·생산자 순서 검사, 모르는 End 이유 `Corrupt`, heartbeat 내부 소비, 일반 구독의 kind 3·4·5 `Corrupt`.
  - 구독 상태 `Phase { Open, AckGone { deadline }, Ended { acknowledged, ack_unknown }, Failed }`(기존 `lost` 대체). 표시 구독에서만 `Gone` ACK 실패 → `AckGone`(기한 = 첫 관측 + `timeout`, 대기 ACK 버림, 새 ACK 없음, 스트림 유지). End를 읽으면 `acknowledged` 고정·`ack_unknown = handed − 고정값`·응답 대기 RPC abort·스트림 닫음. `next()` 대기 상한 = `min(호출 기한, AckGone 기한)`, 같으면 `Failed`. ACK 지연 시계(`oldest`)를 `tokio::time::Instant`로 바꿈(정지 시계 시험과 같은 시계).
  - 시험 경로: 시험 빌드에서만 `Frames::Script`(주입 frame)·`ack_script`(시험이 응답 시점·결과를 정하는 ACK RPC), dev `tokio` `test-util`(정지 시계). 새 패키지 없음.
- **시험:** 단위 20개(`transport_marker_tests.rs` — §5.6 wire 시험 목록 경우마다, 실제 시간 단정 없음), 실제 gRPC 3개(`tc_015_network.rs`: Preferred 표시·토글·종료 End, Required + `Disconnect` 창 넘침 → ACK `Gone` → Gap → `End(Limit, 0, 1, 1)`, legacy tap Required `Unsupported`·Preferred 평문). 실제 gRPC 파일 3회 반복 13/13.
- **검출력(돌연변이 7종):** 검출 6 — 같은 기한일 때 호출 기한 우선(`<=` → `<`), 스트림을 reap보다 먼저(시험 정지), 두 번째 Gone에서 기한 재설정, 기한 무시, End 뒤 실시간 확인 수, Gone을 곧바로 실패로. 처음에는 3종만 검출 — 시험 3개(두 번째 Gone, 기한 뒤 `handoff`·`flush`, 다른 worker의 늦은 성공)를 더해 6종. 남은 1종(`AckGone`에서 `send_acks` 허용)은 진입 때 대기 ACK를 비우므로 결과가 같다(방어 조건).
- **검사(10:37~10:53 KST, 두 Rust 각각):** 워크스페이스 `--all-features` **1020 Pass**·5 ignored(997 + 23), Clippy 4조합 0(워크스페이스 `--all-features`, `-p dot-logger`, client 기본·`remote`), rustfmt, rustdoc `-D warnings` 0, feature 행렬 23/23, 외부 소비자 Pass, 통합 가드 Pass. **미확인:** Windows·macOS(브랜치 CI 전), wire 호환 행렬(S5).
- **REV-096 최초 Conditional(RV-384~387) 조치(2026-12-12):** `reap()`이 끝난 RPC 전부를 거두고 frame 채택 직전에도 확인(RV-384), ACK 창이 차면 `next`는 자리 대신 스트림·가장 오래된 RPC를 함께 기다림(RV-385), `next()` 기한 판정을 대기 종료 시점의 `AckGone` 기한 대 호출 기한(절대 시각)으로(RV-386), 표시 구독의 End 없는 EOF `Remote(Transport)`·End 뒤 다음 `next()`가 EOF를 읽고 닫음·규약 위반 `Corrupt` 한 번(RV-387). 새 시험 5개 — 수정 전 `transport.rs`(`11583a4`)에서 5개 모두 실패. 기존 End 시험 2개는 EOF 뒤 `None`을 단정하도록 수정.
  - 검사(11:03~11:17 KST, 두 Rust 각각): 워크스페이스 **1025 Pass**·5 ignored(1020 + 5), Clippy 4조합 0, fmt, rustdoc 0, feature 행렬 23/23, 외부 소비자 Pass, 통합 가드 Pass, 실제 gRPC 파일 3회 13/13. **미확인:** Windows·macOS(브랜치 CI 전).
- **완료(2026-12-12):** REV-096 1차 재확인 Pass → Closed. 브랜치 CI `48919995243`(`476574b`) 19/19(3 OS × 2 Rust·exchange·audit·Miri·integration-surface, 12:43 KST) — Windows·macOS의 S4 시험 포함. main 반영(`df8a924`) 뒤 main CI `48930237083` 19/19(14:21 KST).

### EV-165 — TASK-052 S5: 제어 자리 K = 4·wire 호환 행렬·End 뒤 오류 분류

- **대상:** 로컬 브랜치 `task-052-s5`(2026-12-14, `fe1e5ce` 위 — main `df8a924` + S4 마감 문서 2개, 미push). core `routing/observer.rs`, client `transport.rs`·`transport_marker_tests.rs`, 새 시험 `tests/tc_015_wire_compat.rs`·`tests/wire_v0_1_1/wire.rs`, CHANGELOG, API §25.4(S2 링 제어 영역 행·S4 End·EOF 행), MS-013 §5.9·§5.10. 계획 [TASK-052 S5](../04_implementation/tasks/TASK-052.md#s5-호환마감-2026-12-14).
- **구현:**
  - 제어 자리: `CONTROL_SLOTS = 5` 삭제, `MARKER_SLOTS = 4` 하나로 entry 링(`ring_records + 4`)·제어 자리·예약 산식(2026-12-11 Human). 네트워크 출력 external 예약이 표시 자리 1 + entry 1만큼 감소. Plan 골든 6구성 불변(네트워크 출력 없음).
  - End 뒤 EOF 자리: 오류 상태는 `rpc_error`(End 앞과 같은 분류 — 연결 끊김 `Transport`, 서버 상태는 그 코드), frame은 `Corrupt`(REV-096 후속 의견). rustdoc·CHANGELOG·API 동기화.
  - 호환 행렬: v0.1.1 태그의 client `wire.rs`를 바이트 그대로 시험에 두고(`cmp` 확인, rustfmt 뒤에도 동일), 옛 client(원시 바이트 수신 → v0.1.1 타입 decode·encode 왕복 동일·kind ≤ 2)와 옛 서버 대역(v0.1.1 서버 handshake·chunk·ACK 응답·`NOT_FOUND` 종료 코드 이식)으로 3개 시험. 행렬 표는 TASK-052 S5.
- **시험(먼저 실패 확인):** `the_control_area_is_k_slots_and_reserved_as_such`(수정 전 5 ≠ 4로 실패), `a_marker_stream_must_end_with_end_then_eof`의 `internal → Transport`·`not_found → Gone` 행(수정 전 `Corrupt`로 실패). 호환 시험 3개 3회 반복 3/3.
- **검출력(돌연변이 2종, 모두 검출):** 서버가 Off 구독에도 표시 허용 → 옛 client 행이 「v0.1.1이 모르는 필드」(handshake 필드 16)로 실패. client가 Required + 답 거짓 허용 → 옛 서버 행 실패. 돌연변이는 되돌림(`git diff` 확인).
- **검사(22:40~23:13 KST, 두 Rust 각각):** 워크스페이스 `--all-features` **1029 Pass**·0 실패·5 ignored(1.96.0·1.85.0 같음, 1025 + 4), Clippy 4조합 0(워크스페이스 `--all-features`, `-p dot-logger`, client 기본·`remote`), client `--no-default-features`, rustfmt, feature 행렬 23/23(1.96.0), 외부 소비자 Pass(두 Rust), feature 행렬 23/23(1.85.0), rustdoc `-D warnings` 0(워크스페이스 `--all-features`·core 기본 끔), 통합 가드·자가 시험 Pass, 프로토콜 검사·자가 시험 Pass, Miri(CI 플래그·seed 0..8) observer 단위 8/8. 끝 23:13 KST.
- **REV-097 Conditional(P3 2건) 조치(2026-12-14):** RV-388 API §25.1 링 예약 줄·§25.4 S2 예약 행의 「제어 자리 5」 → 4(저장소 전체 재검색, 남은 잔여 없음). RV-389 legacy tap 첫 기록 대기 루프에 5 s 상한 — `send`를 뺀 돌연변이에서 5.06 s에 실패, 되돌린 뒤 3/3(1.96.0)·3/3(1.85.0), Clippy 두 Rust 0, fmt.
- **미확인:** Windows·macOS(브랜치 CI 전), CI 범위 전체 Miri(로컬은 observer 모듈만).
- **완료(2026-12-18):** REV-097 1차 재확인 Pass → Closed. 브랜치 CI `49308313445`(`e9f7108`) 19/19(Windows 1.85 묶음 0 `f40` 300 ms 가정 실패 → 실패 작업 재실행 Pass, 2026-12-18 20:08 KST) — Windows·macOS의 S5 시험과 CI 범위 Miri 포함. 실패한 `tc_013_facade.rs` `f40_an_idle_taken_writer_makes_the_next_change_busy_until_it_refreshes`는 S5가 바꾸지 않은 시험이고, 「drop한 writer가 300 ms 안에 인정된다」는 실제 시간 가정은 「TASK-052 뒤 정리 후보 ①」에 넘김. main 반영(`75ebea7`) 뒤 main CI `50286103763`(`75ebea7`) 19/19(2026-12-18 21:45 KST).

### EV-166 — TASK-055 S1: v0.2.0-alpha.1 공개 문서·버전

- **대상:** 브랜치 `task-055-v0.2.0-alpha.1`(2026-12-18, `3c5b4ff` 위). 버전 `workspace.package.version`·vendor 별칭 crate `dot-logger-mcap`과 그 의존 선언 0.1.1 → 0.2.0-alpha.1, `Cargo.lock`(`cargo +1.96.0 update --workspace` — 워크스페이스 crate 8개만, 외부 의존 불변), `CHANGELOG.md` `[0.2.0-alpha.1]` 절, README 상태·설치 태그·검증 절, 릴리즈 노트 v0.2.0-alpha.1 절. 저장소 코드·시험·스크립트·CI에 남은 `0.1.1`은 v0.1.1 호환 시험(`tc_015_wire_compat.rs`·`wire_v0_1_1/`)과 골든 주석뿐(`git grep`).
- **검사(21:52~21:56 KST, 두 Rust 각각):** fmt, Clippy 워크스페이스 `--all-targets --all-features --locked -D warnings` 0, 워크스페이스 `--all-features --locked` 시험 **1029 Pass**·0 실패·5 ignored(1.96.0·1.85.0 같음, EV-165와 같은 수), 외부 소비자(TC-001) Pass, rustdoc(1.96.0) Pass.
- **미확인:** Windows·macOS·feature 행렬·Miri·OS 간 교환(main CI 전), 태그 소비자 빌드(S4).

### EV-167 — TASK-056 S1: 시험의 실제 시간 가정 정리(상한 넓히기·통합 시험)

- **대상:** 브랜치 `task-056-s0`(`b45a54f..c9129be`), 시험 코드만(제품 코드 diff 0). 처리표와 시험별 내용은 [TASK-056](../04_implementation/tasks/TASK-056.md) 「S1 결과」.
- **검사(2026-12-18 22:48·23:09 KST, 팀장 직접):** fmt·Clippy(`--workspace --all-targets --all-features -D warnings`) 0, 워크스페이스 `--all-features` 1.96.0·1.85.0 각 **1029 Pass**·0 실패·5 ignored(시험 수 불변). 참고 실행: CPU 1개 + 부하에서 `remote/tests.rs` `version_permissions…`가 수정 전 6/6 실패 → 수정 뒤 6/6 통과. 깨우기 시험은 unpark 제거 돌연변이 3/3 검출.
- **리뷰:** [REV-099](reviews/REV-099_TASK056_S1_REVIEW.md) 최초 Conditional(P2 4·P3 2) → 조치 `58efcd1` → 1차 재확인 Pass(`c9129be`).
- **CI:** 브랜치 CI `50312724736`(`c9129be`) **19/19**(2026-12-19 00:14 KST) — Windows·macOS 포함.
- **미확인:** `f40`의 Windows host 턴 지연 원인(리눅스 경합으로 재현 안 됨), 연결 핸드셰이크 200~500 ms가 남은 시험(`facade_remote.rs:516`·`tc_015_golden_tap.rs`·`tail/scenario.rs` — `next()` 대기를 겸해 나눌 수 없음).

<a id="ev-168"></a>
### EV-168 — TASK-055 S4: v0.2.0-alpha.1 태그·pre-release·태그 소비자

- **태그·pre-release(2026-12-19 07:24 KST, Human 「권고대로, 태그 달고 pre-release 올려」):** 주석 태그 `v0.2.0-alpha.1`(태그 객체 `1187583`, 커밋 `8589b3c` = 태그 시점 main). 릴리즈 커밋 `5c63d2c`(main CI `50302642968` 19/19) 뒤 커밋은 TASK-056 S1 시험·문서뿐이고, `8589b3c`의 main CI `50324450697`은 첫 실행 실패(Ubuntu 1.96 `transport.rs:1262` 실제 시간 가정, macOS 러너 미배정 취소) → 실패 작업 재실행 **19/19**(2026-12-19 03:02 KST). GitHub pre-release(2026-12-21 삭제) 「v0.2.0-alpha.1 (alpha)」, 본문 = `8589b3c`의 CHANGELOG `[0.2.0-alpha.1]` 절. 공개 시각 2026-12-18 22:24 UTC라 CHANGELOG 날짜(2026-12-18)와 같아 날짜 확정 커밋 없음(v0.1.1 선례와 같음).
- **태그 소비자:** 워크스페이스 밖 임시 프로젝트(edition 2024, lock 없음)가 `dot-logger = { git = …, tag = "v0.2.0-alpha.1", default-features = false }`로 `tests/api-consumer`의 `main.rs`를 Rust 1.96.0에서 `run`·`run --features remote` 모두 exit 0(lock 출처 `?tag=v0.2.0-alpha.1#8589b3c`, `dot-logger`·`dot-logger-mcap` 0.2.0-alpha.1, 25초). 임시 빌드 출력은 지웠다.
- **미확인:** 태그 소비자는 Linux·Rust 1.96.0만(MSRV 1.85·다른 OS는 같은 커밋 main CI의 `check-external-consumer.py` 작업 — 태그가 아니라 경로 의존 — 으로 갈음). 성능·장시간은 새로 재지 않았다(범위는 CHANGELOG Verified 절).

<a id="ev-169"></a>
### EV-169 — TASK-056 S2: 시험이 시점을 정한다(크레이트 안 훅·순서·서버 상태)

- **대상:** 브랜치 `task-056-s2`(`8efb491..f21b4fd`), 시험 코드와 `cfg(test)` 훅(`logger/health.rs`·`remote.rs`·`switch.rs` — 시험 아닌 빌드 경로 변화 0). 처리 내용은 [TASK-056](../04_implementation/tasks/TASK-056.md) 「S2 결과」. 구현은 서브 에이전트(Sonnet) 3묶음을 각자 작업 트리에서, 팀장이 diff 검수 뒤 모음.
- **검사(2026-12-19, 팀장 직접):** fmt, Clippy(`--workspace --all-targets --all-features -D warnings`·`-p dot-logger` 기본) 0, 워크스페이스 `--all-features` 1.96.0·1.85.0 각 **1031 Pass**·0 실패·5 ignored(새 시험 2개: 크레이트 안 깨우기 시험, `f15` 증폭 시험). REV-100 조치 뒤 같은 검사(lint 수정 뒤 `transport` 시험 두 Rust 17/17).
- **돌연변이:** 판정을 바꾼 시험마다 — 묶음 A 9건 중 8건 검출(못 잡은 1건은 넓혀 되살린 `sequential_calls…`가 호출당 +1 ms 누적 돌연변이로 검출), B 4건 검출(1065는 offer 때 `expire` 제거를 다른 깨움 경로가 대신해 미검출), C 3건 검출(임대 만료 제거, heartbeat 항상 도래, 배치 상한 제거 — 옛 동작 40 s). RV-405 뒤 `network.wake()` 제거 → 새 깨우기 시험 실패.
- **느린 러너 흉내(참고):** `taskset` CPU 1개 + `stress-ng --cpu 4`에서 바꾼 시험 5회 반복 통과(묶음별).
- **리뷰:** [REV-100](reviews/REV-100_TASK056_S2_REVIEW.md) 최초 Conditional(P2 3·P3 1) → 조치 `50b8b96` → 1차 재확인 Pass(`f21b4fd`).
- **CI:** 브랜치 CI `50411867502`(`f21b4fd`) **19/19**(2026-12-19 08:38~09:37 KST) — `f15` 새 시험이 Linux 전용 조건 없이 Ubuntu·macOS 각 23개 조합, Windows 묶음 3개 합 23개 조합에서 통과. main 반영(`8589b3c..2c18e01`) 뒤 main CI `50419686760`(`2c18e01`) **19/19**(2026-12-19 10:45 KST).
- **미확인:** client `a_closed_connection_with_queued_acks…`의 원래 경합(main CI `50324450697`)은 로컬 재현 못 함 — 수정은 CI 로그 기준. RV-403·404 수정은 돌연변이로 따로 보지 않음(통과·CPU 1개 반복만).

<a id="ev-170"></a>
### EV-170 — TASK-056 S3: v0.1.1 client Gap·Disconnect 호환 행

- **대상:** 브랜치 `task-056-s3`(`e7ad657..de1649b`), `crates/dot-logger-client/tests/tc_015_wire_compat.rs` 시험 2개 추가(제품 코드 변경 0). 내용은 [TASK-056](../04_implementation/tasks/TASK-056.md) 「S3 결과」. REV-097 후속 의견(호환 행렬 `Gap`·`Disconnect` 빈칸)을 채움.
- **결정적 넘침:** 구독 창(ACK 안 한 기록 16)을 옛 client가 읽기·ACK를 안 하는 동안 `Logger` 기록으로 넘기고 `health().network.subscriptions.gap.records`가 목표 값이 될 때까지 기다린다(시간 가정 없음, 공개 API만).
- **검사:** fmt·Clippy 0, `tc_015_wire_compat` 1.96.0·1.85.0 5/5. RV-406 조치 뒤 Gap 시험 20회 20/20, CPU 1개 + `stress-ng` 10회 10/10.
- **돌연변이:** Gap 범위를 첫 번호만(`last: first`) → 실패(RV-406 뒤에도 — 남은 누락을 기다리다 `OldClient::next` 10 s 상한), Disconnect 분기의 `EndCause::Limit` 종료 제거 → 「overflowed」 대기 실패. 되돌림.
- **리뷰:** [REV-101](reviews/REV-101_TASK056_S3_REVIEW.md) 최초 Conditional(P2 1 — 나뉜 Gap 프레임, 리뷰 세션 첫 실행 재현) → 조치 `d429562` → 1차 재확인 Pass(`de1649b`).
- **CI:** 브랜치 CI `50431346378`(`de1649b`) **19/19**(2026-12-19 11:24~12:14 KST). main 반영(`e7ad657..d5b1366`) 뒤 main CI `50436578545`(`d5b1366`) **19/19**(13:15 KST).
- **미확인:** 이 PC 실행에서 Gap 프레임이 실제로 나뉜 경우가 있었는지(관찰 수단 없음 — 나뉜 경로의 판정은 리뷰 세션 재확인).

<a id="ev-171"></a>
### EV-171 — TASK-057: legacy tap 손실을 세고 드러내기

- **대상:** 브랜치 `task-057`(`origin/main d5b1366..666f17a`). 제품: `adapters/remote/hub.rs`·`ledger.rs`(tap hub 계수 `TapTally`, seqlock), `logger/remote.rs`·`host.rs`·`health.rs`·`mod.rs`(공개 `TapReport` — `FacadeReport::tap`·`Health::tap`, feature `remote`). 문서: 보장표·rustdoc·CHANGELOG `[Unreleased]`·API 계약, 공개 표면 gate +16줄(추가만). 내용은 [TASK-057](../04_implementation/tasks/TASK-057.md).
- **계기·확인(TASK-053 조사):** tap h6 k=1 손실 = 구독 창 넘침 Gap(10회 중 5회 1~2건, 빈 번호 중간·수 = Gap). 종료 꼬리 잘림은 hub 단위 확인(256 KiB 8건 offer 직후 닫기 → 받은 1~3건·Gap 0·`Gone`, 핸들 8건 `Unknown`) — 수정 전에는 로거·보고·구독자 어디에도 안 보였다.
- **시험(실패 먼저):** facade tap 시험(읽지 않는 구독자 종료 → 16건 중 cut 8·unacked 8, 창 넘침 gap, tap 없음 `None`), hub 단위(부분 전송 cut, filter 불일치·스스로 끝난 스트림 미계수), 동시 읽기·쓰기 seqlock 불변식. 돌연변이: `Cut` 계수 제거·seq 확인 제거(3/3)·거절 판정 항상 참 → 각각 실패.
- **검사:** fmt·Clippy(워크스페이스 all-features·`-p dot-logger` 기본) 0, 워크스페이스 `--all-features` 1.96.0·1.85.0 각 **1043 Pass**·0 실패·5 ignored. 1.85 첫 실행에서 기존 시험 흔들림 1건(표시 구독 OFF 직후 ON → `MarkerOverflow`) → 원인 조치(`7352570`), 1 CPU + stress 2/15 → 0/15, 전체 6회 반복 통과.
- **리뷰:** [REV-102](reviews/REV-102_TASK057_TAP_LOSS_REVIEW.md) 최초 Conditional(P2 3·P3 1) → `2025a9e`·`7352570` → 1차 재확인 Pass(`666f17a`).
- **CI:** 브랜치 CI `50452978161`(`666f17a`) **19/19**(2026-12-19 15:12~16:17 KST) — feature 조합 23개·Windows·macOS 포함. main 반영(`d5b1366..5c84dc4`) 뒤 main CI `50458992917`(`5c84dc4`) **19/19**(17:32 KST).
- **남은 것:** `unacked`에는 ACK만 늦은 수신분이 섞일 수 있음, 평문 구독자에게 종료 잘림 통보 없음(v0.1.1 wire 호환 — 결정대로), tap 손실은 `is_success`·`is_lossless`에 넣지 않음(구성 출력 기준).

<a id="ev-172"></a>
### EV-172 — TASK-053 S0·S1: 상태 그림과 처리량 측정 하네스

- **대상:** 브랜치 `task-053`(`5c84dc4..17e8f9b`). S0: [MS-013](../04_implementation/milestones/MS-013.md) §5.11 상태 그림 5개(문서·코드 불일치 6건 기록). S1: 측정 하네스 `tests/throughput`, 드라이버 `scripts/throughput-sweep.py`, 제품 코드는 feature `profiling` 안 `Section::ObserveCopy`만(feature 밖 변화 0). 내용은 [TASK-053](../04_implementation/tasks/TASK-053.md).
- **검사:** fmt·Clippy 3종(feature `profiling` 포함) 0, 워크스페이스 두 Rust 각 1062 Pass·0 실패·5 ignored(`0f1462c` 시점), 모드별 3 s 자체 점검(tmpfs).
- **리뷰:** [REV-103](reviews/REV-103_TASK053_S0_S1_REVIEW.md) 최초 Conditional(P1 1·P2 4·P3 2 — RV-411 기울기 미평가 거짓 무손실 등) → `429879d`·`c3c4892`·`2c92173`·`3315e44` → 1차 재확인 Pass(`17e8f9b`).
- **CI:** 브랜치 CI `50479143935`(`17e8f9b`) **19/19**(2026-12-19 20:00~21:14 KST) — feature 조합·Windows·macOS 포함.
- **남은 것:** 하네스의 60 s·`/data/db` 실행과 sweep 드라이버의 실제 실행은 S2에서 확인한다(S2 실행 기록).

<a id="ev-173"></a>
### EV-173 — TASK-053 S2: 처리량 측정 실행(예비)과 하네스 수신 창 판정

- **대상:** 브랜치 `task-053`(`0ac1672..b8820b5`). S2 실행(2026-12-19 20:11~22:17, `7.0.0-44-realtime`, CPU 16, 60 s 창, loopback·TLS 없음, `/data/db` 172.9 GB) 결과와 원자료 `perf_runs/task053-s2-2026-12-19/`, 하네스 `--window-mib`(`08569d1`)·수신 창 판정(`c06124e`, 빌더 파생 창과 비교), `RunDir`의 `load-NNN` 정리(`1d06283`). 수치·원인 분석·H6 예비 판정은 [TASK-053](../04_implementation/tasks/TASK-053.md) 「S2 결과」.
- **결과 요지:** 구독자가 붙은 실행 109회 모두 조용한 손실 0(구독자 누락 = 로거 손실 계수 = Gap 기록 수, cut 0). H6 **예비 통과**(0.8P 거절 0·파일 실패 0 × 3, 포화 k=78 1쌍 건/s −6.5%·B/s −4.9%·기울기 −7.3%) — 확정에는 P 반복·포화 쌍 추가 또는 Human 결정이 필요(S3).
- **검사:** fmt·Clippy(`-p dot-logger-throughput --all-targets`) 0, 하네스 24/24(새 시험은 4 MiB 고정 판정으로 되돌리면 실패), `tc_012_performance` 38/38(리뷰 세션 실행), 수정 바이너리 1 s 실행으로 `size:64 --ack-window 32768` 거절·`size:8388608` 창 판정 통과(이어 하네스 메모리 512 MiB 예산에서 exit 2 — 기존 제약).
- **리뷰:** [REV-104](reviews/REV-104_TASK053_S2_REVIEW.md) 최초 Conditional(P2 4·P3 1 — 원자료 불일치, 4 MiB 고정 창 판정, 원인 기전 누락, H6 B/s·표본) → `c06124e`·`901d49e` → 1차 재확인 Pass(`b8820b5`).
- **CI:** 브랜치 CI `50546171058`(`b8820b5`) **19/19**(2026-12-20 07:11~08:10 KST) — feature 조합·Windows·macOS 포함. main 반영(`5c84dc4..3f1009f`, fast-forward, Human 「권고대로 main 반영해」) 뒤 main CI `50554371538`(`3f1009f`) **19/19**(08:34~09:38 KST).
- **남은 것:** H6 확정 판정(S3), 작은 기록 상한 기전은 코드·계수 추정(변경 실험 없음), 64 KiB file-net RT 거절 풀·4 KiB 꼬리·구독자 프로세스 CPU 미확인, 하네스가 받는 큰 크기(약 8 MiB 이상)는 메모리 예산에서 거절.

<a id="ev-174"></a>
### EV-174 — TASK-058: 기본 수신 창 128칸과 `NetworkOutput::window`

- **대상:** 브랜치 `task-058`(`3f1009f..d03ac85`). S1 `default_limits` 파생 — `subscription_records` = max(slot 수 합, 128), `subscription_bytes` = min(max(slot 바이트 합, 128 × record_bytes), 8 MiB)(이전: slot 수 합, min(slot 바이트 합, 4 MiB)); S1b `NetworkOutput::window(records, bytes)`·옵션 키 `window`; S2 확인 측정. 내용은 [TASK-058](../04_implementation/tasks/TASK-058.md).
- **검사:** fmt·Clippy 3종(워크스페이스 1.96·1.85, `-p dot-logger` 기본) 0, `cargo doc --workspace --all-features --no-deps`(`-D warnings`), 공개 표면 스냅샷 `fn window` 한 줄(facade 이름 53), 워크스페이스 두 Rust 각 **1074 Pass**·0 실패·5 ignored. 새 시험은 모두 실패 먼저 확인(상한 4 MiB·하한 1·덮어쓰기 끔·`Debug` 필드 누락 각각에서 실패).
- **비용(실측):** 옛 파생 대비 `required_bytes` — 64 KiB raw 1개 network_output +40.2 MiB·tap +32.2 MiB, raw 64개 +20.2·+16.2 MiB, 4 KiB +3.0·+2.5 MiB(CHANGELOG). `window`로 줄일 수 있다.
- **확인 측정(S2):** 플래그 없이 기본값(128칸·8 MiB·ring 8 MiB), 10 s·tmpfs — h6 net k=10.5 무손실/11 손실(계수 일치), file-net k=7·7.5 무손실. TASK-053 ②′와 같은 수준. 원자료 `perf_runs/task058-s2-2026-12-20/`.
- **리뷰:** [REV-105](reviews/REV-105_TASK058_S1_REVIEW.md) Conditional(P2 2·P3 2) → `14abea1` → Pass, [REV-106](reviews/REV-106_TASK058_S1B_REVIEW.md) Conditional(P3 2) → `8fe0059` → Pass, [REV-107](reviews/REV-107_TASK058_S2_REVIEW.md) 최초 Pass.
- **CI:** 브랜치 CI `50558415710`(`3fe0f16`, S1) **19/19**(09:17~10:24 KST), `50564859169`(`d03ac85`, S1b·S2 포함) **19/19**(10:26~11:32 KST). main 반영(`3f1009f..2e44940`, fast-forward, Human 「반영」 — 세션 관리자 전달) 뒤 main CI `50573046380`(`2e44940`) **19/19**(11:58~13:04 KST).
- **남은 것:** 60 s 정밀 처리량 표는 TASK-053 S3. 1 MiB 같은 큰 기록은 8 MiB 상한 때문에 128칸이 아니라 `min(128, 8 MiB / record_bytes)`칸(README에 적음).

<a id="ev-175"></a>
### EV-175 — TASK-053 S3: 새 기본값 처리량 공개와 H6 확정

- **대상:** 브랜치 `task-053-s3`. 2026-12-20 14:31:55~16:09:10 측정(TASK-058 기본값 — 창 128칸·구독 ≤ 8 MiB·ring = 창), README 「Network output throughput」, CHANGELOG 수치 정정. 원자료 `perf_runs/task053-s3-2026-12-20/`. 내용·조건은 [TASK-053](../04_implementation/tasks/TASK-053.md) 「S3 결과」.
- **결과 요지:** 네트워크 전용 무손실 최고 64 B 53,125·256 B 50,000·4 KiB 29,292·64 KiB 3,050(RT 거절 한계)·1 MiB 575 건/s, h6 k=7.75(반복 k=8~10 6회 중 4회 손실, k=10은 2/2 — 하한). file-net 256 B 37,500·4 KiB 23,800·64 KiB 953 건/s. 창 64 대비 작은 기록 2.0~2.1배(h6 1.9배) — TASK-058의 「2.6배」(②′ 단일 실행)는 과장이라 정정. Probe 칸(128 B·150 건/s·파일만) 무손실.
- **H6 확정 통과:** P = 50(k=48·50 각 3/3 무손실), 0.8P file-net 3/3 거절 0·파일 실패 0·L1 복사 100%, 1.5P 포화 3쌍(순서 교차) 감소 건/s 1.1~1.8%·B/s 0.8~1.2%·기울기 1.4~1.6%(한계 10%).
- **NFR-009:** 크기별 표·조건 공개(수락 기준). 내부 목표 「4 KiB 이상 ≥ 300 MB/s」는 4 KiB·64 KiB 미달(1 MiB만 넘음).
- **쓰기량:** `/dev/nvme1n1`(= `/data/db`) 213.0 GB(A 0·B 124.9·C 38.2·D 0.02·C-4096 보충 49.8, 소수 첫째 자리). 루트 장치 미기록.
- **리뷰·CI:** [REV-108](reviews/REV-108_TASK053_S3_REVIEW.md) Conditional(P2 2·P3 2) → `264499f`·`0e1770a` → 1차 재확인 Pass(`7974062`), 브랜치 CI `50596034853`(`7974062`) 19/19(16:22~17:36 KST).
- **남은 것:** 64 KiB RT 거절은 `Capacity`(완료 용량 아님)까지만 확인 — 어느 풀·슬롯 보유 시간 미측정. 작은 기록 상한 기전(ACK 순환·batch = 창)은 기능 논의 안건. 측정 방법 실수 1건(C 상한이 드라이버 동작과 맞지 않아 보충 측정).

### EV-176 — TASK-059 S1: v0.2.0 버전·공개 문서(0.2.0-alpha.1 철회·통합)

- **대상:** 브랜치 `task-059`(2026-12-21, main `4da4a23b` 위). `workspace.package.version`·`mcap` 의존 `version`·vendor 별칭 crate 0.2.0-alpha.1 → 0.2.0, `Cargo.lock`(`cargo update --workspace --offline` — 워크스페이스 crate 9개만, 외부 의존 불변), `CHANGELOG.md` `[Unreleased]`+`[0.2.0-alpha.1]` → `[0.2.0]`, README 상태·설치 태그·시험 수, 릴리즈 노트 배포 형태·v0.2.0 절. 저장소(`.cowork` 제외)에 `0.2.0-alpha` 0건(`git grep`), `dot-logger/0.` 문자열은 MCAP 시험 fixture 바이너리 1개뿐(옛 판 기록 데이터).
- **선행 삭제(2026-12-21 21:5x KST, Human 「응 지우고, 하나로 정리하자」):** `gh release delete v0.2.0-alpha.1 --cleanup-tag` → 원격 태그 목록에 alpha 0, 릴리즈 목록 `v0.1.1`·`v0.1.0`만. 삭제 전 dot-probe 저장소 3개 원격 기본 브랜치에 dot-logger 태그 의존 없음, 릴리즈 첨부 0.
- **검사(21:59~22:04 KST, 두 Rust 각각):** fmt, Clippy 워크스페이스 `--all-targets --all-features --locked -D warnings` 0, Clippy `-p dot-logger --all-targets --locked`(기본 feature) 0, 워크스페이스 `--all-features --locked` 시험 **1074 Pass**·0 실패·5 ignored(1.96.0·1.85.0 같음, EV-174와 같은 수), 외부 소비자(TC-001) Pass, rustdoc(1.96.0) Pass.
- **미확인:** Windows·macOS·feature 행렬·Miri·OS 간 교환(main CI 전), 태그 소비자 빌드(S4).

### EV-177 — TASK-060 S0: 처리량 상한 원인 계측

- **대상:** 브랜치 `feature/task-060-s0-cause`(`8dabf91e..e0bdfda8`). `profiling` feature 안 계측(슬롯 단계 보유, 거절 풀 분류, 파일 묶음, client ACK 순환), 하네스 플래그(`--idle-wait-us`·`--batch-wait-ms`·`--raw-slots`·`--raw-queue`·`--client-threads`).
- **검사(1.96.0):** fmt, Clippy 워크스페이스 all-features·`-p dot-logger` 기본 0, 워크스페이스 all-features 시험 1087 Pass·0 실패·5 ignored. **1.85.0** 같은 시험 1087 Pass·0 실패·5 ignored.
- **실험:** 20 s × 기록 44회(net, tmpfs file-net), SSD 쓰기 0, 원자료 `perf_runs/task060-s0-2026-12-21/`. 결과는 [TASK-060](../04_implementation/tasks/TASK-060.md) 「S0 결과」.
- **미확인:** 60 s 한계 이분 탐색, SSD file-net 슬롯 보유, 4 KiB 잔여 Gap 원인, 다른 OS(CI 전).

### EV-178 — TASK-060 S1: raw 접수 한도 분리와 파일 묶음의 raw 보유 제한

- **대상:** 브랜치 `feature/task-060-s1-raw-queue-batch`(`95798bef..3b437a05`의 코드, S0 브랜치 위).
- **실패 먼저(1.96.0):** `tc_002_pool` `every_raw_slot_can_be_queued_whatever_the_small_quota`(`round 0, raw record 3: Capacity`)·`a_full_small_quota_and_queued_raw_originals_do_not_refuse_each_other`, `tc_013_facade` `write_batches_never_hold_a_whole_raw_pool`(`1 writers, 1 outputs: writer 0 has no raw slot for record 8`, 20 s 기한) → 고친 뒤 Pass.
- **바꾼 기존 시험:** raw가 small 한도로 거절된다는 전제를 쓰던 5개 — `tc_002_pool` 2개(1개 대체, `profiling` 거절 분류 1개 삭제), `tc_009_telemetry` 1개, `rt-allocation` 2개. 골든 `Plan` 전체 갱신(작성자당 입력 32 B + 작업자 8 B, raw 슬롯당 160 B, raw가 있으면 작성자 × 파일 출력당 16 B). Apple 줄은 계산값이다.
- **검사(18:33~18:58 KST, 1.96.0·1.85.0 각각 CI `contracts` 작업과 같은 단계):** fmt(1.96), feature 조합 23개 행렬·프로토콜·소비자, 외부 소비자, client·CLI·viewer, network-heap, 하네스 시험, Clippy(워크스페이스 all-features·`-p dot-logger` 기본), rustdoc 2종 — 모두 exit 0, 실패 0.
- **Miri(nightly-2026-10-26, CI와 같은 `MIRIFLAGS`·시험 묶음):** exit 0.
- **효과:** [TASK-060](../04_implementation/tasks/TASK-060.md) 「S1 구현」 표, 원자료·스크립트 `perf_runs/task060-s1-2026-12-22/`(20 s × 20회, SSD 쓰기 0).
- **REV-111 조치(`1e1d851d`):** 시험 보강 — `write_batches_never_hold_a_whole_raw_pool` 5개 구성(교차 입력·8/64슬롯·출력 2 × IO 스레드 2), `a_consumed_important_record_frees_no_normal_slot`, `shutdown_does_not_wait_for_the_batch_hold`. 돌연변이 3종(전체 raw 합 한도·Normal 구분 없는 반납·종료 표시 무시) 모두 검출.
- **조치 뒤 재검사(`1e1d851d`, 19:17~19:40 KST):** 위와 같은 단계. 1.85.0 모두 exit 0. 1.96.0은 기능 조합 20번째(`remote,profiling`)에서 기존 시험 `stalled_callers_do_not_delay_the_next_caller` 1건 실패, 나머지 단계 exit 0. 원인은 시험의 대기 조건이 `COMMITTED`를 끝으로 본 경합(S1과 무관) — `APPLIED` 직전에 5 ms 지연을 넣으면 옛 시험은 실패, 고친 시험(`1b423cef`)은 통과. 고친 뒤 1.96.0 기능 조합 23개 exit 0(3분할), 1.85.0은 스위치 시험만 다시 Pass.
- **리뷰:** [REV-111](reviews/REV-111_TASK060_S1_REVIEW.md) Pass(1차 `804aafca`, 2차 `ca29cd17`).
- **미확인:** Windows·macOS(브랜치 CI 전), Apple 골든 값, 60 s 한계, SSD file-net.

### EV-179 — TASK-060 S1b: `Budget::idle_wait` 기본값 500 µs

- **대상:** 브랜치 `feature/task-060-s1b-idle-wait`(S1 브랜치 `44ed1fa8` 위, 코드 `38a8006c`, 주석·CHANGELOG `0cc95ce8`). Human 결정 2026-12-22.
- **근거 측정(이 Linux PC, RT 커널):** 유휴(1건/s) 15 s × 4값 각 1회, file-net 64 KiB 4,000건/s 20 s(tmpfs) — 500 µs 3회 거절 0, 1 ms 3회 65·48·55. 표는 [TASK-060](../04_implementation/tasks/TASK-060.md) 「S1 구현」, 원자료 `perf_runs/task060-s1-2026-12-22/runs.jsonl` 21~29번 줄.
- **검사(19:58~20:19 KST, 1.96.0·1.85.0 각각):** 기능 조합 23개 행렬(3분할)·소비자·client·CLI·viewer·network-heap·하네스 시험·Clippy·rustdoc 2종 모두 exit 0, 실패 0. fmt, Clippy `-p dot-logger` 기본 기능(1.96.0) 0.
- **리뷰:** [REV-112](reviews/REV-112_TASK060_S1B_REVIEW.md) Pass(`e7ae9769`).
- **브랜치 CI:** `51044242946`(`db29374d`, S0·S1·S1b 전체) 19/19 — Windows·macOS·Apple 골든·Miri 포함. macOS 2개는 러너 부족으로 취소돼 재실행.
- **미확인:** Windows·macOS의 실제 수면 길이·유휴 CPU, 60 s 한계, SSD file-net.

### EV-180 — TASK-060 S2: 수신 창 정체(ACK) 수정

- **대상:** 브랜치 `feature/task-060-s2-client-ack`(develop `d4067224` 위). `2e2c4161` client ACK RPC 회수, `5e87ead2` 서버 `event_interval(1)`·vectored write, `c2983bef` 스트림 8프레임 양보, `99ae1556` REV-114 조치.
- **실패 먼저:** `a_finished_ack_rpc_is_observed_while_queued_acks_wait`(5 ms → 0), `a_busy_serving_thread_still_reads_what_arrived`(61턴 뒤 읽음), `an_accepted_connection_writes_several_buffers_at_once`, `a_stream_with_a_backlog_yields_every_few_frames`(21프레임 연속) — 각 수정을 빼면 실패.
- **검사:** `f0a19461`에서 22:49~23:10 KST, 1.96.0·1.85.0 각각 기능 조합 23개 행렬·소비자·client·CLI·viewer·network-heap·하네스·Clippy·rustdoc 2종 모두 exit 0. REV-114 조치 뒤(`99ae1556`)에는 두 Rust 워크스페이스 all-features 시험 각 1,095 Pass·0 실패, fmt·Clippy·rustdoc 2종(1.96.0).
- **효과·한계:** [TASK-060](../04_implementation/tasks/TASK-060.md) 「S2 구현」, 원자료 `perf_runs/task060-s2-2026-12-22/`. 모두 20 s, 네트워크 전용.
- **미확인:** Windows·macOS(브랜치 CI 전), Miri(CI), 60 s 한계, file-net, 목표 속도(73,500건/s)에 남은 Gap 0.2~0.3%의 원인.

### EV-181 — TASK-060 S2b: client 읽기 양보와 목표 속도에 남은 Gap

- **대상:** 브랜치 `feature/task-060-s2b-client-read-yield`(S2 `8b5b5b5d` 위), `ConnectionIo`의 읽기 4회 양보.
- **실패 먼저:** `a_socket_with_a_backlog_lets_the_blocked_on_caller_run` — 양보 없음과 바로 깨우는 양보 모두 「40 reads between two turns of the caller」로 실패, 수정 뒤 통과.
- **검사(2026-12-23 19:21~19:42 KST, `6fb3eb8a`, Linux):** 1.96.0·1.85.0 각각 fmt, 기능 조합 행렬(각 누적 16,101 Pass·0 실패), 외부 소비자, client·CLI·viewer all-features 194 Pass·0 실패, client 기본 feature 없음, network-heap, 워크스페이스 all-features Clippy, rustdoc 2종 모두 exit 0. 표면·프로토콜·soak 스크립트 검사 4종 exit 0. 리뷰: [REV-115](reviews/REV-115_TASK060_S2B_REVIEW.md) Resolved.
- **효과·한계:** [TASK-060](../04_implementation/tasks/TASK-060.md) 「S2b」. 회차마다 흔들림이 커서 한 회 비교로 판정하지 않는다.
- **미확인:** Windows·macOS·Miri(CI 전), file-net, 창 256건의 멈춤 때 CPU를 쓴 프로세스 이름, 윈도우 루프백 TCP가 멈추는 커널 안의 이유와 실제 네트워크에서의 재현, `performance` governor에서의 첫 1초, `ledger` 락 대기의 유실 기여.

### EV-182 — TASK-060 S2c: 수신 창 안내와 하네스 윈도우 지원

- **대상:** 브랜치 `feature/task-060-s2c-window-256`(S2b 위). 제품 동작 변경 없음 — 기본 수신 창은 128칸·8 MiB.
- **시험:** `a_larger_window_admits_what_the_default_refuses` — 기본값은 256칸 요청을 거절하고 `NetworkOutput::window(256, …)`는 받는다.
- **검사(2026-12-23 21:23~21:45 KST, `0c4cfab8`, Linux):** 1.96.0·1.85.0 각각 fmt, 기능 조합 행렬(누적 16,101 Pass·0 실패), 외부 소비자, client·CLI·viewer all-features 195 Pass·0 실패, network-heap, 하네스, Clippy, rustdoc 2종 모두 exit 0. 스크립트 검사 4종 exit 0. 리뷰: [REV-116](reviews/REV-116_TASK060_S2C_REVIEW.md).
- **256칸을 기본으로 했을 때(채택 안 함):** client all-features 시험 2개(`f13_tap_copies_every_record_the_file_holds_after_a_full_retention`·`tap_counts_the_tail_cut_at_shutdown`)가 `StartError::Budget`(필요 87.8·94.9 MB, 예산 64 MiB). 창 256칸의 측정값은 `perf_runs/task060-s2b-2026-12-23/default-window-256.jsonl`.
- **윈도우:** 하네스 네트워크 모드를 윈도우에서 실행, 결과 `perf_runs/task060-windows-2026-12-23/`(PC 한 대, 루프백).
- **미확인:** 안내한 창 크기 계산을 윈도우 20,000건/s 이상에서 재지 않았다. 실제 네트워크 카드.

### EV-183 — TASK-060 S3: 처리량 재측정과 README 표

- **대상:** 브랜치 `feature/task-060-s3-remeasure`. 제품 코드는 develop `9ec5d34b`와 같다(문서·측정 스크립트만 변경).
- **측정(2026-12-23 22:19~23:48 KST, Linux `7.0.0-44-realtime`, `/data/db` 100 GB 쓰기):** [보고서](perf_runs/task060-s3/report.md). 네트워크 전용은 60 s 탐색, 파일 + 네트워크는 20 s 탐색 뒤 60 s 확인. 1차가 도중에 끊겨 4 KiB부터 이어서 쟀다.
- **결과:** README 「Network output throughput」 표. 내부 목표 300 MB/s는 64 KiB·1 MiB 충족, 4 KiB 미달(160 MB/s).
- **머지:** S2b·S2c를 develop `9ec5d34b`로 반영. 브랜치 CI `51337718653` 19/19(macOS 2개는 러너 배정 실패로 취소 뒤 재실행), 머지 결과 트리가 CI 통과 커밋 `d0a6a142`와 같다.
- **미확인:** 64 KiB + 파일의 RT 거절에서 삭제·디렉터리 동기화·쓰던 파일 마감·새 파일 열기 중 무엇이 오래 걸리는지. 각 속도는 60 s 1회(4 KiB 네트워크 전용만 탐색 2회)다. file-net h6의 포화 비교는 상한에 걸려 재지 못했다.

### EV-184 — TASK-060: 네트워크 전용 4시간 시험과 락 줄이기 시제품 비교

- **4시간 시험(2026-12-23 23:48~12-24 03:48 KST, Linux, 제품 코드 develop `9ec5d34b`):** h6 섞음 20,040건/s, 창 128칸, 288,576,000건. Gap·거절·중복·미확인 0, 확인 안 된 기록 최대 14건. [보고서](perf_runs/task060-soak-2026-12-23/report.md).
- **시제품 비교(2026-12-24 03:51~04:09 KST):** 번갈아 10 s, 부하 셋 10회씩과 확인 묶음 둘 10회씩. 64 B는 유실 감소가 재현되고 4 KiB는 재현되지 않았다. 시제품 시험 977 Pass·0 실패. 제품에 넣지 않음. [보고서](perf_runs/task060-lock-2026-12-24/report.md).
- **미확인:** 파일 출력을 함께 켠 장시간 시험, TLS·실제 네트워크의 장시간 시험, 시제품의 여러 구독·64 KiB·60 s 한계.

### EV-185 — TASK-060: 64 KiB + 파일 출력의 RT 거절 원인

- **측정(2026-12-24 05:28 KST, Linux, ext4, develop `c096b41a` + 임시 계측):** 64 KiB 1,525건/s, 38 s × 2회, 쓰기 7.6 GB(Human 「잰다」). [보고서](perf_runs/task060-rotation-2026-12-24/report.md).
- **결과:** 삭제가 있는 파일 교체 14회 모두 `unlink`가 43.0~44.9 ms, 교체마다 거절 31~43건. 삭제가 없는 교체 14회는 전체 3.9~9.2 ms, 거절 0건.
- **미확인:** `unlink` 안의 이유, 다른 파일 시스템·파일 크기, 수정 방법의 효과. 독립 리뷰 전.

### EV-186 — TASK-060 S4 설계 실험: 파일 삭제와 동기화 간격

- **측정(2026-12-24 18:3x KST, Linux, `/data/db` ext4, 쓰기 약 17.7 GB):** [보고서](perf_runs/task060-s4-design-2026-12-24/report.md). 제품 코드는 develop `c096b41a`와 같다.
- **삭제:** 256 MiB 파일을 지우는 37 ~ 38 ms는 거의 전부 마지막 핸들을 닫을 때(페이지 캐시 해제) 든다. 이름만 지우면 0.04 ms 이하. 닫기를 다른 스레드로 넘기면 교체의 삭제 단계가 38 ~ 52 ms → 0.4 ~ 0.6 ms(제품이 아닌 모의 쓰기, 삭제 12번씩).
- **동기화 간격:** 삭제가 없어도 64 KiB 1,525건/s, raw 슬롯 64개에서 `sync_every` 1 s는 2.0% 거절(2회), 100 ms·20 ms는 0건(각 1회).
- **미확인:** 다른 디스크·파일 시스템·OS, 제품에서의 효과, 동기화와 닫기가 겹칠 때. 독립 리뷰 전.

### EV-187 — TASK-060 S4: 삭제한 파일의 닫기를 별도 스레드로

- **구현:** `logger/deleter.rs`(제거자 모듈). 설계와 시험 목록은 [TASK-060](../04_implementation/tasks/TASK-060.md) 「S4 설계」.
- **실패 먼저:** 삭제를 붙잡으면 raw 슬롯이 돌아오지 않는 시험 2개, 디렉터리 동기화 횟수·실패 시험 2개, 여유 공간 시험 2개가 고치기 전에 실패했다. 코드를 하나씩 망가뜨린 20가지를 시험이 모두 잡는다(처음에 2가지를 놓쳐 시험을 더했다). REV-119가 찾은 IO 스레드가 둘 이상일 때의 경합도 실패 시험으로 재현한 뒤 고쳤다.
- **재측정(2026-12-24 19:3x KST, Linux, `/data/db` 7.6 GB):** 64 KiB 1,525건/s, 38 s × 2회 거절 0건(고치기 전 280·268건). 삭제가 있는 교체 47~49 ms → 3~10 ms. [보고서](perf_runs/task060-s4-2026-12-24/report.md).
- **최고 속도(2026-12-24 20:44 KST, 커밋 `b860798d`, `/data/db` 41.9 GB):** 60 s 무손실 1,935건/s(127 MB/s), 다음 단계 2,104건/s는 0.20% 거절. 남은 거절은 삭제가 있는 교체와 없는 교체에서 똑같이 난다. [보고서](perf_runs/task060-s4-max-2026-12-24/report.md).
- **독립 리뷰:** REV-119 Pass(지적 14건 해소).
- **다른 OS(브랜치 CI `51578010868`):** `windows-2025` 6개 작업과 `macos-15`(1.85.0)에서 제거자·종료·강제 종료 시험 통과, 골든 Apple 계산값도 실측과 일치.
- **미확인:** 윈도우·macOS에서 빨라지는지(동작만 확인), 전원 차단, 속도마다 한 번만 쟀다.

### EV-188 — NFR-009 내부 목표(4 KiB 300 MB/s)가 가능한 속도인지

- **측정(2026-12-24 21:3x KST, Linux 루프백, 네트워크 전용):** 301 MB/s 60 s에서 수신 창 512칸·1,024칸 각 3회 모두 첫 0.03 s 뒤의 유실 0. 시작 순간에 최대 953건, 1,024칸 1회는 전 구간 0. [보고서](perf_runs/task060-goal-2026-12-24/report.md).
- **천장:** 실제 전달 최고 384 MB/s. 모든 논리 CPU가 바쁘면 301 MB/s에서 14.6~24.8% 유실.
- **미확인:** 시작 순간 유실의 원인(CPU 클럭 상승만으로 설명되는지). 독립 리뷰 전.

### EV-189 — 기록 하나를 처리하는 비용 줄이기

- **대상:** 브랜치 `feature/record-cost` `96668455`, 비교 기준 `fbd357d9`(코드는 develop `1c4537b7`과 같음). 2026-12-25 01:05~01:08 KST, Linux tmpfs·루프백, 한 번 2~5 s, 전후 번갈아 각 3회. SSD 쓰기 없음. [보고서](perf_runs/record-cost-2026-12-24/report.md).
- **결과(평균):** 256 B 파일 포화 46.4만 → 217.8만 건/s, 거절이 거의 없는 속도 40만(거절 0~1건) → 180만 건/s(거절 3~7건). 4 KiB 네트워크 341 → 784 MB/s, 256 B 네트워크 9.3만 → 41.8만 건/s, 64 KiB 네트워크는 차이 없음. 4 KiB 301 MB/s(창 512칸) 유실 426~494건 → 3회 모두 0.
- **원인:** 기록마다 여유 공간 조회(IO 스레드의 59%), 기록마다 소켓 쓰기(서버 스레드의 57%), 창 전체 훑기(네트워크 스레드의 44%), host와 IO 스레드의 할당기 잠금 경합.
- **검사:** 로컬 시험 dot-logger 763개, clippy, Miri(routing) 통과. 새 시험은 코드를 망가뜨려 잡는지 확인했다. 나머지 크레이트 241개, rustdoc, Rust 1.85(라이브러리·보관 시험)도 통과했다.
- **독립 리뷰:** [REV-120](reviews/REV-120_RECORD_COST_REVIEW.md).
- **macOS·Windows(CI `51633148892`):** Linux·Windows는 모두 통과했다. macOS는 `tc_004_storage` 5개가 시험의 고정 예산에서 88 B 모자라 실패했다(이 변경의 잠금이 macOS에서 64 B 더 크다). 시험의 쓰기 버퍼를 1,024 → 512 B로 줄였다. macOS 잠금 크기를 흉내 낸 Linux 실행에서 같은 5개가 재현되고 고친 뒤 통과한다. 뒤에 가려진 실패는 찾지 못했다. 필요 메모리 골든의 Apple 값은 이전 값과 같은 차이로 맞는다.
- **다음 CI(`51649223902`, `32baa152`):** macOS 1.85·1.96 통과. Linux 1.96에서 `a_network_only_logger_runs_and_closes_without_files`가 실패했다. 상태 조회가 쓰는 쪽과 세 번 겹치면 이전 값을 `stale`로 주는데(계약), 시험이 `stale`을 보지 않고 L1과 L2의 합을 단언했다. 같은 자리 세 곳을 고쳤다(`tc_015_network_output`, 클라이언트 `tc_015_network`의 `until`, `logger::tests`). 조회 세 번 중 두 번을 `stale`로 만든 임시 사본에서 고치기 전 9개 실패, 고친 뒤 모두 통과. 실패 때의 조회는 `stale: true`였다.
- **리뷰에서 찾은 같은 계열(RV-510~513, `7030d326`):** 기록을 링에 넣은 뒤에 세고 있어서, `stale`이 아닌 조회에서도 합이 1건 어긋날 수 있었다(이전부터 있던 순서). 넣기 전에 세도록 고치고 시험을 더했다. 손실 파일의 실패 표시도 손실을 센 뒤에 올린다. 남은 시험 두 곳(`network-heap`, `tc_015_wire_compat`)도 새 값을 기다린다. 로컬 contracts 전체(1.96·1.85) 통과. Miri에서는 EV-190의 새 시험 2개가 완료 이력 보관(실제 시계 60 s)을 넘겨 실패해, 시험의 보관 시간을 늘리고 Miri의 창을 64칸으로 줄였다(`control::tests` 시드 8개 통과).
- **SSD와 5분 실행:** EV-191.

### EV-190 — 자리가 있는데 거절되던 기록

- **대상:** 브랜치 `feature/sync-mark-collision`. 약 33만 건/s 위에서 가끔 1건씩 `Capacity`로 거절됐다(tmpfs 100만 건/s 300 s에서 3억 건 중 152건, 이전 코드에도 있음).
- **원인:** 동기화 뒤 기록마다 `Synced`를 적는 훑기가 생산자가 다음에 쓸 칸을 잡고 있었다. 자리별 계수를 넣은 임시 빌드에서 거절은 모두 이 자리였고, 동기화 주기 1 s · 100 ms · 20 ms에서 1 · 16, 34 · 64건으로 주기를 따라간다. [보고서](perf_runs/record-cost-ssd-2026-12-25/report.md).
- **고침:** 훑는 시작점을 생산자가 곧 쓸 칸과 중요 기록 예약만큼의 칸을 건너뛴 곳으로 옮겼다(`Completion::sweep_start`). 실시간 경로와 메모리 순서는 그대로다. 같은 조건에서 100 ms 0, 0 · 20 ms 0건, 최종 코드로 다시 세어도 180만·100만 건/s 모두 0건.
- **시험:** `marking_synced_records_never_refuses_a_writer_that_keeps_writing`·`marking_resumes_where_a_busy_record_stopped_it` — 칸을 잡고 있는 동안 실제로 쓴다(예약 0·2칸, 생산자 1·2, 창 256·16칸, 멈췄다 잇기). 고치기 전 순서, 예약을 건너뛰지 않은 첫 고침, 작은 창의 여유 없음, 시작점 다시 읽기, 멈춘 기록 건너뛰기로 망가뜨리면 모두 실패한다.
- **검사:** CI contracts 단계를 로컬에서 1.96·1.85로 모두 통과(기능 조합 시험, 클라이언트·CLI·뷰어, 힙, clippy, rustdoc, 외부 소비자), Miri(seed 8개) 통과. 필요 메모리는 그대로다(골든 시험).
- **남는 것:** host가 훑는 중에 멈춰 생산자가 따라잡거나, 훑는 동안 생산자가 건너뛴 칸(예약 + 창의 1/256)만큼도 나아가지 못하면 부딪칠 수 있다. 거절은 host가 그 칸을 놓을 때까지 이어질 수 있고 모두 센다.

### EV-191 — 기록 비용 줄이기의 SSD·5분·README 확인

- **대상:** `96668455`(EV-189와 같은 코드). [SSD와 5분](perf_runs/record-cost-ssd-2026-12-25/report.md), [README 표](perf_runs/record-cost-readme-2026-12-25/report.md).
- **SSD(각 3회 평균):** 256 B 포화 38.5만 → 111.4만 건/s, h6 포화 34.9만 → 87.2만 건/s.
- **5분:** 파일 + 네트워크 10만 건/s에서 거절·유실 0. 파일 100만 건/s에서 메모리가 늘지 않음, 거절 152건(EV-190).
- **README:** 기본 창의 무손실 최고 속도는 대체로 그대로(4 KiB 147 MB/s). 창 512칸이면 4 KiB 332 MB/s, 256 B 168,750건/s. NFR-009는 기본 창에서 미달, 512칸에서 충족.
- **미확인:** README의 파일과 함께 쓰는 열은 256 B·4 KiB·64 KiB 모두 이전 값이다(256 B는 다시 쟀지만 51,562건/s에서 25건을 잃었고, 다음 실행은 쓰기 상한에 끊겼다). SSD에서 5분 이상은 재지 않았다.

### EV-192 — SSD에서 처리량이 절반으로 떨어지는 원인

- **대상:** develop `f9ce5a65`, TASK-061 S1. [보고서](perf_runs/task061-ssd-2026-12-25/report.md).
- **원인:** 파일 스레드가 `fsync`를 기다린다(2 s 중 0.78 s). 동기화를 다른 스레드에서 하는 시제품은 같은 양을 동기화하고도 106.7만 → 171.8만 건/s(3회 평균). 동기화를 아예 안 하면 175.3만, tmpfs는 203.0만.
- **아닌 것:** 동기화 주기(100 ms → 10 s)와 파일 교체 횟수(상한 16,384 → 1,048,576건)는 3 ~ 8%만 바꾼다.
- **미확인:** 64 KiB 섞음, 긴 실행, 다른 디스크. 시제품은 완료를 미리 알리므로 제품에 넣을 수 없다. 독립 리뷰 전.

### EV-193 — 다 쓴 파일의 동기화를 파일 스레드 밖으로

- **대상:** 브랜치 `feature/task-061-ssd-cause`, `1caebe9a`(쓰는 중인 파일을 1 MiB마다 미리 동기화)와 `bd1e566a`(다 쓴 파일의 동기화 · 이름 바꾸기를 삭제 스레드로). Linux에서 `ring` 출력이 있는 로거의 모든 파일 출력에 적용된다. 새 스레드와 메모리 예산 변경은 없다.
- **지키는 것:** 주기 동기화는 그 시점까지의 파일이 모두 내구해진 것을 파일 스레드가 확인한 뒤에만 `Synced`로 알린다. 넘긴 파일은 4개 · 64 MiB까지이고, 삭제하지 않으며, 실패하면 로그가 멈춘다. 기다려야 하는데 보조 스레드가 시작하지 않았으면 파일 스레드가 도로 가져와 한다. 미리 하는 동기화는 따로 연 파일 기술자를 쓴다(Linux는 쓰기 오류를 열린 파일마다 한 번 알린다).
- **효과(SSD, 2 s):** 256 B 포화 106.0만 → 163.0만 건/s(각 3회 평균), h6 100.2만 건/s에서 거절 33만 → 0건. [보고서](perf_runs/task061-ssd-2026-12-25/report.md).
- **시험:** `tc_005_retention`에 4개(기다리는 조건, 저장 안 된 파일을 지우지 않음, 실패, 장벽 4가지 경우)와 기존 시험의 경우 1개, `deleter`에 4개. REV-122 뒤에 `deleter` 5개, facade 1개, `retention` 1개를 더했다. 보장을 깨는 변형 18개를 모두 잡는다([mutants.py](perf_runs/task061-ssd-2026-12-25/mutants.py) · [결과](perf_runs/task061-ssd-2026-12-25/mutants.txt)).
- **검사:** 라이브러리 281개와 `tc_005_retention` 31개, clippy 통과. CI contracts와 같은 전체 로컬 검사 26항목 통과(`bd1e566a`, 리뷰 처리 뒤 `8cb6b948`에서 다시 26항목 통과, Rust 1.96.0 · 1.85.0, 기능 조합 시험과 시드 8개 Miri 포함). 파일을 실제로 쓰는 시험은 Miri에서 제외된다.
- **강제 종료 뒤 복구(2026-12-25, SSD, [crash.py](perf_runs/task061-ssd-2026-12-25/crash/crash.py) · [결과](perf_runs/task061-ssd-2026-12-25/crash/runs.jsonl)):** `fsync`를 0.4초 늦춘 `SIGKILL` 3회는 닫힌 파일 1개와 `.active` 2개, 늦추지 않은 3회는 `.active` 1개가 남았다. 모두 CLI `recover`로 살렸고, 닫힌 파일과 이은 기록 번호에 빈칸이 없다. 늦추지 않은 3회 중 1회는 마지막 chunk를 쓰던 중이라 `InvalidRecord`(종료 코드 3)로 끝났으며 그 앞까지는 모두 복구됐다(이 변경과 무관한 기존 동작). 앞 파일의 한 바이트를 망가뜨리면 거기서 멈추고 뒤 파일은 따로 복구된다. `.active` 5개의 복구는 [REV-122](reviews/REV-122_PUBLISH_THREAD_REVIEW.md)가 확인했다.
- **리뷰:** [REV-122](reviews/REV-122_PUBLISH_THREAD_REVIEW.md) Pass(`2827adf1`).
- **CI:** 브랜치 `51706087563`(`3b587db7`) 19/19. macOS 1.85는 러너 배정 실패로 한 번 다시 돌렸다.
- **미확인:** 긴 실행, 실제 정전.

<a id="ev-194"></a>
### EV-194 — v0.2.0 릴리즈 커밋 CI·태그·태그 소비자(TASK-059)

- **릴리즈 커밋(`22cb299c`, main, run `51753236489`):** **19/19 Pass**(2026-12-25 19:37 KST). 첫 실행은 `contracts (macos-15, 1.85.0, 0)`이 러너를 받지 못해 취소됐고, 그 작업만 다시 돌렸다. 나머지 18개는 첫 실행의 결과다. `release/0.2.0` CI `51730319062`(`0de9b61f`)는 macOS 두 작업이 러너를 받지 못해 취소된 채로 두고 main에서 확인했다(Human 「먼저 main에 합치기」).
- **태그·pre-release:** 주석 태그 `v0.2.0`(태그 객체 `2224bf72`, 커밋 `22cb299c` — CI를 통과한 커밋 그대로), [GitHub pre-release](https://github.com/lim8603/dot-logger/releases/tag/v0.2.0), 본문 = CHANGELOG `[0.2.0]` 절. Human 「정리하고, 릴리즈하자」(2026-12-25).
- **태그 소비자:** 저장소 밖 임시 프로젝트(edition 2024, lock 없음)가 `dot-logger = { git = …, tag = "v0.2.0", default-features = false }`로 `tests/api-consumer`를 Linux의 Rust 1.96.0과 1.85.0에서 `run`·`run --features remote` 모두 통과(lock 출처 `?tag=v0.2.0#22cb299c`, `dot-logger`·`dot-logger-mcap` 0.2.0). 임시 폴더는 지웠다.
- **범위:** 성능·장시간은 새로 재지 않았다.

<a id="ev-195"></a>
### EV-195 — 조회 · 재생 묶어 읽기와 네트워크 조각 맞추기(TASK-062 S4)

- **대상:** `feature/task-062-s4` `3477ea66`. 파일 형식 · 프로토콜 · 저장 보장 · 예약 메모리는 그대로다.
- **효과:** 이미 연 파일의 전체 조회가 메모리 디스크에서 1.9~9배, SSD(캐시 비움)에서 1.8~3.7배(본문 해시 같음). 여는 것까지 합치면 1.4~3.4배다. 1 ms 범위 조회와 여는 시간은 거의 그대로다. 루프백 4 KiB 최대 속도 +40%(창 512) · +10~17%(기본 창). 기록 속도는 바뀌지 않는다. 재생 호출의 p99는 최대 1.7 → 8.6 µs로 늘 수 있다. [보고서](perf_runs/task062-s4-2026-12-25/report.md).
- **한도:** 한 번에 읽는 양은 64 KiB, 남은 `read_bytes`, 파일 고정의 남은 한도를 넘지 않는다. blob으로 줄 본문은 미리 읽지 않는다.
- **시험:** `query::window` 6개, `reading_ahead_stays_within_the_allowance_and_skips_blobs`, `reading_ahead_stays_within_the_pin_of_its_file`, `a_backlog_leaves_in_whole_http2_frames`, 스트림당 메모리 상한 시험을 새 조각 크기로 엄격하게.
- **리뷰:** [REV-126](reviews/REV-126_TASK062_S4_REVIEW.md) 최초 Conditional(P2 3 · P3 2) → 1차 재확인 Pass.
- **CI:** 브랜치 `51806786991`(`f0b8383c`) 19/19. macOS 작업은 러너를 받지 못해 여러 번 다시 돌렸다.
- **미확인:** 실제 네트워크, TLS, 긴 실행.

<a id="ev-196"></a>
### EV-196 — 성능 공개 측정(TASK-062 S6)

- **대상:** develop `2a258622`, 계측을 끈 바이너리. [계획](perf_runs/task062-s6-2026-12-26/plan.md)은 재기 전에 [REV-127](reviews/REV-127_TASK062_S6_PLAN_REVIEW.md) Pass. 2026-12-26 05:23 ~ 06:34 KST, SSD 쓰기 89 GB.
- **비교(SSD, 100 ms마다 동기화, 256 B, 5회 중앙값):** dot-logger 179만 건/s로 8개 가운데 여섯째다(NanoLog 304만, Quill 249만, rosbag2 저장부 243만 · 208만, fmtlog 223만, spdlog 167만, tracing 87만). 기록당 CPU 1,414 ns는 tracing 다음으로 많다. 호출 중앙값 230 ns, p99 371 ns. 유실은 모두 0.
- **네트워크 무손실:** 4 KiB 41,400건/s(기본 창) · 76,950건/s(창 512, 315 MB/s), 256 B 159,600건/s(창 512). **256 B 기본 창은 59,130 ~ 45,754건/s의 여섯 속도 가운데 세 번 연달아 통과한 것이 없다**(10회 중 6회에서 25 ~ 63건 유실).
- **조회:** 전체 조회 94 ~ 540 ns(메모리), 284 ~ 683 ns(SSD, 256 B). 여는 데 220 ~ 419 ns가 따로 든다.
- **계획과 달라진 것:** SSD 상한을 42 · 75 GB로 늘렸다(Human). 파일과 함께 쓰는 64 KiB 칸은 상한에서 멈춰 다음 단계(2,431건/s)부터 이어서 쟀고 바로 통과했다(`resume.py`). 다시 잰 단계는 없다. 측정 밖의 CPU가 0.5코어를 넘은 표본은 비교 단계의 rosbag2 실행 중 7개와 무손실 단계의 떨어진 2개다.
- **공개:** `docs/performance.md`(영문), README 요약. 리뷰와 Human 확인 전.
- **미확인:** 실제 네트워크, TLS, 긴 실행, 여러 생산자의 비교, 다른 PC.

<a id="ev-197"></a>
### EV-197 — 성능 공개 측정을 다시(TASK-062 S6)

- **대상:** `87ba7d7d`(TASK-065 S7까지), 계측을 끈 바이너리. [계획](perf_runs/task062-s6-2026-12-29/plan.md)은 재기 전에 [REV-143](reviews/REV-143_S7_CI_AND_S6_PLAN_REVIEW.md) Pass. 2026-12-29 06:07 ~ 07:18 KST, SSD 쓰기 100 GB. 로거의 CPU는 같은 날의 [TASK-066 측정](perf_runs/task066-2026-12-29/verdict.md)이다. 공개 문서는 EV-196 대신 이것을 쓴다.
- **비교(256 B, SSD, 100 ms마다 동기화):** 최대 231만 건/s로 여덟 가운데 넷째(EV-196 179만), 호출 중앙값 100 ns · p99 150 ns · 가장 긴 호출 10 µs. 50만 건/s에서 한 건 2,868 · 2,874사이클(rosbag2 저장부 2,356 · 2,352, Quill 2,025). 유실 0.
- **네트워크 무손실:** 4 KiB 42,365건/s(기본 창) · 66,913건/s(창 512), 256 B 174,363건/s(창 512), 64 KiB 14,599건/s. 256 B 기본 창은 89,929 ~ 69,585건/s의 여섯 속도 가운데 세 번 연달아 통과한 것이 없다.
- **조회의 저하를 찾았다:** 여덟 스레드가 쓴 파일의 전체 조회가 SSD에서 531 → 1,469 ns, 메모리에서 354 → 703 ns. 파일에 바로 쓰는 경로(TASK-065 S4)의 배치 때문이다([메모](perf_runs/task062-s6-2026-12-29/notes.md)).
- **미확인:** 실제 네트워크, TLS, 긴 실행, 여러 생산자의 로거 비교, 큰 기록의 비교, 다른 PC.

<a id="ev-198"></a>
### EV-198 — v0.3.0 릴리즈 커밋 CI · 태그 · 태그 소비자(TASK-071)

- **릴리즈 브랜치(`release/0.3.0` `ff0cb763`):** Linux · Windows `52520055312` 15/15, macOS `52520060882` 통과(두 Rust의 시험, 세 OS가 쓴 파일을 세 OS에서 읽기). macOS는 2026-12-29 21:25 ~ 12-30 01:47에 러너를 받지 못해 취소된 작업만 다시 돌렸다. 시험이 실패한 적은 없다.
- **릴리즈 커밋(main `2c9afc82`):** `52567624466` 15/15(Linux · Windows, 2026-12-30). `ff0cb763`과 다른 것은 `.cowork` 문서뿐이다.
- **태그 · pre-release:** 주석 태그 `v0.3.0`(태그 객체 `7d361ead`, 커밋 `2c9afc82`), [GitHub pre-release](https://github.com/lim8603/dot-logger/releases/tag/v0.3.0) 2026-12-30 02:39 KST. 본문은 CHANGELOG `[0.3.0]` 절이고 링크만 태그의 주소로 바꿨다. Human 「응, main CI 통과하면 공개까지 이어서 해줘」(2026-12-29).
- **태그 소비자:** 저장소 밖의 새 프로젝트(lock 없음)가 `tag = "v0.3.0", default-features = false`로 `tests/api-consumer`를 Linux의 Rust 1.96.0과 1.85.0에서, `remote` 끔 · 켬 모두 `run` 통과(lock 출처 `?tag=v0.3.0#2c9afc82`).
- **v0.2.0과의 비교와 호환:** [기록](perf_runs/task071-2026-12-29/notes.md).
- **미확인:** 24시간 · 4시간 혼합 · 장애 주입은 다시 하지 않았다(이월 T8).
