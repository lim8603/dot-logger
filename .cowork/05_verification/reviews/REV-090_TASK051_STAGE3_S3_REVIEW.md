# REV-090 — TASK-051 단계 3 S3 수락 시험 독립 리뷰

| 항목 | 내용 |
|---|---|
| 일자 / 리뷰어 | 2026-12-04 / Codex |
| 대상 | [요청서](REV-090_REQUEST.md), 로컬 `main` 기준 `git diff d721560..97e524a`, S3 시험 `4d3dd63`, [API §25.3](../../03_design_artifacts/interface_contract.md#253-설정-타입옵션-파일-task-051-단계-3), [MS-013 §5.5](../../04_implementation/milestones/MS-013.md#L273), [EV-157](../verification_evidence.md#ev-157) |
| 종합 판정 | 최초 **Conditional**, 1차 재확인 **Pass** (`7759c3d..b01850c`) |
| 상태 | **Closed**(2026-12-04, 개발 세션 수락 — 2026-10-31 위임에 따라, RV-329~331 3건 조치 확인, 1차 재확인 Pass) |

## 1. 요약정리 (최초 리뷰)

**P1 0건, P2 1건, P3 2건.** 하나의 앱으로 세 구성을 시작·종료하고, 코드 구성과 파일 구성의 `Plan`을 비교한다. 혼합 시험의 합계는 디스크에 기록된 토픽을 구별하지 못하며, 네트워크 출력의 레코드 관측 여부도 검사하지 않는다. 수집 재시도에 시간 상한을 두고 파일 출력 예시에 배포 전제도 명시한다.

| 확인 | 결과 |
|---|---|
| 같은 바이너리 | `declarations()`는 채널 타입 두 개와 writer 이름 하나를 선언한다. 같은 시험 실행 파일의 각 시험이 같은 `app(path)`에 다른 TOML 경로를 전달한다. `app()`은 파일에서 읽은 설정으로 시작하고 writer를 반납한 뒤 `Shutdown::Closed`를 확인한다. MS-013 §5.5의 파일 교체로 출력 모드를 바꾸는 지원 패턴에 해당한다. |
| 판정 | 파일만은 디렉터리 1·리스너 없음·64/64/64·파일 존재, 네트워크만은 디렉터리 0·리스너 주소 있음·64/0/0·파일 없음, 혼합은 디렉터리 1·리스너 주소 있음·64/32/32·파일 존재를 확인한다. `remote`가 없으면 네트워크만·혼합 파일은 로더에서 `Unsupported`를 반환하고 파일을 남기지 않는다. `remote`를 포함한 빌드는 세 fixture를 각각 코드로 구성한 `Plan`과 비교한다. |
| 기존 시험과의 관계 | S2 시험은 최소 구성의 `Plan`·파일 상대 경로·`Unsupported` 오류 순서를 이미 다룬다. 기존 네트워크 전용 시험은 코드 구성에서 observer 회계까지 확인한다. S3는 동일한 선언에서 배포용 TOML 세 개를 구동하는 범위를 추가한다. [S2 시험](../../../crates/dot-logger/tests/tc_015_config_file.rs#L108), [네트워크 전용 시험](../../../crates/dot-logger/tests/tc_015_network_output.rs#L357) |
| 플랫폼·정리 | `CARGO_MANIFEST_DIR`와 `Path::join`으로 경로를 만들고 구성 파일 옆에 `logs`를 준비한다. `127.0.0.1:0`은 OS가 임시 포트를 배정한다. 성공 경로에서는 writer를 먼저 반납하고 `Closed` 뒤 임시 디렉터리를 정리한다. `Temp::drop`은 삭제를 시도하며 삭제 오류는 보고하지 않는다. |
| CI 설정 | 23개 조합 중 `config-file` 단독, `remote,config-file`, 전체 기능 조합에서 수락 시험 본문이 실행된다. 나머지는 파일 상단의 feature 조건으로 시험 0개다. 네트워크 시험 모듈은 Unix 또는 Windows에서 활성화되므로 CI의 Linux·macOS·Windows가 모두 포함된다. [행렬 스크립트](../../../scripts/check-feature-matrix.py#L37), [CI](../../../.github/workflows/ci.yml#L26) |
| 독립 시험 | Linux의 Rust 1.96.0·1.85.0에서 격리 `CARGO_TARGET_DIR`로 `tc_015_config_accept`를 실행했다. 두 Rust 모두 없음·`remote`는 각 0개, `config-file`은 2개, `remote,config-file`과 `--all-features`는 각 4개로 모두 통과했다. Rust 1.96.0의 `remote,config-file`에서 기존 `tc_015_config_file` 28개와 `tc_015_network_output` 13개도 통과했다. `cargo fmt --all --check`와 기준 diff의 `git diff --check`가 통과했고, 수락 시험의 임시 디렉터리 잔여는 없었다. 워크스페이스 전체 회귀는 EV-157을 확인했다. macOS·Windows와 23개 CI 조합 전체의 실행은 미검증이다. |

## 2. 파일 변경표

| 구분 | 파일 | 내용 |
|---|---|---|
| 생성 | 이 리뷰 문서 | 최초 판정과 지적 |
| 수정 | [project_state.md](../../06_evolution/project_state.md) | REV-090 Open 등록 |
| 검토 | [tc_015_config_accept.rs](../../../crates/dot-logger/tests/tc_015_config_accept.rs) | 공통 앱, 세 모드의 시작·종료와 회계, 코드 구성과의 `Plan` 비교, feature 조건별 오류 확인 |
| 검토 | [file_only.toml](../../../crates/dot-logger/tests/fixtures/config/file_only.toml), [network_only.toml](../../../crates/dot-logger/tests/fixtures/config/network_only.toml), [mixed.toml](../../../crates/dot-logger/tests/fixtures/config/mixed.toml) | 앱 선언을 공유하는 세 배포 구성 |
| 검토 | [TASK-051](../../04_implementation/tasks/TASK-051.md), [EV-157](../verification_evidence.md#ev-157), [요청서](REV-090_REQUEST.md) | S3 완료 범위, 개발 세션 검증 근거와 리뷰 요청 |

## 3. 클래스(타입) 변경표

| 대상 diff | 파일 | 타입 | 역할 |
|---|---|---|---|
| 추가 | `tc_015_config_accept.rs` | `Pose` | `pose`와 `status`에 공통으로 쓰는 8바이트 시험 레코드 |
| 추가 | `tc_015_config_accept.rs` | `Temp` | fixture를 복사하고 상대 출력 디렉터리를 준비하며 drop에서 정리 |
| 추가 | `tc_015_config_accept.rs` | `Run` | 시작 시 디렉터리·리스너와 종료 시 core 회계를 모아 반환 |

## 4. 리뷰 포인트

| ID | 중요도 | 위치·계약 | 문제 | 처리 제안 | 처리담당 판정 | 상태 |
|---|---|---|---|---|---|---|
| RV-329 | P2 | [세그먼트 판독](../../../crates/dot-logger/tests/tc_015_config_accept.rs#L135), [종료 회계](../../../crates/dot-logger/tests/tc_015_config_accept.rs#L193), [`Plan`](../../../crates/dot-logger/src/logger/mod.rs#L739) | 디스크에 기록된 토픽과 네트워크 출력의 실제 레코드 관측을 구별하지 못한다 | 닫힌 세그먼트의 토픽별 레코드와 종료 보고서의 네트워크 관측 회계를 검사한다 | 수용 · 조치 확인 | Resolved |
| RV-330 | P3 | [수집 재시도](../../../crates/dot-logger/tests/tc_015_config_accept.rs#L160) | 용량 오류가 계속되면 종료 기한을 적용하는 호출까지 도달하지 못한다 | 단조 시계로 수집 기한을 두고 마지막 오류와 진행 위치를 출력한다 | 수용 · 조치 확인 | Resolved |
| RV-331 | P3 | [파일만 TOML](../../../crates/dot-logger/tests/fixtures/config/file_only.toml#L14), [혼합 TOML](../../../crates/dot-logger/tests/fixtures/config/mixed.toml#L14) | TOML만 가져가면 설정 파일 옆에 `logs`를 미리 만들어야 하는 전제가 드러나지 않는다 | 두 fixture나 S4에서 이를 배포 예시로 옮기는 위치에 디렉터리 준비를 명시한다 | 수용 · 조치 확인 | Resolved |

### RV-329 — 합계와 리스너 주소만으로는 토픽 라우팅을 검증할 수 없다

**[리뷰어]** 두 채널은 같은 스키마로 각각 32건을 기록한다. 혼합 TOML에서 `pose`의 `outputs`를 `["net"]`, `status`의 목록을 `["disk", "net"]`으로 맞바꾸면 디스크에 기록되는 토픽이 바뀌어도 `records/assigned/complete`는 64/32/32이고 디렉터리·리스너·파일 존재 조건도 유지된다. `pose`의 목록을 `["disk"]`로 줄여도 같은 합계를 얻지만 `pose`는 네트워크에서 사라진다. `Plan`의 메모리 산정은 route 수와 각 route의 파일 target 개수를 합산하며, 토픽별 target 및 observer 배정을 비교 값에 담지 않는다. 두 변형은 코드 대조로 판정했다. EV-157에서 실행한 변형은 `status`에 디스크를 추가해 파일 할당량 자체가 바뀌는 경우다. [혼합 TOML](../../../crates/dot-logger/tests/fixtures/config/mixed.toml#L23), [route 메모리 산정](../../../crates/dot-logger/src/routing/mod.rs#L448), [EV-157](../verification_evidence.md#ev-157)

혼합 모드는 닫힌 세그먼트에서 `pose` 32건·`status` 0건을 직접 확인한다. 네트워크만과 혼합 모드는 `FacadeReport::network`의 최종 `counts.observed.observed.records`가 각각 64건인지 확인하면 구독자를 추가하지 않고도 두 토픽의 관측 경로를 검사할 수 있다. 파일만은 `network` 보고서가 없는지 확인할 수 있다. `FacadeReport::is_success()`는 파일 쪽 종료 성공을 판정하고 `remote_addr()`는 바인딩 주소를 제공한다. [기존 저장 파일 판독](../../../crates/dot-logger/tests/tc_015_golden.rs#L298), [종료 보고서](../../../crates/dot-logger/src/logger/mod.rs#L462), [리스너 주소](../../../crates/dot-logger/src/logger/mod.rs#L1712)

### RV-330 — 수집 용량 오류의 재시도에 시간 상한이 없다

**[리뷰어]** `app()`은 `try_log()`가 `Capacity`를 반환하는 동안 `yield_now()`로 계속 재시도한다. worker가 큐를 비우지 못하고 계속 `Capacity`를 반환하면 `shutdown(5 s)`를 호출하기 전에 시험이 멈춘다. 예를 들어 처음부터 지속적으로 `Capacity`를 반환하는 회귀가 있으면 1건도 완료하지 못한 채 기다린다. 시험의 비실시간 호출부에서 `Instant`로 수집 기한을 적용하고, 실패 메시지에 파일명·토픽·현재 레코드 번호와 마지막 오류를 포함한다. [수집 루프와 종료](../../../crates/dot-logger/tests/tc_015_config_accept.rs#L119), [용량 오류 판정](../../../crates/dot-logger/src/logger/writer.rs#L205)

### RV-331 — 파일 출력 예시에서 `logs`의 사전 준비가 보이지 않는다

**[리뷰어]** 시험은 배포가 만드는 `logs`를 TOML 옆에 미리 생성한다. `file_only.toml`과 `mixed.toml`에는 `directory = "logs"`만 적혀 있어 예시 파일만 복사한 사용자는 디렉터리가 없는 상태에서 시작 오류를 만난다. EV-157은 이 경우의 `Io(NotFound)`를 기록한다. 파일 출력이 있는 예시를 S4에 옮길 때 TOML 옆의 기존 `logs` 디렉터리가 필요하다는 안내를 같이 둔다. [시험 준비](../../../crates/dot-logger/tests/tc_015_config_accept.rs#L51), [EV-157](../verification_evidence.md#ev-157)

### 처리담당 (개발 세션)

| ID | 판정 | 조치 | 검증 근거 |
|---|---|---|---|
| RV-329 | 수용 | `status`를 다른 레코드 타입(스키마·페이로드 `S`×4)으로 두고 `pose`는 `P`×8로 써서, 닫힌 세그먼트를 `NativeReader`로 읽어 토픽별 기록 수를 센다. 종료 보고서 `network.counts.observed.observed.records`도 본다. 판정: 파일만 (32, 32)·network 없음, 네트워크만 observed 64·디스크 0, 혼합 (32, 0)·observed 64. 앱은 여전히 타입과 writer만 선언 | `d96052d`. 혼합 파일 변형 3개 모두 검출: 토픽 맞바꿈(`pose` → net, `status` → disk + net), `pose` → disk만, `status` → disk + net. [EV-157](../verification_evidence.md#ev-157) |
| RV-330 | 수용 | `log_all()`이 용량 오류 재시도에 10 s 기한(`Instant`)을 두고, 실패 메시지에 파일명·토픽·레코드 번호·마지막 오류를 넣는다 | `d96052d` |
| RV-331 | 수용 | `file_only.toml`·`mixed.toml`의 `directory` 위에 「이 파일 기준 상대 경로, 디렉터리는 미리 있어야 함 — 옆에 `logs`를 먼저 만들 것」 주석. S4 예시 문서에도 같은 안내를 옮긴다(TASK-051 S4) | `d96052d` |

**검사(개발 세션, 2026-12-04):** 대상 시험 `config-file`만 2·`remote,config-file` 4·all-features 4, 1.96.0·1.85.0 모두 Pass. Clippy `-D warnings` 두 Rust × 3조합 경고 0, fmt, 임시 디렉터리 잔여 0. 재확인 요청.

## 5. 1차 재확인 (2026-12-04)

**Pass.** `7759c3d..b01850c`에서 RV-329~331 세 건의 조치를 확인했다. 신규·잔여 모두 **P1 0건 · P2 0건 · P3 0건**이다.

| ID | 판정 | 재확인 근거 |
|---|---|---|
| RV-329 | 조치 확인 | 닫힌 `.mcap` 세그먼트 안에서 두 토픽의 고유 페이로드를 세어 파일만은 `(32, 32)`, 혼합은 `(32, 0)`을 확인한다. 네트워크만·혼합은 종료 보고서의 관측 수 64를 확인하고, 네트워크만은 디스크 기록도 없어야 한다. 파일만은 네트워크 보고서가 없어야 한다. 혼합의 출력 목록을 맞바꾸면 저장 수 검사가, `pose`를 디스크 전용으로 바꾸면 관측 수 검사가 실패하는 것을 코드로 대조했다. 변형 3종의 실행 결과는 개발 세션 기록에서 확인했다. [혼합 시험](../../../crates/dot-logger/tests/tc_015_config_accept.rs#L279), [EV-157](../verification_evidence.md#ev-157) |
| RV-330 | 조치 확인 | `log_all()`은 호출마다 단조 시계로 시작 시각을 잡고, 용량 오류마다 10초 경과 여부를 검사한다. 기한에 도달하면 파일명·토픽·레코드 인덱스·마지막 오류와 함께 실패한다. [수집 재시도](../../../crates/dot-logger/tests/tc_015_config_accept.rs#L160) |
| RV-331 | 조치 확인 | 파일만·혼합 fixture 모두 `directory` 바로 위에 상대 경로 기준과 `logs`를 미리 만드는 절차를 명시했다. [파일만 TOML](../../../crates/dot-logger/tests/fixtures/config/file_only.toml#L14), [혼합 TOML](../../../crates/dot-logger/tests/fixtures/config/mixed.toml#L14) |

Linux의 격리 `CARGO_TARGET_DIR`에서 두 Rust(1.96.0·1.85.0)로 수락 시험을 실행했다. 각 Rust에서 기능 없음·`remote`는 각각 시험 0개로 정상 종료했고, `config-file`은 2개, `remote,config-file`과 `--all-features`는 각각 4개가 통과했다. `cargo +1.96.0 fmt --all --check`와 `git diff --check 7759c3d..b01850c`도 통과했다. macOS·Windows와 CI 전체 행렬은 직접 실행하지 않았다.
