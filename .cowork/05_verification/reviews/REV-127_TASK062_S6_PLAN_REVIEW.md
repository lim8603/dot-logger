# REV-127 — TASK-062 S6 성능 공개 측정 계획 독립 리뷰

| 항목 | 내용 |
|---|---|
| 일자 / 리뷰어 | 2026-12-26 / Gemini Neon (High) (독립 리뷰 전용 세션 `21e2bf2a`, `orca_session_id:21e2bf2a-1a78-4bfc-9e56-7d74aa6dcc29`) |
| 요청 | 개발 세션 `88b616f2`의 REV-127 측정 계획 리뷰 요청(지적 번호 `RV-541`부터) |
| 대상 | 작업 트리 `/data/build/wt-s6`, 브랜치 `feature/task-062-s6`, 커밋 `aa66a31f`의 `.cowork/05_verification/perf_runs/task062-s6-2026-12-26/` (`plan.md`, `s6.sh`, `lossless.py`, `cmp/run.py`, `q.rs`, `gen.rs`, `Cargo.toml.in`) 및 비교 기준 `task061-compare-2026-12-25/s4/` · `/data/build/s6` 빌드 산출물(측정 전 계획 리뷰, 제품 코드 변경 없음) |
| 종합 판정 | **Conditional** (P1 0, P2 3, P3 1) |
| 상태 | **Open** |

## 1. 요약정리

**측정 전에 공개 규칙과 원자료 보존 구조를 세운 방향은 매우 좋지만, 이대로 1시간·SSD ~85 GB 측정을 돌리면 안 되는 스크립트 결함과 조건 비대칭 3건(P2)이 확인됐다(P1 0, P2 3, P3 1).**

- **강점(유지할 것):** 싣는 규칙 1~4(불리한 결과 포함, 값 보고 재측정 금지, 평균+범위 병기, 절댓값 우선)는 체리피킹을 막는 구조로 잘 짜여 있다. A단계 `sync` 모드의 100 ms 동기화·순서 회전·4 s SSD 휴지도 `REV-123`의 지적을 충실히 따랐다.
- **측정 시작 전에 고쳐야 할 핵심 문제(P2 3건):**
  1. **`RV-541` (스크립트 오류 무시·고아 프로세스·실행 중 부하 감지 부재):** `s6.sh`에 `set -e`/오류 검사가 없어 `./hoff` 실패 시 깨진 JSON이 쌓이고, `most received rc $?`와 `query rc $?`는 각각 `sleep 4`·`rm -rf`의 `0`만 찍는다. `gen`의 `lost` 출력은 버려진다. `lossless.py`는 `returncode != 0`을 보지 않고 바로 `json.loads`해 크래시할 수 있으며, `write cap`을 탐색 실패로 오인한다. `cmp/run.py`는 예외·실패 시 `syncer` 자식 프로세스를 정리하지 않는다. 또한 실행 중 외부 부하를 감시하는 기록이 없어 싣는 규칙 2("다른 부하가 드러나면 단계 재측정")를 판별할 근거가 없다.
  2. **`RV-542` (B단계만 `profiling` ON 혼입, 탐색 +32% 천장, `file-net` SSD 상한·휴지 누락):** 1초 루프백 실측으로 확인한 결과 B단계(`$H`, `t-h/release/dot-logger-throughput`)만 `profiling` **ON**이고 A·C(`hoff`)·D는 **OFF**다. 정작 `lossless.py`는 `profiling` 지표를 한 줄도 저장하지 않고 버리며 `plan.md`에도 누락돼 있다. 또한 `lossless.py`의 탐색 상한이 2스텝(`+32.25%`)에 막혀 S4에서 +40% 개선된 칸의 실제 한계에 못 닿고, `file-net`은 추정 바이트만 세며 실행 간 SSD 휴지(`sync + sleep 4`)가 없고 `4096` 재시도 시 `CAP = 60 GB`에 걸려 마지막 `65536` 칸이 누락될 위험이 높다.
  3. **`RV-543` (A단계 `lat` 동기화 비대칭 및 D단계 다중 파일 교차 `p32` 누락):** `cmp/run.py`의 `beside`가 `job == "sync"`에만 켜져 SSD `lat`(2초)에서는 `dot-logger`만 100 ms마다 20회 동기화를 돌리고 나머지 6개 로거는 동기화 없이 잰다. D단계(`q.rs`)는 단일 파일(`p1`, `p8`, `k4`)만 넣고 창 8개를 초과하는 최악 조건(`p32` 16파일 또는 `p12o4` 4파일)을 빼서 조회 성능이 실제보다 유리하게 보일 수 있다.
