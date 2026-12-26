# REV-129 — TASK-064 기록당 CPU 원인 측정 계획 및 도구(`plan.md`, `cost.py`, `table.py`, `TASK-064~066`) 독립 리뷰

| 항목 | 내용 |
|---|---|
| 일자 / 리뷰어 | 2026-12-26 / Gemini Neon (High) (독립 리뷰 전용 세션 `21e2bf2a`, `orca_session_id:21e2bf2a-1a78-4bfc-9e56-7d74aa6dcc29`) |
| 요청 | 개발 세션 `cba2d9c1`의 REV-129 본 측정 전 계획 리뷰 요청(지적 번호 `RV-550`부터) |
| 대상 | 작업 트리 `/data/build/wt-064`, 브랜치 `feature/task-064-cpu-cost`, `git diff 2000d236..adb6f4c3` ([TASK-064.md](../../04_implementation/tasks/TASK-064.md), [TASK-065.md](../../04_implementation/tasks/TASK-065.md), [TASK-066.md](../../04_implementation/tasks/TASK-066.md), `perf_runs/task064-2026-12-26/{plan.md,cost.py,table.py,common.h,build.sh,rs/src/main.rs,ros/rb.cpp,*.cpp,sha.txt,smoke.jsonl}`), 바이너리 `/data/build/t064` |
| 종합 판정 | **Pass** (2차 재확인 완료, `9a9bfe88` — 기존 `RV-550`~`RV-558` 9건 모두 해결, 차단 지적 0건) |
| 상태 | **Resolved** |

## 1. 요약정리

**지금 상태 그대로 본 측정을 돌리면 존속 판정과 원인 분리가 틀어질 위험이 크다(P1 3, P2 2, P3 1).** 특히 ① `/dev/shm` 실측에서 1 ms `clock_nanosleep`의 C-state/클럭 왜곡이 최대 550 ns/rec에 달해 `null` 빼기가 음수가 되고 `cpufreq` 어림 사이클마저 개선안(`IDLE_US=2000`)을 +64% 악화로 오판하는 문제(`RV-551`), ② `dot-logger`의 숨은 `1 MiB` 선행 `fdatasync`(초당 33~183회)가 `E5`(`SYNC_US=1 s`)를 무력화하는 비대칭(`RV-552`), ③ `cost.py`·`table.py`의 거절(`retries`) 미검사·무작위 스레드 뒤섞임·`perf` 미집계(`RV-550`)를 먼저 고친 뒤 S2 본 측정에 들어가야 한다.

- **핵심 P1 3건(본 측정 차단):**
  1. **`RV-550` (P1) — `cost.py` · `table.py` 계측·검증 버그:** `retries > 0`(거절 스핀) 미검사, `/proc/{pid}/task/*` 미정렬로 동명 스레드 뒤섞임, `perf` 결과 미집계 및 `median(ms) * median(ghz)` 곱셈 오류, `os.sync()` 없는 `disk_bytes`/`--cap-gb` 과소 계상 및 `outside_cores > 0.5` 자동 검사 부재.
  2. **`RV-551` (P1) — 1 ms `clock_nanosleep` C-state/클럭 왜곡 및 `null` 빼기 파탄:** `/dev/shm` 스모크 실측에서 빈 루프 `null`(10만 건/s)이 `647 ns/rec (1.15k cyc)`를 써 `quill` 메인(`158 ns`)·`dot-logger` 메인(`472 ns`)보다 크다(`null` 빼기 = 음수). `IDLE_US=2000`에서는 깨어남이 1/4로 줄었는데도 C-state/저클럭 탓에 `rsbench` 어림 사이클이 `1.07k → 1.75k`(+64%)로 역전됐다. `perf stat` 실측(`cycles`·`instructions`)과 `burst` 구간 직접 측정 없이 원인·존속을 가를 수 없다.
  3. **`RV-552` (P1) — 로거별 동기화·폴링·종료 조건 비대칭:** `dot-logger`는 100 ms `sync_all` 외에 `deleter.rs:52`의 `AHEAD_BYTES = 1 MiB` 선행 `fdatasync`가 초당 33회(10만)/183회(50만) 추가 실행되어 타 로거(`Syncer` 10회/s)와 조건이 다르고 `E5`(`SYNC_US=1 s`)로 동기화 몫을 분리하지 못한다. 반대로 `fmtlog`는 기본 `flushDelay = 3 s`라 `Syncer` 동기화가 유저스페이스 버퍼를 못 내리며, `NanoLog`는 1 µs 폴링(15,900/s) + 매 ms `aio_write`/`O_DSYNC`다. `common.h` `done()`은 `durable()`이 없고 `dot-logger` `shutdown()`은 최종 `sync_all` + 디렉터리 sync까지 `cpu_ns`에 포함한다.
- **P2 2건·P3 1건:**
  4. **`RV-553` (P2) — S3·S4 원인 분리 설계 누락 및 `prof.c` 빌드 불일치:** `/data/build/t064/bin/rsbench`에 프레임 포인터와 디버그 심볼이 없어 `prof.c`가 깨진다. S4에 부른 쪽(`try_log` 이중 시계·이중 복사, `Quill`의 3배) 분해, `E4` 커널 쓰기 vs MCAP/CRC 분리, `AHEAD_BYTES` 선행 동기화 분리가 빠졌다.
  5. **`RV-554` (P2) — 판정 기준 불일치 및 분기 공백:** `TASK-064` S5 관문은 절대 `1,400 ns`(10만), `TASK-066`은 `rosbag2-crc` 대비 상대 배수(`1.1x`/`1.4x`, 10만·50만)로 서로 모순된다. `TASK-066` 4개 비율(2속도 × 2묶음)이 구간에 걸쳐 갈릴 때의 규칙과 비교 지표(whole-run vs window), S5 분류의 「트레이드오프」 범주 및 주 판정 지표(`cycles` vs `ns`)를 미리 못 박아야 한다.
  6. **`RV-555` (P3) — `cost.py` 에러 진단(`bench_pid` `p.poll()` 미확인, `nanodec` `shell=True`), `--cap-gb` 기본값(`1.0`), `project_state.md` 리뷰 번호 표기.**

### 검증 경계 (확인한 것 vs 확인하지 않은 것)

- **직접 실행·확인:**
  - `git diff 2000d236..adb6f4c3` 26개 파일, `TASK-064~066`, `plan.md`, `cost.py`, `table.py`, `build.sh`, `common.h`, `rs/src/main.rs`, `ros/rb.cpp`, C++ 하네스 6종, `smoke.jsonl`, `record-cost-2026-12-24/{prof.c,mk.sh}` 전수 읽기.
  - `dot-logger` 소스(`deleter.rs`, `host.rs`, `budget.rs`, `writer.rs`) 및 비교 로거 소스(`/data/build/s6/src/{nanolog,fmtlog,quill}`)와 Docker `rosbag2_storage_mcap` 설정 문자열 확인.
  - `/data/build/t064` 바이너리 8종 `sha256sum`이 `sha.txt` 앞 16자리와 100% 일치함 확인. `readelf -S /data/build/t064/bin/rsbench`로 `.debug_*` 섹션 부재 확인. `/proc/self/stat` 필드 39(`processor`) 인덱스 `[36]` 및 `/sys/dev/block/259:3/stat` 존재, `perf_event_paranoid = 4`, `/usr/bin/perf` 설치 확인.
  - `python3 table.py smoke.jsonl` 실행 및 `/dev/shm` 짧은 스모크 실행(`cost.py /data/build/t064 /dev/shm /dev/shm/rev129-smoke.jsonl --rates 0,1000,100000 --loggers null,fmtlog,nanolog --rounds 1 --set rev129`, SSD 쓰기 0 B, 종료 후 임시 파일 삭제).
