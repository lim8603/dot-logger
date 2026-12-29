# REV-142 — TASK-066 판정 자료 추가분(`rosbag2` 캐시 · 최대 호출 시간) 독립 리뷰

| 항목 | 내용 |
|---|---|
| 일자 / 리뷰어 | 2026-12-29 / Antigravity 독립 리뷰 세션 `61e5d617` |
| 요청 | 개발 세션 `c4a58163`, Orca 메시지 `msg_f6ff9ba94909` |
| 대상 | `/home/lim8603/src/dot-logger`, `feature/task-066-remeasure`, `fc5acc8a..97e72691` (10개 파일, +300 / -18, 제품 코드 변경 없음) |
| 기준 | [TASK-066](../../04_implementation/tasks/TASK-066.md) 단계 · 「기준 (재기 전에 정함)」, [TASK-064 측정 계획](../perf_runs/task064-2026-12-26/plan.md) 「재는 방법」, [REV-141](REV-141_TASK066_VERDICT_REVIEW.md) |
| 종합 판정 | **Pass** (1차 재확인 2026-12-29, `97e72691..9c8f825d`) · 기존 `RV-617` 1건 해소, 신규 0건 (다음 번호 `RV-618`) |
| 상태 | **Resolved** |

## 1. 요약정리

**`fc5acc8a..97e72691`에서 새로 추가된 「rosbag2의 캐시를 켜면」 절(`cache.jsonl` 36행 · `more-cache.jsonl` 54행 · `more-cache-first.jsonl` 17행)과 「부르는 쪽이 겪는 시간」의 `가장 큰 값(10 µs / 1 ms)` 열 및 권고 1번의 최대 호출 시간(`more.jsonl` 126행)은 원자료 독립 재집계와 수치 오차 없이 100% 일치한다.** 사전 기준의 네 비율(`1.32 · 1.32 · 1.22 · 1.22`, 기준 3번 — Human 판정)도 변경되지 않았다.

다만 **`100만 건을 한꺼번에, 잃은 수` 행과 본문·권고 1번·폐기 조건이 `rosbag2` 캐시 구성의 「넘치면 버린다」를 `dot-logger`의 비대기 계약과 다르게 읽히게 서술한 점(`RV-617`, P2)**이 있어 **Conditional**로 판정한다.

요청한 4개 검토 항목의 확인 결과는 다음과 같다.

