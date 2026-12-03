# REV-088 — TASK-051 단계 3 S1 설정 병합 독립 리뷰

| 항목 | 내용 |
|---|---|
| 일자 / 리뷰어 | 2026-12-03 / Codex |
| 대상 | [요청서](REV-088_REQUEST.md), 구현·시험 `660e10d`, 문서 `9f0b29e`, 1차 재확인 `d63fd34`·`16f0929`, 2차 재확인 `f15f847`·`3cb58fe`, [API §25.3](../../03_design_artifacts/interface_contract.md#253-설정-타입옵션-파일-task-051-단계-3) r3, [EV-154](../verification_evidence.md#ev-154) |
| 종합 판정 | 최초·1차 재확인 **Conditional**, 2차 재확인 **Pass** |
| 상태 | **Closed**(2026-12-03, 개발 세션 수락 — RV-321~324 4건 조치 확인, 2차 재확인 Pass) |

## 1. 요약정리

**P1 0건, P2 2건, P3 2건.** 단 한 번의 `budget(Budget::default()…)` 호출에서 기존 오류가 성공으로 바뀐다. 설정이 이름을 직접 등록하지 않은 내부 tracing writer quota를 바꾸고, `explain()`에서 그 변경이 빠진다.

| 확인 | 결과 |
|---|---|
| 독립 시험 | Linux Rust 1.96.0에서 all-features `tc_015_config` 25개와 `tc_013_facade` 44개가 통과했다. Rust 1.85.0에서는 no-default-features `tc_015_config` 25개가 통과했다. 별도 소비자 crate에서 `Budget::default()` 수락 및 tracing quota 변경과 출처 누락을 확인했다. |
| 병합과 RT | 전체 출력 교체와 교체 이력 보존, 최종 선택 검증, 명시 quota 대입, budget setter 8개, preset의 미설정 필드 채움, 공통 오류 순서를 대조했다. 병합·출처 산출은 시작 전 경로에 있고 RT 쓰기 경로의 변경은 없다. |
| 표면 게이트 | 공개 표면 45/60, 스냅샷 일치, 레시피 5개와 NFR-008 guard 통과. 이름이 늘어난 항목은 `LoggerConfig`, `PlanSources`, `ValueSource`다. 기존 rustdoc 링크 경고가 출력됐다. |
| Windows 건강 시험 | EV-154의 실패 원인과 수정 범위를 확인했다. 폴링은 오래된 마지막 sync를 성공으로 판정하지 않는다. 한 표본의 상태를 여전히 즉시 검사하는 문제는 RV-323에 적었다. Windows 실행은 이번 재현 범위 밖이었다. |

## 2. 파일 변경표

| 구분 | 파일 | 내용 |
|---|---|---|
| 생성 | 이 리뷰 문서 | 최초 판정과 지적 |
| 수정 | [project_state.md](../../06_evolution/project_state.md) | REV-088 Open 등록 |
| 검토 | [logger/mod.rs](../../../crates/dot-logger/src/logger/mod.rs), [config.rs](../../../crates/dot-logger/src/logger/config.rs), [budget.rs](../../../crates/dot-logger/src/logger/budget.rs), [output.rs](../../../crates/dot-logger/src/logger/output.rs) | 설정 등록·병합·검증·출처 |
| 검토 | [설정 시험](../../../crates/dot-logger/tests/tc_015_config.rs), [facade 시험](../../../crates/dot-logger/tests/tc_013_facade.rs), [공개 표면](../../../tests/api-surface/logger.txt), [CHANGELOG](../../../CHANGELOG.md) | 검출력과 기존 호출 영향 |

## 3. 클래스(타입) 변경표

| 대상 diff | 파일 | 타입 | 역할 |
|---|---|---|---|
| 추가 | `logger/config.rs` | `LoggerConfig`, `PlanSources`, `ValueSource` | 설정 및 최종 출처 |
| 추가·수정 | `logger/mod.rs` | `Merged`, `Resolved`, `LoggerBuilder`, `StartError` | 등록과 대입 적용, 검증 순서, 오류 |
| 수정 | `logger/{budget,output}.rs` | `Budget`, `Outputs`, `OutputSpec` | 필드별 병합 및 출력 교체·출처 |

## 4. 리뷰 포인트

| ID | 중요도 | 위치·계약 | 문제 | 처리 제안 | 처리담당 판정 | 상태 |
|---|---|---|---|---|---|---|
| RV-321 | P2 | [merge_budget](../../../crates/dot-logger/src/logger/mod.rs#L872), [Budget 기본값](../../../crates/dot-logger/src/logger/budget.rs#L134) | 첫 명시 budget도 `Budget::new()`에서 시작해 기존 `Budget::default()`의 코드 경로를 바꾼다 | 첫 호출의 의미를 보존하거나 변경 범위를 명시하고 회귀 시험을 추가한다 | 수용 | 조치(재확인 대기) |수용 | Resolved |
| RV-322 | P2 | [tracing 등록](../../../crates/dot-logger/src/logger/mod.rs#L1025), [출처 생성](../../../crates/dot-logger/src/logger/mod.rs#L1323) | 설정이 내부 tracing quota를 덮는데 출처에서 보이지 않는다 | 사용자 등록과 내부 등록을 구분해 설정 적용 범위를 계약에 맞춘다 | 수용 | 조치(재확인 대기) |수용 | Resolved |
| RV-323 | P3 | [f9 이후 상태 검사](../../../crates/dot-logger/tests/tc_013_facade.rs#L389) | 순간 `SyncOverdue`는 새 폴링에 도달하기 전에 여전히 실패한다 | 유휴 sync 진행과 회복 상태를 함께 기다리고 실패 상태는 별도로 검사한다 | 수용 | 조치(재확인 대기) |수용 | Resolved |
| RV-324 | P3 | [설정 시험의 출처·Debug](../../../crates/dot-logger/tests/tc_015_config.rs#L470) | 네트워크가 포함된 설정에 대한 출처와 비밀 비노출 계약의 검출 시험이 빠졌다 | remote feature 시험에서 혼합 출력 순번·네트워크 전용 `Derived`·비밀 비노출을 직접 단언한다 | 수용 | 조치(재확인 대기) |수용 | Resolved |

### RV-321 — 처음 받은 Budget의 동작이 함께 바뀐다

**[리뷰어]** 기존 `budget(b)`는 `b`를 그대로 보관한다. `Budget::default()`의 파생 기본값은 `io_threads = 0`과 `batch_records = 0`이므로 손실값을 모두 채워도 기존 코드에서 `InvalidBudget`이다. 이번에는 첫 호출부터 `Budget::new()`로 베이스를 만들고 명시 필드만 옮겨 1 스레드·256개 기본 배치를 사용한다. 별도 소비자에서 단일 `budget(Budget::default().memory_bytes(…).sync_every(…).drop_deadline(…))`가 유효한 다른 선언과 함께 성공함을 확인했다. Human 결정 2와 CHANGELOG의 후속 대입 변경 외에 추가된 의미다. 단일 호출의 기존 동작을 보존하거나 새 기본값을 명시해 변경을 승인받고 코드·설정 양쪽에서 시험한다.

### RV-322 — 코드 전용 tracing quota가 설정에서 변경된다

**[리뷰어]** `merge()`는 tracing 채널과 내부 writer `dot-logger/tracing`을 먼저 추가한 뒤, 그 목록을 기준으로 설정의 등록 여부를 확인한다. 따라서 이름을 코드에서 `writer()`로 등록하지 않아도 해당 키가 설정 quota의 대입 대상으로 받아들여진다. 별도 소비자에서 `tracing(..., WriterQuota::small(16, 256))`에 설정으로 `WriterQuota::small(8, 1)`을 주자 `plan().required_bytes`가 바뀌었지만 `explain().get("writer.dot-logger/tracing.quota")`는 `None`이었다. 뒤에서 `tracing()`을 호출해도 내부 quota는 설정이 덮는다. 승인된 계약은 `tracing`을 코드 전용으로 두고 명시 등록의 대입만 허용한다. 사용자 등록에 대해 대입을 검증한 뒤 내부 등록을 확장하되, 기존 중복 이름 거절과 내부 writer 마지막 순서를 유지한다. tracing 토픽 정책의 범위도 같은 기준으로 검증한다.

### RV-323 — 폴링 전에 남은 즉시 판정이 같은 느린 경로를 실패시킨다

**[리뷰어]** 수정은 500 ms 신선도 임계에서 일찍 실패하던 경로를 완화한다. 다만 1.5 s 휴지 직후의 `assert_eq!(idle.state, Running)`이 폴링보다 앞선다. 예를 들어 마지막 sync가 1.1 s 전이고 다음 정상 sync가 현재 진행 중이면, `SyncOverdue`가 먼저 관측되어 다음 표본을 기다리지 못한다. 유휴 상태에서 실제로 새 sync가 게시되고 `Running` 상태로 돌아오는지를 제한 시간 내 확인한다. 실패 상태와 `failed_records`는 명시적으로 확인하면 정상적인 지연과 실패를 구분할 수 있다.

### RV-324 — 네트워크 설정의 출처와 자격 증명 비노출을 시험한다

**[리뷰어]** 현재 자동 출력명 시험은 파일 출력만 설치하고 `Debug` 시험은 일반 파일과 토픽이 나타나는지만 확인한다. `config()`를 사용하는 혼합 출력에서 네트워크가 파일 순번에 들어오거나, 네트워크 전용 구성에서 `budget.sync_every` 출처가 `Derived`에서 잘못 바뀌어도 이 시험은 통과한다. 현재 `Debug` 구현은 서버와 자격 증명을 포맷하지 않으므로 확인된 노출은 없다. `remote` 조건에서 합성 토큰·TLS 표식으로 `Debug` 비노출을 확인하고, 네트워크 전용·혼합 설정의 출처 키와 값을 각각 단언한다.

### 처리담당 (개발 세션)

각 지적의 조치 내용, 변경 커밋 및 검증 근거를 기록한다.

**1차 조치(2026-12-03, 개발 세션):** 4건 모두 수용. 코드·시험은 S1 조치 커밋, 계약은 [API §25.3](../../03_design_artifacts/interface_contract.md#253-설정-타입옵션-파일-task-051-단계-3) 「선언과 대입」 표에 반영.

| RV | 조치 | 검증 |
|---|---|---|
| RV-321 | 처음 받은 budget은 준 그대로 보관하고 그다음부터 병합(`merge_budget`). `Budget::default()` 하나만 주면 지금처럼 0 성능값 → `InvalidBudget`. 계약·CHANGELOG에 「첫 budget은 그대로」 명시 | 새 시험 `the_first_budget_is_kept_as_given`(코드·설정 양쪽, 뒤 병합이 기반을 바꾸지 않음). 수정을 되돌린 빌드에서 실패 |
| RV-322 | 미등록 판정과 정책·quota 대입을 사용자 등록 범위(`self.channels`·`self.writers` 길이)로 한정. tracing 채널·내부 writer는 중복 검사에만 들어가고 설정 대입은 `Undeclared`. 출처에는 tracing 채널(정책 `Default`)만, 내부 writer는 없음 | 새 시험 `the_tracing_channel_and_writer_are_code_only`(`tracing-adapter`: 내부 writer quota·tracing 토픽 정책 → `Undeclared`, 출처, 사용자 이름 충돌 `Duplicate`). 수정을 되돌린 빌드에서 실패 |
| RV-323 | f9: 1.5 s 휴지 직후 즉시 상태 단언 삭제. 3 s 안에 `Running` **이고** `since_sync < 500 ms`인 표본을 기다린 뒤 두 조건을 다시 단언, 실패와 지연을 가르려고 `failed == false`·`failed_records == 0`을 따로 단언 | `tc_013_facade` f9 Pass |
| RV-324 | `remote` 시험 모듈 추가: 설정의 파일 + 네트워크 혼합에서 네트워크는 파일 순번에 들지 않음(`output.file#1`), 네트워크 전용 설정의 `budget.sync_every = Derived`(`Plan.sync_every = ZERO`·`Unused`), 파일을 더하면 `Config`. 합성 토큰·TLS 표식으로 `LoggerConfig` `Debug` 비노출, 토큰 수·TLS 유무 표시 | 새 시험 3개 Pass |

## 5. 1차 재확인 (2026-12-03)

**Conditional.** RV-321~323 조치 확인, RV-324의 TLS 바이트 비노출 단언 보완이 남았다. 추가 지적 0건, 잔여 P1 0건·P2 0건·P3 1건. Linux Rust 1.96.0 all-features에서 설정 시험 30개와 f9가 통과했다. Windows에서는 재실행하지 않았다.

| RV | 판정 | 재확인 근거 |
|---|---|---|
| RV-321 | 조치 확인 | 첫 budget의 성능값을 유지하고 다음 호출부터 명시 필드만 덮는다. 코드와 설정 양쪽에서 기존 `InvalidBudget`을 시험한다. |
| RV-322 | 조치 확인 | 정책·quota 대입은 사용자 등록 범위만 사용한다. 내부 이름의 중복 검사와 tracing 채널·writer의 출처 범위가 보존된다. |
| RV-323 | 조치 확인 | 유휴 구간 뒤 `Running`과 신선한 sync를 함께 기다려 일시적인 늦음은 허용한다. sync가 멈추면 신선도 조건을 충족하지 못한다. |
| RV-324 | 일부 조치, Open | 혼합 출력 순번, 네트워크 전용 `Derived`, 토큰 문자열 비노출은 시험한다. TLS의 `Vec<u8>`가 정수 목록으로 노출되는 경우는 현재 센티널 검사를 통과한다. |

### RV-324 후속 — TLS의 실제 Debug 표현을 검사한다

**[리뷰어]** [`config_debug_hides_credentials`](../../../crates/dot-logger/tests/tc_015_config.rs#L710)는 `"cert-sentinel"`·`"key-sentinel"` 문자열이 없음을 검사한다. Rust에서 `Vec<u8>`의 표준 `Debug`는 바이트를 정수 목록으로 출력하므로, 예를 들어 private key 벡터를 `debug_struct().field(...)`로 직접 출력해도 지금 단언은 성공한다. 별도 Rust 실행에서 해당 바이트 목록에 문자열 센티널이 없음을 확인했다. 인증서와 키의 바이트 벡터를 각각 `Debug`로 렌더링한 센티널도 금지하고, 의도적으로 벡터를 포맷하는 변경을 이 시험이 검출하는지 확인한다. 현재 제품 코드에서의 노출은 확인되지 않았다.

**2차 조치(2026-12-03, 개발 세션, 1차 재확인 대응 — RV-324 잔여):** `config_debug_hides_credentials`가 토큰·인증서·키를 문자열로뿐 아니라 `Vec<u8>` 표준 `Debug`가 내는 정수 목록(`format!("{:?}", bytes)`)으로도 찾는다. 검출 확인: `LoggerConfig` `Debug`에 인증서 바이트를 넣은 빌드, 키 바이트를 넣은 빌드 모두 이 시험이 실패(수정 되돌림 뒤 복구). 시험만 변경.

## 6. 2차 재확인 (2026-12-03)

**Pass.** RV-324 잔여 조치를 확인해 RV-321~324 전체 4건이 해소됐다. 신규 지적은 P1 0건·P2 0건·P3 0건이다.

`config_debug_hides_credentials`는 토큰·인증서·키의 문자열과 표준 `Vec<u8>` 정수 목록을 각각 검사한다. 시험 코드에서 인증서와 키의 검사값이 제품 코드에 전달한 입력과 일치하는지 대조했고, 개발 세션이 각각의 바이트 노출을 넣은 빌드에서 시험 실패를 확인한 기록을 검토했다. Linux Rust 1.96.0에서 `remote` 단독 feature의 대상 시험 1개를 독립 실행해 통과했다. 이번 조치의 제품 코드 변경은 없다.