- **시간·SSD 어림 및 「정하지 못해 묻는 것」 3건(§6 상세):**
  - **시간:** 최선 ~38분, 현실 ~58분(어림 "약 55분" 타당), 최악 ~94분.
  - **SSD 쓰기:** 최선 ~69 GB, 현실 ~88~95 GB(최대 ~100 GB, 어림 "약 85 GB"는 중간값과 부합하나 B `file-net 4096` 실패 누적 시 60 GB 상한 도달로 마지막 칸 누락 위험).
  - **질문 3건 권고:** ① B는 **하이브리드**(`net` 핵심 5~6칸 60 s 3회 확인 +25~30분·SSD 0 GB, `file-net` 3칸은 SSD 제약으로 1~2회 + 조건 명시), ② 옆 프로세스 `fdatasync`는 `thr`(`sync`)에서 **다른 로거에 불리하지 않으므로 유지**하되 비대칭 3가지 명시 및 `lat` 일치, ③ `governor`는 `amd-pstate-epp`/`powersave`/`balance_performance` 기본값 유지(전체 재측정 불필요, `env.txt`에 EPP 추가).

### 검증 경계 (확인한 것 vs 확인하지 않은 것)

- **직접 실행 확인:**
  - `bash -n s6.sh`, `python3 -m py_compile lossless.py cmp/run.py` — 문법 오류 없음.
  - `git -C /home/lim8603/src/dot-logger diff --stat 2a258622..b153fb98` — 문서 2개(`TASK-062.md`, `project_state.md`)만 변경, 제품 코드 동일 확인.
  - `/data/build/s6` 바이너리 및 `Cargo.toml`·`build.log`·`mk.log` 확인, `/data/build/wt-s6` 스크립트와 `/data/build/s6` 사본 `diff` 일치 확인.
  - `flock /tmp/dot-logger-measure.lock` 하에 1초 루프백 단건 실행(SSD 쓰기 0 B)으로 `/data/build/s6/t-h/release/dot-logger-throughput`(`profiling` ON: `ObserveCopy: 1000`) 대 `/data/build/s6/hoff`(`profiling` OFF: `ObserveCopy: 0`, 단 `conditions.profiling`은 하네스 하드코딩으로 `true`) 실측 대조.
  - 호스트 환경 확인: `/data/db` 디바이스(`/dev/nvme1n1p1`, `D=nvme1n1`, `/sys/block/nvme1n1/{stat,device/model}` 존재), `scaling_driver=amd-pstate-epp`, `scaling_governor=powersave`, `energy_performance_preference=balance_performance`, `boost=1`.
  - 정적 대조: `plan.md`, `s6.sh`, `lossless.py`, `cmp/run.py`, `q.rs`, `gen.rs`, `Cargo.toml.in`, `task061-compare-2026-12-25/s4/*` 전체, `REV-123`, `README.md`, `tests/throughput/Cargo.toml`·`src/`.
- **확인하지 않은 것(미실행):**
  - `s6.sh` · `cmp/run.py` · `lossless.py` · `q.rs`의 본 측정 및 SSD 쓰기 실행(요청 제약에 따라 미실행).
  - Docker `ros:lyrical-ros-base` 컨테이너 실행 테스트 및 `governor=performance` 전환 실측.

## 2. 파일 변경표

| 구분 | 파일 | 내용 |
|---|---|---|
| 생성 | 이 리뷰 문서 | REV-127 측정 계획 판정과 근거 (`project_state.md`는 리뷰 문서 단일 커밋 요청에 따라 미수정) |
| 검토 | [plan.md](../perf_runs/task062-s6-2026-12-26/plan.md) | TASK-062 S6 공개 측정 계획·싣는 규칙·열린 질문 3건 |
| 검토 | [s6.sh](../perf_runs/task062-s6-2026-12-26/s6.sh), [lossless.py](../perf_runs/task062-s6-2026-12-26/lossless.py), [cmp/run.py](../perf_runs/task062-s6-2026-12-26/cmp/run.py), [q.rs](../perf_runs/task062-s6-2026-12-26/q.rs), [gen.rs](../perf_runs/task062-s6-2026-12-26/gen.rs), [Cargo.toml.in](../perf_runs/task062-s6-2026-12-26/Cargo.toml.in) | 측정 실행 스크립트 및 조회·재생 벤치 |
| 참조 | `task061-compare-2026-12-25/s4/*`, [REV-123](REV-123_LOGGER_COMPARE_REVIEW.md), [README.md](../../../README.md) | 비교 로거 설정·이전 리뷰 지적·현재 공개 문구 대조 |

