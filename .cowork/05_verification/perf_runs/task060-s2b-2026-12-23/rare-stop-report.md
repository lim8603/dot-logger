# 4 KiB 73,500건/s·구독 창 256건에서 서버 스레드 약 2 ms 멈춤 원인 조사 보고

- 작성일: 2026-12-23
- 대상 조건: `tests/throughput --mode net --profile size:4096 --rate 73500 --seconds 12~20 --ack-window 256 --window-mib 2` (`8b5b5b5d` + client read-yield `28647dec`, `/data/build/s1cmp/fix`·`t3` 및 저오버헤드 계측 `diag2`)
- 대상 범위: 시작 뒤 1초 이후(`seq >= 73500`) 발생하는 서버 스레드(`dot-logger-remo`)의 약 1~3.5 ms 멈춤 및 유실(`Gap`). 첫 1초(`seq < 73500`)는 범위 밖.
- 원자료 위치: `/data/build/rev-rare-stop/runs/` (`scan_1..5`, `pin_1..4`, `d2u_1..4`, `d2p_1..5`, `fix_unpin_1..2`, `fix_pin_1..2`, `probe_c7_1`, `probe_contend`)

---

## 1. 결론 (진단 및 귀속)

### 1.1 확정된 원인 메커니즘
서버 스레드(`dot-logger-remo`)가 시작 1초 이후 드물게 약 **1~3.5 ms 동안 진행하지 못하는 이유**는 제품 코드 결함(wakeup 누락·락 버그·`writev` 블로킹)이나 온-CPU 정체(SMI·클럭 저하)가 아니라, **호스트 OS 스케줄러(Linux `7.0.0-44-realtime` `PREEMPT_RT` EEVDF, `SCHED_OTHER nice 0`)에 의한 비자발적 오프-CPU 선점 및 깨어남 후 런큐 대기**다.

- `diag2`에서 포착된 `dot-logger-remo`의 `> 0.7 ms` 멈춤 **23건 전수**(비고정 `d2u_1..4` 7건 + CPU 7 단독 격리 `d2p_3`/`d2p_5` 16건)에서 예외 없이 **`off_cpu ≈ dt_wall`**(`k->u`의 `dt_cpu = 0.004~0.009 ms`)이 확인되었고, 실행 중 지점(`S->S`, `(->w`, `S->y`)마다 **`nr_involuntary_switches`가 +1씩 증가**했다.
- `dot-logger-remo`를 CPU 7에 단독 고정하고 우리 프로세스·클라이언트의 모든 다른 스레드(`writer`/`host`/`net`/`client`)를 `0-6,8-14`에 격리(SMT 형제 CPU 15도 배제)한 상태에서도, **`pin_2`(13건, 2.0~3.5 ms), `d2p_3`(15건, 1.37~3.38 ms), 순정 `fix_pin_2`(2건 late hole)**에서 동일한 1초 이후 멈춤과 Gap이 재현되었다.
- `dot-logger`·TCP·`tokio`를 완전히 제거한 순수 C 루프 프로브를 CPU 7에 고정해 돌리면, 경쟁자 없는 15초 동안 `> 0.3 ms` 오프-CPU 선점이 **0건(`max_off = 0.000 ms`)**이었으나, 같은 CPU 7에 `SCHED_OTHER nice 0` 작업 1개(`python3` 60 ms)를 올리는 즉시 **`1.01, 1.19, 4.18, 2.19 ms`의 오프-CPU 선점(`dc = 0.001~0.013 ms`)**이 그대로 재현되었다.
- `dot-logger-remo`는 초당 약 3,900회 `park`(`vol ≈ 58,000 / 15 s`)으로 짧게 CPU를 놓는데, 호스트에 `isolcpus`/코어 차폐나 RT 우선순위가 없어 그 틈새에 외부 `SCHED_OTHER` 태스크(`orca-child-proc`/`MainThread`/`orca-journal-sq`, `claude`, `python3`, `ksoftirqd` 등)가 같은 CPU로 유입되면 EEVDF 타임슬라이스(~1~4 ms) 단위로 1회 또는 30 ms 버스트(연속 5~11회) 선점이 발생한다.

