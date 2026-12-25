# REV-122 리뷰 요청 — 다 쓴 파일의 동기화를 파일 스레드 밖으로

| 항목 | 내용 |
|---|---|
| 요청 일자 / 요청자 | 2026-12-25 / lim8603(프로젝트 오너), AI 개발 세션(`orca_session_id:90d9eaed-af3b-404e-ada2-5e8491db80e5`, 구현은 앞 세션 `7f37c113`). 결과는 이 세션으로 보낸다 |
| 받는 쪽 | 독립 리뷰 전용 세션(`orca_session_id:20fd2703-5b1f-44db-a61f-30ededa15e10`) — 제품 코드 · 시험 · 스크립트 · CI 수정 금지(지적만) |
| 리뷰 주체 예외 | 다른 회사 모델이 하는 것이 관례이나 한도에 막혀 이번에는 Claude가 한다. 2026-12-25 Human이 리뷰 세션 채팅에서 직접 허락(「예외적으로 마스터 권한으로 클로드가 진행해도 되」) |
| 대상 | `storage/retention.rs`(`settle` · `publish` · `sync_work` · `make_room` · `rotate_to`), `logger/deleter.rs`, `logger/host.rs`(IO 루프), 시험, viewer 시험(`f3a3b461`), [EV-192](../verification_evidence.md#ev-192) · [EV-193](../verification_evidence.md#ev-193), 인터페이스 계약과 CHANGELOG의 해당 행, 여러 `.active` 복구를 다룬 문서(CLI README, 사용자 설명서 §3.7, 운영서 §5) |
| 기준 | `git diff f9ce5a65..feature/task-061-ssd-cause`(이 요청서 커밋까지) |
| 결과물 | 이 폴더에 `REV-122_PUBLISH_THREAD_REVIEW.md`, 지적 번호는 `RV-514`부터. 형식은 [REV-121](REV-121_SYNC_MARK_REVIEW.md)과 같게 |
| 상태 동기화 | 리뷰 문서와 [project_state.md](../../06_evolution/project_state.md)만 커밋, push하지 않는다. 작업 트리의 브랜치를 바꾸지 않는다 |

## 1. 무엇을 보나

1. **내구성을 일찍 알리는 순서가 있는가.** 장벽이 들고 있는 동안의 파일 교체, 여러 번의 `Busy`, 종료 · 비상 동기화, 다른 토큰의 장벽이 끼어드는 경우.
2. **실패를 숨기는가.** 넘긴 파일의 `fsync` · 이름 바꾸기 · 디렉터리 동기화 실패, 미리 하는 동기화가 오류를 먼저 가져가는 경우, 스레드가 끝나거나 패닉한 경우.
3. **삭제 · 보관 계산:** 저장되지 않은 파일을 지우거나, 고정 · 이벤트 보호 · 개수 · 바이트 계산이 전과 달라지는가.
4. **멈춤:** 파일 스레드와 보조 스레드가 서로 기다리거나, 디스크가 꽉 찼을 때 풀리지 않는 순서가 있는가.
5. **강제 종료 뒤:** `.active` 파일이 여러 개 남을 때 복구 API · CLI · 문서가 맞는가. 실측은 EV-193(`.active` 2개까지).
6. **공개 trait `SegmentStore`에 더한 숨긴 메서드 두 개**가 적절한가.
7. **숫자와 문구:** 보고서 · CHANGELOG가 원자료와 맞는가.

빌드 · 시험은 `flock /tmp/dot-logger-measure.lock`을 잡고 한다. `/data/db`에는 쓰지 않는다.
