# REV-089 — TASK-051 단계 3 S2 TOML 옵션 파일 독립 리뷰

| 항목 | 내용 |
|---|---|
| 일자 / 리뷰어 | 2026-12-04 / Codex |
| 대상 | [요청서](REV-089_REQUEST.md), `git diff origin/main..HEAD`(`c5782af` → `8d9f9f8`), S2 구현 `5b88dce`, `pin-project-lite` yank 해소 `b052dae`, [API §25.3](../../03_design_artifacts/interface_contract.md#253-설정-타입옵션-파일-task-051-단계-3), [EV-155](../verification_evidence.md#ev-155) |
| 종합 판정 | 최초·1차 재확인 **Conditional**, 2차 재확인 **Pass** |
| 상태 | **Closed**(2026-12-04, 개발 세션 수락 — 2026-10-31 위임에 따라, RV-325~328 4건 조치 확인, 2차 재확인 Pass) |

## 1. 요약정리

**P1 0건, P2 1건, P3 3건.** 동시에 잘못된 값이 있으면 문서에서 뒤에 나온 오류가 먼저 보고될 수 있다. 비밀 참조 오류는 키 대신 값의 열을 가리키며, 빈 TLS 키를 인증서 오류 위치에 표시한다. 비밀 읽기의 부작용·비노출과 일부 개수 상한을 고정할 회귀 시험이 필요하다.

| 확인 | 결과 |
|---|---|
| 독립 시험 | Linux의 Rust 1.85.0·1.96.0 각각에서 `tc_015_config_file` all-features 23개, `--no-default-features --features config-file` 20개 통과. `cargo fmt --all --check`와 기준 diff의 `git diff --check` 통과. 워크스페이스 전체 회귀는 EV-155 기록을 확인했다. 23개 조합 전체 및 Windows·macOS CI는 독립 실행 범위 밖이다. |
| 스키마·RT | 필수·기본·짝 조건과 기존 setter 대응, 정수 기수·구분자, 값 문법과 대상 타입, 파일의 상대 경로 기준, 13개 오류와 UTF-8·CRLF 위치를 대조했다. 1 MiB 상한 안에서 전체 파싱 후 표의 키를 span으로 정렬한다. 파서의 기본 깊이 제한을 유지한다. TOML 읽기·파싱·비밀 I/O는 설정을 만드는 시작 전 경로에 있다. |
| 비밀 | 버전 및 전체 스키마 검사 뒤에만 비밀을 읽는다. Linux에서 합성 비밀 파일을 감시해 뒤쪽 스키마 오류가 있을 때 파일을 열지 않고, 같은 문서에서 오류를 제거하면 파일을 여는 것을 확인했다. 토큰 파일 259바이트 읽기, 258 초과 선거절, 개행 하나 제거, TLS 파일별 64 KiB 상한, 참조별 오류 분류를 대조했다. 오류와 설정의 포맷 경로에서 토큰 값·TLS 바이트·비밀 참조의 노출은 발견하지 못했다. |
| 의존성·표면 | `DeTable` 사용은 위치와 분류 제어에 적합하다. `toml`은 `std`·`parse`만 활성화되며 새 lock 항목 6개 중 `toml_writer`는 해당 빌드 트리에 없다. 두 소비자의 normal/build 의존 트리에 `toml`이 없다. 기존 조합을 포함해 CI 설정은 23개다. 통합 표면 검사 47/60, 스냅샷·레시피 5개·NFR-008 통과. 기존 rustdoc 링크 경고가 출력됐다. |
| yank 해소 | `b052dae`는 `Cargo.lock`의 `pin-project-lite` 버전과 checksum만 변경한다(0.2.17 → 0.2.19). 기준 lock으로 실행한 `cargo audit`는 종료 코드 0이며 기존 `paste 1.0.15`의 유지보수 중단 경고 한 건만 남았다. |

## 2. 파일 변경표

| 구분 | 파일 | 내용 |
|---|---|---|
| 생성 | 이 리뷰 문서 | 최초 판정과 지적 |
| 수정 | [project_state.md](../../06_evolution/project_state.md) | REV-089 Open 등록 |
| 검토 | [config_file.rs](../../../crates/dot-logger/src/logger/config_file.rs), [logger/mod.rs](../../../crates/dot-logger/src/logger/mod.rs), [config.rs](../../../crates/dot-logger/src/logger/config.rs), [remote/types.rs](../../../crates/dot-logger/src/adapters/remote/types.rs) | 로더, 공개 재수출과 기존 설정·자격 증명 타입의 연결 |
| 검토 | [워크스페이스 manifest](../../../Cargo.toml), [dot-logger manifest](../../../crates/dot-logger/Cargo.toml), [Cargo.lock](../../../Cargo.lock), [행렬 스크립트](../../../scripts/check-feature-matrix.py), [CI](../../../.github/workflows/ci.yml) | `config-file` 경계, MSRV, 의존성, yank 해소 |
| 검토 | [설정 파일 시험](../../../crates/dot-logger/tests/tc_015_config_file.rs), [공개 표면](../../../tests/api-surface/logger.txt), [CHANGELOG](../../../CHANGELOG.md), [TASK-051](../../04_implementation/tasks/TASK-051.md) | 검출력, 공개 타입·메서드, 변경 안내와 작업 범위 |

## 3. 클래스(타입) 변경표

| 대상 diff | 파일 | 타입 | 역할 |
|---|---|---|---|
| 추가 | `logger/config_file.rs` | `ConfigFileError`, `ConfigFileErrorKind` | `#[non_exhaustive]` 공개 진단 타입. kind와 선택적 위치를 반환한다. |
| 수정 | `logger/config_file.rs`, `logger/mod.rs` | `LoggerConfig` | `config-file` 조건에서 `from_toml_path`·`from_toml_str` 추가. 오류 타입을 facade에서 재수출한다. |
| 추가 | `logger/config_file.rs` | `Fail`, `Fields`, `Schema`, `Output` | 내부 진단 위치, 스키마 검사, 검증된 설정과 비밀 참조 보관 |
| 추가 | `logger/config_file.rs` | `network::Network`, `network::Source`, `network::Reference` | `remote` 조건에서 네트워크 스키마와 비밀 읽기 단계를 연결한다. |

## 4. 리뷰 포인트

| ID | 중요도 | 위치·계약 | 문제 | 처리 제안 | 처리담당 판정 | 상태 |
|---|---|---|---|---|---|---|
| RV-325 | P2 | [필드 검사](../../../crates/dot-logger/src/logger/config_file.rs#L236), [최상위 순회](../../../crates/dot-logger/src/logger/config_file.rs#L440), [batching](../../../crates/dot-logger/src/logger/config_file.rs#L537) | span 정렬 뒤에도 뒤쪽 키 오류와 값 오류를 먼저 반환한다 | 예외 우선순위를 유지하면서 문서의 첫 스키마 오류를 선택하고 동시 오류를 시험한다 | 수용 — 조치 | Resolved |
| RV-326 | P3 | [참조 위치](../../../crates/dot-logger/src/logger/config_file.rs#L737), [TLS 진단](../../../crates/dot-logger/src/logger/config_file.rs#L832), [비밀 계약](../../03_design_artifacts/interface_contract.md#L1715) | 참조 값의 열을 보고하며 빈 TLS 키에는 인증서 위치를 보고한다 | 실패한 참조 키의 span을 보관하고 인증서와 키의 내용을 각각 검사한다 | 수용 — 조치 | Resolved |
| RV-327 | P3 | [비노출 시험](../../../crates/dot-logger/tests/tc_015_config_file.rs#L431), [비밀 읽기 시험](../../../crates/dot-logger/tests/tc_015_config_file.rs#L535), [환경 변수 시험](../../../crates/dot-logger/tests/tc_015_config_file.rs#L601) | 실제 비밀 파일 열기 여부와 파일에서 읽어들인 자격 증명의 비노출을 직접 확인하지 않는다 | 합성 자격 증명과 파일 열기 관측을 사용하고 환경 변수를 시험 프로세스에 고정한다 | 수용 — 조치 | Resolved |
| RV-328 | P3 | [개수 상한 시험](../../../crates/dot-logger/tests/tc_015_config_file.rs#L338), [개수 상한 계약](../../03_design_artifacts/interface_contract.md#L1707) | 채널·writer의 4,096개와 채널 출력 이름의 64개 상한을 제거해도 기존 시험이 통과할 수 있다 | 세 상한에 대해 경계 안팎을 각각 검사한다 | 수용 — 조치 | Resolved |

### RV-325 — 문서에서 앞선 스키마 오류가 뒤쪽 오류에 가려진다

**[리뷰어]** `Fields::read`는 같은 표의 키를 span 순으로 정렬하지만 모든 모르는 키를 값 검사보다 먼저 처리한다. `version = 1` 다음에 `budget = false`, `bogus = 1`을 두면 2행의 `Type` 대신 3행 1열의 `UnknownKey`가 반환된다. `batching = { wait = 1, records = -1 }`은 `records`를 먼저 읽어 3행 34열의 `InvalidValue`를 반환한다. `wait`의 `Type`은 3행 21열이다. 배열도 동일한 문제를 일으킨다. 첫 `[[output]]`은 유효하고 `[budget]`의 `memory = false` 다음에 두 번째 `[[output]]`의 `kind = 'bad'`를 두면, 로더는 배열을 한 번에 처리해 8행의 `Type`보다 10행 8열의 `InvalidValue`를 먼저 반환한다. 세 경우 모두 공개 로더 호출에서 재현했다. 버전 우선과 같은 표의 금지 키 우선을 유지하면서 값·하위 표·배열 원소의 오류 후보에 실제 문서 위치를 적용한다. [API §25.3](../../03_design_artifacts/interface_contract.md#L1615)

### RV-326 — 비밀 오류가 참조 키를 가리키지 않는다

**[리뷰어]** `Reference::at`은 `at(value)`로 저장된다. `tokens = [{ path = "absent", permission = "read" }]`에서 없는 파일은 `path`의 13열 대신 값의 20열에서 `SecretUnavailable`을 반환한다. 같은 형식의 `env` 행도 13열 대신 19열을 반환한다. TLS에서는 비어 있지 않은 인증서 파일과 빈 키 파일을 두었을 때 `TlsIdentity::new`의 실패를 인증서 값 위치로 변환해, 키가 있는 7행 1열 대신 인증서가 있는 6행 17열을 보고한다. 키 span은 `entries()`에서 이미 확보한다. 외부 비밀을 읽는 단계에서 해당 키 span을 보존하고 TLS 인증서·키의 빈 값과 초과 크기를 각 키 위치로 시험한다. [API §25.3](../../03_design_artifacts/interface_contract.md#L1715)

### RV-327 — 비밀 읽기 부작용과 비노출을 직접 시험한다

**[리뷰어]** 뒤쪽 스키마 오류 시험은 반환된 `UnknownKey`만 본다. 구현이 비밀 파일을 먼저 열고 그 결과를 보류했다가 스키마 오류를 반환해도 통과할 수 있다. 정상 입력에서 파일이 열리는 대조군과 함께, 스키마가 잘못된 경우에 열기 자체가 없음을 시험한다. 비노출 시험의 센티널은 일반 스키마 오류에만 들어간다. `SecretUnavailable`에서 참조 경로·환경 변수 이름이 `Display`·`Debug`·`source()`에 나타나는지, 파일 로드로 성공한 구성에서 토큰·TLS 및 참조가 `LoggerConfig`와 `PlanSources`에 나타나는지 직접 확인한다. TLS에는 RV-324와 같이 바이트의 정수 목록도 검사한다. 환경 변수 성공 시험은 `CARGO_MANIFEST_DIR`의 길이·공백에 따라 실패 분기만 검사할 수 있으므로, 시험 자식 프로세스에 유효한 합성 토큰을 설정한다. 현재 구현에서는 파일 열기 순서의 위반이나 비노출 위반을 발견하지 못했다. [API §25.3 시험 계획](../../03_design_artifacts/interface_contract.md#L1733)

### RV-328 — 채널·writer 및 출력 선택의 개수 상한을 회귀 시험에 넣는다

**[리뷰어]** 기존 시험은 출력 65개, CPU 1,025개, 토큰 17개를 거절하는지 확인한다. 채널 표와 writer 표 각각의 개수 검사 및 채널 `outputs` 상한에는 대응하는 시험이 없다. 독립 호출에서 채널·writer 각각 4,096개와 출력 이름 64개가 로드되고, 각각 한 항목을 더하면 `InvalidValue`가 반환되는 것을 확인했다. 이 입력들을 경계 시험으로 옮겨 해당 상한을 올리거나 제거하는 변경을 검출한다. [API §25.3 개수 상한](../../03_design_artifacts/interface_contract.md#L1707)

### 처리담당 (개발 세션)

**2026-12-04 개발 세션(#001) — 4건 모두 수용·조치, 재확인 요청.** 시험을 먼저 넣어 RV-325·326 실패(Red)를 확인한 뒤 고쳤다. RV-327·328 시험은 현재 구현에서 통과하는 회귀 시험이라 돌연변이로 검출력을 확인했다. 근거 [EV-156](../verification_evidence.md#ev-156), 커밋 `2a76b0c`.

| ID | 판정 | 조치 |
|---|---|---|
| RV-325 | 수용 | 스키마 단계가 표마다 모든 키를 검사하고 위치가 가장 작은 오류를 고른다. `both`·`all!`(두 결과 중 앞선 오류)·`First`(키를 차례로 적용하는 표 — budget·channel·최상위)를 두고, `Fields::read`는 모르는 키를 바로 반환하지 않고 첫 위치만 기억해 `done()`에서 값 오류와 위치로 비교한다. 최상위는 `[[output]]` 원소·채널·writer 항목을 하나씩 비교해, 사이에 쓴 다른 표의 오류가 뒤 원소의 오류보다 먼저다. 예외는 그대로: `Version` 먼저, 출력·토큰 표의 금지 키는 그 표의 오류로 먼저. 정한 것: `MissingKey`(빠진 필수 키·짝)의 위치는 그 표의 시작이라 같은 표 안에서는 먼저 나온다. `kind`가 틀리거나 `Unsupported`면 다른 키의 허용 여부가 정해지지 않으므로 공통 키 `name`만 함께 비교한다. 범위·순서 규칙을 [API §25.3](../../03_design_artifacts/interface_contract.md#253-설정-타입옵션-파일-task-051-단계-3) 오류 순서 행에 적었다. 시험 `the_first_schema_error_in_the_document_is_reported`(리뷰의 세 재현 + 같은 표 값/모르는 키 양방향, 인라인 quota, 채널 → writer → 채널 표 교차, `name` 대 틀린 `kind`, 금지 키 우선 유지) |
| RV-326 | 수용 | `Reference`가 값 대신 **키 위치**를 갖는다(`Fields::key_at`). 토큰 `env`·`path`, TLS 두 키 모두. TLS는 인증서·키를 각각 읽은 직후 빈 값을 그 키 위치로 거절한다(크기 초과·열기 실패는 이미 파일별). `env`·`path`를 둘 다 쓴 항목은 뒤쪽 키 위치. 시험 `secret_errors_point_at_the_reference_key`(미설정 변수·짧은 토큰 파일의 키 열, TLS 빈 키/빈 인증서/큰 키/큰 인증서/없는 키 파일의 각 키 줄), 기존 없는 토큰 파일 시험에 열(13) 추가 |
| RV-327 | 수용 | `a_schema_error_opens_no_secret_file`(Unix): 토큰 파일을 FIFO로 두고 쓰기 쪽 스레드가 열기에서 기다리게 해, 스키마 오류 문서의 로드가 끝났을 때 열기가 없음을 확인하고, 같은 참조의 올바른 문서로 열림을 대조한다(FIFO 읽기 열기는 쓰기 쪽과 짝지어져야 끝나므로 경합 없이 판정). `secrets_and_their_references_are_never_shown`: 토큰 파일 경로·미설정 변수 이름·TLS 경로의 `SecretUnavailable`에서 `Display`·`Debug`·`source()`에 참조가 없음, 파일로 읽은 토큰·TLS(정수 목록 형태 포함)·참조 경로가 `LoggerConfig` `Debug`와 `PlanSources` 항목에 없음. 환경 변수 시험은 같은 시험을 자식 프로세스로 다시 실행하며 합성 토큰 변수를 그 자식에만 설정한다(출력은 잡아서 부모 집계에 섞이지 않음) |
| RV-328 | 수용 | `counts_are_capped_in_files`에 채널·writer 표 각 4,096개 받음·4,097개 `InvalidValue`, 채널 `outputs` 64개 받음·65개 `InvalidValue` 추가 |

**돌연변이(`tc_015_config_file` all-features, 7종 모두 검출):** 채널·writer 상한 +1, 출력 이름 상한 +1, 스키마 단계에서 토큰 파일 열기, `LoggerConfig` `Debug`에 TLS 바이트, 같은 곳에 토큰 값, 모르는 키를 다시 즉시 반환, 참조 위치를 값으로.

**검사:** 1.96.0·1.85.0 워크스페이스 all-features 각 907 Pass·5 ignored(이전 903 + 4). Clippy `-D warnings` `--all-targets` 6조합(두 Rust × all-features·`config-file`·`remote,config-file`) 경고 0, rustdoc·fmt, 통합 표면 47/60·NFR-008 Pass.

## 5. 1차 재확인 (2026-12-04)

**Conditional.** `a7ca326..bedbf4f`에서 RV-326·328의 조치를 확인했다. RV-325·327은 후속 조치가 남았다. 신규 지적 0건, 잔여 **P1 0건·P2 1건·P3 1건**이다.

Linux Rust 1.96.0의 격리 빌드에서 all-features 대상 시험 27개, Rust 1.85.0에서 `config-file` 단독 대상 시험 21개가 통과했다. 공유 빌드 디렉터리에서 재사용된 1.96.0 시험 바이너리는 첫 오류 순서 시험에서 실패했다. 동일 소스와 lock으로 격리 재빌드해 통과를 확인했다. 포맷과 diff 공백 검사도 통과했다. 전체 워크스페이스 회귀와 돌연변이는 [EV-156](../verification_evidence.md#ev-156) 기록을 대조했다.

| RV | 판정 | 재확인 근거 |
|---|---|---|
| RV-325 | 일부 조치, Open | 기존 세 재현, 표 교차, 버전·금지 키 우선 회귀는 통과했다. 배타 키의 값 검사와 `kind`를 해석할 수 없을 때 공통 필수 키 누락의 처리가 남았다. |
| RV-326 | 조치 확인 | `env`·`path`·TLS 키에 각각 span을 보관한다. 없는 파일, 짧은 토큰, 빈 TLS 파일과 크기 초과를 참조 키의 줄·열로 검증했다. |
| RV-327 | 일부 조치, Open | 파일에서 읽은 토큰·TLS 바이트와 참조의 비노출 검사, 자식 프로세스 환경 변수 양성 시험이 통과했다. 파일을 열고 곧 닫는 회귀에서 FIFO 시험의 관측 및 정리가 불안정하다. |
| RV-328 | 조치 확인 | 채널·writer 각각 4,096/4,097개와 채널 출력 이름 64/65개에서 수락·거절을 모두 검사한다. |

### RV-325 후속 — 배타 키의 타입 오류도 비교한다

**[리뷰어]** `retention = { ring = false, continuous = 1 }`은 `false`의 `Type`보다 뒤에 있는 `1` 위치(재현 입력 6행 42열)의 배타 조건 `InvalidValue`를 반환한다. 네트워크 토큰의 `{ env = false, path = 'unused', permission = 'read' }`도 앞선 `env` 타입 오류 대신 뒤쪽 `path` 키(6행 26열)를 가리킨다. 배타 조건이 성립해도 각 값의 스키마 검사를 수행해 먼저 발생한 오류를 선택한다. 토큰 참조의 스키마 검사는 비밀 읽기 없이 가능하다. [보존 정책](../../../crates/dot-logger/src/logger/config_file.rs#L816), [토큰 항목](../../../crates/dot-logger/src/logger/config_file.rs#L912)

**[리뷰어]** 빠진 키의 위치를 해당 표 시작으로 정하고, `kind`가 달라지면 종류별 키 검사를 보류하는 규칙은 타당하다. 공통 필수 키인 `name`에는 같은 누락 규칙을 적용한다. 현재는 앞에 있는 `name = false`를 `kind` 오류와 비교하지만, `name`이 빠지면 `kind = 'bad'`에서 `InvalidValue`, `remote` 없이 `kind = 'network'`에서 `Unsupported`가 반환된다. 공통 키의 존재 검사도 함께 적용할지, 이 경우 `kind`를 우선할지 명시하고 유형 오류·누락·유효한 이름을 각각 시험한다. [출력 종류 판정](../../../crates/dot-logger/src/logger/config_file.rs#L757), [API §25.3 오류 순서](../../03_design_artifacts/interface_contract.md#L1660)

### RV-327 후속 — FIFO의 열기 관측과 종료에 상한을 둔다

**[리뷰어]** FIFO 읽기 열기가 반환돼도 writer 스레드가 `opened.store(true)`까지 실행했다는 보장은 없다. 회귀가 파일을 열고 바로 닫으면 시험은 `opened == false`를 볼 수 있다. 그러고 나서 writer가 종료하면 정리 단계의 두 번째 blocking open은 짝이 없어 대기한다. 별도 FIFO 실험에서 첫 open/close 직후 플래그가 `false`인 스케줄을 만들고, 두 번째 open이 외부 타임아웃까지 반환되지 않음을 확인했다. 열기 자체를 관측하는 방식으로 바꾸거나 관측과 정리를 제한 시간 안에 완료하도록 구성한다. 대조군에서 실제 열림을 확인하고, 읽지 않고 열었다 닫는 코드도 잡히는지 확인한다. [FIFO 시험](../../../crates/dot-logger/tests/tc_015_config_file.rs#L822)

### 처리담당 — 1차 재확인 후속 (2026-12-04)

**RV-325·327 후속 모두 수용·조치, 2차 재확인 요청.** 근거 [EV-156](../verification_evidence.md#ev-156) 「1차 재확인 후속」, 커밋 `44a4e06`.

| RV | 조치 |
|---|---|
| RV-325 | 배타 키가 함께 있어도 각 값을 검사한다 — `retention`의 `ring`·`continuous`는 두 크기를, 토큰의 `env`·`path`는 두 참조의 스키마(문자열·상대 경로, 비밀 읽기 없음)를 검사하고 배타 위반(뒤쪽 키 위치)과 위치로 비교. `kind`가 틀리거나 `Unsupported`일 때 공통 키 `name`은 다른 종류와 같이 `need`로 검사한다 — **결정: 빠지면 표 시작의 `MissingKey`라 `kind` 오류보다 먼저**(「빠진 키는 표 시작」 규칙을 그대로 적용). API §25.3 오류 순서 행에 적었다. 시험: `retention = { ring = false, continuous = 1 }` → `ring` 값 `Type`, `{ env = false, path = .. }` → `env` 값 `Type`, 둘 다 유효하면 `path` 키 `InvalidValue`, 틀린 `kind`에 `name` 타입 오류/누락/유효 3가지, `remote` 없는 `kind = "network"`에 `name` 타입 오류/누락. 이 시험들은 직전 구현(`2a76b0c`)에서 실패함을 확인(all-features 2개, `config-file`만 2개) |
| RV-327 | FIFO 시험을 플래그 없는 방식으로 바꿨다. FIFO에 쓰는 쪽을 두지 않아, 읽기 열기는 쓰는 쪽이 올 때까지 막힌다. 스키마 오류 문서는 로드가 제한 시간(10 s) 안에 돌아오면 열지 않은 것이다 — 열었다 바로 닫는 코드도 열기에서 막히므로 잡힌다(돌연변이 M3 「스키마 단계에서 열고 버림」 검출, 막히면 비차단 쓰기 열기로 풀고 실패). 돌아온 뒤 비차단 쓰기 열기가 실패함(읽는 쪽 없음)도 확인. 대조군(유효 문서)은 로드 스레드가 열기에서 기다리는 것을 비차단 쓰기 열기의 성공으로 보고(읽는 쪽이 있을 때만 성공), 토큰을 써서 로드 성공까지 확인. 모든 대기에 10 s 상한, 정리에서 막히는 열기 없음. Linux·macOS(`O_NONBLOCK` 값 분기), 50회 반복 0 실패 |

**참고 — 리뷰어가 본 공유 target 실패:** 개발 세션의 돌연변이 스크립트가 원본을 복원하면서 수정 시각을 돌연변이 빌드보다 앞으로 되돌려, `-p dot-logger --all-features` 산출물이 돌연변이(M6) 빌드로 남아 있었다(워크스페이스 회귀는 feature 통합이 달라 따로 빌드되어 영향 없음). 스크립트가 복원 뒤 수정 시각을 갱신하도록 고쳤고, 소스를 갱신해 다시 빌드했다.

**검사:** 1.96.0·1.85.0 워크스페이스 all-features 각 **908 Pass**·5 ignored(새 시험 1개 `network::exclusive_token_keys_check_their_values_first`, 나머지는 기존 시험 보강). 대상 시험 all-features 28개·`config-file`만 21개, 20회 반복 0 실패. Clippy `-D warnings` `--all-targets` 6조합 경고 0, fmt. 돌연변이 7종 다시 모두 검출(수정 시각 갱신 뒤).

## 6. 2차 재확인 (2026-12-04)

**Pass.** `233b682..d328c56`에서 RV-325·327 후속 조치를 확인해 RV-325~328 네 건이 모두 해소됐다. 신규·잔여 모두 **P1 0건·P2 0건·P3 0건**이다.

| RV | 판정 | 재확인 근거 |
|---|---|---|
| RV-325 | 조치 확인 | 배타 키를 둘 다 썼을 때 보존 정책의 두 크기와 토큰의 두 참조 값도 검사한다. 앞쪽 값의 타입 오류가 뒤쪽 배타 위반보다 먼저 반환된다. 틀린 `kind`나 `Unsupported`와 함께 `name`이 빠지면 표 시작의 `MissingKey`를 반환한다. `name`이 있으면 해당 값의 오류와 `kind` 오류의 위치를 비교한다. 코드·시험·API §25.3이 일치한다. |
| RV-327 | 조치 확인 | 오류 문서에는 쓰는 쪽을 두지 않아 읽기 열기에서 대기하는 회귀를 시간 제한으로 검출한다. 대조군은 비차단 쓰기 열기에 성공하고 토큰을 쓴 뒤 로드 성공을 확인한다. 이전 플래그 경쟁과 정리 단계의 blocking open이 사라졌다. |

Linux에서 Rust 1.96.0 격리 빌드의 all-features 대상 시험 28개와 Rust 1.85.0의 `config-file` 단독 대상 시험 21개가 통과했다. 격리 바이너리에서 FIFO 시험을 50회 반복해 모두 통과했고, 포맷과 diff 공백 검사도 통과했다. 두 Rust의 워크스페이스 전체 908개 통과와 돌연변이 7종 검출은 개발 세션의 [EV-156](../verification_evidence.md#ev-156) 기록을 대조했다. macOS·Windows는 독립 실행 범위 밖이다.
