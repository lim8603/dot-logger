# TASK-058 — 기본 수신 창 128칸(구독 바이트 창 8 MiB)

| 항목 | 값 |
|---|---|
| Intent / Milestone | INT-001 / MS-013(정리) |
| Story | US-001·004 |
| 요구사항 | NFR-009(처리량) · 원칙 「RT는 빠르게, 버릴 땐 버리고 보고를 정확히」 |
| 설계 | 기본 한도 파생(API §18.11, `logger/remote.rs` `default_limits`), [TASK-053](TASK-053.md) 「S2 결과」 |
| ADR | 없음 예상(기본값 변경 — 0.2 alpha, CHANGELOG). 착수 때 승격 기준 확인 |
| 담당 | AI |
| 상태 | Done(2026-12-20) |
| 마지막 갱신일 | 2026-12-20 |
| 다음 액션 | 완료 — main 반영은 Human 판단, 이어서 TASK-053 S3 재측정 |
| 의존 | TASK-053 S2 |
| 예상 소요 | 0.5~1 인일 |

## 배경

TASK-053 S2(2026-12-19): 수신 창 64칸에서 h6 무손실 상한은 net k=4·file-net k=3.75, 창 128칸(서버 구독 바이트 8 MiB, ring도 8 MiB)에서 net k=10.5·file-net k=7. 작은 기록 상한은 CPU가 아니라 ACK 순환에 묶인 창이다. 지금 기본 파생 한도는 구독 바이트를 4 MiB로 자르므로(`subscription_bytes: bytes.min(4 MiB)`) 64 KiB 기록이 있는 구성에서 client가 128칸을 요청하면 서버가 구독을 거절한다.

**결정(Human 2026-12-19 「성능과 비용의 선택지라면, 램용량을 늘려 성능을 잡는 쪽을 택하겠어」):** 기본을 128칸으로 올린다. 비용(구독당 서버 4 → 8 MiB, 기본 구독 4개면 최대 +16 MiB 예약, 네트워크 복사 ring 기본 4 → 8 MiB, client 128칸 × 기록 크기)은 받아들인다. 같은 날 앞선 결정 「기본값은 올리지 않고 Probe 안내만 128+」(TASK-053 「S1 결과」 수신 창 크기)을 이 결정이 대신한다.

## 작업 단계

| 단계 | 목표 | 종료 상태 | 상태 |
|---|---|---|---|
| S1 | 기본값 변경 | 서버 기본 파생 상한 4 → 8 MiB(빌더 `default_limits`, legacy tap `remote()`도 같은 파생인지 확인), client 쪽 기본·예제·viewer가 64칸을 쓰는 곳을 128로(제품 기본이 없는 곳은 안내·예제), 메모리 예산 영향(`plan().required_bytes` 증가분)을 시험으로 고정. 실패 시험 먼저. rustdoc·API §18.11·보장표·CHANGELOG `[Unreleased]`·README 안내. 하네스 `tests/throughput`의 `WINDOW_BYTES` 등 4 MiB 가정 정리 | Done(REV-105 Closed, 브랜치 CI `50558415710` 19/19) |
| S1b | 창만 덮어쓰는 설정 | (2026-12-20 Human 「권고대로」 — 기본 128칸·8 MiB 유지, 창 두 값만 덮어쓰는 설정 추가) 파생 기본 한도의 나머지는 그대로 두고 구독 창(칸 수·바이트)만 바꾸는 코드 API와 옵션 파일 키. legacy tap 적용 여부·이름·공개 표면 검사는 설계에서 정한다. 실패 시험 먼저, 리뷰 | Done(REV-106 Closed, 브랜치 CI `50564859169` 19/19) |
| S2 | 확인 측정 | tmpfs·짧은 실행으로 기본 구성(플래그 없이)이 창 128 결과(TASK-053 ②′)와 같은 수준인지 확인 — 시간·쓰기량 먼저 알림 | Done(REV-107 Closed, EV-174) |

## S1 결과 (2026-12-20, 브랜치 `task-058`)

**비용 정정 뒤 결정(2026-12-20 Human 「권고대로」):** REV-105 RV-423에서 슬롯이 적은 64 KiB 구성의 예약 증가가 최대 약 40 MiB로 드러남(처음 보고한 20 MiB는 슬롯이 많은 구성만) → 128칸 하한 유지, 대신 창만 덮어쓰는 설정(S1b)을 추가.