### 1.2 수정 귀속 분리

| 영역 | 판정 | 근거 및 의미 |
|---|---|---|
| **호스트 조건** | **1차 주원인 (확정)** | `isolcpus`/코어 차폐·RT 스케줄링 없이 다수의 상주·에이전트 프로세스(`orca`, `claude`, `agy`, `kworker`, `ksoftirqd`)와 같은 `SCHED_OTHER nice 0`로 경쟁. 비고정에서는 내부 스레드(`client`/`writer`) 경합도 겹침. 무유실 검증에는 격리 코어 또는 우선순위 상승(`SCHED_FIFO`/`nice`) + 외부 작업 차단이 필요. |
| **제품 코드** | **1차 결함 아님 (완충 여지는 별도 검토)** | `w.wake()` 누락, `HubLock` 데드락/기아, `writev` 내부 블로킹 모두 기각. 다만 73,500건/s(=73.5건/ms)에서 2 MiB 버퍼(512건 중 잔여 여유 ~256~384건 = 3.5~5.2 ms)는 일반 Linux EEVDF 선점 1~2회 또는 30 ms 버스트를 흡수하기 어렵고, `HubLock` 보유 중 선점(`d2p_3` `ServerChunk 3.41 ms` → `HubLockWait 3.37 ms`)이 2차 지연을 키움. |
| **하네스 / 계측** | **2차 요인 및 측정 아티팩트** | (1) 기존 `trace-t3.patch`의 11초 뒤 192 MB `/dev/shm` 덤프가 `10.9~11.4 s`에 인위적 유실을 유발(`scan_5`, `pin_3`) — 측정 종료 후 `flush()`로 제거됨. (2) 비고정 실행에서 서버·클라이언트·writer가 같은 코어를 공유할 수 있음(`d2u_2` CPU 0 동시 배치). |

### 1.3 비-root 미확정 항목 (경계 명시)
1. **개별 2~3.5 ms 창을 점유한 정확한 태스크명(`prev_comm -> next_comm`)과 마이크로초 단위 `sched_wakeup -> sched_switch` 지연: `미확정`.**
   - 호스트의 `/sys/kernel/tracing`은 `0700 root:root`, `perf_event_paranoid = 4`, `sched_schedstats = 0`이며, 비-root로 읽을 수 있는 `/proc/[pid]/task/[tid]/stat`의 CPU 시간은 **10 ms (`USER_HZ = 100`) 해상도**다. 따라서 `d2p_3` `t=9.42~9.51 s`(`orca-child-proc c=7 60 ms`, `claude 30 ms`)와 `t=14.45 s`(`python3 c=7 st=R -> c=15 10 ms`, `ksoftirqd/7 10 ms`)에서는 동시 활성 외부 태스크가 포착되었으나, 2~3 ms 단일 선점 사건(예: `d2p_3` `t=14.912 s`, `d2u_4` `t=10.118 s`)마다 정확히 외부 유저 프로세스인지 커널 스레드(`ksoftirqd`/`ktimers`/`rcu_preempt`)인지를 마이크로초 단위로 확정하려면 root 커널 트레이스가 필요하다.
2. **RT 우선순위(`SCHED_FIFO`) 또는 `nice -n -10` 적용 시 1초 이후 멈춤·유실 0 달성 여부: `미확정`.**
   - 비-root 권한 제약으로 직접 검증하지 못했다. 위 두 항목을 1분 이내에 확정할 명령 묶음을 `/data/build/rev-rare-stop/ROOT.md`에 정리했다.

---

## 2. 핵심 실측 증거 (사건별 타임라인 및 수치)