- **미실행:**
  - SSD(`/data/db`) 본 측정(요청 제약에 따라 미실행), `perf_event_paranoid <= 1` 환경에서의 `perf stat` 실행(현재 커널 설정 `4`), `cargo test` 전체 실행(제품 코드 변경 없음).

## 2. 파일 변경표

| 구분 | 파일 | 내용 |
|---|---|---|
| 생성 | 이 리뷰 문서 | REV-129 판정과 근거 (`project_state.md`는 리뷰 문서 단독 커밋 요청에 따라 미수정) |
| 검토 | [TASK-064.md](../../04_implementation/tasks/TASK-064.md), [TASK-065.md](../../04_implementation/tasks/TASK-065.md), [TASK-066.md](../../04_implementation/tasks/TASK-066.md) | 원인 분석 · 최적화 · 존속 판정 Task 및 관문/기준 |
| 검토 | [plan.md](../perf_runs/task064-2026-12-26/plan.md), [cost.py](../perf_runs/task064-2026-12-26/cost.py), [table.py](../perf_runs/task064-2026-12-26/table.py), [build.sh](../perf_runs/task064-2026-12-26/build.sh), [common.h](../perf_runs/task064-2026-12-26/common.h), [rs/src/main.rs](../perf_runs/task064-2026-12-26/rs/src/main.rs), [ros/rb.cpp](../perf_runs/task064-2026-12-26/ros/rb.cpp), `*.cpp`, `sha.txt`, `smoke.jsonl` | 측정 계획, 도구, 하네스 8종, 예비 스모크 |

## 3. 클래스(타입) 변경표

계획 문서와 외부 측정 하네스 추가 범위로 `crates/dot-logger` 제품 코드의 타입 변경은 없다.

## 4. 리뷰 포인트

