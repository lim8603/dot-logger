# REV-141 — TASK-066 재측정과 판정 자료 독립 리뷰

| 항목 | 내용 |
|---|---|
| 일자 / 리뷰어 | 2026-12-29 / Antigravity 독립 리뷰 세션 `61e5d617` |
| 요청 | 개발 세션 `39d84734`, Orca 메시지 `msg_5389d1839a7f` |
| 대상 | `/home/lim8603/src/dot-logger`, `feature/task-066-remeasure`, `99c74004..35cdcfa4` (13개 파일, +703 / -7, 제품 코드 변경 없음) |
| 기준 | [TASK-066](../../04_implementation/tasks/TASK-066.md) 단계 · 「기준 (재기 전에 정함)」, [TASK-064 측정 계획](../perf_runs/task064-2026-12-26/plan.md) 「재는 방법」 |
| 종합 판정 | **Pass** (1차 재확인 2026-12-29, `35cdcfa4..627f7f31`) · 기존 `RV-615`~`RV-616` 2건 모두 해소, 신규 0건 (다음 번호 `RV-617`) |
| 상태 | **Resolved** |

## 1. 요약정리

**측정 절차의 일관성, 사전 기준 보존, 비교 로거 8종의 소스 기반 보장 조사(`guarantees.md`) 및 Human 판정 위임 구조에서 결론 방향(기준 3번 — Human 판정)을 뒤집는 중대 결함(P1)은 확인되지 않았다.**

다만 Human에게 올릴 판정 문서의 핵심 비율 4개 가운데 10만 건/s 묶음 `b`의 `dot-logger ÷ rosbag2` 비율이 원자료·집계 도구(`ratio.py`) 결과인 **`1.32`가 아니라 `1.33`으로 적힌 것을 포함해 수치 집계·전사 불일치 3건(`RV-615`, P2)**이 확인되었고, 보조 측정(`more.py`)의 로거 간 동기화·대기 조건 명시, 존속 권고 1번과 반대 근거의 `ns`(실제 CPU 시간) 병기, `guarantees.md` 줄 번호 오기 2건(**`RV-616`, P3**)이 있어 **Conditional**로 판정한다.

요청한 6개 검토 축의 확인 결과는 다음과 같다.