### 2.1 호스트 환경
- 커널: `7.0.0-44-realtime` (`CONFIG_PREEMPT_RT=y`, `CONFIG_PREEMPT_LAZY=y`, `CONFIG_HZ=1000`)
- CPU: AMD Ryzen 7 H 255 (8코어 16스레드, SMT 쌍 `0↔8` .. `7↔15`), governor `powersave` (`amd-pstate-epp`)
- cgroup throttling: `/sys/fs/cgroup` `nr_throttled = 0`, `throttled_usec = 0`
- 상주 백그라운드 프로세스(측정 중 호스트 활성): `orca` (`MainThread`, `orca-child-proc`, `orca-journal-sq`, `orca-agents`), `claude`, `agy`, `ksoftirqd/*` (`SCHED_OTHER`), `ktimers/*` (`SCHED_FIFO rt=1`), `rcu_preempt` (`SCHED_FIFO rt=1`), `kworker/*`.

### 2.2 저오버헤드 계측(`diag2`) 설계 및 오버헤드 검증
- `diag2`: `dot-logger-remo`와 `client` 이벤트의 `dt_wall > 0.6 ms` (1.3초 이후) 지점에서 `CLOCK_THREAD_CPUTIME_ID`로 `dt_cpu`/`off_cpu` 산출(체크포인트 256이벤트당 1회 및 `k` 시점, CPU 오버헤드 < 0.05%), `/proc/thread-self/sched`의 `vol`/`nonvol`/`mig` 수집, 별도 스레드가 `/proc/[pid]/task/[tid]/stat`과 `/proc/interrupts` 델타를 기록. `trace::flush()`는 측정 종료 직후 호출해 11초 덤프 아티팩트 제거.
- 오버헤드 검증: 15초 측정에서 `dot-logger-remo` CPU는 `9,930~10,510 ms` (66~70%, `t3`와 동등)로 정상 범위.

### 2.3 `dot-logger-remo` CPU 7 단독 격리(`d2p_1..5`) + 비고정(`d2u_1..4`) 포착 사건

#### (A) `d2p_3` — CPU 7 단독 격리(다른 우리 스레드 전부 `0-6,8-14`, SMT 형제 15 배제)에서 15건의 1.37~3.38 ms 선점 및 8개 late hole(2,056건)
`d2p_3` 요약: `gap=2,393`, 1초 이후 `late_holes=8건(2,056건)`, `writer late_max=0.240 ms` (writer 정상), `HubLockWait.max=3,372.1 µs`, `ServerChunk.max=3,410.6 µs`.

