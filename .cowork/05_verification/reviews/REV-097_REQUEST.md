# REV-097 리뷰 요청 — TASK-052(MS-013 단계 4) S5 호환·마감

| 항목 | 내용 |
|---|---|
| 요청 일자 / 요청자 | 2026-12-14 / lim8603(프로젝트 오너), 작성 AI 개발 세션(`orca_session_id:cbee2fe5-f59c-4d87-abf8-abdafc507e65`) |
| 받는 쪽 | 독립 리뷰 전용 세션(`orca_session_id:a7670baa-cdc0-4d71-87f5-b276bd99fc62`, 2026-12-14 Human 지정 — 처음 보낸 `a0001285`에서 바꿈) — 제품 코드·시험·스크립트·CI 수정 금지(지적만) |
| 대상 | [TASK-052](../../04_implementation/tasks/TASK-052.md) S5(「S5 호환·마감」 절). core `routing/observer.rs`(제어 자리 K = 4), client `transport.rs`(`after_end`)·`transport_marker_tests.rs`, 새 시험 `crates/dot-logger-client/tests/tc_015_wire_compat.rs`·`tests/wire_v0_1_1/wire.rs`(v0.1.1 태그 사본), CHANGELOG, [API §25.4](../../03_design_artifacts/interface_contract.md#254-전송-스위치-task-052-단계-4) S2 링 제어 영역 행·S4 End·EOF 행, [MS-013](../../04_implementation/milestones/MS-013.md) §5.9 시험 문구·§5.10 예약 행. 근거 [EV-165](../verification_evidence.md#ev-165) |
| 기준 | 브랜치 `task-052-s5`. `git diff fe1e5ce..HEAD -- crates CHANGELOG.md .cowork/03_design_artifacts/interface_contract.md .cowork/04_implementation/milestones/MS-013.md` (`fe1e5ce`는 S4 Done·마감 지점, main `df8a924` 위 문서 커밋 2개) |
| 결과물 | 이 폴더에 `REV-097_TASK052_STAGE4_S5_REVIEW.md`(초기 상태 `Open`), 지적 번호는 `RV-388`부터. 형식은 [REV-096](REV-096_TASK052_STAGE4_S4_REVIEW.md)과 같게. Pass를 막는 지적(P1·P2·P3)과 막지 않는 「후속 의견」을 나눠 적는다 |
| 상태 동기화 | 리뷰 세션이 [project_state.md](../../06_evolution/project_state.md)의 코드리뷰 현황에 REV-097을 등록한다. **커밋은 리뷰 문서와 project_state.md만 add 하고, push하지 않는다** |
| 회신 | Orca 메시지로 개발 세션(`orca_session_id:cbee2fe5-f59c-4d87-abf8-abdafc507e65`)에 종합 판정·P1/P2/P3 수·문서 경로·커밋을 보낸다 |

## 1. 무엇을 보나

설계 원본은 MS-013 §6 wire 행(「요청하지 않은 구독(기존 client)은 새 frame 미수신. 같은 major에서 옛↔새 client·서버 조합 시험」)·§9.1 K9, 2026-12-11 Human 결정(링 제어 자리 5번째는 S5에서 지움), REV-096 후속 의견이다.

1. **제어 자리 4개의 안전성:** `CONTROL_SLOTS = 5`를 없애고 `MARKER_SLOTS = 4` 하나로 entry 링(`ring_records + 4`)·제어 자리·예약 산식을 정했다. 자리 번호 `markers_pushed % 4` 재사용이 안전한가 — 쓰는 쪽은 `markers_taken`을 Acquire로 읽어 링 안 표시가 3개 이하일 때만 넣고, 읽는 쪽은 값을 모두 읽은 뒤 `pop`·Release `fetch_add`를 한다. 다섯 번째 자리가 암묵적으로 주던 여유(읽는 중 덮어쓰기 방지)에 기대던 곳이 없는가. 표시가 기록 entry를 쓰지 않는다는 RV-367 성질이 그대로인가.
2. **예약 변화:** 네트워크 출력의 external 예약이 표시 자리 1개(머리 + 8P B) + entry 1개만큼 준다. 골든 6구성은 네트워크 출력이 없어 수치 불변 — 맞는가. 예약과 실제 heap(`tests/network-heap`)이 어긋나지 않는가.
3. **호환 행렬의 충실도:** 「옛」을 v0.1.1 태그로 잡았다. `tests/wire_v0_1_1/wire.rs`가 태그 사본과 같은가(`git show v0.1.1:crates/dot-logger-client/src/wire.rs | cmp - crates/dot-logger-client/tests/wire_v0_1_1/wire.rs`). 옛 client 행의 단정 「frame을 원시 바이트로 받아 v0.1.1 타입으로 decode → encode가 같은 바이트」가 새 필드(16~18) 누출을 빠짐없이 잡는가(prost 정규 인코딩 가정). 옛 서버 대역(v0.1.1 서버의 handshake·chunk·ACK 응답·`Gone` 종료를 옮긴 것)이 v0.1.1 서버와 wire에서 다를 수 있는 곳이 있는가 — 특히 새 요청 필드 9를 무시하는 것이 prost의 모르는 필드 처리와 같은가.
4. **행렬 빈칸:** 옛 client는 모드를 고를 수 없으니(필드 없음) Off 한 칸이고, 새 × 새는 S3·S4 시험으로 갈음했다(TASK-052 S5 표). 빠진 조합·경우가 있는가(예: 옛 client가 묶음 ACK를 보내는 경우, Disconnect 정책, 옛 client가 스위치 hub에서 gap을 받는 경우).
5. **End 뒤 오류 분류(REV-096 후속):** End 뒤 EOF 자리의 오류 상태를 `rpc_error`로(연결 끊김 `Transport`, 서버 상태는 그 코드), frame은 `Corrupt`. 두 경우 모두 한 번 뒤 `Ok(None)`·End 계수 불변. End 앞 규칙과 일관되는가, 공개 문서(rustdoc·CHANGELOG·API §25.4)와 맞는가.
6. **시험 결정성:** 새 시험은 실제 gRPC다. 실제 시간 가정이 있는가(상한 대기만 허용 — 2026-12-09 Human 「기한 시점을 직접 정하게」 원칙). legacy tap 행은 health가 없어 100 ms 재시도 루프로 첫 기록을 기다린다.
7. **원칙(2026-12-08 Human):** 버릴 땐 버리고 보고를 정확히 — 호환 경로에서 확인을 모름으로, 모름을 확인으로 세는 곳이 있는가.

## 2. 범위 밖

- 처리량 영향·측정 — TASK-053.
- viewer·CLI·`LiveSubscription`이 표시를 쓰게 하는 것 — 범위 밖(지금은 Off 그대로).
- 승인된 결정의 재결정 — 의견은 「승인 재검토 의견」으로 분리한다.

## 3. 참고 명령

```sh
cargo test -p dot-logger --features remote --lib routing::observer
cargo test -p dot-logger-client --features remote --test tc_015_wire_compat
cargo test -p dot-logger-client --features remote --lib a_marker_stream_must_end_with_end_then_eof
git show v0.1.1:crates/dot-logger-client/src/wire.rs | cmp - crates/dot-logger-client/tests/wire_v0_1_1/wire.rs
```