## 3. 클래스(타입) 변경표

측정 계획·스크립트 검토로 제품 코드 타입 변경은 없다.

## 4. 리뷰 포인트

| ID | 중요도 | 위치·계약 | 문제 요약 | 처리 제안 | 처리담당 판정 | 상태 |
|---|---|---|---|---|---|---|
| RV-541 | P2 | [s6.sh:12-22](../perf_runs/task062-s6-2026-12-26/s6.sh#L12-L22), [lossless.py:24-39](../perf_runs/task062-s6-2026-12-26/lossless.py#L24-L39), [cmp/run.py:32-44](../perf_runs/task062-s6-2026-12-26/cmp/run.py#L32-L44) | `s6.sh`가 오류를 무시해 깨진 JSON과 가짜 `rc 0`(`sleep 4`·`rm -rf`)을 남기고 `gen`의 `lost`를 검사하지 않는다. `lossless.py`는 `returncode != 0` 시 크래시하고 `write cap`을 탐색 실패로 오인한다. `cmp/run.py`는 예외 시 `syncer` 고아 프로세스를 남긴다. 실행 중 외부 부하 기록이 없어 규칙 2를 판별할 수 없다 | `s6.sh` 오류 검사·`gen` `lost 0` 검증·`trap` 정리·`gen` 해시·커밋·EPP 기록 및 단계 전후 `loadavg`/`/proc/stat`/온도 로깅 추가; `lossless.py` `returncode`·`ok is None` 분기 수정; `cmp/run.py` `try...finally`로 `syncer` 정리 보장 | 수용 | 재확인 대기 |
| RV-542 | P2 | [plan.md:20, 35-41](../perf_runs/task062-s6-2026-12-26/plan.md#L35-L41), [s6.sh:3, 21](../perf_runs/task062-s6-2026-12-26/s6.sh#L3), [lossless.py:6-43](../perf_runs/task062-s6-2026-12-26/lossless.py#L6-L43) | ① B단계(`$H`)만 `profiling` ON 바이너리를 쓰면서 `profiling` 데이터를 저장하지 않고 `plan.md`에도 누락했다(A·C·D는 OFF). ② 탐색 상한이 2스텝(`+32.25%`)에 막혀 S4 +40% 개선 칸의 실제 한계에 못 닿는다. ③ `file-net`은 추정 바이트만 세고 실행 간 SSD 휴지가 없으며 `4096` 재시도 시 `CAP = 60 GB`에 걸려 마지막 `65536` 칸이 누락될 위험이 높다 | B도 `hoff`(`profiling` OFF)로 통일(또는 ON 의도를 `plan.md`에 명시), 탐색 상승 상한 완화(실패까지), `file-net` 실제 디바이스 쓰기 계측·칸별 예산 분리·실행 간 `sync + sleep 4` 추가 | 수용 | 재확인 대기 |
| RV-543 | P2 | [plan.md:27-32, 49-51](../perf_runs/task062-s6-2026-12-26/plan.md#L27-L32), [s6.sh:14, 19-20](../perf_runs/task062-s6-2026-12-26/s6.sh#L14), [cmp/run.py:32](../perf_runs/task062-s6-2026-12-26/cmp/run.py#L32) | ① A단계 SSD `lat`(2초)에서 `dot-logger`만 100 ms 자체 동기화를 돌리고 나머지 6개 로거는 `beside=False`로 동기화 없이 잰다. ② D단계 조회·재생에 단일 파일(`p1`, `p8`, `k4`)만 있고 창 8개를 초과하는 다중 파일 교차(`p32` 16파일 등, SSD 1.8배)가 빠져 유리하게 편향된다 | A단계 `lat`에서도 100 ms `fdatasync`를 동일 적용(또는 비대칭 조건을 표에 명시)하고, D단계에 `p32`(생산자 32, 파일 16개) 또는 `p12o4`(파일 4개)를 추가한다 | 수용 | 재확인 대기 |
| RV-544 | P3 | [plan.md:54-60](../perf_runs/task062-s6-2026-12-26/plan.md#L54-L60), [common.h:47](../perf_runs/task061-compare-2026-12-25/s4/common.h#L47), [rs/src/main.rs:34](../perf_runs/task061-compare-2026-12-25/s4/rs/src/main.rs#L34) | ① A단계 5회는 SSD 스파이크 1회에 평균이 흔들릴 수 있다(REV-123 전례). ② `tracing` 무버퍼(`File`) 설정, 예열 2,000건 포함(+0.1%), 기존 README 미재측정 항목(2026-12-23/24)의 날짜·커밋 분리 기준이 `plan.md`에 빠져 있다 | A단계 표에 **중앙값(또는 평균+중앙값)과 최소~최대**를 싣고, `plan.md`에 `tracing` 설정 설명·예열 2,000건 처리·미재측정 이전 수치의 날짜/커밋 분리 규칙을 명시한다 | 수용 | 재확인 대기 |

## 5. 상세 내역

### RV-541 (P2) — 스크립트 오류 처리 결함, 고아 프로세스, 실행 중 외부 부하 감지 부재

**[리뷰어]**

1. **`s6.sh`의 오류 무시와 가짜 `rc 0`:**
   - [s6.sh:16-17](../perf_runs/task062-s6-2026-12-26/s6.sh#L16-L17): `./hoff`가 exit 2로 실패해도 `echo "{\"size\":... \"run\":$(./hoff ...)}"`는 깨진 JSON을 그대로 덧붙이고, 루프 끝 `sleep 4; done; say "most received rc $?"`의 `$?`는 `sleep 4`의 `0`이다.
   - [s6.sh:19-20](../perf_runs/task062-s6-2026-12-26/s6.sh#L19-L20): `$G $M/p1 ...`의 출력(`lost N of ... shutdown ok ...`)이 리다이렉트·검증 없이 버려진다(S4 1차 측정 `query-0e472530.txt`에서 실제로 `lost 1 of 384000`이 발생했다). 또한 `done >$O/query.txt 2>&1; rm -rf $M $C; say "query rc $?"`의 `$?`는 `rm -rf`의 `0`이다.
   - [s6.sh:14-15](../perf_runs/task062-s6-2026-12-26/s6.sh#L14-L15): `cmp-ssd`가 실패해도 멈추지 않고 뒤 단계를 계속 돌리며, 중간 중단 시 `/dev/shm/s6q`·`/data/db/s6q`(약 940 MB)를 정리하는 `trap`이 없다.
   - [s6.sh:12](../perf_runs/task062-s6-2026-12-26/s6.sh#L12): `sha256sum` 대상에 `t-q/release/gen`이 빠져 있고, `env.txt`에 저장소 커밋 해시(`2a258622`/`b153fb98`)와 `energy_performance_preference`가 빠져 있다.
2. **`lossless.py` 오류 처리와 `write cap` 오인:**
   - [lossless.py:24](../perf_runs/task062-s6-2026-12-26/lossless.py#L24): `subprocess.run(..., timeout=300)`의 `returncode`를 검사하지 않고 곧바로 `json.loads(...stdout)`를 호출한다. 하네스가 exit 2로 stderr만 출력하거나 timeout 예외를 내면 남은 칸이 전부 중단된다.
   - [lossless.py:32-37](../perf_runs/task062-s6-2026-12-26/lossless.py#L32-L37): `search` 중 `run()`이 쓰기 상한 도달로 `None`을 돌려주면 `if best and not ok: break`가 이를 `LOSS`로 간주해 `confirm` 60 s로 넘어가고, `confirm`에서도 `ok is None`이면 최종 출력이 `"none"`으로 찍혀 "무손실 속도 없음"과 "쓰기 상한으로 미측정"이 구분되지 않는다.
3. **`cmp/run.py` `syncer` 고아 프로세스:**
   - [cmp/run.py:33-37](../perf_runs/task062-s6-2026-12-26/cmp/run.py#L33-L37): `subprocess.run(..., timeout=100)`이 실패(`sys.exit`)하거나 타임아웃되면 `os.remove(f"{d}/go")`와 `syncer.communicate()`가 실행되지 않아 `SYNC` 프로세스가 고아로 남거나 임시 디렉터리 삭제와 경합한다.
4. **실행 중 외부 부하 감지 부재:**
   - `plan.md` 싣는 규칙 2는 다른 부하가 드러나면 해당 단계를 다시 잰다고 정하지만, `s6.sh`는 시작 시 1회 `env.txt`만 남기고 이후 55~90분 동안 `loadavg`, 비-벤치 CPU, 디스크 I/O, 온도 등을 전혀 기록하지 않는다.
5. **처리 제안:**
   - `s6.sh`: 실패 시 즉시 중단(또는 단계별 실제 `rc` 기록 후 중단), `hoff` 출력 JSON 검증, `gen` 출력 저장 및 `lost 0` 단언, `trap 'rm -rf "$M" "$C"' EXIT`, `gen` 해시·커밋·EPP 기록, 각 단계 전후(및 B단계 칸 사이) `loadavg`·`/proc/stat`·상위 CPU 프로세스 스냅샷을 `progress.txt`(또는 `load.log`)에 남긴다.
   - `lossless.py`: `p.returncode != 0` 검증, `ok is None` 시 `"write_cap"` 명시 및 즉시 종료/스킵.
   - `cmp/run.py`: `syncer` 기동 구간을 `try ... finally`로 감싸 `d/go` 제거·`syncer.wait(timeout=5)`(필요 시 `terminate`) 보장.

**[처리담당]** 수용. 셸 스크립트를 `s6.py` 하나로 다시 썼다. 도구가 오류 코드나 `error`를 내면 전체가 멈추고, `gen`은 거절 0건과 정상 종료를 확인하며(세 번까지 다시 만듦), 임시 폴더는 `finally`로 지운다. `gen` · 스크립트 해시, 커밋, EPP를 남긴다. 5초마다 측정 밖의 CPU(제어 그룹으로 가른다), SSD 쓰기, 온도를 `load.jsonl`에 남기고, 다시 재는 기준(0.5코어, 연달아 15초)을 계획에 정했다. `cmp/run.py`는 `try … finally`로 옆 프로세스를 끝내고, 기록이 모자라면 멈춘다.

### RV-542 (P2) — B단계 `profiling` ON 불일치, 탐색 +32% 상한, `file-net` 쓰기 상한·휴지 누락

**[리뷰어]**

1. **B단계만 `profiling` ON 바이너리 사용(실측 확인):**
   - `tests/throughput/Cargo.toml:11-12`는 `features = ["remote", "profiling"]`를 켠다. `flock` 하에 1초 루프백 단건 실행으로 확인한 결과, `$H`(`t-h/release/dot-logger-throughput`)는 `profiling` ON(`ObserveCopy: 1000`, `HubLockWait: 9004`), `hoff`는 `profiling` OFF(`0`)였다.
   - A(`rsbench`)·C(`hoff`)·D(`q`, `gen`)는 모두 `profiling` OFF인데 B(`lossless.py`)만 `profiling` ON으로 잰다. 더욱이 [lossless.py:29](../perf_runs/task062-s6-2026-12-26/lossless.py#L29)는 `profiling` 지표를 저장하지도 않고 버리며, `plan.md`에도 B가 `profiling` ON이라는 설명이 없다. 이전 README 각주 4(`file-net 64 KiB` `1,935 rec/s`)도 `profiling` OFF 측정이었다.
   - 실제 사용자가 쓰는 배포 기본(`profiling` OFF)과 일관성을 맞추려면 B도 `hoff`로 재는 편이 낫다(단 `hoff`의 JSON `conditions.profiling`이 `true`로 하드코딩돼 있으므로 원자료·문서에 `hoff` 빌드 해시와 `profiling` OFF임을 함께 기록). `profiling` ON으로 재려는 의도라면 `plan.md`와 `docs/performance.md`에 이유를 명시한다.
2. **탐색 상한(+32.25%) 하드캡:**
   - [lossless.py:33-37](../perf_runs/task062-s6-2026-12-26/lossless.py#L33-L37)는 `for _ in range(2): rate = rate * 1.15`로 최대 2스텝(`×1.3225`)까지만 올려 본다. TASK-062 S4에서 `4 KiB` 창 512 최대 속도가 +40% 늘었고 `h6`·`file-net 256` 등도 2026-12-23 기준값에서 크게 올라갈 여지가 있는데, 실제 무손실 한계에 닿기 전에 2스텝에서 멈춘다. 실패가 나올 때까지(안전 상한 예: 8~10스텝) 올리도록 고쳐야 한다.
3. **`file-net` SSD 쓰기 상한(60 GB) 불균형 및 휴지 누락:**
   - [lossless.py:16-18](../perf_runs/task062-s6-2026-12-26/lossless.py#L16-L18)는 실제 디바이스 쓰기(`/sys/block/.../stat`)가 아니라 `rate * (size + 121) * seconds` 추정치만 누적한다(ext4 저널·파일 회전·드레인 쓰기 누락).
   - `file-net 4096`(36,000건/s ≈ 152 MB/s)에서 60 s 확인이 3~4회 실패하면 이 한 칸만으로 40~50 GB를 써 버려, 마지막 칸 `file-net 65536`(127 MB/s)이 `CAP = 60 GB`에 걸려 아예 못 잴 위험이 높다.
   - 또한 A(`cmp/run.py`)·C(`file-most`)에는 넣은 실행 간 `sync + sleep 4`가 `file-net` 실행 사이에는 전혀 없어, 직전 60 s(9 GB) 쓰기와 `remove_dir_all` 삭제 여파가 다음 실행에 그대로 겹친다.
4. **처리 제안:** B 바이너리를 `hoff`(`profiling` OFF)로 통일(또는 ON 명시), `lossless.py` 상승 탐색 상한 완화, `file-net`에 실제 `/sys/block/.../stat` 기반 쓰기 계측 + 칸별 상한 분리(예: `256` 10 GB / `4096` 25 GB / `65536` 25 GB) + 실행 간 `os.sync(); time.sleep(4)`를 추가한다.

**[처리담당]** 수용. B도 계측을 끈 `hoff`로 통일했다. 탐색은 잃을 때까지 올린다(최대 10단계). SSD 몫을 칸마다 10 · 25 · 25 GB로 나누고 실제 디바이스 쓰기로 세며, 실행 사이에 `sync`와 4 s 휴지를 넣었다. 몫이 모자라면 「재지 못함」으로 따로 남긴다.

### RV-543 (P2) — A단계 `lat` 동기화 비대칭 및 D단계 다중 파일 교차(`p32`) 누락

**[리뷰어]**

1. **A단계 `lat` 동기화 비대칭:**
   - [s6.sh:14](../perf_runs/task062-s6-2026-12-26/s6.sh#L14)는 `cmp/run.py /data/db 5 $O/cmp-ssd.jsonl 35 sync lat`을 호출하고, [cmp/run.py:32](../perf_runs/task062-s6-2026-12-26/cmp/run.py#L32)는 `beside = job == "sync" and name != "dot-logger"`로 조건을 건다.
   - 따라서 SSD `lat`(10 µs 간격 20만 건 = 2초)에서는 `dot-logger`만 100 ms마다 자체 동기화를 약 20회 돌리고, Quill·fmtlog·spdlog·tracing·rosbag2는 동기화 없이 잰다(NanoLog만 `O_DSYNC`). `plan.md`의 "모두 100 ms마다 동기화" 원칙과 어긋난다. `lat`에서도 `beside`를 똑같이 걸거나(예: `lat-sync`), `lat`은 동기화 조건이 다르다는 점을 표에 명시해야 한다.
2. **D단계 다중 파일 교차(`p32` 16파일) 누락:**
   - [s6.sh:19-20](../perf_runs/task062-s6-2026-12-26/s6.sh#L19-L20)과 [plan.md:49-51](../perf_runs/task062-s6-2026-12-26/plan.md#L49-L51)는 `p1`(파일 1), `p8`(파일 1), `k4`(파일 1)만 잰다.
   - 그러나 `EV-195`와 `CHANGELOG.md`에서 창 수(8)를 초과해 가장 보수적인 수치를 보인 것은 **다중 파일 교차(`p32` 생산자 32 / 파일 16개: RAM 544 ns · 1.9배, SSD cold 714 ns · 1.8배, `reads/rec 0.350`)**다. 단일 파일 3종만 공개 표에 실으면 불리한 케이스가 빠져 우리에게 유리하게 편향된다. `p32`(또는 최소한 `p12o4` 4파일)를 D단계에 넣어도 SSD ~143 MB, 시간 ~10초만 늘 뿐이다.

**[처리담당]** 수용. 지연 실행에서도 다른 로거에 100 ms 동기화를 건다(축약 실행에서 약 20번 확인). D에 생산자 32 · 파일 16개를 넣었다.

### RV-544 (P3) — A단계 중앙값 병기, 설정·예열·이전 수치 이관 규칙 보완

**[리뷰어]**

1. **대표값(중앙값 병기):** `REV-123` 실측에서 SSD 5회 중 1회가 쓰로틀링으로 `179 → 125`로 튄 전례가 있다. A단계 5회는 **중앙값(또는 평균+중앙값)과 최소~최대**를 함께 싣는 편이 이상치에 안전하다.
2. **`tracing` 무버퍼 설명 및 예열 2,000건:** `rs/src/main.rs:58`의 `tracing`은 `BufWriter` 없는 `File`을 써 줄마다 `write_all`을 부른다. `docs/performance.md` 설정표에 반드시 명시해 "의도적으로 느리게 설정했다"는 반박을 미리 차단한다. 또한 `common.h:47`·`rs/src/main.rs:34`의 예열 2,000건 포함 산식(`+0.1%`, `REV-123` 후속 의견 3)도 `n` 기준으로 통일하거나 각주로 명시한다.
3. **기존 README 미재측정 항목 분리:** `README.md:350-355`의 "200,400건/s 파일 무손실(2026-12-23)", "바쁜 PC 15~25% 유실(2026-12-24)" 등을 `docs/performance.md`로 옮길 때 S6의 `2a258622` 신규 측정치와 섞이지 않게 날짜·커밋을 분리하는 규칙을 `plan.md`에 추가한다.

**[처리담당]** 수용. 중앙값과 최소 ~ 최대로 바꾸고, `tracing` 설정의 까닭, 예열 2,000건을 뺀 계산, 옛 수치를 날짜와 커밋으로 가르는 규칙을 적었다.

## 6. 요청 검토 항목별 상세 진단

### Q1. 공개 주장 뒷받침 및 공정성 · 빠진 조건

- **전반적 공정성:** A단계 로거 목록(7종 8항목) 고정·처리량 순 정렬·CPU/메모리/파일 크기 병기, C단계 과포화 분리, D단계 `open` 합산 표기 계획은 공개 문서로서 공정하다.
- **보완 필요 항목:** ① `RV-542`(B만 `profiling` ON, 탐색 +32% 천장), ② `RV-543`(A `lat` 동기화 비대칭, D 다중 파일 `p32` 누락), ③ `RV-544`(`tracing` 무버퍼 명시, 예열 2,000건, 기존 README 이전 날짜 수치 분리), ④ A단계는 단일 생산자·256 B만 다루고 다중 생산자 경합이나 대용량(4 KiB/64 KiB) 비교는 없다는 한계를 `docs/performance.md` 비교 표 바로 아래에 명시한다.

### Q2. `plan.md` 「정하지 못해 묻는 것」 3건에 대한 권고

1. **B를 60 s 1회로 둘지, 칸을 줄이고 3회 연속 통과로 할지:**
   - **권고: 하이브리드 안 — `net` 핵심 5~6칸(`256 B` 128/512, `4 KiB` 128/512, `64 KiB` 128, `h6` 128)은 60 s 3회 확인, 나머지 `net` 보조 칸과 `file-net` 3칸은 1회(또는 2회) 확인하고 문서에 횟수를 명시한다.**
   - **근거:** 현 README 각주 1이 스스로 밝히듯 경계 근처 1회 통과는 단발 멈춤 유무에 따라 ±10~30% 출렁인다(64 B 2/5, 1 MiB 2~4/5). `net` 단독은 SSD 쓰기가 **0 GB**이므로 핵심 5~6칸만 3회로 올려도 시간만 +25~30분(총 ~85분) 늘고 SSD 부담이 없다. 반면 `file-net` 3칸까지 3회로 올리면 SSD 쓰기가 60 GB 상한을 훌쩍 넘으므로 1회 확인으로 두고 사유(SSD 쓰기 제한)를 밝히는 것이 현실적이다.
2. **A에서 옆 프로세스의 `fdatasync`가 다른 로거에 불리하거나 유리한지:**
   - **결론: `thr`(`sync` 모드)에서 다른 로거에 부당하게 불리하지 않다 — 오히려 dot-logger 쪽이 더 보수적이다. 유지하되 비대칭을 명시한다.**
   - **근거:** `SYNC`는 별도 Python 프로세스에서 `fdatasync`만 호출하므로 ① 다른 로거의 메인/IO 스레드는 동기화를 기다리지 않고 계속 쓰며, ② `SYNC`의 CPU 시간은 다른 로거의 `getrusage(RUSAGE_SELF)`(`cpu_s`)에 포함되지 않는다. 반면 `dot-logger`는 자체 100 ms 주기 동기화에서 파일 스레드가 완료를 기다리고, 파일 회전(`rename`·디렉터리 `fsync`)과 완료 보고(`Synced`)까지 자기 `cpu_s` 안에서 수행한다. 다만 `lat` 모드에서는 `beside`가 꺼져 비대칭이므로(`RV-543`) 이를 맞추거나 명시한다.
3. **governor를 `performance`로도 재야 하는지:**
   - **결론: 전체 표를 두 벌 잴 필요는 없다.**
   - **근거:** 호스트 확인 결과 `scaling_driver=amd-pstate-epp`, `scaling_governor=powersave`, `energy_performance_preference=balance_performance`, `boost=1`이다. Ubuntu/AMD 기본 설정 그대로이며 부하 시 부스트 클록까지 올라간다. 전체 재측정은 시간과 SSD 쓰기를 2배로 늘릴 뿐 실익이 작다. 대신 `env.txt`와 `docs/performance.md`에 `amd-pstate-epp / powersave / balance_performance`를 정확히 적고, 10 µs 간격 호출 지연(`lat`)의 주파수 상승 지연이 궁금하다면 **메모리 디스크 `lat`만 1회(SSD 0 GB, ~30초)** `performance`로 비교해 각주로 덧붙이는 정도면 충분하다(권한 없으면 생략).

### Q3. 싣는 규칙과 통계

- 싣는 규칙 1~4 자체는 결과 선택(cherry-picking)을 막기에 충분하다.
- 다만 규칙 2("다른 부하가 드러나면 단계 재측정")가 작동하려면 스크립트가 실행 중 부하 지표를 남겨야 하며(`RV-541`), A단계 5회는 평균과 함께 **중앙값**을 병기(`RV-544`), B단계는 위 하이브리드 3회 확인(Q2 ①)을 권고한다.

### Q4. 시간(약 55분) 및 SSD 쓰기(약 85 GB) 어림 검산

| 단계 | 시간 어림 (최선 / 현실 / 최악) | SSD 쓰기 어림 (최선 / 현실 / 최악) | 비고 |
|---|---|---|---|
| A. 로거 비교 (SSD 5회 `sync`+`lat`, RAM 5회 `thr`) | 10분 / 10분 / 11분 | 27 GB / 28.5 GB / 31 GB | 실행 전 `sleep 4` × 80회 = 5.3분; `CAP 35 GB` 내 안전 |
| B. 네트워크 무손실 (13칸, `file-net` 3칸 포함) | 26분 / 46분 / 82분 | 36 GB / 55~60 GB / 60 GB 캡 도달 | `file-net 4096`(152 MB/s) 3~4회 재시도 시 `CAP 60 GB`에 걸려 마지막 `65536` 누락 위험(`RV-542`) |
| C. 최대 수신 · 수락 (2 s × 3회) | 1분 / 1분 / 1분 | 3.7 GB / 4.0 GB / 4.2 GB | `file-most` 256 B × 2 s × 3회 |
| D. 조회 · 재생 (3회, `p32` 추가 시 +0.2분/+0.15 GB) | 0.7분 / 0.7분 / 1분 | 0.5 GB / 0.5 GB / 0.5 GB | `p1`+`p8`+`k4` 복사 471 MB |
| **합계** | **~38분 / ~58분 / ~95분** | **~67 GB / ~88~93 GB / ~96~100 GB** | `plan.md`의 "약 55분, 약 85 GB"는 현실 중앙값으로 대체로 맞으나, 상한·범위(40~95분, 70~100 GB)와 B `file-net` 캡 위험을 밝혀야 함 |

## 7. 다음 액션

1. 측정 시작 전 `RV-541`~`RV-543`(가능하면 `RV-544` 포함)을 `plan.md` · `s6.sh` · `lossless.py` · `cmp/run.py` 및 `/data/build/s6` 사본에 반영한다.
2. 「정하지 못해 묻는 것」 3건(특히 B 하이브리드 3회 확인 여부)을 확정해 `plan.md`에 반영한다(Human 확인이 필요하면 확인).
3. 반영된 커밋으로 REV-127 1차 재확인을 마친 뒤 본 측정을 시작한다.
