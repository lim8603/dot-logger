# REV-087 — TASK-051 단계 3 S0 의존성·설정 계약 독립 리뷰

| 항목 | 내용 |
|---|---|
| 일자 / 리뷰어 | 2026-12-03 / Codex |
| 대상 | [요청서](REV-087_REQUEST.md), 로컬 main `7e5d547`, [API §25.3](../../03_design_artifacts/interface_contract.md#253-설정-타입옵션-파일-task-051-단계-3)·[기술 스택](../../03_design_artifacts/tech_stack.md), TASK-051 S0 |
| 종합 판정 | **Conditional** |
| 상태 | **Open** |

## 1. 요약정리

**P1 0건, P2 8건, P3 1건.** 현재 TOML feature 선택은 MSRV 1.85에서 동작한다. S1 전에 출력 이름의 검증 단계, 채널·writer 병합, 값 출처, 네트워크 설정의 소유 모델을 확정해야 한다. S2 전에 TOML에서 표현할 수 있는 구성과 비밀 참조의 처리 순서를 정해야 한다.

| 확인 | 결과 |
|---|---|
| 의존성·MSRV | 별도 crate에서 `toml = "=1.2.3"`, `default-features = false`, `std`·`serde`·`parse`, `serde 1.0.229` derive로 Rust 1.85.0·1.96.0 모두 빌드·실행했다. `deny_unknown_fields`가 미등록 키 바이트 범위 `12..17`을 반환했다. Cargo 메타데이터의 TOML 계열 MSRV 1.85, winnow 1.65 및 MIT/MIT OR Apache-2.0 표기를 대조했다. |
| 감사 | 로컬 advisory DB 1,597건 기준 `cargo audit --no-fetch`에서 별도 crate 0건, 현재 워크스페이스는 허용 경고 2건(`paste`·`pin-project-lite`)이었다. 실제 워크스페이스에 `config-file`을 추가한 뒤 S2/S3에서 최종 lock과 feature 조합을 검증한다. 독립 시험 lock은 `syn 3.0.10`, 현재 워크스페이스 lock은 `syn 3.0.9`였다. |
| 파서 범위 | 128단으로 중첩된 배열은 파서가 거절했다. 상한 안의 200,001개 평면 정수 배열과 정확히 1 MiB인 문서의 긴 문자열은 정상 파싱됐다. 1 MiB는 입력 바이트 상한이며 항목 수, 파싱 중 메모리, 외부 비밀 파일의 읽기량은 각각 별도다. |
| 표면·RT | 공개 표면 42/60, 레시피 5개 및 NFR-008 guard 통과. 기존 rustdoc 링크 경고가 출력됐다. 새 이름 5개 기준 47/60 추정은 현행 계수 방식과 일치한다. 계획한 보고·오류 타입의 `#[non_exhaustive]`도 Q7 기준에 맞는다. 설정 읽기와 병합은 시작 전 경로에 속한다. |

## 2. 파일 변경표

| 구분 | 파일 | 내용 |
|---|---|---|
| 생성 | 이 리뷰 문서 | 최초 판정·지적·Human 결정 의견 |
| 수정 | [project_state.md](../../06_evolution/project_state.md) | REV-087 Open 등록 |
| 검토 | [API 계약](../../03_design_artifacts/interface_contract.md#253-설정-타입옵션-파일-task-051-단계-3), [기술 스택](../../03_design_artifacts/tech_stack.md), [ADR-018](../../03_design_artifacts/adrs/ADR-018_config_file_and_merge.md), [MS-013](../../04_implementation/milestones/MS-013.md), [TASK-051](../../04_implementation/tasks/TASK-051.md) | 설정 계약, 수락 기준, 의존성 |
| 검토 | [facade](../../../crates/dot-logger/src/logger/mod.rs), [예산](../../../crates/dot-logger/src/logger/budget.rs), [출력](../../../crates/dot-logger/src/logger/output.rs), [원격 타입](../../../crates/dot-logger/src/adapters/remote/types.rs) | 기존 병합 입력과 타입 표현 범위 |

## 3. 클래스(타입) 변경표

| 대상 초안 | 소속 | 타입 | 역할 |
|---|---|---|---|
| 추가 예정 | facade | `LoggerConfig` | 코드와 파일에서 공통으로 사용하는 구성 |
| 추가 예정 | facade | `PlanSources`, `ValueSource` | 최종 구성의 출처 |
| 추가 예정 | facade, `config-file` | `ConfigFileError`, `ConfigFileErrorKind` | 값이 제거된 로드 진단 |
| 재사용 예정 | facade 및 remote adapter | `Budget`, `Retention`, `EventWindow`, `ChannelOptions`, `WriterQuota`, `NetworkOutput`, `ServerConfig`, `RemoteLimits` | 예산·보존·라우팅·writer·네트워크 설정 |

## 4. 리뷰 포인트

### 지적 요약

| ID | 중요도 | 위치·계약 | 문제 | 처리 제안 | 처리담당 판정 | 상태 |
|---|---|---|---|---|---|---|
| RV-309 | P2 | [API §25.3 오류·병합](../../03_design_artifacts/interface_contract.md#L1634), [ADR-018 결정 3~5](../../03_design_artifacts/adrs/ADR-018_config_file_and_merge.md#결정) | 파일의 이름 참조·출력 중복을 로더와 병합 중 어디에서 거절하는지 충돌한다 | 참조와 출력 중복을 승인된 병합 단계에서 판정하고 오류 표를 맞춘다 | 수용 — API §25.3 r2 | 조치(재확인 대기) |
| RV-310 | P2 | [API §25.3 채널 정책](../../03_design_artifacts/interface_contract.md#L1645), [ChannelOptions](../../../crates/dot-logger/src/logger/mod.rs#L672) | 이름 선택으로 숫자 선택을 덮은 뒤에도 예전 숫자 선택이 거절 근거로 남을 수 있다 | 출력 선택을 한 단위로 병합하고 최종 선택을 검증한다 | 수용 — API §25.3 r2 | 조치(재확인 대기) |
| RV-311 | P2 | [API §25.3 writer quota](../../03_design_artifacts/interface_contract.md#L1648), [writer 등록](../../../crates/dot-logger/src/logger/mod.rs#L869) | 코드의 이름 전용 선언과 명시 quota 대입, 중복 등록의 차이가 불명확하다 | 이름 등록과 quota 대입을 구분하고 각 호출 순서의 결과를 적는다 | 수용 — API §25.3 r2 | 조치(재확인 대기) |
| RV-312 | P2 | [API §25.3 PlanSources](../../03_design_artifacts/interface_contract.md#L1628), [Budget](../../../crates/dot-logger/src/logger/budget.rs#L135) | 한 토픽에 출처가 여러 개일 때와 성능 예산 필드의 출처를 표현할 수 없다 | 출처 조회 단위와 생략·무효화·정렬 규칙을 확정한다 | 수용 — API §25.3 r2 | 조치(재확인 대기) |
| RV-313 | P2 | [API §25.3 LoggerConfig](../../03_design_artifacts/interface_contract.md#L1626), [원격 자격 증명](../../../crates/dot-logger/src/adapters/remote/types.rs#L103) | 네트워크 설정이 보유하는 타입은 `Clone`이 없는데 공개 `LoggerConfig: Clone`을 약속한다 | 복제 범위와 자격 증명 소유·Debug 계약을 S1 전에 확정한다 | 수용 — API §25.3 r2 | 조치(재확인 대기) |
| RV-314 | P2 | [API §25.3 TOML v1](../../03_design_artifacts/interface_contract.md#L1651), [Retention](../../../crates/dot-logger/src/logger/budget.rs#L318) | 링 출력의 디스크 여유 공간 설정이 빠지고 필수·기본·짝 조건과 단위 범위가 결정되지 않았다 | 스키마 표로 코드 동등성과 각 유효성 판정 단계를 명시한다 | 수용 — API §25.3 r2 | 조치(재확인 대기) |
| RV-315 | P2 | [API §25.3 비밀 키](../../03_design_artifacts/interface_contract.md#L1696), [ChannelOptions](../../../crates/dot-logger/src/logger/mod.rs#L849) | 비밀 키 전역 거절이 적법한 토픽·writer 이름까지 가로막는다 | 고정 스키마 키와 사용자 식별자를 구분한다 | 수용 — API §25.3 r2 | 조치(재확인 대기) |
| RV-316 | P2 | [API §25.3 토큰·TLS](../../03_design_artifacts/interface_contract.md#L1678), [원격 값 제약](../../../crates/dot-logger/src/adapters/remote/types.rs#L103) | 외부 비밀 읽기의 크기·개수·검증 순서가 빠졌다 | IO 전에 구조를 검사하고 TLS·토큰 파일을 각각 한도까지 읽는다 | 수용 — API §25.3 r2 | 조치(재확인 대기) |
| RV-317 | P3 | [API §25.3 시험 계획](../../03_design_artifacts/interface_contract.md#L1708) | 두 호출의 순서 시험으로는 여러 번 적용했을 때의 상태와 최종 출처 오류가 드러나지 않는다 | 세 호출 시나리오, 경계값, 진단 표면 검사를 명시한다 | 수용 — API §25.3 r2 | 조치(재확인 대기) |

### 상세 내역

#### RV-309 — 출력 이름 검사 단계를 하나로 정한다

**[리뷰어]** `UnknownOutput`을 파일에 없는 이름의 로드 오류로 정의하지만, 같은 이름은 기존 코드 출력에서 제공되거나 나중 호출에서 추가될 수 있다. 예를 들어 코드에서 `disk`를 선언하고, 출력 목록이 없는 파일의 채널 정책이 `disk`로 향하는 구성은 H7에 따라 유효하다. 반대로 파일 안에 존재했던 이름도 다음 `config()`의 출력 교체로 사라질 수 있다. 로더는 참조 문법을 검사하고 최종 이름 집합에서 `InvalidOutputs`를 판정하는 계약으로 맞춘다. 파일 안에 같은 출력 이름이 두 번 나오는 경우도 ADR-018의 병합 `Duplicate`와 로더의 `Duplicate` 중 적용할 단계를 확정한다. 중복 TOML 키 자체는 파싱 오류인 별개의 입력이다. 예약 형식인 `file#0`을 출력 이름으로 선언한 경우와 채널이 그 이름을 참조한 경우의 오류도 각각 명시한다.

#### RV-310 — 출력 선택의 숫자와 이름을 함께 덮는다

**[리뷰어]** `ChannelOptions`는 숫자 목록과 이름 목록을 별도 필드에 보관하고, 기존 `select`는 둘 다 남으면 거절한다. 코드가 `outputs(&[0])`를 선언한 뒤 파일이 출력을 교체하고 같은 채널의 선택을 `["net"]`으로 지정하면 MS-013 §5.5는 허용한다. 출력 선택 전체를 하나의 값으로 취급하고, 나중의 명시 선택이 앞 선택을 없애며 선택 생략은 유지하도록 적는다. 교체 이력에 따른 숫자 제한은 최종 유효 선택에 적용한다. 한 번의 코드 선언이 두 선택을 함께 지정하는 기존 잘못된 입력도 시험한다.

#### RV-311 — 이름만 등록하는 writer 호출에 quota 대입 의미를 부여하지 않는다

**[리뷰어]** 승인된 사용 패턴에서는 파일이 quota를 소유하고 코드가 이름만 선언할 수 있다. 파일을 먼저 적용하고 `writer("control")`를 호출할 때 `None`을 나중 quota로 처리하면 파일 quota가 조용히 사라진다. `writer`는 이름 등록, `writer_with`는 이름 등록과 명시 quota 대입으로 모델링하면 두 순서 모두 설명된다. 명시 quota끼리의 덮어쓰기와 코드에 같은 writer를 두 번 등록한 경우의 기존 `Duplicate`도 구분한다. 채널 쪽의 이름·타입 등록 및 `ChannelOptions::new()` 역시 정책 값 생략으로 취급할지 함께 명시한다.

#### RV-312 — 최종 값의 출처를 보고할 단위가 부족하다

**[리뷰어]** 계약은 값마다 출처를 돌려준다고 약속한다. 그러나 파일이 `minimum`과 출력 선택을, 코드가 `important_from`을 정한 한 토픽을 단일 `ValueSource`로 설명할 수 없다. `io_threads`, `batching`, `idle_wait`, `worker_cpus`도 입력과 병합 대상이지만 보고 표에는 빠져 있다. 보고 단위를 승인 문구와 맞추고, 최소한 서로 독립적으로 덮는 채널 값의 출처를 구분한다. 파일이 없는 `sync_every`와 명시하지 않은 writer quota처럼 사용 여부나 기본값 상속이 해석에서 바뀌는 값의 표현, 출력·채널·writer 순서도 적는다. 보존된 값의 출처와 두 번째 `config()`의 호출 번호를 함께 단언한다.

#### RV-313 — 네트워크 설정을 포함한 Clone 계약을 확정한다

**[리뷰어]** 공개 `LoggerConfig`가 `NetworkOutput`을 소유하면 현재의 `ServerConfig`, `AccessToken`, `TlsIdentity`는 복제할 수 없다. 따라서 단순 derive로는 공개 계약을 이행할 수 없다. 구성 복제가 실제로 필요한지 먼저 확정하고, 유지한다면 로드한 자격 증명의 소유·공유·수명과 복제 비용을 정한다. `Debug`는 중첩된 자격 증명과 비밀 참조 경로를 가려야 한다. 기존 `NetworkOutput::Debug`는 서버를 건너뛰지만 `loss_file` 경로를 출력하므로 구성에서 허용하는 비밀 참조와 일반 출력 경로의 정책을 명시한다.

#### RV-314 — 파일에서 표현할 수 있는 보존 정책과 입력 규칙을 완성한다

**[리뷰어]** `Retention::ring(...).reserve(...)`는 유효하며 `reserve`를 실제 디스크 여유 공간 설정에 전달한다. TOML 예시에서 `reserve`는 continuous 대안에만 보인다. 링에도 허용되는지 명시하고 두 보존 모드의 기본 여유 공간과 상호 배타성을 적는다. 아울러 `bind`와 `anonymous_loopback_read`의 필수·기본값, TLS 경로 둘의 동시 지정, 토큰 permission의 `read`·`manage`, quota의 필수 small 필드와 raw 필드 짝, 이벤트·ring·batching의 필수 내부 필드가 예시만으로 정해지지 않는다. `Level`과 `Requirement`의 예시 목록은 현재 enum 값과 일치한다. 크기 계산은 대상 `usize`/`u64`, 시간은 `Duration` 및 최종 변환 범위에 맞춰 검사하고, TOML 정수의 범위를 넘는 크기를 문자열로 받을지 명시한다. 설정 파일만으로 변경할 수 없는 기존 고급 코드 옵션의 범위도 열거하면 동등성 시험 대상을 고정할 수 있다.

#### RV-315 — 비밀 검사는 자유 형식 이름을 스키마 키로 처리하지 않는다

**[리뷰어]** `[channel."secret"]`과 `[writer."token"]`의 마지막 부분은 등록 이름이며 정해진 설정 키가 아니다. 금지 키를 어디서든 검사하면 이 이름을 이미 쓰는 코드가 같은 구성을 파일로 옮길 수 없다. TOML 파싱 뒤 스키마 위치를 아는 검사에서 고정 키와 동적 이름을 구분한다. 토큰 객체의 인라인 `value`와 같은 금지 필드를 `SecretValue`로 처리하고, 무관한 미등록 필드와 공존할 때의 우선순위 및 오류 위치를 시험한다.

#### RV-316 — 비밀 참조의 구조 검사와 외부 파일 읽기를 분리한다

**[리뷰어]** 설정 문서 1 MiB 제한은 토큰 파일과 TLS 파일 읽기를 제한하지 않는다. TLS의 64 KiB와 토큰의 16~256 printable ASCII 제한을 생성자에서만 적용하면 읽은 뒤에야 길이를 검사하게 된다. 두 TLS 파일과 토큰 파일 모두 상한 + 1바이트에서 멈추고, 토큰 최대 16개와 `env`/`path` 중 정확히 하나, TLS 경로의 쌍, 전체 문서 스키마를 먼저 검사한다. `remote` 없는 빌드의 유효한 네트워크 문서는 비밀 값을 읽기 전에 `Unsupported`를 반환해야 한다. 토큰 파일의 끝 개행 처리와 잘못된 UTF-8·빈 값·중복 자격의 분류를 정한다. `Io(ErrorKind)`는 OS 메시지와 경로를 보관하지 않아도 일반 파일 진단에 충분하며, 비밀 참조 실패는 명세의 `SecretUnavailable`로 가릴 수 있다.

#### RV-317 — 반복 호출과 진단 계약의 시험 빠짐을 보완한다

**[리뷰어]** `config(A) → 코드 출력 추가 → config(B)`에서 B가 비어 있으면 출력을 유지하고, B가 출력을 주면 전체 교체한다는 두 경우를 시험한다. 교체 뒤 코드가 같은 이름을 추가하면 `Duplicate`인지, 한 번 일어난 교체 이력이 빈 설정 뒤에도 숫자 선택 제한에 쓰이는지도 확인한다. `explain`·`plan`·`start`에서 병합 오류 우선순위가 일치하는지 단언한다. 파일과 문자열 각각 1 MiB 및 1 MiB + 1 경계를 확인하고, 오류의 `Display`·`Debug`·`source()`와 정상 구성의 `Debug`·출처 보고에서 비밀 센티널이 노출되지 않는지 검사한다. 줄·열의 단위도 UTF-8 멀티바이트와 CRLF 예로 고정한다.

### 결정 항목 의견

| 항목 | 의견 |
|---|---|
| 1. 미선언 토픽·writer | **A 지지.** `StartError::Undeclared`로 출력 선택 오류와 구분하는 편이 좋다. `plan`·`explain`에도 같은 진단을 적용하고, 복수 미선언 항목의 보고 순서와 표시 범위를 정한다. |
| 2. 코드 `budget()` 여러 번 | **A 지지.** 승인된 필드별 병합을 코드와 설정에 함께 적용할 수 있다. 기존 호출의 전체 교체에서 바뀌는 점은 CHANGELOG에 예시를 남긴다. 필드별 명시 여부는 내부에서 추적하고, 기본값을 명시한 경우와 `worker_cpus(&[], ...)`로 배치를 해제한 경우를 생략과 구분한다. |
| 3. 시작 스위치 키 | **A 지지.** TASK-052에서 옵션 파일 키를 확정하는 일정과 맞는다. TASK-051에선 서버 enable과 전송 초기 상태를 구분하고 파일 경로의 0.2 단계별 지원 범위를 써 둔다. |
| 4. 파일 preset | **A 지지.** 코드의 preset은 최종 병합 뒤 미설정 손실값을 채운다. 운영 설정은 실제 값을 지정할 수 있고, 0.2에서 sizing 계산 입력까지 파일 스키마에 추가할 필요는 없다. |

### 처리담당 (개발 세션)

각 RV의 수용 여부, 조치 내용, 변경 커밋 및 검증 결과를 기록할 자리다. 재확인은 해당 변경 커밋을 기준으로 한다.

**1차 조치(2026-12-03, 개발 세션):** 9건 모두 수용. [API §25.3](../../03_design_artifacts/interface_contract.md#253-설정-타입옵션-파일-task-051-단계-3)을 r2로 고쳤고, 절 끝 「REV-087 반영」 표에 RV별 반영을 적었다. 제품 코드 변경은 없다(S0는 계약). 요약:

| RV | 조치 |
|---|---|
| RV-309 | 이름 존재·중복을 최종 출력 목록에서 병합 단계 판정(`Duplicate`·`InvalidOutputs`). 로더의 `Duplicate`·`UnknownOutput` 삭제(13개로). `#` 이름: 코드 선언 `Duplicate`·코드 참조 `InvalidOutputs`·파일 선언/참조 `ReservedName` |
| RV-310 | 출력 선택을 생략/숫자/이름 한 값으로 병합, 숫자 제한은 「교체 있음」 + 최종 선택에 적용(교체 표시는 빈 `config()` 뒤에도 유지). 한 `ChannelOptions`에 둘 다는 병합 전 `InvalidOutputs` |
| RV-311 | 「선언과 대입」 표: `writer(name)`·`channel::<T>`는 등록만, quota·정책 대입은 `writer_with`·`channel_with`·`config()`. 코드 이중 등록은 기존 `Duplicate` |
| RV-312 | `PlanSources`를 키 목록(`entries()`·`get()`)으로 — budget 8필드, `output.<name>`, `channel.<topic>.<field>` 3필드, `writer.<name>.quota`. 항상 모든 키, 순서 고정, `ValueSource::Derived` 추가 |
| RV-313 | `LoggerConfig`의 `Clone` 철회(나중 추가는 non-breaking). 읽은 비밀은 `NetworkOutput`이 소유, 참조(환경 변수 이름·비밀 경로)는 보관 안 함, `Debug` 범위 명시(일반 경로는 보임) |
| RV-314 | 스키마 표(위치·키·값·필수/기본·짝·코드 대응), ring에도 `reserve`, `events`는 `retention` 안, 값 문법(u64 문자열·`Duration`·넘침), 개수 상한, 코드 전용 항목 목록 |
| RV-315 | 금지 키 검사를 `[[output]]`·`tokens` 항목 자리로 한정, 같은 표의 모르는 키보다 먼저, 사용자 이름(`[channel."secret"]`) 제외 |
| RV-316 | 스키마 전체 검사 뒤에만 비밀 읽기(`Unsupported`가 먼저), TLS 64 KiB + 1·토큰 258바이트 상한, 끝 개행 하나 제거, `SecretUnavailable`/`InvalidValue` 분류, 중복 토큰, 위치 |
| RV-317 | 시험 계획에 세 호출 시나리오·교체 표시 유지·오류 순서 일치·경계·노출 센티널·줄·열 단위(char, CRLF) 추가 |

**결정 항목:** 2026-12-03 Human 「권고대로」(세션 관리자 전달) — 1~4 모두 A로 승인. 리뷰 의견(4개 모두 A 지지)과 같다. 결정 1의 `Undeclared`는 단위 변형으로 적었다.
