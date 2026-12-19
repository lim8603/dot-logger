# REV-101 리뷰 요청 — TASK-056 S3 v0.1.1 client Gap·Disconnect 호환 행

| 항목 | 내용 |
|---|---|
| 요청 일자 / 요청자 | 2026-12-19 / lim8603(프로젝트 오너), 작성 AI 개발 세션(`orca_session_id:07699dc0-2b07-4592-93fb-c939c52bb756`) |
| 받는 쪽 | 독립 리뷰 전용 세션(`orca_session_id:cd632386-7572-4d6a-b43c-5b9812161aa7`) — 제품 코드·시험·스크립트·CI 수정 금지(지적만) |
| 대상 | [TASK-056](../../04_implementation/tasks/TASK-056.md) 「S3 결과」 절, `crates/dot-logger-client/tests/tc_015_wire_compat.rs`(시험 2개 추가) |
| 기준 | 브랜치 `task-056-s3`. `git diff e7ad657..HEAD -- crates .cowork/04_implementation/tasks/TASK-056.md` (`e7ad657` = main, S2 반영 뒤) |
| 결과물 | 이 폴더에 `REV-101_TASK056_S3_REVIEW.md`(초기 상태 `Open`), 지적 번호는 `RV-406`부터. 형식은 [REV-100](REV-100_TASK056_S2_REVIEW.md)과 같게. Pass를 막는 지적(P1·P2·P3)과 막지 않는 「후속 의견」을 나눈다 |
| 상태 동기화 | 리뷰 세션이 [project_state.md](../../06_evolution/project_state.md)의 코드리뷰 현황에 REV-101을 등록한다. **커밋은 리뷰 문서와 project_state.md만 add 하고, push하지 않는다** |
| 회신 | Orca 메시지로 개발 세션(`orca_session_id:07699dc0-2b07-4592-93fb-c939c52bb756`)에 종합 판정·P1/P2/P3 수·문서 경로·커밋을 보낸다 |

## 1. 무엇을 보나

REV-097 후속 의견(호환 행렬의 `Gap`·`Disconnect` 빈칸)을 채우는 단계다. 원칙은 TASK-056과 같다 — 시간이 아니라 관찰 상태로 판정한다.

1. **결정성:** 넘침을 `health().network.subscriptions.gap.records`로 기다리는 방식에 시간 가정·경합이 남지 않는가(구독 창 = ACK 안 한 기록 16, 옛 client가 읽기·ACK를 안 하는 동안). 옛 client의 HTTP/2 흐름 제어·서버 송신 큐가 창 계산에 끼어드는 경로는 없는가.
2. **v0.1.1 호환 계약:** Gap 행(누락 3, `gap_first` = 첫 transfer + 16, 뒤 기록 `transfer = gap_last + 1`)과 Disconnect 행(Gap 프레임 없이 `NotFound`, 받은 기록은 16건 이하 앞부분)이 v0.1.1 hub 동작과 같은가. 새 필드(16~18) 비어 있음·kind ≤ 2 단정이 충분한가.
3. **판정 한계:** 종료 원인 `Limit`을 wire `NotFound`와 `ended`·`gap` 계수로 판정한 것이 충분한가, Disconnect 행의 「16건 이하」가 너무 느슨하지 않은가.
4. **빠진 것:** REV-097 행렬에서 아직 빈칸으로 남은 조합.

## 2. 범위 밖

- S1·S2(REV-099·100 Closed), TASK-053.
- 제품 코드 변경 제안(예: 종료 원인 공개)은 「후속 의견」으로.

## 3. 참고 명령

```sh
git diff e7ad657..HEAD --stat
cargo +1.96.0 test -p dot-logger-client --all-features --test tc_015_wire_compat
```
