# REV-143 — Windows CI 시험 수정과 TASK-062 S6 성능 재측정 계획 독립 리뷰

| 항목 | 내용 |
|---|---|
| 일자 / 리뷰어 | 2026-12-29 / Antigravity 독립 리뷰 세션 `61e5d617` |
| 요청 | 개발 세션 `c4a58163`, Orca 메시지 `msg_b744f3ef5a8e` · 범위 보충 `msg_27283fe2127f` |
| 대상 | (1) Windows CI 시험 수정: `/home/lim8603/src/dot-logger`, `feature/task-065-s7-ci`, `34739da5..87ba7d7d` (`crates/dot-logger/src/logger/path_tests.rs`, +5 / -2) · (2) TASK-062 S6 성능 재측정 계획: `/data/build/wt-s6`, `feature/task-062-s6`, `5545b7d8^..8231686b` (`.cowork/05_verification/perf_runs/task062-s6-2026-12-29/{plan.md, build.sh, run.py, s6.py, sum.py}`, 5개 파일, +282줄) |
| 기준 | [REV-135](REV-135_TASK065_S3_REVIEW.md) `RV-583`, [2026-12-26 S6 계획](/data/build/wt-s6/.cowork/05_verification/perf_runs/task062-s6-2026-12-26/plan.md) ([REV-127](/data/build/wt-s6/.cowork/05_verification/reviews/REV-127_TASK062_S6_PLAN_REVIEW.md) · [REV-128](/data/build/wt-s6/.cowork/05_verification/reviews/REV-128_TASK062_S6_PERFORMANCE_DOC_REVIEW.md)), [TASK-066 판정 자료](../perf_runs/task066-2026-12-29/verdict.md) ([REV-141](REV-141_TASK066_VERDICT_REVIEW.md) · [REV-142](REV-142_TASK066_CACHE_REVIEW.md)) |
| 종합 판정 | **Pass** (1차 재확인 2026-12-29, `wt-s6` `8231686b..0419e506`) · (1) 시험 수정 지적 0건, (2) `RV-618`~`RV-619` 2건 모두 해소, 신규 0건 (다음 번호 `RV-620`) |
| 상태 | **Resolved** |

## 1. 요약정리

**두 대상을 가르면 (1) Windows CI 시험 수정(`feature/task-065-s7-ci` `34739da5..87ba7d7d`)은 지적 0건으로 바로 푸시 가능하며, (2) TASK-062 S6 재측정 계획·도구(`/data/build/wt-s6` `5545b7d8^..8231686b`)는 본 측정을 띄우기 전에 고쳐야 할 P2 2건(`RV-618`, `RV-619`)이 있다.**

### (1) Windows CI 시험 수정 (`34739da5..87ba7d7d`) — 지적 0건