1. **원자료 재집계 정합성(`RV-615` P2):** `main.jsonl`(160행: 로거 8종 × 속도 2종 × 5회 × 2묶음)과 `more.jsonl`(126행: 로거 7종 × 조건 3종 × 3회 × 2묶음) 전 행에서 유실·거절·결측 0건(`found == records`, `retries == 0`, `bad == 0`), 활성 스레드의 하드웨어 `perf` 사이클 누락 0건(`~` 추정치 0건), 외부 프로세스 CPU 최대 `0.319코어`(`≤ 0.5코어`), 디스크 기록량 비율(`+26.2 ~ +27.4%` → `27%`), `ns` 비율(`1.48 · 1.50`, `1.34 · 1.35`), 100만 건 처리 표의 모든 셀(두 묶음 중앙값 차이 `0.00 ~ 0.02 s`)이 정확하다. 그러나 ① `rosbag2-crc` 10만 건/s 묶음 `b` 비율(`1.32` → 문서 `1.33`), ② `fmtlog` 50만 건/s 묶음 `b` 비율(`1.30` → 문서 `1.31`), ③ `tracing` 1 ms 주기 최대 지연(`15,419` → 문서 `15,415`) 세 곳이 어긋난다.
2. **사전 기준 보존 여부:** `TASK-066.md`의 「기준 (재기 전에 정함)」 절은 한 글자도 바뀌지 않았다. `/data/build/t066/main.log`에서 첫 두 묶음(`a`, `b`)이 모두 `exit 0`으로 한 번에 통과해 값을 보고 고른 재실행이 없으며, 비교 로거 실행 파일 7종의 SHA-256(`sha.txt`)이 `/data/build/t064`와 64자리 전수 일치하고, 측정 시점 커밋 `4760a9d7`과 현재 `HEAD`(`35cdcfa4`) 사이에 `crates/` 제품 코드 차이가 없다.
3. **로거 간 조건의 공정성(`RV-616` ①):** 판정 지표인 `pace`(`main.jsonl`)는 256 B·1 ms 묶음·3 s·100 ms 동기화(`dot-logger` `sync_every = 100 ms` + 1 MiB `AheadSync`, 비교 로거 100 ms `fdatasync` `Syncer` + `Quill`/`fmtlog` 100 ms flush·500 µs 폴링, `NanoLog`는 `O_DSYNC`라 참고로 분리, `rosbag2`는 `noChunkCRC: false`·`seccomp=unconfined`)로 TASK-064 계획을 충실히 따랐다. 다만 보조 표인 `more.py`(`lat`·`thr`)에서는 외부 `Syncer`가 꺼져 `dot-logger`·`NanoLog`만 도는 중 동기화를 수행하고 `thr`에서는 각 로거가 서로 다른 무손실 배압 방식(`dot-logger` 재시도 스핀 16 MiB 대 `Quill` 큐 228 MiB 확장 등)으로 도는데, 이 조건 차이가 `verdict.md`에 적혀 있지 않아 보강을 권한다.
4. **보장 표(`guarantees.md`)와 실제 소스의 일치(`RV-616` ③):** `dot-logger` 소스, `/data/build/s6/src/{quill,spdlog,fmtlog,nanolog}`, `tracing-appender-0.2.6`, `ros:lyrical-ros-base` 헤더·`record.py`·`librosbag2_storage_mcap.so`(`nm -D` `__assert_fail` 0건) 및 `rosbag2-{full,cut}.sh`를 대조한 결과, 8개 로거 × 6개 성질의 기술적 주장이 모두 실제 소스와 일치한다(`Quill` `BoundedDropping`·`fmtlog`의 `preallocate` 이후 무락·무할당, `rosbag2`의 잘린 파일 `AllowFallbackScan`+`reindex` 복구와 `NDEBUG` `fwrite` 미감지 등). 다만 `BackendWorker.h:287-300`과 `spdlog/async.h:22-23` 두 곳의 줄 번호 인용만 실제 정의 위치와 어긋나 있다.
5. **존속 권고의 강도와 반대 근거·미확인(`RV-616` ②):** 판정을 기준 3번에 따라 Human에게 넘기고 1.1배·1.4배 기준 자체도 AI 제안(Human 확인 전)임을 밝힌 점, 반대 근거(`Quill`·`fmtlog` 대비 CPU·지연 열세, 성질별 개별 대안 존재, ROS 2 기본 구독, `tracing` 락, 크래시 시 링 미방출, 오프라인 manifest 필요)와 미확인(`rosbag2` 캐시 켠 구성, 큰 기록 4·64 KiB, 실시간 우선순위, 타 PC·디스크)을 빠짐없이 적은 점은 균형 잡혀 있다. 여기에 권고 1번/반대 근거에서 실제 CPU 시간(`ns`) 비율(`1.34 ~ 1.50배`)과 지연 측정 전제(`rosbag2` 캐시 0, `dot-logger` 코어 비수면·256 B)를 함께 적으면 권고가 근거보다 세게 읽힐 여지가 완전히 없어진다.

## 2. 파일 변경표