1. **「rosbag2의 캐시를 켜면」 절 수치 재계산 — 전수 일치:**
   - **사이클(중앙값, 묶음 `a · b`):** 10만 건/s `2,414 · 2,425` / `5,076 · 5,220` / `3,222 · 3,172`, 50만 건/s `2,375 · 2,337` / `5,547 · 5,560` / `2,856 · 2,868`.
   - **비율(원 중앙값 기준):** `dot-logger ÷ rosbag2-crc` `1.34 · 1.31, 1.20 · 1.23`, `dot-logger ÷ rosbag2-crc+cache` `0.63 · 0.61, 0.51 · 0.52` (역수 `rosbag2-crc+cache ÷ dot-logger`: 사이클 `1.58 · 1.65배`, `1.94 · 1.94배` = `1.58 ~ 1.94배`; `ns` `1.43 · 1.41배`, `1.29 · 1.27배` = `1.27 ~ 1.43배`). `rosbag2-crc+cache ÷ rosbag2-crc` 사이클 `2.10 · 2.15`(10만), `2.34 · 2.38`(50만) → `2.1 ~ 2.4배`. `dot-logger ÷ rosbag2-crc+cache` `ns` `0.70 · 0.71`(10만), `0.78 · 0.79`(50만).
   - **호출 지연(`more-cache.jsonl`):** 10 µs `p50 / 최대(중앙값)` `260 · 251 / 693,487 · 685,151`, `1,453 · 1,463 / 23,854 · 23,022`, `100 / 952 · 1,563`. 전체 최댓값(`10 µs / 1 ms`) `699,237 / 683,730`, `451,391 / 9,678`, `10,059 / 19,155`. `rosbag2-crc+cache` 12회 분포는 11회 `3,937 ~ 23,854 ns`(`4 ~ 24 µs`), 1회 `451,391 ns`(`451 µs`). `dot-logger` 12회 분포는 `501 ~ 19,155 ns`(`0.5 ~ 19 µs`).
   - **100만 건 한꺼번에(`thr`):** 잃은 수 `rosbag2-crc` `0`, `rosbag2-crc+cache` 6회 중 4회(`[0, 30439, 0, 71179, 37293, 43661]`, `30,439 ~ 71,179`), `dot-logger` `0`. 최대 메모리 중앙값 `11`, `326 · 308`(전 6회 `260 ~ 348`), `16 MiB`.
   - **첫 실행 중단 및 계측 품질:** `more-cache-first.jsonl`은 정확히 17행(마지막 행 `set=a, round=1, rosbag2-crc+cache, lat 1000`)으로 다음 차례인 `rosbag2-crc+cache thr`에서 멈춘 설명([verdict.md:73](../perf_runs/task066-2026-12-29/verdict.md#L73))과 일치한다. `cache.jsonl`의 외부 프로세스 CPU는 최대 `0.244코어`(`≤ 0.5코어`)이고, 캐시 행 스레드 CPU 합은 프로세스 `cpu_ns / 3 s`와 `-4.28% ~ -0.99%` 차이라 5% 안에 든다.
2. **「부르는 쪽이 겪는 시간」 새 열 및 권고 1번 최대 호출 시간 — 전수 일치:**
   - `more.jsonl`(126행)의 6회 최댓값(`10 µs / 1 ms`): `dot-logger` `22,051 / 18,875`, `fmtlog` `591 / 711`, `Quill` `13,725 / 17,112`, `NanoLog` `722 / 581`, `rosbag2 저장부` `690,923 / 672,879`, `spdlog` `35,455 / 21,349`, `tracing` `237,077 / 19,366` 모두 정확하다.
   - 권고 1번([verdict.md:80](../perf_runs/task066-2026-12-29/verdict.md#L80))의 12회 회별 최댓값 범위: `rosbag2-crc` `[494,370 .. 690,923] ns` = `0.49 ~ 0.69 ms`, `dot-logger` `[451 .. 22,051] ns` = `0.5 ~ 22 µs` 모두 정확하다.
3. **캐시 측정 조건의 동일성 및 치우친 전제(`RV-617` ①):**
   - `pace`(`cost-cache.py`)와 `lat`(`more-cache.py`)은 실행 파일(`/data/build/t066/ros/build/rb` · `bin/rsbench`, `sha.txt`와 64자리 일치), SSD, 컨테이너, CRC, 256 B, 100 ms `Syncer`(`pace`), 라운드 순환이 본 측정과 같고, `pace` 전 행에서 유실 0 · `disk_bytes` 일치(`rosbag2-crc` vs `rosbag2-crc+cache`)가 확인되어 공정하다(3회 × 두 묶음 명시).
   - 그러나 **`thr`(`100만 건을 한꺼번에, 잃은 수`, [verdict.md:68](../perf_runs/task066-2026-12-29/verdict.md#L68))**에서는 `dot-logger` 하네스(`rs/src/main.rs:97`)가 `Err(Capacity)`마다 `spin_loop`로 **회당 `4,747,233 ~ 5,330,292`회(약 475만 ~ 533만 회) 재시도 대기**해 호출 속도를 디스크 속도에 맞춘 결과 유실 `0`(`16 MiB`)이 나온 반면, `rosbag2` 캐시 100 MiB(`rb.cpp:24`)는 `SequentialWriter::write`가 `void`라 호출자 대기 없이 밀어 넣어 `30,439 ~ 71,179`건이 버려졌다. 이 대기 정책 차이를 캐시 표·본문에 밝히지 않았다.
4. **권고 · 반대 근거 · 폐기 조건의 강약(`RV-617` ②):**
   - [verdict.md:71, 80, 91](../perf_runs/task066-2026-12-29/verdict.md#L71)이 「넘치면 버린다 / 넘칠 때 잃어도 된다」를 `rosbag2` 캐시 구성만의 단점처럼 대비해, **`dot-logger`의 비대기 RT 경로(`Writer::try_log` 단발 호출, [guarantees.md:9, 56-58](../perf_runs/task066-2026-12-29/guarantees.md#L9)) 역시 링이 넘치면 기다리지 않고 즉시 거절(`Err(Capacity)`)한다**는 사실보다 권고와 폐기 조건이 세게 읽힌다.

## 2. 파일 변경표

| 변경 | 파일 | 검토 내용 |
|---|---|---|
| 수정 | [verdict.md](../perf_runs/task066-2026-12-29/verdict.md) | 「부르는 쪽이 겪는 시간」 최댓값 열·설명 추가, 「rosbag2의 캐시를 켜면」 절 신설, 권고 1번·폐기 조건·미확인 갱신 (`RV-617` 대상) |
| 수정 | [TASK-066.md](../../04_implementation/tasks/TASK-066.md) | S1·S2 `REV-141` Pass 반영, 다음 액션에 `REV-142` 진행 명시 |
| 수정 | [project_state.md](../../06_evolution/project_state.md) | `REV-141` Resolved 행 추가 및 다음 시작점 갱신 |
| 추가 | [cache.jsonl](../perf_runs/task066-2026-12-29/cache.jsonl), [cache.txt](../perf_runs/task066-2026-12-29/cache.txt), [cost-cache.py](../perf_runs/task066-2026-12-29/cost-cache.py) | `rosbag2` 캐시 0 / 100 MiB · `dot-logger` `pace` 36행 원자료, 요약표, 측정 스크립트 |
| 추가 | [more-cache.jsonl](../perf_runs/task066-2026-12-29/more-cache.jsonl), [more-cache-first.jsonl](../perf_runs/task066-2026-12-29/more-cache-first.jsonl), [more-cache.txt](../perf_runs/task066-2026-12-29/more-cache.txt), [more-cache.py](../perf_runs/task066-2026-12-29/more-cache.py) | `lat`·`thr` 54행 원자료, 첫 중단 실행 17행, 요약표, 측정 스크립트 |

## 3. 타입 변경표

제품·시험 Rust 코드 변경 없음(측정 원자료·도구·판정 문서 전용).

## 4. 리뷰 포인트

| ID | 중요도 | 위치 | 요약 | 상태 |
|---|---|---|---|---|
| RV-617 | P2 | [verdict.md:68-69, 71, 80, 91](../perf_runs/task066-2026-12-29/verdict.md#L68-L91) | 100만 건 폭주 표에서 `dot-logger`의 유실 `0`은 호출자 재시도 대기(`475만 ~ 533만 회`) 결과인 반면 `rosbag2` 캐시 100 MiB는 `void write()`로 대기 없이 밀어 넣어 버린 것인데 조건 차이를 생략했고, 본문·권고 1번·폐기 조건이 「넘치면 버린다」를 `rosbag2` 캐시만의 단점처럼 대비해 비대기 RT 경로에서는 `dot-logger`도 넘치면 버린다는 사실보다 세게 서술됨 | Resolved |

## 5. 상세 내역

### RV-617 — 100만 건 폭주 대기 정책 차이 누락 및 「넘치면 버린다」 대비 과장 (P2)

**[리뷰어]**
1. **`thr`(100만 건을 한꺼번에) 비교 조건 차이 누락 ([verdict.md:68-69](../perf_runs/task066-2026-12-29/verdict.md#L68-L69)):**
   - `more-cache.jsonl`에서 `dot-logger`의 `thr` 6회는 `lost == 0`, `peak_mib == 16`이지만 `retries`가 **`[5307565, 5330292, 5263656, 5256437, 4747233, 5077196]`**(회당 약 **475만 ~ 533만 회**)다. `task064-2026-12-26/rs/src/main.rs:97`이 `while w.try_log(ch, m).is_err() { r += 1; std::hint::spin_loop(); }`로 호출자를 막아 디스크 속도에 맞췄기 때문이다.
   - 반면 `rosbag2`는 `SequentialWriter::write(s)`(`/data/build/t066/ros/rb.cpp:24`) 반환형이 `void`라 호출자가 캐시 가득 참을 감지해 기다릴 수 없고, 이중 버퍼(100 MiB × 2)를 넘는 `30,439 ~ 71,179`건이 그대로 버려졌다(6회 중 4회).
   - 앞선 표([verdict.md:53](../perf_runs/task066-2026-12-29/verdict.md#L53))에서는 이 재시도 대기 차이를 밝혔으나, 「rosbag2의 캐시를 켜면」 표와 본문에는 적히지 않아 같은 비대기 조건에서 `dot-logger`만 안 버린 것처럼 읽힌다.
2. **권고 1번과 폐기 조건의 「넘치면 버린다」 대비 ([verdict.md:71, 80, 91](../perf_runs/task066-2026-12-29/verdict.md#L71)):**
   - `verdict.md:71`: `대신 한 건의 사이클이 캐시 0의 2.1 ~ 2.4배이고, 넘치면 버린다.`
   - `verdict.md:80`(권고 1번): `rosbag2도 캐시를 켜면 이 차이는 거의 없어지고, 대신 CPU가 dot-logger보다 많아지며 넘치면 버린다`
   - `verdict.md:91`(폐기 조건): `(또는 캐시를 켜서 CPU를 두 배 쓰고, 넘칠 때 잃어도 된다)`
   - 그러나 [guarantees.md:9, 56-58](../perf_runs/task066-2026-12-29/guarantees.md#L9)이 확인하듯 `dot-logger`의 기본 비대기 RT 경로(`Writer::try_log` 단발 호출) 역시 **링이 넘치면 기다리지 않고 즉시 거절(버림, `Err(Capacity)`)한다.** 측정된 `16,384`칸(`16 MiB`) 구성에서 재시도 없이 폭주하면 `100 MiB` 캐시보다 먼저 거절이 시작된다.
   - 실제 원자료와 소스가 뒷받침하는 `rosbag2` 캐시 100 MiB 대비 `dot-logger`의 차이는 다음과 같다.
     - **비포화 구간:** `rosbag2` 캐시 100 MiB는 CPU가 `dot-logger`의 **1.58 ~ 1.94배(사이클) · 1.27 ~ 1.43배(`ns`)**(`dot-logger` ÷ 캐시 `0.51 ~ 0.63` · `0.70 ~ 0.79`), 100만 건 폭주 최대 메모리가 **`308 ~ 326 MiB`(대 `16 MiB`)**이며, 호출 경로에 힙 할당·뮤텍스가 남아 `p50`이 `1,453 ~ 1,463 ns`(대 `100 ns`)이고 12회 중 1회에서 `451 µs` 스파이크(대 `0.5 ~ 22 µs`)가 났다(권고 1번의 「이 차이는 거의 없어지고」는 오히려 `dot-logger`에 불리하게 줄여 쓴 표현).
     - **포화 구간:** 둘 다 비대기 호출자는 넘치면 버린다. 차이는 `dot-logger`가 `try_log`로 즉시 `Err(Capacity)`를 돌려주어 비-RT 호출자가 대기(유실 0, 16 MiB)를 선택할 수 있고(`rosbag2` `write`는 `void`), 버렸을 때 그 수를 살아 있는 파일 안(`.logger/loss`, 권고 2번)에 남긴다는 점이다.

**처리 제안:**
1. `verdict.md:68-71`에 `thr`의 유실 `0`은 `dot-logger` 하네스가 `Err(Capacity)`마다 회당 약 `475만 ~ 533만 회` 재시도하며 기다린 결과이고 `rosbag2` 캐시 `write()`는 `void`라 기다리지 못했음을 한 줄 명시한다.
2. `verdict.md:71, 80, 91`에서 「넘치면 버린다 / 넘칠 때 잃어도 된다」를 위 실제 차이(비포화 시 CPU `1.58 ~ 1.94배` 사이클 · `1.27 ~ 1.43배` `ns`, 메모리 `308 ~ 326 MiB` 대 `16 MiB`, 할당·락 및 `451 µs` 스파이크; 포화 시에는 비대기 경로 둘 다 버리며 `dot-logger`는 `Err(Capacity)` 반환으로 대기 선택과 파일 안 `.logger/loss` 기록이 가능)로 바로잡는다.
3. 위 수정과 함께 `verdict.md:57` 제목의 `(참고, 독립 리뷰 전)` 문구를 정리한다.

**[처리담당]** (`c4a58163`, 2026-12-29) 수용. 표의 잃은 수에 대기 방식을 적고, 같은 조건의 비교가 아님과 실제 차이 둘(거절을 바로 돌려줌, 파일 안의 유실 수)을 본문에 더했다. 본문 · 권고 1번 · 폐기 조건에서 「넘치면 버린다」의 대비를 빼고 CPU와 호출 중앙값의 차이로 바꿨다. 제목의 「독립 리뷰 전」을 지웠다.

## 6. 검증 방법과 범위

- **실제로 실행한 확인:**
  - `git rev-parse HEAD`(`97e72691cdc2cb20ff85e92fae7e28069aed2c30`), `git diff --stat --check fc5acc8a 97e72691` (10개 파일, 경고 0건).
  - `/data/build/t066/ros/build/rb` 및 `/data/build/t066/bin/rsbench`의 `sha256sum`을 `sha.txt`와 대조 (64자리 전수 일치).
  - `task064-2026-12-26/table.py cache.jsonl`, `ratio.py cache.jsonl`, `task066-2026-12-29/sum-more.py more-cache.jsonl` 실행 및 독립 파이썬 스크립트로 `cache.jsonl`(36행), `more-cache.jsonl`(54행), `more-cache-first.jsonl`(17행), `more.jsonl`(126행)의 전 항목(`cycles`, `ns`, 비율, `p50`/`max`, 12회 분포, `lost`, `retries`, `peak_mib`, `disk_bytes`, `outside_processes <= 0.244`, 스레드 합 vs `cpu_ns / 3 s` `-4.28% ~ -0.99%`) 재집계 및 대조.
- **읽기만 한 확인:**
  - `verdict.md`, `TASK-066.md`, `project_state.md` diff, `guarantees.md`, `cost-cache.py`, `more-cache.py`, `cache.txt`, `more-cache.txt`, `common.h`, `/data/build/t066/ros/rb.cpp`, `task064-2026-12-26/rs/src/main.rs`.
- **미실행:** 벤치마크(`cost-cache.py`, `more-cache.py`) 재실행, `rosbag2-crc+cache` 12회 중 1회의 `451 µs` 스파이크 원인 추적.

## 7. 1차 재확인 (2026-12-29, `97e72691..9c8f825d`)

- **리뷰어 / 요청:** Antigravity 독립 리뷰 세션 `61e5d617` / 개발 세션 `c4a58163`(`msg_a35bc42c46b5`, `msg_68a906cfc874`)
- **대상:** `/home/lim8603/src/dot-logger`, `feature/task-066-remeasure`, `97e72691..9c8f825d` (`verdict.md` · `REV-142_TASK066_CACHE_REVIEW.md` 2개 문서 파일, 제품 코드·원자료 변경 없음; 이후 커밋 `a3eb06f1`은 B3 범위로 제외)
- **판정:** **Pass** (상태 **Resolved**) — `RV-617` 해소, 잔여·신규 지적 **0건** (다음 번호 `RV-618`)

| ID | 원래 심각도 | 판정 | 확인 근거 |
|---|---|---|---|
| RV-617 | P2 | **Resolved** | [verdict.md:68](../perf_runs/task066-2026-12-29/verdict.md#L68) 표에 세 구성의 대기 방식(`부른 쪽이 직접 씀` / `기다리지 못함` / `거절되면 다시 시도하며 기다림`)을 병기하고, [verdict.md:73](../perf_runs/task066-2026-12-29/verdict.md#L73)에 `잃은 수`가 동일 조건 비교가 아님(`dot-logger` 회당 `475만 ~ 533만 번` 재시도, 비재시도 시 `256 B 기록 16,384칸` 큐가 차면 버리며 100 MiB 캐시보다 작음, 실제 차이는 거절 즉시 반환 대 반환값 없는 `write` 및 파일 안 유실 기록)을 명시했다. 또한 [verdict.md:71, 81, 92](../perf_runs/task066-2026-12-29/verdict.md#L71)에서 「넘치면 버린다」의 일방 대비를 제거하고 원자료와 일치하는 수치(`12회 가운데 한 회는 451 µs`, CPU `1.6 ~ 1.9배` · `ns` `1.3 ~ 1.4배`, 10 µs 호출 중앙값 `약 1.5 µs` 대 `0.1 µs`, `넘치면 둘 다 버린다`)로 바로잡았으며, [verdict.md:57](../perf_runs/task066-2026-12-29/verdict.md#L57)의 `독립 리뷰 전` 표기를 정리한 것을 확인 |

- **실제로 실행한 확인:** `git diff --check 97e72691 9c8f825d`(경고 0건), 새로 추가된 수치(`475만 ~ 533만 번`, `256 B 기록 16,384칸`, `1.6 ~ 1.9배`, `ns` `1.3 ~ 1.4배`, `약 1.5 µs` 대 `0.1 µs`)와 `cache.jsonl`·`more-cache.jsonl`·`rs/src/main.rs:94` 대조.
- **읽기만 한 확인:** 갱신된 `verdict.md` 및 `REV-142_TASK066_CACHE_REVIEW.md` 전문, `2eee9f03..HEAD` 경계 확인(`a3eb06f1`이 `verdict.md`·`REV-142`를 건드리지 않음 확인).
- **미실행:** 원자료·코드 변경이 없어 벤치마크 재실행 없음.
