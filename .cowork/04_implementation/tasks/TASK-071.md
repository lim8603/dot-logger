# TASK-071 — v0.3.0 릴리즈

| 항목 | 값 |
|---|---|
| Intent / Milestone | INT-001 / MS-010 |
| 요구사항 | NFR-004 NFR-007 |
| 담당 | AI |
| 상태 | Done(2026-12-30) |
| 마지막 갱신일 | 2026-12-30 |
| 다음 액션 | 없음. 브랜치 정리는 이월 T10 |
| 의존 | TASK-063 · 065 · 067 · 068 · 069 · 070 |

dot-probe에 적용(TASK-026)하기 전에 새 버전을 낸다(2026-12-29 Human 「응, 새 버전 먼저 내자」). 이름은 `v0.3.0`이다(2026-12-29 Human 「응, v0.3.0으로 해줘」). CLI `recover`의 종료 코드가 바뀌어 깨지는 변경이므로 minor를 올린다.

## 작업 단계

| 단계 | 할 일 | 종료 상태 | 상태 |
|---|---|---|---|
| S1 | 버전과 공개 문서 | 버전 0.3.0(`Cargo.toml` · vendor crate · `Cargo.lock`), CHANGELOG `[0.3.0]`, README, 성능 문서의 기준, 릴리즈 노트. v0.2.0과의 호환(원격 양방향, 파일 양방향)과 속도 비교. 로컬 전체 검사 | Done(2026-12-29). [확인한 것](../../05_verification/perf_runs/task071-2026-12-29/notes.md), 전체 검사 16/16 |
| S2 | 독립 리뷰 | Pass | Done([REV-151](../../05_verification/reviews/REV-151_TASK071_V0_3_0_RELEASE_REVIEW.md) 1차 재확인 Pass) |
| S3 | CI와 main 머지 | `release/0.3.0`의 CI가 세 OS에서 통과(macOS는 손으로 돌림). 4 KiB 재생 호출의 p99 증가는 Human이 받아들였다(2026-12-29 「응, 받아들이고 v0.3.0에 넣어줘」). **main 머지는 Human 승인** | `release/0.3.0`(`ff0cb763`) CI `52520055312`(Linux · Windows) · `52520060882`(macOS) 통과. macOS는 러너를 못 받은 작업만 여러 번 다시 돌렸다. main 머지 2026-12-29 Human 「CI 통과하면 main에 합쳐줘」 |
| S4 | 공개 | Human 승인(2026-12-29 「응, main CI 통과하면 공개까지 이어서 해줘, 그리고 오늘은 거기서 마무리하자」) 뒤 주석 태그 `v0.3.0`, GitHub pre-release, 태그로 받는 소비자 빌드, `main` → `develop` 역머지, 릴리즈 브랜치 정리(이월 T10) | Done([EV-198](../../05_verification/verification_evidence.md#ev-198)). 릴리즈 브랜치는 남겨 둠(T10에서 함께) |

## 하지 않는 것

- crates.io에 올리지 않는다(TASK-026 뒤).
- 24시간 시험 · 4시간 혼합 시험 · 장애 주입은 다시 하지 않는다. 1.0.0 직전(이월 T8)에 한다. 공개 문서에는 0.1.1의 결과라고 적는다.
