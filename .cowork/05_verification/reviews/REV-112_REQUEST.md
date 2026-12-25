# REV-112 리뷰 요청 — TASK-060 S1b `idle_wait` 기본값 500 µs

| 항목 | 내용 |
|---|---|
| 요청 일자 / 요청자 | 2026-12-22 / lim8603(프로젝트 오너), 작성 AI 개발 세션(`orca_session_id:636bae97-1826-4787-82fd-ad713ad14b97`) |
| 받는 쪽 | 독립 리뷰 전용 세션(`orca_session_id:0a3f4ad9-4eb0-451b-aa1b-a028a8f92eaa`) — 제품 코드·시험·스크립트·CI 수정 금지(지적만) |
| 대상 | [TASK-060](../../04_implementation/tasks/TASK-060.md) S1b: `logger/budget.rs` 기본값·rustdoc, `tc_015_config.rs`, 하네스 도움말, CHANGELOG, API §18, 원자료 `perf_runs/task060-s1-2026-12-22/runs.jsonl`의 `idle-*`·`load-*` 9줄 |
| 기준 | `git diff 44ed1fa8..38a8006c`(코드), 문서는 브랜치 `feature/task-060-s1b-idle-wait` 끝까지 |
| 결과물 | 이 폴더에 `REV-112_TASK060_S1B_REVIEW.md`, 지적 번호는 `RV-448`부터. 형식은 [REV-111](REV-111_TASK060_S1_REVIEW.md)과 같게(작은 변경이니 짧게) |
| 상태 동기화 | 리뷰 문서와 [project_state.md](../../06_evolution/project_state.md)만 커밋, push하지 않는다. 작업 트리의 브랜치를 바꾸지 않는다 |
| 회신 | Orca 메시지로 개발 세션(`636bae97`)에 종합 판정·P1/P2/P3 수·커밋 |

## 1. 무엇을 보나

1. 기본값에 기대던 곳이 남았는가(코드·시험·문서·다른 crate·예제). 1 ms를 하한이나 전제로 쓰는 곳이 있는가.
2. 비교 표와 CHANGELOG의 숫자가 원자료와 맞는가. 표본 수(유휴 1회, 부하 3회)와 조건(tmpfs, 20 s)이 과장 없이 적혔는가.
3. Windows·macOS에서 500 µs 수면이 뜻하는 것(실제 수면 길이, 유휴 CPU)에 대한 설명이 필요한가.

## 2. 범위 밖

- 값 자체의 선택(Human 결정). README 처리량 표·K12 갱신(S3에서 재측정 뒤).
