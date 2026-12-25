# REV-110 리뷰 요청 — TASK-060 S0 처리량 상한 원인 계측

| 항목 | 내용 |
|---|---|
| 요청 일자 / 요청자 | 2026-12-21 / lim8603(프로젝트 오너), 작성 AI 개발 세션(`orca_session_id:4229e74d-5bbe-4266-850b-908e0b7efd2d`) |
| 받는 쪽 | 독립 리뷰 전용 세션(`orca_session_id:27bca39c-b9ba-4b10-8a8a-65a913d3e34c`) — 제품 코드·시험·스크립트·CI 수정 금지(지적만) |
| 대상 | [TASK-060](../../04_implementation/tasks/TASK-060.md) S0: `profiling` feature 안 계측(core `profiling.rs`·`capture`·`pool/storage.rs`·`pool/mod.rs`·`logger/host.rs`·`routing`·`adapters/remote/hub.rs`, client `transport.rs`), 시험, 하네스 플래그, 원자료·보고서 `perf_runs/task060-s0-2026-12-21/`, EV-177 |
| 기준 | 브랜치 `feature/task-060-s0-cause`. `git diff 8dabf91e..feature/task-060-s0-cause` |
| 결과물 | 이 폴더에 `REV-110_TASK060_S0_REVIEW.md`(초기 상태 `Open`), 지적 번호는 `RV-439`부터. 형식은 [REV-109](REV-109_TASK059_V0_2_0_REVIEW.md)와 같게 |
| 상태 동기화 | 리뷰 문서와 [project_state.md](../../06_evolution/project_state.md)만 커밋, push하지 않는다 |
| 회신 | Orca 메시지로 개발 세션(`4229e74d`)에 종합 판정·P1/P2/P3 수·커밋 |

## 1. 무엇을 보나

1. **기본 빌드 무영향:** feature `profiling`을 끄면 추가 코드·필드·시계 읽기가 컴파일되지 않는가. RT 경로(`try_acquire`·`try_record_raw`·슬롯 반납)에 켰을 때도 대기·할당·잠금이 생기지 않는가(원자 연산의 순서·비용 포함).
2. **메모리 계획:** 계측 도장으로 `storage::Slot`이 커져, 계획 계산에서 `PROFILING_BYTES`를 뺐다(`pool/mod.rs`). feature를 켜면 실제 힙이 계획보다 슬롯당 8 B 크다. 이 처리가 예약 정확성 원칙과 맞는가, 다른 방법이 필요한가.
3. **계측의 정확성:** 단계 경계(Loaned·Queued·InUse·ReturnPending, BatchHold·BatchWrite, client AckQueue·AckRpc·ReapLag·Cycle)와 거절 분류(Pool·Quota·Queue·Completion)가 코드의 실제 경로와 맞는가. 보고서의 판정이 이 계측과 원자료(`runs.jsonl`)로 뒷받침되는가.
4. **판정의 정직성:** 「확정」·「부분」·「미확인」 구분이 20 s·1~3회 반복이라는 근거 크기에 비해 과하지 않은가. 하네스 대기열 4가 하네스 선택인 점이 결론(제품 결함)에 어떻게 걸리는가.
5. **하네스:** 새 플래그 검증·기본값 불변, K14 시험 하한을 0으로 바꾼 섹션이 정당한가(`tc_015_network.rs`).

## 2. 범위 밖

- 수정(S1·S2)과 그 설계. SSD 측정.
