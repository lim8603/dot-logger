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
| 마지막 갱신일 | 2026-12-18 |
| 다음 액션 | S1 |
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
| S1 | (가)·(다) | 위 표의 (가)·(다) 시험 수정, CI 이력 시험 대조. 확인: 두 Rust 전체 시험 + **느린 러너 흉내**(시험을 CPU 1~2개에 묶고 같은 코어에 부하를 걸어 반복) — 수정 전 실패 재현이 되는 것은 재현 → 수정 뒤 통과 | Planned |
| S2 | (나) | 크레이트 안 훅·정지 시계 시험. 돌연변이로 판정 경로 검출력 유지 확인 | Planned |
| S3 | REV-097 후속 | Gap·`Disconnect` wire 호환 행(구독 큐를 결정적으로 넘침) | Planned |

단계마다 독립 리뷰 → 지적 처리·재확인 → 브랜치 CI(Windows 포함) 초록 → push(2026-12-03 Human push 규칙).

## Human 확인 필요 사항

- (다)를 ①·②로 풀 수 없는 시험이 나오면 시험용 feature 여부를 묻는다(공개 표면).

## 완료 기준

- [ ] 분류표의 A·빡빡한 B에 실제 시간 하한 가정이 남지 않음(시간 계약 시험의 하한·넉넉한 상한 제외).
- [ ] 느린 러너 흉내에서 반복 통과, 두 Rust 전체 시험·Clippy, 독립 리뷰, 브랜치 CI 초록.
