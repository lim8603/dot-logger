# REV-097 — TASK-052 S5 호환·마감 독립 리뷰

| 항목 | 내용 |
|---|---|
| 일자 / 리뷰어 | 2026-12-14 / Antigravity (독립 리뷰 전용 세션) |
| 대상 | [요청서](REV-097_REQUEST.md), `task-052-s5`의 `fe1e5ce..66ed879`(문서·요청서 포함 HEAD `a252578`, 미push), [TASK-052](../../04_implementation/tasks/TASK-052.md#s5-호환마감-2026-12-14), [MS-013 §5.9·§5.10·§6](../../04_implementation/milestones/MS-013.md), [API §25.4](../../03_design_artifacts/interface_contract.md#254-전송-스위치-task-052-단계-4), [EV-165](../verification_evidence.md#ev-165) |
| 종합 판정 | 최초 **Conditional** (P1 0건, P2 0건, P3 2건). 1차 재확인 **Pass** — 신규·잔여 P1 0건, P2 0건, P3 0건 (§5) |
| 상태 | **Closed**(2026-12-18) — RV-388~389 조치 확인(1차 재확인 Pass), 브랜치 CI `49308313445`(`e9f7108`) 19/19(실패 작업 재실행 포함)로 위임 수락 |

## 1. 요약정리

제어 자리 5→4 축소의 원자성·예약 산식·Miri 안전성, v0.1.1 대비 wire 호환 행렬의 충실도, End 뒤 오류 상태의 `rpc_error` 분류 일관성은 모두 승인된 설계와 일치하며 P1·P2 결함은 없다. 다만 계약 문서 내 제어 자리 수치 불일치 1건(RV-388)과 legacy tap 호환 시험의 대기 루프 상한 누락 1건(RV-389)을 P3로 지적한다.

| 확인 | 독립 결과 |
|---|---|
| 제어 자리 K = 4 안전성 | `CONTROL_SLOTS = 5` 제거 및 `MARKER_SLOTS = 4` 단일화 확인. Consumer가 슬롯 값을 모두 읽고 `entries.pop()` 뒤 `markers_taken.fetch_add(1, Release)`를 수행하고, Producer가 `markers_taken.load(Acquire)`로 미소비 표시 3개 이하일 때만 `markers_pushed % 4`를 재사용하므로 슬롯 덮어쓰기 및 data race가 없다. 기록은 `records_in_ring() >= ring_records`로 제한되어 제어 entry 4개를 침범하지 않는다(RV-367 유지). Miri(`routing::observer` 8/8) 통과. |
| 예약 변화와 골든·heap | `reservation_bytes`와 `Observer::new` 할당이 `MARKER_SLOTS = 4`로 1:1 일치한다. 네트워크 출력이 없는 골든 6구성(`tc_015_golden` 4/4, `tc_015_golden_tap` 2/2) 불변 및 `tests/network-heap` 1/1 통과를 확인했다. 계약 문서의 잔여 `5` 표기는 RV-388 참조. |
| v0.1.1 wire 호환 행렬 | `tests/wire_v0_1_1/wire.rs`가 `v0.1.1` 태그 사본과 바이트 단위로 일치함을 확인했다(`cmp` 0). `OldClient::next`의 `decode → encode_to_vec() == bytes` 및 `kind <= 2` 단정은 prost 정규 인코딩과 미지 필드 폐기 특성상 새 필드(16~18) 누출을 정확히 검출한다. `OldServer` 대역은 `v0.1.1::SubscribeRequest`로 새 요청 필드 9를 무시하고 v0.1.1의 `NOT_FOUND`(`Gone`) 종료와 단일·묶음 ACK를 그대로 재현한다. |
| End 뒤 오류 분류 | `after_end()`가 `Ok(Err(status))`를 `rpc_error(status)`로 변환하고 `self.close()`로 스트림을 닫아, End 앞과 동일한 오류 분류를 유지하면서 한 번 보고 뒤 `Ok(None)`과 End 시점 계수(`acknowledged()`·`flush()`) 불변을 보장한다. 로컬 `TimedOut`만 스트림을 유지해 재시도할 수 있다. rustdoc·CHANGELOG·API §25.4 S4 동기화 확인. |
| 시험 결정성과 보고 원칙 | 실제 시간 여유 단정은 없고 상한 대기만 사용한다. 단, legacy tap 첫 기록 대기 루프에 전체 상한이 빠진 점은 RV-389에 기록했다. 호환 경로에서 확인/모름 오분류는 발견되지 않았다. |

## 2. 파일 변경표

| 구분 | 파일 | 내용 |
|---|---|---|
| 생성 | 이 리뷰 문서 | 독립 판정 및 검증 근거 |
| 수정 | [project_state.md](../../06_evolution/project_state.md) | REV-097 Open 등록 |
| 검토 | [observer.rs](../../../crates/dot-logger/src/routing/observer.rs) | `CONTROL_SLOTS` 제거, `MARKER_SLOTS = 4` 적용 및 단위 시험 추가 |
| 검토 | [transport.rs](../../../crates/dot-logger-client/src/transport.rs), [transport_marker_tests.rs](../../../crates/dot-logger-client/src/transport_marker_tests.rs) | `after_end()` 오류 상태 `rpc_error` 분류 및 rustdoc·단위 시험 갱신 |
| 검토 | [tc_015_wire_compat.rs](../../../crates/dot-logger-client/tests/tc_015_wire_compat.rs), [wire_v0_1_1/wire.rs](../../../crates/dot-logger-client/tests/wire_v0_1_1/wire.rs) | v0.1.1 태그 wire 사본 및 옛↔새 client·서버 호환 행렬 시험 3건 |
| 검토 | [CHANGELOG.md](../../../CHANGELOG.md), [interface_contract.md](../../03_design_artifacts/interface_contract.md), [MS-013.md](../../04_implementation/milestones/MS-013.md) | 제어 자리 4·End 뒤 오류 분류·예약 산식·시험 문구 반영 |

## 3. 클래스(타입) 변경표

| 구분 | 위치 | 타입 | 역할 |
|---|---|---|---|
| 수정 | core `routing::observer` | `Observer`, `ObserverReader` (상수 `MARKER_SLOTS`) | `CONTROL_SLOTS = 5` 제거, 제어 영역 및 entry 예약·순환 인덱스를 `MARKER_SLOTS = 4`로 통일 |
| 수정 | client `transport` | `RemoteSubscription` (`after_end`) | End 뒤 EOF 자리의 `Err(status)`를 `Corrupt` 대신 `rpc_error(status)`로 분류 |
| 추가 (시험) | client `tests/tc_015_wire_compat.rs` | `RawFrames`, `RawDecoder`, `OldClient`, `OldServer`, `OldSubscribe`, `OldAck` | v0.1.1 프로토콜 원시 바이트 검증 client 및 v0.1.1 서버 대역 |

## 4. 리뷰 포인트

| ID | 중요도 | 위치·계약 | 문제 | 처리 제안 | 처리담당 판정 | 상태 |
|---|---|---|---|---|---|---|
| RV-388 | P3 | [API §25.4 S2 예약 행](../../03_design_artifacts/interface_contract.md#L1807), [API §25.1 링 예약](../../03_design_artifacts/interface_contract.md#L1446) | S5에서 링 제어 자리를 5→4로 줄였으나 같은 §25.4 S2 표의 `예약(§5.10)` 행에 `제어 자리 5`가 남아 1798줄(`K = 4`)과 불일치한다 | §25.4 S2 `예약(§5.10)` 행을 `제어 자리 4`로 맞추고, §25.1 1446줄도 S5 변경(4개)을 반영하거나 주석을 단다 | 수용 — 조치 확인 (§5) | Resolved |
| RV-389 | P3 | [tc_015_wire_compat.rs](../../../crates/dot-logger-client/tests/tc_015_wire_compat.rs#L327-L334) | legacy tap 호환 시험의 첫 기록 대기 `loop`에 전체 시간·횟수 상한이 없어, 회귀 시 실패로 끝나지 않고 무한 반복한다 | `until`과 마찬가지로 전체 상한(예: `Instant::now()` 5 s)을 두고 초과 시 실패 단정을 추가한다 | 수용 — 조치 확인 (§5) | Resolved |

### RV-388 — 계약 문서(`interface_contract.md`)에 링 제어 자리 5 표기가 남아 있다

**[리뷰어]** S5에서 [observer.rs](../../../crates/dot-logger/src/routing/observer.rs#L23)의 제어 자리를 `K = 4`로 줄이고 [API §25.4 S2 링 제어 영역 행](../../03_design_artifacts/interface_contract.md#L1798)과 [MS-013 §5.10](../../04_implementation/milestones/MS-013.md#L494)을 갱신했으나, 바로 아래 [예약(§5.10) 행](../../03_design_artifacts/interface_contract.md#L1807)에는 `링: 제어 자리 5 × (자리 머리 + 8P) B`가 그대로 남아 같은 표 안에서 수치가 충돌한다. [§25.1 링 예약](../../03_design_artifacts/interface_contract.md#L1446)에도 `제어 자리 5` 설명이 남아 있어 이후 TASK-053/유지보수 시 혼동 소지가 있다. §25.4 S2 예약 행을 `4`로 고치고, §25.1의 해당 줄도 S5 반영 내용을 맞추거나 변경 메모를 덧붙인다.

**[처리담당]** 수용. §25.1 링 예약 줄을 「제어 자리 4(K = 4)」로 고치고 5였던 경위(종료 표시 → §25.2 정지 플래그, 2026-12-11 Human)를 덧붙였다. §25.4 S2 예약 행도 `제어 자리 4`(S5에서 5 → 4). 같은 증상을 저장소 문서·코드 전체에서 다시 찾았다(「제어 자리 5」·「자리 5개」·「+ 종료 1」·「fifth」 등) — 남은 것은 이 두 줄뿐이고, 나머지 「5」·「fifth」는 명령 자리(큐 4 + 처리 중 1)·ACK RPC·completion 슬롯 등 다른 뜻이다. 처음 S5 검색이 「제어 자리 5」 표현을 빠뜨려 놓쳤다.

### RV-389 — legacy tap 호환 시험의 첫 기록 대기 루프에 전체 상한이 없다

**[리뷰어]** [a_v0_1_1_client_on_the_legacy_tap_reads_only_v0_1_1_frames](../../../crates/dot-logger-client/tests/tc_015_wire_compat.rs#L327-L334)는 legacy tap이 첫 기록을 전달할 때까지 100 ms 타임아웃으로 `send`와 `old.next()`를 반복한다. 정상 경로에서는 즉시 끝나지만, legacy tap 전달이 깨지는 회귀나 돌연변이가 발생하면 바깥 `loop`에 전체 상한이 없어 테스트가 실패를 보고하지 못하고 무한 반복(CI 타임아웃까지 대기)하게 된다. `begun = Instant::now()` 기준 5초 상한(또는 시도 횟수 상한)을 추가해 실패 시 즉시 단정으로 종료되게 한다.

**[처리담당]** 수용. 첫 기록 대기 루프에 `begun` 기준 5 s 상한 단정(「the tap delivered no record」)을 넣었다. 확인: 루프 안 `send`를 빼는 돌연변이에서 5.06 s에 그 단정으로 실패, 되돌린 뒤 3회 3/3(1.96.0)·1.85.0 3/3, Clippy(두 Rust, client `remote` 전체 대상)·fmt 0. 같은 파일의 다른 대기는 `OldClient::next`의 10 s 상한 안이라 해당 없다.

**[처리담당] 후속 의견:** ① Gap·`Disconnect` 행은 TASK-052 뒤 정리 후보(시험 결정화 공통 도구)에 넘긴다 — 지금 시험으로 핵심 계약은 덮이고, Gap을 만들려면 구독 큐를 결정적으로 넘쳐야 해 그 도구와 함께 하는 편이 낫다. ② EV 끝 빈 줄은 지웠다.

### 후속 의견 (Pass를 막지 않음)

- **호환 행렬의 `Gap` / `Disconnect` 확장:** `git diff v0.1.1..HEAD -- crates/dot-logger-client/src/wire.rs` 기준 `AckRequest` 스키마는 v0.1.1과 완전히 동일하고, Off 구독의 `Gap`(kind 2)·`Disconnect`(`Limit` 종료) 경로도 새 필드(16~18)를 채우지 않는다. 현재 3개 호환 시험으로 핵심 wire 계약(토글·무표시·ACK·Shutdown 종료·옛 서버 3모드)은 충분히 검증되나, 추후 호환 시험을 보강할 때 스위치 hub에서 v0.1.1 client(Off)의 `Gap` 수신·`Disconnect` 종료 행을 추가하면 행렬 빈칸을 더 줄일 수 있다.
- **참고(범위 밖):** `git diff --check fe1e5ce..HEAD`에서 [verification_evidence.md](../../05_verification/verification_evidence.md#L2890) 끝의 빈 줄 1건이 감지됐다.

### 독립 실행

- Linux Rust 1.96.0: `cargo +1.96.0 test -p dot-logger --features remote --lib routing::observer` 8/8, `cargo +1.96.0 test -p dot-logger-client --features remote --test tc_015_wire_compat` 3/3, `cargo +1.96.0 test -p dot-logger-client --features remote --lib a_marker_stream_must_end_with_end_then_eof` 1/1, `tc_015_golden` 4/4, `tc_015_golden_tap` 2/2, `tests/network-heap` 1/1 통과.
- Linux Rust 1.85.0(MSRV): `routing::observer` 8/8, `tc_015_wire_compat` 3/3, `a_marker_stream_must_end_with_end_then_eof` 1/1 통과.
- Miri(`nightly-2026-10-26`, `-Zmiri-preemption-rate=0.05 -Zmiri-seed=0`): `routing::observer` 8/8 통과.
- 정적/일치 검사: `git show v0.1.1:crates/dot-logger-client/src/wire.rs | cmp - crates/dot-logger-client/tests/wire_v0_1_1/wire.rs` 일치, `cargo +1.96.0 fmt --all --check` 통과, `cargo +1.96.0 clippy -p dot-logger -p dot-logger-client --features dot-logger/remote,dot-logger-client/remote --all-targets -- -D warnings` 경고 0.
- **미확인:** Windows·macOS 브랜치 CI, 워크스페이스 전체 1,029건 및 feature 행렬 23/23·외부 소비자·CI 전체 범위 Miri의 개별 재실행(EV-165 근거 참조).

## 5. 1차 재확인 (2026-12-14)

대상 `f2329cd..e44cc9f`(조치 커밋 `e44cc9f`). **Pass — 신규·잔여 P1 0건, P2 0건, P3 0건.** RV-388~389 2건의 해소와 회귀 없음을 확인했다. 브랜치 CI 실행 및 최종 마감이 남았다.

### 해소 확인

- **RV-388 (Resolved):** [API §25.1 링 예약](../../03_design_artifacts/interface_contract.md#L1446)과 [API §25.4 S2 예약 행](../../03_design_artifacts/interface_contract.md#L1807)이 모두 `제어 자리 4`로 갱신됐다. 저장소 내 `제어 자리 5` 재검색 결과 S3 당시 경위 설명(1827줄) 외 잔여 불일치 0건.
- **RV-389 (Resolved):** [tc_015_wire_compat.rs](../../../crates/dot-logger-client/tests/tc_015_wire_compat.rs#L328-L333) legacy tap 첫 기록 대기 루프에 `begun.elapsed() < Duration::from_secs(5)` 상한 단정이 추가됐다.
- **참고 정리:** [verification_evidence.md](../../05_verification/verification_evidence.md) 끝 빈 줄도 제거되어 `git diff --check f2329cd..e44cc9f` 0건을 확인했다.

### 독립 실행

- Linux Rust 1.96.0·1.85.0에서 `cargo test -p dot-logger-client --features remote --test tc_015_wire_compat` 각 3/3 통과.
- `cargo +1.96.0 fmt --all --check`, `git diff --check f2329cd..e44cc9f`, `cargo +1.96.0 clippy -p dot-logger-client --features remote --all-targets -- -D warnings` 통과(경고 0).
- **미확인:** Windows·macOS 브랜치 CI, 워크스페이스 전체 회귀 및 feature 행렬의 개별 재실행.
