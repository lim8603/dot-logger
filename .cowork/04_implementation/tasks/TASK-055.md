# TASK-055 — v0.2.0-alpha.1 릴리즈

| 항목 | 값 |
|---|---|
| Intent / Milestone | INT-001 / MS-010 1b |
| Story | US-001·003·004 |
| 요구사항 | NFR-004 NFR-007 (포함 기능: FR-019a·020~023·NFR-010) |
| 설계 | [릴리즈 노트 §버전·호환 정책](../../07_delivery/release_note.md#버전호환-정책) · [MS-010](../milestones/MS-010.md) · [MS-013 §7.1](../milestones/MS-013.md#71-task와-일정-2026-11-28-등록)(단계 2~4 뒤 0.2.0-alpha 여부) |
| ADR | ADR-009 개정 2 · ADR-017~019 |
| 담당 | AI |
| 상태 | Done(2026-12-19) — **2026-12-21 Human 결정으로 태그 `v0.2.0-alpha.1`·pre-release 삭제, [TASK-059](TASK-059.md) `v0.2.0`으로 대체** |
| 마지막 갱신일 | 2026-12-19 |
| 다음 액션 | 없음 — 완료. 다음 alpha 때 아래 「다음 alpha 때」 |
| 의존 | TASK-052 |
| 예상 소요 | 0.5 인일 |

## 배경

MS-013 단계 0~4(TASK-048~052)가 끝나 0.2.0-alpha(「DB 조합 미포함」)를 낼지 정할 차례였고, 2026-12-18 Human이 「다음순서, 버전하나 내자」로 정했다. 절차는 [TASK-041](TASK-041.md) v0.1.1을 따른다.

**결정(AI, 2026-12-18) — 버전 문자열 `0.2.0-alpha.1`**(2026-12-21 철회 — Human이 따로 정한 적 없는 꼬리표였음, TASK-059): 0.1 대비 공개 API가 깨져 minor, DB 조합(TASK-054)·처리량 공개(TASK-053) 전이라 alpha, `.1`은 다음 alpha와 순서를 맞추려고. 태그 전 Human 확인 때 바꿀 수 있다(문자열 치환 + 재리뷰).

## 작업 단계

| 단계 | 목표 | 종료 상태 | 상태 |
|---|---|---|---|
| S1 | 공개 문서·버전 | `CHANGELOG.md` `[0.2.0-alpha.1]` 절(소개·설치 태그·범위 밖·Verified·Known issues), README 상태·설치 태그·검증 절(시험 수, 장시간 근거가 0.1.1임, 아직 안 한 것), 릴리즈 노트 v0.2.0-alpha.1 절, `workspace.package.version`·vendor 별칭 crate와 그 의존 선언 0.1.1 → 0.2.0-alpha.1, `Cargo.lock`(`cargo update --workspace`, 워크스페이스 crate 8개만). 로컬 fmt·Clippy·두 Rust 전체 시험·외부 소비자·rustdoc | Done(로컬, 2026-12-18 — EV-166) |
| S2 | 독립 리뷰 | REV-098 Pass, 지적 모두 처리 | **Done**(2026-12-18 — 리뷰 세션 `2a4e063e`, 최초 Conditional P2 3·P3 3 → `6f55e83` → 1차 재확인 Pass `5c63d2c`) |
| S3 | 릴리즈 커밋 CI | main 반영·main CI 19/19 | **Done**(2026-12-18 — main `75ebea7..5c63d2c`, main CI `50302642968` 19/19, 23:29 KST) |
| S4 | 태그·pre-release | 주석 태그 `v0.2.0-alpha.1`, GitHub pre-release, 태그 소비자 빌드. 외부 공개 동작이라 Human 확인 뒤 실행 | **Done**(2026-12-19 — Human 「권고대로, 태그 달고 pre-release 올려」. 태그 `v0.2.0-alpha.1` → main `8589b3c`(main CI `50324450697` 19/19, 릴리즈 커밋 `5c63d2c` 뒤는 시험·문서만), [pre-release](https://github.com/lim8603/dot-logger/releases/tag/v0.2.0-alpha.1) 2026-12-18 22:24 UTC — CHANGELOG 날짜 2026-12-18과 UTC 날짜가 같아 날짜 커밋 없음, 태그 소비자 Pass — [EV-168](../../05_verification/verification_evidence.md#ev-168)) |

## 다음 alpha 때

- `workspace.package.version`과 함께 `Cargo.toml`의 `mcap` 의존 `version`·`vendor/mcap-0.26.0/Cargo.toml`을 올린다(REV-098 후속 의견).

## Human 확인 필요 사항

- ~~S4 태그·pre-release 공개(외부 공개 동작). 버전 문자열도 그때 확인.~~ 2026-12-19 Human 「권고대로, 태그 달고 pre-release 올려」 — 버전 문자열 `0.2.0-alpha.1`·태그 대상 main 그대로.

## 완료 기준

- [x] 릴리즈 커밋 CI Pass, 독립 리뷰 Pass, 태그 소비자 빌드 확인, Human 확인, EV(EV-166·168).