| ID | 중요도 | 위치·계약 | 문제 요약 | 처리 제안 | 처리담당 판정 | 상태 |
|---|---|---|---|---|---|---|
| RV-550 | P1 | [cost.py:15,38,53-62](../perf_runs/task064-2026-12-26/cost.py#L15), [table.py:14-16](../perf_runs/task064-2026-12-26/table.py#L14), [rs/src/main.rs:88](../perf_runs/task064-2026-12-26/rs/src/main.rs#L88) | ① `retries > 0` 거절 미검사(`spdlog`·`tracing` `found` 검증도 누락). ② `/proc/{pid}/task/*` 미정렬로 동명 스레드(`fmtlog`/`quill`/`rb`/`nanolog`)가 회차마다 뒤섞임. ③ `table.py`가 `rec["perf"]`를 미사용하고 `median(ms) * median(ghz)`로 사이클을 잘못 계산. ④ `os.sync()` 없는 `disk_bytes` 측정과 `outside_cores > 0.5` 재측정 규칙 미구현 | `r.get("retries")` > 0 즉시 실패 + `spdlog`/`tracing` 줄 수 검증 추가. `tid` 정렬·메인 표기·`Syncer` 스레드명 부여. `table.py`에 `perf` 실측 집계·방식 표기 및 실행별 `ms * ghz` 중앙값 적용. `disk_bytes`는 `os.sync()` 뒤 집계하고 `outside_cores` 0.5 초과 시 경고/재시도 동작을 명시·구현 | 수용 | Resolved |
| RV-551 | P1 | [plan.md:27-33,45,50](../perf_runs/task064-2026-12-26/plan.md#L27), [cost.py:19-21,45-47](../perf_runs/task064-2026-12-26/cost.py#L19), [common.h:55-58](../perf_runs/task064-2026-12-26/common.h#L55) | 1 ms `clock_nanosleep`의 C-state/저클럭 왜곡이 최대 550 ns/rec에 달함. `/dev/shm` 실측에서 `null` 10만 건/s가 `647 ns/rec (1.15k cyc)`로 `quill` 메인(`158 ns`)·`dot-logger` 메인(`472 ns`)보다 커 `null` 빼기가 음수가 됨. `IDLE_US=2000`에서도 `cpufreq` 어림 사이클이 `1.07k → 1.75k`(+64%)로 역전됨 | 본 측정 전 Human에게 `perf_event_paranoid <= 1` 요청해 `perf stat` 실측(`cycles`, `instructions`)을 기본 근거로 확보. `null` 빼기 폐기 후 `burst` 구간 직접 계측(`CLOCK_THREAD_CPUTIME_ID` 또는 `perf` `instructions` + 표본)으로 부른 쪽 비용 분리 | 수용 | Resolved |
| RV-552 | P1 | [deleter.rs:52](../../../crates/dot-logger/src/logger/deleter.rs#L52), [fmtlog.cpp:7](../perf_runs/task064-2026-12-26/fmtlog.cpp#L7), [common.h:35-45,60](../perf_runs/task064-2026-12-26/common.h#L35), [rs/src/main.rs:88-90](../perf_runs/task064-2026-12-26/rs/src/main.rs#L88) | ① `dot-logger`만 `AHEAD_BYTES = 1 MiB` 선행 `fdatasync`가 초당 33~183회 추가 실행되어 타 로거(`Syncer` 10회/s)와 조건이 다르고 `E5`(`SYNC_US=1 s`)로 동기화 몫 분리 불가. ② `fmtlog` 기본 `flushDelay=3 s` + 1 ms 폴링, `NanoLog` 1 µs 폴링 + 매 ms `aio_write`/`O_DSYNC`, `rosbag2` 1천 건/s MCAP 청크 미플러시. ③ `common.h` `done()`은 `durable()` 미포함 vs `dot-logger` `shutdown()`은 최종 `sync_all`·디렉터리 sync 포함. ④ `dot-logger`만 핫 루프에 `RefCell::borrow_mut()` 포함 | `fmtlog`에 `setFlushDelay(100ms 이하)`(또는 500 µs 폴링 통일) 반영하고, `NanoLog`·`rosbag2` 1천 건/s 비대칭을 명시. 종료 비대칭을 없애기 위해 **2 s 정상 상태 창 CPU**를 주 비교 지표로 쓰거나 `done()` 종료 동기화를 맞춤. `rs/src/main.rs`의 `RefCell` 제거. `E5`에 `AHEAD_BYTES` 선행 동기화 대조 추가 | 수용 | Resolved |
| RV-553 | P2 | [plan.md:41-59](../perf_runs/task064-2026-12-26/plan.md#L41), [build.sh:15](../perf_runs/task064-2026-12-26/build.sh#L15), [rs/Cargo.toml](../perf_runs/task064-2026-12-26/rs/Cargo.toml), [writer.rs:331-365](../../../crates/dot-logger/src/logger/writer.rs#L331) | ① `/data/build/t064/bin/rsbench`에 프레임 포인터와 디버그 심볼이 없어 S3의 `prof.c`가 동작하지 않으며, 3 s 실행(150~270표본)으로는 90% 설명 검증 표본이 부족함. ② S4에 부른 쪽(`try_log` 이중 시계·이중 복사) 분해 실험, `E4` 커널 쓰기 vs MCAP/CRC 분리, `AHEAD_BYTES` 선행 동기화 분리가 빠짐 | S3 전용 프로파일 빌드(`CARGO_PROFILE_RELEASE_DEBUG=1 RUSTFLAGS="-C force-frame-pointers=yes"`)와 충분한 표본 시간(10~20 s 또는 `perf record`) 명시. S4에 부른 쪽(`try_log_at`/단일 복사), `E4` 2단계(커널 쓰기 생략 vs MCAP/CRC 생략), 선행 동기화 비활성화 실험 추가 | 수용 | Resolved |
| RV-554 | P2 | [TASK-064.md:27](../../04_implementation/tasks/TASK-064.md#L27), [TASK-065.md:14](../../04_implementation/tasks/TASK-065.md#L14), [TASK-066.md:26-31](../../04_implementation/tasks/TASK-066.md#L26), [plan.md:33,62-68](../perf_runs/task064-2026-12-26/plan.md#L33) | ① S5 관문(절대 `1,400 ns`, 10만)과 `TASK-066` 기준(`rosbag2-crc` 대비 상대 배수 `1.1x`/`1.4x`, 10만·50만)이 모순됨. ② `TASK-066` 4개 비율(2속도 × 2묶음)이 서로 다른 구간에 걸릴 때의 규칙과 비교 지표(whole-run vs window) 미정의. ③ S5 3분류에 지연·링 여유·격리 교환(트레이드오프) 범주와 주 판정 지표(`cycles` vs `ns`) 미정의 | S5 관문을 `TASK-066`과 같은 상대 배수 기준으로 통일. `TASK-066` 4개 비율의 구간 교차 규칙(예: 최댓값 기준 또는 모두 ≤ 1.1x / 하나라도 > 1.4x / 나머지 Human)과 지표 명시. S5에 「트레이드오프」 범주(또는 비회귀 조건)와 `perf` 우선 판정 규칙 추가 | 수용 | Resolved |
| RV-555 | P3 | [cost.py:8,29-33,54](../perf_runs/task064-2026-12-26/cost.py#L8), [project_state.md:154](../../06_evolution/project_state.md#L154) | ① `bench_pid()`가 `docker run` 즉시 실패 시 `p.poll()` 미확인·stderr 누락. ② `nanodec | grep -c` `shell=True` + exit code 미확인. ③ `--cap-gb` 기본 `1.0`과 S2 1묶음 ~10.5 GB 괴리(실행 예시 부재). ④ `project_state.md`의 `다음 번호 REV-130`은 REV-129 진행 중 표기와 구분 필요 | `bench_pid()`에 `p.poll()`과 stderr 출력 추가, `nanodec` 파이프를 Python으로 처리. `plan.md`에 S2 실행 명령(`--cap-gb` 포함) 기재 | 수용 | Resolved |
| RV-556 | P2 | [common.h:69](../perf_runs/task064-2026-12-26/common.h#L69), [rs/src/main.rs:47](../perf_runs/task064-2026-12-26/rs/src/main.rs#L47) | ① 주 판정 지표인 `burst_cycles`가 가장 바깥에 있어 보조 지표인 `clock_gettime(CLOCK_THREAD_CPUTIME_ID)` 시스템콜 2회 + `v.push_back`의 사이클(틱당 ~4,000~5,000 cycles; `rate=1,000`에서 `null` `2,370 ns`, `rate=100,000`에서 분모가 작은 로거를 +40~50 cyc/rec 부풀림)까지 합산함. ② `call`은 전체 3 s 평균, `others`는 0.6~2.6 s(2 s) 창 평균으로 측정 창이 어긋남 | 계측 중첩을 `c(cpu_ns) → y(cycles) → t(Clock::now) → for → t → y → c → v.push_back` 순으로 고쳐 주 판정 지표 `burst_cycles`에서 `CLOCK_THREAD_CPUTIME_ID` 2회와 `v.push_back`을 제거. 가능하면 `burst_cpu`·`burst_cycles`도 정상 상태 창(`k ∈ [600, ticks - 400)`)만 합산해 `others`와 창을 맞춤 | 수용 | Resolved |
| RV-557 | P2 | [sha.txt:7](../perf_runs/task064-2026-12-26/sha.txt#L7), [cost.py:66-70](../perf_runs/task064-2026-12-26/cost.py#L66) | ① `sha.txt`의 `bin/rsbench-prof`(`2f0b2dcd7790c5d0`)가 실제 `/data/build/t064/bin/rsbench-prof`(`4a7891f3db9dd734`)와 불일치. ② `perf_event_paranoid = 4` 상태라 `perf stat` CSV 파싱(`cost.py:66-70`)과 컨테이너 `rb` 내부 `perf_event_open` 경로가 아직 미실행 상태 | `RV-556` 재빌드 시 `sha.txt`를 전체 바이너리(`rsbench-prof` 포함)로 재기록해 일치시킴. `perf_event_paranoid <= 1` 해제 직후 `/dev/shm`에서 `rosbag2-crc` 포함 전 로거의 `burst_cycles > 0`, `hw` 비공백, `table.py` `~` 미표시를 확인하고 본 측정 착수 | 수용 | Resolved |
| RV-558 | P3 | [TASK-064.md:27](../../04_implementation/tasks/TASK-064.md#L27), [TASK-066.md:28-32](../../04_implementation/tasks/TASK-066.md#L28) | ① S5 관문이 「맞바꿈」까지 더한 시제품이 1.4배를 넘을 때만 Human에게 알리도록 되어 있어, 「낭비」만으로는 1.4배 초과이고 Human 승인이 필요한 「맞바꿈」을 써야만 1.4배 이하가 되는 경계가 빠짐. ② `TASK-066` 2번("하나라도 1.4배 초과")은 같은 속도의 두 묶음이 1.4배 경계에서 엇갈릴 때(예: a `1.41x`, b `1.37x`)도 폐기 권고로 감 | S5 관문에 「낭비」만으로는 1.4배 초과해 「맞바꿈」이 필요할 때도 Human에게 먼저 확인받는 조건 추가. `TASK-066` 2번을 "같은 속도에서 두 묶음 모두 1.4배 초과"로 좁혀 경계 엇갈림은 3번(Human 판단)으로 보냄 | 수용 | Resolved |

## 5. 상세 내역

### RV-550 (P1) — `cost.py` · `table.py`의 핵심 계측·검증 버그 4건

**[리뷰어]**

1. **거절(`retries > 0`) 미검사 및 `spdlog`/`tracing` 누락 (`cost.py:53-55`, `rs/src/main.rs:88`):**
   - `plan.md:27`은 *"거절과 빠진 기록이 있으면 거기서 멈춘다"*고 정했다.
   - 그러나 `rs/src/main.rs:88`은 `try_log`가 `Err`를 반환하면 `retries += 1; std::hint::spin_loop()`으로 재시도하고 JSON에 `"retries"`를 남기며, `cost.py:55`는 `r.get("found", r["records"]) != r["records"] or r.get("bad")`만 검사하고 **`r.get("retries")`를 전혀 검사하지 않는다.** 링 포화로 거절·스핀 재시도가 생겨도 실패로 멈추지 않고 스핀 CPU가 합산된 오염 수치가 정상 기록된다.
   - 또한 `TASK-066`은 *"TASK-064와 같은 도구·조건으로 로거 여덟을"* 잰다고 했는데 `cost.py:53`은 `("quill", "fmtlog")`만 `b"\n"` 줄 수를 세고 `spdlog`, `tracing`은 검증하지 않는다.
2. **스레드 ID 미정렬로 인한 동명 스레드 뒤섞임 (`cost.py:15`, `table.py:14-16`):**
   - `cost.py:15`: `for t in glob.glob(f"/proc/{pid}/task/*"):` — `sorted()`가 없다.
   - `fmtlog`, `quill`, `rosbag2`, `nanolog`는 2~3개 스레드가 같은 `comm` 이름(`"fmtlog"`, `"rb"` 등)을 가지며 `table.py:14`는 배열 등장 순서로 `(name, 1..k)`를 묶는다. `readdir` 순서가 회차마다 달라지면 메인 스레드·백그라운드 폴링 스레드·`Syncer`·AIO 스레드가 한 버킷에 섞여 중앙값이 망가진다.
   - `cost.py:15`에서 `tid` 오름차순으로 정렬하고, `tid == pid`를 메인으로 구분하며, `common.h:35`·`rs/src/main.rs:35`의 `Syncer` 스레드에 `pthread_setname_np("syncer")`를 붙여야 한다.
3. **`perf` 경로 미완성 및 `table.py` 중앙값 곱셈 오류 (`cost.py:62`, `table.py:16`):**
   - `cost.py:62`가 `perf` 결과를 `rec["perf"]`에 저장하지만, `table.py`는 `rec["perf"]`를 전혀 읽지 않고 무조건 `cpufreq` 어림만 출력하며 어느 쪽인지도 표시하지 않는다(`plan.md:30` 미충족).
   - `table.py:16`은 실행별 사이클(`ms_s * ghz`)의 중앙값이 아니라 `median(ms_s) * median(ghz)`를 계산한다. 클럭이 회차마다 흔들리면 실제 실행별 사이클의 중앙값과 다른 값이 나온다.
4. **`disk_bytes` / `--cap-gb` 과소 계상 및 `outside_cores` 처리 미구현 (`cost.py:38, 56, 61`):**
   - `common.h` `pace` 모드의 `done()`은 `fsync`하지 않는다. `cost.py:56`은 `os.sync()` 없이 `w = written() - w0`를 읽은 직후 `TemporaryDirectory`를 삭제하므로, 페이지 캐시에 남은 마지막 쓰기가 파일 삭제로 사라지거나 다음 실행 앞의 `os.sync()`(38줄)에 빠져나가 `disk_bytes`와 `--cap-gb` 누적치가 부정확해진다.
   - `outside_cores`는 `/proc/stat`(100 Hz 양자화)과 `schedstat`(ns)을 다른 시각에 읽어 빼므로 스모크 실측에서 `-0.106`까지 음수가 발생하고, `rosbag2`는 Docker 데몬/shim CPU가 `outside_cores`에 합산되어 혼자 `0.236`까지 튄다. 또한 `plan.md:31`의 *"0.5코어를 넘은 실행이 있으면 그 묶음을 한 번 다시 재고 버린 자료도 남긴다"*가 `cost.py`에 구현되어 있지 않다(자동 재시도할지 수동 재시도할지 일치 필요).

**[처리담당]** 수용. 거절이 있으면 멈추고, spdlog · tracing의 줄 수도 센다. 스레드는 번호 순서로 정렬하고 부른 쪽은 `main`, 동기화 스레드는 `syncer`로 이름을 붙였다. 표는 `perf`의 사이클을 실행별로 더한 뒤 중앙값을 내고, 어림이면 `~`를 붙인다. 디스크에 쓴 양은 `sync` 뒤에 읽는다. 밖의 CPU가 0.5코어를 넘으면 종료 코드 3으로 알리고 다시 재는 것은 사람이 한 번 한다(rosbag2 제외).

**[리뷰어 1차 재확인 (`675fb64c`)]** `cost.py:19,58-63,72,76,86`, `table.py:7,15-23`, `common.h:45`, `rs/src/main.rs:40` 수정과 `/dev/shm` 스모크 실행으로 모두 반영·동작 확인(`fmtlog`가 `call` / `fmtlog` / `syncer`로 정확히 분리됨). **Resolved.** (`perf` 실측 경로 미실행은 `RV-557`로 추적.)

### RV-551 (P1) — 1 ms `clock_nanosleep`의 C-state/클럭 왜곡과 `cpufreq` 어림·`null` 빼기 파탄

**[리뷰어]**

`/dev/shm` 짧은 스모크(`rev129`)와 `smoke.jsonl`의 실측 수치가 현재 어림 방식의 구조적 한계를 직접 보여 준다:

| 조건 (10만 건/s, `/dev/shm`) | 메인 스레드 CPU | `ghz` | 어림 사이클/건 | `burst_p50` |
|---|---:|---:|---:|---:|
| `null` (`sink = m[0]`만 수행) | **64.5 ms/s (647 ns/rec)** | 1.78 | **1.15k** | 0.48 µs |
| `quill` (`LOG_INFO`) | 15.8 ms/s (158 ns/rec) | 2.29 | 0.36k | 6.01 µs |
| `dot-logger` 기본 (`500 µs`) | 47.2 ms/s (472 ns/rec) | 2.26 | 1.07k | 33.6 µs |
| `dot-logger` `IDLE_US=2000` | **98.4 ms/s (984 ns/rec)** | 1.78 | **1.75k** | 53.2 µs |

1. **`null` 빼기(`plan.md:45`)가 음수가 됨:** `null`의 실제 버스트 본체는 `0.48 ms/s`뿐인데, 매 1 ms `clock_nanosleep` 깨어남에서 C-state 복귀 + 저클럭(1.78 GHz) 비용이 64 ms/s 붙어 `null`이 `quill`·`dot-logger` 메인 스레드보다 커졌다(`dot-logger - null = -173 ns/rec`). `rate=0` 빈 루프에서도 `quill` `10.2 ms/s (24k cyc/tick)` vs `dot-logger IDLE_US=2000` `46.1 ms/s (74k cyc/tick)` vs `rosbag2-crc` `62.7 ms/s (99k cyc/tick)`로 어림 사이클이 4배 흔들린다.
2. **`cpufreq` 어림이 최적화 방향을 뒤집음:** `IDLE_US=2000`에서 깨어남이 1/4로 줄었는데도 C-state/저클럭 탓에 `rsbench` 어림 사이클이 `1.07k → 1.75k`(+64%), `dot-logger-io`가 `2.17k → 2.44k`(+12%)로 늘었다. `schedstat[0]`이 C-state 복귀 시간을 벽시계로 포함하고 `cpuinfo_avg_freq` 20 ms 샘플링이 실제 실행 순간의 클럭을 따라가지 못하기 때문이다.
3. **권고:** 본 측정(S2·S4) 전에 Human에게 `kernel.perf_event_paranoid <= 1` 설정을 요청해 **`perf stat`의 하드웨어 `cycles` · `instructions` 실측을 기본 판정 근거로 확보**한다(`instructions`는 클럭·C-state와 무관한 불변량). 부른 쪽 비용은 `null` 빼기 대신 **`burst` 구간 직접 측정(`CLOCK_THREAD_CPUTIME_ID` 또는 `perf` `instructions` + S3 표본)**으로 분리한다.

**[처리담당]** 수용. 한 건의 CPU를 「묶음을 넣는 동안의 부른 쪽 + 나머지 스레드」로 바꿨다. `null` 빼기는 없앴다(이제 `null`은 55 ns). 묶음 안의 사이클은 벤치가 `perf_event_open`으로 직접 센다. `perf_event_paranoid`가 풀리기 전에는 S2와 S4의 본 측정을 시작하지 않는다. Human에게 요청해 두었다. `perf`를 쓰는 길은 권한이 막혀 아직 실제로 돌려 보지 못했다(출력 해석만 예시로 확인).

**[리뷰어 1차 재확인 (`675fb64c`)]** `/dev/shm` 스모크에서 `null` 10만 건/s가 `34~55 ns`로 줄고 `fmtlog` `873 ns`가 정상 복원됨을 확인했으며, `perf_event_paranoid <= 1` 조건도 프로세스 단위 유저+커널 카운트에 정확하다. **Resolved.** (단, 신규 계측 중첩 순서는 `RV-556`으로 분리 기록.)

### RV-552 (P1) — 로거별 동기화·폴링·종료 조건의 중대한 비대칭

**[리뷰어]**

1. **`dot-logger`의 숨은 `AHEAD_BYTES = 1 MiB` 선행 `fdatasync` (`crates/dot-logger/src/logger/deleter.rs:52`):**
   - `dot-logger`는 100 ms `sync_all` 외에 `dot-logger-del`이 매 1 MiB 쓸 때마다 별도 `fdatasync`(`sync_data()`)를 호출한다(`smoke.jsonl`: 10만 건/s **33회/s**, 50만 건/s **183회/s**).
   - 이는 ① `Syncer`(초당 10회 `fdatasync`) 대비 동기화 횟수가 3~18배 많을 뿐 아니라, ② **`E5`(`SYNC_US=1000000`)에서 `SYNC_US`를 1 s로 늘려도 `AHEAD_BYTES` 선행 동기화가 꺼지지 않아 동기화 비용을 가를 수 없다.**
2. **타 로거의 동기화·폴링 비대칭 (소스·실측 확인):**
   - **`fmtlog` (`fmtlog.cpp:7`, `fmtlog-inl.h:96`):** `flushDelay` 기본값이 **3초**라 `setFlushDelay`를 낮추지 않으면 3초 `pace` 동안 유저스페이스 `FILE*` 버퍼에 머물러 `Syncer`의 100 ms `fdatasync`가 실제 데이터를 동기화하지 못한다. 또한 `pace`에서만 폴링 간격을 **1 ms**(Quill·dot-logger는 500 µs)로 따로 설정했다.
   - **`NanoLog` (`Config.h:28, 60`, 스모크 실측):** `O_DSYNC` + `POLL_INTERVAL_NO_WORK_US = 1 µs` + POSIX `aio_write`로 `rate=0`에서 15,900회/s 깨어나 `136 ms/s`, `rate=1000`에서 매 1 ms 버스트마다 `aio_write + O_DSYNC`(1,000회/s 동기화, AIO 스레드 39.5 ms/s)가 돈다. 100 ms 동기화 조건과 100배 다르므로 해석 시 분명히 구분해야 한다.
   - **`rosbag2-crc` (`ros/rb.cpp:10-12`):** `mcap` 기본 청크(768 KiB)가 차기 전에는 OS에 `write()`되지 않아 `rate=1000`(3초 ~870 KB)에서 `Syncer` 30회 `fdatasync` 대부분이 미기록 상태의 헛호출이다(10만·50만 건/s에서는 매 100 ms마다 여러 청크가 내려가 비교 가능).
3. **종료 처리(`done()`) 범위 비대칭 (`common.h:60` vs `rs/src/main.rs:88-90`):**
   - `common.h` `pace` 모드는 `done()`에서 파일 `flush`/`close`만 하고 `durable()`(`fsync` 파일+디렉터리)을 부르지 않는다. 반면 `rs/src/main.rs`는 `l.shutdown()`으로 최종 `sync_all` + 디렉터리 `sync_all` + 세그먼트 publish + 스레드 join까지 `cpu_ns`에 넣는다. 3 s 실행 중 1회 종료 비용은 `rate=1000`(3,000건)에서 건당 수천 ns로 왜곡되며, `TASK-066` 존속 배수 계산에도 불리한 편향을 준다. **2 s 정상 상태 창(window) CPU**를 주 비교 지표로 쓰거나, `common.h` `pace`의 `done()`에도 `durable()`을 맞춰 동등하게 비교해야 한다.
4. **부른 쪽 하네스 잡음 (`rs/src/main.rs:88`):** `dot-logger`만 호출마다 `w2.borrow_mut()`(`RefCell`)을 거친다. `bench`가 `done` 호출 전에 `log` 클로저를 `drop`하도록 시그니처를 고치면 `RefCell` 없이 깔끔하게 측정된다.

**[처리담당]** 수용. 앞선 동기화는 제품이 실제로 하는 일이라 값에 넣고 E5b로 가른다. fmtlog는 내보내는 간격 100 ms와 깨어나는 간격 500 µs, Quill은 내보내는 간격 100 ms로 맞췄다(Quill의 기본 200 ms도 같은 문제였다). NanoLog는 참고로만, rosbag2의 1천 건/s는 견주지 않는다고 적었다. 종료 처리는 주 지표에서 빠졌다. `RefCell`을 없앴다. 더한 것: rosbag2 컨테이너의 `seccomp`를 껐다(시스템 호출마다의 비용이 rosbag2에 불리했다).

**[리뷰어 1차 재확인 (`675fb64c`)]** `fmtlog.cpp:7-8`, `quill.cpp:8`(`sink_min_flush_interval = 100 ms`), `rs/src/main.rs:49,92`(`drop(log)`으로 `RefCell` 제거), `cost.py:29`(`--security-opt seccomp=unconfined`), `plan.md:39-47` 모두 확인. `Quill` 100 ms 조정과 `rosbag2` seccomp 해제는 타 로거 간 조건 동등성을 높이는 공정한 변경이다. **Resolved.**

### RV-553 (P2) — S3·S4 원인 분리 설계 누락 및 `prof.c` 빌드 불일치

**[리뷰어]**

1. **S3 `prof.c` 빌드 조건 불일치 및 표본 부족 (`build.sh:15`, `rs/Cargo.toml`, `record-cost-2026-12-24/{prof.c,mk.sh}`):**
   - `prof.c:24-25`는 `RBP` 프레임 포인터 워킹을 쓰며 `mk.sh:15`는 `CARGO_PROFILE_RELEASE_DEBUG=1 RUSTFLAGS="-C force-frame-pointers=yes"`로 빌드했다. 현재 `/data/build/t064/bin/rsbench`에는 `.debug_*` 섹션과 프레임 포인터가 없어 `prof.c` 스택 워킹과 심볼 해석이 깨진다.
   - 또한 3 s `pace`에서 10만 건/s의 스레드별 CPU는 150~270 ms이므로 997 µs 타이머 표본은 스레드당 150~270개뿐이다. 이 표본 수로는 세부 함수 비중의 오차가 커서 *"합이 전체의 90% 이상 설명"*을 검증하려면 S3 표본 채취는 전용 프로파일 빌드 + 10~20 s 실행(또는 `perf record`)으로 수행해야 한다.
2. **S4(E1~E6)의 누락 및 중첩 후보 3건:**
   - **부른 쪽(`try_log`) 분해 누락:** `smoke.jsonl`에서 `dot-logger` 메인 스레드(`472 ns / 1.07k cyc`)는 `Quill`(`158 ns / 0.36k cyc`)의 3배다. `writer.rs:331-365`는 호출마다 `SystemTime::now()` + `Instant::now()` 이중 시계 읽기와 `encode(&mut scratch)` → `try_record_small` 이중 복사를 수행하는데, `TASK-065`에는 `S4 부른 쪽의 비용`이 있으면서 `plan.md` S4 표(E1~E6)에는 `try_log_at` / 단일 복사 대조 실험이 빠져 있다.
   - **`E4`(쓰기 버림)의 범위 중첩 (`plan.md:43` vs `53`):** S3는 "커널 쓰기 = 쓰기만 버리는 시제품과의 차이", S4 `E4`는 "파일 형식 · 커널의 몫"으로 서술이 엇갈린다. ① 커널 `write()`만 생략(커널 몫)과 ② MCAP 인코딩 + `crc32fast` 생략(형식·CRC 몫)을 둘로 갈라야 `rosbag2-crc`(같은 MCAP+CRC) 대비 차이를 설명할 수 있다.
   - **`AHEAD_BYTES` 선행 동기화 분리 누락:** `RV-552` #1과 연결되어, `E5`(`SYNC_US=1 s`)에 `AHEAD_BYTES` 선행 `fdatasync` 비활성화 대조를 추가해야 동기화 비용을 정확히 가른다.

**[처리담당]** 수용. `build.sh … profile`로 전용 빌드를 만들고 15 s씩 스레드마다 표본 1,000개 이상으로 정했다. E4를 a · b로 나누고 E5b, E7a, E7b를 더했다.

**[리뷰어 1차 재확인 (`675fb64c`)]** `build.sh:7`, `readelf -S /data/build/t064/bin/rsbench-prof`(`.debug_info`, `.debug_line`, `.symtab` 확인), `DUR_S=15`, `plan.md` S4(`E4a`/`E4b`, `E5a`/`E5b`, `E7a`/`E7b`) 모두 확인. **Resolved.** (`sha.txt` 불일치는 `RV-557`로 기록.)

### RV-554 (P2) — 판정 기준 불일치와 분기 공백 (`TASK-064` S5 vs `TASK-066`)

**[리뷰어]**

1. **S5 관문과 `TASK-066` 존속 기준의 모순 (`TASK-064.md:27`, `TASK-065.md:14`, `TASK-066.md:26-31`):**
   - `TASK-066`은 클럭 변동을 이유로 같은 묶음의 `rosbag2-crc` 대비 상대 배수(`≤ 1.1x` / `1.1~1.4x` / `> 1.4x`, 10만·50만 둘 다)로 판정하는데, `TASK-064` S5 관문은 10만 건/s **절댓값 `1,400 ns`** 하나만 걸려 있다.
   - `smoke.jsonl`처럼 `rosbag2-crc`가 `1,649 ns`면 `1,600 ns`(`0.97x`, `TASK-066` 존속)가 S5 관문에 걸리고, `rosbag2-crc`가 `950 ns`면 `1,400 ns`(`1.47x`, `TASK-066` 폐기)가 S5를 통과하는 모순이 생긴다. S5 관문도 `TASK-066`과 같은 상대 배수 기준으로 맞춰야 한다.
2. **`TASK-066` 표의 구간 교차 규칙 및 지표 공백 (`TASK-066.md:26-31`):**
   - 2속도(10만·50만) × 2묶음 = 4개 비율이 서로 다른 구간에 걸릴 때(예: 10만 `1.05x`, 50만 `1.35x`, 또는 한 속도만 `> 1.4x`)의 판정이 표에 없다. 예컨대 "4개 비율 모두 `≤ 1.1x` → 존속 권고, 하나라도 `> 1.4x`이고 추가 절감 불가 확인 → 폐기 권고, 그 외 → S2 표와 함께 Human 판단"처럼 사전에 닫힌 분기를 정해야 한다.
   - 비교 수치가 `whole-run cpu_ns / n`인지 `2 s window` CPU인지도 미리 못 박아야 한다.
3. **S5 분류의 「트레이드오프」 누락 및 주 지표 미지정 (`plan.md:33, 62-68`):**
   - `E1`(`IDLE_US`), `E6`(`BATCH_US`), `E2`(단일 스레드 통합)는 보장과 파일 바이트를 깨지는 않지만 네트워크 지연·링 여유·디스크 멈춤 격리와 맞바꾸는 비용이다. 「낭비(보장·지연·메모리·격리 비회귀) / 트레이드오프(지연·메모리·격리와 교환) / 보장의 비용 / 모름」으로 4분류하거나 「낭비」 조건에 `TASK-065` 비회귀 조건을 명시해야 S5 → TASK-065가 일관된다.
   - `plan.md:33`의 *"두 묶음에서 방향이 같고 범위가 겹치지 않을 때만 차이로 적는다"*가 `cycles`(`perf`) 우선인지 `ns` 기준인지도 측정 전에 정한다.

**[처리담당]** 수용. S5 관문을 TASK-066과 같은 비율로 맞추고, 네 비율의 갈래를 순서대로 닫았다. 지표는 사이클이다. 「맞바꿈」 분류를 더하고 「낭비」에 회귀가 없어야 한다는 조건을 넣었다.

**[리뷰어 1차 재확인 (`675fb64c`)]** `TASK-064.md:27`, `TASK-065.md:14`, `TASK-066.md:23-34`, `plan.md:77-86` 확인. 모순과 큰 공백은 해소됐다. **Resolved.** (남은 세부 경계 2건은 `RV-558`로 기록.)

### RV-555 (P3) — `cost.py` 견고성 및 문서 정리

**[리뷰어]**

1. **`cost.py:29-33`:** `bench_pid()` 루프에서 `p.poll() is not None`을 확인하지 않아 `docker run`이 즉시 실패해도 4초 기다린 뒤 `stderr` 없이 `"rosbag2 did not start"`로 종료한다.
2. **`cost.py:54`:** `nanolog` 검증이 `shell=True` + `grep -c mnopq`로 되어 있어 `nanodec` 실패 시 종료 코드 확인 없이 `ValueError`로 깨진다. Python에서 `nanodec` stdout의 `b"mnopq"` 포함 줄을 직접 세는 편이 안전하다.
3. **`cost.py:8`:** `--cap-gb` 기본값이 `1.0`인데 S2 1묶음이 약 10.5 GB다. `plan.md`에 실제 S2 실행 명령(`--cap-gb` 값 포함)을 적어 두는 것을 권한다.
4. **`project_state.md:154`:** 현재 `REV-129` 리뷰 진행 중이므로 완료 전 `다음 번호 REV-130 · RV-550` 표기는 리뷰 종료 시점에 갱신되도록 주의한다.

**[처리담당]** 수용. 컨테이너가 바로 끝나면 오류 내용을 내고 멈춘다. `nanodec`은 종료 코드를 확인하고 Python에서 센다. S2의 실행 명령을 `plan.md`에 적었다. 상태 문서의 번호 표기를 고쳤다.

**[리뷰어 1차 재확인 (`675fb64c`)]** `cost.py:34,59`, `plan.md:53-55`, `project_state.md` 반영 확인. **Resolved.**

### RV-556 (P2, 1차 재확인 신규) — `burst_cycles` 계측 중첩 순서 결함 및 측정 창 불일치

**[리뷰어]**

1. **주 판정 지표(`burst_cycles`)가 `CLOCK_THREAD_CPUTIME_ID` 시스템콜 2회를 감쌈 (`common.h:69`, `rs/src/main.rs:47`):**
   - 현재 순서: `y = cycles()` → `c = cpu_ns(CLOCK_THREAD_CPUTIME_ID)` → `t = Clock::now()` → `for (...) log(...)` → `v.push_back(Clock::now() - t)` → `burst_cpu += cpu_ns(...) - c` → `burst_cycles += cycles() - y`.
   - `CLOCK_THREAD_CPUTIME_ID`는 vDSO가 아닌 커널 시스템콜이므로 2회 호출 + `v.push_back`만으로 틱당 약 1.8~2.4 µs(약 4,000~5,000 cycles)가 든다(방금 `/dev/shm` 스모크 `rate=1,000`에서 `null` `2,370 ns / ~4,686 cyc`, `fmtlog` `1,789 ns`, `dot-logger` `2,336 ns`).
   - 주 판정 지표인 `burst_cycles`가 가장 바깥에 있어 이 시스템콜 2회와 `v.push_back`의 사이클이 그대로 합산된다. `rate=100,000`에서는 모든 로거에 약 +40~50 cyc/rec가 더해져 분모가 작은 `rosbag2-crc`·`Quill` 대비 `dot-logger` 비율을 미세하게 낮추는 방향(dot-logger에 약간 유리)으로 작용하고, `rate=1,000`에서는 실제 로거 호출 비용의 10배 이상을 덮는다.
   - **수정:** 계측 순서를 `c = cpu_ns(...)` → `y = cycles()` → `t = Clock::now()` → `for` → `el = Clock::now() - t` → `burst_cycles += cycles() - y` → `burst_cpu += cpu_ns(...) - c` → `v.push_back(el)`로 바꾸면 `burst_p50/p99`는 순수 루프만, 주 지표 `burst_cycles`는 `CLOCK_THREAD_CPUTIME_ID` 시스템콜 2회와 `v.push_back` 없이 측정된다.
2. **측정 창 불일치 (`call` 0~3 s vs `others` 0.6~2.6 s):**
   - `rosbag2-crc`는 99.6%가 `call`(전체 3 s 평균)이고 `dot-logger`·`Quill`·`fmtlog`는 80~90%가 `others`(중간 2 s 창 평균)다. `ticks >= 1000`일 때 `k ∈ [600, ticks - 400)` 구간만 `burst_cpu`·`burst_cycles`를 누적하고 그 구간의 `burst_n`으로 나누면 두 항이 정확히 같은 정상 상태 2 s 창을 보게 된다.

**[처리담당]** 수용. 사이클을 가장 안쪽에서 읽고, 묶음 시간의 기록은 두 읽기 밖으로 뺐다. 부른 쪽도 다른 스레드를 보는 창(시작 뒤 550 ms ~ 끝나기 450 ms 전)만 더하고, 그 창의 건수(`burst_n`)로 나눈다. 고친 뒤 `null`은 10만 건/s에서 15 ns다.

**[리뷰어 2차 재확인 (`9a9bfe88`)]** `common.h:71-73`, `rs/src/main.rs:48-50`, `table.py:18` 및 `/dev/shm` 짧은 스모크(`null` `15 ns / ~35 cyc`, `dot-logger` `2,242 ns / ~5,243 cyc`)로 확인 완료. **Resolved.**

### RV-557 (P2, 1차 재확인 신규) — `sha.txt` `bin/rsbench-prof` 해시 불일치 및 `perf` 경로 사전 확인 관문

**[리뷰어]**

1. **`sha.txt` 불일치:** [sha.txt:7](../perf_runs/task064-2026-12-26/sha.txt#L7)는 `2f0b2dcd7790c5d0  bin/rsbench-prof`이나 실제 `/data/build/t064/bin/rsbench-prof`의 `sha256sum`은 `4a7891f3db9dd734`다(나머지 8개 바이너리는 모두 일치). `RV-556` 재빌드 후 9개 바이너리 전체의 `sha.txt`를 함께 갱신해 일치시킨다.
2. **`perf` 경로 미실행 경계:** `perf_event_paranoid = 4`로 `cost.py:66-70`의 `perf stat -x , --per-thread` 파싱과 컨테이너 `rb` 내부 `perf_event_open` 성공 여부는 정적 확인만 마쳤다. 권한 해제 직후 본 측정 전에 `/dev/shm`에서 `rosbag2-crc` 포함 전 로거로 1회 돌려 ① `burst_cycles > 0`, ② `hw` 비공백(`cycles_s`, `instructions_s`), ③ `table.py`에 `~` 미표시 여부를 확인하고 시작한다.

**[처리담당]** 수용. 전용 빌드를 먼저 만들고 전체를 빌드한 뒤 아홉 개 해시가 실제 파일과 같은 것을 확인했다. 권한이 풀리면 `/dev/shm`에서 모든 로거의 사이클이 세어지는지 먼저 보는 것을 `plan.md`에 넣었다.

**[리뷰어 2차 재확인 (`9a9bfe88`)]** `/data/build/t064` 9개 바이너리 전체의 `sha256sum`이 `sha.txt`와 100% 일치(`ALL_MATCH: True`)하고 `plan.md:27`에 `/dev/shm` 사전 확인 관문이 반영됨을 확인. **Resolved.**

### RV-558 (P3, 1차 재확인 신규) — S5 관문 및 `TASK-066` 경계 2건 다듬기

**[리뷰어]**

1. **`TASK-064.md:27` S5 관문:** 「낭비」만 없앤 시제품은 `1.4배`를 넘고 Human 승인이 필요한 「맞바꿈」을 더해야만 `1.4배` 이하가 되는 경우에도, `TASK-065` 착수 전에 그 「맞바꿈」을 수용할지 Human에게 먼저 묻도록 한 줄 보탠다.
2. **`TASK-066.md:28-32` 2번 갈래:** "하나라도 1.4배 초과"는 한 속도의 묶음 `a`가 `1.41배`, 묶음 `b`가 `1.37배`처럼 두 묶음이 경계에서 엇갈릴 때도 폐기 권고(2번)로 간다. `plan.md:33`(두 묶음 일치)과 정렬하려면 2번을 **"같은 속도에서 두 묶음 모두 1.4배 초과"**로 좁히고, 한 묶음만 넘은 경우는 3번(Human 판단)으로 넘기는 편이 탄탄하다.

**[처리담당]** 수용. 「맞바꿈」을 써야만 1.4배 안에 드는 경우도 먼저 묻고, 폐기 권고는 같은 속도에서 두 묶음 모두 1.4배를 넘을 때로 좁혔다.

**[리뷰어 2차 재확인 (`9a9bfe88`)]** `TASK-064.md:27`과 `TASK-066.md:31` 반영 확인. **Resolved.**

## 6. 요청 4개 질문별 진단 요약

1. **로거별 조건 동등성:** **동등하지 않다(`RV-552`).** `dot-logger`의 `AHEAD_BYTES = 1 MiB` 선행 `fdatasync`(초당 33~183회), `fmtlog`의 기본 `flushDelay = 3 s` 및 1 ms 폴링, `NanoLog`의 1 µs 폴링 + 매 ms `aio_write`/`O_DSYNC`, `rosbag2`의 1천 건/s 청크 미플러시, `common.h` `done()`(`durable()` 없음) vs `dot-logger` `shutdown()`(최종 sync 포함)의 비대칭을 정리·보정한 뒤 재야 한다.
2. **`cost.py` · `table.py` 계측 정확성:** **수정 필수(`RV-550`, `RV-551`).** `retries` 미검사, 동명 스레드 미정렬 뒤섞임, `perf` 미집계 및 `median * median` 곱셈 오류, `os.sync()` 없는 `disk_bytes`, 그리고 1 ms `clock_nanosleep`의 C-state/클럭 왜곡(최대 550 ns/rec, `null` 빼기 음수, `cpufreq` 어림 역전)이 확인됐다. 본 측정 전 `perf_event_paranoid <= 1` 확보와 스크립트 수정이 필요하다.
3. **S3 · S4 원인 분리 가능성:** **핵심 후보 3건 누락 및 빌드 불일치(`RV-553`).** `prof.c`용 프레임 포인터·디버그 심볼 빌드와 충분한 표본 시간이 필요하고, S4에 ① 부른 쪽(`try_log` 이중 시계·이중 복사), ② `E4` 커널 쓰기 vs MCAP/CRC 분리, ③ `AHEAD_BYTES` 선행 동기화 분리를 추가해야 원인을 가를 수 있다.
4. **S5 · `TASK-066` 판정 기준의 사전 충분성:** **보완 필요(`RV-554`).** `TASK-064` S5 관문(절대 `1,400 ns`)과 `TASK-066`(상대 배수 `1.1x`/`1.4x`)을 통일하고, `TASK-066` 4개 비율의 교차 분기 규칙과 비교 지표(whole-run vs window), S5의 「트레이드오프」 범주 및 `cycles` vs `ns` 주 판정 지표를 측정 전에 못 박아야 한다.

## 7. 1차 재확인 결과 (2026-12-26, `git diff 0e296e69..675fb64c`)

- **종합 판정:** **Conditional** — 기존 지적 6건(`RV-550`~`RV-555`) 모두 **Resolved**, 신규 지적 P1 0 · P2 2 · P3 1(`RV-556`~`RV-558`, 상태 `Open`, 다음 지적 번호 `RV-559`).
- **신규 변경 4건 평가:**
  1. **① 한 건의 CPU = 묶음 안의 부른 쪽 + 나머지 스레드:** 1 ms `clock_nanosleep` C-state 잡음(최대 550 ns/rec)과 종료(`shutdown` vs `done`) 비대칭을 제거한 올바른 전환이다. 다만 `burst_cycles`가 `CLOCK_THREAD_CPUTIME_ID` 2회 시스템콜을 바깥에서 감싸고 있어 분모가 작은 `rosbag2-crc`·`Quill`에 +40~50 cyc/rec(10만 건/s)·+4,500 cyc/rec(1천 건/s)가 얹히는 순서 결함과 3 s vs 2 s 창 차이를 `RV-556`으로 고친다.
  2. **② `perf_event_open` 직접 계측:** 구조체 크기(`128 = PERF_ATTR_SIZE_VER7`, 커널 허용)와 `perf_event_paranoid <= 1` 조건은 타당하며, 중첩 순서만 `RV-556`으로 정리하고 권한 해제 직후 `/dev/shm` 실측 검증(`RV-557`)을 거친다.
  3. **③ Quill `sink_min_flush_interval` 200 → 100 ms & ④ `rosbag2` `seccomp=unconfined`:** 둘 다 타 로거 조건을 동등하게 맞추는 공정한 수정으로 통과.
- **S5 · `TASK-066` 갈래 검토:** 1 → 2 → 3 순서로 닫혀 큰 공백은 해소됐다. 다만 「낭비」만으로는 1.4배 초과해 「맞바꿈」이 필요한 경우의 S5 Human 확인과, `TASK-066` 2번의 두 묶음 경계 엇갈림 처리를 `RV-558`로 다듬는 것을 권한다.
- **1차 재확인 검증 경계:**
  - **직접 실행·확인:** `git diff 0e296e69..675fb64c` 15개 파일 전수 검토, `/data/build/t064` 9개 바이너리 `sha256sum` 대조(`rsbench-prof` 1건 불일치 확인) 및 `readelf -S rsbench-prof` 디버그 섹션 확인, `Quill` `BackendOptions.h:332` 확인, `sizeof(perf_event_attr)=144 / VER7=128` 확인, `table.py smoke.jsonl` 실행, `/dev/shm` 짧은 스모크(`null,fmtlog,dot-logger` × `0,1000,100000` 1회, SSD 쓰기 0 B, 임시 파일 삭제 완료).
  - **미실행:** `perf_event_paranoid <= 1` 환경에서의 `perf stat` 및 `perf_event_open` 실측(현재 커널 설정 `4`), SSD(`/data/db`) 본 측정(요청 제약).

## 8. 2차 재확인 결과 (2026-12-26, `git diff b1c67668..9a9bfe88`)

- **종합 판정:** **Pass (`Resolved`)** — 기존 지적 9건(`RV-550`~`RV-558`) 모두 해결, 신규 차단 지적 0건(다음 지적 번호 `RV-559` 유지).
- **비차단 참고 메모:** `smoke.jsonl` 앞 4행(`smoke3`, 이전 형식)에 `burst_n` 필드가 없어 `table.py smoke.jsonl` 실행 시 `KeyError: 'burst_n'`이 발생한다(새 바이너리로 생성한 JSONL에는 `burst_n`이 항상 포함되므로 본 측정에는 영향 없음). 구 스모크 호환이 필요하면 `table.py:18`을 `r.get("burst_n", r["n"])`로 두면 된다.
- **2차 재확인 검증 경계:**
  - **직접 실행·확인:** `git diff b1c67668..9a9bfe88` 10개 파일 전수 확인, `/data/build/t064` 9개 바이너리 전체 `sha256sum`과 `sha.txt` 100% 일치 확인, `/dev/shm` 짧은 스모크(`null,dot-logger` × `100000` 1회, `null` `15 ns`, SSD 쓰기 0 B, 임시 파일 삭제 완료).
  - **미실행:** `perf_event_paranoid <= 1` 환경에서의 `perf stat` · `perf_event_open` 실측(현재 커널 설정 `4`, 해제 직후 `/dev/shm` 전 로거 사전 확인 조건부), SSD(`/data/db`) 본 측정(요청 제약).

## 9. 다음 액션

- `REV-129` 통과(`Resolved`). `kernel.perf_event_paranoid <= 1` 해제 후 `/dev/shm`에서 전 로거 1회 사전 확인(`burst_cycles > 0`, `~` 미표시)을 거친 뒤 S2 본 측정을 진행한다. (다음 신규 리뷰 `REV-130`, 다음 지적 `RV-559`.)
