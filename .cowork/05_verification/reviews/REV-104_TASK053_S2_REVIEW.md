# REV-104 — TASK-053 S2 측정 실행·하네스 `--window-mib`·`RunDir` 정리 독립 리뷰

| 항목 | 내용 |
|---|---|
| 일자 / 리뷰어 | 2026-12-20 / Antigravity (독립 리뷰 전용 세션 `abfe6932`, `orca_session_id:abfe6932-9c4d-46bb-9999-dc759c530188`) |
| 대상 | [요청서](REV-104_REQUEST.md), 브랜치 `task-053`의 `0ac1672..d22d066`, [TASK-053](../../04_implementation/tasks/TASK-053.md) 「S2 계획안」·「S2 실행 기록」·「S2 결과」, [TASK-058](../../04_implementation/tasks/TASK-058.md), 원자료 `.cowork/05_verification/perf_runs/task053-s2-2026-12-19/`, 하네스 `tests/throughput`(`--window-mib`), `RunDir` 정리(`crates/dot-logger/examples/support/perf/mod.rs`·`crates/dot-logger/tests/tc_012_performance.rs`) |
| 종합 판정 | 최초 **Conditional** (P1 0건, P2 4건, P3 1건). 1차 재확인 **Pass** — 신규·잔여 P1 0건, P2 0건, P3 0건 (§5) |
| 상태 | **Closed** (2026-12-20) — RV-418~422 조치 확인(1차 재확인 Pass, `c06124e`·`901d49e`), 브랜치 CI `50546171058`(`b8820b5`) 19/19로 위임 수락 |

## 1. 요약정리

`0ac1672..d22d066` 범위의 코드·시험(`--window-mib` 기본 무변화 경로, `RunDir::drop`의 `load-NNN` 정리와 재현 시험)과 S2 원자료 자체의 건전성(13개 탐색 칸 모두 `--max-rate` 상한 아래에서 무손실·손실 양측 경계 확보, 구독자 실행 **109회 전체**에서 `accepted - unique == logger_loss == gap` 및 `cut == 0`·`finalized == true`, `/data/db` 쓰기 `172.89 GB` 일치, JSONL 내 비밀/개인정보 0건)은 탄탄하다. 제품 코드(`crates/dot-logger/src/`) 변경은 0건이다.

