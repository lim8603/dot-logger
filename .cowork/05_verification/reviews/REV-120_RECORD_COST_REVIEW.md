# REV-120 — 기록 비용 줄이기 독립 리뷰

| 항목 | 내용 |
|---|---|
| 일자 / 리뷰어 | 2026-12-25 / Antigravity (독립 리뷰 전용 세션 `98cdd0cb`, `orca_session_id:98cdd0cb-a5ef-42f0-aefe-4472b8b43958`) |
| 대상 | [요청서](REV-120_REQUEST.md), 브랜치 `feature/record-cost`, 기준 `git diff fbd357d9..98ed58d8` (최초 `74b4f7e9`, 1차 재확인 `50d32495..98ed58d8`, 코드 `0a91c9c0`·`aaa63b36`·`ec1fbc4a`·`96668455`), [retention.rs](../../../crates/dot-logger/src/storage/retention.rs), [writer.rs](../../../crates/dot-logger/src/storage/writer.rs), [routing/mod.rs](../../../crates/dot-logger/src/routing/mod.rs), [completion/mod.rs](../../../crates/dot-logger/src/completion/mod.rs), [host.rs](../../../crates/dot-logger/src/logger/host.rs), [hub.rs](../../../crates/dot-logger/src/adapters/remote/hub.rs), [server.rs](../../../crates/dot-logger/src/adapters/remote/server.rs), [types.rs](../../../crates/dot-logger/src/adapters/remote/types.rs), [vendor/mcap-0.26.0/src/write.rs](../../../vendor/mcap-0.26.0/src/write.rs), [EV-189](../verification_evidence.md#ev-189), [perf_runs/record-cost-2026-12-24/](../perf_runs/record-cost-2026-12-24/report.md), [interface_contract.md](../../03_design_artifacts/interface_contract.md), [CHANGELOG.md](../../../CHANGELOG.md) |
| 종합 판정 | 최초 Conditional (P1 0건, P2 7건, P3 5건) → **1차 재확인 Pass** (신규·잔여 0건) |
| 상태 | **Resolved** (2026-12-25, 1차 재확인 Pass) |

## 1. 요약정리

**P1 결함은 0건이다.** 코어 묶음 여유 공간 캐싱(`SegmentLog::write_batch`의 `room_left` 추적 및 회전·단독 `append` 리셋), 스레드 간 소형 기록 반환(`Returned`/`spares`/`reuse` 및 `TargetConsumer::release`의 non-blocking `try_lock`, 다중 출력 `Arc::get_mut` 보호, `drain_state` 회수), 완료 추적 `report_at`/`apply_dispatch` 단일 시각 공유, 원격 창 `front()` lease 만료 및 `discard_generations`/`purge` 보존식(L2/L3·`TapTally`), MCAP 31 B 메시지 헤더 단일 직렬화(`local-changes.patch` 원본 대비 `diff -ruN` 0바이트 일치), 골든 예산 14줄 산식(1바이트 오차 없음), RT 경로 격리·`unsafe` 0건, Linux 워크스페이스 시험 **1,128 Pass(실패 0)** 모두 안전하다.

다만 **① `joining_block(M) = 2J + M + 5`가 Tonic의 5 B 선행 `advance_mut`를 빠뜨려 `[frame(J+3), frame(J-1), frame(M+5)]` 시퀀스에서 블록이 2배 재할당되고 `send_share(M) = 5M + 20`을 초과하는 결함(`RV-489`, P2)**, **② 핵심 회귀 시험 3곳의 검증 공백(양보 시험 `size = 1` 미발동 `RV-490`, `room_left` 차감·회전 리셋 미검증 `RV-491`, `Returned` 짧은 레코드 비재사용 단언 및 다중 스레드·용량 경계 부재 `RV-492`)**, **③ 성능 보고서·원자료·스크립트 정합성 문제(기준선 `40만 건/s` 원자료 부재 및 `344 → 720` 집계 기준 혼용 `RV-493`, 측정 시간 `2~6 s`를 `2~5 s`로 축소 및 미보존 프로파일·`F1`/`Z` 바이너리 경계 `RV-494`, `sum.py`/`sumh.py` 실행 불가·`mk.sh` `pipefail` 누락·`run*.sh` tmpfs 정리 누락 `RV-495`)** 총 **P2 7건**과 **P3 5건**(`RV-496`~`RV-500`)을 지적한다.

| 확인 항목(요청서 §1) | 독립 결과 |
|---|---|
| §1.1 데이터 유실·보관 계약 | **핵심 안전, 시험 보강 필요(RV-491).** `write_batch` 안에서는 회전이 없으면 `closed`·`active`·`needed`·`count`·`old`가 불변이고 `charge` 차감 뒤 `left < free_needed()`·`open()`·단독 `append`마다 재조회해 계약 유지. `NeedRotation`·부분 실패·`poisoned` 안전. 단 `tc_005_retention.rs`가 `saturating_sub(1)` 오류와 회전 시 `room_left = None` 누락을 잡지 못함. |
| §1.2 스레드 간 기록 돌려주기 | **핵심 안전, 시험 보강 필요(RV-492, RV-498).** `Returned`는 `try_lock`(poison 복구 포함)으로 양쪽 모두 무대기, `Delivery` drop 순서(`_permit`→`shared`→`abandon`) 유지, 다중 출력 `Arc::get_mut` 보호, 구 세대 `retain_plan`·raw 입력 시 `spares.pop()`·유휴 턴/종료 `drain_state` 회수 안전, 골든 14줄 오차 0 B. 단 짧은 레코드 비재사용 단언 및 다중 스레드·용량 경계 시험 누락. |
| §1.3 네트워크(만료·계수·이어 붙이기) | **만료·계수·양보 위치 안전, `joining_block` 5 B 부족(RV-489, RV-490, RV-497).** `enqueue` 시점 `sub.state` 잠금 하 단조 `expires`로 `front()` 만료 정확, `discard_generations`+`purge` 보존식 일치, `CopyData` 64 KiB 양보·FIFO 순서 안전. 단 `joining_block(M)`에 `GRPC_PREFIX` 5 B가 부족해 `m == M` 최악 경계에서 2배 재할당·`send_share` 초과(퍼사드 `m <= M-5`로 비켜감). |
| §1.4 MCAP 바이트·패치 | **완전 통과.** `ChunkWriter::write_message`의 31 B 헤더가 기존 `write_record`와 바이트 단위 동등, `local-changes.patch`를 캐시된 crates.io `mcap-0.26.0.crate` `src/`에 `patch -p1 --fuzz=0` 적용 후 `diff -ruN` 0바이트 확인, `VENDORED.md` 일치. |
| §1.5 시험의 힘·CI 안정성 | **보완 필요(RV-489~492, RV-497).** `marker_wire_tests` 최악 오프셋(`J+3`) 누락, `ledger_tests` `size = 1` 양보 0회·5 s 타이머, `tc_005_retention` 차감/회전 미검증, `returned_tests` 단일 스레드·비재사용 단언 누락. |
| §1.6 숫자와 문구·스크립트 | **보완 필요(RV-493~496, RV-499~500).** 주요 포화·정속 수치는 `runs.jsonl`과 일치, 개인정보 노출 0건. 단 40만 건/s 원자료 부재, `344 → 720` 평균/중앙값 혼용, `2~6 s` vs `2~5 s`, `sum.py`/`sumh.py` 실행 실패, `mk.sh` `pipefail`·`run*.sh` tmpfs `trap` 누락, `interface_contract.md:1835` 구 시험 문구 잔존. |

## 2. 파일 변경표

| 구분 | 파일 | 내용 |
|---|---|---|
| 생성 | 이 리뷰 문서 | REV-120 독립 리뷰 판정 및 코어·원격·MCAP·골든·시험·원자료 감사 근거 |
| 수정 | [project_state.md](../../06_evolution/project_state.md) | 미처리 리뷰 및 코드리뷰 현황에 REV-120 Open 등록(세션 `98cdd0cb`) |
| 검토 | [retention.rs](../../../crates/dot-logger/src/storage/retention.rs), [writer.rs](../../../crates/dot-logger/src/storage/writer.rs), [routing/mod.rs](../../../crates/dot-logger/src/routing/mod.rs), [completion/mod.rs](../../../crates/dot-logger/src/completion/mod.rs), [host.rs](../../../crates/dot-logger/src/logger/host.rs), [returned_tests.rs](../../../crates/dot-logger/src/routing/returned_tests.rs), [tc_005_retention.rs](../../../crates/dot-logger/tests/tc_005_retention.rs), [tc_015_golden.rs](../../../crates/dot-logger/tests/tc_015_golden.rs) | `aaa63b36` 묶음 여유 확인, 소형 기록 반환/재사용, 단일 시각 완료 보고, 골든 14줄 검산 |
| 검토 | [hub.rs](../../../crates/dot-logger/src/adapters/remote/hub.rs), [server.rs](../../../crates/dot-logger/src/adapters/remote/server.rs), [types.rs](../../../crates/dot-logger/src/adapters/remote/types.rs), [ledger_tests.rs](../../../crates/dot-logger/src/adapters/remote/ledger_tests.rs), [marker_wire_tests.rs](../../../crates/dot-logger/src/adapters/remote/marker_wire_tests.rs) | `ec1fbc4a` `front()` lease 만료, `purge` 분리, `SubscribeEncoder` 이어 붙이기·`CopyData` 양보 |
| 검토 | [vendor/mcap-0.26.0/src/write.rs](../../../vendor/mcap-0.26.0/src/write.rs), [local-changes.patch](../../../vendor/mcap-0.26.0/local-changes.patch), [VENDORED.md](../../../vendor/mcap-0.26.0/VENDORED.md) | `0a91c9c0` 메시지 헤더 31 B 일괄 직렬화 및 원본 패치 재현 검증 |
| 검토 | [perf_runs/record-cost-2026-12-24/](../perf_runs/record-cost-2026-12-24/), [EV-189](../verification_evidence.md#ev-189), [interface_contract.md](../../03_design_artifacts/interface_contract.md), [CHANGELOG.md](../../../CHANGELOG.md) | `runs.jsonl` 44행 전수 대조, 스크립트·`prof.c` 위생 및 문서 정확성 |

## 3. 클래스(타입) 변경표

공개 API 시그니처 변경 없음(신규 타입·헬퍼는 모두 `pub(crate)` / `pub(super)` 이하).

| 소속 파일 | 타입·함수 | 변경 내용 |
|---|---|---|
| [vendor/mcap-0.26.0/src/write.rs](../../../vendor/mcap-0.26.0/src/write.rs) | `ChunkWriter::write_message`, `MESSAGE_HEADER_LEN` | `Message` 헤더 31 B(op 1 + len 8 + header 22)를 스택 배열 1회 `write_all`로 직렬화 |
| [storage/retention.rs](../../../crates/dot-logger/src/storage/retention.rs) | `SegmentLog::room_left`, `append_inner`, `write_batch` | 묶음·파일 단위 여유 공간 추정(`room_left`) 유지 및 `charge` 차감, 회전·단독 `append` 시 `None` 리셋, 같은 revision `WriterBudget` 복제 생략 |
| [routing/mod.rs](../../../crates/dot-logger/src/routing/mod.rs) | `Returned<'owner>`(신규), `Dispatcher::spares`, `TargetConsumer::release`, `reuse`, `Delivery::belongs_to`·`report_at` | 완료된 소형 기록 `Arc<SharedPayload>`를 `try_lock`으로 dispatcher에 돌려주어 동일 크기 버퍼 재사용·할당 스레드 해제 |
| [completion/mod.rs](../../../crates/dot-logger/src/completion/mod.rs) | `Completion::report_at`, `apply_dispatch`, `Publication::now` | 배치 완료 보고·디스패치 반영 시 `Instant::now()` 1회 공유 |
| [adapters/remote/hub.rs](../../../crates/dot-logger/src/adapters/remote/hub.rs) | `Subscription::expire`, `Subscription::purge` | `expire`가 `records.front()`만 검사, 세대 제거를 `purge`로 분리 |
| [adapters/remote/server.rs](../../../crates/dot-logger/src/adapters/remote/server.rs) | `join_limit`, `joining_block`, `CopyData` (`YIELD_BYTES`), `SubscriptionStream` | 준비된 프레임 `join_limit(M)`까지 이어 붙이기, `SubscriptionStream::BURST_FRAMES` 제거 후 `CopyData` 64 KiB 단위 양보 |

## 4. 리뷰 포인트

| ID | 중요도 | 위치·계약 | 문제 | 처리 제안 | 처리담당 판정 | 상태 |
|---|---|---|---|---|---|---|
| RV-489 | P2 | [server.rs:427-435](../../../crates/dot-logger/src/adapters/remote/server.rs#L427-L435), [marker_wire_tests.rs:277-327, 422-486](../../../crates/dot-logger/src/adapters/remote/marker_wire_tests.rs#L277-L327), [types.rs:97-101](../../../crates/dot-logger/src/adapters/remote/types.rs#L97-L101), [interface_contract.md:1831](../../03_design_artifacts/interface_contract.md#L1831) | `tonic::codec::encode::encode_item`이 `buf.reserve(5)` + `advance_mut(5)` 뒤 `dst.reserve(m)`을 호출하므로, 연속 준비 프레임 `[frame(J+3), frame(J-1), frame(M+5)]`에서 `offset = J+3`, `len = J+4`가 되어 `offset + len + M = 2J + M + 7 > 2J + M + 5 = joining_block(M)`이고 `offset >= len`도 거짓이다. 그 결과 `BytesMut`가 `4J + 2M + 10`으로 2배 재할당되어 `send_share(M) = 5M + 20`을 초과한다(`M = 32,768`에서 ~194 KiB > 163,860 B; 퍼사드는 `m <= M-5`로 비켜감). 무성장 시험은 `Frame::heartbeat(1)`(`offset = 11`)만 검사해 이를 놓쳤다 | `joining_block(M)`을 `2 * J + M + 2 * GRPC_PREFIX`(`2J + M + 10`, +5 B)로 늘리고(`send_share`·골든 불변), `marker_wire_tests.rs`에 `[frame(J+3), frame(J-1), frame(M+5)]` 경계를 추가하며 `types.rs`·`interface_contract.md:1831` 수식을 동기화한다 | 수용 | Resolved |
| RV-490 | P2 | [ledger_tests.rs:1391-1431](../../../crates/dot-logger/src/adapters/remote/ledger_tests.rs#L1391-L1431) | `a_body_with_a_backlog_yields_every_few_pieces`의 `size = 1`이 `records = 400` 상한 때문에 총 ~32~34 KiB(`< YIELD_BYTES` 64 KiB)만 전송해 양보가 0회 일어나고 `yields >= 1` 단언도 없다. `:1422` 상한식 `YIELD_BYTES + join_limit(max) + max`에도 `GRPC_PREFIX`(5 B)가 누락됨 | 모든 `size`에서 총 바이트가 `2 * YIELD_BYTES` 이상이 되도록 레코드 수를 계산하고 `yields >= 1`과 `GRPC_PREFIX` 포함 상한을 단언한다 | 수용 | Resolved |
| RV-491 | P2 | [tc_005_retention.rs:1086-1149](../../../crates/dot-logger/tests/tc_005_retention.rs#L1086-L1149) | `a_batch_reads_the_free_space_once_until_its_own_bytes_could_matter`가 `(u64::MAX, 1), (needed, 3), (u64::MAX, 1)`만 검사해 `retention.rs:763`이 `saturating_sub(1)`로 깨지거나 `retention.rs:596`(`open` 내 `room_left = None`)이 삭제돼도 통과한다 | `free = needed + charge` 경계 차감 케이스, `write_batch` 도중 회전 뒤 재프로브 검증, 단독 `log.append`의 `free_probes` +1 직접 단언을 추가한다 | 수용 | Resolved |
| RV-492 | P2 | [returned_tests.rs:112-116](../../../crates/dot-logger/src/routing/returned_tests.rs#L112-L116) 및 파일 전반 | ① `:112-116` 짧은 레코드(3 B)가 6 B 버퍼를 재사용하지 않는 블록에 `live_records == 1`과 포인터 비동일성 단언 누락. ② `Returned` 시험이 단일 스레드뿐이며 `Returned::capacity(1) == 0`·`> 2048` 클램프(`1024`)·포화 즉시 drop 및 dispatcher↔IO 스레드 동시 반납·재사용 시험 부재 | `:112-116`에 `live_records == 1` 및 포인터 비동일성 단언을 추가하고, 용량 경계·포화 및 2스레드 반납·재사용 회귀 시험을 보강한다 | 부분 수용 | Resolved |
| RV-493 | P2 | [record-cost/report.md:5, 30-33](../perf_runs/record-cost-2026-12-24/report.md#L5), [EV-189](../verification_evidence.md#ev-189), [project_state.md:143](../../06_evolution/project_state.md#L143) | ① 「거절이 거의 없는 최고 속도 **40만** → 180만 건/s」의 이전 40만 행이 `runs.jsonl` 44행에 없다(`Z*-before`는 모두 `2,500,000/s` 포화 실행). ② 4 KiB 네트워크 `344 → 720 MB/s`가 기준을 섞었다(전 `n=3`: 평균 `343.41`, 중앙값 `344.52`; 후 `n=3`: 평균 `719.91`, 중앙값 `723.94`). 표에 표본 수(`n=1` vs `n=3`)와 범위 누락 | 40만 건/s 원자료 행을 추가하거나 「원자료 미보존(이전 측정치)」으로 분리 표기하고, 전 지표를 단일 기준(평균 `343 → 720` 또는 중앙값 `345 → 724`)으로 통일해 `n`과 범위를 병기하며 `project_state.md:143`도 맞춘다 | 수용 | Resolved |
| RV-494 | P2 | [record-cost/report.md:9, 15-25, 38](../perf_runs/record-cost-2026-12-24/report.md#L9), [EV-189](../verification_evidence.md#ev-189), [runs.jsonl](../perf_runs/record-cost-2026-12-24/runs.jsonl) | ① `runs.jsonl`의 `seconds`는 `[2, 3, 5, 6]`(`n-before-301-*` 4건이 `6 s`, `n-Z-301-*`는 `5 s`)인데 보고서·EV-189는 `2~5 s`로 축소 표기했고 시각·순번이 없어 「번갈아 잼」 검증 불가. ② 원인 비중 표(`59%·61%·42%` 등), `statfs 1.1 µs / ext4 같음`, `CRC 16% / 1~4%`, `문턱 32 KiB +12%`, `129 MB 바이트 동일` 원자료와 `F1`/`Z` 차이·바이너리 해시 미보존(기준 커밋도 보고서 `1c4537b7` vs 요청서 `fbd357d9`) | 측정 시간을 `2~6 s`(before 301 MB/s 6 s vs after 5 s)로 정정하고, `F1`/`Z` 구분·바이너리 해시 미보관·미커밋 프로파일/보조 수치의 「당시 관찰값(원자료 미보존)」 경계를 명시한다 | 수용 | Resolved |
| RV-495 | P2 | [sum.py](../perf_runs/record-cost-2026-12-24/sum.py), [sumh.py](../perf_runs/record-cost-2026-12-24/sumh.py), [mk.sh:3-6](../perf_runs/record-cost-2026-12-24/mk.sh#L3-L6), [run.sh:4-7](../perf_runs/record-cost-2026-12-24/run.sh#L4-L7), [runh.sh:4-7](../perf_runs/record-cost-2026-12-24/runh.sh#L4-L7) | ① `sum.py`·`sumh.py`는 하네스 개별 JSON 전용이라 커밋된 `runs.jsonl`에 실행 시 `JSONDecodeError`/`KeyError: 'rt'` 실패. ② `mk.sh:5`에 `pipefail`이 없어 `cargo build \| grep` 실패 시 이전 바이너리를 복사할 수 있음. ③ `run.sh`/`runh.sh`에 `mktemp -d /dev/shm/...` 정리 `trap` 누락 | 스크립트 용도(하네스 개별 JSON/원본 `.prof`용) 안내 또는 `runs.jsonl` 집계 분리를 추가하고, `mk.sh`에 `set -euo pipefail`, `run.sh`/`runh.sh`에 `EXIT` `trap`을 추가한다 | 수용 | Resolved |
| RV-496 | P3 | [interface_contract.md:1831, 1835](../../03_design_artifacts/interface_contract.md#L1831), [CHANGELOG.md:230-239](../../../CHANGELOG.md#L230-L239), [record-cost/report.md:33](../perf_runs/record-cost-2026-12-24/report.md#L33) | ① `interface_contract.md:1835`에 구 시험 문구("준비된 frame 4개를 하나씩 넘김") 잔존 및 `:1831`에 `CopyData` `YIELD_BYTES = 64 KiB` 미언급. ② `CHANGELOG.md:230-239`의 `40 to 120 bytes more`·`once per batch`·`joins records`에 조건(출력 수/플랫폼, 회전·잔여 부족 재확인, `join_limit`) 축약. ③ `report.md:33` 정속 8만 건/s의 `dot-logger-netw` CPU `0.090 → 0.117코어` 미언급 | `interface_contract.md:1835` 구 문구를 현 시험으로 갱신하고, `CHANGELOG`·`report.md` 조건을 짧게 보강한다 | 수용 | Resolved |
| RV-497 | P3 | [ledger_tests.rs:1403, 1426, 1447-1464](../../../crates/dot-logger/src/adapters/remote/ledger_tests.rs#L1403) | ① `Duration::from_secs(5)` 타이머가 극단적 CI 정지 시 wake되어 `given >= YIELD_BYTES`가 흔들릴 수 있음. ② `hub.rs:368-375` `front()` 전용 만료 변경에 대해 `discard_generations`와 만료 경계가 겹치는 직접 회귀 시험 미추가 | 테스트 타임아웃을 `60 s` 이상으로 늘리고 `discard_generations`+만료 경계 시험 1건 보강을 권장한다 | 수용 | Resolved |
| RV-498 | P3 | [routing/mod.rs:1550-1553](../../../crates/dot-logger/src/routing/mod.rs#L1550-L1553) | `#[cfg(test)] let reusable = !observer_only;`로 테스트에서만 프로덕션(`true`)과 다른 `reuse` 우회 분기를 탐 | `reuse` 안에서 `#[cfg(test)]` 필드(`born`, `observer_only`)를 갱신해 프로덕션과 동일 경로를 타도록 통일 권장 | 수용 | Resolved |
| RV-499 | P3 | [perf_runs/record-cost-2026-12-24/](../perf_runs/record-cost-2026-12-24/) (`*.sh`, `sym.py`, `conv.py`) | 측정 PC 전용 경로(`/data/build/cost1`, `~/src/dot-logger`) 하드코딩, `runh.sh:2` 주석 오기(`256 B` 복붙), `sym.py` `[bin]` 필수 접근·`ZeroDivisionError`, `conv.py` append 무가드 | 측정 PC 경로 명시, `runh.sh:2` 주석 정정, 0 나눗셈·인자 검증 보강 | 수용 | Resolved |
| RV-500 | P3 | [prof.c:22-47](../perf_runs/record-cost-2026-12-24/prof.c#L22-L47) | `mmap == MAP_FAILED`·`fopen`·`open`·`malloc` 반환값 미검사, `strcat` 버퍼 길이 미검사, x86-64 Linux 전용·일회성 연구용 샘플러 표기 누락 | 일회성 x86-64 Linux 연구용 샘플러임을 주석에 밝히고 반환값 검사를 보강한다 | 수용 | Resolved |

### RV-489 — `joining_block(M)` 산식 5 B 부족으로 인한 블록 2배 재할당·`send_share` 초과 및 최악 경계 시험 누락

**[리뷰어]** `tonic-0.13.1/src/codec/encode.rs:146-171`과 `bytes-1.12.1/src/bytes_mut.rs:703-753` 직접 대조:
1. `encode_item`은 한 번에 `5 + m`을 예약하지 않고 `buf.reserve(5)` → `advance_mut(5)` → `SubscribeEncoder::encode`의 `dst.reserve(m)` 순으로 호출한다.
2. 연속 준비 프레임 `[frame(J + 3), frame(J - 1), frame(M + 5)]`(세 번째는 `encoded_len() == M`)에서 첫 조각(`J + 3 >= J`) 전송 후 `offset = J + 3`이 되고, 두 번째(`J - 1`) 뒤 세 번째 진입 시 `advance_mut(5)`로 `len = J + 4`가 된다.
3. 이어 `dst.reserve(M)` 시 ① `offset + len + M = 2J + M + 7 > 2J + M + 5 = joining_block(M)`(2 B 부족), ② `offset >= len`(`J + 3 >= J + 4`)도 거짓이라 `BytesMut`가 `4J + 2M + 10`으로 2배 재할당되어 `M = 32,768`에서 ~194 KiB > `send_share(32,768) = 163,860 B`가 된다(퍼사드 경로는 `m <= M - 5`로 비켜가 P1이 아닌 P2 판정).
4. [marker_wire_tests.rs:277-327](../../../crates/dot-logger/src/adapters/remote/marker_wire_tests.rs#L277-L327)은 첫 조각을 `Frame::heartbeat(1)`(`offset = 11`)로만 두어 이 경계를 놓쳤다.
5. `joining_block(M)`을 `2 * J + M + 2 * GRPC_PREFIX`(`2J + M + 10`, +5 B)로 늘리면 총 상한 `3(M + 5) + 4J + 5 + 1 KiB <= 5M - 1004 < 5M + 20`이므로 `send_share(M)`과 골든 수치를 바꾸지 않고 전 범위 무성장이 보장된다.

**[처리담당]** 수용. 시험을 먼저 고쳐 재현했다(M = 2,048, 첫 조각 514 B에서 최고 8,306 B > 6,149 B). `joining_block`을 `2J + M + 2 × 5`로 바꿨다. 새 시험 `no_first_piece_makes_the_encoders_block_grow`가 첫 조각을 heartbeat와 J ~ J + 6 B로 바꿔 가며 M 네 가지에서 확인하고, 머리 5 B를 하나로 되돌리면 실패한다. `types.rs`와 계약 1831행의 식도 맞췄다. `send_share`와 골든은 그대로다.

### RV-490 — `ledger_tests.rs` 양보 시험 `size = 1` 미발동 및 상한식 `GRPC_PREFIX` 누락

**[리뷰어]** [ledger_tests.rs:1391-1431](../../../crates/dot-logger/src/adapters/remote/ledger_tests.rs#L1391-L1431)에서 `size = 1`은 `records = 400`으로 총 전송량 ~32~34 KiB(`< YIELD_BYTES = 64 KiB`)라 `CopyData` 양보가 0회 실행되고 `yields >= 1` 단언도 없다. `:1422` 상한식 `YIELD_BYTES + join_limit(max) + max`에도 `GRPC_PREFIX`(5 B)가 빠졌다.

**[처리담당]** 수용. 모든 크기에서 두 번 이상 나눠 보내도록 기록 수를 계산하고, 양보가 한 번 이상 일어났는지 단언한다. 상한식에 머리 5 B를 더했다.

### RV-491 — `tc_005_retention.rs` 묶음 확인 시험의 `charge` 차감·회전 리셋 미검증

**[리뷰어]** [tc_005_retention.rs:1086-1149](../../../crates/dot-logger/tests/tc_005_retention.rs#L1086-L1149)은 `free = needed + charge` 경계 차감과 `write_batch` 도중 세그먼트 회전 후 `open()`의 `room_left = None` 리셋을 검증하지 않아 두 로직이 깨져도 통과한다.

**[처리담당]** 수용. 묶음 시험을 `needed + 2 × charge`와 1 B 모자란 값, `needed + charge - 1`까지 넓히고 단독 `append`의 조회 1회를 직접 단언한다. 묶음 도중 회전은 새 시험 `a_batch_reads_the_free_space_again_in_a_new_file`이 고정한다. 차감을 1 B로 바꾸거나 새 파일의 비우기를 지우면 각각 실패한다.

### RV-492 — `returned_tests.rs` 짧은 레코드 비재사용 단언 및 다중 스레드·용량 경계 시험 누락

**[리뷰어]** [returned_tests.rs:112-116](../../../crates/dot-logger/src/routing/returned_tests.rs#L112-L116)의 짧은 레코드(3 B) 블록에 `live_records == 1`과 직전 6 B 버퍼 포인터 비동일성 단언이 빠졌고, `Returned::capacity(1) == 0`·`> 2048` 클램프·포화 즉시 drop 및 2스레드 동시 반납·재사용 시험이 없다.

**[처리담당]** 부분 수용. 짧은 기록 뒤 살아 있는 기록이 1개임을 단언하고, 용량 경계(0·1·2·2,047·2,048·2^20)와 가득 찬 목록, 두 스레드가 2만 건을 돌리는 시험을 더했다. **포인터가 달라야 한다는 단언은 넣지 않았다:** 6 B 버퍼를 해제한 자리를 할당기가 3 B에 다시 줄 수 있어 올바른 코드에서도 실패한다. 기록 수와 내용으로 고정했고, 다른 크기를 버리지 않게 만든 변이는 실패한다.

### RV-493 — 기준선 「40만 건/s」 원자료 부재 및 4 KiB 네트워크 「344 → 720 MB/s」 집계 기준 혼용

**[리뷰어]** `runs.jsonl` 44행 전수 검산 결과:
- 256 B 파일 before 행은 `Z1..Z3-before`(`rate_per_s = 2,500,000` 포화 실행)뿐이며 비포화 「40만 건/s」 행이 없다.
- `n-before-4K-1..3`(n=3): `[336.63, 344.52, 349.08]` → 평균 `343.41`, 중앙값 `344.52`. `n-Z-4K-1..3`(n=3): `[709.60, 723.94, 726.19]` → 평균 `719.91`, 중앙값 `723.94`. 전은 중앙값 버림(`344`), 후는 평균 반올림(`720`)이 섞였고 표에 `n`과 범위가 빠졌다.

**[처리담당]** 수용. 같은 방법으로 만든 두 바이너리로 전부 다시 쟀다. 전 40만 건/s를 포함한 48회 원자료가 있고, 표는 `measure.py table`이 평균·최소·최대·n으로 계산한다. EV-189와 `project_state.md`도 그 값으로 바꿨다.

### RV-494 — 측정 시간 `2~6 s` 축소 표기 및 미보존 프로파일·`F1`/`Z` 바이너리 경계

**[리뷰어]** `runs.jsonl`의 `conditions.seconds` 집합은 `[2, 3, 5, 6]`(`n-before-301-*` 4건이 `6 s`, `n-Z-301-*`는 `5 s`)이나 보고서·EV-189는 `2~5 s`로 적었고, 타임스탬프·순번이 없어 「번갈아 잼」 확인이 불가하다. 원인 비중 표·`ext4` 비교·`CRC`·`문턱 32 KiB`·`129 MB` 비교 원자료와 `F1`/`Z` 차이·바이너리 해시도 미보존이다.

**[처리담당]** 수용. 새 원자료에 순번·시작 시각·바이너리 해시·조건이 있다. 원인 비중의 근거로 전후 프로파일 원문(`profiles.txt`)을 남겼다. 다시 재지 않은 보조 수치는 「당시 관찰값(원자료를 남기지 않음)」으로 옮겨 판정에서 뺐다. 기준 커밋 표기도 통일했다.

### RV-495 — `sum.py`/`sumh.py` 실행 불가 및 `mk.sh` `pipefail`·`run*.sh` tmpfs 정리 누락

**[리뷰어]** `sum.py`·`sumh.py`를 커밋된 `runs.jsonl`에 실행하면 `JSONDecodeError`, 단일 행에는 `KeyError: 'rt'`로 실패한다. `mk.sh:5`는 `pipefail` 누락으로 빌드 실패 시 이전 바이너리를 복사할 수 있고, `run.sh`/`runh.sh`는 `/dev/shm/cost1.XXXX` 정리 `trap`이 없다.

**[처리담당]** 수용. 실행·집계 스크립트 6개를 `measure.py` 하나로 합쳤다. 저장한 `runs.jsonl`을 그대로 읽고, tmpfs 폴더는 오류가 나도 지운다. `mk.sh`는 `set -euo pipefail`과 정리 `trap`을 쓰고 커밋을 받아 빌드한다.

### RV-496 — `interface_contract.md:1835` 구 시험 문구 잔존 및 `CHANGELOG`·`report.md` 문구 정밀도

**[리뷰어]** [interface_contract.md:1835](../../03_design_artifacts/interface_contract.md#L1835)의 구 표현("준비된 frame 4개를 하나씩 넘김") 갱신, `:1831` `YIELD_BYTES = 64 KiB` 언급, `CHANGELOG.md:230-239` 조건 보강, `report.md:33` 정속 8만 건/s의 `dot-logger-netw` CPU(`0.090 → 0.117코어`) 병기를 제안한다.

**[처리담당]** 수용. 계약 1835행의 시험 문구와 1831행의 64 KiB 양보, CHANGELOG의 재확인 조건·묶음 상한·필요 메모리, 보고서의 네트워크 스레드 증가를 적었다.

### RV-497 — `ledger_tests.rs` 5초 타이머 플래키 가능성 및 `hub.rs` `expire` 경계 시험 보강

**[리뷰어]** [ledger_tests.rs:1403](../../../crates/dot-logger/src/adapters/remote/ledger_tests.rs#L1403)의 `5 s` 타이머 확대 및 `discard_generations`와 만료 경계 직접 회귀 시험 1건 보강을 권장한다.

**[처리담당]** 수용. 타이머를 600 s로 늘리고, lease가 끝난 뒤 버리는 경우 각 사본을 한 번만 세는 시험을 더했다.

### RV-498 — `routing/mod.rs` `#[cfg(test)]` 전용 `reusable` 우회 분기

**[리뷰어]** [routing/mod.rs:1550-1553](../../../crates/dot-logger/src/routing/mod.rs#L1550-L1553)의 테스트 전용 우회 대신 `reuse` 안에서 `#[cfg(test)]` 필드를 갱신해 프로덕션과 동일 경로를 타도록 통일할 것을 권장한다.

**[처리담당]** 수용. 시험 전용 우회를 없앴다. 다시 쓴 기록의 시험용 필드만 갱신하므로 시험과 제품이 같은 길을 탄다.

### RV-499 — `perf_runs/record-cost-2026-12-24/` 스크립트 경로·주석·입력 검증

**[리뷰어]** 측정 PC 하드코딩 경로 명시, `runh.sh:2` 주석(`256 B` → `h6`) 정정, `sym.py`·`nrun.sh` 0 나눗셈 및 `conv.py` append 가드 보강을 제안한다.

**[처리담당]** 수용. 고정 경로를 없애고, `sym.py`는 인자와 빈 표본을 검사하며 표본 파일을 직접 읽는다(`conv.py` 삭제). `runh.sh`는 없앴다.

### RV-500 — `prof.c` 반환값 검사 누락 및 x86-64 Linux 전용 표기

**[리뷰어]** [prof.c:22-47](../perf_runs/record-cost-2026-12-24/prof.c#L22-L47)의 `MAP_FAILED`·`fopen`·`open`·`malloc` 검사와 x86-64 Linux 일회성 연구용 샘플러 주석 명시를 제안한다.

**[처리담당]** 수용. x86-64 Linux 연구용임과 사용법을 적고 `malloc`·`fopen`·`open`·`ftruncate`·`mmap` 실패와 이름 길이를 검사한다.

## 5. 독립 검증 근거 및 미실행 경계

- **실행·통과한 검증 (`74b4f7e9`, Linux `7.0.0-44-realtime`, 2026-12-25 00:19~01:05 KST):**
  - `flock /tmp/dot-logger-measure.lock` 안에서 `cargo fmt --check` — exit 0.
  - `cargo clippy --all-targets --all-features -- -D warnings` — exit 0.
  - `cargo test --workspace --all-features` — **1,128 passed, 0 failed, 5 ignored** (1분 36초, doc-tests 포함).
  - `vendor/mcap-0.26.0/local-changes.patch`: 캐시된 crates.io `mcap-0.26.0.crate` `src/`에 `patch -p1 --fuzz=0` 적용 후 `diff -ruN` 차이 0바이트 확인.
  - 정적·원자료 전수 대조: `routing/mod.rs`·`completion/mod.rs`·`storage/retention.rs`·`adapters/remote/{hub,server,types}.rs` + `tonic-0.13.1`/`bytes-1.12.1` 코드 대조, `tc_015_golden.rs` 14줄 Python 산술 검산(오차 0 B), `runs.jsonl` 44행 Python 전수 검산, `sum.py`/`sumh.py` 실행 실패 재현, 위생 검사(개인정보·홈 경로 0건).
- **미실행(미확인) 검증:** Windows(`windows-2025`)·macOS(`macos-15`) 실제 빌드·시험(Apple `MUTEX_BYTES = 64` 실측 포함), Miri 실행, SSD 및 장시간 성능 재측정, `prof.c` 컴파일·실행(`/data/db` 미접근, 제품 코드 미수정).

## 6. 1차 재확인 (2026-12-25)

- **검토 범위:** `git diff 50d32495..98ed58d8` (25개 파일, 코드·시험 `96668455`, 48회 재측정·스크립트·문서 `707a16e5`·`98ed58d8`).
- **항목별 확인 (`RV-489`~`RV-500`):**
  - **RV-489 (`96668455`):** [server.rs:436](../../../crates/dot-logger/src/adapters/remote/server.rs#L436) `joining_block`을 `2 * GRPC_PREFIX`(`2J + M + 10`)로 수정하고 [types.rs:100-101](../../../crates/dot-logger/src/adapters/remote/types.rs#L100-L101)·[interface_contract.md:1831](../../03_design_artifacts/interface_contract.md#L1831) 수식을 동기화(`send_share`·골든 불변), [marker_wire_tests.rs:283](../../../crates/dot-logger/src/adapters/remote/marker_wire_tests.rs#L283) `no_first_piece_makes_the_encoders_block_grow`가 heartbeat + `limit + 0..=6` 첫 조각 × `frame(limit - 1)` × `frame(max + 5)`를 4개 `max`에서 검증함을 확인 — **Resolved**.
  - **RV-490 (`96668455`):** [ledger_tests.rs:1392, 1424, 1434](../../../crates/dot-logger/src/adapters/remote/ledger_tests.rs#L1392) 레코드 수 `2 * YIELD_BYTES / (size + 50) + 2`, `yields >= 1` 단언, 상한식 `+ 5` 보정 확인 — **Resolved**.
  - **RV-491 (`96668455`):** [tc_005_retention.rs:1147-1189](../../../crates/dot-logger/tests/tc_005_retention.rs#L1147) `needed + 2*charge`/`-1`/`needed + charge - 1`/`needed` 경계, 단독 `append` `free_probes` +1 단언, 새 시험 `a_batch_reads_the_free_space_again_in_a_new_file` 통과 확인 — **Resolved**.
  - **RV-492 (`96668455`, 부분 수용):** [returned_tests.rs:114](../../../crates/dot-logger/src/routing/returned_tests.rs#L114) `live_records == 1` 단언 추가(포인터 비동일성은 해제 직후 할당기 재사용 오탐 가능으로 제외한 판단 타당), `a_full_list_frees_the_rest_at_once`(용량 6개 경계·포화 즉시 drop)와 `records_go_round_between_two_threads_unmixed`(2스레드 20,000건·Miri 60건·`drain_state().live == 0`) 통과 확인 — **Resolved**.
  - **RV-493·494 (`707a16e5`·`98ed58d8`):** 전후 8개 조건 × 3회 = 48회 재측정(`runs.jsonl` 48행, `seq 1..48`, `started`, `seconds: [2, 3, 5]`, 전 `fbd357d9` `9a99e6b96ce218f1` vs 후 `96668455` `8dc891909de00454` 교대 실행), `profiles.txt`(288줄) 수록, 미보존 보조 수치를 「당시 관찰값(원자료를 남기지 않음)」으로 분리, `measure.py table` 실행 결과와 [report.md](../perf_runs/record-cost-2026-12-24/report.md)·[EV-189](../verification_evidence.md#ev-189)·[project_state.md](../../06_evolution/project_state.md) 수치 일치 확인 — **Resolved**.
  - **RV-495·499·500 (`707a16e5`):** 실행·집계 스크립트 6개를 [measure.py](../perf_runs/record-cost-2026-12-24/measure.py)(`TemporaryDirectory` 자동 정리, `measure.py table` 직접 실행 통과)로 통합, [mk.sh](../perf_runs/record-cost-2026-12-24/mk.sh) `set -euo pipefail`·`trap`·문자열 기반 치환, [sym.py](../perf_runs/record-cost-2026-12-24/sym.py) 인자·빈 표본 검사, [prof.c](../perf_runs/record-cost-2026-12-24/prof.c) x86-64 Linux 연구용 주석 및 `malloc`/`fopen`/`open`/`ftruncate`/`mmap`/길이 검사 보강 확인 — **Resolved**.
  - **RV-496·497·498 (`96668455`·`707a16e5`):** [interface_contract.md:1831, 1835](../../03_design_artifacts/interface_contract.md#L1831) `YIELD_BYTES`·현 시험 문구 갱신, [CHANGELOG.md:230-243](../../../CHANGELOG.md#L230-L243) 조건 보강, `report.md` `netw` CPU(`1.1 → 1.4 µs`) 병기, `ledger_tests.rs` `600 s` 타이머 및 `discarding_after_the_lease_ran_out_counts_each_copy_once` 통과, [routing/mod.rs:1550-1557](../../../crates/dot-logger/src/routing/mod.rs#L1550-L1557) 테스트 전용 우회 제거 및 `born`/`observer_only` 갱신 확인 — **Resolved**.
- **실행한 검증 (`98ed58d8`, 2026-12-25 01:10~01:14 KST):**
  - `flock /tmp/dot-logger-measure.lock` 안에서 `cargo fmt --check`, `cargo clippy --all-targets --all-features -- -D warnings`, `cargo test --workspace --all-features` — **1,132 passed, 0 failed, 5 ignored** (1분 22초).
  - `python3 .cowork/05_verification/perf_runs/record-cost-2026-12-24/measure.py table` 실행 및 `runs.jsonl` 48행·`sym.py` 인자 검사 확인.
- **미실행 검증:** Windows(`windows-2025`)·macOS(`macos-15`, Apple 골든 실측 포함) CI, Miri, SSD 및 장시간 성능 측정, `prof.c` 컴파일·실행(`/data/db` 미접근).
- **1차 재확인 판정:** **Pass** (신규·잔여 P1 0건, P2 0건, P3 0건). 상태를 `Resolved`로 전환.