| 시각 `t` | 지점(CPU) | `dt_wall` | `dt_cpu` / `win_cpu` | `off_cpu` | `nonvol` 변화 | 트레이스 (`O`, `K=w.wake()`, `G`, `cli_o`) | 동시 관측 외부/커널 태스크 (`PEERS`) |
|---|---|---:|---:|---:|---:|---|---|
| `9.4465s` | `k(7)->u(7)` | `1.674 ms` | `0.007 ms` | **`1.667 ms`** | 2002 | `O=136@296µs`, `K=1@299µs`, `G=0`, `cli_o=2@42µs` | 직전 `9.420s` `orca-child-proc(c=7, 60ms)`, `9.450s` `claude(c=15, st=R)` |
| `9.5010s` | `k(7)->u(7)` | `3.197 ms` | `0.009 ms` | **`3.187 ms`** | 2029 | `O=256@95µs`, `K=1@101µs`, **`G=9`** | `claude(c=14, 30ms)` |
| `9.5062s` | `((7)->w(7)` | `2.371 ms` | `0.061 ms` | **`2.371 ms`** | **+2** (`2029->2031`) | `O=0`, **`G=179`** | (위 버스트 연속) |
| `14.4486s` | `k(7)->u(7)` | `2.533 ms` | `0.007 ms` | **`2.526 ms`** | 3122 | `O=202@44µs`, `K=1@45µs`, `G=0`, `cli_o=2@41µs` | `same_cpu=[python3(p=1107375, st=R); ksoftirqd/7(10ms, st=R)]` |
| `14.4521s` | `S(7)->y(7)` | `2.032 ms` | `0.160 ms` | **`2.059 ms`** | **+1** (`3122->3123`) | **`G=174`**, `cli_o=1@3µs` | (30 ms 버스트, 직전 25 ms 동안 CPU 6 `CLI`도 10회 연속 1.7~3.6 ms 선점) |
| `14.4548s` | `A(7)->r(7)` | `1.373 ms` | `0.160 ms` | **`1.323 ms`** | 3123 | **`G=90`**, `cli_o=1@146µs` | 〃 |
| `14.4570s` | `k(7)->u(7)` | `2.120 ms` | `0.008 ms` | **`2.112 ms`** | 3123 | `O=178@102µs`, `K=1@106µs`, `G=0`, `cli_o=2@23µs` | 〃 |
| `14.4602s` | `S(7)->S(7)` | `2.020 ms` | `0.426 ms` | **`2.084 ms`** | **+1** (`3123->3124`) | **`G=175`**, `cli_o=5@165µs` | 〃 |
| `14.4632s` | `((7)->w(7)` | `2.013 ms` | `0.013 ms` | **`2.005 ms`** | **+1** (`3124->3125`) | **`G=179`**, `cli_o=2@34µs` | 〃 |
| `14.4662s` | `A(7)->x(7)` | `2.979 ms` | `0.103 ms` | **`2.917 ms`** | 3125 | `O=152@5µs`, **`G=64`** | `14.466s` `sib_cpu=[python3(p=1107375, c=15, 10ms, st=R)]` |
| `14.4713s` | `k(7)->u(7)` | `2.901 ms` | `0.008 ms` | **`2.893 ms`** | **+1** (`3125->3126`) | `O=206@408µs`, `K=1@413µs`, `G=0`, `cli_o=2@10µs` | 〃 |
| `14.4748s` | `S(7)->S(7)` | `1.412 ms` | `0.484 ms` | **`1.486 ms`** | 3126 | `O=20@2µs`, **`G=101`**, `cli_o=4@324µs` | 〃 |
| `14.4772s` | `S(7)->S(7)` | `2.046 ms` | `0.041 ms` | **`2.045 ms`** | **+1** (`3126->3127`) | **`G=168`**, `cli_o=2@28µs` | 〃 |
| `14.9078s` | `k(7)->u(7)` | `1.371 ms` | `0.008 ms` | **`1.363 ms`** | 3239 | `O=132@68µs`, `K=1@74µs`, `G=0` | `orca-agents(c=9,10ms)`, `claude(c=9,10ms)` (`same_cpu=[]`, 10 ms 미만) |
| `14.9121s` | `S(7)->S(7)` | `3.376 ms` | `0.354 ms` | **`3.434 ms`** | 3239 | `O=136@2µs`, **`G=120`**, `cli_o=5@187µs` | `HubLockWait.max=3,372 µs`, `ServerChunk.max=3,411 µs`와 일치 |

