# REV-105 — TASK-058 S1 기본 수신 창 128칸(파생 구독 창) 독립 리뷰

| 항목 | 내용 |
|---|---|
| 일자 / 리뷰어 | 2026-12-20 / Antigravity (독립 리뷰 전용 세션 `abfe6932`, `orca_session_id:abfe6932-9c4d-46bb-9999-dc759c530188`) |
| 대상 | [요청서](REV-105_REQUEST.md), 브랜치 `task-058`의 `3f1009f..62c9311` (`fb93bb0`·`61827b3`·`62c9311`), [TASK-058](../../04_implementation/tasks/TASK-058.md) S1, 제품 [remote.rs](../../../crates/dot-logger/src/logger/remote.rs), 시험 [tc_015_network.rs](../../../crates/dot-logger-client/tests/tc_015_network.rs)·[tc_015_network_output.rs](../../../crates/dot-logger/tests/tc_015_network_output.rs), 하네스 [args.rs](../../../tests/throughput/src/args.rs)·[run.rs](../../../tests/throughput/src/run.rs), 문서(API §18.11·MS-013·TASK-053·CHANGELOG·README·client README) |
| 종합 판정 | 최초 **Conditional** (P1 0건, P2 2건, P3 2건). 1차 재확인 **Pass** — 신규·잔여 P1 0건, P2 0건, P3 0건 (§5) |
| 상태 | **Closed** (2026-12-20) — RV-423~426 조치 확인(1차 재확인 Pass, `14abea1`·`87bc119`), 브랜치 CI `50558415710`(`3fe0f16`) 19/19로 위임 수락 |

## 1. 요약정리

