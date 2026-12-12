# REV-095 — TASK-052 S3 원격 구독 프로토콜 독립 리뷰

| 항목 | 내용 |
|---|---|
| 일자 / 리뷰어 | 2026-12-11 / Codex |
| 대상 | [요청서](REV-095_REQUEST.md), `task-052-s3`의 `c5514ae..63c0edf` 지정 범위(코드 `f10c147`), [TASK-052 S3](../../04_implementation/tasks/TASK-052.md#L72), [API §25.4 S3](../../03_design_artifacts/interface_contract.md#L1811), [EV-163](../verification_evidence.md#ev-163) |
| 종합 판정 | 최초·1~3차 재확인 **Conditional**. 4·5차 재확인 **Pass** — 신규·잔여 P1 0건, P2 0건, P3 0건 (§8·§10) |
| 상태 | **Closed**(2026-12-12) — RV-378~383 조치 확인, 브랜치 CI `48801228602`(`5f7bb5f`) 19/19로 위임 수락 |

## 1. 요약정리

**송신 메모리 예약과 실제 gRPC 인코딩 버퍼를 맞춰야 한다.** 개별 프레임 최대 길이는 검증되지만, Tonic은 준비된 여러 프레임을 한 버퍼에 인코딩한다. 종료 중에는 ACK를 받아야 하고 종결 뒤에는 거절해야 하는데, 새 종료 시험은 그 경계에서 ACK를 보내지 않는다.

| 확인 | 결과 |
|---|---|
| 호환과 협상 | 서버·클라이언트·proto의 현행 번호와 선언은 일치한다. Off는 새 프레임을 받지 않고, 스위치가 없는 hub는 Preferred를 평문으로 처리하며 Required를 거절한다. 실제 소켓 시험으로 모드 협상과 기존 구독의 종료 상태를 확인했다. 옛 서버에서 필드가 빠지면 prost의 기본값은 false다. 구버전 바이너리 호환 행렬은 S5에 예정돼 있다. |
| 종결과 계수 | 처음 종결할 때 큐와 ACK 대기 사본을 정산한 직후 `cut`·`unacked`를 복사한다. ledger 잠금 안에서 처리하므로 다른 구독이 슬롯을 재사용하기 전에 값이 고정된다. 정상 종결은 남은 Gap·표시를 순서대로 송신하고 강제 종결은 End로 바로 간다. 초기 표시 전후의 MarkerOverflow 시험은 모두 통과했다. 강제 종결에서 아직 송신하지 않은 Gap의 범위는 RV-380에 기록했다. |
| 잠금과 유휴 처리 | 닫힌 hub를 다음 호출에서 종결하는 경로도 ledger → 구독 상태 순서를 지킨다. 봉인은 접근 가능한 구독을 먼저 종결하고 ledger에 남은 슬롯을 정산한다. heartbeat 시각은 이벤트 판정과 같은 잠금 구간에서 얻고 서버 폴링은 한 호출에서 두 번으로 제한한다. host는 네트워크 경로의 기한을 별도로 감시하고 리스너는 종료 유예 후 runtime을 정리한다. |
| 독립 실행 | Linux Rust 1.96.0에서 원격 프로토콜 6개, hub/ledger 36개, facade 지정 시험 2개 통과. Rust 1.85.0에서 원격 어댑터 시험 59개 통과. fmt, 대상 diff 공백, 프로토콜 검사(12 메시지·100 필드·13 코드, protoc 포함) 통과. 저장소 밖에서 Tonic 합산 버퍼와 프로토콜 검사 누락을 재현했다. **미확인** Windows·macOS, 소켓 송신 창 포화 시 전체 heap 피크, EV-163의 돌연변이 11종 전체 재실행. |

## 2. 파일 변경표

| 구분 | 파일 | 내용 |
|---|---|---|
| 생성 | 이 리뷰 문서 | 최초 판정과 지적 |
| 수정 | [project_state.md](../../06_evolution/project_state.md) | REV-095 Open 등록 |
| 검토 | [logger.proto](../../../proto/logger.proto), [프로토콜 검사](../../../scripts/check-remote-protocol.py), [서버 wire.rs](../../../crates/dot-logger/src/adapters/remote/wire.rs), [클라이언트 wire.rs](../../../crates/dot-logger-client/src/wire.rs) | 협상 필드, 프레임 선언과 코드 검사 |
| 검토 | [서버](../../../crates/dot-logger/src/adapters/remote/server.rs), [hub](../../../crates/dot-logger/src/adapters/remote/hub.rs), [ledger](../../../crates/dot-logger/src/adapters/remote/ledger.rs), [원격 모듈](../../../crates/dot-logger/src/adapters/remote/mod.rs) | 프레임 발행, 타이머, 종결 계수와 잠금 |
| 검토 | [facade](../../../crates/dot-logger/src/logger/mod.rs), [facade 시험](../../../crates/dot-logger/src/logger/tests.rs), [wire 시험](../../../crates/dot-logger/src/adapters/remote/marker_wire_tests.rs), [ledger 시험](../../../crates/dot-logger/src/adapters/remote/ledger_tests.rs) | 시작 크기 한도, 종료·호환·표시 순서 검증 |
| 검토 | [클라이언트 전송](../../../crates/dot-logger-client/src/transport.rs), [클라이언트 codec](../../../crates/dot-logger-client/src/codec.rs), [CHANGELOG](../../../CHANGELOG.md#L132), [API §25.4](../../03_design_artifacts/interface_contract.md#L1811) | Off 기본값, 호환 계약과 S3 변경 설명 |

## 3. 클래스(타입) 변경표

| 구분 | 위치 | 타입 | 역할 |
|---|---|---|---|
| 수정 | 서버·클라이언트 wire | `SubscribeRequest`, `Frame` | 표시 협상과 부가 프레임 운반 |
| 추가 | 서버·클라이언트 wire | `EpochMarker`, `StreamEnd` | 생산자 경계와 종료 사본 수 표현 |
| 추가·수정 | hub | `EndValues`, `EndCause`, `Event`, `SubState`, `Subscription`, `Shared` | 표시 경계 패킹, 최초 종결 스냅샷, End 1회 전달 |
| 수정 | ledger·서버·facade | `Ledger`, `SubscriptionStream`, `LoggerBuilder` | 구독 계수 조회, 이벤트 인코딩과 종료, 시작 검증 |

## 4. 리뷰 포인트

| ID | 중요도 | 위치·계약 | 문제 | 처리 제안 | 처리담당 판정 | 상태 |
|---|---|---|---|---|---|---|
| RV-378 | P2 | [서버 codec](../../../crates/dot-logger/src/adapters/remote/server.rs#L323), [구독 예약](../../../crates/dot-logger/src/adapters/remote/types.rs#L59), [API 예약](../../03_design_artifacts/interface_contract.md#L1825) | 개별 메시지 한도로 합산 인코딩 버퍼를 제한하지 못한다 | Subscribe codec의 배치·버퍼를 제한하거나 실제 동시 보유 상한을 예약한다 | 수용 — 조치 확인 (§8) | Resolved |
| RV-379 | P2 | [종료 시험](../../../crates/dot-logger/src/logger/tests.rs#L2093), [MS-013 종료 순서](../../04_implementation/milestones/MS-013.md#L373) | ACK 창을 닫는 시점을 시험이 구별하지 못한다 | 종료 중 유효한 ACK의 성공과 종결 뒤 거절을 경계 양쪽에서 검증한다 | 수용 — 조치 | Resolved |
| RV-380 | P3 | [강제 종결 계약](../../03_design_artifacts/interface_contract.md#L1821), [End 발행](../../../crates/dot-logger/src/adapters/remote/hub.rs#L434), [Gap 회계](../../../crates/dot-logger/src/adapters/remote/hub.rs#L1006) | 미전송 Gap에 해당하는 사본은 End에서 복원할 수 없다 | 서버 보고에만 남는 사본 범위를 계약에 명시하고 경계 사례로 고정한다 | 수용 — 코드로 조치(대기 Gap을 End 앞에 송신) | Resolved · 신규 RV-382 |
| RV-381 | P3 | [프로토콜 검사](../../../scripts/check-remote-protocol.py#L12), [proto 선언](../../../proto/logger.proto#L98) | 두 Rust 사본이 같이 어긋난 코드값과 잘못된 중첩 타입을 통과시킨다 | 기준 번호표와 중첩 메시지 이름까지 비교하고 음성 시험을 추가한다 | 수용 — 조치 | Resolved |
| RV-382 | P2 | [가입 계약](../../04_implementation/milestones/MS-013.md#L359), [종결 송신](../../../crates/dot-logger/src/adapters/remote/hub.rs#L435) | 초기 표시 전 강제 종결 때 Gap이 첫 이벤트가 된다 | 가입 계약에 맞춰 첫 이벤트를 정하고 세 종결 이유를 시험한다 | 수용 — 조치 확인 | Resolved |
| RV-383 | P3 | [API §25.4 S3](../../03_design_artifacts/interface_contract.md#L1821), [TASK-052 결정](../../04_implementation/tasks/TASK-052.md#L87) | 초기 종료 예시가 Gap 조건을 빠뜨렸고 다섯 번째 자리 결정이 미결로 남았다 | 예시에 대기 Gap 조건을 표시하고 S5 결정과 맞춘다 | 수용 — 조치 확인 | Resolved |

### RV-378 — 인코딩 버퍼는 한 메시지 길이보다 클 수 있다

**[리뷰어]** 12P B 경계를 한 번만 만들도록 바뀐 부분과 각 메시지의 크기 검증은 맞다. 실제 Subscribe 경로는 기본 `ProstCodec`을 쓴다. 고정된 Tonic 0.13.1의 `BufferSettings`는 8 KiB로 시작하고, 인코딩된 메시지들을 기본 32 KiB 배치 기준에 닿거나 소스가 Pending/EOF가 될 때까지 같은 버퍼에 붙인다. `max_encoding_message_size` 검사는 이번에 붙인 메시지만 검사한다. 따라서 기존 chunk 구독에도 같은 배치가 있으며, S3 표시가 이미 데이터가 쌓인 버퍼에 추가되는 경우에도 API가 명시한 구독당 2개 메시지분의 상한은 성립하지 않는다. 전체 프로세스 RSS나 다른 예약 항목의 소진 여부는 이 검증에서 측정하지 않았다. [Subscribe codec](../../../crates/dot-logger/src/adapters/remote/server.rs#L315) · [Tonic 버전](../../../Cargo.lock#L1570)

저장소 밖에서 같은 Tonic 버전과 기본 codec, `max_encoding_message_size(2048)`로 실행했다. 1,024 B 데이터가 든 chunk 3개와 166명 경계가 든 표시 1개의 gRPC 프레임 길이는 각각 1,038 / 1,038 / 1,038 / 2,016 B였다. 첫 응답 DATA 항목은 네 프레임을 담은 **5,130 B**로, 두 메시지분인 4,096 B를 인코딩된 데이터만으로 초과했다. chunk는 실제품 메타데이터 일부를 생략한 최소 메시지로도 재현됐다. Subscribe의 초기 버퍼·배치·할당 증가를 한도에 맞추거나 해당 버퍼를 포함해 실제 동시 보유량을 예약하고, 최소 메시지 한도에서 준비된 chunk와 표시를 이어 송신하는 경로를 검증한다.

**[처리담당]** 수용. Subscribe 전용 codec(`SubscribeCodec`)을 두어 encoder를 `BufferSettings::new(message_bytes, 0)`으로 바꿨다 — frame 하나를 인코딩할 때마다 바로 HTTP/2에 넘기고, 버퍼는 한 메시지 크기에서 시작한다(Tonic 0.13.1 `EncodedBytes`: `buf.len() >= yield_threshold`이면 넘김). 그래서 서버 코드가 구독마다 쥐는 것은 인코딩 중인 frame과 인코딩 버퍼 하나로 `2 × message_bytes` 안이다(chunk 구독에도 같이 적용). 넘긴 뒤 HTTP/2 송신 대기열에 머무는 양은 상대의 흐름 제어 창에 묶이고, 승인된 §5.10 「tokio runtime·TLS·HTTP2 = 예약 밖(측정값 공개)」 행에 속한다 — API §25.4 S3 행의 이전 「2개 메시지분 상한」 서술을 이 구분으로 고쳤다. 시험 `the_subscribe_encoder_hands_each_ready_frame_on_alone`: 리뷰 재현과 같은 입력(2,048 B 한도, 1,024 B chunk 3개 + 생산자 166개 표시)을 `EncodeBody`로 인코딩하면 조각 4개·각 ≤ 2,048 B이고, 같은 입력을 기본 encoder에 넣으면 4,096 B를 넘는 한 조각이 된다(시험이 차이를 구별함). 돌연변이(문턱 32 KiB) 검출. frame별 넘김의 처리량 영향은 미측정 — TASK-053 측정 항목.

### RV-379 — 종료가 시작된 뒤 열려 있어야 하는 ACK 창을 시험하지 않는다

**[리뷰어]** facade 시험의 ACK 분기는 두 ACK를 모두 처리한 뒤 `shutdown`을 시작한다. 미확인 분기는 ACK를 한 건도 보내지 않고 `Shutdown` 반환값도 버린다. 즉시 종결하는 구현도 두 분기에서 각각 `unacked=0`, `unacked=2`를 만들 수 있다. 소켓 시험은 직접 봉인한 뒤 End→EOF를 확인하고 ACK RPC는 호출하지 않는다. 기존 일반 구독 시험은 ACK 없는 종료의 기한 경로를 별도로 확인하지만, 표시 구독에서 종료 시작과 봉인 사이의 ACK 접수는 다루지 않는다. [facade 시험](../../../crates/dot-logger/src/logger/tests.rs#L2127) · [소켓 시험](../../../crates/dot-logger/src/adapters/remote/marker_wire_tests.rs#L377) · [일반 구독 기한 시험](../../../crates/dot-logger-client/tests/tc_015_network.rs#L614)

기존 시험용 기한 제어를 써서 종료가 drain에 들어간 뒤 봉인 전에 유효한 ACK를 보내 반영되는지 확인한다. 이후 종결된 구독에는 남은 유효한 ACK가 `NOT_FOUND`로 돌아오고 End 값이 고정되는지 확인한다. 기한 전 조기 봉인을 넣어 시험에서 실패하는지도 확인하면 이 경계를 직접 검증할 수 있다.

**[처리담당]** 수용. 네트워크 스레드가 정지 요청 뒤 링을 비우고 ACK를 기다리기 시작하는 지점에 시험 신호 `network_draining`(`cfg(test)`)을 두었다. facade 시험을 `the_shutdown_drain_takes_acks_until_the_end_and_refuses_them_after`로 바꿨다: 송신된 사본 2개를 쥔 표시 구독에서 `shutdown(60 s)`을 다른 스레드로 시작하고, 신호 뒤 구독이 열려 있음(`ended_by() == None`)·첫 ACK 반영·아직 열려 있음을 확인한다. 이어 ① 둘째 ACK → drain이 곧 끝나 `End{Shutdown, 0, 0}` ② 기한을 `expire_at`으로 지금으로 당김 → `End{Shutdown, cut 0, unacked 1}`, 남은 ACK는 `Gone`이고 hub의 `acked`·`unacked`는 그대로, 이후 `Gone`. 돌연변이 「drain 진입 전 봉인」(조기 봉인)이 이 시험에서 실패한다. ACK RPC는 `ack_batch`를 그대로 부르고 `Gone`은 기존 `NOT_FOUND` 변환이므로 시험은 hub 경계에서 본다.

### RV-380 — 강제 종결 때 아직 송신하지 않은 Gap은 서버 보고에만 남는다

**[리뷰어]** API의 강제 종료 문구는 미전송 Gap의 손실도 End와 앞서 받은 Gap으로 알 수 있다고 읽힌다. 창 크기 1인 구독에서 초기 표시를 읽고, 기록 1을 큐에 넣고, 기록 2를 포화로 버린 뒤 새 표시 두 개를 소비 없이 넣으면 `MarkerOverflow`가 된다. 기록 2는 첫 대기 표시의 Gap에 있지만 종결 뒤 바로 End를 내므로 클라이언트에 Gap은 가지 않는다. End의 `cut=1, unacked=0`은 기록 1만 나타내고 기록 2는 서버의 `gap`에 남는다. `Disconnect`로 한도를 넘긴 사본도 별도 `gap`으로 정산된다. 승인된 End 의미에 맞춰 API와 CHANGELOG에서 이 범위를 명시하고, 대기 Gap을 가진 강제 종결 시험에서 이벤트 순서와 서버 계수를 함께 확인한다.

**[처리담당]** 수용하되 문구가 아니라 코드로 막았다(원칙 「버릴 땐 버리고 보고를 정확히」). 강제 종결에서도 기다리던 Gap — 대기 표시의 Gap, 표시 뒤 Gap — 을 End 앞에 보낸다(대기 표시는 여전히 보내지 않음). `Disconnect` 한도를 넘긴 사본도 종결 전에 마지막 Gap으로 둔다. 그래서 표시 구독의 transfer 번호는 모두 받은 기록·Gap·End 수치로 설명되고 Gap frame의 사본 수 = hub `gap`이다. 시험: 리뷰의 경우를 그대로 만든 `a_forced_end_still_reports_its_waiting_gaps_before_the_end`(Gap 2 → Gap 3 → `End{MarkerOverflow, cut 1, unacked 0}`, hub `gap` 2), `a_window_limit…`(Gap 2 → `End{Limit}`). 돌연변이 2종(Gap 생략, `Disconnect` Gap 생략) 검출. 표시를 요청하지 않은 구독은 지금처럼 종결이 오류 상태라 Gap도 없다(변경 없음). API §25.4 S3 「End 앞 순서」 행·CHANGELOG 반영. [Gap 배치](../../../crates/dot-logger/src/adapters/remote/hub.rs#L574) · [계수 전이](../../../crates/dot-logger/src/adapters/remote/hub.rs#L1006) · [L3 보존식](../../04_implementation/milestones/MS-013.md#L250)

### RV-381 — 프로토콜 검사에서 코드값과 메시지 연결이 빠져 있다

**[리뷰어]** 검사기는 두 Rust 사본의 코드값이 같은지 본다. proto의 코드 번호는 주석에만 있고 검사 입력에 들어가지 않는다. 또한 중첩 필드는 모두 `message`라는 동일한 분류로 비교하므로 그 필드가 가리키는 타입 이름이 달라도 통과한다. 임시 복제본에서 각각 ① 두 Rust 사본의 `KIND_MARKER`를 3에서 9로 변경, ② proto의 17번 필드 타입만 `StreamEnd`로 변경, ③ 클라이언트의 17번 필드 타입만 `Option<StreamEnd>`로 변경했다. 세 경우가 모두 종료 코드 0과 protoc Pass를 반환했다. Rust 한쪽의 코드값만 바꾼 대조군은 실패했다. 필드 번호·현행 wire 형식은 유지하며 공통 코드값의 기준표와 중첩 타입 이름을 대조하도록 한다.

**[처리담당]** 수용. `logger.proto`에 기계가 읽는 기준표(`// wire-code 이름 = 값` 13줄)를 두고, 검사기가 각 Rust 사본의 상수 전체를 그 표와 대조한다(이름·값·그룹 안 중복). 중첩 필드는 `message 타입이름`으로 비교하고(proto의 타입, Rust의 `Option<…>`/`Vec<…>` 안 타입), proto가 모르는 메시지를 가리키면 실패한다. `--root`로 다른 트리를 검사할 수 있게 했고, 자가 시험 `scripts/test_check_remote_protocol.py` 7건(그대로 통과, 두 사본 함께 3→9, 한 사본만, 기준표 값 변경, 기준표 항목 누락, proto 17번 타입 `StreamEnd`, client 17번 `Option<StreamEnd>`)이 모두 기대대로다. CI `integration-surface` 작업에 자가 시험 단계를 추가했다. [스크립트](../../../scripts/check-remote-protocol.py#L12) · [proto 필드](../../../proto/logger.proto#L100)

### 후속 의견

- S4가 새 End를 해석할 때 실제 소켓에서 읽지 않는 표시 구독을 한 건 포함하면 기한 보고, 리스너 종료 유예, End를 전달하지 못한 경우를 함께 검증할 수 있다. 이번 리뷰는 host의 비차단 종료와 유예 타이머를 코드로 확인했다. [리스너 종료](../../../crates/dot-logger/src/logger/remote.rs#L852)

## 5. 1차 재확인 (2026-12-11)

대상 `256886b..b60e9eb`(제품 조치 `d7510b5`). **Conditional — P1 0건, P2 2건(잔여 1·신규 1), P3 0건.**

| 항목 | 독립 확인 |
|---|---|
| RV-378 · Open | Subscribe 경로에 전용 codec이 연결됐고, 2,048 B 시험에서 조각 네 개가 각각 한 메시지로 나간다. 메시지 한도 2,991 B에서 실제 인코딩 버퍼가 4,096 B로 커지는 사례가 남았다. |
| RV-379 · Resolved | 실제 logger가 정지 요청 뒤 링을 비운 시점에 시험 신호를 관측한다. 유효한 ACK와 계수를 확인한 뒤 마지막 ACK와 시험용 기한 도래를 각각 실행한다. 기한으로 끝난 경우 End 이후 ACK는 `Gone`이고 게시 계수가 불변이다. 서버 ACK RPC가 같은 `ack_batch`를 부르고 `Gone`을 `NOT_FOUND`로 변환하는 경로도 확인했다. |
| RV-380 · Resolved | 초기 표시 이후 강제 종결에서 표시 앞뒤 Gap을 송신하고, `Disconnect`의 초과 사본도 Gap으로 보고한다. 초기 표시를 아직 못 낸 경우의 순서 회귀는 RV-382에 기록했다. |
| RV-381 · Resolved | schema 기준 코드표와 두 Rust 사본을 각각 대조하고, 중첩 메시지 이름을 포함한다. 원래 통과했던 세 변형을 포함한 자가 시험 7건이 통과했고 CI 실행 위치를 확인했다. |

### RV-378 잔여 (P2) — 프레임별 전송에서도 인코딩 버퍼 용량이 커진다

**[리뷰어]** `BufferSettings::new(max, 0)`은 초기 용량과 반환 시점을 정한다. Tonic 0.13.1은 내보낸 DATA를 `split_to(...).freeze()`로 같은 할당에서 분리한다. 이전 조각이 살아 있으면 다음 프레임을 쓰는 `BytesMut`가 새 버퍼를 할당할 수 있고, 추가 쓰기에는 `bytes` 1.12.1의 용량 증가가 적용된다. [Subscribe codec](../../../crates/dot-logger/src/adapters/remote/server.rs#L346) · [API 예약](../../03_design_artifacts/interface_contract.md#L1825) · [bytes 버전](../../../Cargo.lock#L116)

저장소 밖에서 두 의존성의 고정 버전과 같은 encoder 설정으로 실행했다. `message_bytes=2,991`(245명 최악 표시가 시작 검증에 맞는 크기), 구독 ID 1, 245명 packed 경계를 담은 표시 두 개를 준비했다. 첫 DATA 조각을 보유한 상태에서 둘째를 폴링하면 각각의 wire 길이는 2,982 B였으며 둘째를 인코딩하는 동안 allocator에 **4,096 B** 재할당을 요청했다. 현재 인코딩 버퍼와 현재 표시의 경계 2,940 B만으로 **7,036 B**이며 예약 5,982 B를 초과한다. 앞서 내보낸 DATA 조각의 할당은 합계에서 제외했다. 기존 시험은 `data.len()`을 보고 첫 DATA를 보관하지 않아 이 사례를 검출하지 못한다. 실제 버퍼 상한을 제한하거나 용량 증가까지 예약에 포함하고 이전 DATA가 보유된 상태에서 현재 인코딩 할당을 검증한다. HTTP/2 계약 문구도 Hyper가 DATA 한 조각을 먼저 받아 흐름 제어 용량이 날 때까지 보유할 수 있는 동작에 맞춘다. [길이 시험](../../../crates/dot-logger/src/adapters/remote/marker_wire_tests.rs#L185)

**[처리담당]** 수용. Human 결정(2026-12-11 「예약 산식에 포함」)에 따라 용량 증가까지 예약에 넣었다. 한 구독의 송신이 한때 쥐는 것 = 인코딩 중인 frame(≤ M) + 인코딩 버퍼(≤ 2(M + 5), `bytes`의 공유 버퍼 재할당 두 배) + HTTP/2가 쥔 앞 조각(그 할당 전체, ≤ 2(M + 5)) → `send_share(M) = 5M + 20`. `RemoteLimits::reservation()`의 구독당 몫을 `2M`에서 이 값으로 바꿨다. 시험용 할당기에 스레드별 살아 있는 바이트·최고점(`test_alloc::peak_bytes`)을 더하고, 시험 `the_encoder_path_stays_within_each_subscriptions_send_share`가 M 7가지(2,048·2,991·4,096 B, 32·64 KiB, 257 KiB, 1 MiB)에서 frame을 폴링 때 만들고 앞 조각만 쥔 채 표시·chunk 최악 frame을 번갈아 인코딩해 최고 바이트 ≤ 몫, > 2M(최악 경우임)을 단정한다. 실측 3.0~4.99 M(2,991 B는 11,174 B, 리뷰 재현의 4,096 B 재할당 포함). 몫을 4M + 20으로 줄이는 돌연변이에서 실패. 골든 `l1_remote`는 external +393,296 B(구독 4 × 3 × 32 KiB + 20 × 4)와 preset 10 %로 1회 갱신했고 Apple 줄은 같은 산식으로 계산했다(CI 확인 대기). API §25.4 S3 행에 HTTP/2 문구를 「앞 조각 하나는 몫 안, 그 밖에 h2가 창을 넘어 쌓는 양은 §5.10 예약 밖 행」으로 고쳤다.

### RV-382 신규 (P2) — 초기 표시 없이 Gap이 첫 구독 이벤트가 된다

**[리뷰어]** 승인된 가입 계약은 초기 표시를 핸드셰이크 직후 첫 이벤트로 둔다. REV-093 후속 시험은 초기 표시를 보내기 전에 MarkerOverflow로 끝나면 End가 첫 이벤트인 경우를 따로 확인한다. 이번 조치는 초기 표시 이전에도 `s.gap`을 반환한다. 별도 소스 복제본의 hub 시험에서 창 1에 기록 1을 쌓고 기록 2로 Gap을 만든 뒤 첫 이벤트 전에 종결했다. **MarkerOverflow·Limit·Lease 세 경우 모두 `Gap{2,2} → End{cut=1, unacked=0}`**이고 초기 표시는 생략됐다. 기존 초기 표시 전 시험은 대기 Gap을 만들지 않는다. [승인 설계](../../04_implementation/milestones/MS-013.md#L359) · [API 가입](../../03_design_artifacts/interface_contract.md#L1803) · [강제 종결](../../../crates/dot-logger/src/adapters/remote/hub.rs#L443) · [기존 시험](../../../crates/dot-logger/src/adapters/remote/ledger_tests.rs#L1230)

가입 계약에 맞춰 첫 표시가 아직 나가지 않은 경우의 순서를 정하고, 대기 Gap이 있는 세 강제 종결의 첫 이벤트와 End를 시험한다. 예를 들어 Gap을 전송하는 경우에는 초기 표시를 앞에 내보낼 수 있다. Gap을 첫 이벤트로 채택하려면 승인된 가입 계약과 S4 클라이언트의 첫 이벤트 처리를 함께 갱신한다.

**[처리담당]** 수용. 정상·강제를 나누지 않고 End 앞 순서를 하나로 했다: 종결 때 기다리던 표시와 Gap을 원래 순서(표시의 Gap → 표시 → 표시 뒤 Gap)대로 보낸 뒤 End. 그래서 아직 나가지 않은 초기 표시는 어느 종료에서도 첫 이벤트로 남는다(가입 계약 그대로, S4 client 계약 변경 없음). 넘쳐서 종결을 일으킨 표시는 보내지 않는다. 표시는 payload가 아니므로 「강제: 새 payload 즉시 중지」와 충돌하지 않는다. 시험 `an_end_before_the_initial_marker_keeps_the_initial_marker_first`(MarkerOverflow·Limit·Lease 각각 초기 표시 → Gap 2 → End{cut 1})를 더했고, 기존 강제 종결 시험 4개는 대기 표시가 End 앞에 오도록 기대값을 고쳤다. 「강제 종결은 대기 표시를 건너뜀」 돌연변이에서 새 시험이 실패한다. API §25.4 S3 「End 앞 순서」 행·CHANGELOG 반영.

**독립 실행:** Linux Rust 1.96.0·1.85.0에서 각각 원격 어댑터 61개와 facade 지정 시험 2개 통과. fmt, diff 공백 검사, 프로토콜 검사와 자가 시험 7개 통과. 위 두 경계를 저장소와 분리해 재현했다. **미확인** Windows·macOS 브랜치 CI, 실제 HTTP/2 송신 창 포화 시 전체 heap, 조치 돌연변이 4종 전체 재실행.

## 6. 2차 재확인 (2026-12-11)

대상 `263b39d..d6a58b5`(제품 조치 `39b7006`). **Conditional — P1 0건, P2 1건(잔여), P3 1건(신규).**

| 항목 | 독립 확인 |
|---|---|
| RV-378 · Open | 새 예약은 실제 `RemoteLimits::reservation()`에 구독당 한 번 반영된다. Linux 골든의 external 증가 393,296 B와 preset의 10% 증가를 확인했다. 기존 시험의 일곱 메시지 한도는 통과했으나 다른 프레임 배열에서 새 예약을 초과했다. |
| RV-382 · Resolved | MarkerOverflow·Limit·Lease 모두 초기 표시 → Gap → End 순서이며 이후 `Gone`이다. 이미 초기 표시를 보낸 강제 종료도 대기 Gap → 표시 → 표시 뒤 Gap → End로 진행한다. 종결된 기록은 보내지 않고, MarkerOverflow를 일으킨 다음 표시는 큐에 들어가지 않는다. |
| RV-383 · Open | API의 종료 예시와 S5 결정 표기에 아래 두 가지 문서 불일치가 남았다. |

### RV-378 잔여 (P2) — 새 송신 몫이 재할당 중 최고점을 덮지 못한다

**[리뷰어]** 조치 커밋의 소스 복제본에서 실제 `SubscribeCodec` encoder, Tonic 서버 `EncodeBody`, 저장소의 `test_alloc::peak_bytes`를 사용했다. 초기화부터 폴링 때마다 직전 DATA 한 조각만 보유했다. `message_bytes=2,115`, 구독 ID 1, 생산자 172명(`marker_frames_fit` 통과)에서 아래 순서로 송신하면 최고점은 **12,344 B**였다. 구독당 예약 **10,595 B**보다 **1,749 B** 크다. 조각은 각각 메시지 한도를 지켰고, 같은 실행에서 2,048 B 블록이 4,096 B 블록으로 이동 재할당된 것도 확인했다. 조치의 할당기와 같은 방식으로, 이동 재할당 동안 원본과 새 블록을 함께 센 값이다. [송신 몫](../../../crates/dot-logger/src/adapters/remote/types.rs#L95) · [기존 최고점 시험](../../../crates/dot-logger/src/adapters/remote/marker_wire_tests.rs#L218) · [이동 재할당 측정](../../../crates/dot-logger/src/test_alloc.rs#L42)

재현 순서는 핸드셰이크(`markers=true`) → 초기 표시 → chunk 1,091 B → 표시 → 표시 → heartbeat → chunk 293 B → heartbeat → chunk 377 B → chunk 1,091 B → 표시다. chunk 수치는 데이터 길이다. 표시의 epoch·활성·시각(ns)은 각각 `(0, true, 0)`, `(3, false, 4e9)`, `(4, true, 5e9)`, `(10, true, 11e9)`이며 각 생산자 경계는 1이다. chunk transfer 번호는 2·7·9·10, generation은 1, checksum은 `u32::MAX`로 둘 수 있다. 시험에서는 기존 최고점 시험과 같이 session·schema 각 16 B를 넣었다.

현재 산식은 같은 순간에 현재 프레임, 인코딩 버퍼, 앞 조각의 세 항목을 센다. 위 경계에서는 기존 인코딩 할당과 새 인코딩 할당의 동시 보유도 발생한다. 이 경우를 포함한 상한을 산출하거나 codec에서 이동 재할당을 없애고, 표시·chunk뿐 아니라 작은 heartbeat와 가변 길이 chunk를 섞은 배열을 회귀 시험에 추가한다.

**[처리담당]** 수용 — 이동 재할당을 codec에서 없앴다. Subscribe 전용 encoder(`SubscribeEncoder`)가 prost로 쓰기 전에 `EncodeBuf::reserve(frame.encoded_len())`로 그 frame 길이를 정확히 확보한다(넘김 문턱 0·시작 크기 `message_bytes`는 그대로). 그래서 쓰는 도중 두 배 증가·이동이 없고, 새 블록은 `bytes` 1.12의 두 경로에서만 생긴다: ① 앞 조각을 HTTP/2가 쥔 동안(공유) — 새 블록 = max(이 frame + 5, 첫 블록 크기 하한) ≤ 2(M + 5), 옛 블록은 그 조각이 쥔다 → frame M + 2(M + 5) + 2(M + 5) = 5M + 20 ② 혼자 쥔 블록이 모자랄 때 — 두 배 제자리 확장(옛 < M + 5, 새 < 2(M + 5)), 이때 앞 조각은 없다 → 4M + 15 미만. 몫 `5M + 20`은 그대로다. 시험 `the_encoder_path_stays_within_each_subscriptions_send_share`를 넓혔다: M 8가지(2,048·2,115·2,991·4,096 B, 32·64 KiB, 257 KiB, 1 MiB)에서 최악 표시·chunk 교대, 핸드셰이크 뒤 표시·heartbeat·길이 0~최대 chunk의 의사난수 배열 4종(300개씩, 고정 seed), 리뷰 재현 배열(2,115 B·생산자 172, 위 순서 그대로) — 모두 몫 이하. 실측 최대 10,342 B / 10,595 B(2,115 B, 4.89 M). 정확 확보를 빼는 돌연변이는 257 KiB에서 1,496,125 B > 1,315,860 B로 실패한다. 시험의 표시 경계는 hub `packed`처럼 정확한 크기로 만든다(처음 `collect`로 만든 시험 쪽 두 배 증가가 잡음이었다).

### RV-383 신규 (P3) — API의 종료 예시와 S5 결정 표기를 맞춰야 한다

**[리뷰어]** End 순서 표 마지막 문장은 초기 표시 전 MarkerOverflow를 `초기 표시 → End`로 적었다. 대기 Gap이 있으면 코드와 새 시험은 `초기 표시 → Gap → End`다. Gap 없는 예시임을 명시한다. 같은 절의 S3 결정 요약은 다섯 번째 제어 자리를 「정리 여부는 미결」로 둔다. TASK-052에 기록된 Human 결정대로 S3에는 예약을 유지하고 S5에서 제거하는 것으로 맞춘다.

**[처리담당]** 수용. API 「End 앞 순서」 행 끝을 「초기 표시 전 `MarkerOverflow`는 대기 Gap이 없으면 초기 표시 → End, 있으면 초기 표시 → Gap → End」로, S3 결정 요약을 「S3에서는 예약 유지, S5 마감 때 지움(2026-12-11 Human); 표시 요청 구독 수는 공개하지 않음」으로 고쳤다. [API 순서와 요약](../../03_design_artifacts/interface_contract.md#L1821) · [S5 결정](../../04_implementation/tasks/TASK-052.md#L87)

**독립 실행:** Linux Rust 1.96.0·1.85.0에서 각각 원격 어댑터 63개와 골든 4개, 1.96.0에서 facade 지정 시험 2개 통과. fmt, diff 공백 검사, 프로토콜 검사와 자가 시험 7개 통과. **미확인** Windows·macOS 브랜치 CI(Apple 골든은 계산값), 소켓 포화 시 전체 heap, 개발 측 돌연변이 2종 개별 재실행.

## 7. 3차 재확인 (2026-12-11)

대상 `825c509..2b5c338`(제품 조치 `773e2b6`). **Conditional — P1 0건, P2 1건(잔여), P3 0건.**

| 항목 | 독립 확인 |
|---|---|
| RV-378 · Open | 이전 2,115 B 사례는 실제 서버 encoder에서 10,338 B로 예약 10,595 B 이내였다. 새 사례에서는 Tonic 헤더 확보 뒤 본문 사전 확보가 재할당을 일으켜 최고점이 예약을 넘는다. |
| RV-383 · Resolved | API는 초기 MarkerOverflow에서 대기 Gap이 있을 때와 없을 때의 순서를 모두 명시한다. S3에서 다섯 번째 제어 자리의 예약을 유지하고 S5에서 제거한다는 결정과 표시 요청 구독 수 비공개 결정도 TASK-052와 일치한다. |

### RV-378 잔여 (P2) — gRPC 헤더와 본문을 따로 확보하면 재할당이 남는다

**[리뷰어]** 새 encoder는 prost가 본문을 쓰는 도중의 증가를 막는다. 그 앞의 `EncodeBuf::reserve` 자체는 재할당할 수 있다. Tonic 0.13.1이 encoder를 부르기 전에 gRPC 헤더 5 B를 확보한다. 직전 DATA가 버퍼 꼬리까지 차지하고 아직 살아 있으면 이때 별도 블록을 할당한다. 현재 본문이 그 블록보다 큰 경우, encoder의 사전 확보가 다시 버퍼를 키운다. 이 순서에서는 인코딩 중의 프레임과 앞 DATA 외에, 작은 블록과 확장할 블록을 함께 셈해야 한다. [SubscribeEncoder](../../../crates/dot-logger/src/adapters/remote/server.rs#L379) · [송신 몫](../../../crates/dot-logger/src/adapters/remote/types.rs#L95) · [이동 재할당 계측](../../../crates/dot-logger/src/test_alloc.rs#L40)

조치 커밋을 별도 복제해 실제 `SubscribeEncoder`와 Tonic 서버 `EncodeBody`를 사용했다. 한 번에 직전 DATA 한 조각만 보유하고 저장소의 `peak_bytes`로 측정했다. **M=4,806 B, 구독 ID 1, 생산자 396명에서 최고점 25,272 B > 예약 24,050 B**였다. 할당 위치를 계측하자 헤더 단계에서 4,096 B 블록이 생기고 본문 사전 확보에서 8,192 B로 증가했다. 같은 배열에서 해당 크기의 이동 재할당도 관측됐다. 최고점은 프로젝트 시험과 같이 이동을 허용하는 경우의 옛 블록과 새 블록을 모두 센 보수적 값이다.

재현 배열은 표시 협상 핸드셰이크 → 초기 표시 → 2,909 B chunk → 표시 → 표시 → 3,345 B chunk → 표시다. 표시의 epoch·활성·시각(ns)은 각각 `(0, true, 0)`, `(1, true, 21e9)`, `(2, false, 22e9)`, `(3, true, 24e9)`이며 생산자 경계는 초기 표시에서 0, 이후 1이다. chunk는 transfer 1·2, generation 1, checksum `u32::MAX`, total은 각각 데이터 길이, session·schema 각 16 B다. 두 할당이 겹치는 경로까지 상한을 증명하거나 헤더와 본문을 한 번에 제한된 공간에 확보하고, 이 배열을 회귀 시험에 포함한다.

**[처리담당]** 수용 — `bytes`의 재할당 경로를 하나씩 막는 대신 원인인 블록 공유를 없앴다. Subscribe 응답 body를 `CopyData`로 감싸 DATA 조각마다 정확한 크기의 복사본(`Bytes::copy_from_slice`)을 넘기고 Tonic이 잘라 낸 조각은 바로 놓는다. 그래서 다음 frame의 헤더 확보 때 encoder 버퍼는 혼자 쥔 블록이라 제자리로 돌아가고(새 블록 없음), 처음 크기를 `M + 5`로 두어 정확 확보한 어떤 frame도 그 안에 들어가므로 커지지 않는다. 한 스트림이 한때 쥐는 것 = 인코딩 중 frame 또는 새 복사본 + encoder 블록 + HTTP/2가 쥔 앞 복사본(각 ≤ M + 5) + 고정 스트림 상태 → 3(M + 5) + 1 KiB. 실측: 모든 크기에서 3(M + 5)보다 최대 490 B 많음(상자에 든 body·`Bytes` 머리 — 크기와 무관). 시험은 리뷰 재현 배열(4,806 B·생산자 396, 위 순서·값 그대로)과 정확히 M B인 frame을 더해, 몫 `5M + 20`과 설계 상한 3(M + 5) + 1 KiB 중 작은 쪽 이하를 단정한다. 돌연변이 3종(복사 제거, 정확 확보 제거, 시작 크기 M)이 각각 실패한다 — 시작 크기 M은 정확히 M B인 frame을 넣은 뒤에야 잡혔다. 비용은 frame마다 메시지 하나 이하의 복사이고 처리량 영향은 TASK-053 측정 항목이다. `http_body::Frame`을 이름으로 쓰려고 tonic이 이미 쓰는 `http-body` 1.1.0을 직접 의존성으로 연결했다(새 package 없음, tech_stack 기록). 예약 몫은 Human 결정값 `5M + 20` 그대로다(상한보다 넉넉).

**독립 실행:** Linux Rust 1.96.0·1.85.0에서 각각 원격 어댑터 63개와 골든 4개 통과. fmt, diff 공백 검사, 프로토콜 검사·자가 시험 7개 통과. **미확인** Windows·macOS 브랜치 CI, 실제 소켓 송신 중 전체 heap, 개발 측 사전 확보 제거 돌연변이의 개별 재실행.

## 8. 4차 재확인 (2026-12-11)

대상 `6857838..fa2f3db`(제품 조치 `6d4ca37`). **Pass — 신규·잔여 P1 0건, P2 0건, P3 0건. RV-378 Resolved.**

| 확인 | 독립 결과 |
|---|---|
| 소유권과 상한 | 실제 Subscribe 경로는 새 body로 감싼다. `CopyData`가 Tonic DATA 조각을 독립 `Bytes`로 복사하고 원래 조각을 반환 전에 해제한다. 이전 조각 길이가 gRPC 헤더 5 B 이상이므로, 다음 헤더 또는 본문 공간을 확보할 때 Tonic 버퍼는 단독 소유 블록의 앞 공간을 회수할 수 있다. 초기 용량 `M + 5`에 헤더와 본문이 들어가며 사전 확보 뒤 prost 쓰기 중 증가도 없다. 앞 복사본을 보유한 경우에도 해당 경로의 크기 의존 할당은 세 메시지분 이하다. h2 내부 송신 대기열은 기존과 같이 별도 측정 범위다. [실제 Subscribe 연결](../../../crates/dot-logger/src/adapters/remote/server.rs#L323) · [인코더와 body](../../../crates/dot-logger/src/adapters/remote/server.rs#L376) · [API 예약](../../03_design_artifacts/interface_contract.md#L1825) |
| 경계 재현 | 브랜치 시험에서 기존 2,115 B 및 4,806 B 배열과 본문 길이가 정확히 M인 합성 프레임이 예약과 설계 상한을 통과했다. 별도 복제본에서 서버 `EncodeBody`를 실제 응답 body와 같은 방식으로 감싸 M=2,048 / 4,806 / 32,768 / 16,777,216 B에서 비교했다. 직전 DATA 한 조각을 보유한 채 최대 길이 프레임을 보냈을 때 가장 긴 DATA는 각각 M + 5였고 인코딩 블록은 재할당되지 않았다. 4,806 B의 최고점은 14,977 B, 16 MiB는 50,332,207 B로 각각 `3(M + 5) + 1 KiB` 이내였다. [할당 검증](../../../crates/dot-logger/src/adapters/remote/marker_wire_tests.rs#L305) |
| 전송 의미와 검출력 | 저장소의 실제 소켓 시험에서 협상·End 뒤 EOF·평문 구독 오류를 재확인했다. 별도 서버 body 시험에서는 오류 트레일러의 gRPC 상태와 메시지도 전달됐다. 같은 복제본에서 DATA 복사만 빼자 브랜치의 최고점 시험이 2,115 B 설정에서 10,864 B > 설계 한도 7,384 B로 실패했다. |
| 의존성 | `http-body`는 `remote` feature로만 연결된다. 잠금 파일에는 기존 1.1.0 패키지로 향하는 의존 연결 한 줄이 추가됐고 Rust 1.85.0에서 기본 feature 없이 빌드 검사가 통과했다. [feature 연결](../../../crates/dot-logger/Cargo.toml#L11) · [기술 스택](../../03_design_artifacts/tech_stack.md#L76) |

**독립 실행:** Linux Rust 1.96.0·1.85.0에서 각각 원격 어댑터 63개와 골든 4개 통과. fmt, diff 공백, 프로토콜 검사·자가 시험 7개 통과. **미확인** Windows·macOS 브랜치 CI, HTTP/2 실제 포화 시 전체 heap과 복사 처리량(TASK-053), 나머지 돌연변이 2종의 개별 재실행.

## 9. 처리담당 (개발 세션) — 브랜치 CI 실패 조치 (2026-12-11)

4차 Pass 뒤 `169c433`을 push하고 수동 브랜치 CI run `48791600725`를 돌렸다. **실패, 16/19:** Windows contracts 0번 조각 2개(1.96.0·1.85.0) 실패, macOS 1.85.0 0번 조각 취소(「not acquired by Runner」 — 러너 부족, 코드와 무관). 나머지 16개 Pass(macOS 1.96.0 0번 조각 포함 — Apple 골든 계산값 확인).

**원인:** `check-feature-matrix.py`가 0번 조각에서 부르는 `check-remote-protocol.py`가 `read_text()`를 인코딩 없이 썼다. Windows 기본 인코딩은 cp1252라 S3에서 처음 들어간 비ASCII 문자(`wire.rs` 두 사본 `f10c147`, `logger.proto` `d7510b5`)에서 `UnicodeDecodeError`로 멈췄다. 로컬은 Linux(UTF-8 기본)라 드러나지 않았다.

**조치(`cf12577`) — 한 곳이 아니라 공통 정책:** CI가 실행하는 스크립트 7개(`check-remote-protocol`·`test_check_remote_protocol`·`check-feature-matrix`·`check-external-consumer`·`check-integration-surface`·`test_check_integration_surface`·`test_soak_harness`)의 `read_text`·`write_text`와 텍스트 모드 `subprocess` 출력에 `encoding="utf-8"`을 명시했다(28줄, 동작 변화 없음). Linux 전용 측정 도구(`soak-*`·`check-influxdb`·`summarize-perf-s3`·`check-test-profile`)는 범위 밖이다 — `test_soak_harness`가 부르는 `soak-mixed.py`의 파일 열기도 그대로다.

**검증:** `python3 -X warn_default_encoding -W error::EncodingWarning`(기본 인코딩 사용을 오류로 만듦)로 `check-remote-protocol`(Pass)·자가 시험 2종(7개·통합 가드 OK)·`check-integration-surface`(NFR-008 Pass)·`check-external-consumer`(TC-001 Pass) 실행. 고치기 전에는 같은 옵션에서 자가 시험이 7/7 오류였다. `check-feature-matrix`는 문법 검사와 바뀐 `cargo tree` 호출만 따로 실행했다(64줄). `test_soak_harness` 평소 실행 33개 OK. **미확인:** 실제 Windows에서의 재실행 — 리뷰 뒤 브랜치 CI.

## 10. 5차 재확인 (2026-12-11)

대상 `169c433..0447015`(코드 조치 `cf12577`). **Pass — 신규·잔여 P1 0건, P2 0건, P3 0건.** Windows CI 실패를 일으킨 기본 인코딩 의존을 제거했다. 브랜치 CI 재실행 결과가 필요하다.

- Linux에 CP1252 로캘을 만들어 Python의 기본 인코딩이 `CP1252`임을 확인했다. `169c433`의 스크립트와 입력 파일 복제본은 두 Rust 사본을 읽는 코드에서 `UnicodeDecodeError`(`0x9d`)로 실패했다. 수정본은 같은 환경에서 명시적 인코딩 누락을 오류로 처리하도록 설정한 상태에서도 프로토콜 검사(12 메시지·100 필드·13 코드), 프로토콜 자가 시험 7개, 통합 가드 자가 시험 18개를 통과했다. [프로토콜 파일 읽기](../../../scripts/check-remote-protocol.py#L20) · [자가 시험](../../../scripts/test_check_remote_protocol.py#L27)
- CI 호출과 변경된 7개 파일을 대조했다. 바뀐 `cargo tree` UTF-8 디코딩 경로는 같은 로캘에서 64줄을 읽었다. Ubuntu 전용 soak 자가 시험은 기존 실행 조건에서 33개를 통과했다. 이 자가 시험이 호출하는 Linux 측정 스크립트의 기본 인코딩 사용은 §9에 적은 범위대로 유지된다. [CI 호출](../../../.github/workflows/ci.yml#L62) · [통합 가드 작업](../../../.github/workflows/ci.yml#L93)
- diff 공백 검사 통과. **미확인:** 실제 Windows와 macOS 러너의 재실행, 전체 feature 행렬과 외부 소비자 검사의 독립 재실행.
