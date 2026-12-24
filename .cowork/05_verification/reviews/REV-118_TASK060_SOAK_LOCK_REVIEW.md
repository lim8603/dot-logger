# REV-118 — TASK-060 4시간 시험과 락 줄이기 시제품 비교 기록 독립 리뷰

| 항목 | 내용 |
|---|---|
| 일자 / 리뷰어 | 2026-12-24 / Antigravity (독립 리뷰 전용 세션 `98cdd0cb`, `orca_session_id:98cdd0cb-a5ef-42f0-aefe-4472b8b43958`) |
| 대상 | [요청서](REV-118_REQUEST.md), 브랜치 `feature/task-060-soak-lock`, 기준 `git diff c096b41a..6a1a5c63` (최초 `37d02832`, 1차 재확인 `99976786..6a1a5c63`), [EV-184](../verification_evidence.md#ev-184), [perf_runs/task060-soak-2026-12-23/](../perf_runs/task060-soak-2026-12-23/report.md), [perf_runs/task060-lock-2026-12-24/](../perf_runs/task060-lock-2026-12-24/report.md), [TASK-060.md](../../04_implementation/tasks/TASK-060.md), [CHANGELOG.md](../../../CHANGELOG.md), [release_note.md](../../07_delivery/release_note.md), [project_state.md](../../06_evolution/project_state.md) |
| 종합 판정 | 최초 Conditional (P1 0건, P2 2건, P3 3건) → **1차 재확인 Pass** (신규·잔여 0건) |
| 상태 | **Closed** (2026-12-24) — 1차 재확인 Pass, 브랜치 CI `51418341009` 19/19(재실행 포함)로 위임 수락, develop `e2dd302f` |

## 1. 요약정리

**제품 코드 변경은 0건이며, 시제품 패치([one-lock.patch](../perf_runs/task060-lock-2026-12-24/one-lock.patch))의 정적 동시성 안전성(락 순서 `ledger → subs → sub.state`, 마지막 `Arc<Subscription>` 지연 Drop, `ack_all` 부분 실패 시 `break`·`publish()` 보존성, `record_item` 예외·poison 보존성, RT 경로 격리)에서도 P1 결함은 없다.** 4시간 네트워크 시험의 핵심 건수(`288,576,000`건, 유실·거절·중복·미확인 0), 하네스 메모리 증가 산식(로거 `NetSample 128 B + TelSample 64 B = 192 B/s = 675.00 KiB/h` vs 1시간 이후 실측 OLS `674.87 KiB/h`, 구독자 `[Seen; 2]` `8,806.64 KiB/h` vs 실측 `8,807.40 KiB/h`), 락 시제품 비교 100회 무결성 및 보수적 결론("64 B는 약 1/3로 감소, 4 KiB는 확인되지 않음")도 모두 원자료와 일치한다.

다만 **① `CHANGELOG.md`·`release_note.md` K14의 4시간 시험 문장이 실제 조건(`h6` 섞음 `7.7 MB/s`, 창 128칸, Linux 1회 등)보다 넓게 읽히는 점**, **② `4k128` 40회가 `HubLockWait` 이중봉(bimodal) 분포(20쌍 중 13쌍 cross-regime)를 띠어 확인 묶음의 `wait` 중앙값 역전이 레짐 혼란에 의한 것임에도 「줄지 않았다」로만 적고 기록당 경합 20/20 감소를 생략한 점** 총 **P2 2건**과, `rss-kib.txt` 시작값 1분 어긋남·p99 반올림, 향후 제품화 시 `RemoteHub::find` 주석·경계 시험 전제, 스크립트 위생/미수록 근거 경계 **P3 3건**을 지적한다.

| 확인 항목(요청서 §1) | 독립 결과 |
|---|---|
| §1.1 숫자·메모리 산식 | **핵심 수치·산식 일치, 세부 3곳 보완(RV-472).** `soak.json.gz`(288,576,000건, 유실 0, 큐 p50=0/p99=12/max=14, CPU 0.21/0.06/0.03, `slopes <= 4.57e-6`), `observe.rs`(`NetSample` 128 B + `TelSample` 64 B = 192 B/s = 675 KiB/h)·`client.rs`(`Seen` 1 bit/rec = 8,807 KiB/h), `runs.jsonl.gz` 100회 표 수치 전원 일치. 단 `rss-kib.txt` 시작값(3행 `dt=60s` 인용 vs 2행 `dt=0s`), `ServerWindowHold` p99(`524,287 ns` → `0.52 ms 이하` 과소 표기), `TASK-060.md` 「첫 1시간 뒤」 생략 보완 필요. |
| §1.2 64 B vs 4 KiB 판정 | **보수적 결론 성립, 해석 보완(RV-471).** 64 B는 1차·확인 모두 10/10(합산 20/20) 유실 약 1/3 감소. 4 KiB 창 128은 확인 10회에서 재현되지 않아(6/10) "미확인" 판정 성립. 단 `4k128`은 `HubLockWait`가 저대기(`< 600 ns`)·고대기(`>= 600 ns`) 이중봉 분포이고 20쌍 중 13쌍이 cross-regime(`set 1`→`set 2`에서 레짐 비율 반전)인 반면 기록당 경합 횟수는 20/20 전수 감소함; 또한 64 B 첫 1초 유실은 15/20 감소 경향 존재. |
| §1.3 시제품 정적 안전성 | **P1 결함 0건(안전), 제품화 전제 보완(RV-473, 후속 1·2).** 전역 락 순서 `ledger → subs → sub.state` 역전 없음, `record_item`의 `held: [Option<Arc<Subscription>>; 8]`이 `ledger` 앞 선언으로 정상·패닉 모두 지연 Drop(RV-304) 준수, `ack_all` 중간 실패 시 `break`→`drop(s)`→`ledger.publish()`로 부분 정산·보존식 유지, `record_item` 0구독/오버플로/필터/종료/poison 보존성 및 RT 격리 확인. 단 향후 제품화 시 `RemoteHub::find` 주석 계약 갱신, `count == 8/9` 폴백·지연 Drop 단위 시험, 다중 구독 시 `HubLockHold` 확대 검토가 필요. |
| §1.4 한계·오독 방지 | **보완 필요(RV-470).** `CHANGELOG.md:382-383`과 `release_note.md:103`(K14)에 대역폭·구성(`7.7 MB/s`, `h6` 섞음), 창 `128`칸, Linux 1회(K14는 루프백·TLS 없음·구독자 1까지)가 생략되어 4 KiB/64 KiB 고속 장시간 검증처럼 넓게 읽힘. |

## 2. 파일 변경표

| 구분 | 파일 | 내용 |
|---|---|---|
| 생성 | 이 리뷰 문서 | REV-118 독립 판정 및 동시성·원자료 대조 근거 |
| 수정 | [project_state.md](../../06_evolution/project_state.md) | 미처리 리뷰 및 코드리뷰 현황에 REV-118 Open 등록(세션 `98cdd0cb`) |
| 검토 | [CHANGELOG.md](../../../CHANGELOG.md), [release_note.md](../../07_delivery/release_note.md), [TASK-060.md](../../04_implementation/tasks/TASK-060.md), [verification_evidence.md](../verification_evidence.md) | 4시간 시험 조건 표현, EV-184, TASK-060 요약 대조 |
| 검토 | [perf_runs/task060-soak-2026-12-23/](../perf_runs/task060-soak-2026-12-23/), [perf_runs/task060-lock-2026-12-24/](../perf_runs/task060-lock-2026-12-24/), [hub.rs](../../../crates/dot-logger/src/adapters/remote/hub.rs), [observe.rs](../../../tests/throughput/src/observe.rs), [client.rs](../../../tests/throughput/src/client.rs) | `soak.json.gz`, `rss-kib.txt`, `runs.jsonl.gz` 100회, `one-lock.patch` 락 순서·Drop·정산 정적 감사, 하네스 struct 크기·비트셋 산식 대조 |

## 3. 클래스(타입) 변경표

제품 코드(`crates/`·`tests/`) 변경 없음(`c096b41a..37d02832` diff 0건). 참고용 시제품 패치 [one-lock.patch](../perf_runs/task060-lock-2026-12-24/one-lock.patch)의 변경 대상은 아래와 같다(제품 미반영).

| 대상 파일(패치 내) | 타입·함수 | 시제품 변경 내용 |
|---|---|---|
| `crates/dot-logger/src/adapters/remote/hub.rs` | `Subscription::ack_all` (신규) / `RemoteHub::ack_batch` | 확인 응답 묶음을 단일 `ledger`+`state` 락 구간에서 순서대로 정산하고 첫 실패 시 `break` 후 `publish()` |
| `crates/dot-logger/src/adapters/remote/hub.rs` | `RemoteHub::record_item`, `RemoteHub::offer_step` (신규) | `count <= 8`일 때 `begin_item`·`offer_item`·`end_item`을 단일 `ledger` 락으로 병합(`held` 배열로 `Arc<Subscription>` 지연 Drop), `count > 8` 시 기존 3단계 폴백 |
| `crates/dot-logger/src/logger/remote.rs` | `imp` 네트워크 스레드 루프 | `begin_item`+`offer_item`+`end_item` 3단계 호출을 `hub.record_item(...)` 1회 호출로 교체 |

## 4. 리뷰 포인트

| ID | 중요도 | 위치·계약 | 문제 | 처리 제안 | 처리담당 판정 | 상태 |
|---|---|---|---|---|---|---|
| RV-470 | P2 | [CHANGELOG.md:382-383](../../../CHANGELOG.md#L382-L383), [.cowork/07_delivery/release_note.md:103](../../07_delivery/release_note.md#L103) | ① `CHANGELOG.md:382-383`이 `4 hours at 20,040 records/s (loopback, no TLS, one subscriber)`만 적어 실제 대역폭·구성(`7.7 MB/s`, `256 B + 64 KiB` mix)·기본 창 `128`칸·Linux 1회 조건이 빠져 고속 대형 기록 시험처럼 읽힘. ② `release_note.md:103`(K14)은 `네트워크 출력만 켠 4시간 20,040건/s는 유실 0(EV-184)`만 적어 `h6` 섞음 `7.7 MB/s`·창 128칸·루프백·TLS 없음·구독자 1·Linux 1회 조건이 모두 생략됨 | `CHANGELOG.md`에 `7.7 MB/s, 256 B + 64 KiB mix, 128-record window, Linux, one run`을, `release_note.md` K14에 `(h6 섞음 7.7 MB/s, 창 128칸, 루프백·TLS 없음·구독자 1, Linux 1회)` 조건을 보강한다 | 수용 | Resolved |
| RV-471 | P2 | [.cowork/05_verification/perf_runs/task060-lock-2026-12-24/report.md:5, 26-27](../perf_runs/task060-lock-2026-12-24/report.md#L26-L27) | ① `:27` `"4 KiB 창 128은 803 → 561, 확인에서는 666 → 749 ns로 줄지 않았다"`: `runs.jsonl.gz` 40회(`4k128`)의 `HubLockWait`가 저대기(`< 600 ns`)·고대기(`>= 600 ns`) 이중봉 분포이며 20쌍 중 **13쌍이 cross-regime**(`set 1`→`set 2`에서 저대기 비율이 `lk0 2/10→5/10`, `lk1 5/10→3/10`으로 뒤집혀 확인 중앙값이 역전). 반면 기록당 락 경합 횟수는 **20/20 전수 감소**(`0.43→0.29회/건`). ② `:5, :26`의 「첫 1초 유실에도 뚜렷한 효과가 없다」는 4 KiB(`11/20`, `6/10`)엔 맞으나 64 B에서는 1차·확인 합산 **15/20 감소**(중앙값 `145→112`) 경향이 있음 | `report.md:26-27`에 4 KiB 창 128의 이중봉(저/고대기 레짐 혼재로 확인 중앙값 역전, 기록당 경합은 20/20 감소)과 64 B 첫 1초 15/20 감소 사실을 구분해 명시한다 | 수용 | Resolved |
| RV-472 | P3 | [.cowork/05_verification/perf_runs/task060-soak-2026-12-23/report.md:20-22](../perf_runs/task060-soak-2026-12-23/report.md#L20-L22), [.cowork/04_implementation/tasks/TASK-060.md:176](../../04_implementation/tasks/TASK-060.md#L176) | ① `soak report.md:21-22` 시작 RSS `34,396`·`6,556 KiB`는 `rss-kib.txt` 첫 유효 4필드 행(2행 `dt=0s`: **`34,328`·`6,516 KiB`**)이 아니라 1분 뒤 3행(`dt=60s`) 값임. ② `:20` `"99% 0.52 ms 이하"`는 `soak.json.gz` `ServerWindowHold.p99_ns = 524,287 ns`(`0.524 ms`)를 내림 반올림해 상한 표현이 0.004 ms 과소 표기됨. ③ `TASK-060.md:176` `"로거 메모리 증가(시간당 675 KiB)"`에 「첫 1시간 뒤로」 조건 생략(첫 1시간은 `+852 KiB`) | `soak report.md:20-22`의 시작 RSS를 2행(`34,328`·`6,516`)으로 맞추거나 `1분 뒤` 기준을 밝히고 p99를 `0.53 ms 이하`(또는 `0.524 ms 이하`)로 정정하며, `TASK-060.md:176`에 「첫 1시간 뒤」 조건을 보강한다 | 수용 | Resolved |
| RV-473 | P3 | [.cowork/05_verification/perf_runs/task060-lock-2026-12-24/report.md:30-33](../perf_runs/task060-lock-2026-12-24/report.md#L30-L33), [one-lock.patch:98-120](../perf_runs/task060-lock-2026-12-24/one-lock.patch#L98-L120) | 향후 `one-lock.patch`를 제품에 넣을 때 필요한 정적 안전 전제 2건이 `report.md` 「제품에 넣으려면 더 볼 것」에 누락됨: ① [hub.rs:852-855](../../../crates/dot-logger/src/adapters/remote/hub.rs#L852-L855) `RemoteHub::find` 주석은 `ledger` 획득 전 호출을 요구하나 `record_item`은 `ledger` 안에서 호출(`held`로 지연 Drop) — 주석 미갱신 시 모방 코드에서 재진입 데드락 위험. ② `record_item`의 `count == 8` / `count > 8` 폴백 경계와 `held` 지연 Drop을 직접 검증하는 단위 시험이 패치에 없음 | `report.md` 「제품에 넣으려면 더 볼 것」에 `RemoteHub::find` 주석 계약 갱신 및 `count == 8/9` 폴백·지연 Drop 단위 시험 필요를 1줄 추가한다 | 수용 | Resolved |
| RV-474 | P3 | [compare.sh:7](../perf_runs/task060-lock-2026-12-24/compare.sh#L7), [summary.py:4](../perf_runs/task060-lock-2026-12-24/summary.py#L4), [task060-soak-2026-12-23/report.md:7](../perf_runs/task060-soak-2026-12-23/report.md#L7), [EV-184](../verification_evidence.md#ev-184) | ① `compare.sh:7`(`/data/build/s1cmp`)·`summary.py:4`(`/data/build/s1cmp/lock-out`)에 측정 PC 로컬 경로 기본값이 남고, `summary.py`는 개별 `*.json`만 읽어 커밋된 `runs.jsonl.gz`에 바로 실행 불가. ② `soak.json.gz` 실행 바이너리의 `9ec5d34b` 일치 근거(해시 미기록) 및 `EV-184`의 시제품 977 Pass 시험 로그가 원자료에 미수록 | 스크립트 주석/문서에 측정 PC 경로·`runs.jsonl.gz` 변환 관계(또는 `summary.py` gzip 입력 지원)를 밝히고, `report.md`에 바이너리 해시·시험 로그 미수록 경계를 짧게 남긴다 | 수용 | Resolved |

### RV-470 — `CHANGELOG.md`·`release_note.md` K14의 4시간 시험 조건 축약

**[리뷰어]**
- [CHANGELOG.md:382-383](../../../CHANGELOG.md#L382-L383): `"The network output alone ran for 4 hours at 20,040 records/s (loopback, no TLS, one subscriber) without a loss."`
- [release_note.md:103](../../07_delivery/release_note.md#L103) (K14): `"네트워크 출력만 켠 4시간 20,040건/s는 유실 0(EV-184)"`
- 실제 시험 조건([soak.json.gz](../perf_runs/task060-soak-2026-12-23/soak.json.gz)): `h6 k=4`(256 B 20,000/s + 64 KiB 40/s = `7.74 MB/s`), 기본 수신 창 `128`칸, 루프백, TLS 없음, 구독자 1, Linux RT 커널 1회. 건수만 적으면 대형 기록 고속 장시간 검증으로 오독될 여지가 있다.

**[처리담당]** 수용. CHANGELOG와 K14에 기록 구성, 7.7 MB/s, 창 128칸, Linux 1회를 넣었다.

### RV-471 — `4k128` 이중봉(bimodal) 분포 및 64 B 첫 1초 유실 구분

**[리뷰어]** [runs.jsonl.gz](../perf_runs/task060-lock-2026-12-24/runs.jsonl.gz) `4k128` 40회(20쌍) 직접 분석:
- `lk0`: 저대기(`< 600 ns`, n=7) 중앙값 `wait 455 ns / later 611` vs 고대기(`>= 600 ns`, n=13) 중앙값 `wait 808 ns / later 844`.
- `lk1`: 저대기(`< 600 ns`, n=8) 중앙값 `wait 292 ns / later 300` vs 고대기(`>= 600 ns`, n=12) 중앙값 `wait 762 ns / later 822`.
- 20쌍 중 **13쌍**이 서로 다른 레짐끼리 비교되었고(`set 1`→`set 2`에서 `lk0` 저대기가 `2/10→5/10`, `lk1`이 `5/10→3/10`으로 반전), 이로 인해 확인 10회에서 `wait` 중앙값이 `666 → 749 ns`로 역전되었다. 반면 기록당 경합 횟수(`HubLockContended / accepted`)는 **20/20 전수 감소**(`0.43→0.29회/건`)했다.
- 또한 `64b128` 첫 1초 유실은 20쌍 중 **15/20 감소**(중앙값 `145→112`, 1차 `160→131`·확인 `132→95.5`)로 4 KiB(`11/20`, `6/10`)와 양상이 다르다.

**[처리담당]** 수용. 원자료로 다시 계산해 확인했다(4 KiB 짧은 회차 7·8회, 긴 회차 13·12회, 섞인 쌍 13개). 두 무리의 유실 중앙값, 겹친 횟수가 모든 쌍에서 준 것, 64 B 첫 1초 15/20을 report.md에 구분해 적었다. 무엇이 두 무리를 가르는지는 모른다고 밝혔다.

### RV-472 — `soak report.md` 시작 RSS 1분 어긋남·p99 반올림 및 `TASK-060.md` 조건 생략

**[리뷰어]**
1. [rss-kib.txt](../perf_runs/task060-soak-2026-12-23/rss-kib.txt) 2행(첫 유효 4필드 행 `1798037391`)은 로거 `34,328 KiB`·구독자 `6,516 KiB`이며, 보고서(`:21-22`)의 `34,396`·`6,556`은 1분 뒤 3행(`1798037451`) 값이다.
2. [soak.json.gz](../perf_runs/task060-soak-2026-12-23/soak.json.gz) `ServerWindowHold.p99_ns = 524,287 ns`(`0.524 ms`)이므로 `:20` `"99% 0.52 ms 이하"`는 상한을 0.004 ms 낮춰 적었다(`0.53 ms 이하` 또는 `0.524 ms 이하`가 엄밀).
3. [TASK-060.md:176](../../04_implementation/tasks/TASK-060.md#L176)의 `"로거 메모리 증가(시간당 675 KiB)"`에 「첫 1시간 뒤로」 조건이 빠져 있다.

**[처리담당]** 수용. 시작 값을 34,328·6,516 KiB로, 99% 값을 0.53 ms 이하로 고치고 TASK-060에 「첫 1시간 뒤로」를 넣었다.

### RV-473 — `one-lock.patch` 향후 제품화 시 필요한 정적 안전 전제

**[리뷰어]** [one-lock.patch](../perf_runs/task060-lock-2026-12-24/one-lock.patch)의 락 순서(`ledger → subs → sub.state`), `held` 지연 Drop, `ack_all` 부분 실패 `publish()`, `record_item` 보존식은 모두 안전하다. 다만 추후 제품 반영 시 ① [hub.rs:852-855](../../../crates/dot-logger/src/adapters/remote/hub.rs#L852-L855) `RemoteHub::find` 주석("반드시 `ledger` 전에 호출")을 갱신하지 않으면 모방 코드에서 재진입 데드락 위험이 생길 수 있고, ② `count == 8` / `count > 8` 폴백 경계 및 `held` 지연 Drop 직접 단위 시험(및 `debug_assert_eq!(record.payload_len, payload.len())`)이 필요하다. 이를 `lock report.md` 「제품에 넣으려면 더 볼 것」에 남겨 두는 것이 안전하다.

**[처리담당]** 수용. 두 전제를 「제품에 넣으려면 더 볼 것」에 넣었다.

### RV-474 — 스크립트 로컬 경로·`summary.py` 입력 형식 및 미수록 근거 경계

**[리뷰어]** [compare.sh:7](../perf_runs/task060-lock-2026-12-24/compare.sh#L7)·[summary.py:4](../perf_runs/task060-lock-2026-12-24/summary.py#L4)에 `/data/build/s1cmp` 로컬 경로가 남아 있고 `summary.py`는 `runs.jsonl.gz`를 직접 읽지 못한다. 또한 `soak.json.gz` 실행 바이너리의 `9ec5d34b` 커밋 일치(해시 미기록) 및 `EV-184`의 시제품 977 Pass 시험 로그는 원자료에 수록되지 않았다.

**[처리담당]** 수용. `summary.py`가 `runs.jsonl.gz`를 직접 읽게 바꾸고, 측정 PC 경로와 남기지 않은 근거(비교 실행 파일의 해시, 시험 로그)를 적었다. 4시간 시험의 실행 파일 해시는 뒤에 적었다고 밝혔다.

### 후속 의견 (지적 외 참고)

1. [one-lock.patch:101, 115-128, 156](../perf_runs/task060-lock-2026-12-24/one-lock.patch#L101)은 다중 구독(`2 <= count <= 8`) 시 단일 `ledger` 락 안에서 구독마다 `Chunk::single`의 전체 payload CRC32 재계산 + `Vec` 할당을 반복하므로, 향후 제품화 시 CRC32 사전 1회 계산 등 보유 시간 단축 여지를 함께 검토할 것을 권한다.
2. [one-lock.patch](../perf_runs/task060-lock-2026-12-24/one-lock.patch)는 `HubLockHold` 구간에 `subs.lock()` 시간이 포함되고 분모(`HubLockHold.count`)가 2.4배 줄어 시도당 경합률(`contended%`)은 상승한다(64 B `17.0% → 29.6%`, 4 KiB `8.5% → 13.7~14.6%`; 기록당 경합 횟수는 감소). 추후 비교 시 지표 정의에 유의할 필요가 있다.

**[처리담당]** 둘 다 시제품을 제품에 넣기로 할 때 본다.

## 5. 독립 검증 근거 및 미실행 경계

- **실행·통과한 검증 (`37d02832`, 2026-12-24 04:10~04:22 KST):**
  - `git diff c096b41a..37d02832 -- crates/ tests/ src/ vendor/ scripts/`로 제품·시험 코드 변경 0건 확인.
  - `flock /tmp/dot-logger-measure.lock cargo fmt --check` — exit 0.
  - 정적·원자료 전수 대조: `soak.json.gz`, `rss-kib.txt`(240행), `runs.jsonl.gz`(100회), `tests/throughput/src/{observe,run,client}.rs` 메모리 산식(`NetSample` 128 B + `TelSample` 64 B = 192 B/s, `[Seen; 2]` 1 bit/rec), `one-lock.patch` vs `crates/dot-logger/src/adapters/remote/{hub,ledger,server,types,ledger_tests}.rs`·`logger/remote.rs` 전수 락 순서·Drop·보존식 감사, 위생 검사(IP·이메일·사용자 홈 경로 0건).
- **미실행 검증:** 제품 코드 변경이 없어 전체 `cargo test`·`clippy`·Miri·Windows/macOS CI 재실행 및 `one-lock.patch` 적용 후 테스트·다중 구독 실측은 미실행. `/data/db` 미접근.

## 6. 1차 재확인 (2026-12-24)

- **검토 범위:** `git diff 99976786..6a1a5c63` (7개 파일 34줄 추가·29줄 삭제, 문서·`summary.py`만 변경, `crates/`·`tests/`·`src/`·`vendor/`·`scripts/` 제품 코드 변경 0건 확인).
- **항목별 확인:**
  - **RV-470 (`6a1a5c63`):** [CHANGELOG.md:382-384](../../../CHANGELOG.md#L382-L384)(`ran once for 4 hours without a loss: 20,040 records/s of 256 B and 64 KiB (7.7 MB/s), a 128-record window, one subscriber, loopback without TLS, on Linux`) 및 [release_note.md:103](../../07_delivery/release_note.md#L103) K14(`4시간 시험 1회는 유실 0(h6 섞음 20,040건/s·7.7 MB/s, 창 128칸, 루프백·TLS 없음·구독자 1, Linux, EV-184)`) 모두 실제 조건 반영 확인 — **Resolved**.
  - **RV-471 (`6a1a5c63`):** [task060-lock-2026-12-24/report.md:5, 24-27](../perf_runs/task060-lock-2026-12-24/report.md#L5-L27)에 4 KiB 이중봉(짧은 7·8회 / 긴 13·12회, 13/20 cross-regime, 군별 유실 중앙값 844 vs 822·611 vs 300, 원인 미확정), 전 50쌍 기록당 경합 감소(`4 KiB 창 128 0.43→0.29~0.31회`, `64 B 0.85→0.62회`), 첫 1초 유실 감소 회차(`64 B 15/20, 4 KiB 창 128 11/20, 창 256 6/10`) 반영 확인 및 `runs.jsonl.gz` 50쌍 직접 교차 검증 일치(`50/50` 전수 감소) — **Resolved**.
  - **RV-472 (`6a1a5c63`):** [task060-soak-2026-12-23/report.md:19-21](../perf_runs/task060-soak-2026-12-23/report.md#L19-L21) 시작 RSS `34,328`·`6,516 KiB` 및 창 점유 99% `0.53 ms 이하` 정정, [TASK-060.md:176](../../04_implementation/tasks/TASK-060.md#L176) `첫 1시간 뒤로 시간당 675 KiB` 보강 확인 — **Resolved**.
  - **RV-473 (`6a1a5c63`):** [task060-lock-2026-12-24/report.md:34-35](../perf_runs/task060-lock-2026-12-24/report.md#L34-L35)에 `RemoteHub::find` 주석 규칙 갱신 및 구독 8/9 경계·마지막 핸들 지연 Drop 시험 필요 기재 확인 — **Resolved**.
  - **RV-474 (`6a1a5c63`):** [summary.py](../perf_runs/task060-lock-2026-12-24/summary.py)의 로컬 기본 경로 제거 및 `runs.jsonl.gz` 직접 읽기 수정 확인(`python3 summary.py runs.jsonl.gz` 직접 실행해 5묶음 100회 전원 정상 출력 확인). [task060-lock-2026-12-24/report.md:38](../perf_runs/task060-lock-2026-12-24/report.md#L38) 측정 PC 경로·비교 실행 파일 해시 및 시제품 시험 로그 미수록 명시, [task060-soak-2026-12-23/report.md:9](../perf_runs/task060-soak-2026-12-23/report.md#L9) S3 동일 실행 파일 해시(`0c297213440d4f77`, S3 `report.md:13`과 일치, 사후 기재) 명시 확인 — **Resolved**.
  - **후속 의견 2건:** 현재 시제품이 제품에 미반영이므로 추후 제품화 시 검토하는 것으로 처리담당 기록 확인(비차단).
- **검증 경계:** `git diff` 제품 코드 0건 확인, `python3 summary.py runs.jsonl.gz` 실행 및 `runs.jsonl.gz` 50쌍·S3 해시 교차 검증 완료. 제품 코드 변경이 없어 `cargo test`·`clippy`·Miri·CI·`one-lock.patch` 적용 시험은 미실행(`/data/db` 미접근).
- **1차 재확인 판정:** **Pass** (신규·잔여 P1 0건, P2 0건, P3 0건). 상태를 `Resolved`로 전환.
