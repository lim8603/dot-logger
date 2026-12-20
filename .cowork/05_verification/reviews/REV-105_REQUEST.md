# REV-105 리뷰 요청 — TASK-058 S1 기본 수신 창 128칸(파생 구독 창)

| 항목 | 내용 |
|---|---|
| 요청 일자 / 요청자 | 2026-12-20 / lim8603(프로젝트 오너), 작성 AI 개발 세션(`orca_session_id:6b26e412-5bac-4637-9ac9-80987fadc6a1`) |
| 받는 쪽 | 독립 리뷰 전용 세션(`orca_session_id:abfe6932-9c4d-46bb-9999-dc759c530188`) — 제품 코드·시험·스크립트·CI 수정 금지(지적만) |
| 대상 | [TASK-058](../../04_implementation/tasks/TASK-058.md) S1(「S1 결과」), 제품 `crates/dot-logger/src/logger/remote.rs` `default_limits`, 시험 `crates/dot-logger-client/tests/tc_015_network.rs`·`crates/dot-logger/tests/tc_015_network_output.rs`, 하네스 `tests/throughput`, 문서(API §18.11·MS-013 기본 한도 표·CHANGELOG·README·client README) |
| 기준 | 브랜치 `task-058`(main `3f1009f`에서 분기). `git diff 3f1009f..task-058` — 커밋 `fb93bb0`(8 MiB 상한)·`61827b3`(128칸 하한) 뒤 이 요청서 커밋 |
| 결과물 | 이 폴더에 `REV-105_TASK058_S1_REVIEW.md`(초기 상태 `Open`), 지적 번호는 `RV-423`부터. 형식은 [REV-104](REV-104_TASK053_S2_REVIEW.md)와 같게. Pass를 막는 지적(P1·P2·P3)과 막지 않는 「후속 의견」을 나눈다 |
| 상태 동기화 | 리뷰 세션이 [project_state.md](../../06_evolution/project_state.md)의 코드리뷰 현황에 REV-105를 등록한다. **커밋은 리뷰 문서와 project_state.md만 add 하고, push하지 않는다** |
| 회신 | Orca 메시지로 개발 세션(`6b26e412`)에 종합 판정·P1/P2/P3 수·문서 경로·커밋을 보낸다 |

## 1. 결정과 배경

- Human 2026-12-19 「성능과 비용의 선택지라면, 램용량을 늘려 성능을 잡는 쪽」 → 기본 수신 창 128칸(TASK-058 등록). 근거: TASK-053 S2 — 작은 기록 처리량 상한은 수신 창에 묶인다(창 64 → 128에서 h6 net 2.6배).
- Human 2026-12-20 「권고대로 넓혀서 진행해」 → 바이트 상한(4 → 8 MiB)만으로는 slot이 적은 구성에서 128칸이 거절되므로, 파생을 `subscription_records` = max(slot 수 합, 128), `subscription_bytes` = min(max(slot 바이트 합, 128 × record_bytes), 8 MiB)(그리고 `record_bytes` 이상)로 넓혔다.
- ADR은 만들지 않았다(0.2 alpha 기본값, `RemoteLimits`로 되돌릴 수 있음) — 이 판단도 봐 달라.

## 2. 무엇을 보나

1. **파생식:** `default_limits`가 위 식과 같은가, 포화 연산·`record_bytes` 이상 조건이 유지되는가. legacy tap `remote()`와 `network_output`이 같은 파생을 쓰는가(`logger/mod.rs:1321`), 복사 ring 기본이 창을 따르는가(`logger/mod.rs:1368`). 하한이 기존 의미(예약·Gap·`MarkerOverflow`·tap 손실 계수 등)를 깨는 곳이 없는가.
2. **예약:** 늘어난 창이 `plan().required_bytes`와 `start()` 예약에 빠짐없이 들어가는가(구독 4개·ring). `tc_015_network_output.rs` `the_default_window_charges_128_records_up_to_8_mib`의 20 MiB 산식과 64 slot 구성 비교가 맞는가. 골든 `l1_remote`가 바뀌지 않는 이유(slot 합이 두 하한보다 큼)가 맞는가.
3. **시험:** `the_default_window_accepts_128_records_of_64_kib`(raw 128·64 두 구성, 64 KiB raw 기록 1건 수신·무손실)가 변경 전에 실패하는가(개발 세션 확인: 상한 4 MiB·하한 1로 되돌리면 각각 실패). 빠진 경계(1 MiB 기록 → 8칸, `record_bytes` > 8 MiB, slot이 매우 많은 구성)가 있는가.
4. **하네스:** `limits()` 복사본이 빌더와 같은가(`limits_copy_charges_what_the_builder_derives`), 기본 칸 수 128·`WINDOW_BYTES` 8 MiB, TASK-053 S2 조건 재현(`--window-mib 4 --ack-window 64`) 설명이 맞는가.
5. **문서:** API §18.11·MS-013·CHANGELOG·README·client README 문구가 코드와 맞는가(특히 「128칸을 요청하라」 안내와 서버가 거절하는 조건, 예약 증가 크기).
6. **범위:** viewer(기본 4칸, 표시용)·`lan_probe`·`dot_probe` 예제(한도 직접 지정)를 바꾸지 않은 판단이 맞는가.

## 3. 범위 밖

- TASK-058 S2 확인 측정, TASK-053 S3 재측정·README 처리량 표. ACK RPC 겹쳐 보내기(기능 논의 안건).

## 4. 참고 명령

```sh
git diff 3f1009f..task-058 --stat
cargo +1.96.0 test -p dot-logger --all-features --locked --test tc_015_network_output
cargo +1.96.0 test -p dot-logger-client --all-features --locked --test tc_015_network
cargo +1.96.0 test -p dot-logger-throughput --locked
cargo +1.96.0 test --workspace --all-features --locked   # 개발 세션: 1.96.0·1.85.0 각 1070 Pass·5 ignored
```

처리량 실행은 하지 않아도 된다. 돌린다면 tmpfs에 3 s 이하(`--dir /dev/shm/rev105`, 끝나면 삭제) — `/data/db` 쓰기는 Human 승인 사항이다.
