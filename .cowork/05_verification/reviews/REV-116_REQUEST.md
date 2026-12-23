# REV-116 리뷰 요청 — TASK-060 S2c 수신 창 안내·하네스 윈도우 지원

| 항목 | 내용 |
|---|---|
| 요청 일자 / 요청자 | 2026-12-23 / lim8603(프로젝트 오너), 작성 AI 개발 세션(`orca_session_id:413dc19e-b67c-4a4c-a191-2e1641440b5c`) |
| 받는 쪽 | 독립 리뷰 전용 세션(`orca_session_id:98cdd0cb-a5ef-42f0-aefe-4472b8b43958`) — 제품 코드·시험·스크립트·CI 수정 금지(지적만). 이 세션은 드문 멈춤 조사를 했다(§1-4) |
| 대상 | [TASK-060](../../04_implementation/tasks/TASK-060.md) S2c·윈도우 측정: client README 「Choosing the receive window」, README, `NetworkOutput::window` 문서, 시험 `a_larger_window_admits_what_the_default_refuses`, 하네스 윈도우 지원(`tests/throughput/src/`), EV-182, `perf_runs/task060-windows-2026-12-23/` |
| 기준 | `git diff feature/task-060-s2b-client-read-yield..feature/task-060-s2c-window-256`(최종 diff로 본다 — 256칸 기본은 넣었다가 되돌려 제품 동작 변경은 없어야 한다) |
| 결과물 | 이 폴더에 `REV-116_TASK060_S2C_REVIEW.md`, 지적 번호는 `RV-457`부터. 형식은 [REV-115](REV-115_TASK060_S2B_REVIEW.md)와 같게 |
| 상태 동기화 | 리뷰 문서와 [project_state.md](../../06_evolution/project_state.md)만 커밋, push하지 않는다. 작업 트리의 브랜치를 바꾸지 않는다 |
| 회신 | Orca 메시지로 개발 세션(`413dc19e`)에 종합 판정·P1/P2/P3 수·커밋 |

## 1. 무엇을 보나

1. **되돌림:** 제품 코드 동작이 S2b와 같은가. 256칸을 전제한 문구가 README·CHANGELOG·계약·릴리즈 노트·rustdoc에 남지 않았는가.
2. **안내의 정확성:** 창 계산식, 표의 수치와 표본, 코드·옵션 파일 예가 실제 API와 맞는가. PC 한 대의 측정이라는 한계가 드러나는가.
3. **하네스:** 윈도우 지원이 리눅스의 안전 검사(출력 디렉터리)와 동작을 바꾸지 않는가.
4. **판정의 정직성:** TASK-060의 드문 유실·윈도우 서술이 원자료(`rare-stop/`, `rate.jsonl`, `tcp-stall.txt`, `sockets.txt`)와 맞는가. 자기 조사 결과도 똑같이 의심해 볼 것.

## 2. 범위 밖

- 윈도우 루프백 TCP가 커널 안에서 멈추는 이유, 실제 네트워크 측정, S3 재측정.
