# TASK-049 — MS-013 단계 1: core 복사 observer와 내부 출력 모델

| 항목 | 값 |
|---|---|
| Intent / Milestone | INT-001 / [MS-013](../milestones/MS-013.md) 단계 1 |
| Story | US-001·003 |
| 요구사항 | FR-019a·021(core 기반), H8 — [TC-015](../../05_verification/test_case.md#tc-015--출력-구성네트워크-전용전송-스위치) 1단계 |
| 설계 | MS-013 §5.1·§6(core `Route.observe`)·§7 단계 1·§8.1 격리·H8 행 |
| ADR | [ADR-017](../../03_design_artifacts/adrs/ADR-017_output_model_copy_observer.md) |
| 담당 | AI |
| 상태 | Done |
| 마지막 갱신일 | 2026-11-29 |
| 다음 액션 | 완료(2026-11-29). 다음 [TASK-050](TASK-050.md)(단계 2) |
| 의존 | TASK-048(H6 go) |
| 예상 소요 | 3.5~4 인일(TASK-048 S6 재산정 2026-11-29: F1 골든 바이트 1회 갱신·리뷰 근거, observe를 설정 revision bank에, 보유 턴 계측 `cfg(test)` — EV-139) |

## 목표

core에 복사 observer(`Route.observe`, observer 링)를 넣고 내부 출력 모델을 정리한다. 기존 facade 사용은 바꾸지 않는다. 공개 변경(API §25.1, CHANGELOG — REV-085 RV-287):

- **breaking(core 직접 사용자):** `Route.observe`·`RoutingConfig.observer` 필드 추가(구조체 리터럴 변경), `config::Resource::External` 변형 추가(exhaustive match 변경).
- **추가:** `ObserverConfig`, `ObserverReader`, `ObservedRecord`, `ObserverReadError`, `ObserverCounts`, `Volume`, `Router::take_observer`, `Dispatcher::set_observer_enabled`·`observer_counts`, `QueryBudget`의 `Clone`·`Debug`.

## 작업 단계

| 단계 | 목표 | 종료 상태 | 상태 |
|---|---|---|---|
| S1 | 계약·Red | [API](../../03_design_artifacts/interface_contract.md) §25.1(core observer·링·경우표)을 쓰고, observer 내부 시험과 경우표 ①~⑤ 시험이 Red | Done(2026-11-29) — §25.1 작성(`RoutingConfig.observer`·`Router::take_observer`·`ObserverReader`·`Resource::External`·`QueryBudget: Clone`). `tc_015_observer.rs` 9개가 새 API 없이 컴파일 실패(Red). 구조체 크기가 바뀌므로 시험 파일은 S3에서 구현과 함께 넣는다 |
| S2 | 내부 출력 모델 | 출력 = 이름 + 종류 내부 모델로 정리(공개 변경 없음). 골든 + 기존 facade·tc_013·레시피·`tc_003_control`·`tc_004_storage`(barrier 순서, REV-084 RV-275) **수정 없이** Pass — 이 스텝에서는 `Plan` 골든도 그대로(구조체 크기 변경 전) | Done(2026-11-29) — `logger/output.rs`(`OutputSpec`·`OutputKind::File`·`Outputs`), 빌더가 이 모델을 쓴다. 두 Rust 각 757 Pass(골든·barrier 시험 수정 없음)·Clippy·공개 표면 불변 |
| S3 | observer 복사 | `Route.observe`, SPSC 링(payload 영역 + 제어 영역 자리), dispatcher 같은 분배 안 복사, 복사 예산 드롭·시작 검증(`copy_bytes_per_turn ≥ 최대 기록`), 스위치 원자 읽기(내부 플래그, API는 단계 4), observer-only 셀 0·core 이벤트 0. 경우표 시험 Green. **observe를 설정 revision bank에 둠**(revision별 `targets`·`observe`로 경우 판정, spike는 초기 route 고정이었음 — EV-139)·`Registry::matches`가 observe도 대조. **`Plan` 골든 예약 바이트 1회 갱신은 이 스텝에서**(F1 조건: 단계 1 최종 후보의 고정값, 타입별 크기 차이 × 수량·예산 파급을 리뷰 근거로, macOS arm64 포함 CI 두 Rust — EV-139, REV-084 RV-278) | Done(2026-11-29) — [EV-144](../../05_verification/verification_evidence.md#ev-144): observer·bank observe·`matches`·external 예약, `tc_015_observer` Green, 골든 바이트 1회 갱신(Linux·macOS arm64 실측, 크기 차이 × 수량으로 6/6 설명) |
| S4 | 격리 시험 | 시험 빌드 계측으로 최대 보유 턴 0. raw 2 슬롯·Important·파일 포화에서 「구독 정상」과 「정지」의 파일 완료·RT `Capacity`·raw 반환 턴 수 동일 — **입구 호출 결과(RT `Capacity`)도 직접 비교**(spike는 분배 뒤 결과만 비교, REV-084 RV-276). 보유 턴 계측은 crate 안 `cfg(test)`(제품 크기 불변) | Done(2026-11-29) — 보유 턴 0(`routing/observer_tests.rs`), 입구 결과 포함 격리 동일(EV-144) |
| S5 | 마감·단독 리뷰 | 외부 소비자 검증(`check-external-consumer.py`)·dot-probe 빌드 영향, facade 공개 표면 불변, 두 Rust 회귀·Clippy·feature·Miri·CI Pass, EV. **단계 1 단독 독립 리뷰** 요청·반입 | Done(2026-11-29) — [REV-085](../../05_verification/reviews/REV-085_TASK049_STAGE1_REVIEW.md) Closed(RV-280~292 13건 조치, 종료 뒤 변경 확인 포함), CI `e806590` run `46247359177` 19/19, 외부 소비자 Pass, dot-probe 영향 없음, EV-145·146 |

## 완료 기준

- [x] 골든·기존 facade 회귀가 수정 없이 Pass(`Plan` 예약 바이트는 TASK-048 F1 조건대로 단계 1 전 대비 1회 갱신·리뷰 근거 기록, EV-144·146).
- [x] 경우표·격리 시험 Pass, 외부 소비자 빌드 통과.
- [x] 독립 리뷰 Pass(지적 조치 포함), EV(EV-144~146).