1. **원인(시험 시간 여유 vs 제품 결함):** 제품 결함이 아니라 Windows 타이머 해상도(`~15.6 ms`)와 CI 병렬 부하 아래에서의 시험 시간 여유 부족이다.
   - `Writing::run`([direct.rs:475-487](../../../crates/dot-logger/src/logger/host/direct.rs#L475-L487))에서 `pause_at(5)`는 `!sync && self.due(...)`(`else if wrote`) 분기에서만 실행되고, `sync`(`since >= sync_every`)가 참이면 `drain()` + `begin_sync()`를 수행한 뒤 `held_since = None`으로 되돌린다(정상 제품 계약).
   - `full`(`>= 32`건) 미만의 단건 기록이 일반 묶음으로 나가려면 첫 깨어남(`idle_wait`)에서 `held_since`를 기록하고 다시 `park_timeout(batch_wait = 10 ms)` 뒤 깨어나야 한다. `sync_every = 20 ms`에서는 Windows 타이머 틱과 `check-feature-matrix.py` 4번째 조합 실행의 부하로 두 차례 대기가 `20 ms`를 넘기 쉬워 매번 `sync`가 먼저 참이 되었고, 1~2건씩 `drain()`으로만 소비되면서 30초(`BOUND`) 동안 `pause_at(5)`에 닿지 못했다(`ci-162021390270.log:3803, 3985-3986`; 앞선 3개 조합 `:330, 1492, 2630`은 통과).
2. **원래 결함(`REV-135` `RV-583`) 검출 유지:** `SYNC = 300 ms`(`batch_wait 10 ms`의 30배)로 넓혀 1단계 일반 묶음 정지가 안정적으로 성립하고, 정지 중 64건(`full`: `64 >= half 32`, `batch_records 64`)을 넣은 뒤 `2 * SYNC`(`600 ms`)를 기다려 정지를 풀기 때문에 다음 루프 첫 바퀴에서 **`sync`와 `due`가 동시에 참**인 경합이 결정론적으로 만들어진다. `drain()`이 먼저 대기 중이던 64건(`left = pending_len()`)만 고정하고 `hold_writes`에서 멈추므로 그사이 추가한 3건은 `settled`(`waited`)에 섞이지 않으며, 일반 `write()`를 먼저 수행하도록 퇴행하면 `settled == waited + 3`이 되어 단언(`(waited + 3, waited)`)이 실패한다.
3. **같은 약점이 다른 시험에 있는지 전수 확인:** 코드베이스 전체의 `pause_at` 훅 3곳(`direct.rs:486`의 `5`, `:681`의 `1`, `:687`의 `2`) 중 `!sync` 분기 전용인 `pause_at(5)`를 쓰는 시험은 이 시험 **하나뿐**이다. `pause_at(1)`·`pause_at(2)`를 부르는 4개 시험(`path_tests.rs:849, 962, 987, 1827`)은 모두 `sync_every = LONG`(`60 s`)이며 `write()` 내부라 `sync`와 경쟁하지 않는다. 짧은 `sync_every`(`5 ~ 50 ms`)를 쓰는 나머지 시험(`path_tests.rs:556, 901, 1061, 1444, 1594`, `logger/tests.rs`, `deleter.rs`, `host.rs`, `tc_013_affinity.rs`, `tc_015_golden.rs`, `tc_017_loss.rs`)과 `sleep(50 ms)` 부정 단언 2건(`path_tests.rs:1400, 1488`, 상대 주기 `LONG` 또는 `hold_writes` 고정)도 `batch_wait < sync_every` 타이머 경합에 의존하지 않는다.

### (2) TASK-062 S6 성능 재측정 계획 (`5545b7d8^..8231686b`) — P2 2건 (`RV-618`, `RV-619`)

- **로거 간 조건 및 `build.sh` 보충(`8231686b`):** A단계 CPU를 과포화 재시도 실행 대신 TASK-066 정속 측정(10만 · 50만 건/s, 동일 프로세스 100 ms 동기화, 하드웨어 사이클 · `ns`)으로 바꾸고, 의미 없는 `tmpfs` 비교를 빼며, `/data/build/t066` 동일 바이너리(`smoke/sha.txt` 일치 확인)와 `mk.sh` 기반 `profiling` 제거 하네스(`hoff`)를 쓰고, `rosbag2-crc+cache`(`100 MiB`) `lat` 추가 및 싣는 규칙 8~10(`REV-142` 전체 최댓값 병기, `dot-logger` 재시도 대기 명시, 첫 문단 한계 명시)을 더한 설계는 공정하다.
- **보완 필요(`RV-618`, `RV-619`):** ① 새 계획에 맞춰 고치지 않은 `sum.py`가 즉시 크래시하며 `build.sh`가 기존 `/data/build/s6b/src` 위에 덮어써 재빌드 시 잔류 파일 위험이 있고(`RV-618`), ② 본 측정 전 확정해야 할 B단계 `file-net` 시작값·예산 소진 규칙과 A단계 `rosbag2-default` CPU 출처 공백 및 `rosbag2-crc+cache` 2 s `lat` 한계가 빠져 있다(`RV-619`).

## 2. 파일 변경표

| 구분 | 파일 | 내용 |
|---|---|---|
| 수정 | [path_tests.rs](../../../crates/dot-logger/src/logger/path_tests.rs) (`34739da5..87ba7d7d`) | `a_due_synchronization_does_not_follow_later_records`의 `SYNC`를 `20 ms → 300 ms`, 대기 시간을 `40 ms → 2 * SYNC`로 확대 (지적 0건) |
| 추가 | [plan.md](/data/build/wt-s6/.cowork/05_verification/perf_runs/task062-s6-2026-12-29/plan.md) | 2026-12-29 재측정 계획 변경점 및 싣는 규칙 8~10 (`RV-619`) |
| 추가/수정 | [build.sh](/data/build/wt-s6/.cowork/05_verification/perf_runs/task062-s6-2026-12-29/build.sh) (`8231686b`) | `mk.sh`로 `hoff`를 빌드하고 `gen` · `q`를 `/data/build/s6b/bin`으로 복사 (`RV-618`) |
| 추가 | [run.py](/data/build/wt-s6/.cowork/05_verification/perf_runs/task062-s6-2026-12-29/run.py) | `/data/build/t066` 바이너리 사용, `rosbag2-crc+cache`(`100 MiB`) `lat` 전용 추가, 9종 순환 (`RV-619`) |
| 추가 | [s6.py](/data/build/wt-s6/.cowork/05_verification/perf_runs/task062-s6-2026-12-29/s6.py) | `A C D` / `B` 분할 실행, `tmpfs` 제거, `t066` 해시 기록 (`RV-619`) |
| 추가 | [sum.py](/data/build/wt-s6/.cowork/05_verification/perf_runs/task062-s6-2026-12-29/sum.py) | `2026-12-26/sum.py` 사본 그대로여서 새 출력에서 크래시 (`RV-618`) |

## 3. 타입 변경표

제품 코드 타입 변경 없음(시험 코드 1곳 및 측정 계획·스크립트 5개 파일).

## 4. 리뷰 포인트

| ID | 중요도 | 위치 | 요약 | 상태 |
|---|---|---|---|---|
| RV-618 | P2 | [sum.py:4-16](/data/build/wt-s6/.cowork/05_verification/perf_runs/task062-s6-2026-12-29/sum.py#L4-L16), [build.sh:5](/data/build/wt-s6/.cowork/05_verification/perf_runs/task062-s6-2026-12-29/build.sh#L5) | `sum.py`가 삭제된 `cmp-mem.jsonl`, `thr` 없는 `rosbag2-crc+cache`, 분할 폴더(`out-acd`/`out-b`), 제외된 A단계 `CPU ns/rec` 및 규칙 8 전체 `max` 미반영으로 즉시 실패하며, `build.sh:5`가 기존 `/data/build/s6b/src`를 지우지 않고 덮어씀 | Resolved |
| RV-619 | P2 | [plan.md:10-14, 27-31](/data/build/wt-s6/.cowork/05_verification/perf_runs/task062-s6-2026-12-29/plan.md#L10-L31), [s6.py:72-75](/data/build/wt-s6/.cowork/05_verification/perf_runs/task062-s6-2026-12-29/s6.py#L72-L75), [run.py:57](/data/build/wt-s6/.cowork/05_verification/perf_runs/task062-s6-2026-12-29/run.py#L57) | B단계 `file-net` 시작값·예산(`38`/`32 GB`)이 12-26 이전 그대로이고 예산 소진 시 이어 재기 여부의 사전 규칙이 없으며, A단계 `rosbag2-default`의 정속 CPU 출처(`task066`에 없음)와 `rosbag2-crc+cache` 2 s `lat` 미포화 비대칭이 `plan.md`에 빠져 있음 | Resolved |

## 5. 상세 내역

### RV-618 — `sum.py` 신규 계획 미반영(즉시 크래시 3건 · 제외 지표 출력) 및 `build.sh` 덮어쓰기 위험 (P2)

**[리뷰어]**
1. **`sum.py`의 즉시 크래시 3건 및 계획 불일치 ([sum.py:4-16](/data/build/wt-s6/.cowork/05_verification/perf_runs/task062-s6-2026-12-29/sum.py#L4-L16)):** `5545b7d8`에 들어온 `sum.py`가 `2026-12-26/sum.py`와 바이트 단위로 동일하다.
   - `sum.py:5`: 제거된 `cmp-mem.jsonl`을 무조건 열어 `FileNotFoundError`로 중단된다.
   - `sum.py:10`: `lat`만 실행되는 `rosbag2-crc+cache`(`run.py:62`)에 대해 빈 `pick(ssd, n, "thr")`의 `st.median`을 호출해 `StatisticsError`로 중단된다.
   - `sum.py:4`: `plan.md:14`와 `s6.py:4`가 `A·C·D`와 `B`를 서로 다른 새 폴더(`out-acd`, `out-b`)에 쓰도록 강제하는데 단일 폴더 `D` 하나만 받는다.
   - `sum.py:9, 12`: `plan.md:10`에서 싣지 않기로 한 A단계 `CPU ns/rec`를 여전히 출력하며, 싣는 규칙 8(모든 회 가운데 가장 큰 `max`)을 별도 값으로 드러내지 않는다.
2. **`build.sh` 재빌드 시 기존 소스 잔류 위험 ([build.sh:5](/data/build/wt-s6/.cowork/05_verification/perf_runs/task062-s6-2026-12-29/build.sh#L5)):**
   - `mkdir -p $W/bin $W/src $W/q/src/bin; git -C $R archive $C | tar -x -C $W/src`가 기존 `/data/build/s6b/src`(현재 `87ba7d7d` 예행 빌드 존재) 위에 그대로 푼다. `git archive`는 파일 `mtime`을 커밋 시각으로 설정하므로(`/data/build/s6b/src/Cargo.toml` `05:55:39` < 기존 `hoff` `05:59:23`), 다른 커밋으로 재빌드할 때 삭제된 파일이 남거나 `t-q` 증분 빌드 타임스탬프가 어긋날 수 있다.

**처리 제안:** `sum.py`를 여러 폴더(또는 선택적 `A·C·D` / `B` 인자) 지원, `cmp-mem.jsonl` 제거, `rosbag2-crc+cache` `lat` 전용 처리, A단계 `CPU` 열 제거, `lat` 전체 최댓값(`max`) 병기 구조로 고친다. `build.sh`는 `git archive` 전에 `rm -rf "$W/src" "$W/q"`를 실행하거나 `mk.sh`처럼 임시 디렉터리에서 빌드·복사한다.

**[처리담당]** (`c4a58163`, 2026-12-29) 수용. `sum.py`를 새로 써 폴더 여러 개를 받고, 없는 단계는 건너뛰고, A의 CPU를 내지 않고, 모든 회의 가장 긴 호출을 낸다. 예행 자료에서 돌고, 앞 자료에서 네트워크 · 무손실 · 조회 값이 옛 도구와 같다. `build.sh`는 `src`와 `q`를 지우고 푼다.

### RV-619 — B단계 `file-net` 예산 소진 규칙 · 시작 속도 및 A단계 `rosbag2-default` CPU 공백 사전 확정 필요 (P2)

**[리뷰어]**
1. **B단계 `file-net` 시작값 · 예산과 소진 시 사전 규칙 ([s6.py:72-75](/data/build/wt-s6/.cowork/05_verification/perf_runs/task062-s6-2026-12-29/s6.py#L72-L75), [plan.md:14, 27](/data/build/wt-s6/.cowork/05_verification/perf_runs/task062-s6-2026-12-29/plan.md#L14)):**
   - `2026-12-26` 측정에서도 `("file-net", "size:65536", 128, 1935, 1, 32)`가 탐색 후 `60 s` 확인 1회 실패만으로 `23.2 of 32 GB` 상한에 걸려 멈췄고(`2026-12-26/out/lossless-result.jsonl:13`), 사후에 `resume.py`로 `2,431 rec/s`를 이어 쟀다.
   - TASK-065 S4~S7로 쓰기 경로가 빨라진 뒤에도 `s6.py:72-75`의 시작값(`36000`, `1935` 등)과 예산(`38 GB`, `32 GB`)이 12-26 이전 그대로이며, `plan.md`에 `Budget` 도달 시 「재지 못함」으로 마칠지 멈춘 후보부터 1회 이어 잴지 사전 규칙이 없다.
2. **A단계 `rosbag2-default`의 CPU 출처 공백 및 `rosbag2-crc+cache` 2 s `lat` 한계 ([run.py:57](/data/build/wt-s6/.cowork/05_verification/perf_runs/task062-s6-2026-12-29/run.py#L57), [plan.md:10, 29-31](/data/build/wt-s6/.cowork/05_verification/perf_runs/task062-s6-2026-12-29/plan.md#L10)):**
   - `run.py:57`은 `rosbag2-default`(CRC 없음)를 포함하지만 `plan.md:10`이 CPU 출처로 지정한 `task066-2026-12-29`(`main.jsonl` · `cache.jsonl`)에는 `rosbag2-default`가 없다(`rosbag2-crc`, `rosbag2-crc+cache`만 존재). 문서에 해당 행 CPU를 「미측정(`—`)」으로 둘지 측정 전에 정해야 한다.
   - 또한 `rosbag2-crc+cache`(`100 MiB`)의 2 s `lat`(`202,000 × 256 B ≈ 50 MiB < 100 MiB`)은 측정 구간 동안 이중 버퍼가 포화되지 않아 실제 디스크 쓰기가 `close()` 뒤에만 일어나는 구조(`rosbag2`에 유리한 비대칭)이므로 `미리 아는 한계`에 한 줄 밝혀 두는 것이 공정하다.

**처리 제안:** 측정 착수 전에 `s6.py:72-75` 시작값을 직전 공개 통과값(`41400`, `2431` 등) 기준으로 갱신하고, 예산 소진 시의 처리 규칙(예: 「재지 못함」 종결 vs 후보 속도에서 1회 이어 재기 및 예산 상향)과 `rosbag2-default` CPU 표기(`—`), `rosbag2-crc+cache` 2 s `lat` 미포화 한계를 `plan.md`에 명시한다.

**[처리담당]** (`c4a58163`, 2026-12-29) 수용. 시작 속도를 앞 측정에서 통과한 값으로 바꾸고, SSD 몫이 다 되면 「재지 못함」으로 싣고 이어서 재지 않는 규칙(11)을 정했다. `rosbag2-default`의 CPU는 「not measured」(규칙 12). 캐시가 차지 않는 한계를 계획에 적었다.

## 6. 검증 방법과 범위

- **실제로 실행한 확인:**
  - `git diff --check 34739da5 87ba7d7d`(`/home/lim8603/src/dot-logger`, 경고 0건) 및 `git -C /data/build/wt-s6 diff --check 5545b7d8^ 8231686b`(경고 0건).
  - `/data/build/t065/s7/ci-162021390270.log`에서 실패 지점(`:3803, 3985-3986`, 앞선 3개 조합 `:330, 1492, 2630` 통과) 확인.
  - 저장소 전체의 `pause` / `pause_at` 호출처와 짧은 `sync_every`(`Duration::from_millis(...)`) 사용처 전수 검색.
  - `2026-12-26` vs `2026-12-29` `s6.py` · `sum.py` · `run.py` `diff`, `task066-2026-12-29/{main,cache,more,more-cache}.jsonl` 로거 목록 확인, `cargo --version` · `cargo +1.96.0 --version` 확인, `/data/build/s6b/smoke/{sha.txt,progress.txt,cmp-ssd.jsonl}` 및 `/data/build/s6b/src` 타임스탬프 확인.
- **읽기만 한 확인:**
  - `crates/dot-logger/src/logger/path_tests.rs`(해당 시험 및 타이머 시험들), `host/direct.rs`(`Writing::run`, `due`, `drain`, `begin_sync`, `poll_sync`), `logger/tests.rs`·`deleter.rs`·`host.rs`·`tc_013_affinity.rs`·`tc_015_golden.rs`·`tc_017_loss.rs` 발췌, `REV-135` `RV-583`, `tests/throughput/Cargo.toml`.
  - `task062-s6-2026-12-29/{plan.md, build.sh, run.py, s6.py, sum.py}`, `record-cost-2026-12-24/mk.sh`, `task062-s6-2026-12-26/{plan.md, gen.rs, Cargo.toml.in, out/lossless-result.jsonl}`, `REV-127`, `REV-128`, `docs/performance.md`.
- **미실행:** 전체 시험(`cargo test`), 빌드, `s6.py` · `run.py` 본 측정(요청 제약 및 개발 세션 예행 실행과의 충돌 방지).

## 7. 1차 재확인 (2026-12-29, `wt-s6` `8231686b..0419e506`)

- **리뷰어 / 요청:** Antigravity 독립 리뷰 세션 `61e5d617` / 개발 세션 `c4a58163`(`msg_d1a173875429`)
- **대상:** `/data/build/wt-s6`, `feature/task-062-s6`, 커밋 `0419e506` (`plan.md`, `sum.py`, `s6.py`, `build.sh` 4개 파일) 및 `REV-143_S7_CI_AND_S6_PLAN_REVIEW.md` 처리담당 기록
- **판정:** **Pass** (상태 **Resolved**) — `RV-618` · `RV-619` 모두 해소, 잔여·신규 지적 **0건** (다음 번호 `RV-620`)

| ID | 원래 심각도 | 판정 | 확인 근거 |
|---|---|---|---|
| RV-618 | P2 | **Resolved** | [sum.py:4-43](/data/build/wt-s6/.cowork/05_verification/perf_runs/task062-s6-2026-12-29/sum.py#L4-L43)를 여러 폴더(`DIR...`) 지원·없는 단계 생략·`cmp-mem.jsonl` 및 A단계 `CPU` 제거·`rosbag2-crc+cache`(`lat` 전용) 필터링·전체 회 최댓값(`max` 상한 및 `query` `longest of all`)·`load.jsonl` 외부 CPU 집계 구조로 재작성했고, `/data/build/s6b/smoke` 및 `2026-12-26/out` 두 원자료에 직접 실행해 정상 동작과 수치 일치를 확인했다. [build.sh:5](/data/build/wt-s6/.cowork/05_verification/perf_runs/task062-s6-2026-12-29/build.sh#L5)도 `rm -rf $W/src $W/q` 후 아카이브를 풀도록 수정됨 |
| RV-619 | P2 | **Resolved** | [s6.py:76-79](/data/build/wt-s6/.cowork/05_verification/perf_runs/task062-s6-2026-12-29/s6.py#L76-L79)의 13개 시작 속도를 `2026-12-26/out/lossless-result.jsonl` 통과값(통과가 없던 256 B 기본 창은 20 s 통과값 `59130`)과 1:1 일치하도록 갱신했고, [plan.md:14-15, 26-27, 35](/data/build/wt-s6/.cowork/05_verification/perf_runs/task062-s6-2026-12-29/plan.md#L14-L35)에 SSD 상한 도달 시 이어 재지 않고 「재지 못함(SSD 쓰기 상한)」으로 싣는 사전 규칙(규칙 11), `rosbag2-default`의 CPU `not measured` 표기(규칙 12), `rosbag2-crc+cache` 2 s `lat`(약 50 MiB < 100 MiB) 미포화 한계를 명시한 것을 확인 |

- **실제로 실행한 확인:** `git -C /data/build/wt-s6 diff --check 8231686b 0419e506`(경고 0건), `bash -n build.sh` 및 `python3 -m py_compile sum.py s6.py run.py`, `python3 sum.py /data/build/s6b/smoke` 및 `python3 sum.py .../task062-s6-2026-12-26/out` 읽기 전용 실행 확인, `CELLS` 13개 시작값과 `2026-12-26/out/lossless-result.jsonl` 1:1 대조.
- **읽기만 한 확인:** `plan.md`, `sum.py`, `s6.py`, `build.sh`, `REV-143_S7_CI_AND_S6_PLAN_REVIEW.md` 전문.
- **미실행:** 빌드, 시험, 본 측정.
