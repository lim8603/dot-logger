# REV-095 리뷰 요청 — TASK-052(MS-013 단계 4) S3 wire

| 항목 | 내용 |
|---|---|
| 요청 일자 / 요청자 | 2026-12-11 / lim8603(프로젝트 오너), 작성 AI 개발 세션(`orca_session_id:4fbf1f7e-e219-4cb3-8e9f-679437b12624`) |
| 받는 쪽 | 독립 리뷰 전용 세션(`orca_session_id:c14e0ec8-af80-4e5d-b392-510b0dbd6033`, 2026-12-11 Human 지정) — 제품 코드·시험·스크립트·CI 수정 금지(지적만) |
| 대상 | [TASK-052](../../04_implementation/tasks/TASK-052.md) S3(「S3 wire」 절). `proto/logger.proto`, `scripts/check-remote-protocol.py`, `adapters/remote/{hub,ledger,server,wire,mod,ledger_tests,marker_wire_tests}.rs`, `logger/{mod,tests}.rs`, client `{wire,transport,codec}.rs`, CHANGELOG, [API §25.4 S3 절](../../03_design_artifacts/interface_contract.md#254-전송-스위치-task-052-단계-4). 근거 [EV-163](../verification_evidence.md#ev-163) |
| 기준 | 브랜치 `task-052-s3`. `git diff c5514ae..HEAD -- crates proto scripts CHANGELOG.md .cowork/03_design_artifacts/interface_contract.md` (`c5514ae`는 main, S2-T Done 지점) |
| 결과물 | 이 폴더에 `REV-095_TASK052_STAGE4_S3_REVIEW.md`(초기 상태 `Open`), 지적 번호는 `RV-378`부터. 형식은 [REV-094](REV-094_TASK052_S2T_REVIEW.md)와 같게. Pass를 막는 지적(P1·P2·P3)과 막지 않는 「후속 의견」을 나눠 적는다 |
| 상태 동기화 | 리뷰 세션이 [project_state.md](../../06_evolution/project_state.md)의 코드리뷰 현황에 REV-095를 등록한다. **커밋은 리뷰 문서와 project_state.md만 add 하고, push하지 않는다** |
| 회신 | Orca 메시지로 개발 세션(`orca_session_id:4fbf1f7e-e219-4cb3-8e9f-679437b12624`)에 종합 판정·P1/P2/P3 수·문서 경로·커밋을 보낸다 |

## 1. 무엇을 보나

설계 원본은 MS-013 §5.6(「wire」·「End 수치」·「End·ACK·EOF 순서」·「표시 표현과 인코딩 상한」·「유휴 heartbeat」)·§6 wire 행·ADR-019이고 Human 승인된 결정이다. 이번 단계는 서버 쪽 wire와 hub의 End를 코드로 옮긴 것이 맞는지 본다. client 해석은 S4다.

1. **호환:** 표시를 요청하지 않은 구독(옛 client, `epoch_markers` 0)은 frame·종료가 전과 같은가. 옛 서버는 핸드셰이크 `epoch_markers`를 보내지 않아 거짓이 되는가. 스위치 없는 hub에서 Preferred는 평문, Required는 `UNIMPLEMENTED`, 잘못된 값은 `INVALID_ARGUMENT`.
2. **필드·번호:** proto와 두 사본(서버·client `wire.rs`)의 필드 번호·형식, kind·모드·이유 상수의 일치, `check-remote-protocol.py`의 상수 검사가 실제로 어긋남을 잡는가.
3. **End 수치:** `cut`·`unacked`가 「종결 처리 직후 그 구독의 hub 계수」(ledger가 게시하는 그 구독 값)와 같은가. 단위를 사본 수로 정한 것이 §5.6 「사본」과 맞는가. 종결이 두 번 불려도 첫 종결 값만 남는가.
4. **End 앞 순서:** 정상 종료(Shutdown)는 대기 표시·그 Gap·표시 뒤 Gap을 보낸 뒤 End, 강제 종료(MarkerOverflow·Limit·Lease)는 즉시 End. 이 두 갈래가 §5.6 순서표(「정상 drain: 남은 큐 송신 → … → End」, 「강제: 새 payload 즉시 중지 → … → End」)와 맞는가. 강제 종료에서 자리 표시를 보내지 않는 것이 「표시 fence」와 충돌하지 않는가.
5. **REV-093 후속 의견:** ① 표시 이벤트가 경계를 12P wire 바이트 하나로만 들고 나가며, 송신 중 동시 보유량(frame + 인코딩 버퍼)이 시작 검증(`message_bytes`)·구독당 예약(`2 × message_bytes`)으로 덮이는가 ② 초기 표시 전·후 `MarkerOverflow`의 End 순서 시험.
6. **hub 닫힘 뒤 자기 종결:** `closed`인데 `try_close`가 못 끝낸 표시 구독이 다음 송신 호출에서 ledger를 잡은 채 스스로 종결하는 것이 잠금 순서(ledger → registry → 상태)·봉인(`seal`)과 경합하지 않는가. 봉인된 ledger 뒤의 종결 계수.
7. **서버 타이머:** 표시 구독의 타이머가 heartbeat 시각(`next_due`, 이벤트 판정과 같은 잠금 구간)인 것, 두 번 돌고도 heartbeat가 없을 때의 `wake_by_ref` 탈출, 표시 구독에서 `age` 유휴 `DEADLINE_EXCEEDED`가 없어진 것이 H3(「건강한 연결의 유휴 lease 유지만 보장」)과 맞는가. client가 읽지 않아 HTTP/2 창이 막힌 경우.
8. **인코딩 상한:** 최악값 frame을 실제 encoder로 재는 방식, gRPC 머리 5 B 포함, End·핸드셰이크·heartbeat까지 최댓값으로 보는 것, facade `plan()`·`start()`에서 `InvalidBudget`. 2,048 B에서 생산자 166개 경계.
9. **원칙(2026-12-08 Human):** RT는 빠르게, 비RT 쪽이 늦어도 SW가 멈추지 않게 — 버릴 땐 버리고 보고를 정확히. End가 버린 것을 정확히 보고하는가, 서버·hub가 client를 기다리는 경로가 새로 생기지 않았는가.
10. **시험 검출력:** 새 시험 15개(hub 7, wire 6, facade 2)와 돌연변이 11종(EV-163). 실제 소켓 시험의 시간 여유(heartbeat 시험은 개수로만 판정).

## 2. 범위 밖

- client(`RemoteEvent::Epoch`·`End`, 구독 상태 `Open`/`AckGone`/`Ended`/`Failed`, `ack_unknown`) — S4. wire 호환 행렬(옛·새 client × 옛·새 서버) — S5.
- TASK-052 S3 「남은 판단」 두 가지(링 제어 자리 5번째 예약, 표시 요청 구독 수 공개 여부) — Human 판단. 의견은 「후속 의견」으로.
- 승인된 결정의 재결정 — 의견은 「승인 재검토 의견」으로 분리한다.

## 3. 참고 명령

```sh
python3 scripts/check-remote-protocol.py
cargo test -p dot-logger --features remote --lib adapters::remote::marker_wire
cargo test -p dot-logger --features remote --lib adapters::remote::ledger_tests
cargo test -p dot-logger --features remote --lib -- a_marker_frame_too_long shutdown_ends_a_marker_stream
```