- **제품:** `logger/remote.rs` `default_limits`의 바이트 상한을 상수 `DEFAULT_SUBSCRIPTION_BYTES` = 8 MiB로, 칸 수·바이트 하한 128칸(아래 결정)(둘 다 `pub(crate)`, 공개 표면 변화 없음). legacy tap `remote()`와 `network_output`이 같은 파생을 쓴다(`logger/mod.rs:1321`). 네트워크 복사 ring 기본은 창을 따른다(`logger/mod.rs:1368`).
- **시험(실패 먼저 — 상수를 4 MiB로 되돌리면 둘 다 실패 확인):** `tc_015_network.rs` `the_default_window_accepts_128_records_of_64_kib`(기본 한도·slot 합 8 MiB 이상 구성에 client 128칸 × 64 KiB 구독 → 예전 `InvalidInput`, 지금 64 KiB raw 기록 1건 수신·무손실), `tc_015_network_output.rs` `the_default_window_charges_128_records_up_to_8_mib`(raw 128 구성의 `required_bytes` 증가 = 정확히 (구독 4 + ring 1) × 4 MiB = 20 MiB).
- **영향 없는 곳·바뀌는 곳:** 골든 `l1_remote`는 불변(slot 1,250개·320,000 B가 두 하한보다 큼). `facade_remote.rs` tap 시험(`idle_tap(16, 256 KiB, 16)`)은 서버 파생이 16칸·4 MiB → 128칸·8 MiB로 바뀌지만 client가 16칸만 요청하므로 구독 창은 그대로 16 × 256 KiB이고 주석(「창을 정확히 채운다」)도 맞다 — 64 MiB 예산 안에서 통과(REV-105 RV-423 정정). viewer(기본 4칸 — 표시용, 64칸을 쓰는 곳이 아님), `lan_probe`·`dot_probe` 예제(한도를 직접 지정)는 변경 없음. client에는 제품 기본 칸 수가 없다(`ReceiverConfig.records`는 호출자가 정함) — 안내로 대신(client README·README).
- **하네스:** `WINDOW_BYTES` 8 MiB(빌더와 같음 — `limits_copy_charges_what_the_builder_derives`가 대조), 기본 칸 상한 64 → 128(`RECEIVE_RECORDS`). 새 기본: h6·64 B·256 B·4 KiB·64 KiB 128칸, 1 MiB 8칸(8 MiB). TASK-053 S2 조건 재현은 `--window-mib 4 --ack-window 64`(64 B는 `--ack-window 64`, 1 MiB는 `--window-mib 4 --ack-window 4`).
- **문서:** API §18.11, MS-013 기본 한도 표, CHANGELOG `[Unreleased]` Changed, README·client README 안내. 보장표(README 모드별 표)에는 창 값이 없어 변경 없음.
- **예약 증가(실측, REV-105 RV-423):** 옛 파생 대비 `required_bytes` 증가 — 64 KiB 기록 raw 1개 network_output +40.2 MiB·tap +32.2 MiB, raw 16개 +35.4·+28.4, raw 64개 +20.2·+16.2, 4 KiB 기록 raw 1개 +3.0·+2.5 MiB(임시 시험으로 측정, 저장소에 남기지 않음). CHANGELOG에 적음.
- **ADR:** 만들지 않음 — 0.2 alpha 기본값이고 `RemoteLimits`로 되돌릴 수 있어 승격 기준(장기·되돌리기 어려움)에 못 미침. 근거는 API §18.11·CHANGELOG.
- **발견 → 결정(2026-12-20 Human 「권고대로 넓혀서 진행해」):** 기본 파생은 칸 수도 「모든 slot 수 합」이라, slot이 적은 구성(예: 64 KiB raw만 64개 → 68칸·4 MiB)은 바이트 상한만 올려서는 client 128칸 요청이 거절됐다. 파생을 `subscription_records` = max(slot 수 합, 128), `subscription_bytes` = min(max(slot 바이트 합, 128 × record_bytes), 8 MiB)로 넓혔다(`DEFAULT_RECEIVE_RECORDS` = 128). 시험: client 시험이 raw 128·64 두 구성을 돌고(64는 예전 `InvalidInput`), 예약 시험이 64 구성의 기본 파생 = 128칸·8 MiB 직접 지정과 같은 예약임을 확인 — 하한 상수를 1로 되돌리면 둘 다 실패. 하네스 64 KiB 기본도 128칸.

