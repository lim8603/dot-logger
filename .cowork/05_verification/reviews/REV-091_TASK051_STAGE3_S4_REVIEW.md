# REV-091 — TASK-051 단계 3 S4 마감 독립 리뷰

| 항목 | 내용 |
|---|---|
| 일자 / 리뷰어 | 2026-12-04 / Codex |
| 대상 | [요청서](REV-091_REQUEST.md), 로컬 `main` 기준 `git diff 272083e..7a18e0b`, S4 구현 `c2a6b55`, [API §25.3](../../03_design_artifacts/interface_contract.md#253-설정-타입옵션-파일-task-051-단계-3), [ADR-018](../../03_design_artifacts/adrs/ADR-018_config_file_and_merge.md), [EV-158](../verification_evidence.md#ev-158) |
| 종합 판정 | 최초·1차 재확인 **Conditional**, 2차 재확인 **Pass** (`6e2f22d..0769670`) |
| 상태 | **Closed**(2026-12-04, 개발 세션 수락 — 2026-10-31 위임에 따라, RV-332~335 4건 조치 확인, 2차 재확인 Pass) |

## 1. 요약정리 (최초 리뷰)

**P1 0건, P2 1건, P3 3건.** 번들 파일과 외부 TOML로 파일 출력이 동작하고 공개 표면은 47/60이다. 인자 없는 예시가 기존 임시 디렉터리를 덮어쓰고 삭제할 수 있다. 오류 우선순위와 위치 유무, 혼합 실행 준비, 코드와 파일을 섞을 때의 출력 선택 규칙을 문서에 보완한다.

| 확인 | 결과 |
|---|---|
| 예시 파일·경로 | TOML의 채널·writer 이름이 예시의 등록과 일치한다. `logs` 사전 준비가 README와 번들 TOML에 명시되어 RV-331 조치를 충족한다. Linux에서 인자 없는 기본 실행은 정상 종료 후 임시 디렉터리를 삭제했고, 공백이 든 상대 TOML 경로를 명시하면 TOML 옆 `logs`에 `.mcap`이 생겼다. 기존 경로 충돌과 준비 실패도 각각 재현했다(RV-332). `args_os()`와 `PathBuf::join`은 플랫폼 경로 타입을 사용한다. |
| 네트워크·비밀 | 네트워크 표와 채널 선택을 해제한 복사본은 `config-file` 단독에서 `Unsupported`(28행 8열), `remote,config-file`과 합성 환경 변수에서는 종료 코드 0이었다. 같은 빌드에서 변수를 빼면 `SecretUnavailable`(30행 13열)이 나왔다. 설정 로드 진단에 예시가 TOML 경로를 붙였고 라이브러리 메시지에는 원문·값·변수 이름이 없었다. S3 시험으로 혼합 구성의 네트워크 관측 회계도 재확인했다. |
| rustdoc·공개 표면 | `from_toml_str` doctest가 유효한 TOML을 읽고 `UnknownKey` 2행 1열을 단언한다. Rust 1.96.0의 `--all-features`와 1.85.0의 `config-file`에서 각 1개 통과했다. 동작 코드나 공개 항목 이름 변경은 없으며 통합 표면 가드는 47/60, README 레시피 블록 1개로 통과했다. Rust 1.85.0 `config-file` rustdoc `-D warnings`도 통과했다. |
| CI 설정·비용 | `cargo run --locked`가 feature 조합 시험·정리 뒤 마지막 shard에서 한 번 실행된다. Linux·macOS는 `0/1`, Windows는 `2/3`이며 각 OS에서 Rust 1.85.0·1.96.0으로 실행된다. 앞선 `cargo clean -p dot-logger` 때문에 패키지는 필요한 만큼 재빌드되고 의존성 캐시는 재사용된다. 23개 조합 각각에 실행을 추가하지 않는다. [행렬 스크립트](../../../scripts/check-feature-matrix.py#L47), [CI](../../../.github/workflows/ci.yml#L24) |
| 독립 시험 | Linux에서 격리 `CARGO_TARGET_DIR`로 두 Rust의 기본 예시와 위 doctest를 실행했다. 1.96.0의 `remote,config-file`에서 `tc_015_config_file` 28개, `tc_015_config_accept` 4개 및 예시 Clippy(`-D warnings`)가 통과했다. `cargo fmt --all --check`와 기준 diff의 `git diff --check`도 통과했다. 통합 표면 가드는 기존 코드 위치의 rustdoc 중복 링크 경고를 출력했다. 양쪽 Rust의 워크스페이스 전체 회귀는 EV-158 기록을 확인했다. macOS·Windows와 CI 행렬 전체는 직접 실행하지 않았다. |

## 2. 파일 변경표

| 구분 | 파일 | 내용 |
|---|---|---|
| 생성 | 이 리뷰 문서 | 최초 판정과 지적 |
| 수정 | [project_state.md](../../06_evolution/project_state.md) | REV-091 Open 등록 |
| 검토 | [config_file.rs](../../../examples/config_file.rs), [logger.toml](../../../examples/config/logger.toml), [Cargo.toml](../../../crates/dot-logger/Cargo.toml#L104) | 파일 기반 예시, 번들 설정과 feature 조건 |
| 검토 | [config_file.rs rustdoc](../../../crates/dot-logger/src/logger/config_file.rs#L187), [README.md](../../../README.md#option-files), [CHANGELOG.md](../../../CHANGELOG.md#L85) | 스키마 오류·doctest, 병합·실행 안내, 변경 기록 |
| 검토 | [check-feature-matrix.py](../../../scripts/check-feature-matrix.py#L81) | 번들 설정 예시 실행 |
| 검토 | [TASK-051](../../04_implementation/tasks/TASK-051.md), [EV-155~158](../verification_evidence.md#ev-155), [요청서](REV-091_REQUEST.md) | S4 범위와 검증 근거 |

## 3. 클래스(타입) 변경표

| 대상 diff | 파일 | 타입 | 역할 |
|---|---|---|---|
| 추가 | `examples/config_file.rs` | `Pose` | `robot/pose` 예시의 8바이트 레코드 |

## 4. 리뷰 포인트

| ID | 중요도 | 위치·계약 | 문제 | 처리 제안 | 처리담당 판정 | 상태 |
|---|---|---|---|---|---|---|
| RV-332 | P2 | [임시 경로 생성·삭제](../../../examples/config_file.rs#L31) | PID 경로가 이미 있으면 기존 파일을 덮어쓰고 디렉터리 전체를 삭제한다. 준비 실패는 정리를 건너뛴다 | 새로 만든 경로의 소유권을 확보하고 준비·실행의 실패 경로에도 정리를 적용한다 | 수용 · 조치 확인 | Resolved |
| RV-333 | P3 | [README 오류](../../../README.md#L239), [CHANGELOG 오류](../../../CHANGELOG.md#L91), [모듈 rustdoc](../../../crates/dot-logger/src/logger/config_file.rs#L6) | 사용자 문서가 문서상 첫 오류와 줄·열을 일반 보장처럼 설명한다. 모듈 rustdoc도 잘못되거나 지원되지 않는 `kind`의 검사 범위를 생략한다 | 단계와 스키마 단계의 예외, 위치가 있는 조건을 명시한다 | 수용 · 조치 확인 | Resolved |
| RV-334 | P3 | [네트워크 블록](../../../examples/config/logger.toml#L22), [README 실행 명령](../../../README.md#L243) | 기본 실행 명령에서 혼합으로 바꾸는 절차에 채널 선택과 토큰 참조 준비가 빠져 있다 | 외부 TOML을 인자로 넘기는 혼합 실행 예에 필요한 feature·채널 선택·토큰 준비를 함께 쓴다 | 수용 · 조치 확인 | Resolved |
| RV-335 | P3 | [README 병합](../../../README.md#L227), [설정 rustdoc](../../../crates/dot-logger/src/logger/config.rs#L23) | 기존 코드에 옵션 파일을 추가할 때 출력 교체 뒤의 숫자 선택 거절과 출력 없는 구성의 동작을 알기 어렵다 | 유지·추가·교체를 명시하고, 교체 후 최종 선택은 이름으로 지정하도록 안내한다 | 수용 · 조치 확인 | Resolved |

### RV-332 — 임시 경로가 충돌하면 기존 파일까지 삭제한다

**[리뷰어]** 인자가 없으면 예시는 `temp_dir()/dot-logger-config-file-<pid>`를 계산한다. `create_dir_all`은 그 위치에 디렉터리가 있으면 재사용한다. 이어 `fs::write`가 `logger.toml`을 덮어쓰고 `remove_dir_all`이 전체 트리를 삭제한다. Linux에서 격리 `TMPDIR`에 예시가 사용할 PID 이름과 표식 파일을 미리 만든 뒤 실행했다. 종료 코드 0과 함께 표식 파일과 상위 디렉터리가 사라졌다. 같은 방법으로 `logger.toml` 자리에 디렉터리를 두면 쓰기가 `IsADirectory`로 실패해 새로 생성한 `logs`가 남았다. [예시 준비와 정리](../../../examples/config_file.rs#L31)

충돌이 없는 새 디렉터리를 원자적으로 만들고, 생성 직후 정리 가드를 두어 예시가 소유한 디렉터리만 지운다. 실패 경로에서도 준비한 파일을 정리하고, 종료 지연으로 디렉터리를 계속 쓰는 경우에는 정리 시점과 실패를 명시적으로 처리한다. 현재 예시는 삭제 오류를 버린다. [종료 대기 계약](../../../crates/dot-logger/src/logger/mod.rs#L561)

### RV-333 — 오류 순서와 줄·열의 보장 범위가 다르다

**[리뷰어]** README와 CHANGELOG는 오류가 문서에서 처음인 문제이며 줄·열을 갖는다고 읽힌다. 실제로는 읽기 → 디코딩·파싱 → 스키마 → 비밀 읽기 순이다. 스키마 단계에서 위치를 비교하되 잘못된 버전이 우선하며, 출력·토큰 표의 금지 키는 그 표 안에서 우선한다. 틀렸거나 미지원인 `kind`의 표에서는 공통 키 `name`만 함께 검사한다. 누락 키는 표 시작, 비밀 읽기 오류는 실패한 참조 키를 가리킨다. Linux에서 `unknown = 0`을 1행, `version = 2`를 2행에 둔 TOML은 `Version at line 2, column 11`을 반환했다. 없는 파일은 줄·열 없이 `Io(NotFound)`였다. [API §25.3](../../03_design_artifacts/interface_contract.md#L1660), [읽기 오류 구현](../../../crates/dot-logger/src/logger/config_file.rs#L145), [로더 순서](../../../crates/dot-logger/src/logger/config_file.rs#L222)

README와 CHANGELOG에서 위치는 알 수 있을 때 제시한다고 쓰고, 문서 순서 비교를 스키마 단계에 한정해 예외를 안내한다. 모듈 rustdoc의 모든 키를 검사한다는 설명에 `kind` 예외를 반영한다. doctest의 단일 `UnknownKey` 기대 위치는 구현과 일치한다. [README](../../../README.md#L239), [CHANGELOG](../../../CHANGELOG.md#L91), [rustdoc](../../../crates/dot-logger/src/logger/config_file.rs#L6)

### RV-334 — 혼합 예시에 토픽 라우팅과 토큰 준비를 같이 안내해야 한다

**[리뷰어]** 네트워크 표만 켜면 파일 출력이 있는 한 선택을 생략한 `robot/pose`는 디스크로만 간다. 같은 파일의 `outputs = ["disk", "net"]`도 켜야 한다. `tokens` 줄까지 켜면 `ROBOT_LOGGER_TOKEN`을 제공해야 하며, Linux에서 변수를 빼고 실행했을 때 `SecretUnavailable`을 확인했다. README의 무인자 명령은 `config-file` 단독이라 네트워크 출력이 든 문서에서는 `Unsupported`가 된다. [번들 설정](../../../examples/config/logger.toml#L22), [출력 선택 계약](../../../crates/dot-logger/src/logger/mod.rs#L695), [README](../../../README.md#L243)

수정한 TOML을 인자로 넘기고 `--features remote,config-file`로 실행하는 예를 보여 준다. `logs`를 TOML 옆에 만들고 채널 선택을 켜는 절차와, 토큰 줄을 사용할 때는 환경 변수에 유효한 값을 준비한다는 조건을 한곳에 적는다.

### RV-335 — 출력 교체 뒤 최종 채널 선택은 이름이어야 한다

**[리뷰어]** 새 README는 `config()`를 코드와 섞는 방식을 소개하지만, 기존 코드가 `ChannelOptions::outputs(&[0])`을 쓰면 파일이 출력 목록을 교체한 뒤 최종 선택에 숫자 인덱스가 남아 `InvalidOutputs`를 받는다. 같은 채널을 파일에서 이름으로 다시 선택하면 유효하다. 출력 없는 구성은 현재 목록을 유지하며 교체 뒤의 코드 선언은 목록 끝에 추가된다. 문서에 이 세 가지 동작과 이름으로 지정하는 방법을 명시하면 기존 앱에 옵션 파일을 붙일 때의 동작을 예측할 수 있다. [README 병합](../../../README.md#L227), [공개 설정 rustdoc](../../../crates/dot-logger/src/logger/config.rs#L23), [API §25.3 출력 병합](../../03_design_artifacts/interface_contract.md#L1651)

### 처리담당 (개발 세션)

| ID | 판정 | 조치 | 검증 근거 |
|---|---|---|---|
| RV-332 | 수용 | `Demo` 가드: `create_dir`로 새 디렉터리만 만든다(이미 있으면 PID·시각·순번을 바꿔 다시, 기존 경로 재사용·삭제 없음). 만든 직후부터 모든 반환에서 그 디렉터리만 지우고 삭제 실패를 알린다. `Incomplete`면 `pending.wait(30 s)`로 끝을 기다리고, 그래도 끝나지 않거나 종료 오류면 지우지 않고 경로를 알린다 | `9a4e76c`. 격리 `TMPDIR`에 표식 파일을 둔 실행 → 종료 0·표식만 남음, 쓰기 불가 `TMPDIR` → 실패·잔여 0, 기본 실행 잔여 0(1.96.0·1.85.0) |
| RV-333 | 수용 | README·CHANGELOG·모듈 rustdoc: 단계(읽기 `Io`·`TooLarge` 위치 없음 → 파싱 → 스키마 → 비밀), 위치는 알 때만, 스키마 단계의 문서 순서와 예외(`version`, 표 안 금지 키, 빠진 키는 표 시작, 틀린·미지원 `kind`는 `name`만, 비밀 오류는 참조 키) | `9a4e76c` |
| RV-334 | 수용 | `logger.toml` 주석과 README에 파일 + 네트워크 절차: 복사·`logs` 생성, 네트워크 블록과 채널 `outputs` 줄 해제(없으면 파일 출력만), `tokens`를 두면 `ROBOT_LOGGER_TOKEN`(16~256 printable ASCII), `--features remote,config-file -- path` | `9a4e76c`. 절차대로 만든 파일: 토큰 없음 `SecretUnavailable at line 37, column 13`, 토큰 있음 종료 0 |
| RV-335 | 수용 | README 「Outputs and existing code」: 출력 없는 구성은 목록 유지, 교체 뒤 코드 선언은 뒤에 추가, 교체 뒤 최종 선택은 이름이어야 하고 남은 `outputs(&[0])`은 `InvalidOutputs`(파일이나 코드에서 이름으로 다시 선택하면 유효) | `9a4e76c` |

**검사(개발 세션, 2026-12-04):** Clippy `-D warnings`(워크스페이스 all-features `--all-targets`, `config-file` 예시 — 1.96.0·1.85.0) 경고 0, rustdoc `-D warnings` 0, doctest Pass, fmt, 통합 표면 47/60·NFR-008 Pass. 제품 코드 변경 없음(rustdoc 문장만)이라 전체 회귀는 EV-158(913 Pass)을 유지한다. 재확인 요청.

## 5. 1차 재확인 (2026-12-04)

**Conditional.** `af10b4b..6d49bf8`에서 RV-332·334·335 조치를 확인했다. RV-333은 문서와 로더가 일치하지 않는 경우 한 건이 남았다. 신규 0건, 잔여 **P1 0건 · P2 0건 · P3 1건**이다.

| ID | 판정 | 재확인 근거 |
|---|---|---|
| RV-332 | 조치 확인 | `create_dir` 성공 직후부터 정리 가드가 소유권을 갖고, `AlreadyExists`인 후보는 재사용하지 않는다. 두 Rust의 무인자 실행에서 기존 PID 경로의 표식은 보존하고 새 경로는 정리했다. 쓰기 불가 `TMPDIR`의 생성 실패 및 경로 길이 제한으로 TOML 쓰기에 실패한 경우 모두 새 잔여 경로가 없었다. 코드 대조에서 `Incomplete`이면 30초를 추가로 기다리며, 대기 오류 시 경로를 남겨 알리고 삭제 오류도 보고한다. [예시](../../../examples/config_file.rs#L32), [대기 계약](../../../crates/dot-logger/src/logger/mod.rs#L583) |
| RV-333 | 일부 조치, Open | 문서에 검사 단계, 위치가 있을 때만 표시한다는 원칙, 스키마 우선순위와 `kind` 예외가 추가됐다. 최상위 `version`이 빠진 경우는 세 문서의 누락 키 규칙과 차이가 남는다. 아래 재현 참조. |
| RV-334 | 조치 확인 | README대로 `logs`와 혼합 TOML을 준비했다. `config-file` 단독은 `Unsupported` 35행 8열, `remote,config-file`에서 참조 토큰 변수가 없으면 `SecretUnavailable` 37행 13열이었다. 합성 토큰을 설정하거나 선택 사항인 `tokens` 행을 제거하면 정상 종료했다. [README](../../../README.md#L264), [번들 TOML](../../../examples/config/logger.toml#L22) |
| RV-335 | 조치 확인 | README에 출력 없는 구성은 목록을 유지하고 뒤의 코드 선언을 추가한다는 동작, 교체 후 남은 숫자 선택은 거절되고 이름 선택으로 대체할 수 있다는 설명이 들어갔다. 관련 병합 시험도 통과했다. [README](../../../README.md#L233), [병합 시험](../../../crates/dot-logger/tests/tc_015_config.rs) |

### RV-333 후속 — 최상위 `version` 누락은 위치가 없다

**[리뷰어]** 세 문서는 누락 키를 표 시작에 배치한다고 설명하지만, 최상위 `version`이 없는 파일에 대해서는 로더가 스키마 검사의 시작에서 `MissingKey`를 위치 없이 반환한다. `unknown = 0` 한 줄짜리 TOML을 예시에 전달해 확인했다. 대조군인 출력 표의 `name` 누락은 `MissingKey at line 2, column 1`을 반환했다. CHANGELOG는 줄·열이 있다는 표현과 알 때만 표시한다는 표현도 한 문장에 함께 둔다. 세 문서에 `version` 누락의 우선순위와 위치 예외를 명시하고, CHANGELOG의 줄·열 설명을 한 번으로 정리한다. [README](../../../README.md#L246), [CHANGELOG](../../../CHANGELOG.md#L91), [모듈 rustdoc](../../../crates/dot-logger/src/logger/config_file.rs#L6), [실제 분기](../../../crates/dot-logger/src/logger/config_file.rs#L526)

Linux에서 격리 `CARGO_TARGET_DIR`를 사용했다. Rust 1.96.0 `remote,config-file`의 설정 병합 29개, 로더 28개, 수락 4개가 통과했다. Rust 1.96.0 `--all-features`와 1.85.0 `config-file`의 대상 doctest는 각 1개 통과했다. `cargo fmt --all --check`와 차이 범위의 `git diff --check`도 통과했다. 강제 종료 지연·삭제 실패는 코드로 대조했으며 macOS·Windows와 전체 CI 행렬은 직접 실행하지 않았다.

### 처리담당 — 1차 재확인 후속 (2026-12-04)

| RV | 조치 |
|---|---|
| RV-333 | 수용 — README·CHANGELOG·모듈 rustdoc·API §25.3에 「최상위 `version`이 없으면 위치 없는 `MissingKey`(버전 검사가 먼저), 그 밖의 빠진 키는 표 시작」을 반영하고, CHANGELOG의 줄·열 설명을 한 번(「알 때만 — 읽기 오류와 빠진 `version`은 없음」)으로 정리. `965c360`. rustdoc `-D warnings` 0, fmt. 2차 재확인 요청 |

## 6. 2차 재확인 (2026-12-04)

**Pass.** `6e2f22d..0769670`에서 RV-333 후속 조치를 확인했다. RV-332~335 네 건 모두 해소됐으며 신규·잔여 **P1 0건 · P2 0건 · P3 0건**이다.

| ID | 판정 | 재확인 근거 |
|---|---|---|
| RV-333 | 조치 확인 | README·CHANGELOG·모듈 rustdoc·API §25.3이 스키마에서 버전을 먼저 검사하며, 최상위 `version`이 빠지면 위치가 없고 다른 필수 키 누락은 해당 표의 시작을 가리킨다고 설명한다. CHANGELOG의 줄·열 설명도 한 번으로 정리됐다. Linux에서 `unknown = 0`은 위치 없는 `MissingKey`, 그 뒤에 `version = 2`를 붙이면 `Version` 2행 11열, 유효한 버전 아래 출력 표에서 `name`을 빼면 `MissingKey` 2행 1열을 반환했다. [README](../../../README.md#L246), [CHANGELOG](../../../CHANGELOG.md#L91), [모듈 rustdoc](../../../crates/dot-logger/src/logger/config_file.rs#L6), [API §25.3](../../03_design_artifacts/interface_contract.md#L1660), [로더](../../../crates/dot-logger/src/logger/config_file.rs#L527) |

Linux의 격리 `CARGO_TARGET_DIR`에서 Rust 1.85.0 `config-file`의 로더 시험 21개와 rustdoc `-D warnings`, 1.96.0 `--all-features`의 대상 doctest 1개가 통과했다. `cargo fmt --all --check`와 범위의 `git diff --check`도 통과했다. macOS·Windows와 전체 CI 행렬은 직접 실행하지 않았다.
