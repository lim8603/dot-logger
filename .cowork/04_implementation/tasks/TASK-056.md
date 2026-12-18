# TASK-056 — 시험의 실제 시간 가정 정리

| 항목 | 값 |
|---|---|
| Intent / Milestone | INT-001 / MS-013(정리, 「TASK-052 뒤 정리 후보」 ①) |
| Story | — (시험 품질) |
| 요구사항 | NFR-007(검증 재현성) · CI 판정 규칙(「초록이 아니면 실패」, 2026-12-03 Human) |
| 설계 | [TASK-052 S2-T](TASK-052.md#s2-t-종료-기한-시험-결정화-계획-2026-12-09-human-결정-기한-시점을-직접-정하게리뷰-후-별도-단계) 훅 방식, 2026-12-09 Human 「기한 시점을 직접 정하게」 |
| ADR | 없음(시험 코드만, 제품 경로 변화 0 — 바뀌면 멈추고 묻는다) |
| 담당 | AI |
| 상태 | In Progress(2026-12-18 착수) |
| 마지막 갱신일 | 2026-12-19 |
| 다음 액션 | S2(크레이트 안 훅·정지 시계 + `network_wakes` 시험·`f15`·`f32` 경합 지연) |
| 의존 | TASK-052 |
| 예상 소요 | 2~3 인일 |

## 배경

2026-12-18 Human 「권고대로 TASK-056 등록하고 진행해」. 근거는 같은 날 판단 보고:

- CI가 시험의 실제 시간 가정으로 깨진 날: 2026-11-30(종료 기한 시험 6·ledger 1), 12-03(`f9_health_is_running…`), 12-08(`late_wakeups…`), 12-09(`a_consistent_read…`·`HELD_DEADLINE`), 12-18(`f40_an_idle_taken_writer…`). 11-23~29 실패 대부분은 macOS·Windows 첫 도입(플랫폼)이라 별개.
- 정적 전수 조사(서브 에이전트 Sonnet, 읽기 전용, 2026-12-18): A(「X 안에 끝난다」를 성공 조건으로 단정) 45(확정 약 20·의심 약 25), 1 s 미만 상한 대기 6, 시간 계약 약 24(대부분 하한이라 안전), 결정화됨 38.

**원칙:** 시험은 「무엇이 일어났는가」를 단정하고 「얼마나 빨리」는 단정하지 않는다. 시간이 계약인 시험만 실제 시간을 쓰되 하한(다 기다렸는가)을 단정하고, 상한은 기한보다 훨씬 작지만 러너 지연을 견딜 만큼 넉넉하게 둔다. 기한만 늘려 덮지 않는다 — 늘리는 것은 정상 경로에서 바로 끝나는 상한 대기뿐이다.

## S0 분류 (2026-12-18)

처리 방식 세 가지:

- **(가) 상한을 넉넉하게:** 정상 경로가 바로 끝나는 대기·연결 RPC 기한·명령 기한을 넓힌다(시험 시간 증가 거의 0). 「기다리지 않고 바로 돌아온다」 단정은 기한을 크게(예: 30 s) 잡고 「기한보다 훨씬 전(예: 10 s 안)」으로 바꾼다 — 기다리지 않음이 그대로 드러난다.
- **(나) 시험이 시점을 정한다:** 크레이트 안 시험은 S2-T와 같은 `cfg(test)` 훅·정지 신호, tokio 시험은 `start_paused` 정지 시계(`transport_marker_tests.rs` 방식).
- **(다) 크레이트 밖 통합 시험:** `cfg(test)` 훅을 쓸 수 없다. 시험용 공개 feature는 만들지 않는다(공개 표면 증가). 대신 ① 관찰할 수 있는 상태(계수·`health()`)가 될 때까지 상한 대기로 바꾸거나 ② 기한을 늘리고 그만큼 시험 시간을 받아들인다(수 초 이내). 둘 다 안 되는 시험이 나오면 멈추고 묻는다.

| 묶음 | 시험(파일) | 처리 |
|---|---|---|
| 연결 RPC 기한 200~500 ms | `tc_015_network.rs` `Subscriber::connect_with`, `tc_015_golden_tap.rs` `connect`, `facade_remote.rs` f13, `tests/network-heap`, `tail_screen.rs` | (가) 연결·구독은 넉넉한 기한. 「아무것도 안 옴」을 보는 짧은 `next()` 대기가 같은 값을 쓰는 곳은 그 의미를 유지 |
| 명령·shutdown 기한 1 s 이하(soft) | `logger/tests.rs` 1652·1875·346·410(`overdue` 200 ms), `tc_015_network.rs` 스위치 시험 기한 1 s | (가) |
| 「죽은 host를 기다리지 않음」 `elapsed < x` | `logger/tests.rs` 103·447·1831, `switch_tests.rs` 411-430 | (가) 기한 크게 + 「기한보다 훨씬 전」 |
| host가 짧은 기한 안에 commit에 닿아야 함 | `logger/tests.rs` 1782, `switch_tests.rs` 233·~455·~484·~898·1195 | (나) 일시정지 훅 도달 신호 뒤 진행, 또는 (가) 기한 크게 |
| `World::set` 반환 상한(기한 + 100 + 60 ms) | `switch_tests.rs` 도우미 | (나)/(가) 반환 상한은 넉넉히, 늦은 반환은 `late_returns` 계수로 본다 |
| 1 s 미만 상한 대기(B) 6 | `logger/tests.rs` 482, `switch_tests.rs` 4곳, `remote/tests.rs` ~612 | (가) |
| 분포·성능 단정 | `switch_tests.rs` 920(p50 비교)·1055(late wakeup MARGIN), `tc_012_performance.rs` 612·642 | 단정 완화 또는 하한만. 성능 판정은 TASK-053 측정으로 |
| 서버 임대·heartbeat 타이머 | `ledger_tests.rs` 429(20 ms), `marker_wire_tests.rs` 707(age 200 ms) | (나) 주입 시각/정지 시계, 안 되면 (가) |
| client 상대 순서 경합 | `transport.rs` 211·284·426·1065 | (나) `start_paused` 또는 (가) 간격을 넓힘(예: 150 ms vs 250 ms → 1 s vs 5 s) |
| InfluxDB 시험 기한 경합 | `tc_008_influxdb.rs` 316·367, `tc_008_influx_query.rs` 320 | (가) 상대 서버 지연을 기한보다 충분히 길게 |
| CLI `--timeout-ms` 500~3000 | `cli.rs` 2223·2142·1033, `check_host.rs` 291 | (가) 프로세스 기동을 포함하므로 넉넉히, 「일부만 씀」 단정은 상한 쪽만 유지 |
| sync 나이 단정 | `tc_013_facade.rs` f9(369)·f17(618) | (다)① sync 완료 계수 증가를 보고 나이 상한을 뺀다 |
| drop한 writer 인정 | `tc_013_facade.rs` f40·f41 | (다)② `drop_deadline` 300 ms → 수 초(Busy 단정 한 번이 그만큼 걸림) |
| 파일 게시 300 ms | `tc_015_network.rs` 729 lingering tap | (다)② shutdown 기한을 수 초로 |
| 네트워크 스레드 깨우기 500 ms | `tc_015_network.rs` 448 | (다)① 깨우기 계수(`profiling` 계수 또는 `Health::network`)로, 없으면 대체 대기(1 s)보다 확실히 짧은 넉넉한 상한 |

**CI 이력에 있으나 정적 목록에 없는 시험**(2026-11-23 이후 실패): `f15_batch_is_capped…`·`f9_health_reports_a_poisoned…`·`f32_a_marked_event_window…`(tc_013), `readers_get_fresh_snapshots…`·`a_consistent_read…`(ledger), `last_lease_can_be_replaced…`, `stream_end_with_unsettled_acks…`·`a_closed_connection_with_queued_acks…`(client), `a_concurrent_reader_sees…`, `the_host_side_settles_a_change_without_allocating`. 그 뒤 고쳐졌는지(커밋)·지금도 시간 가정이 있는지 S1에서 대조한다.

## 작업 단계

| 단계 | 목표 | 종료 상태 | 상태 |
|---|---|---|---|
| S0 | 분류 | 위 표, 처리 원칙 | Done(2026-12-18) |
| S1 | (가)·(다) | 위 표의 (가)·(다) 시험 수정, CI 이력 시험 대조. 확인: 두 Rust 전체 시험 + 느린 러너 흉내(CPU 1개 + 부하, 참고용) | **Done**(2026-12-19 — REV-099 Closed, 브랜치 CI `50312724736`(`c9129be`) 19/19, [EV-167](../../05_verification/verification_evidence.md#ev-167), main 반영) |
| S2 | (나) | 크레이트 안 훅·정지 시계 시험. 돌연변이로 판정 경로 검출력 유지 확인 | Planned |
| S3 | REV-097 후속 | Gap·`Disconnect` wire 호환 행(구독 큐를 결정적으로 넘침) | Planned |

단계마다 독립 리뷰 → 지적 처리·재확인 → 브랜치 CI(Windows 포함) 초록 → push(2026-12-03 Human push 규칙).

## S1 결과 (2026-12-18, 구현 서브 에이전트 Sonnet → 팀장 검수)

- **고친 시험(9개 파일, 시험 코드만):** `logger/tests.rs`(죽은 host 「기다리지 않음」 = 기한 30 s·10 s 안 반환, `overdue` 200 ms → 5 s, 스위치·명령 기한 1 s → 5 s, 500 ms 상한 대기 → 10 s), `remote/tests.rs`(요청 기한 30 ms → 1 s — 표 밖 발견: 1 CPU 부하에서 6/6 실패 → 수정 뒤 6/6 통과, 연결 닫힘 감지 대기 0.5 s → 10 s), `tc_013_facade.rs`(f9: 「휴지 0.5 s 뒤 완료된 sync」로 진행만 판정·대기 20 s, f17: 진행 판정만 남기고 부하 중 sync 나이 1.2 s 상한 삭제, f40·f41: `drop_deadline` 3 s), `tc_015_network.rs`(스위치 기한 5 s, lingering shutdown 1 s — 리스너 정지 유예가 2 s 고정이라 그 이상 못 올림, 깨우기 시험 150 ms 휴지·700 ms 상한), `tc_012_performance.rs`(2 s·1.9 s 상한 → 정상성 상한 10 s, 통제 창 6 s), `tc_008_influxdb.rs`·`tc_008_influx_query.rs`(상대 서버 지연을 기한보다 충분히 길게), `cli.rs`·`check_host.rs`(`--timeout-ms`·폴링 상한 넓힘). 시험 수 불변, 전체 시험 시간 약 +12 s(최대 tc_012 +4 s).
- **검수에서 되돌린 것:** 연결 RPC 기한을 5 s로 올리고 `next()`를 `tokio::time::timeout`으로 감싸 future를 drop하는 방식(4개 파일·예제 `scenario.rs`). `next()`는 자체 local timeout만 문서로 보장하고 바깥 drop의 안전성은 보장하지 않아, 시험이 제품 경로와 다른 경로를 보게 된다. 클라이언트는 연결·구독·`next()`가 timeout 하나를 쓰므로 시험에서 나눌 수 없다 → **남은 위험:** 연결 핸드셰이크 200~500 ms(CI 실패 이력 없음).
- **CI 이력 대조(10개):** 시간 가정이 남은 것은 `f15_batch_is_capped…`(`tc_013_preset.rs`, Linux 전용 20k 기록 `< 10 s` — 옛 버그가 약 14 s라 넓힐 여유 없음, 상한 규칙 자체는 `plan()`으로 결정적 단정)뿐. 나머지 9개는 이후 커밋으로 진행 가정이 빠졌거나 폴링 상한만 있음(1 CPU 부하 25/25).
- **REV-099 조치(2026-12-18):** RV-396~401 — f9 판정 시각, f17 두 번째 sync 전진, 깨우기 시험 priming·라운드 총 경과 `< 900 ms`(unpark 돌연변이 3/3 검출), 연결 timeout 5 s(`tc_015_network`·`network-heap` — 재시도 루프만 확인), `facade_remote` 30 s·10 s, InfluxDB 기한 400 ms·peer 2 s·`server_action` 10 s·5 s, CLI `request_timeout` 10 s.
- **남은 것(S2):** client `transport.rs` `a_closed_connection_with_queued_acks…`(1262줄 — 닫은 직후 서버 구독 수 단정, main CI `50324450697` Ubuntu 1.96 실패. S1 대조에서 「시간 가정 없음」으로 잘못 판정 — 같은 패턴 「닫은 직후 서버 계수 단정」을 전수로 센다), `network_wakes` 크레이트 안 시험, `f15` Linux `< 10 s` 대체, 경합에서 200 s 넘게 걸린 `f32` 원인.
- **이전에 적은 남은 것:** 깨우기 시험은 공개 깨우기 계수가 없어 시간 증거(대체 대기 쪽 여유 약 150 ms). f17의 sync 지연 보장은 주입 시계가 필요.
- **검증(팀장 직접, 22:48 KST):** fmt·Clippy(`--all-features -D warnings`) 0, 워크스페이스 `--all-features` 1.96.0·1.85.0 각 1029 Pass·0 실패·5 ignored.

## Human 확인 필요 사항

- (다)를 ①·②로 풀 수 없는 시험이 나오면 시험용 feature 여부를 묻는다(공개 표면).

## 완료 기준

- [ ] 분류표의 A·빡빡한 B에 실제 시간 하한 가정이 남지 않음(시간 계약 시험의 하한·넉넉한 상한 제외).
- [ ] 느린 러너 흉내에서 반복 통과, 두 Rust 전체 시험·Clippy, 독립 리뷰, 브랜치 CI 초록.
