# REV-096 리뷰 요청 — TASK-052(MS-013 단계 4) S4 client

| 항목 | 내용 |
|---|---|
| 요청 일자 / 요청자 | 2026-12-12 / lim8603(프로젝트 오너), 작성 AI 개발 세션(`orca_session_id:71fa3de0-733c-412a-8790-1b84aadbb5f0`) |
| 받는 쪽 | 독립 리뷰 전용 세션(`orca_session_id:c14e0ec8-af80-4e5d-b392-510b0dbd6033`, 2026-12-11 Human 지정) — 제품 코드·시험·스크립트·CI 수정 금지(지적만) |
| 대상 | [TASK-052](../../04_implementation/tasks/TASK-052.md) S4(「S4 client」 절). client `transport.rs`·`transport_marker_tests.rs`·`receiver.rs`(`#[non_exhaustive]`)·`lib.rs`·`Cargo.toml`(dev `tokio` `test-util`)·`README.md`·`tests/tc_015_network.rs`, `_` 팔(client 시험 2·`facade_remote.rs`·`examples/support/tail/mod.rs`, CLI `commands.rs`·`output.rs`, viewer `bridge.rs`), CHANGELOG, [API §25.4 S4 절](../../03_design_artifacts/interface_contract.md#254-전송-스위치-task-052-단계-4), `Cargo.lock` serde 1.0.230(2026-12-11 Human 「권고대로」 — S4 범위에 묶음). 근거 [EV-164](../verification_evidence.md#ev-164) |
| 기준 | 브랜치 `task-052-s4`. `git diff fca37c6..HEAD -- crates Cargo.lock CHANGELOG.md .cowork/03_design_artifacts/interface_contract.md` (`fca37c6`는 main, S3 Done 지점) |
| 결과물 | 이 폴더에 `REV-096_TASK052_STAGE4_S4_REVIEW.md`(초기 상태 `Open`), 지적 번호는 `RV-384`부터. 형식은 [REV-095](REV-095_TASK052_STAGE4_S3_REVIEW.md)와 같게. Pass를 막는 지적(P1·P2·P3)과 막지 않는 「후속 의견」을 나눠 적는다 |
| 상태 동기화 | 리뷰 세션이 [project_state.md](../../06_evolution/project_state.md)의 코드리뷰 현황에 REV-096을 등록한다. **커밋은 리뷰 문서와 project_state.md만 add 하고, push하지 않는다** |
| 회신 | Orca 메시지로 개발 세션(`orca_session_id:71fa3de0-733c-412a-8790-1b84aadbb5f0`)에 종합 판정·P1/P2/P3 수·문서 경로·커밋을 보낸다 |

## 1. 무엇을 보나

설계 원본은 MS-013 §5.6(「End 수치」·「`ack_unknown`의 확정 경계」·「End와 ACK 오류의 우선순위」·「구독 상태와 공개 메서드」·「`AckGone` 기한」·wire 시험 목록)·§6 client 행·API §25.2 Q7이고 Human 승인된 결정이다. 이번 단계는 client가 표시·End를 해석하고 구독 상태를 지키는지 본다.

1. **상태 표 대조:** `Phase { Open, AckGone { deadline }, Ended { acknowledged, ack_unknown }, Failed }`가 §5.6 「구독 상태와 공개 메서드」 표의 칸마다(`next`·`handoff`·`flush`·`acknowledged` × 상태, 전이를 일으킨 호출과 이후 호출) 맞는가. 표시를 요청하지 않은 구독(옛 동작)은 바뀌지 않았는가(`Gone`도 곧바로 `Failed`).
2. **`ack_unknown` 확정 경계(RV-259):** End를 읽은 순간 `handed − confirmed`로 정하고, 확인 수를 고정하며 응답 대기 RPC를 abort하는 것이 §5.6 표 다섯 행과 맞는가. `handed`를 세는 자리(consumer 수락 뒤 `take_ack` 성공), 다중 worker 런타임에서 늦은 성공(`confirmed` 증가)이 고정값을 바꾸지 않는가.
3. **선착 규칙(RV-254):** `next_inner`가 끝난 ACK RPC를 먼저 확인(reap)한 뒤 스트림을 읽는가. reap와 `select!` 사이에 끝난 RPC는 어떻게 되는가(스트림 쪽 `biased`). `Gone`이 End에 흡수되고, Gone 아닌 실패는 End 없이 끝나는가.
4. **`AckGone` 기한(RV-267·269):** 기한을 첫 `Gone`에서 한 번만 정하고, `next()` 대기 상한을 `min(호출 기한, AckGone 기한)`으로 두며, 같으면 `Failed`인 판정. 기한 뒤 `handoff`·`flush`·`next`가 스트림을 읽지 않고 consumer를 부르지 않는가. 기한에 `tokio::time::Instant`를 쓰는 것(정지 시계 시험용)과 `oldest`(ACK 지연)를 같은 시계로 바꾼 것의 영향.
5. **`AckGone` 중 ACK 없음:** 진입 때 대기 ACK를 버리고, `send_acks`·`handoff`가 새 ACK를 보내지 않으며, 진행 중 RPC의 성공은 End 전까지 `acknowledged()`에 더해지는가.
6. **표시·End 해석:** 핸드셰이크 답 표(Off + 참 `Corrupt`, Required + 거짓 `Unsupported`), 경계 12 B 항목의 생산자 ID 순서 검사, 모르는 이유 코드 `Corrupt`(protocol major 1 안에서 이유를 더할 때의 호환), heartbeat 비공개, 일반 구독의 kind 3·4·5 `Corrupt`.
7. **공개 표면(Q7):** `EpochMarkers`·`EndReason`·`RemoteEvent`·`ClientError`와 새 변형 `Epoch`·`End`의 `#[non_exhaustive]`, `RemoteClient::epoch_markers`·`RemoteSubscription::has_epoch_markers` 모양, `_` 팔 7곳의 처리(시험은 panic, `tail` 예제는 기다림, CLI는 무시·`Io`, viewer는 무시)가 맞는가.
8. **시험 검출력:** 시험 빌드에서만 frame 원천(`Frames::Script`)·ACK RPC(`ack_script`)를 바꾼 방식이 실제 경로를 얼마나 덮는가, 정지 시계로 기한을 진행한 결정성. 단위 20개, 실제 gRPC 3개, 돌연변이 7종 중 6종 검출(남은 1종은 결과가 같다 — EV-164). 실제 gRPC 시험의 시간 여유(상한 대기만).
9. **원칙(2026-12-08 Human):** 버릴 땐 버리고 보고를 정확히. client가 모르는 것을 확인으로 세는 경로, 또는 확인된 것을 모름으로 세는 경로가 있는가.

## 2. 범위 밖

- wire 호환 행렬(옛·새 client × 옛·새 서버 × Off/Preferred/Required), 링 제어 자리 5번째 제거, 외부 소비자 공개 표면 gate — S5.
- viewer·CLI·`LiveSubscription`이 표시를 쓰게 하는 것 — 범위 밖(지금은 Off 그대로).
- 승인된 결정의 재결정 — 의견은 「승인 재검토 의견」으로 분리한다.

## 3. 참고 명령

```sh
cargo test -p dot-logger-client --features remote --lib transport::marker_tests
cargo test -p dot-logger-client --features remote --test tc_015_network -- marker refused legacy_tap
cargo clippy -p dot-logger-client --features remote --all-targets -- -D warnings
```
