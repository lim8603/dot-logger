# REV-094 리뷰 요청 — TASK-052 S2-T 종료 기한 시험 결정화

| 항목 | 내용 |
|---|---|
| 요청 일자 / 요청자 | 2026-12-09 / lim8603(프로젝트 오너), 작성 AI 개발 세션(`orca_session_id:16f29de3-40d8-4283-9682-d3d5dcffb99d`) |
| 받는 쪽 | 독립 리뷰 전용 세션(`orca_session_id:916af655-b84f-4727-81a6-a414ce6258bf`) — 제품 코드·시험·스크립트·CI 수정 금지(지적만) |
| 대상 | [TASK-052](../../04_implementation/tasks/TASK-052.md) 「S2-T 종료 기한 시험 결정화 계획」. `logger/{host,health,remote,tests}.rs`, `control/mod.rs`. 근거 [EV-162](../verification_evidence.md#ev-162) |
| 기준 | 브랜치 `task-052-s2t`. `git diff main..HEAD -- crates` (main = S2 Done 지점) |
| 결과물 | 이 폴더에 `REV-094_TASK052_S2T_REVIEW.md`(초기 상태 `Open`), 지적 번호는 `RV-374`부터. 형식은 [REV-093](REV-093_TASK052_STAGE4_S2_REVIEW.md)과 같게. Pass를 막는 지적(P1·P2·P3)과 막지 않는 「후속 의견」을 나눠 적는다 |
| 상태 동기화 | 리뷰 세션이 [project_state.md](../../06_evolution/project_state.md)의 코드리뷰 현황에 REV-094를 등록한다. **커밋은 리뷰 문서와 project_state.md만 add 하고, push하지 않는다** |
| 회신 | Orca 메시지로 개발 세션에 종합 판정·P1/P2/P3 수·문서 경로·커밋을 보낸다 |

## 1. 배경과 결정

종료 판정 시험이 「붙잡지 않은 종료 단계가 3 s(또는 300 ms) 안에 끝난다」는 실제 시간 가정에 기대어, main CI `48088465160` Windows에서 실패했다(2026-12-01에 이어 두 번째). 2026-12-09 Human 결정: **기한을 늘리지 않고, 시험이 기한 시점을 직접 정하게** 한다(별도 단계, 리뷰 후 push).

## 2. 무엇을 보나

1. **제품 경로 무변화:** 새 훅은 모두 `cfg(test)`다. 비시험 빌드에서 host·코어·IO·네트워크 스레드의 동작과 할당이 그대로인가(`let mut deadline` 섀도잉 등 포함).
2. **기한 당기기의 의미:** `expire_at`을 host가 매 턴 `min(기한, 그 시각)`으로 적용하고 코어 `shutdown_deadline`·종료 sync 자리 기한을 `fetch_min`으로 당기는 것이, 호출자가 처음부터 그 기한을 준 것과 같은 판정을 만드는가. 코어 루프(`state.deadline`)와 Closed 뒤 루프(`deadline`) 둘 다 적용되는가. 종료 sync 자리가 아직 만들어지기 전에 당긴 경우.
3. **준비 신호의 위치:** `io_reached`·`io_published`·`io_backup`·`core_closed`·`network_at_exit`가 각 시험이 기다려야 할 「붙잡지 않은 단계의 끝」을 정확히 가리키는가. 신호와 판정 사이에 남은 실제 시간 경쟁이 없는가.
4. **`hold_report`:** 기한 보고를 보내지 않고 보낸 것으로 표시하는 것이 「응답 없는 host」를 흉내 내는 데 맞는가. 해제 뒤 결과 경로.
5. **시험별 단정 변경:** 각 시험의 원래 검출 목적이 유지되는가. 특히 `a_late_host_turn…`(첫 보고 `Closed`/`Incomplete` 둘 다 허용), `an_unresponsive_host…`(기한 1 s, `is_success` 대신 코어 성공·파일 확정), 리스너·레지스트리 시험(상한을 「설정한 기한 + 30 s 안」으로).
6. **남은 시간 의존:** 상한 대기(`BOUND` 30 s) 외에 실제 시간 여유 단정이 남았는가. 같은 가정을 쓰는 다른 시험이 저장소에 남았는가.

## 3. 범위 밖

- 통합 시험 `tc_015_network.rs` `a_lingering_tap_client_delays_closed_but_not_the_file_verdict`(같은 가정, `cfg(test)` 훅 사용 불가 — TASK-052 S2-T 계획에 잔여로 기록). 처리 방법에 의견이 있으면 「후속 의견」으로.

- S3(wire) 이후, 종료 판정 제품 계약 자체(MS-013 §5.9) — 의견은 「승인 재검토 의견」으로 분리.

## 4. 참고 명령

```sh
cargo test -p dot-logger --lib logger::tests
cargo test -p dot-logger --features remote --lib logger::tests
```