#### (B) 비고정 `d2u_1..4` 및 `scan_1..5` / `pin_1..4` 주요 사건
- `d2u_1` (`late_holes=[(seq 243240, 273건, ~3.31s)]`): `t=3.6239s` (`START_DELAY 0.3s` 제외 ~3.32s) `x(14)->S(6) dt_wall=0.866ms off_cpu=0.965ms` (CPU 이주 + 선점; 동시 클라이언트 `1.6~3.2ms` 지연 4건). `t=15.2819s` `k(7)->u(7) dt_wall=1.041ms dt_cpu=0.005ms off_cpu=1.037ms` (1 ms 뒤 같은 CPU 7의 `WRITER`도 `late=0.991ms`).
- `d2u_2` (`late_holes=[(seq 100226, 138건, ~1.36s), (831992, 9건, ~11.32s), (926534, 175건, ~12.61s)]`): `t=1.6897s` (=1.39s) `S(0)->S(0) dt_wall=1.194ms win_cpu=0.054ms off_cpu=1.212ms` (`same_cpu=[diag2 client(dt=10ms)]` — 내부 경합 실증). `11.32s`/`12.61s`는 `dot-logger-remo` 멈춤 0건, 클라이언트 지연 구간(`1.6~3.2ms` 1건, `0.8~1.6ms` 7건).
- `d2u_3`: `t=10.6233s` `S(7)->S(0) dt_wall=1.388ms off_cpu=1.577ms` (유실 0).
- `d2u_4`: `t=10.1183s` `k(11)->u(11) dt_wall=1.204ms dt_cpu=0.006ms off_cpu=1.198ms`; `t=12.6193s` `k(15)->u(15) dt_wall=0.939ms dt_cpu=0.004ms off_cpu=0.935ms` (유실 0).
- `scan_2` (`/data/build/s1cmp/t3`, 비고정 12s): `t=4.0452s` `k(5)->u(5) dt=2.101ms` (`cli_o@27µs`, `O=177@146µs`, `HubLockWait=467.5µs`, `ServerChunk=161.9µs`).
- `pin_2` (`/data/build/s1cmp/t3`, CPU 7 단독 격리 12s): `t=2.097~2.103s` `(->w 2.016ms, 3.024ms)` 및 `t=4.100~4.129s` 30 ms 버스트 5연발 (`A->x 3.285ms`, `k->u 2.558ms`, `A->x 2.110ms`, `k->u 3.513ms`, `k->u 2.941ms`), `late_holes=6건(986건)`, `writer late_max=0.241ms`.

#### (C) 클라이언트 측 동일 오프-CPU 선점에 의한 유실 (`d2p_2`) 및 순정 `fix` 20초 교차 측정
- `d2p_2` (CPU 7 단독 격리 15s): `dot-logger-remo` 멈춤 **0건**이었으나, 클라이언트(`CLI`)가 `t=8.9745s` `F(6)->i(6)`에서 **`dt_wall=2.912ms, win_cpu=0.549ms, off_cpu=3.306ms`** 선점당하면서 정확히 그 시점(`seq 637499`, ~8.67s + 0.3s = 8.97s)에 **24건 유실** 발생. 즉 서버뿐 아니라 클라이언트가 ~2.5~3 ms 오프-CPU로 밀려 ACK가 끊겨도 2 MiB 구독 버퍼가 넘친다.
- 순정 `/data/build/s1cmp/fix` 20초 교차 측정 (`A-B-A-B`, 비고정 vs CPU 7 단독 격리):
  - `fix_unpin_1`: `gap=234` (전부 첫 1초, `late=0`), `HubWait=2,011 µs`
  - `fix_pin_1`: `gap=281` (전부 첫 1초, `late=0`), `HubWait=1,026 µs`
  - `fix_unpin_2`: `gap=238` (전부 첫 1초, `late=0`), `HubWait=2,531 µs`
  - `fix_pin_2`: `gap=263` (첫 1초 245 + **1초 이후 2건: `seq 325219` 8건 @ 4.42s, `seq 535242` 10건 @ 7.28s**), `writer late_max=0.045 ms`
  - 소표본이라 비고정 vs 고정 빈도 우열은 단정하지 않으나, **계측 없는 순정 `fix`에서도 CPU 7 단독 고정만으로 1초 이후 유실이 완전히 사라지지 않음**을 확인.

#### (D) 순수 C 루프 통제 실험 (`probe` on CPU 7, `dot-logger`/TCP 없음)
- `probe_c7_1` (외부 경쟁자 없음, 15초): `hits(>0.3ms) = 0`, `max_off = 0.000 ms`, `total_vol = 0`, `total_nonvol = 926`.
- `probe_contend` (1초 뒤 같은 CPU 7에 `python3` 60 ms CPU 루프 1개 투입, 3초):
  - `t=1.0059s`: `dw=1.007ms, dc=0.013ms, off=0.994ms` (`python3 st=R`)
  - `t=1.0319s`: `dw=1.193ms, dc=0.003ms, off=1.190ms` (`python3 st=R`)
  - `t=1.0579s`: `dw=4.182ms, dc=0.001ms, off=4.181ms` (`python3 st=R`)
  - `t=1.0788s`: `dw=2.194ms, dc=0.001ms, off=2.193ms`
