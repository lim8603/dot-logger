# REV-118 리뷰 요청 — TASK-060 4시간 시험과 락 줄이기 시제품 비교 기록

| 항목 | 내용 |
|---|---|
| 요청 일자 / 요청자 | 2026-12-24 / lim8603(프로젝트 오너), 작성 AI 개발 세션(`orca_session_id:be29d737-cd42-4903-a19a-81fedc8e9d9f`) |
| 받는 쪽 | 독립 리뷰 전용 세션(`orca_session_id:98cdd0cb-a5ef-42f0-aefe-4472b8b43958`) — 제품 코드·시험·스크립트·CI 수정 금지(지적만) |
| 대상 | [EV-184](../verification_evidence.md#ev-184), [perf_runs/task060-soak-2026-12-23/](../perf_runs/task060-soak-2026-12-23/report.md), [perf_runs/task060-lock-2026-12-24/](../perf_runs/task060-lock-2026-12-24/report.md), [TASK-060](../../04_implementation/tasks/TASK-060.md), CHANGELOG의 4시간 시험 문장, 릴리즈 노트 K14 |
| 기준 | `git diff c096b41a..feature/task-060-soak-lock`(이 요청서 커밋까지). 제품 코드 변경은 없어야 한다 |
| 결과물 | 이 폴더에 `REV-118_TASK060_SOAK_LOCK_REVIEW.md`, 지적 번호는 `RV-470`부터. 형식은 [REV-117](REV-117_TASK060_S3_REVIEW.md)과 같게 |
| 상태 동기화 | 리뷰 문서와 [project_state.md](../../06_evolution/project_state.md)만 커밋, push하지 않는다. 작업 트리의 브랜치를 바꾸지 않는다 |
| 회신 | Orca 메시지로 개발 세션(`be29d737`)에 종합 판정·P1/P2/P3 수·커밋 |

## 1. 무엇을 보나

1. **숫자:** 두 보고서의 값이 `soak.json.gz`·`rss-kib.txt`·`runs.jsonl.gz`와 맞는가. 메모리 증가의 설명(표본 192 B/s, 기록당 1비트)이 하네스 코드와 맞는가.
2. **판정:** 「64 B는 줄고 4 KiB는 확인되지 않았다」가 자료로 성립하는가. 다른 읽기가 있는가.
3. **시제품의 안전(정적):** `one-lock.patch`에서 락 순서, 락을 쥔 채 마지막 핸들이 사라지는 경우, 확인 응답 묶음 도중 실패의 정산이 기존과 같은가. 제품에 넣자는 요청은 아니다. 나중에 쓸 때를 위한 확인이다.
4. **한계:** CHANGELOG·K14의 문장이 시험한 조건보다 넓게 읽히지 않는가.

## 2. 범위 밖

- 시제품의 제품 반영 여부(Human), 64 KiB + 파일 거절.

측정은 끝났으므로 빌드·시험을 해도 된다. 할 때는 `flock /tmp/dot-logger-measure.lock`을 잡는다. `/data/db`에는 쓰지 않는다.
