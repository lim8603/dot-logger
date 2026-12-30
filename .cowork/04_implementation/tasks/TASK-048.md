# TASK-048 — MS-013 단계 0: 레거시 고정·spike·H6 1차 판정

| 항목 | 값 |
|---|---|
| Intent / Milestone | INT-001 / [MS-013](../milestones/MS-013.md) 단계 0 |
| Story | US-001·003·004 |
| 요구사항 | FR-019a·021·022·023(조기 확인), NFR-009(H6) — [TC-015](../../05_verification/test_case.md#tc-015--출력-구성네트워크-전용전송-스위치) 0단계 |
| 설계 | MS-013 §5.1(경우표)·§5.6(명령 결과표)·§5.9(종료 판정표)·§7 단계 0·§8.2 H6 프로필 |
| ADR | [ADR-017](../../03_design_artifacts/adrs/ADR-017_output_model_copy_observer.md)·[ADR-019](../../03_design_artifacts/adrs/ADR-019_transmission_switch_wire.md) |
| 담당 | AI |
| 상태 | Done |
| 마지막 갱신일 | 2026-11-29 |
| 다음 액션 | 완료(2026-11-29). 독립 리뷰 [REV-084](../../05_verification/reviews/REV-084_TASK048_STAGE0_REVIEW.md) Closed(RV-270~279 10건 조치·확인). 다음은 TASK-049 — **G0 단계 1 착수 승인 Human 확인 뒤** |
| 의존 | TASK-041(Q1) |
| 예상 소요 | 3~4 인일 |

## 목표

리팩토링 전에 지금 동작을 골든으로 고정한다. 구현으로만 확인할 수 있는 설계 가정은 **제품 코드 밖 spike**로 먼저 확인한다. 복사 observer가 파일에 주는 영향(H6)을 1차 판정해, 단계 1에 들어갈지(go/no-go) 정한다.

## 작업 단계

| 단계 | 목표 | 종료 상태 | 상태 |
|---|---|---|---|
| S1 | 레거시 골든 | 대표 구성의 `Plan` 산식, 출력 ID·주기 sync 도달(barrier 순서는 기존 `tc_003_control`·`tc_004_storage`가 지킴 — REV-084 RV-275), 부분 쓰기 tap prefix, 시작 실패 정리, 파일 내구성을 고정하는 시험이 지금 코드에서 두 Rust Pass. 단계 1·2는 이 시험을 **수정하지 않고** 통과해야 한다(예외: 아래 F1 결정의 `Plan` 예약 바이트 1회 갱신) | Done(2026-11-28) — 골든 6개, [EV-137](../../05_verification/verification_evidence.md#ev-137). CI `2017ae3` run `46153930518` 19/19(macOS 실측 `Plan` 값 포함) |
| S2 | spike ①②⑤ — observer 복사·예산·경우표 | 제품 코드 밖(spike 브랜치, 병합 안 함)에서 확인: dispatcher 분배 안 복사의 `SharedPayload` 수명 0턴, tracked target 0개 구성의 completion·sync·loss bank 동작(K12), 복사 예산 드롭, §5.1 경우표 ①~⑤(혼합 구성의 ② 채널 불변 포함). 판정을 EV에 기록 | Done(2026-11-29) — ①②⑤ 합격, [EV-139](../../05_verification/verification_evidence.md#ev-139). 로컬 spike `8b4d7f3`(병합·push 안 함). **F1: 설계의 `Route.observe`·Router 필드가 골든 `Plan` 예약 바이트를 바꿈(+88~106 B, 6/6 구성, 산식 값 불변) → 2026-11-29 Human 승인(A안, 아래)** |
| S3 | spike ③ — 명령 CAS·제어 영역 | §5.6 명령 결과표 경로별 결과 하나, CAS 직후 host 정지 → 기한 + 100 ms 반환·재개 뒤 효과 1회, 커밋 전 host 종료 → `WorkerFailed`·효과 0, epoch 게시 전후 host 종료 → `HostFailed`/`Applied`, IO panic(`worker_failed`만) 중 `Committed` → `Applied` | Done(2026-11-29) — 6개 조건 합격, [EV-140](../../05_verification/verification_evidence.md#ev-140). 로컬 spike `d0fd480`(독립 모델, 병합·push 안 함). 돌연변이 4개 검출, 결정적 훅 필요성 확인 |
| S4 | spike ④ — 호출자 감독 종료 | §7 단계 0 ④ 목록 전부(무보고 host → `Unresponsive`, `finish` 실패·지연, `finish` 대기 중 host 기한 보고 1회, 봉인 잠금 실패 턴, 발행 셀 기록 전 IO 정지, 네트워크 스레드 panic의 host 정산, 회수 지연, 모드 4종의 `Closed` 조건과 보고 값) | Done(2026-11-29) — ④ 10개 합격, [EV-141](../../05_verification/verification_evidence.md#ev-141). 로컬 spike `86084cc`(독립 모델, 병합·push 안 함). 돌연변이 6개 검출 |
| S5 | H6 1차 판정·기준선 | §8.2 H6 프로필로 P, 0.8P, 포화 감소 측정(tmpfs, SSD 쓰기 0, 30분 이내). Windows·macOS 새 스레드 대기 방식의 깨우기 측정. legacy tap 처리량 기준선. **go/no-go를 Human에게 보고**(탈락하면 단계 1 전에 설계 재검토 → 정정 ADR) | Done(2026-11-29) — **H6 1차 합격**(2026-11-29, [EV-142](../../05_verification/verification_evidence.md#ev-142)): P = k 58(112 MB/s), 0.8P·P 모두 observer 무손실, 포화 감소 −5.1%. 로컬 spike `6b1d755`. legacy tap 기준선(k 0.9·1.74 MB/s 무손실 상한)·K11 깨우기(이벤트 깨우기 필요) [EV-143](../../05_verification/verification_evidence.md#ev-143). G0: H6 1차 합격, **단계 1 착수 승인은 Human 확인 대기**(REV-084 의견, EV-143 정정) |
| S6 | 마감·재산정 | spike 결과로 단계 1~5 인일·스텝을 다시 산정해 MS-013·TASK-049~053 갱신. 골든 커밋, 두 Rust 회귀·Clippy·CI Pass, EV, 자가검토 | Done(2026-11-29) — 남은 단계 1~5 = 20~24 인일(이전 17~21), MS-013 §7·§7.1·K11·K12·K14와 TASK-049~053 갱신. main 두 Rust 각 757 Pass·Clippy Pass([EV-143](../../05_verification/verification_evidence.md#ev-143)). 자가검토 → 독립 리뷰 REV-084 |

## S1 결과(2026-11-28)

- 골든 파일: `crates/dot-logger/tests/tc_015_golden.rs`(`Plan` 6구성·출력 ID/네임스페이스/내구성·주기 sync 전 출력·뒤 출력 시작 실패 정리), `crates/dot-logger-client/tests/tc_015_golden_tap.rs`(tap 첫 파일 출력만·부분 쓰기 prefix). 공개 관측점만 써서 내부 리팩토링에 묶이지 않는다.
- 기존 시험이 이미 고정한 것은 다시 만들지 않았다: 라우팅 기본(`tc_013_routing` f16), bind 실패·host 시작 실패 listener 닫힘(`facade_remote` f13), 디렉터리 없음·이름 중복·링 크기(`tc_013_facade` f21·f23·f24·f44), 기한 초과·파일 실패(f4·f5).
- **발견:** 보존 가득 참 배치에서 flush로 파일에 확정된 `written..appended` 기록이 tap으로 복사되지 않음(구독자가 Gap 없이 놓침, EV-137). 골든은 prefix 불변식으로 두 동작을 모두 허용. 2026-11-28 Human 「지금 고쳐줘」 → 수정·f13 시험([EV-138](../../05_verification/verification_evidence.md#ev-138)).

## Human 확인 필요 사항

- ~~**F1(S2, EV-139):** 골든 `Plan`은 core 구조체 크기(`size_of::<Route>()` × route 수, Router·Dispatcher)를 예약 바이트로 고정한다. observer 필드를 넣으면 6개 구성 모두에서 `total`·`output`·`required`가 +88~106 B 바뀐다(`control`·나머지 필드 불변). 「골든 수정 없이」 규칙을 이 바이트 차이에 한해 완화할지, 크기를 유지하는 설계로 바꿀지 정한다(H).~~ → **2026-11-29 Human 「승인」(F1, EV-139):** 단 하나의 예외로, 단계 1의 observer 도입 때 `Plan` 골든의 `required`·`total`·`output` 기대값을 **한 번** 갱신할 수 있다. `control`은 `Registry::required` 등에서 실제 차이가 입증될 때만 포함한다. 기대값은 제품 `size_of` 산식을 재사용하지 않는 고정값이고, 구성·플랫폼별 변경 전후 값, 타입별 크기 차이 × 수량, 예산 산식 파급(고정 총예산은 그대로 검증, 자동 총예산은 필요량과 10% 올림 여유를 각각 대조)을 단계 1 독립 리뷰에 남긴다. 나머지 필드·비교 방식·다른 골든·기존 회귀는 그대로 통과해야 한다. 새 고정값은 macOS arm64 포함 CI 두 Rust에서 확인하고, 최종 바이트는 단계 1 후보에서 확정한다(spike 수치 아님).

- S5 H6 판정이 탈락이거나 경계에 걸리면 진행 여부를 결정한다(H).
- 실행이 30분이나 쓰기량 예상을 넘으면 먼저 알리고 승인을 받는다.

## 완료 기준

- [x] 골든이 커밋되고 현재 코드에서 Pass(EV-137·143).
- [x] spike ①~⑤ 판정과 H6 1차 판정을 EV에 기록(EV-139~143). spike 코드는 제품 브랜치에 병합하지 않는다(로컬 `spike/task-048-s2-observer` `bfa5fa1`. 브랜치는 2026-12-30에 지워 코드는 남아 있지 않다).
- [x] 재산정한 일정이 MS-013에 반영(§7·§7.1).