| 변경 | 파일 | 검토 내용 |
|---|---|---|
| 수정 | [TASK-066.md](../../04_implementation/tasks/TASK-066.md) | S1~S3 상태·요약 갱신(사전 기준 절 무변경 확인, S1 네 비율 중 `1.33` 정정 필요) |
| 추가 | [verdict.md](../perf_runs/task066-2026-12-29/verdict.md) | 재측정 요약, 사이클·호출 지연·100만 건 처리 표, 존속 권고·반대 근거·미확인 |
| 추가 | [guarantees.md](../perf_runs/task066-2026-12-29/guarantees.md) | 로거 8종 × 6개 성질 비교표, 차별점·빈 곳 요약, 소스·실행 근거 및 미확인 목록 |
| 추가 | [main.sh](../perf_runs/task066-2026-12-29/main.sh), [main.jsonl](../perf_runs/task066-2026-12-29/main.jsonl), [main.txt](../perf_runs/task066-2026-12-29/main.txt), [sha.txt](../perf_runs/task066-2026-12-29/sha.txt) | 8개 로거 10만·50만 건/s × 5회 × 2묶음 본 측정 스크립트, 원자료(160행), 요약표, 바이너리 해시 |
| 추가 | [more.py](../perf_runs/task066-2026-12-29/more.py), [sum-more.py](../perf_runs/task066-2026-12-29/sum-more.py), [more.jsonl](../perf_runs/task066-2026-12-29/more.jsonl), [more.txt](../perf_runs/task066-2026-12-29/more.txt) | 단일 호출 지연(10 µs·1 ms) 및 100만 건 연속 처리 측정 도구, 원자료(126행), 요약표 |
| 추가 | [rosbag2-full.sh](../perf_runs/task066-2026-12-29/rosbag2-full.sh), [rosbag2-cut.sh](../perf_runs/task066-2026-12-29/rosbag2-cut.sh) | `rosbag2` 32 MiB tmpfs 디스크 포화 및 2/3 절단 파일 `reindex` 복구 확인 스크립트 |

## 3. 타입 변경표

제품·시험 Rust 코드 변경 없음(측정 원자료·도구·판정 문서 전용).

## 4. 리뷰 포인트

