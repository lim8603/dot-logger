# TASK-053 — MS-013 단계 5: 무손실 최대 처리량 측정·공개, H6 확정

| 항목 | 값 |
|---|---|
| Intent / Milestone | INT-001 / [MS-013](../milestones/MS-013.md) 단계 5 |
| Story | US-001·004 |
| 요구사항 | NFR-009, H6 — [TC-015](../../05_verification/test_case.md#tc-015--출력-구성네트워크-전용전송-스위치) 5단계 |
| 설계 | MS-013 §8.2 |
| ADR | [ADR-017](../../03_design_artifacts/adrs/ADR-017_output_model_copy_observer.md) |
| 담당 | AI |
| 상태 | Planned |
| 마지막 갱신일 | 2026-11-28 |
| 다음 액션 | S1 — TASK-052 Done 뒤 |
| 의존 | TASK-052 |
| 예상 소요 | 3~4 인일 + 실행 1~2시간(TASK-048 S6 재산정 2026-11-29: K14 네트워크 기록당 비용 분해, legacy tap 기준선은 EV-143에 있음) |

## 작업 단계

| 단계 | 목표 | 종료 상태 | 상태 |
|---|---|---|---|
| S0 | MS-013 상태기계 그림 | core·발행 셀·네트워크·tap의 `Closed` AND, 명령 셀, hub 기록 상태, 구독 상태를 Mermaid 상태 그림으로 그려 MS-013 §5.6·§5.9 기존 표에 연결(새 표 아님). 측정 구간(S1 관측점)을 이 그림의 전이에 맞춘다 — 2026-12-18 「TASK-052 뒤 정리 후보」 ② 판단(Human 「권고대로」) | Planned |
| S1 | 측정 하네스 | 공통 관측점 4개(legacy tap·새 경로), 새 경로 관측점(L1 `observed`·L3 `offered`·링·구독 큐 길이), 무손실 판정 자동화(손실 계수 0·큐 60 s 기울기 ≤ 0), 기록당 비용 분리. 짧은 시험 실행으로 하네스 검증. REV-084 반영: **생성·수락·완료(파일)·수신을 독립 집계**하고 logger 종료 뒤 배출까지 관측을 닫지 않음(spike `tap_baseline`은 수락 = 생성으로 합치고 종료 전에 닫았음 — RV-274), 채널을 합친 입력 순서를 한 생성기가 정함·포화에서 크기 비율 기록, 60 s 동안의 파일 완료율을 직접 측정하고 `Shutdown::is_success()`로 판정(RV-273). legacy tap 구독자는 수신 창·`handoff` 방식을 조건으로 기록 | Planned |
| S2 | 실행 | 기록 크기 64 B·256 B·4 KiB·64 KiB·1 MiB, 루프백(1 GbE는 장비가 있을 때), H6 확정 판정(0.8P·포화 감소 ≤ 10%) — P는 후보 부하의 지속·반복 시험으로 확정(EV-142의 k 58은 1차 표본, RV-273). SSD 쓰기 0(tmpfs), **1~2시간 — 시작 전 시간·쓰기량 알림** | Planned |
| S3 | 공개·마감 | README 처리량 표와 조건(구독 수·ACK 창·payload·링크·TLS·CPU·affinity·커널·EV-130 잡음), EV, NFR-009 수락 | Planned |

## 완료 기준

- [ ] 크기별 무손실 최고 속도와 조건 표를 README에 공개, EV.
- [ ] H6 확정 판정을 기록(탈락하면 Human 보고).
