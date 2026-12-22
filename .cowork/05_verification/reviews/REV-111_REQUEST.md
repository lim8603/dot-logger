# REV-111 리뷰 요청 — TASK-060 S1 raw 접수 한도 분리·파일 묶음 raw 보유 제한

| 항목 | 내용 |
|---|---|
| 요청 일자 / 요청자 | 2026-12-22 / lim8603(프로젝트 오너), 작성 AI 개발 세션(`orca_session_id:636bae97-1826-4787-82fd-ad713ad14b97`) |
| 받는 쪽 | 독립 리뷰 전용 세션(`orca_session_id:0a3f4ad9-4eb0-451b-aa1b-a028a8f92eaa`) — 제품 코드·시험·스크립트·CI 수정 금지(지적만) |
| 대상 | [TASK-060](../../04_implementation/tasks/TASK-060.md) S1: core `capture/mod.rs`, facade `logger/host.rs`·`logger/budget.rs`, `routing/mod.rs`, `profiling.rs`, 시험, CHANGELOG, API §18.8, EV-178. S0 뒤의 rustdoc 링크 한 줄(`95798bef`)도 포함 |
| 기준 | `git diff 36b91239..3b437a05`(코드), 문서는 브랜치 `feature/task-060-s1-raw-queue-batch` 끝까지 |
| 결과물 | 이 폴더에 `REV-111_TASK060_S1_REVIEW.md`(초기 상태 `Open`), 지적 번호는 `RV-444`부터. 형식은 [REV-110](REV-110_TASK060_S0_REVIEW.md)과 같게 |
| 상태 동기화 | 리뷰 문서와 [project_state.md](../../06_evolution/project_state.md)만 커밋, push하지 않는다. 작업 트리의 브랜치를 바꾸지 않는다 |
| 회신 | Orca 메시지로 개발 세션(`636bae97`)에 종합 판정·P1/P2/P3 수·커밋 |

## 1. 무엇을 보나

1. **접수 한도의 불변조건:** 링 칸 = small + raw일 때, small 기록(중요 포함)과 raw 기록이 서로의 자리를 빼앗을 수 있는 순서가 있는가. `small_accepted`·`consumed.small`의 메모리 순서, 되감김, `try_read`·`try_take_raw`·오류 경로의 반납 순서.
2. **RT 경로 비용:** 추가된 원자 읽기 말고 대기·할당·잠금이 생기지 않는가.
3. **묶음의 raw 보유:** 작성자별 `max(1, raw slots / 2 / 파일 출력 수)`가 여러 작성자·여러 출력·IO 스레드 여럿·라우팅이 갈리는 경우에도 풀 고갈을 막는가. 출력이 많거나 슬롯이 적을 때 쓰기가 지나치게 잘게 쪼개지는 부작용. 실패·패닉·종료 경로에서 계수가 어긋나지 않는가.
4. **메모리 계획:** `input_entry_bytes`·`facade_bytes`가 실제 할당과 같은가. 골든 증가분과 Apple 계산값.
5. **시험:** 새 시험이 결함을 실제로 잡는가(실시간 가정 포함). 전제가 바뀐 기존 시험 5개가 원래 확인하던 것을 잃지 않았는가.
6. **공개 문서:** CHANGELOG의 breaking·Fixed 문구, rustdoc, API 계약이 코드와 맞는가. 효과 표와 원인 2 판정이 원자료로 뒷받침되는가.

## 2. 범위 밖

- 원인 2(host `idle_wait`) 수정, S2 client, 60 s 재측정(S3).
