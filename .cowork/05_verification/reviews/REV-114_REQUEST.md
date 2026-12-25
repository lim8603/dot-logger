# REV-114 리뷰 요청 — TASK-060 S2 수신 창 정체(ACK) 수정

| 항목 | 내용 |
|---|---|
| 요청 일자 / 요청자 | 2026-12-22 / lim8603(프로젝트 오너), 작성 AI 개발 세션(`orca_session_id:636bae97-1826-4787-82fd-ad713ad14b97`) |
| 받는 쪽 | 독립 리뷰 전용 세션(`orca_session_id:0a3f4ad9-4eb0-451b-aa1b-a028a8f92eaa`) — 제품 코드·시험·스크립트·CI 수정 금지(지적만). 이 세션은 원인 조사에도 참여했다(아래 §1-6) |
| 대상 | [TASK-060](../../04_implementation/tasks/TASK-060.md) S2: client `transport.rs`(ACK RPC 회수), server `adapters/remote/server.rs`(`serving_runtime`·vectored write·`BURST_FRAMES`), `logger/remote.rs`, 시험, CHANGELOG, 원자료 `perf_runs/task060-s2-2026-12-22/` |
| 기준 | `git diff develop..feature/task-060-s2-client-ack`(코드 커밋 `2e2c4161`·`5e87ead2`·`c2983bef`) |
| 결과물 | 이 폴더에 `REV-114_TASK060_S2_REVIEW.md`, 지적 번호는 `RV-450`부터. 형식은 [REV-111](REV-111_TASK060_S1_REVIEW.md)과 같게 |
| 상태 동기화 | 리뷰 문서와 [project_state.md](../../06_evolution/project_state.md)만 커밋, push하지 않는다. 작업 트리의 브랜치를 바꾸지 않는다 |
| 회신 | Orca 메시지로 개발 세션(`636bae97`)에 종합 판정·P1/P2/P3 수·커밋 |

## 1. 무엇을 보나

1. **client `next`의 `select!`:** 세 갈래(프레임·가장 오래된 RPC·기한)의 취소 안전성, 우선순위(REV-071 RV-177, REV-096 RV-384·385·386·387)가 유지되는가.
2. **`serving_runtime`의 `event_interval(1)`:** 유휴·저부하 비용, 관리 요청·조회·`remote()` tap에 주는 영향. 고급 사용자가 직접 만든 runtime에서는 적용되지 않는다는 안내가 필요한가.
3. **vectored write:** `LimitedIo`가 알리는 값과 실제 동작, h2의 버퍼 문턱이 1024 → 256으로 바뀌는 것이 메모리 예약(REV-095 RV-378 산식)에 주는 영향.
4. **스트림 양보:** `Pending`을 돌려줄 때 깨우기가 빠지는 경로, 하트비트·End·Gap·종료 프레임의 순서와 지연, tonic 인코더와의 상호작용.
5. **시험:** 새 시험 4개가 결함을 실제로 잡는가, 실시간 가정.
6. **판정의 정직성:** 이 세션이 낸 조사 결과(시작 직후 원인, 8프레임)도 다른 근거와 똑같이 의심해 볼 것. 효과 표의 표본 수, 「미확정」으로 남긴 것, 넣지 않은 `client-yield-unproven.patch`의 서술이 원자료와 맞는가.

## 2. 범위 밖

- 목표 속도(73,500건/s)에서 남은 Gap의 원인 조사, 60 s 재측정(S3).
