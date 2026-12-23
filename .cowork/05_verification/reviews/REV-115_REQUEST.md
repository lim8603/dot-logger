# REV-115 리뷰 요청 — TASK-060 S2b client 읽기 양보

| 항목 | 내용 |
|---|---|
| 요청 일자 / 요청자 | 2026-12-23 / lim8603(프로젝트 오너), 작성 AI 개발 세션(`orca_session_id:413dc19e-b67c-4a4c-a191-2e1641440b5c`) |
| 받는 쪽 | 독립 리뷰 전용 세션(`orca_session_id:98cdd0cb-a5ef-42f0-aefe-4472b8b43958`) — 제품 코드·시험·스크립트·CI 수정 금지(지적만). 이 세션은 첫 1초 유실 조사에 참여했다(§1-5) |
| 대상 | [TASK-060](../../04_implementation/tasks/TASK-060.md) S2b: client `transport.rs`(`ConnectionIo`·`READ_BURST`), 시험, CHANGELOG, EV-181, 원자료 `perf_runs/task060-s2b-2026-12-23/` |
| 기준 | `git diff 8b5b5b5d..feature/task-060-s2b-client-read-yield`(코드 커밋 `28647dec`) |
| 결과물 | 이 폴더에 `REV-115_TASK060_S2B_REVIEW.md`, 지적 번호는 `RV-454`부터. 형식은 [REV-114](REV-114_TASK060_S2_REVIEW.md)와 같게 |
| 상태 동기화 | 리뷰 문서와 [project_state.md](../../06_evolution/project_state.md)만 커밋, push하지 않는다. 작업 트리의 브랜치를 바꾸지 않는다 |
| 회신 | Orca 메시지로 개발 세션(`413dc19e`)에 종합 판정·P1/P2/P3 수·커밋 |

## 1. 무엇을 보나

1. **깨우기:** `Pending`을 돌려줄 때 깨우기가 빠지는 경로가 있는가(소켓 준비 상태, 연결 종료 `ConnectionState::close`, 멀티 스레드 runtime, tokio 밖에서 poll).
2. **지연:** `yield_now`가 깨우기를 미루므로, 다른 작업이 많은 runtime에서 읽기가 오래 밀릴 수 있는가. TLS 연결과 작은 기록에서의 영향.
3. **시험:** 결함을 실제로 잡는가, 스케줄 순서나 실시간에 기대는가, Windows·macOS에서 흔들릴 여지.
4. **`READ_BURST = 4`의 근거:** 주석과 비교 자료(표본 수)가 맞는가.
5. **판정의 정직성:** TASK-060 「S2b」의 원인 A·B, 드문 유실의 「추정」, 첫 1초와 `ledger` 락에 대한 판정이 원자료와 맞는가. 이 세션이 낸 조사 결과도 똑같이 의심해 볼 것.

## 2. 범위 밖

- 기본 수신 창 크기(Human 결정 대기), `ledger` 락 횟수 축소 설계, S3 재측정.