- **해석:** `dot-logger`와 무관하게 이 커널(`7.0.0-44-realtime`)의 EEVDF 스케줄러는 같은 CPU에 `SCHED_OTHER nice 0` 태스크 1개가 올라타는 즉시 **1.0~4.2 ms 단위의 오프-CPU 선점**을 일으킨다.

---

## 3. 기각한 가설

| 가설 | 판정 | 기각 근거 |
|---|---|---|
| 1. 제품 코드 wakeup 누락 (`w.wake()` 미호출) | **기각** | `d2p_3` `k->u` 멈춤 5건 모두 `O`(enqueue)와 `K`(`w.wake()`)가 멈춤 시작 후 `44.6~413.1 µs` 내에 실행되었으나, `dot-logger-remo`는 `1.37~3.20 ms` 뒤에야 깨어남. |
| 2. 온-CPU 정체 (SMI, CPU 클럭 저하, 유저 스핀, `writev` 내부 블로킹) | **기각** | `diag2` 포착 23건 전수에서 `off_cpu ≈ dt_wall`(`k->u` `dt_cpu = 0.004~0.009 ms`)이며 `nr_involuntary_switches`가 +1씩 증가. `writev`뿐 아니라 `k->u`, `S->S`, `S->y`, `A->x`, `A->r` 어디서나 동일 길이로 발생. |
| 3. 우리 프로세스 내부 스레드(`writer`/`host`/`net`/`client`) 간 코어 경합이 단독 원인 | **기각** | `dot-logger-remo`를 CPU 7에 단독 고정하고 나머지 우리 스레드를 전부 `0-6,8-14`에 격리(SMT 형제 15 배제)해도 `pin_2`(13건), `d2p_3`(15건), `fix_pin_2`(2건)에서 동일 현상 재현. (단, 비고정에서는 내부 경합도 추가 발생 — `d2u_2` `t=1.6897s`.) |
| 4. `HubLock` 경합 / 기아가 1차 원인 | **기각** | `HubLock`을 잡지 않는 `k->u`, `(->w`, `A->x`에서도 동일한 2~3.5 ms 멈춤 발생. `d2p_3`의 `HubLockWait.max=3,372 µs`는 `S->S 3.376 ms` 오프-CPU 선점이 `ServerChunk` 도중 발생해 락 보유 시간이 늘어난 2차 결과. |
| 5. cgroup CPU quota throttling | **기각** | `/sys/fs/cgroup`의 `nr_throttled = 0`, `throttled_usec = 0`. |
| 6. `thr-writer` 공급 중단이 주원인 | **기각** | `pin_2` (`writer late_max=0.241 ms`), `d2p_3` (`0.240 ms`), `fix_pin_2` (`0.045 ms`) 모두 writer 정상 상태에서 서버 멈춤 및 Gap 발생. (예외: `pin_4` `t=8.93s` 1건은 writer가 2.14 ms 멈춰 공급이 끊겼고 서버는 `O` 도착 9 µs 만에 정상 복귀.) |

---

## 4. 후속 확인 안내 (`ROOT.md`)
비-root에서 `미확정`으로 남은 두 항목(**개별 2~3.5 ms 창의 정확한 선점 태스크명 `prev_comm -> next_comm`**과 **`SCHED_FIFO`/우선순위 상승 시 1초 이후 멈춤·유실 0 달성 여부**)을 1분 이내에 확정할 명령 묶음을 `/data/build/rev-rare-stop/ROOT.md`에 정리했다.
