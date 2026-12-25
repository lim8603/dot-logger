# REV-119 리뷰 요청 — TASK-060 S4 제거자 모듈과 그 근거 측정

| 항목 | 내용 |
|---|---|
| 요청 일자 / 요청자 | 2026-12-24 / lim8603(프로젝트 오너), 작성 AI 개발 세션(`orca_session_id:bdfbd52d-949b-46a0-8608-612a211f43e0`) |
| 받는 쪽 | 독립 리뷰 전용 세션(`orca_session_id:98cdd0cb-a5ef-42f0-aefe-4472b8b43958`) — 제품 코드·시험·스크립트·CI 수정 금지(지적만) |
| 대상 | 제품 코드 `logger/deleter.rs`(새 모듈)·`logger/host.rs`·`logger/budget.rs`·`storage/retention.rs`·`storage/catalog.rs`와 시험, [TASK-060](../../04_implementation/tasks/TASK-060.md) 「S4 설계」, [EV-185](../verification_evidence.md#ev-185)·[EV-186](../verification_evidence.md#ev-186)·[EV-187](../verification_evidence.md#ev-187)과 보고서 3개, API §18.4·§18.5, ADR-012 §4, README 처리량 표, CHANGELOG, 릴리즈 노트 K15·R23 |
| 기준 | `git diff 12471453..feature/task-060-s4-delete-off-writer`(이 요청서 커밋까지). 아래쪽 두 커밋 `338907b7`·`63f27258`은 원인 측정 문서(브랜치 `feature/task-060-rotation-stall`)다 |
| 결과물 | 이 폴더에 `REV-119_TASK060_S4_DELETER_REVIEW.md`, 지적 번호는 `RV-475`부터. 형식은 [REV-118](REV-118_TASK060_SOAK_LOCK_REVIEW.md)과 같게 |
| 상태 동기화 | 리뷰 문서와 [project_state.md](../../06_evolution/project_state.md)만 커밋, push하지 않는다. 작업 트리의 브랜치를 바꾸지 않는다 |
| 회신 | Orca 메시지로 개발 세션(`bdfbd52d`)에 종합 판정·P1/P2/P3 수·커밋 |

## 1. 무엇을 보나

1. **설계대로인가:** 「S4 설계」 표의 각 행과 시험 목록 8개가 코드와 맞는가.
2. **동시성·수명:** 표식(`Mark`)의 drop 순서와 메모리 순서, 채널과 `thread::scope`의 수명, scope를 떠나는 모든 길(시작 실패, host panic, 오류 반환, 정상 종료)에서 삭제 스레드가 끝나는가. 기다리는 쪽이 갇히는 순서가 있는가.
3. **데이터 유실:** 디스크 여유가 모자랄 때, 출력이 여러 개일 때, `continuous`와 `ring`이 섞일 때 멀쩡한 파일을 더 지우거나 잘못된 `Capacity`를 내는 순서가 남아 있는가. `SegmentLog::room`이 디렉터리 동기화를 한 번으로 묶은 뒤에도 실패 때 계약(지운 파일은 목록에서 빠지고 출력은 멈춘다)을 지키는가.
4. **시험의 힘:** 성질이 깨져도 통과할 시험, 느린 CI·macOS·윈도우에서 흔들릴 시험이 있는가.
5. **숫자와 문구:** 세 보고서의 값이 원자료와 맞는가. README·CHANGELOG·K15가 잰 조건(Linux, ext4, 38 s × 2회, `sync_every` 100 ms)보다 넓게 읽히지 않는가. 골든 Apple 값은 계산값이다.

## 2. 이미 아는 것

- 재측정한 실행 파일은 여유 공간 처리를 고치기 전 것이다(보고서 「미확인」).
- 긴 `sync_every`의 거절은 이 단계에서 고치지 않고 문서로 안내한다(설계 승인 범위).
- 윈도우·macOS에서는 아직 한 번도 돌리지 않았다. 리뷰 뒤 브랜치 CI로 확인한다.

## 3. 범위 밖

- NFR-009 수락(Human), README 60 s 값 탐색(Human 확인 뒤), 미리 동기화하는 방식(v0.2.0 뒤).

빌드·시험을 해도 된다. 할 때는 `flock /tmp/dot-logger-measure.lock`을 잡는다. `/data/db`에는 쓰지 않는다.