다만 Pass를 막는 **P2 4건·P3 1건**이 확인되었다:
- **RV-418 (P2):** [TASK-053.md](../../04_implementation/tasks/TASK-053.md) 「S2 결과」에 원자료 없는 수치(`창 128에서 64 B 2.04배`), `h6 k=4.125` 누락 건수 오기(실제 **22건·7 Gap**, 문서 `1건`), ① 표 조건 생략(`1 MiB`은 창 **4**, `64 B`는 구독 바이트·링 **1 MiB**), 파일 수(`4개`→**7개**)·구독자 실행 수(`105회`→**109회**) 등 다수 불일치가 있다.
- **RV-419 (P2):** [run.rs](../../../tests/throughput/src/run.rs#L121-L131)가 `--window-mib` 미지정 시 `window_bytes`를 실제 파생 한도(`limits(&schedule, None).subscription_bytes`) 대신 상수 `WINDOW_BYTES`(4 MiB)로 고정해 `size:8388608`(8 MiB)을 `--ack-window` 없이도 거짓 거절(실행 재현 확인)하고, `size:64`(파생 1 MiB)의 과대 `--ack-window` 사전 검증을 놓친다.
- **RV-420 (P2):** [TASK-053.md:97](../../04_implementation/tasks/TASK-053.md#L97) 원인 분석이 `transport.rs:1134-1139`만 인용해 핵심 기전인 ① `host.rs:796` `idle_wait = 1 ms`(`NetworkParks = 924~928/s` ≈ `AckRequests = 927~981/s`)와 `transport.rs:1149-1155` `(Some(deadline), _)`의 `in_flight` 미폴링 결합(2버스트 ≈ 2.16 ms 창 점유) ② `transport.rs:542, 1301`의 `batch == window` 조건을 누락했고, [TASK-053.md:93](../../04_implementation/tasks/TASK-053.md#L93)은 ADR-017/MS-013 §5.1(observer는 원본 guard 미보유)과 어긋나게 64 KiB `file-net` RT 거절을 「파일·네트워크 양쪽 반납 대기」로 서술했다.
- **RV-421 (P2):** H6 예비 판정([TASK-053.md:81](../../04_implementation/tasks/TASK-053.md#L81))이 MS-013 §2.3·§8.2(RV-244)가 요구한 포화 B/s(−4.88%)·기울기(−7.30%)를 빠뜨렸고, 0.8P 84.3% Gap 상태의 「구독 정상」 해석 경계와 확정 판정 승격 전 필요 표본(`P` 반복·포화 3쌍 교차 또는 예비 표본 수락 결정)을 명시하지 않았다.
- **RV-422 (P3):** 공개 원자료 스크립트(`run-s2.sh:5, 33`, `run-s2-3.sh:5`)에 로컬 사용자 홈(`/home/lim8603/...`)과 에이전트 스크래치 UUID 경로(`/tmp/claude-1000/.../51864d44-.../h6-repeats.py`)가 노출되어 있고, `git diff --check`에서 `progress.txt`·`verification_evidence.md` 공백 3건이 검출된다.

| 확인 항목(요청서 §1) | 독립 결과 |
|---|---|
| ① 하네스 `--window-mib` | 플래그 미지정 시 빌더 호출 경로 변화 0, `limits()`는 `default_limits`와 `subscription_bytes`만 교체, `network_ring` 연동 결정과 JSON `server_limits` 기록도 합당하다. 단 `run.rs:121-131`의 기본 `window_bytes = WINDOW_BYTES` 고정 버그 수정 필요(**RV-419**). |
| ② 측정 방법·`--max-rate`·스크립트 | 커널(`7.0.0-44-realtime`)·`/data/db`(`nvme2n1p1`) 확인, 60 s 창, sweep 탐색, `device-writes.txt` 기록 정상. 단계 ③ 포함 13개 탐색 칸 전부 `--max-rate` 상한 아래에서 손실 지점을 찾음(왜곡 없음). 단 스크립트 로컬/UUID 경로 노출 정리 필요(**RV-422**). |
| ③ 판정·수치·H6 대조 | 조용한 손실 0(109/109회)·`cut == 0`·쓰기량 `172.89 GB`·tap 10회 통계 원자료 일치. 단 `TASK-053.md` 표/본문 수치 불일치·출처 없는 `64 B 2.04배`(**RV-418**) 및 H6 B/s 누락·84.3% Gap 경계·확정 표본 부족 명시 필요(**RV-421**). |
| ④ 원인 분석 | 원자료(`ServerAck 3~13 µs`, `NetworkParks 924~928/s` ≈ `AckRequests 927~981/s`)와 `host.rs:796`·`transport.rs:542, 1149-1155, 1301` 대조 결과, 기존 진단이 핵심 대안 원인(`idle_wait` 버스트 + `select!` `in_flight` 미폴링)과 `handoff()` 배치 분기를 놓쳤고 64 KiB `file-net` 추정도 ADR-017과 어긋남(**RV-420**). |
| ⑤ `RunDir` 정리 | `perf/`·`perf_baseline.rs`·`tc_012_performance.rs` 전수 검색 결과 `RunDir` 하위 경로는 `p0-NNN-NNNNN.bin`·`out-NNN`·`load-NNN` 3종뿐. `is_output_dir` 확장과 `tc_012_performance.rs:1100-1124` `!path.exists()` 검증 정확. 이상 없음. |
| ⑥ 원자료 공개 범위 | 총 `2.9 MB`(21개 파일). JSONL 8개 파일 전체 스캔에서 비밀·토큰·외부 IP·사용자명 0건. `.sh` 2개 파일의 로컬 경로/UUID만 정리 필요(**RV-422**). |

## 2. 파일 변경표

| 구분 | 파일 | 내용 |
|---|---|---|
| 생성 | 이 리뷰 문서 | REV-104 독립 판정 및 검증 근거 |
| 수정 | [project_state.md](../../06_evolution/project_state.md) | 미처리 리뷰 및 코드리뷰 현황에 REV-104 Open 등록(세션 `abfe6932`) |
| 검토 | [args.rs](../../../tests/throughput/src/args.rs), [run.rs](../../../tests/throughput/src/run.rs), [schedule.rs](../../../tests/throughput/src/schedule.rs) | `--window-mib` 옵션, 파생 한도 복사·JSON 기록·`limits_copy_charges_what_the_builder_derives` 시험 |
| 검토 | [perf/mod.rs](../../../crates/dot-logger/examples/support/perf/mod.rs), [tc_012_performance.rs](../../../crates/dot-logger/tests/tc_012_performance.rs) | `RunDir::drop`의 `load-NNN` 정리 추가 및 실패 행 정리 검증 |
| 검토 | [TASK-053.md](../../04_implementation/tasks/TASK-053.md), [TASK-058.md](../../04_implementation/tasks/TASK-058.md), [task_registry.md](../../04_implementation/task_registry.md), [verification_evidence.md](../../05_verification/verification_evidence.md), [REV-103](REV-103_TASK053_S0_S1_REVIEW.md) | S2 계획·실행·결과·원인 분석, TASK-058 등록, EV-172·REV-103 마감 |
| 검토 | `.cowork/05_verification/perf_runs/task053-s2-2026-12-19/*` (21개 파일) | S2 실행 스크립트(`run-s2.sh`, `run-s2-3.sh`, `h6-repeats.py`), `device-writes.txt`, `progress.txt`, `stage-*.txt`, JSONL 8개 |

## 3. 클래스(타입) 변경표

제품 라이브러리 크레이트(`crates/dot-logger/src/`)의 공개·내부 타입 변경은 없다:

| 타입 | 파일 | 역할 및 변경 내용 |
|---|---|---|
| `Config` (`pub`, 하네스 내부) | [args.rs](../../../tests/throughput/src/args.rs#L62) | `window_mib: Option<u64>` 필드 추가 (`--window-mib 1..=64`) |
| `RunDir` (`pub`, 예제 지원) | [perf/mod.rs](../../../crates/dot-logger/examples/support/perf/mod.rs#L1033-L1073) | `Drop` 시 `is_output_dir`가 `out-NNN`에 더해 `load-NNN` 디렉터리도 제거하도록 확장 |

## 4. 리뷰 포인트

| ID | 중요도 | 위치·계약 | 문제 | 처리 제안 | 처리담당 판정 | 상태 |
|---|---|---|---|---|---|---|
| RV-418 | P2 | [TASK-053.md](../../04_implementation/tasks/TASK-053.md#L68-L97) | ① `97`줄 「창 128에서 64 B 2.04배」가 원자료에 없음(`2p-w128`은 `h6`만 실행) ② `79`줄 `h6 k=4.125` 「1건 누락」 오기(실제 **22건 누락·7 Gap**) ③ `70`줄 「창 64」 제목이 `1 MiB`(`ack_window=4`)·`64 B`(`subscription_bytes/ring=1 MiB`) 실제 조건을 가림 ④ `68`줄 `sweep JSONL 4개`(실제 **7개**), `95`줄 `105회`(실제 **109회**), `81`줄 Gap `1,053만`(평균 `1,053.7만` ≈ `1,054만`), `97`줄 ACK `930~990`(실제 `927~981`, `1 MiB` `412.5`) 불일치 | 원자료 없는 `64 B 2.04배`는 제거하거나 원자료·실행 조건을 보강하고, `h6` 22건 누락·`1 MiB` 창 4·`64 B` 1 MiB·JSONL 7개·구독자 실행 109회·Gap/ACK 수치를 JSONL 원자료와 정확히 일치시킨다 | 수용 — 조치 확인 (§5) | Resolved |
| RV-419 | P2 | [run.rs](../../../tests/throughput/src/run.rs#L121-L131), [args.rs](../../../tests/throughput/src/args.rs#L133), [remote.rs](../../../crates/dot-logger/src/logger/remote.rs#L361) | `--window-mib` 미지정 시 `window_bytes`를 `default_limits` 파생값 대신 상수 `WINDOW_BYTES`(4 MiB)로 고정해 ① `size:8388608`(8 MiB, `default_limits`는 8 MiB 허용)이 `--ack-window` 없이도 exit 2로 거짓 거절됨(실행 재현 확인) ② `size:64`(파생 1 MiB)의 과대 `--ack-window`(예: 32768) 사전 검증이 누락되고, 1 MiB 미만 시 `window_bytes >> 20`이 `"0 MiB"`를 출력함 | `let derived = limits(&schedule, None);`에서 `window_bytes`를 `explicit_limits.as_ref().unwrap_or(&derived).subscription_bytes`로 계산하고, 1 MiB 미만 오류 메시지 단위를 보완하며, `size:64`·`size:8388608` 경계 단위 시험을 추가한다 | 수용 — 조치 확인 (§5) | Resolved |
| RV-420 | P2 | [TASK-053.md](../../04_implementation/tasks/TASK-053.md#L93), [#L97](../../04_implementation/tasks/TASK-053.md#L97), [host.rs](../../../crates/dot-logger/src/logger/host.rs#L796), [transport.rs](../../../crates/dot-logger-client/src/transport.rs#L542), [#L1149-L1155](../../../crates/dot-logger-client/src/transport.rs#L1149-L1155), [#L1301](../../../crates/dot-logger-client/src/transport.rs#L1301) | ① 작은 기록 상한 원인 분석이 `transport.rs:1134-1139`만 인용해 핵심 기전(`host.rs:796` `idle_wait = 1 ms` `NetworkParks 924~928/s` + `transport.rs:1149-1155` `(Some(deadline), _)`의 `in_flight` 미폴링으로 2버스트 ≈ 2.16 ms 창 점유)과 `transport.rs:542, 1301`의 `batch == window` 조건을 누락함 ② `93`줄 64 KiB `file-net` RT 거절 추정이 「파일·네트워크 양쪽 반납 대기」로 서술되어 ADR-017/MS-013 §5.1(observer는 원본 guard 미보유)과 어긋남 | ① 원인 분석과 S3 기능 논의 안건에 `transport.rs:1149-1155` `deadline`+`in_flight` 동시 폴링 누락, `host.rs:796` `idle_wait = 1 ms` 버스트, `transport.rs:542, 1301` `batch == window`를 함께 반영한다 ② `93`줄을 「파일 IO(`/data/db` 쓰기·sync) 반납 대기」로 정정한다 | 수용 — 조치 확인 (§5) | Resolved |
| RV-421 | P2 | [TASK-053.md](../../04_implementation/tasks/TASK-053.md#L81), [MS-013.md](../../04_implementation/milestones/MS-013.md#L135), [#L827](../../04_implementation/milestones/MS-013.md#L827) | ① H6 포화 감소(k=78)에서 MS-013 §2.3·§8.2(RV-244)가 명시한 **B/s**(`133.55 → 127.03 MB/s`, −4.88%)와 `slope`(−7.30%)가 누락됨 ② 0.8P(`k=41.6`) × 3회에서 L1 복사 100% 발생은 충족했으나 구독 쪽 84.3% Gap 상태라 「전량 payload 송신 시 원격 CPU 경합」과의 경계가 미서술됨 ③ `k=48`은 1회뿐이고 포화(1.5P)는 seed 5 단일 1쌍(6.5%/slope 7.3%, 한계선 10%까지 여유 2.7~3.5%p)이라 확정 판정 승격 전 필요 표본·결정 조건이 빠져 있음 | ① H6 결과에 건/s·B/s·slope 3개 지표를 함께 기록한다 ② 「L1 복사 100% 발생 조건 통과(구독 84.3% Gap, 전량 payload 송신 CPU 경합은 별개)」 경계를 명시한다 ③ S3 확정 판정 전 `P` 반복(`k=48`/`50` × 3 seeds) 및 포화 3쌍 순서 교차 추가(또는 예비 표본 수락 Human 결정) 조건을 명시한다 | 수용 — 조치 확인 (§5) | Resolved |
| RV-422 | P3 | [run-s2.sh](../../05_verification/perf_runs/task053-s2-2026-12-19/run-s2.sh#L5), [#L33](../../05_verification/perf_runs/task053-s2-2026-12-19/run-s2.sh#L33), [run-s2-3.sh](../../05_verification/perf_runs/task053-s2-2026-12-19/run-s2-3.sh#L5), [progress.txt](../../05_verification/perf_runs/task053-s2-2026-12-19/progress.txt#L12), [verification_evidence.md](../../05_verification/verification_evidence.md#L2954) | 공개 저장소 원자료 스크립트에 로컬 사용자 홈(`/home/lim8603/src/dot-logger`)과 에이전트 스크래치 UUID 경로(`/tmp/claude-1000/-home-lim8603-src-dot-logger/51864d44-1758-43f9-867a-c836113b7fb7/scratchpad/h6-repeats.py`)가 남아 있고, `git diff --check`에서 `progress.txt:12, 19` trailing whitespace와 `verification_evidence.md:2954` EOF 빈 줄이 검출됨 | 원자료 스크립트의 세션 UUID·로컬 홈 경로를 마스킹하거나 저장소 상대 경로(`$(git rev-parse --show-toplevel)`, `$OUT/h6-repeats.py`)로 정리하고(원 실행 경로 변경 주석 명시), `git diff --check` 3건을 해소한다 | 수용 — 조치 확인 (§5) | Resolved |

### RV-418 — `TASK-053.md` 「S2 결과」의 원자료 불일치 및 출처 없는 수치

**[리뷰어]** 원자료 `.cowork/05_verification/perf_runs/task053-s2-2026-12-19/`의 JSONL 8개·`stage-*.txt`·`device-writes.txt`를 [TASK-053.md](../../04_implementation/tasks/TASK-053.md#L68-L97)와 전수 대조한 결과 다음 불일치가 확인되었다:
1. **출처 없는 수치([TASK-053.md:97](../../04_implementation/tasks/TASK-053.md#L97)):** 「창 128에서 64 B 2.04배」라고 기재했으나, 원자료의 창 128 실행(`throughput-sweep-20261219T122658Z.jsonl`, `stage-2p-w128.txt`)은 `h6`만(`file-net`·`net`) 수행했으며 `64 B` 창 128 데이터는 어디에도 없다(`h6`는 net 2.625배, file-net 1.867배). 출처가 없는 수치는 제거하거나 근거 원자료와 실행 조건(3 s/60 s 등)을 추가한다.
2. **`h6` 첫 손실 건수 오기([TASK-053.md:79](../../04_implementation/tasks/TASK-053.md#L79)):** `h6 | k=4 (20,040 건/s) | 7.7 MB/s | 1건 누락(k=4.125)`로 적었으나 `throughput-sweep-20261219T111128Z.jsonl` #09(`stage-1-net.txt:11, 56`)의 실제 값은 `got 1239953 unique of 1239975 accepted` = **22건 누락(구독자 Gap 7회)**이다. (1건 누락은 `1 MiB` rate 425의 `25499/25500`·Gap 1회 값이며, `1 MiB`의 실제 최고 무손실 rate도 `412.5`라 `412 건/s`와 `432.5 MB/s` 사이에 반올림 단위가 섞여 있다.)
3. **① 표의 조건 생략([TASK-053.md:70](../../04_implementation/tasks/TASK-053.md#L70)):** 제목이 `① 네트워크 전용(창 64, 쓰기 0)`이나 JSONL `conditions`상 **`1 MiB`는 `ack_window_records = 4`**(4 MiB ÷ 1 MiB)이고, **`64 B`는 `subscription_bytes = 1,048,576`(1 MiB)·`network_ring.bytes = 1,048,576`(1 MiB)**이다. 표나 각주에 창·구독 바이트 조건을 정확히 밝힌다.
4. **파일 수·실행 횟수·세부 수치:** `68`줄 `sweep JSONL 4개` → 실제 **7개**(`1-net`, `2-h6`, `2p-w128`, `4-tap`, `3-256`, `3-4096`, `3-65536`) + `h6-repeats.jsonl` = 8개. `95`줄 `구독자가 붙은 실행 105회` → 실제 **109회**(sweep 7개 105회 + `h6-repeats.jsonl` `file-net` 4회; 109회 전부 조용한 손실 0·`cut 0` 확인). `81`줄 Gap `약 1,053만 건` → 3회 실제 `10,534,003`·`10,535,070`·`10,543,130`(평균 `10,537,401` ≈ **1,054만 건**). `97`줄 `ACK RPC 930~990회/s` → 실제 `65536 B` `927.2/s`~`4096 B` `981.0/s`(`1 MiB`는 `412.5/s`).

**[처리담당]** 수용(`c06124e`). 원자료 JSONL 8개를 다시 표로 뽑아(실행별 생성·수용·구독 수신·누락·Gap·ACK/park 계수) 지적 4묶음을 모두 확인했다. `TASK-053` 「S2 결과」를 고쳤다 — sweep JSONL 7개, ① 제목에서 「창 64」를 빼고 조건 줄(수신 창 64칸·구독 바이트 4 MiB, 예외 1 MiB 창 4칸·64 B 파생 1 MiB), 1 MiB 412.5 건/s, h6 첫 손실 22건 누락·Gap 7회(k=4.125), Gap 1,053만~1,054만(3회 값), 구독자 실행 109회(sweep 105 + `h6-repeats` 4), ACK 927~981회/s. 원자료가 없는 「64 B 창 128 2.04배」는 지우고 창 128 실측은 h6뿐(net 2.6배·file-net 1.9배)이며 64 B 창 128은 재지 않았다고 적었다.

### RV-419 — `run.rs:121-131` 기본 `window_bytes`의 `WINDOW_BYTES` 고정으로 인한 `default_limits` 괴리

**[리뷰어]** [run.rs:121-131](../../../tests/throughput/src/run.rs#L121-L131)은 `--window-mib`가 없을 때 `window_bytes`를 `limits(&schedule, None).subscription_bytes`가 아니라 상수 `WINDOW_BYTES`(4 MiB)로 둔다:
```rust
let window_bytes = explicit_limits
    .as_ref()
    .map_or(WINDOW_BYTES, |l| l.subscription_bytes);
```
그러나 실제 빌더 `default_limits`([logger/remote.rs:361](../../../crates/dot-logger/src/logger/remote.rs#L361))는 `bytes.min(4 MiB).max(record)`이므로 두 경계에서 어긋난다:
1. **4 MiB 초과 기록 거짓 거절:** [args.rs:133](../../../tests/throughput/src/args.rs#L133)이 `9..=16 MiB`를 허용하고 `default_limits`도 `size:8388608`(8 MiB)에 `subscription_bytes = 8 MiB`를 허용하는데, `run.rs:127`이 `1 * 8 MiB > 4 MiB`로 판단해 `--mode net --profile size:8388608 --seconds 1` 실행 시 실제로 `exit=2` (`--ack-window 1 x 8388608 B exceeds the server's 4 MiB subscription window`)로 실패함을 재현 확인했다.
2. **4 MiB 미만 파생 프로필 사전 검증 누락:** `size:64`의 실제 `default_limits.subscription_bytes`는 `16,384 × 64 B = 1 MiB`인데 `window_bytes`가 `4 MiB`로 계산되어 `--ack-window 32768`(2 MiB)이 하네스 사전 검사를 통과한 뒤 서버 구독에서 실패한다. 또한 1 MiB 미만 프로필(예: `size:9`, `147,456 B`)은 오류 메시지의 `window_bytes >> 20`이 `"0 MiB"`로 출력된다.

`limits(&schedule, None)`의 `subscription_bytes`를 그대로 `window_bytes` 기본값으로 쓰고, 1 MiB 미만일 때 바이트 단위를 함께 표시하며, `size:64`·`size:8388608` 단위 시험을 추가한다. (이번 S2 실행의 `size:64`~`1048576`은 기본 `ack_window` 64·4라 측정값 자체에는 영향 없다.)

**[처리담당]** 수용(`c06124e`). 창 판정을 `receive_window()`로 빼서 `--window-mib`가 없으면 `limits(&schedule, None).subscription_bytes`(빌더 파생값)와 비교한다. 오류 문구는 바이트 단위(`1048576 B`). 시험 `receive_window_follows_the_derived_subscription_window`: S2 원자료의 `ack_window_records`(h6·64·256·4096·65536 → 64, 1 MiB → 4, 창 8 MiB·128 → 128)가 그대로인지, `size:8388608` → 1칸 허용, `size:64 --ack-window 32768` 하네스에서 거절·16384 허용. 실패 먼저 확인: 판정을 예전 `WINDOW_BYTES` 고정으로 되돌리면 이 시험이 `Err(.. 8388608 B exceeds .. 4194304 B ..)`로 실패, 되돌림 뒤 24/24. S2 측정 조건은 바뀌지 않는다(위 고정값). **별도 사항(이번 범위 밖, 기존 제약):** 수정 바이너리로 `--mode net --profile size:8388608 --seconds 1`을 돌리면 창 판정은 넘지만 계획 단계에서 `Budget { required: 597319426, available: 536870912 }`로 exit 2 — 하네스 메모리 512 MiB 고정(`MEMORY`)에 raw 슬롯 64 × 8 MiB가 들어가지 않는다. 하네스가 받는 크기(9 B~16 MiB) 중 큰 쪽은 이 예산에서 명시적으로 거절되며, 크기표 공개 범위(S3)에서 다룬다.

### RV-420 — 원인 분석(`TASK-053.md:93, 97`)의 핵심 기전(`idle_wait` + `select!` `in_flight` 미폴링) 누락 및 ADR-017 오서술

**[리뷰어]** 1) [TASK-053.md:97](../../04_implementation/tasks/TASK-053.md#L97)은 작은 기록 상한을 `transport.rs:1134-1139`만 인용해 「ACK RPC가 진행 중이면 끝나거나 5 ms 지날 때까지 모은다 — 사실상 RPC 1개씩, 약 1 ms 순환 … 진행 중 ACK RPC를 겹쳐 보내는 변경이 후보」로 설명했다. 그러나 원자료 `profiling`과 코드를 대조하면 ~1.08 ms 주기(~927~981회/s)의 정체는 루프백 ACK 왕복 1 ms가 아니다:
- 원자료에서 서버 `ServerAck` 평균은 `3.1~13.1 µs`에 불과하고, 반면 **`NetworkParks`가 `924.0~928.4/s`로 `AckRequests`(`927.2~981.0/s`)와 소수점 수준까지 일치**한다(`h6 k=1`: `NetworkParks 928.4/s` vs `AckRequests 928.3/s`, `1 MiB`: 둘 다 `412.5/s`).
- 코드 경로: ① [budget.rs:181](../../../crates/dot-logger/src/logger/budget.rs#L181)·[host.rs:796](../../../crates/dot-logger/src/logger/host.rs#L796)의 기본 **`idle_wait = 1 ms`** 때문에 host가 ~1.08 ms마다 버스트로 분배한다. ② 버스트 첫 기록에서 `handoff()`([transport.rs:1301](../../../crates/dot-logger-client/src/transport.rs#L1301))가 `in_flight.is_empty()`이므로 즉시 ACK RPC #1(1건)을 쏘고, 나머지 버스트 기록이 `self.acks`에 쌓여 `oldest = Some(...)`가 된 뒤 버스트가 끝난다. ③ **핵심 병목([transport.rs:1149-1155](../../../crates/dot-logger-client/src/transport.rs#L1149-L1155)):** 버스트 뒤 ~1 ms 휴지기에서 `next_inner()`의 `match (deadline, self.in_flight.front_mut())`가 `(Some(deadline), _)` 분기를 타며 **`self.in_flight`를 `select!`에서 폴링하지 않는다.** 따라서 ACK RPC #1이 수십~수백 µs 만에 끝나도 다음 host 버스트가 도착할 때까지 `reap()`과 2차 ACK 송신이 일어나지 않아, 다음 버스트가 올 때 직전 버스트의 미ACK 기록이 그대로 남아 **2버스트 분량(≈ 2 × 1.08 ms = 2.16 ms)**이 창을 점유한다(`0.86 × 창 ÷ 2.1 ms` 경험식과 정확히 일치).
- 또한 `handoff()`([transport.rs:1301](../../../crates/dot-logger-client/src/transport.rs#L1301))에는 이미 `self.acks.len() >= self.batch`로 2차 RPC를 겹쳐 보내는 분기가 있으나, `self.batch = ACK_BATCH.min(limits.records)`([transport.rs:542](../../../crates/dot-logger-client/src/transport.rs#L542), `ACK_BATCH = 64`)라 창 64에서는 `batch == window`가 되어 발동 전에 창이 먼저 넘칠 뿐이다.

원인 분석과 S3 기능 논의 안건에 ① `transport.rs:1149-1155`의 `deadline`·`in_flight` 동시 `select!` 누락 ② `host.rs:796` `idle_wait = 1 ms` 버스트 ③ `transport.rs:542, 1301`의 `batch == window` 조건을 함께 기록한다.

2) [TASK-053.md:93](../../04_implementation/tasks/TASK-053.md#L93)은 `file-net` 64 KiB의 RT 거절(991/s)을 「하네스 raw 슬롯 64개(`RAW_SLOTS`)가 **파일·네트워크 양쪽 반납을 기다리는 동안** 모자라는 것으로 추정」이라고 썼다. 그러나 ADR-017 / [MS-013.md §5.1](../../04_implementation/milestones/MS-013.md#L211-L234)에 따라 복사 observer는 분배 1회 안에서 링에 복사만 하고 원본 guard를 전혀 받지 않는다(최대 보유 턴 0). `net` 전용(2,974/s) 대비 `file-net`(953/s)에서 raw 슬롯 점유가 길어지는 쪽은 **파일 IO(`/data/db` 쓰기·sync) 한쪽의 반납 대기**이므로 표현을 정정한다.

**[처리담당]** 수용(`c06124e`). 코드 대조: `host.rs:796`(유휴 턴이면 `idle_wait` 1 ms, 기본값 `budget.rs:181`), `transport.rs:1149-1153`(`(Some(deadline), _)` 분기는 `in_flight`를 기다리지 않음 — `in_flight`는 `JoinHandle`이라 RPC는 뒤에서 끝나지만 `reap()`은 다음 frame이 와야 돈다, `transport.rs:823-838`), `transport.rs:542·1301`(`batch = ACK_BATCH.min(창)`). 계수도 원자료에서 다시 뽑아 `NetworkParks` 919.8~928.4/s ≈ `AckRequests` 927~981/s(1 MiB 둘 다 412.5/s)를 확인했다. 원인 분석을 ① host 분배 주기 ② 대기 시한 중 진행 중 ACK RPC 미대기 → 약 2묶음 창 점유 ③ batch = 창으로 고쳐 쓰고, 변경 실험은 하지 않았으므로 「추정」으로 표시, 후보 3개를 S3 기능 논의 안건으로 적었다. 64 KiB file-net은 「파일 출력(`/data/db` 쓰기·sync)의 반납 대기, observer는 원본 guard를 쥐지 않음(ADR-017, MS-013 §5.1)」으로 정정(여전히 미확인).

### RV-421 — H6 예비 판정의 MS-013 계약 대조 공백(B/s·84.3% Gap 경계·확정 판정 표본)

**[리뷰어]** 요청서 §1.3에 따라 [TASK-053.md:81](../../04_implementation/tasks/TASK-053.md#L81)의 H6 예비 판정을 [MS-013.md §2.3 H6](../../04_implementation/milestones/MS-013.md#L135)·[§8.2 RV-244](../../04_implementation/milestones/MS-013.md#L827) 및 `h6-repeats.jsonl`과 대조한 결과 세 가지를 보완해야 한다:
1. **포화 감소 B/s·slope 누락:** MS-013 §2.3·§8.2는 파일 완료율을 **(건/s·B/s)** 양쪽으로 정의한다. `h6-repeats.jsonl` `[5]`(`file`, k=78, seed 5) 대 `[6]`(`file-net`, k=78, seed 5)의 실제 값은 `complete_per_s_overall` `327,556.4 → 306,323.3`(−6.48%), **`complete_bytes_per_s_derived` `133.55 → 127.03 MB/s`(−4.88%)**, `complete_rate_per_s_slope` `324,310.7 → 300,635.8`(−7.30%)(포화 시 `ctl` 거절 차로 평균 기록 크기 `411.8 → 422.6 B` 변화)이며 모두 ≤ 10%이지만 문서에는 건/s만 적혀 있다. 세 지표를 함께 적는다.
2. **「구독 정상」 대 84.3% Gap 해석 경계:** `h6-repeats.jsonl` `[0..2]`(`file-net`, k=41.6, seeds 2·3·4) 모두 `observed == copied == offered == 12,504,960`, `ring_full == 0`, `copy_budget_dropped == 0`이므로 **RV-244의 핵심 조건인 「L1 복사량 100% 발생」은 충족**하며, 네트워크 복사 Gap을 H6 파일 격리 판정 밖으로 둔 해석은 MS-013 §2.3에 맞는다. 다만 구독자 실제 수신은 15.7%(`196.2만~197.1만/1,250.5만`)이고 84.3%가 Gap(원격 스레드 CPU 0.233 코어)이었으므로, 「L1 복사 100% 발생 조건에서의 파일 격리는 통과했으나 전량 payload 송신 시의 원격 스레드 CPU 경합과는 조건이 다르다」는 경계를 명시한다.
3. **확정 판정 표본 부족:** `P = 52`는 3회 중 1회 RT 거절 1건으로 경계 불안정이고, 보수적 하한 `k = 48`은 seed 1 단일 1회뿐이다. 포화 감소(1.5P = k=78)도 **seed 5 단일 1쌍**(6.5%/slope 7.3%, 한계선 10%까지 여유 2.7~3.5%p)뿐이다. 현재 「예비 통과」 표기는 타당하나, **S3에서 H6 「확정 판정」으로 올리려면 ① `P` 확정 반복(`k=48` 또는 `50` × 3 seeds) ② 포화 쌍 추가(1.5P × 3 seeds, `file`/`file-net` 순서 교차) — 또는 예비 표본만으로 확정할지 Human 결정**이 필요함을 명시한다.

**[처리담당]** 수용(`c06124e`). ① 포화 쌍(k=78, seed 5)에 건/s −6.5%·B/s 133.55 → 127.03 MB/s −4.9%·기울기 −7.3%를 함께 적었다(원자료 `h6-repeats.jsonl` [5]·[6] 재확인). ② 0.8P 3회 모두 observed = copied = offered 12,504,960·`ring_full`·`copy_budget_dropped` 0이라 파일 격리 조건은 충족, 구독 수신 15.7~15.8%·Gap 84.3%라 전량 payload 송신의 원격 CPU 경합까지 포함한 조건은 아니라는 경계를 적었다. ③ 확정 판정 조건: ⓐ P 반복(k=48 또는 50 × seed 3) ⓑ 포화 쌍 추가(1.5P × seed 3, 순서 교차) 또는 예비 표본으로 확정할지 Human 결정 — S3에서 Human에게 묻는다.

### RV-422 — 원자료 스크립트 로컬 홈·세션 UUID 노출 및 `git diff --check` 공백 위생

**[리뷰어]** 1) 공개 저장소에 커밋된 [run-s2.sh:5, 33](../../05_verification/perf_runs/task053-s2-2026-12-19/run-s2.sh#L5)와 [run-s2-3.sh:5](../../05_verification/perf_runs/task053-s2-2026-12-19/run-s2-3.sh#L5)에 로컬 홈 경로(`/home/lim8603/src/dot-logger`)와 에이전트 임시 디렉터리·세션 UUID(`/tmp/claude-1000/-home-lim8603-src-dot-logger/51864d44-1758-43f9-867a-c836113b7fb7/scratchpad/h6-repeats.py`)가 그대로 노출되어 있으며, 같은 폴더에 보관된 `h6-repeats.py`와 단절되어 재현 실행도 불가능하다. (JSONL 8개 파일 전체 스캔에서는 비밀·토큰·외부 IP·사용자명 0건 확인.)
2) `git diff --check 0ac1672..task-053`에서 [progress.txt:12, 19](../../05_verification/perf_runs/task053-s2-2026-12-19/progress.txt#L12) trailing whitespace 2건과 [verification_evidence.md:2954](../../05_verification/verification_evidence.md#L2954) EOF 빈 줄 1건이 검출된다.

스크립트의 세션 UUID·로컬 홈 경로를 마스킹하거나 저장소 상대 경로(`$(git rev-parse --show-toplevel)`, `$OUT/h6-repeats.py`)로 정리(당시 스크래치 경로에서 실행했음은 주석으로 보존)하고, `git diff --check` 3건을 정리한다.

**[처리담당]** 수용(`c06124e`). `run-s2.sh`·`run-s2-3.sh`의 `cd`를 `"$(git rev-parse --show-toplevel)"`로, 2b의 스크래치 경로를 `"$OUT/h6-repeats.py"`로 바꾸고 원래 스크래치에서 돌렸음을 주석으로 남겼다(원래 스크래치는 지워져 보관본과의 동일성은 미확인이라고 함께 적음). `bash -n` 통과, 원자료 폴더에 `lim8603`·`/tmp/claude` 0건. `progress.txt` 줄 끝 공백 2건·`verification_evidence.md` 끝 빈 줄 제거, `git diff --check` 깨끗.

### 후속 의견 (Pass를 막지 않음)

- **엄격 기울기(`lossless_strict`, 0σ) 통계:** S2 우승 13개 칸 중 `lossless_strict` 통과는 2개(`net size:256`, `file h6`)뿐이고 나머지 11개는 `stderr` 이내 미세 기울기(`0.000~0.103 rec/s`)로 탈락했다. S3 README 공개 시 승인된 3σ 판정 기준과 JSONL `lossless_strict` 병기 사실을 조건 표에 명시한다.
- **`limits()` 시험 및 포화 산술([run.rs:48-52](../../../tests/throughput/src/run.rs#L48-L52), [#L845-L867](../../../tests/throughput/src/run.rs#L845-L867)):** `limits_copy_charges_what_the_builder_derives`가 `Mode::Tap`(`remote()` vs `remote_with()`)도 함께 검증하고 `limits()` 내부 합산도 `logger/remote.rs:342-352`와 같게 `saturating_add`/`saturating_mul`로 맞추면 더 견고하다.
- **`RunDir` 정리([perf/mod.rs:1067-1073](../../../crates/dot-logger/examples/support/perf/mod.rs#L1067-L1073)):** `perf/`·`perf_baseline.rs`·`tc_012_performance.rs` 전체에서 `RunDir` 하위 경로는 `p0-NNN-NNNNN.bin`·`out-NNN`·`load-NNN` 3종뿐임을 확인했다. 추가 결함 없음.
- **`project_state.md` 코드리뷰 표 `REV-102` 상태 표기:** 상단 요약은 `REV-102 Closed`이나 표 행([project_state.md](../../06_evolution/project_state.md#L106))이 `Resolved`로 남아 있다(개발 세션 정리 시 동기화 참고).

**[처리담당] 후속 의견:** 엄격 기울기 병기는 S3 README 조건 표에 넣는다. `limits()` 포화 산술·Tap 모드 시험은 이번에 넣지 않았다 — 하네스 프로필 범위에서는 넘침이 없고(가장 큰 raw 64 × 16 MiB = 1 GiB), 빌더 쪽 변경 감지는 기존 시험이 맡는다; 필요하면 S3 하네스 정리 때. `RunDir`은 확인 고맙다. `project_state` REV-102 표 상태는 `Closed`로 맞췄다.

### 독립 실행 및 검증 경계

- **정적·빌드·시험 확인(실행함, Linux Rust 1.96.0 `--locked`):**
  - `cargo +1.96.0 fmt --check` → 통과.
  - `cargo +1.96.0 clippy -p dot-logger-throughput --all-targets --locked -- -D warnings` → 경고 0 통과.
  - `cargo +1.96.0 clippy -p dot-logger --test tc_012_performance --all-features --locked -- -D warnings` → 경고 0 통과.
  - `cargo +1.96.0 test -p dot-logger-throughput --locked` → 23/23 Pass (0.01 s).
  - `cargo +1.96.0 test -p dot-logger --test tc_012_performance --all-features --locked` → 38/38 Pass (6.05 s).
  - `cargo +1.96.0 run --locked -p dot-logger-throughput -- --mode net --profile size:8388608 --seconds 1` → `exit=2` (`--ack-window 1 x 8388608 B exceeds the server's 4 MiB subscription window`)로 RV-419 직접 재현 확인.
  - `git diff --check 0ac1672..task-053` → 공백 경고 3건 검출(RV-422).
  - Python 전수 대조 스크립트(JSONL 8개 123행·구독자 실행 109회·`device-writes.txt`·`stage-*.txt`·`profiling` 구간/계수·비밀/경로 스캔) 실행 및 서브 에이전트(`Gemini Helium (High)`, 읽기 전용 원자료 감사) 교차 대조 완료(모든 지적은 지휘자가 원자료·코드에서 직접 재확인).
- **미실행 검증:**
  - `/data/db` 쓰기 및 60 s 처리량 재측정(요청서 제약에 따라 미실행), tmpfs 3 s 처리량 재실행, Rust 1.85.0(MSRV) 빌드·전체 워크스페이스 회귀, Windows·macOS 컴파일/브랜치 CI.

## 5. 1차 재확인 (2026-12-20, `9ebdcc1..901d49e`)

- **판정:** **Pass** — 신규·잔여 P1 0건, P2 0건, P3 0건.
- **검토 대상:** 조치 커밋 `c06124e`, 처리담당 답변·상태 동기화 커밋 `901d49e` (브랜치 `task-053`, 제품 코드 변경 0).

| ID | 조치 확인 | 판정 |
|---|---|---|
| RV-418 | [TASK-053.md](../../04_implementation/tasks/TASK-053.md#L68-L97) sweep JSONL 7개, ① 조건 줄(창 64·구독 바이트 4 MiB, 예외 `1 MiB` 창 4·`64 B` 파생 1 MiB), `1 MiB` 412.5 건/s, `h6` 첫 손실 22건 누락·Gap 7회(`k=4.125`), Gap 3회 값(`10,534,003`·`10,535,070`·`10,543,130`), 구독자 실행 109회(sweep 105 + `h6-repeats` 4), `AckRequests` 927~981회/s, 출처 없는 `64 B 창 128 2.04배` 제거 및 `64 B 창 128` 미측정 명시 확인. | Resolved |
| RV-419 | [run.rs](../../../tests/throughput/src/run.rs#L105-L124), [#L889-L939](../../../tests/throughput/src/run.rs#L889-L939) `receive_window()` 분리(파생 `limits(schedule, None).subscription_bytes` 사용, 오류 문구 바이트 단위), 단위 시험 `receive_window_follows_the_derived_subscription_window` 추가 확인. 수정 바이너리로 `--profile size:64 --ack-window 32768`의 하네스 거절(`1048576 B subscription window`, exit 2) 및 `--profile size:8388608`의 창 검사 통과·기존 512 MiB 메모리 예산 거절(`required: 597319426, available: 536870912`, exit 2) 직접 확인. | Resolved |
| RV-420 | [TASK-053.md](../../04_implementation/tasks/TASK-053.md#L93), [#L97](../../04_implementation/tasks/TASK-053.md#L97) ① `host.rs:796` `idle_wait` 1 ms(`NetworkParks 924~928/s ≈ AckRequests 927~981/s`, 서버 ACK 3~13 µs) ② `transport.rs:1149-1153` `(Some(deadline), _)`의 진행 중 ACK RPC 미대기(약 2묶음 ≈ 2.16 ms 점유) ③ `transport.rs:542, 1301` `batch == 창` 반영 및 추정 표시·S3 후보 3건 기재 확인; `93`줄 64 KiB `file-net`을 「파일 출력(`/data/db` 쓰기·sync) 반납 대기, observer는 원본 guard 미보유(ADR-017, MS-013 §5.1)」로 정정 확인. | Resolved |
| RV-421 | [TASK-053.md](../../04_implementation/tasks/TASK-053.md#L81) 포화 쌍 `k=78`(seed 5, 1쌍) 건/s −6.5%·B/s `133.55 → 127.03 MB/s`(−4.9%)·기울기 −7.3% 병기, 0.8P 3회 L1 복사 100% 충족·구독 15.7~15.8% 수신·84.3% Gap 경계(전량 payload 송신 원격 CPU 경합 미포함) 명시, 확정 판정(S3) 조건(ⓐ P 반복 `k=48`/`50` × seed 3 + ⓑ 포화 1.5P × seed 3 교차 또는 예비 표본 확정 Human 결정) 기재 확인. | Resolved |
| RV-422 | [run-s2.sh](../../05_verification/perf_runs/task053-s2-2026-12-19/run-s2.sh#L5), [#L33-L35](../../05_verification/perf_runs/task053-s2-2026-12-19/run-s2.sh#L33-L35), [run-s2-3.sh](../../05_verification/perf_runs/task053-s2-2026-12-19/run-s2-3.sh#L5) `$(git rev-parse --show-toplevel)`·`"$OUT/h6-repeats.py"` 정리 및 원 실행 경로 변경·스크래치 동일성 미확인 주석 확인, `bash -n` 2건 통과, 원자료 폴더 내 `lim8603`·`/home/`·`/tmp/claude`·`51864d44` 0건 확인, `git diff --check 0ac1672..901d49e` 경고 0건 확인. | Resolved |
| 후속 의견 | `project_state.md`의 `REV-102` 표 상태 `Closed` 동기화 확인, 나머지 후속 의견 판단 기록 확인. | 확인(Pass) |

- **1차 재확인 독립 실행(Linux Rust 1.96.0, `--locked`):**
  - `git diff --check 0ac1672..901d49e` → 경고 0 통과.
  - `bash -n .cowork/05_verification/perf_runs/task053-s2-2026-12-19/run-s2.sh` 및 `run-s2-3.sh` → 통과.
  - `grep -rnE "lim8603|/home/|/tmp/claude|51864d44" .cowork/05_verification/perf_runs/task053-s2-2026-12-19/` → 0건.
  - `cargo +1.96.0 fmt --check` → 통과.
  - `cargo +1.96.0 clippy -p dot-logger-throughput --all-targets --locked -- -D warnings` → 경고 0 통과.
  - `cargo +1.96.0 test -p dot-logger-throughput --locked` → 24/24 Pass (0.01 s, 신규 1건 포함).
  - `cargo +1.96.0 test -p dot-logger --test tc_012_performance --all-features --locked` → 38/38 Pass (6.05 s).
  - `cargo +1.96.0 run --locked -p dot-logger-throughput -- --mode net --profile size:64 --ack-window 32768 --seconds 1` → `exit=2` (`1048576 B subscription window` 거절 확인).
  - `cargo +1.96.0 run --locked -p dot-logger-throughput -- --mode net --profile size:8388608 --seconds 1` → 창 검사 통과, `Budget { resource: Total, required: 597319426, available: 536870912 }` (`exit=2`) 확인.
- **미실행 검증:**
  - `/data/db` 쓰기 및 60 s 처리량 재측정, tmpfs 3 s 처리량 재실행, Rust 1.85.0(MSRV) 빌드·전체 워크스페이스 회귀, Windows·macOS 컴파일/브랜치 CI.
