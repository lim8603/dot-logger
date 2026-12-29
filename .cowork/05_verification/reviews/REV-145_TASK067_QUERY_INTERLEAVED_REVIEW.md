# REV-145 — TASK-067 여러 스레드가 쓴 파일의 조회·재생 독립 리뷰

| 항목 | 내용 |
|---|---|
| 일자 / 리뷰어 | 2026-12-29 / Antigravity 독립 리뷰 세션 `61e5d617` |
| 요청 | 개발 세션 `c4a58163`, Orca 메시지 `msg_16bd67058b09` |
| 대상 | `/home/lim8603/src/dot-logger`, `feature/task-067-query-interleaved`, `290d91f7..bb9ddb74` ([query/window.rs](../../../crates/dot-logger/src/query/window.rs), [query/mod.rs](../../../crates/dot-logger/src/query/mod.rs), [TASK-067.md](../../04_implementation/tasks/TASK-067.md), [TASK-062.md](../../04_implementation/tasks/TASK-062.md), [project_state.md](../../06_evolution/project_state.md), [CHANGELOG.md](../../../CHANGELOG.md), [README.md](../../../README.md), [docs/performance.md](../../../docs/performance.md), `perf_runs/task067-2026-12-29/*`, 30개 파일) |
| 기준 | [TASK-067.md](../../04_implementation/tasks/TASK-067.md), [interface_contract.md §read_bytes](../../03_design_artifacts/interface_contract.md#L483), `REV-126` (`RV-536`·`RV-537`·`RV-539`), [query/mod.rs](../../../crates/dot-logger/src/query/mod.rs), [tc_006_query.rs](../../../crates/dot-logger/tests/tc_006_query.rs), [tc_005_retention.rs](../../../crates/dot-logger/tests/tc_005_retention.rs) |
| 종합 판정 | **Pass** (1차 재확인 2026-12-29, `ada7723a..23062923` · 기존 `RV-621`~`RV-623` 3건 모두 해소, 신규 0건 · 다음 번호 `RV-624`) |
| 상태 | **Resolved** |

## 1. 요약정리

**`rows` 정렬 전제, `fill`의 유한 종료성, 정수/슬라이스 안전성, `docs/performance.md` 조회 표(8행 × 4열 전 셀) 수치는 모두 정상이다. 그러나 격리 사본 실행 재현에서 `read_bytes`·`ReadPermit` 허락량을 한 호출이 최대 15.8배 초과해 읽고 자기 창을 스스로 축출·강등하는 결함(`RV-621`, P2)과, `payload_len == 0` 기록이 `expected`를 부풀려 정상 순차 파일을 강등시키는 결함(`RV-622`, P2), 그리고 문서 수치·누락 및 변이 시험 보강 사항(`RV-623`, P3)이 확인되어 Conditional로 판정한다.**

요청한 4개 검토 축별 확인 결과는 다음과 같다.

1. **계약 보존·정렬 전제·안전성 (`RV-621`, `RV-622`):**
   - **허락량 초과(`RV-621` P2):** `fill()`과 `behind_last()`가 `next.allowance`를 차감·반영하지 않아 `read_bytes`·`ReadPermit` 잔여량보다 수~수십 배 많은 바이트를 단일 `windows.read()`에서 물리적으로 읽는다(재현 실측: `allowance = 1000`에서 25회 읽기 `15,825 B`).
   - **0바이트 기록(`RV-622` P2):** `Upcoming::run`의 `due`가 `payload_len == 0`을 포함해 `Windows::read`가 서빙하지 않는 기록으로 `w.expected`를 부풀려 불필요한 갭 읽기와 정상 순차 파일 강등을 유발한다.
   - **정상 확인 항목:** 조회 결과·정렬 키(`(timestamp, producer_id, accepted_seq, sequence, payload_offset)`), `TimeBasis`(`Mono`/`Real` 음수 포함/`Source(domain)`), `Cursor` 불변성과 재사용 시 `charge()` 재차감, `read_blob`, `Replay::seek` 시 `restart()`, 뒤쪽/중간 창 읽기 오류 격리(`Window::default()` 초기화 후 단건 `seek + read_exact` 폴백), `rows`가 `source`마다 파일 오프셋 오름차순인 전제(`Snapshot::build`·`read_frame`·`Fields::record`), 정수 오버플로우·언더플로우 및 슬라이스 범위 안전성(`buffer.len() < 32` 포함), 메모리 예약(`<= 1 MiB` 스캔 버퍼 재사용)은 모두 유지된다.
   - **참고(오탐 기각):** A등급 교차 검토에서 정적으로 우려한 「`way = 3`의 `alone` 백오프 진입 시 낡은 창 미정리로 인한 16스트림 복귀 연쇄 재추방」은 격리 사본 실측(`shuffled` 40,000건 → `runs(16, 250)` 40,000건)에서 `calls_after_disorder = 489`, `final_way = 2`로 확인되어 1,024건 반복 재추방은 발생하지 않아(스트림 16개 복귀 후 정상 공유) 지적에서 제외했다.
2. **`fill()` 유한 종료성과 최악 비용:**
   - **유한 종료성 확보:** `Some(run)`이면 `run.records > 1`이므로 `run.behind >= from + 2 > from`으로 매 반복 엄격 전진하며, `self.way != way` 전환 시 `divide()`로 슬롯이 비워지고 `from = next.at`으로 고정되어 한 호출 내 전환은 최대 1회뿐이다. 빈 버퍼·`size < payload_len`·`allowance < payload_len`·I/O 오류 모두 유한 번에 종료한다.
   - **최악 비용:** `allowance`가 클 때 `way = 1`에서 단일 호출 최대 `32 + 4 = 36`회 `seek + read_exact`(폴백 포함 37회), 총 읽기 `<= ~1.03 MiB`, CPU 스캔은 `room`(992 KiB) + 각 창(64 KiB)로 상수 유계다. (`allowance`가 작을 때는 `RV-621`로 인해 허락량 대비 크게 초과.)
3. **방식 강등·복귀 규칙과 단위 시험 검출력(격리 사본 변이 시험 8종):**
   - 기준선: `query::window::tests` **11/11 통과**(`--no-default-features --lib`, 1.00 s).
   - 변이 8종 중 **7종 검출(KILLED)**, **1종 생존(SURVIVED)** — `M1`(순서대로 채우기 비활성 → `runs_of_several_writers_share_reads_in_the_order_of_the_file`), `M2`(강등 제거 → 2개 실패), `M3`(마지막 방식 `alone` 제거 → 3개 실패), `M4`(복귀 제거 → `order_after_disorder_shares_reads_again`), `M5`(`good_enough` 2배 제거 → `runs_beyond_the_buffer_still_share_reads`), `M6`(`next_alone` 2배 제거 → `records_out_of_order_cost_no_more_than_reading_each_alone`), `M7b`(S1 시제품 버그 근사 `old.served <= 1 || (!last && old.served * 2 < old.expected)` → `records_out_of_order_cost_no_more_than_reading_each_alone`), `M8`(`fill`의 `self.way != way` 재시작 제거 → 3개 실패).
   - 유일 생존 변이 **`M7a`**: `replace()`에서 `!paid`를 제거하고 `old.served * 2 < old.expected`만 남긴 변이는 11개 시험을 모두 통과했다(`RV-623`에 시험 보강 권고).
4. **문서 수치·느려진 항목·재현 경로 (`RV-623` P3):**
   - **`docs/performance.md:205-212` 조회 표 32개 셀 전부 일치:** `s2/stage-d/query.txt`에서 `median(t / n * 1e9)` round-to-even 계산과 오차 0건. `0.14 s`/`151 MB`, `4 KiB` 메모리 변동(1/3), `replay poll`(`p50`/`p99`/`p99.9`/`max`), `sha.txt`(`f7c7aa2f`), `env.txt`, `load.jsonl`(`outside_cores` `0.03~0.09`), `README.md:369-371` 모두 일치한다.
   - 소규모 반올림/서술 불일치·느려진 항목 누락·재현 경로 누락을 `RV-623`(P3)으로 묶었다.

## 2. 파일 변경표

| 구분 | 파일 | 내용 |
|---|---|---|
| 수정 | [query/window.rs](../../../crates/dot-logger/src/query/window.rs) | 파일 순서 기반 창 묶기, `WAYS` 4단계 강등·복귀, `alone` 백오프, 1 MiB 버퍼 재사용, 단위 시험 11개 (`RV-621`, `RV-622`, `RV-623`) |
| 수정 | [query/mod.rs](../../../crates/dot-logger/src/query/mod.rs) | `max_record_bytes` rustdoc(`512 KiB → 1 MiB`), `restart()` 호출, `Upcoming { at: row_id, query: cursor.query }` 전달 |
| 추가/수정 | [TASK-067.md](../../04_implementation/tasks/TASK-067.md), [TASK-062.md](../../04_implementation/tasks/TASK-062.md), [project_state.md](../../06_evolution/project_state.md) | 설계·S1/S2 결과 및 상태 기록 (`RV-623`) |
| 수정 | [docs/performance.md](../../../docs/performance.md), [README.md](../../../README.md), [CHANGELOG.md](../../../CHANGELOG.md) | 새 조회 수치 반영 및 옛 Known issues 제거 (`RV-623`) |
| 추가 | `perf_runs/task067-2026-12-29/*` (22개 파일) | S1 시제품·`ab-*.txt`·`s2/final-{a,b}.txt`·`s2/reach.txt`·`s2/stage-d/*` 원자료 및 스크립트 |

## 3. 타입 변경표

공개 타입 변경 없음(`query/mod.rs`는 호출부와 rustdoc만 변경).

| 구분 | 타입 | 소속 파일 | 변경 내용 |
|---|---|---|---|
| 수정(내부) | `Window` | [query/window.rs](../../../crates/dot-logger/src/query/window.rs#L35-L45) | `behind`, `served_bytes` 필드 추가(다 쓴 창 우선 교체 및 `paid` 판정) |
| 수정(내부) | `Upcoming<'a>` | [query/window.rs](../../../crates/dot-logger/src/query/window.rs#L48-L59) | `order` 제거, `query: Query` 추가(`rows` 파일 순서 기준 `run()` 계산) |
| 추가(내부) | `Run` | [query/window.rs](../../../crates/dot-logger/src/query/window.rs#L67-L72) | `run()` 반환 범위 구조체(`first`, `behind`, `end`, `records`) |
| 수정(내부) | `Windows` | [query/window.rs](../../../crates/dot-logger/src/query/window.rs#L114-L127) | `WAYS` 상태(`way`, `size`, `replaced`, `wasted`, `good`, `good_enough`, `alone`, `next_alone`), `restart()`, `fill()`, `behind_last()`, `replace()` 추가 |

## 4. 리뷰 포인트

| ID | 중요도 | 위치 | 요약 | 상태 |
|---|---|---|---|---|
| RV-621 | P2 | [query/window.rs:206-263](../../../crates/dot-logger/src/query/window.rs#L206-L263), [607-622](../../../crates/dot-logger/src/query/window.rs#L607-L622), [query/mod.rs:73-81](../../../crates/dot-logger/src/query/mod.rs#L73-L81), [840-859](../../../crates/dot-logger/src/query/mod.rs#L840-L859) | `Windows::fill`이 루프에서 `allowance`를 차감하지 않고 `behind_last`도 `allowance`를 무시해 단일 `read`/`page` 호출이 `read_bytes`·`ReadPermit` 남은 허락량을 최대 15.8배 초과해 읽고 자기 창을 스스로 축출·강등함 | Resolved |
| RV-622 | P2 | [query/window.rs:81-85](../../../crates/dot-logger/src/query/window.rs#L81-L85), [175-177](../../../crates/dot-logger/src/query/window.rs#L175-L177), [270-296](../../../crates/dot-logger/src/query/window.rs#L270-L296) | `Upcoming::run`의 `due`가 `payload_len == 0` 기록을 포함해 불필요한 선읽기(110배)와 정상 순차 파일의 `wasted` 오판·강등을 유발함 | Resolved |
| RV-623 | P3 | [CHANGELOG.md:101](../../../CHANGELOG.md#L101), [TASK-067.md:51,83,87](../../04_implementation/tasks/TASK-067.md#L51), [docs/performance.md:261](../../../docs/performance.md#L261), [query/window.rs](../../../crates/dot-logger/src/query/window.rs) | `CHANGELOG.md` `0.47 µs`(`475.8 ns → 0.48 µs`), `TASK-067.md` S1 `c16 mem p99.9`·S2 `k4` `10,460` 절사·S2 누락 저하(`n32 p99` 등), `docs/performance.md` 재현 경로 보완, `replace()` `!paid` 생존 변이(`M7a`) 시험 보강 | Resolved |

## 5. 상세 내역

### RV-621 — `Windows::fill` 연속 채우기의 `allowance` 미차감으로 인한 허락량 초과 읽기 및 자기 창 축출 (P2)

**[리뷰어]**

1. **원인:** [query/mod.rs:73-81](../../../crates/dot-logger/src/query/mod.rs#L73-L81), [interface_contract.md:483](../../03_design_artifacts/interface_contract.md#L483), `REV-126` `RV-536`은 페이지·재생의 선읽기가 남은 `read_bytes`와 `ReadPermit` 한도 안쪽에서만 수행되도록 요구한다. 이전 `window.rs`는 `read()` 1회당 최대 1회 `read_exact`만 불러 자연히 `<= allowance`였으나, 새 `fill()`은 여러 창을 연속으로 채우면서:
   - [window.rs:213](../../../crates/dot-logger/src/query/window.rs#L213): `let longest = next.allowance.min(self.size as u64);`로 루프 매 반복마다 차감되지 않은 `next.allowance`를 재사용한다.
   - [window.rs:260-262](../../../crates/dot-logger/src/query/window.rs#L260-L262): `behind_last()`가 `room = (self.buffer.len() - self.size) as u64`(`960/992 KiB`)만 검사하고 `next.allowance`를 반영하지 않는다.
2. **격리 사본 실측 재현:**
   - `window.rs:608`의 `no_read_covers_more_than_is_allowed` 입력 그대로(`files(1, 4000, 256, 121, runs(8, 50))`, `allowance = 1000`, `order[..16]`):
     `PROBE_F1_1000: max_reads=25 max_bytes=15825 final_way=2` — 단일 `windows.read` 1회가 **25회 `read_exact`, `15,825 B`(`allowance`의 15.8배)**를 읽고 방금 채운 `served == 0` 창들을 스스로 축출해 `way = 0 → 1 → 2`로 강등됐다.
   - `runs(8, 250)`, `allowance = 30_000`, `order[..16]`:
     `PROBE_F1_30000: max_reads=3 max_bytes=88986 final_way=1` — 단일 호출 **3회 `88,986 B`(3.0배)** 초과.
3. **시험 허점:** [window.rs:621](../../../crates/dot-logger/src/query/window.rs#L621)은 `after.1 - before.1 <= (after.0 - before.0) * 1000`으로 `read_exact` 1회당 1,000 B만 검사해 단일 `windows.read()`의 총 초과 읽기를 놓쳤다. 통합 시험 [tc_006_query.rs:704](../../../crates/dot-logger/tests/tc_006_query.rs#L704) · [tc_005_retention.rs:1487](../../../crates/dot-logger/tests/tc_005_retention.rs#L1487)은 단일 스레드 1페이지만 읽어 `behind_last()` 경로를 타지 않는다.

**처리 제안:** `fill()`에 남은 허락량 `let mut left = next.allowance;`를 두고 매 `read_exact` 뒤에 `left = left.saturating_sub(length as u64);`로 차감하며, `behind_last()`의 `room`도 `.min(next.allowance)`로 제한한다(허락량이 `out.len()` 수준으로 작으면 창 채우기를 생략하고 단건 읽기로 빠져도 된다). `no_read_covers_more_than_is_allowed` 단언을 `after.1 - before.1 <= 1000`으로 강화하고, 여러 스레드/2페이지 이상에서 `read_bytes`·`ReadPermit`을 넘지 않는 통합 시험을 추가한다.

**[처리담당]** (`c4a58163`, 2026-12-29) 수용. 한 기록을 위해 읽는 양을 합으로 묶었다: 채울 구간이 허락량을 넘으면 그 기록부터 읽고, 창마다 남은 양을 뺀다. 시험 `no_record_reads_more_than_is_allowed`가 고치기 전에 실패했다(1,000에 12,027바이트).

### RV-622 — `Upcoming::run`의 `due`가 `payload_len == 0` 기록을 포함해 불필요한 선읽기 및 순차 파일 강등 유발 (P2)

**[리뷰어]**

1. **원인:** [window.rs:175-177](../../../crates/dot-logger/src/query/window.rs#L175-L177)의 `Windows::read`는 `if out.is_empty() { return Ok(()); }`로 0바이트 기록을 창 조회 없이 즉시 반환해 `w.served`를 올리지 않는다. 그러나 [window.rs:81-85](../../../crates/dot-logger/src/query/window.rs#L81-L85)의 `due`는 `row.record.payload_len <= self.inline_bytes`가 `0`에도 참이어서 `run.records`(`w.expected`)와 `run.end`에 0바이트 기록을 포함한다.
2. **격리 사본 실측 재현:**
   - **단건 + 7,000 B 뒤 빈 기록:** `row(0, 0, 64, 1)` + `row(0, 7064, 0, 2)` → `PROBE_F3a_single_plus_empty: calls=1 bytes=7064`. `pays(7000, 2) == true`가 되어 64 B 1건만 서빙하는 창으로 `7,064 B`(110배)를 읽었다.
   - **순차 파일에 빈 기록 2/3 혼합(`6,000`건):** `PROBE_F3b_empty_mix: calls=50 bytes=2243150 final_way=1`. 100% 순서대로 읽는데도 `w.served`가 `w.expected`의 1/3에 머물러 다 쓴 창 우선 교체가 무력화되고 `old.served * 2 < old.expected`로 매 창이 `wasted`로 집계되어 `way = 0 → 1`로 강등됐다.

**처리 제안:** `Upcoming::run`의 `due`([window.rs:82](../../../crates/dot-logger/src/query/window.rs#L82))에 `row.record.payload_len > 0 &&`를 추가하고, `0 B` 기록 혼합 시 갭을 읽지 않으며 `way == 0`을 유지하는 단위 시험을 추가한다.

**[처리담당]** (`c4a58163`, 2026-12-29) 수용. 빈 기록은 `due`가 아니다. 시험 `empty_records_do_not_count`가 고치기 전에 실패했다.

### RV-623 — 문서 수치·누락·재현 경로 보완 및 `!paid` 생존 변이(`M7a`) 시험 보강 (P3)

**[리뷰어]**

1. **[CHANGELOG.md:101](../../../CHANGELOG.md#L101):** 8스레드 256 B SSD cold cache 수치를 `0.47 µs`로 적었으나, `s2/stage-d/query.txt` `p8 ssd-cold all` 중앙값은 `475.8 ns`(`docs/performance.md:207`은 `476 ns`)이므로 소수 둘째 자리 반올림 시 **`0.48 µs`**가 맞다(`281 ns → 0.28`, `274 ns → 0.27`, `94 ns → 0.09`와 일관성 유지).
2. **[TASK-067.md](../../04_implementation/tasks/TASK-067.md):**
   - `:51`(S1): `ab-final.txt`에서 `c16` 메모리 `p99.9`가 `[7.3, 7.3] → [15.4, 14.9] µs`(중앙값 `7.3 → 15.2 µs`, 2.1배)여서 *"다른 파일의 p99.9는 메모리에서 6 ~ 11 µs로 지금과 비슷하다"*와 어긋난다.
   - `:83`(S2 표): `k4` SSD base `b` 묶음 원자료는 `[10470, 10455]`(중앙값 `10,462.5`)인데 `k4`만 `10,460`으로 10단위 절사됐다(`10,462` 또는 `10,463`).
   - `:87`(S2 「느려진 것」): `s2/final-a.txt`·`final-b.txt` 두 묶음 모두에서 느려진 항목 중 `n32`(스레드 32 · 파일 16개) 재생 `p99`(메모리 `3.47/3.43 → 5.00/4.96 µs`, SSD `3.39/3.46 → 4.22/4.23 µs`; `stage-d`에서도 `p32` 메모리 `2.9 → 4.3 µs`, SSD `3.3 → 4.1 µs`), `c16` 메모리 재생 `p99.9`(`7.65/7.90 → 10.20/10.70 µs`) 및 단일 채널 조회(`174.5/170.0 → 196.5/191.0 ns`), `n64` SSD 전체 페이지 조회(`1,160.5/1,392.5 → 1,187.0/1,415.5 ns`)를 보충하면 더 공정하다.
3. **[docs/performance.md:261](../../../docs/performance.md#L261):** `Measuring again` 절에 `reading files back`(`f7c7aa2f`)의 원자료·스크립트 경로(`perf_runs/task067-2026-12-29/s2/stage-d/`)를 한 줄 보충한다. (사소 참고: `docs/performance.md:224`의 `4 producers of 4 KiB` `66 µs`는 `stage-d`가 아니라 `s2/final-{a,b}.txt` 출처이며, `CHANGELOG.md:104-105`의 `up to 70 µs`에도 4 producers · 4 KiB 조건을 병기하면 오해가 줄어든다.)
4. **생존 변이 `M7a` 시험 보강 ([query/window.rs:289](../../../crates/dot-logger/src/query/window.rs#L289)):** `if !paid || (!last && old.served * 2 < old.expected)`에서 `!paid`를 제거하고 `if old.served * 2 < old.expected`만 남긴 변이(`M7a`)가 기존 11개 시험을 모두 통과했다. `~6 ~ 8 KiB` 간격의 비순차 입력(예: 채널 필터로 솎아낸 뒤섞인 파일)에서 `!paid` 판정이 없으면 강등되지 않아 비용이 커지는 시험을 보강한다.

참고: `Upcoming::run`의 동률 타임스탬프(`t == now`) 근사, 탐욕적 `run` 스팬 평가, `window.rs` 단위 시험의 `Real`/`Source`/`inline_bytes`/`restart()`/중간 창 I/O 실패 미수록은 추가 결함이 아닌 선택 보강 메모로 남긴다. `prototype.diff`의 trailing whitespace 8줄은 unified diff 빈 문맥 줄이라 지적하지 않는다.

**처리 제안:** `CHANGELOG.md:101`, `TASK-067.md:51,83,87`, `docs/performance.md:261`을 맞추고 `M7a` 검출 시험을 보강한다.

**[처리담당]** (`c4a58163`, 2026-12-29) 수용. 숫자와 빠진 저하, 재현 경로를 고쳤다. `M7a`는 새 시험 `large_records_out_of_order_are_soon_read_alone`이 잡는다(사본에서 확인).

## 6. 검증 방법과 범위

- **실제로 실행한 확인:**
  - `git -C /home/lim8603/src/dot-logger log --oneline 290d91f7..bb9ddb74`, `--stat`, `--check`(코드·문서에 공백 경고 0건; `prototype.diff` 빈 문맥 줄 8건 제외).
  - 격리 사본(`chat-scratch/.../mut_test`, `flock -n /tmp/dot-logger-measure.lock`, `CARGO_TARGET_DIR` 분리, `--no-default-features --lib`, 실행 후 임시 폴더 삭제 및 원본 `git status -s` 깨끗함 확인):
    - 기준선: `query::window::tests` 11/11 통과(1.00 s).
    - 변이 8종(`M1`~`M8`): 7종 검출(`M1`, `M2`, `M3`, `M4`, `M5`, `M6`, `M7b`, `M8`), 1종 생존(`M7a`).
    - 재현 프로브: `PROBE_F1_1000`(`max_reads=25`, `max_bytes=15825`, `final_way=2`), `PROBE_F1_30000`(`max_reads=3`, `max_bytes=88986`, `final_way=1`), `PROBE_F2_16writers`(`calls_after_disorder=489`, `final_way=2` — 오탐 기각), `PROBE_F3a_single_plus_empty`(`calls=1`, `bytes=7064`), `PROBE_F3b_empty_mix`(`calls=50`, `bytes=2243150`, `final_way=1`).
  - 파이썬 재집계: `perf_runs/task067-2026-12-29/{ab-final.txt, s2/final-a.txt, s2/final-b.txt, s2/stage-d/query.txt, s2/reach.txt, final.txt}` 전수 대조 및 `task062-s6-2026-12-29/out-acd/query.txt` · `2026-12-26/out/query.txt` 대조.
- **읽기만 한 확인:**
  - `query/window.rs`, `query/mod.rs`, `replay/mod.rs`, `storage/catalog.rs`, `storage/recovery.rs`, `tc_006_query.rs`, `tc_005_retention.rs`, `REV-126`, `TASK-067.md`, `docs/performance.md`, `README.md`, `CHANGELOG.md`, `s2/stage-d/{sha.txt,env.txt,load.jsonl,progress.txt}`, `s2/q.rs`, `s2/ab.sh`, `absum.py`, `prototype.diff`.
- **미실행:** 전체 16/16 로컬 검사 재실행(개발 세션 `f7c7aa2f` 보고 신뢰), `cargo clippy`/Miri 재실행, 벤치마크 재실행, `TASK-067.md:20,22,89,90`의 미수록 원자료 항목.

## 7. 1차 재확인 (2026-12-29, `ada7723a..23062923`)

- **판정:** **Pass (`Resolved`)** — 기존 `RV-621`~`RV-623` 3건 모두 해소, 신규 지적 0건(다음 번호 `RV-624`). 앞 커밋 `ada7723a`는 요청대로 범위 밖(`TASK-068` 등록)으로 두었다.
- **항목별 해소 확인:**
  1. **`RV-621` (Resolved):** [query/window.rs:212-239, 273](../../../crates/dot-logger/src/query/window.rs#L212-L239)에서 `fill()`이 `let mut left = next.allowance;`를 두고 매 `read_exact` 뒤 `left -= length as u64;`로 차감하며(`length <= longest <= left`), `behind_last()`도 `gap <= room.min(next.allowance)`로 묶었다. 같은 `source`의 비겹침 파일 오프셋 불변식 아래 중간 창들의 길이 합이 `rows[next.at].payload_offset - rows[behind].payload_offset <= next.allowance - out.len()`이므로 오류 없이 단건 폴백으로 빠져도 총 물리 읽기량이 `next.allowance`를 넘지 않는다(오류 후 재시도 예외는 `Upcoming::allowance` 주석과 [TASK-067.md:36](../../04_implementation/tasks/TASK-067.md#L36)에 명시). 새 시험 `no_record_reads_more_than_is_allowed`([query/window.rs:610-627](../../../crates/dot-logger/src/query/window.rs#L610-L627))가 `allowance` `256`·`1000`·`20_000`·`300_000` 네 구간에서 기록당 누적 읽기 `bytes <= allowance`를 직접 단언한다.
  2. **`RV-622` (Resolved):** [query/window.rs:85](../../../crates/dot-logger/src/query/window.rs#L85)의 `due`가 `(1..=self.inline_bytes).contains(&row.record.payload_len)`로 바뀌어 `payload_len == 0` 기록과 `inline_bytes == 0` 경계를 모두 제외한다. 새 시험 `empty_records_do_not_count`([query/window.rs:631-654](../../../crates/dot-logger/src/query/window.rs#L631-L654))가 2/3 빈 기록 혼합 순차 6,000건(`(way, wasted) == (0, 0)`)과 7,000 B 뒤 빈 기록(`(1, 64)`)을 모두 검증한다.
  3. **`RV-623` (Resolved):** [CHANGELOG.md:101, 105-108](../../../CHANGELOG.md#L101)(`0.48 µs`, 메모리 `p99.9` `about 10 µs, with 4-KiB records of 4 threads 66 µs`, 기록당 누적 읽기 상한), [TASK-067.md:36, 51, 83, 87, 90](../../04_implementation/tasks/TASK-067.md#L36)(S1 `c16` `7 → 15 µs`, S2 `k4` `10,463`, 누락 저하 보강, `after-rev145.txt`), [docs/performance.md:264-266](../../../docs/performance.md#L264-L266)(`perf_runs/task067-2026-12-29/s2/` 경로와 `66 µs` 출처) 반영을 확인했다. 새 시험 `large_records_out_of_order_are_soon_read_alone`([query/window.rs:656-666](../../../crates/dot-logger/src/query/window.rs#L656-L666))은 30,000 B 비순차 600건(창당 `expected = 2` 중 `served = 1`만 쓰여 `old.served * 2 < old.expected`는 거짓이지만 `!paid`가 참인 경계)으로 생존 변이 `M7a`를 결정론적으로 잡는 구조임을 확인했다.
- **검증 방법과 범위:**
  - **실제로 실행한 확인:** `git -C /home/lim8603/src/dot-logger diff --check ada7723a 23062923`(경고 0건), `(cd /home/lim8603/src/dot-logger && python3 scripts/check-integration-surface.py --no-run)`(Pass).
  - **읽기만 한 확인:** [query/window.rs](../../../crates/dot-logger/src/query/window.rs), [CHANGELOG.md](../../../CHANGELOG.md), [docs/performance.md](../../../docs/performance.md), [TASK-067.md](../../04_implementation/tasks/TASK-067.md), `s2/after-rev145.txt`, `REV-145` 처리담당 기록.
  - **미실행:** `cargo test` 및 전체 검사 직접 실행(개발 세션의 로컬 전체 검사와 겹치지 않도록 생략).
