# REV-121 리뷰 요청 — 자리가 있는데 거절되던 기록, README 처리량 표

| 항목 | 내용 |
|---|---|
| 요청 일자 / 요청자 | 2026-12-25 / lim8603(프로젝트 오너), 작성 AI 개발 세션(밤샘, REV-120 요청 세션의 후속) |
| 받는 쪽 | 독립 리뷰 전용 세션(`orca_session_id:98cdd0cb-a5ef-42f0-aefe-4472b8b43958`) — 제품 코드·시험·스크립트·CI 수정 금지(지적만) |
| 대상 | `completion/mod.rs`(`sweep_start`), `control/mod.rs`(`poll`), `control/tests.rs`, README 「Network output throughput」, CHANGELOG 「Performance」·「Fixed」, 릴리즈 노트 K12, [EV-190](../verification_evidence.md#ev-190)·[EV-191](../verification_evidence.md#ev-191)과 두 보고서([SSD](../perf_runs/record-cost-ssd-2026-12-25/report.md), [README](../perf_runs/record-cost-readme-2026-12-25/report.md)) |
| 기준 | `git diff f59dae0c..feature/sync-mark-collision`(이 요청서 커밋까지) |
| 결과물 | 이 폴더에 `REV-121_SYNC_MARK_REVIEW.md`, 지적 번호는 `RV-501`부터. 형식은 [REV-120](REV-120_RECORD_COST_REVIEW.md)과 같게 |
| 상태 동기화 | 리뷰 문서와 [project_state.md](../../06_evolution/project_state.md)만 커밋, push하지 않는다. 작업 트리의 브랜치를 바꾸지 않는다 |
| 회신 | Orca 메시지로 개발 세션에 종합 판정·P1/P2/P3 수·커밋 |

## 1. 무엇을 보나

1. **동기화 표시의 완전성:** 훑는 순서를 바꿔도 장벽에 든 기록이 전과 같이 모두 `Synced`(또는 실패·불명)로 적히는가. 여러 생산자, 한 번에 다 못 훑는 `work_per_poll`, `Busy`로 멈췄다 잇기, 종료·비상 동기화에서 빠지거나 두 번 적히는 순서가 있는가.
2. **원인 판단:** 거절이 이 자리에서 난다는 근거가 충분한가. 같은 식으로 생산자와 부딪치는 다른 자리가 남았는가.
3. **남는 경우의 서술:** host가 멈춰 생산자에게 따라잡히는 경우를 보고서가 맞게 적었는가.
4. **시험의 힘:** 새 시험이 순서의 성질을 실제로 지키는가. Miri·느린 CI에서 흔들리는가.
5. **숫자와 문구:** README·CHANGELOG·보고서의 값이 원자료와 맞는가. 조건(창 크기, 날짜, `profiling`, 한 PC)보다 넓게 읽히는 문구가 있는가. 낮아진 값을 흔들림으로 본 판단이 `ab.jsonl`로 뒷받침되는가.

## 2. 이미 아는 것

- README의 파일과 함께 쓰는 열은 이전 값이다(쓰기 한도). 256 B는 다시 쟀지만 60 s 무손실을 얻지 못했다.
- 섞음(h6)의 512칸은 창 바이트 한도 때문에 재지 못했다.

## 3. 범위 밖

- NFR-009 수락(Human), 기본 창 크기를 바꾸는 선택(Human).

빌드·시험을 해도 된다. 할 때는 `flock /tmp/dot-logger-measure.lock`을 잡는다. `/data/db`에는 쓰지 않는다.
