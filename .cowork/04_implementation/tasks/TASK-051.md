# TASK-051 — MS-013 단계 3: 설정 타입과 옵션 파일

| 항목 | 값 |
|---|---|
| Intent / Milestone | INT-001 / [MS-013](../milestones/MS-013.md) 단계 3 |
| Story | US-001·004 |
| 요구사항 | FR-020 — [TC-015](../../05_verification/test_case.md#tc-015--출력-구성네트워크-전용전송-스위치) 3단계 |
| 설계 | MS-013 §5.5·§6·§8.1 FR-020 행 |
| ADR | [ADR-018](../../03_design_artifacts/adrs/ADR-018_config_file_and_merge.md) |
| 담당 | AI |
| 상태 | **Done**(2026-12-04) |
| 마지막 갱신일 | 2026-12-04 |
| 다음 액션 | 없음 — 완료. 다음 TASK-052 |
| 의존 | TASK-050 |
| 예상 소요 | 3~3.5 인일 |

## 작업 단계

| 단계 | 목표 | 종료 상태 | 상태 |
|---|---|---|---|
| S0 | 의존성 확인 | `toml`의 MSRV 1.85·`cargo audit`·라이선스 확인, [tech_stack](../../03_design_artifacts/tech_stack.md) 갱신, API §25.3 | **Done**(2026-12-03) — `toml` 1.2.3(`std`·`serde`·`parse`) MSRV 1.85·audit 0건·라이선스 충돌 없음, tech_stack 행, [API §25.3](../../03_design_artifacts/interface_contract.md#253-설정-타입옵션-파일-task-051-단계-3) r3(새 표면 5개 → 47/60 예상). Human 결정 1~4 「권고대로」. [REV-087](../../05_verification/reviews/REV-087_TASK051_STAGE3_S0_REVIEW.md) Closed(RV-309~320 12건) |
| S1 | `LoggerConfig`·병합 | `LoggerConfig`(feature 없음)·`LoggerBuilder::config`·병합표 경우별·출력 전체 교체·교체 + 숫자 index 거절·자동 이름 참조 거절·`explain()`·`PlanSources`. 시험 Green | **Done**(2026-12-03) — `LoggerConfig`·`config()`·`explain()`·`PlanSources`·`ValueSource`·`StartError::Undeclared`, budget 병합(첫 budget은 그대로), 병합 단계 오류 우선, tracing은 코드 전용. 시험 `tc_015_config.rs` 30개, 두 Rust 880 Pass, 표면 45/60, [EV-154](../../05_verification/verification_evidence.md#ev-154). [REV-088](../../05_verification/reviews/REV-088_TASK051_STAGE3_S1_REVIEW.md) Closed(RV-321~324). S0 push CI Windows 흔들림(`f9_health…`) 시험 수정 포함 |
| S2 | TOML 파일 | feature `config-file`: `from_toml_path`·`from_toml_str`, `version = 1`·`deny_unknown_fields`·1 MiB 상한·경로 기준·`SecretValue`, `ConfigFileError`(원문·값 미노출)·오류 우선순위 | **구현 Done, 회귀·리뷰 대기**(2026-12-03, 로컬 커밋) — `from_toml_path`·`from_toml_str`, `ConfigFileError`·13종, serde 없이 `DeTable` 직접 검사, 비밀은 스키마 뒤. 시험 23개·돌연변이 6종, 표면 47/60, CI 조합 23개. [EV-155](../../05_verification/verification_evidence.md#ev-155). 두 Rust 각 903 Pass. [REV-089](../../05_verification/reviews/REV-089_TASK051_STAGE3_S2_REVIEW.md) Conditional(P2 1·P3 3) → RV-325~328 조치(2026-12-04, 문서 순서 첫 오류·비밀 키 위치·시험 27개, 두 Rust 각 907 Pass, [EV-156](../../05_verification/verification_evidence.md#ev-156)). 1차 재확인 후속 `44a4e06`(908 Pass) → 2차 재확인 Pass → **REV-089 Closed**(2026-12-04). **남은 것:** push·CI |
| S3 | 수락 시험 | 같은 바이너리 + 파일 3개(파일만/네트워크만/혼합) 시작·종료, feature 조합 4종, feature 없을 때 `Unsupported` | **Done**(2026-12-04, `4d3dd63`·REV-090 조치 `d96052d`, [REV-090](../../05_verification/reviews/REV-090_TASK051_STAGE3_S3_REVIEW.md) Closed — RV-329~331) — `tc_015_config_accept.rs` 4개(`config-file`만 2개) + 옵션 파일 3개, 같은 내용이면 같은 `Plan`, 두 Rust 각 912 Pass, [EV-157](../../05_verification/verification_evidence.md#ev-157). 토픽별 저장·네트워크 관측 판정 |
| S4 | 마감 | README·rustdoc·예시 파일, 공개 표면 gate, CHANGELOG, 두 Rust 회귀·Clippy·feature·CI, EV, 독립 리뷰 | **구현 Done**(2026-12-04, `c2a6b55`·REV-091 조치 `9a4e76c`·`965c360`, [REV-091](../../05_verification/reviews/REV-091_TASK051_STAGE3_S4_REVIEW.md) Closed — RV-332~335) — 예시 `config_file` + `logger.toml`, README 「Option files」, rustdoc·doctest, CHANGELOG, 행렬 스크립트가 예시 실행, 표면 47/60, 두 Rust 각 913 Pass, [EV-158](../../05_verification/verification_evidence.md#ev-158). main push·CI run `47316333532`(`ab617f6`) 19/19 → **Done** |

## 완료 기준

- [x] FR-020 수락 시험 Pass, 의존성 확인 기록(2026-12-04 대조): 병합표·교체 + 숫자 index 거절·자동 이름 거절(S1 `tc_015_config`, EV-154), 파일 스키마·오류 노출·상한·비밀(S2 `tc_015_config_file`, EV-155·156), 같은 앱 + 파일 3개·같은 `Plan`·feature 조합 4종·`Unsupported`(S3 `tc_015_config_accept`, EV-157), 의존성 `toml` 1.2.3(S0, API §25.3, tech_stack).
- [x] 표면 gate 47/60·CI run `47316333532`(`ab617f6`) 19/19(브랜치 CI 3회 19/19 선행)·독립 리뷰 REV-087~091 Pass·EV-154~158.