## S1b 결과 (2026-12-20)

- **API:** `NetworkOutput::window(records, bytes)` — 쓰고 있는 한도(파생 기본 또는 `limits`, 호출 순서 무관)의 `subscription_records`·`subscription_bytes`만 바꾼다(`logger/mod.rs` 한도 결정 직후, 예약 계산 전). 복사 ring 기본은 창을 따르고, `ring`을 주면 그 값. `records ≥ 1`·`bytes ≥ record_bytes`가 아니면 `StartError::InvalidBudget`(형제 메서드 `ring`과 같은 오류). 옵션 파일 network 출력 키 `window = { records, bytes }`.
- **결정(AI, 묻지 않고 — 비용):** ① 이름·모양은 `ring(records, bytes)`를 따름. ② legacy tap(`remote()`)에는 넣지 않음 — tap은 network_output으로 옮겨 가는 경로이고 `remote_with`가 있음. 틀리면: tap 사용처가 9필드를 써야 함(메서드 하나 추가로 되돌림). ③ `limits`와 함께 주면 `window`가 이김(호출 순서 무관). 틀리면: 두 출처 충돌을 거절로 바꾸는 작은 변경.
- **시험(실패 먼저 — 메서드 없음으로 컴파일 실패, 이어 덮어쓰기를 끄면 셋 다 실패 확인):** `tc_015_network_output.rs` `a_window_replaces_only_the_subscription_window`(파생·명시 한도 위, 양쪽 호출 순서, `ring` 유지, 잘못된 값 2종), `tc_015_network.rs` `a_smaller_window_is_what_the_server_admits`(창 16 × 64 KiB: 17칸 `InvalidInput`, 16칸 구독), `tc_015_config_file.rs` `the_window_key_replaces_the_subscription_window`(같은 예약·0칸 `InvalidBudget`·키 누락·타입).
- **공개 표면:** `tests/api-surface/logger.txt`에 `fn window` 한 줄(검토 뒤 `--bless`), facade 이름 53개 그대로(상한 60).
- **문서:** API §25.2 S1 행·옵션 파일 키 표, CHANGELOG Added·Changed, README·client README.

## S2 결과 (2026-12-20 09:35:32~09:36:13, tmpfs, SSD 쓰기 0)

하네스 `dot-logger-throughput`(`task-058` `4564cce` release), 플래그 없이 기본값 — JSON `conditions`: 수신 창 128칸, 서버 구독 16,452칸·8 MiB, 네트워크 복사 ring 8 MiB(「NetworkOutput default: one subscription window」). 10 s 창 단일 실행, h6 프로필, file-net은 `/dev/shm`(실행 뒤 비움·삭제). 원자료 `.cowork/05_verification/perf_runs/task058-s2-2026-12-20/`(JSON 4개, 로컬 경로 없음). 커널 `7.0.0-44-realtime`.

| 실행 | 결과 | TASK-053 ②′(60 s, `--window-mib 8 --ack-window 128`) |
|---|---|---|
| net k=10.5 | 무손실(526,050건) | 무손실 |
| net k=11 | 손실 — 40건 누락·구독자 Gap 26회(계수와 일치) | 손실 |
| file-net k=7 | 무손실(350,700건) | 무손실 |
| file-net k=7.5 | 무손실(375,750건) | 손실(k=7.25·7.5) |

**판정:** 기본 구성이 ②′와 같은 수준이다(**정정 2026-12-20 TASK-053 S3:** ②′의 net k=10.5 자체가 단일 실행이 좋게 나온 값 — 60 s 반복에서 창 128 h6 net은 k=8~10 6회 중 4회 손실(k=10은 2/2), sweep 최고 k=7.75. 이 10 s 확인은 경계를 가르지 못한다)(net 경계 10.5/11 동일, file-net 7 무손실). file-net 7.5의 차이는 10 s 창이 60 s보다 관대하고 파일이 `/data/db`(SSD) 대신 tmpfs에 쓰인 데서 오는 경계 ±1단계 차이로 본다(REV-107 후속 의견) — 정밀한 표는 TASK-053 S3 재측정에서 60 s로 낸다.

## 범위 밖

- ACK RPC 겹쳐 보내기(작은 기록 상한의 원인 — 별도 기능 논의 안건), 바이트 기준 수신 창.
