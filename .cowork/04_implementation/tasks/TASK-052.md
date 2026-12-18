# TASK-052 — MS-013 단계 4: 전송 스위치·표시·heartbeat·End frame

| 항목 | 값 |
|---|---|
| Intent / Milestone | INT-001 / [MS-013](../milestones/MS-013.md) 단계 4 |
| Story | US-003·004 |
| 요구사항 | FR-023 — [TC-015](../../05_verification/test_case.md#tc-015--출력-구성네트워크-전용전송-스위치) 4단계 |
| 설계 | MS-013 §5.6·§6 wire·client 행·§8.1 FR-023 행 |
| ADR | [ADR-019](../../03_design_artifacts/adrs/ADR-019_transmission_switch_wire.md) |
| 담당 | AI |
| 상태 | **Done**(2026-12-18) — S1·S2 Done(2026-12-09), S2-T Done(2026-12-10), S3·S4 Done(2026-12-12), S5 Done(2026-12-18) |
| 마지막 갱신일 | 2026-12-18 |
| 다음 액션 | 완료. 0.2.0-alpha 여부 Human 결정(MS-010과 함께) → 「TASK-052 뒤 정리 후보」 판단 |
| 의존 | TASK-050(필수)·TASK-051(순서) |
| 예상 소요 | 4.5~5.5 인일(TASK-048 S6 재산정 2026-11-29: host CAS 틈 결정적 훅 4곳·receipt 게시 순서·취소 셀 정리 — EV-140) |

## 작업 단계

| 단계 | 목표 | 종료 상태 | 상태 |
|---|---|---|---|
| S1 | 스위치 API·명령 셀 | API §25.4. `set_output_enabled`·`output_state`·`switch_status`, `SwitchReceipt`·`SwitchError`·`CommandId`·`SwitchStatus`, 명령 셀 CAS·명령 자리 5·이력 8, epoch 마지막 게시, `host_exited` 종결. 명령 결과표 경로별 시험 Green. spike에서 넘긴 것(EV-140, REV-084): host 쪽 결정적 훅 4곳(판정 뒤 자기 CAS 직전·커밋 직후·epoch 게시 직전·직후)의 경합 시험, receipt는 상태 CAS·epoch 게시 전에 Release 기록, 취소된 셀 큐 정리, **처리 자리 → 이력 이관 중 `switch_status`에 공백 없음**(이력 먼저 — RV-272) | **Done**(2026-12-09 — REV-092 10차 Pass·브랜치 CI `48073635741` 19/19, EV-159) |
| S2 | 링 제어 영역·hub fence | 제어 영역 K = 4·일련번호 공유, 표시 fence(Gap 먼저 닫기·멀티 chunk 사이 없음), 구독 가입 fence·초기 표시, 구독 큐 제어 자리·`MarkerOverflow`, 유휴 heartbeat(H3) | **Done**(2026-12-09 — EV-160·161, REV-093 Closed(RV-367~373), 브랜치 CI `48292184312` 19/19) |
| S3 | wire | 구독 요청 `epoch_markers`·응답 지원 표시, 새 frame 3종, End 수치, End·ACK·EOF 순서, 최악 표시 인코딩 길이 시작 검증. `check-remote-protocol.py` 갱신. **REV-093 후속 의견 2건:** ① `Subscription::next()`가 잠금 안에서 경계 Box를 복제하므로, wire 인코딩 시점의 표시 복제본·전송 버퍼 동시 보유량을 시작 크기 검증·예약에 맞춘다 ② 초기 표시가 아직 나가기 전 종결과 나간 뒤 종결(`MarkerOverflow`)의 End 순서를 각각 시험 | **Done**(2026-12-12 — REV-095 Closed·브랜치 CI `48801228602`(`5f7bb5f`) 19/19, EV-163) |
| S4 | client | `epoch_markers(..)`, `RemoteEvent::Epoch`·`End`, `EndReason`, Q7 `#[non_exhaustive]`(`RemoteEvent`·`ClientError`·`EndReason`, 저장소 안 `_` 팔 6곳 — API §25.2, 2026-11-29 Human 승인), ACK 실패 원인 보관, 구독 상태 `Open`/`AckGone`/`Ended`/`Failed`(`next`·`handoff`·`flush`·`acknowledged`), `ack_unknown` 확정 경계, `AckGone` 기한·호출 기한. §5.6 wire 시험 목록 Green | **Done**(2026-12-12 — REV-096 Closed·브랜치 CI `48919995243`(`476574b`) 19/19, EV-164) |
| S5 | 호환·마감 | 링 제어 자리 5번째(종료 표시 예약) 제거(2026-12-11 Human), wire 호환 행렬(옛·새 client × 옛·새 서버 × Off/Preferred/Required), 외부 소비자 검증, 공개 표면 gate, CHANGELOG, 두 Rust 회귀·Clippy·feature·Miri·CI, EV, 독립 리뷰. REV-096 후속 의견(비차단): client `after_end()`가 End 뒤 스트림 전송 오류(RST 등)까지 `Corrupt`로 접는 부분 — `rpc_error()`로 나눌지 검토 | **Done**(2026-12-18 — [EV-165](../../05_verification/verification_evidence.md#ev-165), [REV-097](../../05_verification/reviews/REV-097_TASK052_STAGE4_S5_REVIEW.md) Closed, 브랜치 CI `49308313445`(`e9f7108`) 19/19(Windows 1.85 묶음 0 `f40` 300 ms 가정 실패 → 실패 작업 재실행 Pass, 2026-12-18 20:08 KST), main CI `50286103763`(`75ebea7`) 19/19(2026-12-18 21:45 KST)) |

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

## S2-T 종료 기한 시험 결정화 계획 (2026-12-09, Human 결정 「기한 시점을 직접 정하게(리뷰 후 별도 단계)」)

**문제:** 종료 판정 시험들이 「붙잡지 않은 종료 단계(drain·마지막 sync·`finish`·IO 스레드 종료·네트워크 봉인)가 기한(3 s 또는 300 ms) 안에 끝난다」는 실제 시간 가정에 기댄다. main CI `48088465160` Windows에서 `files_late = Some(true)`·`files_published: false`로 실패했다(제품 보고는 정확 — 늦음을 늦음으로 보고). 2026-12-01(300·700 ms → 3 s)에 이어 두 번째. 기한만 늘리면 붙잡는 시험이 기한 전체를 기다려 CI가 느려지고, 러너가 더 느리면 다시 실패한다.

**방식(시험 전용 훅, 제품 경로 변화 0):**

| 훅(`cfg(test)`) | 동작 |
|---|---|
| `expire_at`(원점 기준 ns, 0 = 없음) | 시험이 「기한 = 이 시각」을 쓴다. host는 매 턴 종료 중이면 자기 기한을 `min(기한, 그 시각)`으로, 코어 `shutdown_deadline`·종료 sync 자리 기한도 같은 값으로 당긴다(코어는 이미 `fetch_min`만 하므로 앞당김만 가능). 시각은 시험이 쓴 순간이라 host 턴이 늦어도 판정 기준이 밀리지 않는다 |
| 준비 신호 | `io_reached`(IO 스레드별: `finish` 반환 뒤 칸 쓰기 직전 또는 칸 없이 끝나는 지점), `io_published`(칸을 쓴 뒤), `io_backup`(host 대체 CAS가 칸을 실패로 씀), `core_closed`(host가 코어 Closed를 봄), `network_at_exit`(네트워크 스레드가 일을 마치고 종료 지점 — `hold_network_exit`가 붙잡는 곳) |
| `hold_report` | host가 기한 보고(`Incomplete`)를 보내지 않는다 — 호출자 쪽 「기한 + 유예」 시험용 |

시험은 넉넉한 기한(예: 60 s)으로 `shutdown`을 부르고, 보조 스레드가 「붙잡지 않은 단계가 끝났다」를 위 비트·`health()`로 확인한 뒤 `expire_at = 지금`을 쓴다. 단정은 「기한 보고가 `expire_at` 뒤에 왔다」로 바꾼다.

| 시험 | 고칠 점 |
|---|---|
| `a_cell_not_yet_written_at_the_deadline_leaves_the_verdict_open`·`one_late_io_thread_of_two_leaves_the_verdict_open` | 붙잡은 스레드가 `io_reached`, 나머지가 `io_published`인 뒤 기한 |
| `a_published_cell_settles_success_before_the_thread_is_joined` | 칸 게시(`io_published`) 뒤 기한 |
| `a_publication_after_the_deadline_is_late_even_when_closed` | 코어 Closed(`health`) 뒤 기한 → `finish` 해제(늦음이 결정적) |
| `a_backup_failed_cell_settles_failure_while_another_is_pending` | 건너뛴 스레드 종료·host 대체 CAS(`io_failed`)·붙잡은 스레드 `io_reached` 뒤 기한 |
| `a_late_host_turn_does_not_change_the_verdict` | 칸 게시 뒤 `expire_at`을 쓰고 host를 그 뒤에 놓는다(기한은 쓴 시각, host 턴은 늦음). 늦은 턴이 먼저 보내는 보고가 `Closed`든 `Incomplete`든(IO 스레드 join 시점에 따라) 판정은 게시 시각 기준 `files_late = Some(false)` |
| `a_listener_holding_the_hub_lock_does_not_delay_the_deadline_report`·`a_held_stream_registry_does_not_delay_the_deadline_report` | 파일 게시 뒤 기한, 「기한 보고가 `expire_at` + 2 s 안」 |
| `a_network_thread_not_yet_ended_keeps_the_shutdown_open_after_final_counts`(300 ms) | 네트워크 스레드가 종료 지점(`network_at_exit`)에 닿은 뒤 기한 — host는 스레드가 붙잡혀 있어 기한에 봉인한다 |
| `an_unresponsive_host_returns_at_the_deadline_plus_the_grace` | `hold_report`(기한 보고 없음) + `hold_host`(코어 Closed 뒤 턴 없음)로 host가 어디에 있든 아무것도 보내지 않는다 → 호출자가 기한 + 유예에 `Unresponsive`(시간 계약 시험이라 실제 기한 유지, 3 s → 1 s). 해제 뒤 `Closed`·코어 성공·파일 판정 확정만 단정(「게시가 기한 전」은 `a_late_host_turn…`이 본다) |

**같은 가정이 남은 곳(전수 조사 2026-12-09):** 통합 시험 `dot-logger-client/tests/tc_015_network.rs`의 `a_lingering_tap_client_delays_closed_but_not_the_file_verdict`(300 ms 안에 파일 게시 가정). 통합 시험은 `cfg(test)` 훅을 쓸 수 없어(크레이트 밖 컴파일) 이 단계 범위 밖이다 — 처리 방법(시험용 feature·단정 완화·기한 조정)은 따로 판단한다. 같은 파일의 `a_silent_subscriber_is_settled_at_the_deadline`(300 ms)은 ACK하지 않는 구독자라 시간과 무관하다.

**완료 조건:** 위 시험에 실제 시간 여유 단정이 남지 않는다(상한 대기 제외). 돌연변이로 판정 경로 검출력 유지 확인, 독립 리뷰, 브랜치 CI(Windows 포함) 초록, push.

**S2-T Done(2026-12-10):** [REV-094](../../05_verification/reviews/REV-094_TASK052_S2T_REVIEW.md) Closed(RV-374~377, 4차 재확인 Pass), 브랜치 CI `48514515205` 19/19, [EV-162](../../05_verification/verification_evidence.md#ev-162). 무응답 시험의 실제 시간 단정은 하한(다 기다렸는가)만 남고, 수신 상한은 시험 빌드에서 주입한 수신기가 넘긴 값으로 확인한다. 같은 가정이 남은 `tc_015_network.rs` legacy tap 시험은 범위 밖 잔여 그대로다.

## S3 wire (2026-12-11)

근거: MS-013 §5.6 wire·End 수치·End·ACK·EOF 순서·표시 표현과 인코딩 상한·H3, §6 wire 행(2026-11-28 Human 승인). 계약은 [API §25.4 S3](../../03_design_artifacts/interface_contract.md#254-전송-스위치-task-052-단계-4). 새 승인 사항 없음.

| 묶음 | 내용 |
|---|---|
| S3-a proto·wire 선언 | `SubscribeRequest.epoch_markers`(9), Frame `epoch_markers`(16)·`marker`(17)·`end`(18), 새 메시지 `EpochMarker`·`StreamEnd`. 서버·client 두 사본에 kind·모드·이유 상수, `check-remote-protocol.py`가 상수 일치까지 검사. client는 S4 전까지 `MARKERS_OFF`를 보낸다 |
| S3-b hub End | 종결 이유 4종(`Shutdown`·`MarkerOverflow`·`Limit`·`Lease`)과 종결 직후 그 구독의 `cut`·`unacked`(ledger `end_counts`)를 한 번 보관. 표시 구독은 종결 뒤 End 이벤트 1회 → 이후 `Gone`. 정상 종료는 대기 표시·Gap 먼저, 강제 종료는 즉시. hub 닫힘 뒤 `try_close`가 못 끝낸 표시 구독은 다음 호출에서 자기 종결 |
| S3-c 서버 | 요청 모드 판정(Preferred·Required·스위치 없는 hub·잘못된 값), 핸드셰이크 답, 표시·heartbeat·End frame, End 뒤 EOF, 표시 구독 타이머 = heartbeat 시각(`next_due`) |
| S3-d 인코딩 상한·후속 ① | `marker_frame_bytes(P)`(실제 encoder, 최악값, gRPC 머리 5 B) ≤ `message_bytes`를 facade 시작에서 검사(`InvalidBudget`). hub 표시 이벤트는 12P wire 바이트만 든다(`Box` 복제 제거) |

**REV-095 최초 Conditional 조치(2026-12-11, RV-378~381):** Subscribe 전용 codec(frame별 넘김, 버퍼 시작 = `message_bytes`), 강제 종결도 대기 Gap을 End 앞에 송신·`Disconnect` 넘침 사본 Gap, 종료 drain 중 ACK 접수·종결 뒤 거절 시험(`network_draining` 신호), proto 코드 기준표·중첩 타입 대조·자가 시험(CI). EV-163 「REV-095 조치」 줄.

**REV-095 1차 재확인 Conditional 조치(2026-12-11, RV-378 잔여·RV-382):** 구독당 송신 몫을 `2M` → `5M + 20`(Human 「예약 산식에 포함」, 골든 `l1_remote` 1회 갱신), encoder 경로 최고 바이트 시험. End 앞 순서를 종료 이유와 무관하게 「대기 표시·Gap 먼저」로 통일(초기 표시가 언제나 첫 이벤트).

**S3에서 넘긴 판단 — 결정(2026-12-11 Human, 세션 관리자 전달):** ① 링 제어 자리 5번째(「종료 표시」 예약, §25.2에서 정지 플래그로 대체돼 쓰이지 않음)는 **S5 마감 때 지운다**(Plan 수치 변화는 S5에서). ② 표시 요청 구독 수는 **공개하지 않는다**(`OutputState::subscribers`는 표시 요청 여부와 무관한 전체 수 그대로).

**S3 Done(2026-12-12):** [REV-095](../../05_verification/reviews/REV-095_TASK052_STAGE4_S3_REVIEW.md) Closed(RV-378~383, 5차 재확인 Pass), 브랜치 CI `48801228602`(`5f7bb5f`) 19/19(3 OS × 2 Rust·exchange·audit·Miri·integration-surface — macOS 골든 `l1_remote` Apple 줄의 산식 계산값도 이 run에서 확인), [EV-163](../../05_verification/verification_evidence.md#ev-163). 처리량 영향은 TASK-053.

## S4 client (2026-12-12)

근거: MS-013 §5.6 「End 수치」·「`ack_unknown` 확정 경계」·「End와 ACK 오류의 우선순위」·「구독 상태와 공개 메서드」·「`AckGone` 기한」·wire 시험 목록, §6 client 행, API §25.2 Q7(2026-11-28·29 Human 승인). 새 승인 사항 없음. 아래 「정한 것」은 승인 설계 안의 구현 세부다.

| 단계 | 내용 |
|---|---|
| S4-a 공개 타입 | `EpochMarkers { Off(기본), Preferred, Required }`, `RemoteClient::epoch_markers(mode)`(이후 `subscribe`에 적용), `RemoteSubscription::has_epoch_markers()`(핸드셰이크 답), `RemoteEvent::Epoch { epoch, enabled, at_ns, boundary: Vec<u64> }`·`RemoteEvent::End { reason, server_cut, server_unacked, ack_unknown }`, `EndReason { Shutdown, MarkerOverflow, Limit, Lease }`. `EpochMarkers`·`EndReason`·`RemoteEvent`·`ClientError`와 새 두 변형에 `#[non_exhaustive]`, 저장소 안 `_` 팔 |
| S4-b 핸드셰이크·frame | Required인데 답이 거짓(옛 서버) → `RemoteError::Unsupported`, Off인데 참 → `Corrupt`. 표시 구독만 kind 3·4·5를 받고 아니면 `Corrupt`. heartbeat는 내부에서 소비(돌려주지 않음). 경계는 12 B 단위·생산자 0, 1, … 연속이어야 하고 아니면 `Corrupt`. 알 수 없는 End 이유도 `Corrupt` |
| S4-c 구독 상태 | `lost` 플래그를 상태 `Open`·`AckGone { 기한 }`·`Ended { ack_unknown, acknowledged }`·`Failed`로 바꾼다. 표시 구독에서만 `Gone` ACK 실패가 `AckGone`(기한 = 처음 관측 + `timeout`, 재설정 없음, 대기 ACK 버림, 새 ACK 없음)으로 가고, 그 밖의 실패·표시 안 한 구독은 지금처럼 `Failed`. End를 읽으면 `acknowledged`를 고정하고 `ack_unknown = handoff 수 − 고정값`, 응답 대기 RPC 중단, 스트림 닫음. 메서드별 동작은 MS-013 §5.6 구독 상태 표 그대로, `next()` 대기 상한은 호출 기한과 `AckGone` 기한 중 이른 쪽(같으면 `AckGone` 우선 → `Failed`) |
| S4-d 시험 | 단위(결정적): 시험 빌드에서만 frame 원천을 주입 채널로, ACK RPC를 시험이 응답 시점·결과를 정하는 채널로 바꾸고, tokio 정지 시계로 기한을 진행한다(실제 시간 단정 없음). §5.6 wire 시험 목록 경우마다 1건 이상. 실제 gRPC(facade): Preferred 구독의 초기 표시·토글 표시·종료 End{Shutdown}·`Ok(None)`, legacy tap에 Required → `Unsupported`·Preferred → 표시 없음, Off는 지금과 같음 |

dev-dependency: `tokio`에 `test-util`(정지 시계) — 이미 쓰는 패키지의 기능만 켬, 새 패키지 없음.

**S4 Done(2026-12-12):** [REV-096](../../05_verification/reviews/REV-096_TASK052_STAGE4_S4_REVIEW.md) Closed(최초 Conditional RV-384~387 → 1차 재확인 Pass), 브랜치 CI `48919995243`(`476574b`) 19/19, [EV-164](../../05_verification/verification_evidence.md#ev-164). 후속 의견 1건(End 뒤 전송 오류의 `Corrupt` 접기)은 S5 행.

## S5 호환·마감 (2026-12-14)

근거: MS-013 §6 wire 행(「같은 major에서 옛↔새 client·서버 조합 시험」)·K9, 2026-12-11 Human 결정(링 제어 자리 5번째 삭제), REV-096 후속 의견. 새 승인 사항 없음.

| 묶음 | 내용 | 시험 |
|---|---|---|
| S5-a 링 제어 자리 | `observer.rs`의 `CONTROL_SLOTS = 5`를 없애고 `MARKER_SLOTS`(K = 4) 하나로: entry 링 = `ring_records` + 4, 제어 자리 4개, 예약 산식도 4. 자리 재사용 안전(읽는 쪽이 값을 다 읽은 뒤 Release로 `markers_taken` 증가, 쓰는 쪽은 Acquire로 보고 K − 1개 이하일 때만 넣음). 네트워크 출력의 external 예약이 표시 자리 1개 + entry 1개만큼 준다. 골든 6구성은 네트워크 출력이 없어 불변 | `the_control_area_is_k_slots_and_reserved_as_such`(먼저 실패 확인), 기존 `the_control_area_holds_four_markers`가 4자리 순환 재사용을 덮음 |
| S5-b wire 호환 행렬 | 옛 = v0.1.1 태그. `tests/wire_v0_1_1/wire.rs`는 태그의 client `wire.rs`를 바이트 그대로(`cmp` 확인, rustfmt 뒤에도 같음). 옛 client는 v0.1.1 요청·ACK 타입으로 직접 gRPC를 부르고 frame을 원시 바이트로 받아 「v0.1.1 타입으로 decode → encode가 같은 바이트」(모르는 필드 없음)·kind ≤ 2를 단정. 옛 서버는 v0.1.1 타입과 v0.1.1 서버의 handshake·chunk·ACK 응답 코드를 옮긴 대역 | 아래 행렬 |
| S5-c REV-096 후속 | `after_end()`: End 뒤 EOF 자리의 **오류 상태**는 End 앞과 같은 분류(`rpc_error` — RST 등 연결 끊김은 `Transport`, 서버 상태는 그 코드), **frame**만 규약 위반 `Corrupt`. 둘 다 한 번 뒤 `Ok(None)`, End 계수 불변 | `a_marker_stream_must_end_with_end_then_eof`에 `internal → Transport`·`not_found → Gone` 행(먼저 실패 확인) |
| S5-d 마감 | CHANGELOG(제어 자리·End 뒤 오류 분류), API §25.4(S2 링 제어 영역 행·S4 End·EOF 행), MS-013 §5.10 예약 행·§5.9 시험 문구, 두 Rust 회귀·Clippy·rustdoc·feature 행렬·외부 소비자·표면 gate·프로토콜 검사·Miri(observer), EV-165, 독립 리뷰 REV-097, 브랜치 CI | — |

**wire 호환 행렬(`tests/tc_015_wire_compat.rs` + 기존 시험):**

| client | 서버 | 모드 | 기대 | 시험 |
|---|---|---|---|---|
| v0.1.1 | 이 버전 네트워크 출력(스위치) | 요청 필드 없음(= Off) | 토글해도 표시·heartbeat·End 없음, 모든 frame이 v0.1.1 타입으로 손실 없이 왕복, 꺼진 동안 기록 미도착, v0.1.1 ACK로 정산, 종료는 v0.1.1이 알던 오류 상태(`NOT_FOUND`) | `a_v0_1_1_client_on_a_switch_output_reads_only_v0_1_1_frames` |
| v0.1.1 | 이 버전 legacy tap `remote()` | 같음 | 같음 | `a_v0_1_1_client_on_the_legacy_tap_reads_only_v0_1_1_frames` |
| 이 버전 | v0.1.1(대역) | Off·Preferred·Required | Off·Preferred: `has_epoch_markers()` 거짓, 기록·ACK 그대로, 끝은 `Gone`. Required: 기록 전 `Unsupported`. 대역은 세 요청 모두 v0.1.1 타입으로 읽음(새 필드 무시) | `this_client_on_a_v0_1_1_server_in_each_marker_mode` |
| 이 버전 | 이 버전(스위치·legacy tap) | Off·Preferred·Required | S3·S4 결과 | `tc_015_network.rs`(S4 3개 + Off 토글), `marker_wire_tests.rs`(S3) |
| v0.1.1 | v0.1.1 | — | 바뀐 것 없음 | — |

돌연변이 2종 검출: 서버가 Off 구독에도 표시를 허용(`MARKERS_OFF => has_switch()`) → 옛 client 행이 「모르는 필드」로 실패, client가 Required + 답 거짓을 허용 → 옛 서버 행이 실패.

## Human 확인 필요 사항

- 이 Task가 끝나면 0.2.0-alpha(「DB 조합 미포함」)를 낼지 MS-010과 함께 결정한다(H).

## 완료 기준

- [x] FR-023 수락 시험·wire 호환 행렬 Pass — §5.6 시험(S1~S4, EV-159~164)·호환 행렬(S5, EV-165), 3 OS × 2 Rust CI 포함(2026-12-18).
- [x] 표면 gate·외부 소비자·CI Pass, 독립 리뷰 Pass, EV — REV-092~097 Closed, EV-159~165, main CI `50286103763`(`75ebea7`) 19/19(2026-12-18 21:45 KST)(2026-12-18).
