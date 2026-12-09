# TASK-052 — MS-013 단계 4: 전송 스위치·표시·heartbeat·End frame

| 항목 | 값 |
|---|---|
| Intent / Milestone | INT-001 / [MS-013](../milestones/MS-013.md) 단계 4 |
| Story | US-003·004 |
| 요구사항 | FR-023 — [TC-015](../../05_verification/test_case.md#tc-015--출력-구성네트워크-전용전송-스위치) 4단계 |
| 설계 | MS-013 §5.6·§6 wire·client 행·§8.1 FR-023 행 |
| ADR | [ADR-019](../../03_design_artifacts/adrs/ADR-019_transmission_switch_wire.md) |
| 담당 | AI |
| 상태 | **In Progress**(2026-12-07 착수) — S1 Done(2026-12-09) |
| 마지막 갱신일 | 2026-12-09 |
| 다음 액션 | REV-093(S2) 최초 Conditional(P2 4·P3 1, RV-367~371) 조치 → 재확인 Pass·브랜치 CI 뒤 push → S3 wire |
| 의존 | TASK-050(필수)·TASK-051(순서) |
| 예상 소요 | 4.5~5.5 인일(TASK-048 S6 재산정 2026-11-29: host CAS 틈 결정적 훅 4곳·receipt 게시 순서·취소 셀 정리 — EV-140) |

## 작업 단계

| 단계 | 목표 | 종료 상태 | 상태 |
|---|---|---|---|
| S1 | 스위치 API·명령 셀 | API §25.4. `set_output_enabled`·`output_state`·`switch_status`, `SwitchReceipt`·`SwitchError`·`CommandId`·`SwitchStatus`, 명령 셀 CAS·명령 자리 5·이력 8, epoch 마지막 게시, `host_exited` 종결. 명령 결과표 경로별 시험 Green. spike에서 넘긴 것(EV-140, REV-084): host 쪽 결정적 훅 4곳(판정 뒤 자기 CAS 직전·커밋 직후·epoch 게시 직전·직후)의 경합 시험, receipt는 상태 CAS·epoch 게시 전에 Release 기록, 취소된 셀 큐 정리, **처리 자리 → 이력 이관 중 `switch_status`에 공백 없음**(이력 먼저 — RV-272) | **Done**(2026-12-09 — REV-092 10차 Pass·브랜치 CI `48073635741` 19/19, EV-159) |
| S2 | 링 제어 영역·hub fence | 제어 영역 K = 4·일련번호 공유, 표시 fence(Gap 먼저 닫기·멀티 chunk 사이 없음), 구독 가입 fence·초기 표시, 구독 큐 제어 자리·`MarkerOverflow`, 유휴 heartbeat(H3) | **구현 완료·리뷰 대기**(2026-12-09 — EV-160, REV-093 요청서 작성·다음 세션 발송) |
| S3 | wire | 구독 요청 `epoch_markers`·응답 지원 표시, 새 frame 3종, End 수치, End·ACK·EOF 순서, 최악 표시 인코딩 길이 시작 검증. `check-remote-protocol.py` 갱신. **REV-093 후속 의견 2건:** ① `Subscription::next()`가 잠금 안에서 경계 Box를 복제하므로, wire 인코딩 시점의 표시 복제본·전송 버퍼 동시 보유량을 시작 크기 검증·예약에 맞춘다 ② 초기 표시가 아직 나가기 전 종결과 나간 뒤 종결(`MarkerOverflow`)의 End 순서를 각각 시험 | Planned |
| S4 | client | `epoch_markers(..)`, `RemoteEvent::Epoch`·`End`, `EndReason`, Q7 `#[non_exhaustive]`(`RemoteEvent`·`ClientError`·`EndReason`, 저장소 안 `_` 팔 6곳 — API §25.2, 2026-11-29 Human 승인), ACK 실패 원인 보관, 구독 상태 `Open`/`AckGone`/`Ended`/`Failed`(`next`·`handoff`·`flush`·`acknowledged`), `ack_unknown` 확정 경계, `AckGone` 기한·호출 기한. §5.6 wire 시험 목록 Green | Planned |
| S5 | 호환·마감 | wire 호환 행렬(옛·새 client × 옛·새 서버 × Off/Preferred/Required), 외부 소비자 검증, 공개 표면 gate, CHANGELOG, 두 Rust 회귀·Clippy·feature·Miri·CI, EV, 독립 리뷰 | Planned |

## S2 구현 계획 (2026-12-09)

근거: MS-013 §5.1 링·§5.6 「링 안 순서」·「구독 큐 순서」·「구독 가입 fence」·「유휴 heartbeat」·§5.10 예약 행(모두 2026-11-28 Human 승인). 새 승인 사항 없음. 각 묶음은 시험을 먼저 쓴다(TDD).

| 묶음 | 내용 | 시험(먼저) |
|---|---|---|
| S2-a 링 제어 영역 | `observer.rs`: entry에 종류(기록·표시)를 두고 같은 링 일련번호를 쓴다. 표시 데이터는 시작 때 만든 제어 자리 K = 4(+ 종료 1, S3용 예약)에 두고 entry는 자리 번호만 싣는다. 자리 수 = 넣은 수 − 꺼낸 수(원자 계수 2개). `ObserverReader::try_next`는 기록 또는 표시를 돌려준다 — 0.2에서 새로 생긴 미배포 API라 시그니처를 바꾼다(CHANGELOG). host `Switching::marker_room`은 실제 자리 수로, ⑥에서 observe 상태 변경 직후 표시를 넣는다(epoch·enabled·`at_ns`·경계) | 자리 4개 차면 `marker_room` 거짓 → `Busy`·미적용, 표시는 앞 기록 뒤·뒤 기록 앞(OFF·ON), 꺼낸 뒤 자리 회수, 할당 0 |
| S2-b 네트워크 스레드·가입 fence | 네트워크 스레드가 표시를 꺼내면 hub에 넘긴다. hub는 ledger 잠금 아래 「링 위치 기준 epoch」(마지막으로 꺼낸 표시의 epoch·enabled, 시작값 0·초기 상태)를 갱신하고, 표시를 요청한 활성 구독마다 넣는다. 구독 가입 때 같은 잠금 아래 그 값을 초기 표시로 넣는다(핸드셰이크 뒤 첫 이벤트). 기록의 가입 fence는 기존 `begin_item` 대상 규칙 그대로. 표시 요청은 hub 내부 구독 옵션(`markers`) — wire 필드는 S3 | 가입 전 표시·backlog는 새 구독에 안 감, 초기 표시 epoch = 링 위치(host 최신 아님), 표시 미요청 구독에는 표시 없음 |
| S2-c 구독 큐 fence·`MarkerOverflow` | 구독마다 제어 자리 1개(시작 때 확보, 경계 P개). 표시는 그때까지 넣은 기록 뒤 위치를 기억하고, 앞 기록이 모두 보내진 뒤에만 나간다(멀티 chunk 기록 사이에 끼지 않음). 열린 Gap은 표시 앞에서 닫아 먼저 보낸다. ACK 창·기록 한도를 쓰지 않는다. 앞 표시가 나가기 전에 다음 표시가 오면 그 구독을 `MarkerOverflow`로 끝낸다(종결 이유 보관 — End frame은 S3). 끝난 구독의 큐는 기존대로 `cut`·`unacked` | Gap → 표시 순서, 멀티 chunk 기록 중간에 표시 없음, 두 번째 표시 → `MarkerOverflow` 종결·계수 보존, 표시가 ACK 창을 쓰지 않음 |
| S2-d 유휴 heartbeat(H3) | 표시 요청 구독에 보낼 것이 없을 때 `max_age/2`마다 heartbeat 이벤트. 서버 스트림이 깨어날 시각을 hub가 알려 준다(wire 인코딩은 S3) | 유휴 구독은 `age/2`마다 heartbeat, 기록·표시가 있으면 heartbeat 없음 |
| S2-e 예산·문서·리뷰 | §5.10 예약: 링 제어 영역 (K 4 + 종료 1) × 표시 크기, 구독 제어 자리 S × 표시 크기. API §25.4 S2 절, CHANGELOG, EV, 두 Rust·feature 행렬·Clippy, 독립 리뷰 | 예약 산식 시험 |

서버(`server.rs`)는 S3 전까지 표시를 요청하는 구독을 만들지 않는다(`markers = false`). 새 이벤트 종류는 S3에서 wire로 내보낸다.

## Human 확인 필요 사항

- 이 Task가 끝나면 0.2.0-alpha(「DB 조합 미포함」)를 낼지 MS-010과 함께 결정한다(H).

## 완료 기준

- [ ] FR-023 수락 시험·wire 호환 행렬 Pass.
- [ ] 표면 gate·외부 소비자·CI Pass, 독립 리뷰 Pass, EV.