핵심 제품 구현([remote.rs:334-376](../../../crates/dot-logger/src/logger/remote.rs#L334-L376) `default_limits`)은 승인된 파생식(`subscription_records = max(records, 128)`, `subscription_bytes = max(min(max(bytes, 128 × record), 8 MiB), record)`)과 포화 연산(`saturating_add`·`saturating_mul`)·`record_bytes` 하한을 정확히 구현했다. legacy tap `remote()`와 `network_output`의 파생 공유([logger/mod.rs:1321](../../../crates/dot-logger/src/logger/mod.rs#L1321)), 복사 ring 기본 연동([logger/mod.rs:1367-1368](../../../crates/dot-logger/src/logger/mod.rs#L1367-L1368)), 공개 표면 불변(53/60 Pass), 골든 `l1_remote` 불변(`1,250 × 256 B = 320,000 B`), `viewer`/`lan_probe`/`dot_probe` 미변경 및 ADR 미승격(0.2 alpha 기본값, `RemoteLimits`로 되돌리기 가능) 판단도 모두 타당하다.

다만 Pass를 막는 **P2 2건·P3 2건**이 확인되었다:
- **RV-423 (P2):** [CHANGELOG.md:19-20](../../../CHANGELOG.md#L19-L20)이 64 KiB 구성의 `plan().required_bytes` 증가 상한을 `"up to about 20 MiB"`로 과소 기재했다(기존 slot 합이 ≥ 4 MiB인 경우에만 +20 MiB; 커밋 `61827b3`의 128칸 하한 때문에 소형 슬롯 + 64 KiB 구성은 최대 **약 +40 MiB** / tap **+32 MiB** 늘어 `StartError::Budget`에 걸릴 수 있음). 또한 [TASK-058.md:34](../../04_implementation/tasks/TASK-058.md#L34)는 `facade_remote.rs` tap 종료 시험(`idle_tap(16, 256 KiB, 16)`)을 「영향 없는 곳」으로 적었으나 실제로는 기본 파생이 `16칸·4 MiB` → `128칸·8 MiB`로 바뀐다.
- **RV-424 (P2):** [README.md:314-316](../../../README.md#L314-L316)과 [crates/dot-logger-client/README.md:65-70](../../../crates/dot-logger-client/README.md#L65-L70)의 「128칸을 요청하라 / 기본 한도가 가장 큰 기록 128칸 이상, 최대 8 MiB를 허용」 문구가 `record_bytes > 64 KiB`(예: 1 MiB → 최대 **8칸**)일 때 128칸 요청이 서버에서 `InvalidInput`으로 거절된다는 경계([hub.rs:759-766](../../../crates/dot-logger/src/adapters/remote/hub.rs#L759-L766))를 가린다.
- **RV-425 (P3):** [tests/throughput/src/args.rs:82](../../../tests/throughput/src/args.rs#L82) (`default: derived, at most 4 MiB`)와 [tests/throughput/src/run.rs:112](../../../tests/throughput/src/run.rs#L112) (`which is below 4 MiB for small schedules`)에 구 `4 MiB` 문구가 남았고, [tc_015_network_output.rs:278-280](../../../crates/dot-logger/tests/tc_015_network_output.rs#L278-L280)에서 신규 시험이 `network_only_budget()`의 기존 doc 주석과 함수 사이에 끼어들어 주석이 잘못 붙었다.
- **RV-426 (P3):** `dot-logger` 크레이트 안의 시험이 모두 64 KiB(8 MiB 상한)와 `l1_remote`(슬롯 > 128)만 덮고 있어, 새 파생식의 나머지 경계(`record_bytes > 8 MiB` → `.max(record)` 우선, 소형 슬롯 `< 8 MiB`의 `128 × record` 바이트 하한 상승, `1 MiB` → 8 MiB 상한, 포화/대량 슬롯)를 직접 고정하는 단위 시험이 빠져 있다.

| 확인 항목(요청서 §2) | 독립 결과 |
|---|---|
| ① 파생식·공유·의미 불변 | `default_limits` 식·포화 산술·`record_bytes` 하한 정확. `remote()`/`network_output` 공유(`logger/mod.rs:1321`), 복사 ring 연동(`logger/mod.rs:1367-1368`) 확인. 기존 의미(예약·Gap·`MarkerOverflow`·tap 계수) 정상. ADR 미승격 판단 적절. |
| ② 예약·20 MiB 산식·골든 불변 | `tc_015_network_output`의 raw 128(+20 MiB)·raw 64(128칸·8 MiB 동일) 및 골든 `l1_remote`(1,250 × 256 B = 320,000 B) 불변 근거는 맞음. 단 소형 슬롯 + 64 KiB 구성의 실제 증가 상한(~40 MiB)이 `CHANGELOG.md`에서 과소 기재됐고, `TASK-058.md`의 `facade_remote.rs` 무영향 서술이 사실과 다름(**RV-423**). |
| ③ 시험·경계 | `tc_015_network`·`tc_015_network_output` 신규 시험은 64 KiB(raw 128·64)에 대해 정확. 다만 `dot-logger` 안의 경계(`record_bytes > 8 MiB`, `< 8 MiB` 하한 상승, `1 MiB` 상한, 대량 슬롯) 단위 시험 보강 필요(**RV-426**) 및 `tc_015_network_output.rs:278-280` 주석 오배치 수정 필요(**RV-425**). |
| ④ 하네스(`tests/throughput`) | `limits()` 복사식·`RECEIVE_RECORDS=128`·`WINDOW_BYTES=8 MiB`·`limits_copy_charges_what_the_builder_derives`·`receive_window` 시험 모두 빌더와 일치. 단 `args.rs:82`·`run.rs:112` 구 `4 MiB` 문구 잔존(**RV-425**). |
| ⑤ 문서(API·MS-013·CHANGELOG·README) | API §18.11·MS-013 표는 코드와 정확히 일치. `CHANGELOG.md`·`TASK-058.md`(**RV-423**) 및 `README.md`·`client README.md`의 `record_bytes > 64 KiB` 거절 경계(**RV-424**) 보완 필요. |
| ⑥ 범위(`viewer`·`lan_probe`·`dot_probe`) | `viewer`(기본 4칸, 표시용)·`lan_probe`(직접 지정 `WINDOW=4`/`SMALL_WINDOW=1024`)·`dot_probe`(직접 지정 `1`칸/`64 KiB`) 모두 64칸/4 MiB 기본 파생을 쓰지 않으므로 미변경 판단 적절. |

## 2. 파일 변경표

| 구분 | 파일 | 내용 |
|---|---|---|
| 생성 | 이 리뷰 문서 | REV-105 독립 판정 및 검증 근거 |
| 수정 | [project_state.md](../../06_evolution/project_state.md) | 미처리 리뷰 및 코드리뷰 현황에 REV-105 Open 등록(세션 `abfe6932`) |
| 검토 | [remote.rs](../../../crates/dot-logger/src/logger/remote.rs) | `DEFAULT_RECEIVE_RECORDS=128`·`DEFAULT_SUBSCRIPTION_BYTES=8 MiB` 상수 및 `default_limits` 파생식 |
| 검토 | [tc_015_network.rs](../../../crates/dot-logger-client/tests/tc_015_network.rs), [tc_015_network_output.rs](../../../crates/dot-logger/tests/tc_015_network_output.rs) | 64 KiB × 128칸(raw 128·64) 수신 및 `required_bytes` 예약 시험 |
| 검토 | [args.rs](../../../tests/throughput/src/args.rs), [run.rs](../../../tests/throughput/src/run.rs) | 하네스 `WINDOW_BYTES=8 MiB`, `RECEIVE_RECORDS=128`, `limits()`·`receive_window()`·시험 갱신 |
| 검토 | [CHANGELOG.md](../../../CHANGELOG.md), [README.md](../../../README.md), [crates/dot-logger-client/README.md](../../../crates/dot-logger-client/README.md), [interface_contract.md](../../03_design_artifacts/interface_contract.md), [MS-013.md](../../04_implementation/milestones/MS-013.md), [TASK-053.md](../../04_implementation/tasks/TASK-053.md), [TASK-058.md](../../04_implementation/tasks/TASK-058.md) | 기본 파생 한도 문서·변경 이력·안내 갱신 |

## 3. 클래스(타입) 변경표

공개 타입(`struct`, `enum`, `trait`)·공개 메서드 시그니처 변경은 없다(`check-integration-surface.py` 53/60 Pass). 내부 상수 2건(`pub(crate)`)만 추가되었다:

| 항목 | 파일 | 역할 및 변경 내용 |
|---|---|---|
| `DEFAULT_RECEIVE_RECORDS` (`pub(crate) const`) | [remote.rs](../../../crates/dot-logger/src/logger/remote.rs#L334) | 기본 파생 구독 최소 칸 수 상수 `128` 신설 |
| `DEFAULT_SUBSCRIPTION_BYTES` (`pub(crate) const`) | [remote.rs](../../../crates/dot-logger/src/logger/remote.rs#L337) | 기본 파생 구독 바이트 상한 상수 `8 * 1024 * 1024` (8 MiB) 신설 |

## 4. 리뷰 포인트

| ID | 중요도 | 위치·계약 | 문제 | 처리 제안 | 처리담당 판정 | 상태 |
|---|---|---|---|---|---|---|
| RV-423 | P2 | [CHANGELOG.md](../../../CHANGELOG.md#L19-L20), [TASK-058.md](../../04_implementation/tasks/TASK-058.md#L34), [facade_remote.rs](../../../crates/dot-logger-client/tests/facade_remote.rs#L630-L645), [#L777-L781](../../../crates/dot-logger-client/tests/facade_remote.rs#L777-L781) | ① `CHANGELOG.md:19-20`은 64 KiB 구성의 `plan().required_bytes` 증가를 `"up to about 20 MiB"`라 적었으나, 커밋 `61827b3`의 128칸 하한 때문에 소형 슬롯 + 64 KiB 구성(예: raw 1~16개)은 기존 `< 1 MiB` 창에서 `8 MiB`로 뛰어 `network_output`은 최대 **약 +40 MiB**(tap **약 +32 MiB**) 늘어 `Budget::memory_bytes`가 빡빡한 구성은 `StartError::Budget`이 발생할 수 있음 ② `TASK-058.md:34`는 `facade_remote.rs` tap 종료 시험(`idle_tap(16, 256 KiB, 16)`)을 「영향 없는 곳」으로 적었으나 실제로는 기본 파생이 `16칸·4 MiB` → `128칸·8 MiB`로 바뀜 | ① `CHANGELOG.md`에 기존 슬롯 ≥ 4 MiB 구성은 최대 약 20 MiB, 소형 슬롯 + 큰 기록 구성은 최대 약 40 MiB(`network_output`) / 32 MiB(`remote()` tap)까지 늘 수 있으며 예산이 부족하면 명시적 `RemoteLimits`로 줄일 수 있음을 안내한다 ② `TASK-058.md:34`에서 `facade_remote.rs`는 64 MiB 예산 안에서 통과하지만 파생 한도가 `16칸·4 MiB → 128칸·8 MiB`로 바뀐다고 정정한다 | 수용 — 조치 확인 (§5) | Resolved |
| RV-424 | P2 | [README.md](../../../README.md#L314-L316), [crates/dot-logger-client/README.md](../../../crates/dot-logger-client/README.md#L65-L70), [hub.rs](../../../crates/dot-logger/src/adapters/remote/hub.rs#L759-L766) | 두 README의 `"subscribe with a receive window of 128 records"` / `"so ask 128. A server with default limits admits at least 128 records of its largest record, up to 8 MiB"` 문구가 `record_bytes > 64 KiB`(예: 1 MiB → 8칸)일 때 128칸 요청이 서버에서 `bytes > 8 MiB`로 `InvalidInput` 거절되는 경계를 가리고, 앞("at least 128 records")과 뒤("up to 8 MiB")가 상충하게 읽힘 | 두 README 모두 **「최대 8 MiB 안에서 128칸 — 즉 `record_bytes ≤ 64 KiB`일 때 128칸, 더 큰 기록은 `min(128, 8 MiB / record_bytes)`(최소 1칸, 예: 1 MiB 기록은 8칸)」**으로 명확히 쓰고, 그 이상이 필요하면 서버에 명시적 `RemoteLimits`를 지정하라고 적는다 | 수용 — 조치 확인 (§5) | Resolved |
| RV-425 | P3 | [tests/throughput/src/args.rs](../../../tests/throughput/src/args.rs#L82), [tests/throughput/src/run.rs](../../../tests/throughput/src/run.rs#L112), [tc_015_network_output.rs](../../../crates/dot-logger/tests/tc_015_network_output.rs#L278-L280) | ① `args.rs:82` `--window-mib` 도움말이 여전히 `default: derived, at most 4 MiB` ② `run.rs:112` `receive_window` 주석이 여전히 `below 4 MiB for small schedules` ③ `tc_015_network_output.rs:278-280`에서 `network_only_budget()`의 기존 doc 주석이 신규 시험 `the_default_window_charges_128_records_up_to_8_mib` 위에 잘못 붙음 | ①② `args.rs:82`·`run.rs:112`를 `8 MiB`로 갱신한다 ③ `tc_015_network_output.rs:278-280`의 `/// Network-only budget: ...` 주석을 원래 대상인 `fn network_only_budget()` 바로 위로 되돌린다 | 수용 — 조치 확인 (§5) | Resolved |
| RV-426 | P3 | [remote.rs](../../../crates/dot-logger/src/logger/remote.rs#L344-L375), [tc_015_network_output.rs](../../../crates/dot-logger/tests/tc_015_network_output.rs#L291-L328) | `dot-logger` 크레이트 안의 시험이 64 KiB(8 MiB 상한)와 `l1_remote`(슬롯 > 128)만 덮어, 새 파생식의 핵심 경계인 ① 소형 슬롯 `< 8 MiB` 하한 상승(예: `small(10, 1024)` → 128칸 · 128 KiB) ② `1 MiB` 기록 → 8 MiB 상한(8칸) ③ `record_bytes > 8 MiB`(예: 12 MiB → `.min(8 MiB).max(record)` = 12 MiB) ④ 대량 슬롯·포화 산술이 직접 단위 시험으로 고정되어 있지 않음 | `logger/remote.rs`(또는 `logger/tests.rs`)에 `default_limits` 단위 시험 1건을 추가해 위 4개 경계(`subscription_records`·`subscription_bytes` 값)를 직접 단정한다 | 수용 — 조치 확인 (§5) | Resolved |

### RV-423 — `CHANGELOG.md` 예약 증가 상한 과소 기재(+20 → 최대 +40 MiB) 및 `TASK-058.md` `facade_remote.rs` 오서술

**[리뷰어]** 1) [CHANGELOG.md:19-20](../../../CHANGELOG.md#L19-L20)은 다음과 같이 적었다:
> ``plan().required_bytes` grows by up to about 20 MiB for a network output with 64 KiB records, and by little for small records.`

그러나 `61827b3`으로 `subscription_bytes`에 `128 × record_bytes`(최대 8 MiB) 하한이 추가되었으므로, `+20 MiB = (4 + 1) × (8 − 4) MiB`는 **기존 slot 바이트 합이 이미 ≥ 4 MiB이던 구성(예: raw 64~128 × 64 KiB)**만의 상한이다. 예를 들어 `WriterQuota::small(4, 256).with_raw(1, 64 * 1024)`처럼 슬롯이 적은 64 KiB 구성은 기존 `5칸 · 65 KiB`에서 `128칸 · 8 MiB`로 뛰어, 4개 구독 + 1개 복사 링 예약이 **약 +40 MiB**(legacy `remote()` tap은 약 **+32 MiB**) 늘어난다. 32~48 MiB 예산으로 돌리던 소형 슬롯 구성은 `StartError::Budget`에 걸릴 수 있으므로, CHANGELOG에 실제 상한(기존 ≥ 4 MiB 슬롯 구성 최대 ~20 MiB, 소형 슬롯 + 큰 기록 구성 최대 ~40 MiB / tap ~32 MiB)과 되돌리기 방법(`RemoteLimits` 명시)을 정확히 알린다.

2) [TASK-058.md:34](../../04_implementation/tasks/TASK-058.md#L34)는 `facade_remote.rs` tap 종료 시험(`tap_counts_the_tail_cut_at_shutdown`)을 「영향 없는 곳(slot 합 정확히 4 MiB)」으로 적었다. 그러나 [facade_remote.rs:630-645, 781](../../../crates/dot-logger-client/tests/facade_remote.rs#L630-L645)의 `idle_tap(16, 256 * 1024, 16)`은 `.remote(server())` 기본 파생을 쓰므로, `61827b3` 뒤 서버 파생 한도가 `16칸 · 4 MiB`에서 **`128칸 · 8 MiB`**로 바뀐다(64 MiB 예산 안에 들어가고 client가 16칸만 요청해 시험은 통과한다). 골든 `l1_remote`(1,250 × 256 B = 320,000 B)만 실제로 불변이므로 `TASK-058.md:34`를 사실에 맞게 고친다.

**[처리담당]** 수용(`14abea1`). 임시 시험(저장소에 남기지 않음)으로 옛 파생 한도를 직접 지정한 plan과 새 기본 plan의 `required_bytes` 차이를 쟀다 — `small(4, 256)` + 64 KiB raw 1개: network_output +42,131,760 B(40.2 MiB)·tap +33,792,000 B(32.2 MiB), raw 16개 +35.4·+28.4 MiB, raw 64개 +20.2·+16.2 MiB, 4 KiB raw 1개 +3.0·+2.5 MiB. CHANGELOG에 이 크기와 `StartError::Budget` 가능성, `NetworkOutput::limits`·`remote_with`로 작은 창을 유지하는 방법을 적었다. TASK-058 「S1 결과」에 실측 줄을 넣고 `facade_remote.rs` 서술을 정정했다 — 서버 파생은 16칸·4 MiB → 128칸·8 MiB로 바뀌지만 client가 16칸을 요청하므로 구독 창은 16 × 256 KiB 그대로이고 시험 주석(「창을 정확히 채운다」)은 맞다. 이 비용 정정은 Human에게 새 근거로 보고한다.

### RV-424 — `README.md`·`crates/dot-logger-client/README.md`의 128칸 안내가 `record_bytes > 64 KiB` 거절 경계를 가림

**[리뷰어]** [README.md:314-316](../../../README.md#L314-L316)과 [crates/dot-logger-client/README.md:65-70](../../../crates/dot-logger-client/README.md#L65-L70)은 다음처럼 안내한다:
- `README.md`: `"Without explicit RemoteLimits, each subscription may hold at least 128 unacknowledged records, up to 8 MiB; for throughput, subscribe with a receive window of 128 records"`
- `client/README.md`: `"Small-record throughput is bounded by it, so ask 128. A server with default limits admits at least 128 records of its largest record, up to 8 MiB (more records when its writer slots are more); a larger request is refused as InvalidInput."`

실제 서버 검증([hub.rs:759-766](../../../crates/dot-logger/src/adapters/remote/hub.rs#L759-L766))은 `records <= subscription_records` **그리고** `records * record_bytes <= subscription_bytes`를 모두 요구한다. 따라서 `record_bytes > 64 KiB`인 구성(예: 1 MiB → `8 MiB / 1 MiB = 8칸`, 12 MiB → `1칸`)에서 안내대로 128칸을 요청하면 `InvalidInput`으로 거절된다. 또한 `"admits at least 128 records of its largest record, up to 8 MiB"`는 128 × `record_bytes` > 8 MiB일 때 앞뒤가 충돌한다. 두 문서 모두 **「`record_bytes ≤ 64 KiB`일 때 128칸, 더 큰 기록은 8 MiB 한도 안에서 `min(128, 8 MiB / record_bytes)`(최소 1칸, 예: 1 MiB 기록은 8칸)」**으로 분명히 쓰고, 더 큰 창이 필요하면 서버 `RemoteLimits`를 직접 지정하라고 안내한다.

**[처리담당]** 수용(`14abea1`). 두 README를 「`record_bytes` ≤ 64 KiB면 128칸, 더 크면 `min(128, 8 MiB / record_bytes)`(최소 1칸, 예: 1 MiB 8칸), slot이 더 많으면 그만큼 더; 더 큰 창은 서버에 `RemoteLimits`」로 고쳤다.

### RV-425 — 하네스 구 `4 MiB` 문구 잔존(`args.rs:82`·`run.rs:112`) 및 `tc_015_network_output.rs:278-280` 주석 오배치

**[리뷰어]** 1) [tests/throughput/src/args.rs:82](../../../tests/throughput/src/args.rs#L82): `--window-mib <n>` 도움말이 여전히 `default: derived, at most 4 MiB`로 남아 있다(`8 MiB`로 갱신 필요).
2) [tests/throughput/src/run.rs:112](../../../tests/throughput/src/run.rs#L112): `receive_window` 주석이 여전히 `which is below 4 MiB for small schedules and up to the record size above it.`로 남아 있다(`8 MiB`로 갱신 필요).
3) [crates/dot-logger/tests/tc_015_network_output.rs:278-280](../../../crates/dot-logger/tests/tc_015_network_output.rs#L278-L280): 신규 시험 `the_default_window_charges_128_records_up_to_8_mib`가 헬퍼 `fn network_only_budget()`의 기존 doc 주석(`/// Network-only budget: drop_deadline is still needed, sync_every is not.`) 바로 아래에 삽입되어 그 주석이 신규 시험에 잘못 붙었다. 주석을 `fn network_only_budget()` 위로 되돌린다.

**[처리담당]** 수용(`14abea1`). `args.rs` `--window-mib` 도움말 8 MiB, `run.rs` `receive_window` 주석을 새 파생식으로, `tc_015_network_output.rs`의 `network_only_budget` 주석을 원래 함수 위로 되돌렸다.

### RV-426 — `default_limits` 파생식 경계 단위 시험 보강

**[리뷰어]** 요청서 §2.3에 따라 경계 커버리지를 점검한 결과, 현재 `dot-logger` 크레이트 안의 시험은 64 KiB(raw 128·64 → 8 MiB 상한)와 `l1_remote`(1,250 × 256 B → 슬롯 합)만 검증하고 있다. [remote.rs:344-375](../../../crates/dot-logger/src/logger/remote.rs#L344-L375)의 `default_limits`에는 직접 단위 시험이 없어 다음 4개 경계가 `dot-logger` 자체 시험에서 고정되지 않았다:
1. 소형 슬롯 `< 8 MiB`의 `128 × record` 하한 상승(예: `WriterQuota::small(10, 1024)` → `subscription_records == 128`, `subscription_bytes == 128 * 1024`).
2. `1 MiB` 기록 → `subscription_records == 128`, `subscription_bytes == 8 MiB`(최대 8칸).
3. `record_bytes > 8 MiB`(예: `12 MiB` raw) → `.min(8 MiB).max(record)` 순서에 의해 `subscription_bytes == 12 MiB`(1칸 보장).
4. 슬롯 수가 매우 큰 구성(예: `16_384 × 4 KiB` → `subscription_records == 16_384`, `subscription_bytes == 8 MiB`) 및 `usize::MAX` 포화(패닉 없음).

`logger/remote.rs`(또는 `logger/tests.rs`)에 `default_limits` 단위 시험 1건을 추가해 4개 경계를 직접 고정한다.

**[처리담당]** 수용(`14abea1`). `logger/tests.rs` `default_limits_admit_128_records_up_to_8_mib`: `small(10, 1024)` → 128칸·128 KiB, 64 KiB raw 1개 → 128칸·8 MiB, 1 MiB raw → 128칸·8 MiB(1 MiB 기록은 8칸만 들어감), 12 MiB raw → 12 MiB(1칸), `small(16384, 4096)` → 16,384칸·8 MiB, writer 두 개 합산(1,350칸), `usize::MAX` quota 두 개 → 포화(패닉 없음). 두 Rust 각 1071 Pass.

### 후속 의견 (Pass를 막지 않음)

- **`default_limits` rustdoc([remote.rs:339-343](../../../crates/dot-logger/src/logger/remote.rs#L339-L343)):** `subscription_records`의 하한(`max(slots, DEFAULT_RECEIVE_RECORDS)`)도 바이트 하한과 나란히 한 줄로 명시하면 코드와 1:1로 더 명확해진다.
- **`TASK-058.md:32` S2 재현 플래그 메모:** `1 MiB` 프로필의 TASK-053 S2 조건(4 MiB · 4칸)은 `--window-mib 4 --ack-window 4`(또는 `--window-mib 4`)로 재현됨을 덧붙이면 `64 B` 예외와 함께 완결된다.
- **ADR 미승격·범위 판단:** 0.2 alpha 기본값 변경이고 `RemoteLimits`로 되돌릴 수 있어 ADR 미승격은 적절하며, `viewer`(기본 4칸)·`lan_probe`·`dot_probe`(명시 한도)를 건드리지 않은 범위 결정도 타당하다.

**[처리담당] 후속 의견:** `default_limits` rustdoc에 두 하한을 식으로 적었다. TASK-058에 1 MiB 재현 플래그(`--window-mib 4 --ack-window 4`)를 덧붙였다. ADR·범위 판단 확인 고맙다. 검사(개발 세션): fmt, Clippy 3종(워크스페이스 1.96·1.85, `-p dot-logger` 기본), CI와 같은 `cargo doc --workspace --all-features --no-deps`(`-D warnings`), 워크스페이스 두 Rust 각 1071 Pass·5 ignored.

### 독립 실행 및 검증 경계

- **정적·빌드·시험 확인(실행함, Linux Rust 1.96.0 `--locked`):**
  - `git diff --check 3f1009f..task-058` → 경고 0 통과.
  - `cargo +1.96.0 fmt --check` → 통과.
  - `cargo +1.96.0 clippy --workspace --all-targets --all-features --locked -- -D warnings` → 경고 0 통과.
  - `python3 scripts/check-integration-surface.py` → `facade named items: 53 (limit 60)`, `NFR-008 integration guard: Pass`.
  - `cargo +1.96.0 test -p dot-logger --all-features --locked --test tc_015_network_output` → 14/14 Pass.
  - `cargo +1.96.0 test -p dot-logger-client --all-features --locked --test tc_015_network` → 15/15 Pass.
  - `cargo +1.96.0 test -p dot-logger-throughput --locked` → 24/24 Pass.
  - `cargo +1.96.0 test -p dot-logger --all-features --locked --test tc_015_golden` → 4/4 Pass.
  - `cargo +1.96.0 test -p dot-logger-client --all-features --locked --test tc_015_golden_tap` → 2/2 Pass.
  - `cargo +1.96.0 test -p dot-logger-client --all-features --locked --test facade_remote` → 12/12 Pass.
  - `cargo +1.96.0 test -p dot-logger --all-features --locked --test tc_015_config --test tc_015_config_accept --test tc_015_config_file` → 63/63 Pass (30 + 4 + 29).
  - 서브 에이전트(`Gemini Helium (High)`, 읽기 전용 `research`)로 저장소 전체 구 `4 MiB`/64칸 문구·예제·`l1_remote`·`facade_remote` 전수 조사 후 지휘자가 모든 지적을 코드·문서에서 직접 재확인.
- **미실행 검증:**
  - `cargo test --workspace --all-features` 전체 실행(대상 시험 134건과 표면/레시피 게이트는 직접 실행), Rust 1.85.0(MSRV) 빌드·회귀, tmpfs 3 s 처리량 확인(TASK-058 S2 범위), `/data/db` 실행, Windows·macOS 컴파일/브랜치 CI.

## 5. 1차 재확인 (2026-12-20, `7216f85..87bc1199`)

- **판정:** **Pass** — 신규·잔여 P1 0건, P2 0건, P3 0건.
- **검토 대상:** 조치 커밋 `14abea1`, 처리담당 답변 커밋 `87bc1199` (브랜치 `task-058`).

| ID | 조치 확인 | 판정 |
|---|---|---|
| RV-423 | [CHANGELOG.md](../../../CHANGELOG.md#L18-L25) 64 KiB + raw 1개 `network_output` 약 40 MiB · `remote()` tap 약 32 MiB, raw 64개 약 20/16 MiB, 4 KiB 약 3 MiB, `StartError::Budget` 가능성 및 명시적 `RemoteLimits` 안내 확인; [TASK-058.md](../../04_implementation/tasks/TASK-058.md#L34-L37) 실측 증가 줄 추가 및 `facade_remote.rs` 서버 파생 변경(`16칸·4 MiB → 128칸·8 MiB`)·64 MiB 예산 내 통과 정정 확인. | Resolved |
| RV-424 | [README.md](../../../README.md#L314-L317) 및 [crates/dot-logger-client/README.md](../../../crates/dot-logger-client/README.md#L67-L72) `record_bytes ≤ 64 KiB` 128칸, 더 큰 기록은 `min(128, 8 MiB / record_bytes)`(최소 1칸, 예: 1 MiB 8칸), 초과 요청 `InvalidInput` 거절 및 명시적 `RemoteLimits` 안내 확인. | Resolved |
| RV-425 | [args.rs](../../../tests/throughput/src/args.rs#L82) `at most 8 MiB`, [run.rs](../../../tests/throughput/src/run.rs#L111-L113) 새 파생식 주석 갱신, [tc_015_network_output.rs](../../../crates/dot-logger/tests/tc_015_network_output.rs#L328-L330) `network_only_budget()` doc 주석 원복 확인. | Resolved |
| RV-426 | [logger/tests.rs](../../../crates/dot-logger/src/logger/tests.rs) `default_limits_admit_128_records_up_to_8_mib` 추가(소형 슬롯 `< 8 MiB` 하한 상승, 64 KiB raw 1개 8 MiB, 1 MiB 8 MiB, 12 MiB `record_bytes` 우선, 대량 슬롯 `16_384`, 복수 writer 합산, `usize::MAX` 포화) 및 `1 passed` 직접 실행 확인. | Resolved |
| 후속 의견 2건 | [remote.rs](../../../crates/dot-logger/src/logger/remote.rs#L341-L345) `default_limits` rustdoc 두 하한 병기 및 [TASK-058.md](../../04_implementation/tasks/TASK-058.md#L35) `1 MiB` 재현 플래그(`--window-mib 4 --ack-window 4`) 반영 확인. | 확인(Pass) |

- **1차 재확인 독립 실행(Linux Rust 1.96.0, `--locked`):**
  - `git diff --check 3f1009f..task-058` → 경고 0 통과.
  - `cargo +1.96.0 fmt --check` → 통과.
  - `cargo +1.96.0 clippy --workspace --all-targets --all-features --locked -- -D warnings` → 경고 0 통과.
  - `RUSTDOCFLAGS="-D warnings" cargo +1.96.0 doc --workspace --all-features --no-deps --locked` → 통과.
  - `cargo +1.96.0 test -p dot-logger --all-features --locked --lib logger::tests::default_limits_admit_128_records_up_to_8_mib` → 1/1 Pass.
  - `cargo +1.96.0 test -p dot-logger --all-features --locked --test tc_015_network_output` → 14/14 Pass.
  - `cargo +1.96.0 test -p dot-logger-throughput --locked` → 24/24 Pass.
- **미실행 검증:**
  - `cargo test --workspace --all-features` 전체 실행, Rust 1.85.0(MSRV) 빌드·회귀, tmpfs 3 s 처리량 확인(TASK-058 S2 범위), `/data/db` 실행, Windows·macOS 컴파일/브랜치 CI.
