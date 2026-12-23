# REV-117 리뷰 요청 — TASK-060 S3 처리량 재측정과 README 표

| 항목 | 내용 |
|---|---|
| 요청 일자 / 요청자 | 2026-12-24 / lim8603(프로젝트 오너), 작성 AI 개발 세션(`orca_session_id:be29d737-cd42-4903-a19a-81fedc8e9d9f`) |
| 받는 쪽 | 독립 리뷰 전용 세션(`orca_session_id:98cdd0cb-a5ef-42f0-aefe-4472b8b43958`) — 제품 코드·시험·스크립트·CI 수정 금지(지적만) |
| 대상 | README 「Network output throughput」, client README 창 안내의 실제 네트워크 값, CHANGELOG 0.2.0 「Known issues」, 릴리즈 노트 K12·K15, [TASK-060](../../04_implementation/tasks/TASK-060.md) 「S3」, [EV-183](../verification_evidence.md#ev-183), [perf_runs/task060-s3/](../perf_runs/task060-s3/report.md) |
| 기준 | `git diff d0a6a142..feature/task-060-s3-remeasure`(이 요청서 커밋까지). 제품 코드 변경은 없어야 한다 |
| 결과물 | 이 폴더에 `REV-117_TASK060_S3_REVIEW.md`, 지적 번호는 `RV-464`부터. 형식은 [REV-116](REV-116_TASK060_S2C_REVIEW.md)과 같게 |
| 상태 동기화 | 리뷰 문서와 [project_state.md](../../06_evolution/project_state.md)만 커밋, push하지 않는다. 작업 트리의 브랜치를 바꾸지 않는다 |
| 회신 | Orca 메시지로 개발 세션(`be29d737`)에 종합 판정·P1/P2/P3 수·커밋 |

**실행 제한:** 2026-12-24 03:50 KST까지 같은 PC에서 4시간 시험이 돈다. 그때까지 빌드·시험·측정을 하지 않고 문서와 원자료 대조만 한다. `/data/db`에는 쓰지 않는다.

## 1. 무엇을 보나

1. **숫자:** README 표·각주·본문의 모든 값이 JSONL과 맞는가. 단위 환산과 반올림 포함.
2. **값 고르기:** 60 s로 확인되지 않은 값이 확인된 것처럼 읽히는 칸이 있는가. 4 KiB의 갈린 두 탐색, 64 KiB 파일 + 네트워크 칸의 표현이 맞는가.
3. **이어 재기:** 1차 중단과 2차(systemd 서비스) 사이의 조건 차이가 결과를 섞어 쓰지 못할 정도인가.
4. **64 KiB 거절의 설명:** 보관 한도·파일 교체 시점과 겹친다는 주장이 원자료로 성립하는가. 다른 설명이 있는가.
5. **남은 옛 문구:** 고친 표와 어긋나는 문장이 README·CHANGELOG·릴리즈 노트·계약에 남았는가.

## 2. 범위 밖

- 64 KiB 거절의 수정, 4 KiB 추가 개선, NFR-009 수락 판단(Human), 진행 중인 4시간 시험.