| ID | 중요도 | 위치 | 요약 | 상태 |
|---|---|---|---|---|
| RV-615 | P2 | [TASK-066.md:18](../../04_implementation/tasks/TASK-066.md#L18), [verdict.md:3](../../05_verification/perf_runs/task066-2026-12-29/verdict.md#L3), [verdict.md:17](../../05_verification/perf_runs/task066-2026-12-29/verdict.md#L17), [verdict.md:19](../../05_verification/perf_runs/task066-2026-12-29/verdict.md#L19), [verdict.md:37](../../05_verification/perf_runs/task066-2026-12-29/verdict.md#L37), [verdict.md:58-60](../../05_verification/perf_runs/task066-2026-12-29/verdict.md#L58-L60) | 원자료 재집계 시 판정 핵심 비율 `rosbag2` 10만 건/s 묶음 `b`는 `1.33`이 아니라 `1.32`(`3196.8 / 2413.1 = 1.3248`, `ratio.py`도 `1.32x`), `fmtlog` 50만 건/s 묶음 `b`는 `1.31`이 아니라 `1.30`(`2874.4 / 2203.2 = 1.3046`), `tracing` 1 ms 최대 지연은 `15,415`가 아니라 `15,419`(`more.txt:15`)임 | Resolved |
| RV-616 | P3 | [verdict.md:26-67](../../05_verification/perf_runs/task066-2026-12-29/verdict.md#L26-L67), [guarantees.md:97](../../05_verification/perf_runs/task066-2026-12-29/guarantees.md#L97), [guarantees.md:106](../../05_verification/perf_runs/task066-2026-12-29/guarantees.md#L106) | `more.py`(`lat`·`thr`)의 동기화·무손실 배압 조건 차이 한 줄 명시, 권고 1번/반대 근거에 `ns` 비율(`1.34 ~ 1.50배`) 및 지연 조건 병기, `guarantees.md`의 Quill·spdlog 줄 번호 인용 2건 정정 | Resolved |

## 5. 상세 내역

### RV-615 — 핵심 판정 비율(`1.32 · 1.33` → `1.32 · 1.32`) 등 `verdict.md` · `TASK-066.md` 집계·전사 불일치 3건 (P2)

**[리뷰어]** `main.jsonl`과 `more.jsonl`을 독립 재집계하고 `task064-2026-12-26/ratio.py`·`sum-more.py` 출력과 대조한 결과 세 곳이 원자료와 다르다.

1. **`dot-logger ÷ rosbag2 저장부(검사값)` 10만 건/s 묶음 `b` 비율 (`1.33` → `1.32`):**
   - `main.jsonl` 10만 건/s 묶음 `b`의 중앙값은 `dot-logger` `3,196.815`사이클(표기 `3,197`), `rosbag2-crc` `2,413.109`사이클(표기 `2,413`)이다.
   - 원 중앙값 비율은 `3,196.815 / 2,413.109 = 1.32477…` → **`1.32`**, 반올림된 표기 정수 비율도 `3,197 / 2,413 = 1.32491…` → **`1.32`**이며, 저장소의 `ratio.py main.jsonl` 출력도 `a: 3181 = 1.32x  b: 3197 = 1.32x`다.
   - 그런데 [TASK-066.md:18](../../04_implementation/tasks/TASK-066.md#L18), [verdict.md:3](../../05_verification/perf_runs/task066-2026-12-29/verdict.md#L3), [verdict.md:17](../../05_verification/perf_runs/task066-2026-12-29/verdict.md#L17)에 `1.32 · 1.33`, [verdict.md:58](../../05_verification/perf_runs/task066-2026-12-29/verdict.md#L58)에 `22 ~ 33%`, [verdict.md:60](../../05_verification/perf_runs/task066-2026-12-29/verdict.md#L60)에 `1.33배 · 1.22배`로 적혀 있다.
2. **`dot-logger ÷ fmtlog` 50만 건/s 묶음 `b` 비율 (`1.31 · 1.31` → `1.31 · 1.30`):**
   - 묶음 `b` 중앙값은 `2,874.364 / 2,203.211 = 1.30462…`(`2,874 / 2,203 = 1.30458…`)로 두 계산 모두 **`1.30`**이나 [verdict.md:19](../../05_verification/perf_runs/task066-2026-12-29/verdict.md#L19)에 `1.31 · 1.31`로 적혀 있다. (한편 `Quill` 10만 건/s 묶음 `b`는 원 중앙값 `3,196.815 / 2,291.617 = 1.39500…` 기준 `1.40`이 맞다.)
3. **`tracing` 1 ms 주기 최대 지연 전사 오타 (`15,415` → `15,419`):**
   - `more.jsonl` 집계 및 [more.txt:15](../perf_runs/task066-2026-12-29/more.txt#L15)는 `15419 14647`이나 [verdict.md:37](../../05_verification/perf_runs/task066-2026-12-29/verdict.md#L37)에 `15,415 · 14,647`로 적혀 있다.

**처리 제안:** `TASK-066.md:18`과 `verdict.md:3, 17, 58, 60`의 네 비율을 `1.32 · 1.32 · 1.22 · 1.22`(`22 ~ 32%`, `1.32배 · 1.22배`)로, `verdict.md:19`의 `fmtlog` 50만 건/s 비율을 `1.31 · 1.30`으로, `verdict.md:37`의 `tracing` 최대 지연을 `15,419 · 14,647`로 정정한다.

### RV-616 — 보조 측정(`more.py`) 조건 명시, 권고/반대 근거의 `ns`·전제 병기, `guarantees.md` 줄 번호 인용 2건 정리 (P3)

**[리뷰어]**
1. **`more.py`(`lat`·`thr`, `verdict.md` 2·3번째 표)의 로거 간 조건 차이 설명 보강:** `pace`(1번째 표)와 달리 `lat`·`thr`에서는 외부 100 ms `Syncer`가 돌지 않아(`common.h:57`, `rs/src/main.rs:40`), 실행 중 주기 동기화는 `dot-logger`(`sync_every = 100 ms` + 1 MiB `AheadSync`)와 `NanoLog`(`O_DSYNC`)만 수행하고 나머지 5개 로거는 `lat`에서 무동기화, `thr`에서는 마지막 `durable()` 1회 `fsync`만 수행한다. 또한 `fmtlog`는 `lat`·`thr`에서 1 ns 폴링(`startPollingThread(1)`)을 쓰고, `thr`(100만 건 연속)에서는 모든 로거가 유실 0으로 기록하도록 `dot-logger` 호출자가 `Capacity` 시 재시도 스핀(고정 링, 피크 16 MiB)하는 반면 `Quill`은 기본 `UnboundedBlocking`으로 메모리 큐를 228 MiB까지 늘려 먼저 반환(`0.13 s`)한다. 두 표 아래에 이 차이를 한 줄 밝혀 두면 수치 해석이 훨씬 투명해진다.
2. **존속 권고 1번과 반대 근거의 맥락 병기 ([verdict.md:58, 63-67](../../05_verification/perf_runs/task066-2026-12-29/verdict.md#L58-L67)):**
   - 권고 1번은 사이클 증가(`22 ~ 32%`)만 적고 반대 근거에는 `ns` 비율이 빠져 있다. 24줄 본문에서 밝혔듯 낮은 클럭 때문에 실제 CPU 시간(`ns`)은 `rosbag2`의 **1.48 · 1.50배(10만) · 1.34 · 1.35배(50만)**(34 ~ 50% 증가)이므로 권고 1번 병기 또는 반대 근거 첫 항목에 함께 적는 편이 균형에 맞다.
   - 권고 1번의 최대 호출 시간(`rosbag2 저장부는 0.5 ~ 0.7 ms, dot-logger는 0.6 ~ 7 µs`)에도 측정 전제(`rosbag2` 캐시 0, `dot-logger` 코어 비수면·256 B — 코어가 자고 깨는 혼합 기록에서는 첫 호출 p99 6.9 µs)를 짧게 덧붙이면 과장 오해를 막을 수 있다.
3. **`guarantees.md` 줄 번호 인용 2건 (내용은 사실과 일치):**
   - [guarantees.md:97](../perf_runs/task066-2026-12-29/guarantees.md#L97)(Quill §3.2 ②): `backend/BackendWorker.h:287-300`은 워커 시작 시 `set_thread_name`의 예외 처리다. 실제 이벤트·sink 쓰기 예외를 잡아 `error_notifier`로 알리고 건수는 세지 않는 위치는 `backend/BackendWorker.h:311, 489-512, 1851`(`_run_guarded` / `_notify_current_exception`)이다.
   - [guarantees.md:106](../perf_runs/task066-2026-12-29/guarantees.md#L106)(spdlog §3.3 ①): 기본 큐 크기 `8192`는 `async.h:22-23`(`#include`)이 아니라 `async.h:28`(`default_async_q_size = 8192`, 주석 `:32-33`)이다.

**처리 제안:** `verdict.md`의 보조 표 두 곳과 권고/반대 근거 문구를 위 맥락이 드러나게 보완하고, `guarantees.md`의 두 줄 번호 인용을 실제 정의 줄로 고친다.

## 6. 검증 방법과 범위

- **실제로 실행한 확인:**
  - `git diff --stat/--check 99c74004 35cdcfa4` (13개 파일, +703 / -7, 공백·형식 경고 0건) 및 `git diff --stat 4760a9d7 35cdcfa4 -- crates/` (`crates/` 제품 코드 차이 0건 확인).
  - `/data/build/t064`와 `/data/build/t066`의 비교 실행 파일 7종(`fmtlog`, `nanodec`, `nanolog`, `null`, `quill`, `spdlog`, `ros/build/rb`) `sha256sum` 대조 (`sha.txt`와 64자리 전수 일치 확인).
  - `task064-2026-12-26/ratio.py main.jsonl` 실행 및 독립 파이썬 스크립트로 `main.jsonl`(160행)과 `more.jsonl`(126행)의 전 행 무결성(`found == records`, `retries == 0`, `bad == 0`, 활성 스레드 `cycles_s` 존재, `outside_processes <= 0.319`), 사이클·`ns`·비율·디스크 기록량·피크 메모리·지연(p50/p99/max)·100만 건 소요 시간 전수 재집계 및 `verdict.md`·`main.txt`·`more.txt`·`TASK-066.md` 1:1 대조.
  - `ros:lyrical-ros-base` 컨테이너(`--network none`)에서 `storage_options.hpp`, `bag_metadata.hpp`, `reader.hpp`, `writer.hpp`, `ros2bag/verb/record.py` 원본 확인 및 `nm -D /opt/ros/lyrical/lib/librosbag2_storage_mcap.so`의 `__assert_fail` 심볼 부재(0건) 직접 확인.
- **읽기만 한 확인:**
  - `TASK-066.md`, `verdict.md`, `guarantees.md`, `main.sh`, `more.py`, `sum-more.py`, `rosbag2-full.sh`, `rosbag2-cut.sh`, `/data/build/t066/main.log`.
  - `task064-2026-12-26/{plan.md, verdict.md, cost.py, table.py, build.sh, common.h, quill.cpp, fmtlog.cpp, spdlog.cpp, nanolog.cpp, ros/rb.cpp, rs/src/main.rs}`.
  - `dot-logger` 소스(`sink.rs`, `remote.rs`, `health.rs`, `path_tests.rs`, `retention.rs` 등), `/data/build/s6/src/{quill, spdlog, fmtlog, nanolog}` 원본 헤더·구현 파일, `~/.cargo/registry/.../tracing-appender-0.2.6/{non_blocking.rs, worker.rs}`.
- **미실행:** 벤치마크(`main.sh`, `more.py`, `rosbag2-full.sh`, `rosbag2-cut.sh`) 재실행, 비교 로거의 런타임 `strace`/할당 계수 실측, `verdict.md` 「미확인」에 명시된 항목(`rosbag2` 캐시 활성화 비교, 4·64 KiB 큰 기록 비교, RT 스케줄링 비교, 타 하드웨어).

## 7. 1차 재확인 (2026-12-29, `35cdcfa4..627f7f31`)

- **리뷰어 / 요청:** Antigravity 독립 리뷰 세션 `61e5d617` / 개발 세션 `39d84734`(`msg_35d733ccedf0`)
- **대상:** `/home/lim8603/src/dot-logger`, `feature/task-066-remeasure`, `35cdcfa4..627f7f31` (4개 문서 파일, +100 / -9, 제품 코드·원자료 변경 없음)
- **판정:** **Pass** (상태 **Resolved**) — `RV-615`·`RV-616` 모두 해소, 잔여·신규 지적 **0건** (다음 번호 `RV-617`)

| ID | 원래 심각도 | 판정 | 확인 근거 |
|---|---|---|---|
| RV-615 | P2 | **Resolved** | [TASK-066.md:18](../../04_implementation/tasks/TASK-066.md#L18) 및 [verdict.md:3, 16, 60, 62](../perf_runs/task066-2026-12-29/verdict.md#L3)의 네 비율을 `1.32 · 1.32 · 1.22 · 1.22`(`사이클로 22 ~ 32%`, `1.32배 · 1.22배`)로, [verdict.md:18](../perf_runs/task066-2026-12-29/verdict.md#L18)의 `fmtlog` 50만 건/s 비율을 `1.31 · 1.30`으로, [verdict.md:35](../perf_runs/task066-2026-12-29/verdict.md#L35)의 `tracing` 1 ms 최대 지연을 `15,419 · 14,647`로 정정하여 `main.jsonl`·`more.jsonl` 재집계 값과 전 항목 일치 확인 |
| RV-616 | P3 | **Resolved** | [verdict.md:51](../perf_runs/task066-2026-12-29/verdict.md#L51)에 100만 건 연속 측정의 실행 중 동기화(`dot-logger`·`NanoLog`만 수행) 및 배압 방식(`dot-logger` 16 MiB 재시도 대기 대 `Quill` 228 MiB 큐 확장) 차이를 명시하고, [verdict.md:60](../perf_runs/task066-2026-12-29/verdict.md#L60) 권고 1번에 `시간(ns)으로 34 ~ 50%`와 지연 전제(`256 B, 코어가 잠들지 않음, rosbag2는 캐시 0`)를 병기했으며, [guarantees.md:98, 113](../perf_runs/task066-2026-12-29/guarantees.md#L98)의 줄 번호를 `BackendWorker.h:311, 489-512, 1851`과 `async.h:28`로 정정 확인 |

- **실제로 실행한 확인:** `git diff --stat/--check 35cdcfa4 627f7f31`(경고 0건).
- **읽기만 한 확인:** 갱신된 `TASK-066.md`, `verdict.md`, `guarantees.md` 전문 대조.
- **미실행:** 원자료·코드 변경이 없어 벤치마크 및 시험 재실행 없음.
