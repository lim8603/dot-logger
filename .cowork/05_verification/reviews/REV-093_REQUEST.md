# REV-093 리뷰 요청 — TASK-052(MS-013 단계 4) S2 링 제어 영역·hub fence

| 항목 | 내용 |
|---|---|
| 요청 일자 / 요청자 | 2026-12-09 / lim8603(프로젝트 오너), 작성 AI 개발 세션(`orca_session_id:eba93b82-b7fb-4be4-a4c3-6a542e7277e0`) |
| 받는 쪽 | 독립 리뷰 전용 세션(`orca_session_id:916af655-b84f-4727-81a6-a414ce6258bf`) — 제품 코드·시험·스크립트·CI 수정 금지(지적만) |
| 대상 | [TASK-052](../../04_implementation/tasks/TASK-052.md) S2(「S2 구현 계획」 표). `routing/{observer,types,mod}.rs`, `logger/{switch,switch_tests,host,remote,budget,mod,tests}.rs`, `adapters/remote/{hub,server,mod,ledger_tests,tests}.rs`, `tests/tc_015_observer.rs`, CHANGELOG, [API §25.4 S2 절](../../03_design_artifacts/interface_contract.md#254-전송-스위치-task-052-단계-4)·§25.1 `ObserverReader` 행. 근거 [EV-160](../verification_evidence.md#ev-160) |
| 기준 | 브랜치 `task-052-s2`. `git diff 6f8e165d93a47e501c70f0383381e0c23dece6a0..HEAD -- crates tests CHANGELOG.md .cowork/03_design_artifacts/interface_contract.md` (`6f8e165d93a47e501c70f0383381e0c23dece6a0`는 main, S1 Done 지점) |
| 결과물 | 이 폴더에 `REV-093_TASK052_STAGE4_S2_REVIEW.md`(초기 상태 `Open`), 지적 번호는 `RV-367`부터. 형식은 [REV-092](REV-092_TASK052_STAGE4_S1_REVIEW.md)와 같게. Pass를 막는 지적(P1·P2·P3)과 막지 않는 「후속 의견」을 나눠 적는다 |
| 상태 동기화 | 리뷰 세션이 [project_state.md](../../06_evolution/project_state.md)의 코드리뷰 현황에 REV-093을 등록한다. **커밋은 리뷰 문서와 project_state.md만 add 하고, push하지 않는다** |
| 회신 | Orca 메시지로 개발 세션(`orca_session_id:eba93b82-b7fb-4be4-a4c3-6a542e7277e0`)에 종합 판정·P1/P2/P3 수·문서 경로·커밋을 보낸다 |

## 1. 무엇을 보나

설계 원본은 MS-013 §5.1 링·§5.6(「링 안 순서」·「구독 큐 순서」·「구독 가입 fence」·「유휴 heartbeat」)·§5.10 예약 행·ADR-019이고 Human 승인된 결정이다. 이번 단계는 그 결정을 코드로 옮긴 것이 맞는지 본다.

1. **링 한 순서:** 표시가 기록과 같은 entry 링·일련번호를 쓰는가. OFF 표시는 그 전 기록 뒤, ON 표시는 그 뒤 기록 앞인가(host가 분배 턴 사이에서 observe 상태 변경과 표시 넣기를 같이 하는 것).
2. **제어 자리:** K = 4(+ 종료 1 예약) 자리 재사용 산식(`pushed % 5`, 떠 있는 표시 ≤ 4)이 SPSC 순서(값 쓰기 → entry push(Release) / 값 읽기 → pop → `markers_taken` Release)로 안전한가. 기록이 제어 entry를 쓰지 않는가. 출력 실패 뒤 「자리 있음」·표시 안 넣음이 승인된 「실패 뒤 스위치 계속 동작」과 맞는가.
3. **⑥ 순서:** observe 상태 → 영수증 → 표시 → epoch 게시. 표시 경계 = 영수증 경계인가. ③에서 본 자리가 ⑥까지 유지되는가(표시를 넣는 쪽은 host뿐).
4. **hub 배포·가입 fence:** `take_marker`의 링 위치 표시 갱신과 대상 ID 수집이 가입(`subscribe`)과 같은 잠금 아래 있어, 어느 구독도 표시를 두 번 받거나 놓치지 않는가. 잠금 순서(ledger → registry → 상태)와 「핸들은 ledger 전에 찾는다」(RV-304)를 지키는가. 배포가 할당하지 않는가(RV-300).
5. **구독 큐 fence:** 표시가 앞 기록 뒤에만 나가고 멀티 chunk 사이에 끼지 않는가. 열린 Gap을 표시 앞에서 닫는가. 표시가 ACK 창·기록 한도를 쓰지 않는가. `MarkerOverflow` 종결이 계수 항등식을 지키는가. 표시 뒤 기록이 표시를 기다리는 동안 lease(`expires`)와의 관계.
6. **heartbeat:** `age/2` 판정, 기록·표시 우선, 표시 미요청 구독 제외. 서버 타이머·wire는 S3로 미룬 범위가 맞는가.
7. **예약:** 링 제어 자리·네트워크 스레드 버퍼(max(가장 큰 기록, 8P))·hub 표시 자리((S + 1) × 자리)가 facade 예산 산식과 실제 예약에 같이 들어가는가.
8. **공개 계약:** `ObservedItem`·`ObservedMarker`(`#[non_exhaustive]`)와 `try_next` 시그니처 변경(0.2 미배포), API §25.1·§25.4 S2 절·CHANGELOG 일치.
9. **원칙(2026-12-08 Human):** RT는 빠르게, 비RT 쪽이 늦어도 SW가 멈추지 않게 — 버릴 땐 버리고 보고를 정확히. host·분배·네트워크 스레드가 구독자나 서버를 기다리는 경로, 세지 않고 버리는 경로가 있는가. 특히 `MarkerOverflow`(빠른 연속 변경 때 표시 구독 종결)의 보고.
10. **시험 검출력:** 새 시험 13개(링 4, hub 8, facade 1)와 돌연변이 8종(EV-160). 시간·순서에 민감한 시험의 CI 여유.

## 2. 범위 밖

- wire(구독 요청 `epoch_markers`, 표시·heartbeat·End frame — S3), client(S4), 종료 표시(제어 자리 5번째, S3).
- 승인된 결정의 재결정 — 의견은 「승인 재검토 의견」으로 분리한다.

## 3. 참고 명령

```sh
cargo test -p dot-logger --features remote --lib routing::observer
cargo test -p dot-logger --features remote --lib ledger_tests
cargo test -p dot-logger --features remote --lib a_switch_marker_reaches
cargo test -p dot-logger --features remote --lib switch
```
