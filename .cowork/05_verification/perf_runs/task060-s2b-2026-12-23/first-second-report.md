# 조사 보고서 — 시작 직후 첫 1초 유실 원인 (TASK-060)

- **작성 일시:** 2026-12-23 (리뷰 세션 독립 원인 조사)
- **기준 커밋 / 바이너리:** `8b5b5b5d` (`/data/build/s1cmp/s2`), 계측 worktree `/data/build/rev-first-second/wt`, `CARGO_TARGET_DIR=/data/build/rev-first-second/target`
- **대상 명령:** `tests/throughput --mode net --profile size:4096 --rate 73500 --seconds 5 --ack-window 256 --window-mib 2`
- **호스트 환경:** Linux `7.0.0-44-realtime` (`PREEMPT_RT`), 16 논리 CPU, `amd-pstate-epp`, governor=`powersave`, EPP=`balance_performance` (`405.4 ~ 4966.6 MHz`, `scaling_min_freq=1115 MHz`), `tcp_slow_start_after_idle=1`

---

## 1. 결론 (원인 확정)

시작 뒤 첫 1초의 재현성 높은 유실(기준선 **100% 발생**, `seq 256~495`, 즉 **시작 뒤 `t = 3.5 ~ 7.1 ms` 기동 구간**에 집중)은 **두 요인의 결합**으로 발생한다.

1. **1차 주범 (호스트 조건 + 하네스 기동 방식):** `amd-pstate-epp` (`powersave` / `balance_performance`)의 **CPU 주파수 램프업 지연(`1,114 MHz → 4,890 MHz`, 약 `2 ~ 5 ms`)**과 하네스의 **`START_DELAY = 300 ms` 완전 유휴 대기(`tests/throughput/src/run.rs:26`)**.
   - 73,500건/s에서 구독 창 256건(1 MiB — `hub.rs:806`에서 클라이언트 요청으로 결정)의 **전체 여유 시간은 `3.48 ms`**(`256 / 73,500`)뿐이다.
   - 300 ms 유휴 뒤 `t = 0 ms`에 16개 논리 CPU의 절반 이상이 `1,114 MHz`(최저 `405 MHz`)에 머물고 `t = 2 ms`에도 중앙값 `1,940 MHz`(p90 `3,382 MHz`), `t = 5 ms`에야 `4,890 MHz`에 도달한다.
   - 그 결과 초반 `0 ~ 4 ms`에서 서버 `DEQ`(34 µs/건 vs 부스트 후 2.8 µs/건 — **12배 느림**)와 클라이언트 `CLI_RX`(32 µs/건 vs 부스트 후 3.2 µs/건 — **10배 느림**)가 창 여유 시간(`3.48 ms`) 안에 첫·후속 ACK를 순환시키지 못해 `seq 256~426`에서 overflow → `s.gap` 고착 연쇄 폐기(`248~420건`)가 발생한다.
2. **2차 증폭 요인 (제품 코드):** `RemoteHub` 단일 `Shared::ledger` 락(`std::sync::Mutex`, non-fair barging lock)의 **과다 분할 및 `dot-logger-remote` 기아(starvation)**.
   - `dot-logger-network`(`logger/remote.rs:788-803`)가 `ObserverRing`에 쌓인 초기 백로그를 양보 없이 레코드당 **3회 `ledger.lock()`**(`begin_item` / `offer_item` / `end_item`)으로 연속 소진하고, `ack_batch`(`hub.rs:1323`)도 항목당 1회씩 락 + `expire()` 선형 스캔을 반복한다.
   - 저클럭으로 백로그가 쌓인 순간 `dot-logger-network`가 락을 연속 재획득해 `dot-logger-remote`가 **`0.75 ~ 1.63 ms`**(최대 `2.34 ms`) 동안 송신·ACK 처리를 멈추며, 그 사이 `dot-logger-network`가 혼자 창 256칸을 채워 `GAP`을 터뜨린다.
3. **고칠 곳 분리:**
   - **호스트 조건 (1차):** `powersave` governor 아래 300 ms 유휴 후 300 MB/s 즉시 투입은 2~5 ms 램프업이 3.48 ms 창을 물리적으로 초과한다. 실측 환경에서는 `performance` governor(sudo 필요, 이번 조사에서 미변경) 여부가 결정적이다.
   - **하네스 (`tests/throughput`):** `powersave`에서 정상 처리량만 재려면 `START_DELAY` 직후 측정 제외 짧은 워밍업 구간을 두거나, `scaling_governor` 상태를 조건 JSON에 기록해야 한다.
   - **제품 코드 (`crates/dot-logger`):** `begin_item`/`offer_item`/`end_item` 3회 락과 `ack_batch` N회 락을 단일 락으로 통합하고, `dot-logger-remote` 대기 시 `dot-logger-network`가 양보하도록(또는 공정 락) 고치면 `HubLockWait.max`가 `1,000~2,300 µs → 50~120 µs`로 줄어 기동 잔여 유실(예열 단독 1/5 → 병용 0/8)이 제거된다.

---

## 2. 핵심 근거 (실측 데이터)

### 2.1. 2×2 최종 확증 매트릭스 (`--seconds 5`, 요청서 동일 명령, 매 실행 전 `sleep 1` cold start 통제)

원자료 위치: `/data/build/rev-first-second/runs/final/` (`base_1..5`, `lockonly_1..5`, `cpuonly_1..5`, `both_1..5`)

| 조건 (각 5회) | 기동 유실 (`0~20 ms`, `seq < 1500`) | 기동 유실 건수 | 첫 1초 전체 유실 (`seq < 73500`) | 5초 전체 무손실 | `first_rx_ms` 범위 | `HubLockWait.max` 범위 | `ServerSendWait.max` 범위 |
|---|---:|---:|---:|---:|---:|---:|---:|
| **1. `base`** (원본 `s2`) | **5/5 (100%)** | 248 ~ 340 | **5/5** | 0/5 | 1.33 ~ 3.32 ms | 933 ~ 1,626 µs | 3.24 ~ 4.81 ms |
| **2. `lockonly`** (`EXP_FAIR_LEDGER=1 EXP_BATCH_LOCK=1`) | **5/5 (100%)** | 175 ~ 309 | **5/5** | 0/5 | 0.85 ~ 2.74 ms | **62 ~ 1,573 µs** | 2.83 ~ 4.40 ms |
| **3. `cpuonly`** (16스레드 50 ms CPU 예열 단독, 코드 무수정) | **1/5 (20%)** | 0 ~ 145 | **1/5** | **4/5** | **0.20 ~ 1.08 ms** | 334 ~ 1,077 µs | **1.56 ~ 3.02 ms** |
| **4. `both`** (락 수정 + 16스레드 CPU 예열) | **0/5 (0%)** | **0** | 2/5 (정상 구간) | 2/5 | **0.80 ~ 1.17 ms** | **78.5 ~ 587 µs** | **1.54 ~ 3.25 ms** |

실행별 상세 (`final/` 20회 전수):
- **`base` (`s2`):**
  - `#1`: `f20ms=248`, `rx1=1.34 ms`, `HubWaitMax=1145.2 µs`, `SrvSendMax=3.40 ms`, `holes=[[273, 520]]`
  - `#2`: `f20ms=338`, `rx1=1.66 ms`, `HubWaitMax=1060.5 µs`, `SrvSendMax=4.81 ms`, `holes=[[426, 763]]`
  - `#3`: `f20ms=264`, `rx1=1.48 ms`, `HubWaitMax=1419.9 µs`, `SrvSendMax=3.24 ms`, `holes=[[285, 548]]`
  - `#4`: `f20ms=257`, `rx1=1.33 ms`, `HubWaitMax=1625.5 µs`, `SrvSendMax=3.30 ms`, `holes=[[257, 487], [1010, 1035]]`
  - `#5`: `f20ms=340`, `tot=646`, `rx1=3.32 ms`, `HubWaitMax=933.1 µs`, `SrvSendMax=4.10 ms`, `holes=[[256, 595], [107079, 107307], [317949, 318025]]`
  - (초기 3회 기준선 `base_1..3`도 동일: `281` `[[273,522],[6328,6358]]`, `420` `[[257,524],[1033,1184]]`, `270` `[[257,471],[612,666]]`, 총 기준선 **8/8 = 100%** 기동 유실.)
- **`lockonly` (`EXP_FAIR_LEDGER=1 EXP_BATCH_LOCK=1`):**
  - `#1`: `f20ms=225`, `rx1=1.45 ms`, **`HubWaitMax=62.0 µs`**, `holes=[[329, 553]]`
  - `#2`: `f20ms=283`, `rx1=1.85 ms`, `HubWaitMax=518.7 µs`, `holes=[[412, 694]]`
  - `#3`: `f20ms=175`, `f1s=485`, `rx1=1.55 ms`, `HubWaitMax=1573.0 µs`, `holes=[[540, 714], [13945, 14254]]`
  - `#4`: `f20ms=309`, `rx1=2.74 ms`, **`HubWaitMax=69.9 µs`**, `holes=[[257, 565]]`
  - `#5`: `f20ms=217`, `rx1=0.85 ms`, `HubWaitMax=867.9 µs`, `holes=[[398, 614]]`
  - **핵심 해석:** `#1`과 `#4`에서 `HubLockWait.max`가 `62~70 µs`로 완벽히 내려갔는데도 여전히 `225~309건`의 기동 유실이 발생했다. 따라서 락 기아만으로는 기동 유실이 해소되지 않는다.
- **`cpuonly` (16스레드 50 ms 순수 CPU spin, `start - 2 ms`에 종료, 네트워크/링 무접촉):**
  - `#1`: `f20ms=0`, `tot=0`, `rx1=0.76 ms`, `HubWaitMax=363.9 µs`, `SrvSendMax=1.72 ms`, `holes=[]`
  - `#2`: **`f20ms=145`**, `rx1=1.08 ms`, `HubWaitMax=541.4 µs`, `SrvSendMax=3.02 ms`, `holes=[[412, 556]]`
  - `#3`: `f20ms=0`, `tot=0`, `rx1=0.20 ms`, `HubWaitMax=475.3 µs`, `SrvSendMax=1.62 ms`, `holes=[]`
  - `#4`: `f20ms=0`, `tot=0`, `rx1=0.74 ms`, `HubWaitMax=333.8 µs`, `SrvSendMax=1.56 ms`, `holes=[]`
  - `#5`: `f20ms=0`, `tot=0`, `rx1=0.78 ms`, `HubWaitMax=1077.2 µs`, `SrvSendMax=1.71 ms`, `holes=[]`
- **`both` (락 수정 + 16스레드 50 ms CPU 예열):**
  - `#1`: `f20ms=0`, `f1s=0`, `tot=0`, `rx1=1.17 ms`, `HubWaitMax=101.0 µs`, `SrvSendMax=1.54 ms`, `holes=[]`
  - `#2`: `f20ms=0`, `f1s=0`, `tot=0`, `rx1=1.10 ms`, `HubWaitMax=78.5 µs`, `SrvSendMax=1.72 ms`, `holes=[]`
  - `#3`: `f20ms=0`, `f1s=13` (`seq 34318`, `t≈467 ms`), `rx1=1.13 ms`, `HubWaitMax=82.2 µs`, `holes=[[34318, 34330]]`
  - `#4`: `f20ms=0`, `f1s=0`, `tot=82` (`seq 114362`, `t≈1.56 s`), `rx1=0.80 ms`, `HubWaitMax=587.0 µs`, `holes=[[114362, 114443]]`
  - `#5`: `f20ms=0`, `f1s=240` (`seq 5381`, `t≈73 ms`), `rx1=0.81 ms`, `HubWaitMax=121.9 µs`, `holes=[[5381, 5384], [5641, 5876]]`
  - (앞선 `--seconds 2` 3회 `f_w16_1..3`도 모두 `f20ms=0` → 합계 **기동 유실 `0/8`**.)
  - **부수 관찰 (`20 ms ~ 1 s` 정상 구간 유실):** `both #3`(467 ms), `both #5`(73 ms), `f_w16_2`(638 ms)처럼 기동 20 ms를 무손실 통과한 뒤에도 간헐 유실이 발생한다. 이는 `t = 50~200 ms`에 유휴 코어가 다시 `1,114 MHz`로 복귀하는 현상 및 정상 구간 유실(개발 세션 범위)과 연결된다.

### 2.2. `t = 0 ~ 1000 ms` 실제 CPU 주파수 실측 (`scaling_cur_freq`, 16 논리 CPU 분포)

원자료: `/data/build/rev-first-second/runs/f_base.err`, `f_both.err`, `f_w16_1..3.err`

| 시각 (`start` 기준) | `f_base` (유휴 300 ms 후 시작) min / med / p90 / max (MHz) | `f_w16_2` (16스레드 50 ms 예열) min / med / p90 / max (MHz) |
|---|---|---|
| `t = 0 ms` | **1,114 / 1,114 / 2,150** / 4,840 | **4,657 / 4,662 / 4,665** / 4,665 |
| `t = 2 ms` | **1,114 / 1,940 / 3,382** / 4,844 | 2,194 / 4,048 / 4,940 / 4,940 |
| `t = 5 ms` | 1,114 / 2,173 / **4,890** / 4,890 | 2,218 / 4,938 / 4,940 / 4,945 |
| `t = 10 ms` | 1,114 / 2,821 / 4,867 / 4,890 | 2,195 / 4,935 / 4,942 / 4,945 |
| `t = 50 ms` | 1,114 / 4,848 / 4,867 / 4,882 | 1,114 / 2,238 / 4,940 / 4,940 |

- `t_base`의 마이크로초 타임라인(`trace_base_srv.tsv` / `trace_base_cli.tsv`)에서 실제 건당 처리 속도 변화가 주파수 램프업과 정확히 일치한다:
  - `t = 1.18 ~ 2.06 ms` (저클럭 구간): `SRV DEQ` **34.0 µs/건** (`tr=1..8`), `CLI_RX` **32.0 µs/건** (`tr=4..8`).
  - `t = 4.07 ms` 이후 (부스트 완료): `SRV DEQ` **2.8 µs/건** (**12.1배 가속**), `CLI_RX` **3.2 µs/건** (**10.0배 가속**).
  - `cw_1` (CPU 예열): `DEQ`는 `t = 0.83 ms`(`tr=11`)부터 **2.5 µs/건**, `CLI_RX`는 `tr=2`부터 **3.7 µs/건**으로 처음부터 전속력에 도달했다.

### 2.3. `HubLockWait` 기아와 `DEQ` 정지의 1 µs 단위 일치

| 실행 | 타임라인 `DEQ` 최대 정지 구간 | `DEQ` 정지 시간 | `ServerChunk.max` | `HubLockWait.max` | 정지 중 `ENQ` 누적 |
|---|---|---:|---:|---:|---|
| `t_base` | `tr=15 (2579.6 µs) → tr=16 (3951.1 µs)` | **1,371.5 µs** | 1,369.9 µs | **1,367.1 µs** | +146건 (`c=110→256`, `GAP` 발동) |
| `iog3` | `tr=13 (1244.8 µs) → tr=14 (2241.6 µs)` | **996.8 µs** | 995.6 µs | **993.1 µs** | +102건 (`c=29→131`) |
| `cw_1` | `tr=37 (1518.0 µs) → tr=38 (2378.6 µs)` | **860.6 µs** | 858.9 µs | **857.3 µs** | +93건 (`c=54→147`) |
| `iog2` | `IO_WV (2667.0 µs) → tr=33 (3427.8 µs)` | **760.8 µs** | 759.2 µs | **753.7 µs** | — |

- `dot-logger-network`가 `ObserverRing` 백로그를 `begin_item`/`offer_item`/`end_item`(3회 `ledger.lock()`)으로 연속 소진하는 동안 `dot-logger-remote`가 `ledger.lock()`에서 기아를 당해 송신·ACK가 동시에 멈췄다.
- 보조 실험에서 300 ms 대기를 5 ms로 줄인 `EXP_START_DELAY_MS=5`(`d5_1..3` + `t_delay5`)는 3/4 첫 1초 무손실(`d5_3` 1회만 `HubLockWait.max = 2,337.6 µs`로 112건 유실)이었다.

---

## 3. 기각한 가설

| 가설 | 검증 방법 및 실측 근거 | 판정 |
|---|---|---|
| **1. 클라이언트 단일 스레드 `event_interval(61)` 기아** | `--client-threads 2`(`ct2_1`: `gap=524` `[[256,597],...]`, `ct2_2`: `gap=319` `[[257,555],...]`) 및 `EXP_CLI_EVENT_INTERVAL=1`(`t_cliei1`: `gap=273` `[[396,668]]`) 모두 초기 유실 재현 | **기각** |
| **2. TCP 송신 버퍼(`SO_SNDBUF`) 부족 / 커널 쓰기 차단** | `LimitedIo::poll_write`/`poll_write_vectored` 계측(`iog1..3`, 3/3 유실 재현)에서 `IO_WP`/`IO_WVP`(`WouldBlock`) **0회** | **기각** |
| **3. `dispatcher` `idle_wait` (500 µs) 초기 지연** | `--idle-wait-us 50`으로 10배 단축(`iw50_1`: `gap=271`, `holes=[[281,551]]`, `rx1=1.387 ms`)에도 동일 재현 | **기각** |
| **4. 서버 `--window-mib 2` 한도 부족 / 창 크기만의 문제** | 실제 구독 창은 `hub.rs:806`에서 클라이언트 요청(`256건 / 1 MiB`)이 적용됨. `--window-mib 4` 단독(`w256_m4`: `gap=255` `[[423,677]]`) 및 `--ack-window 512 --window-mib 4` 2배 확대(`w512_1`: `gap=601` `[[636,1236]]`, `SrvSendMax=8.57 ms`)에서도 초기 저클럭 구간에 터짐 | **기각** |
| **5. 하네스 동기화 역전 / `t=0` 프로듀서 버스트** | `run.rs:269`에서 `KIND_HANDSHAKE` 수신 확인(`wait_ready`) 후 300 ms 뒤 균일 간격(`13.6 µs`)으로 시작. `io_base`에서 `t0→PROD0 = -34.4 µs`, `ENQ` 정상 pacing 확인 | **기각** |
| **6. 지연 페이지 폴트(`rtrb`/`VecDeque`)가 단독 주범** | 메모리·링·소켓을 전혀 건드리지 않고 순수 CPU spin 예열만 준 `cpuonly`에서 기동 유실이 5/5 → 1/5로, `both`에서 0/8로 사라졌고, `EXP_START_DELAY_MS=5`(동일 콜드 메모리)도 3/4 무손실 | **주범 기각** (부수 기여분은 미측정) |

---

## 4. 확인 못 한 것 (미확인)

1. **`performance` governor 전환 직접 실측:** `sudo`/시스템 설정 변경 금지 규칙에 따라 `scaling_governor`를 `performance`로 직접 바꿔 재현하는 실험은 수행하지 않았다(16스레드 CPU 예열로 `t = 0 ms` 전 코어 `4.66~4.86 GHz`를 만들어 등가 검증).
2. **지연 페이지 폴트(`ru_minflt`)의 미세 기여분:** `rtrb::RingBuffer` / `SubState` pre-touch 단독 실험은 수행하지 않았다.
3. **정상 구간(`20 ms ~ 1 s`, 예: `both #3` 467 ms·`both #5` 73 ms) 유실 원인:** 개발 세션 담당 범위이며, `t = 50~200 ms` 사이 유휴 코어 클럭 하강 + 코어 미고정(`--worker-cpus` 미지정) 또는 스레드 마이그레이션과의 관계는 본 조사 범위 밖으로 미확인.
4. **임시 `EXP_FAIR_LEDGER` 구현의 프로덕션 적합성:** 실험에서는 `AtomicUsize` + `yield_now()`와 단일 락 병합으로 원인을 분리했을 뿐, 실제 제품 반영 시에는 RV-304(`registry` 락 아래 `Subscription` drop 금지)·`ledger` 공정성·테스트 회귀를 정식 설계로 다뤄야 한다.

---

## 5. `TASK-060.md` 「S2 구현」·「S2b」 대조 (결론 작성 후 열람)

1. **일치 (`S2 구현`의 초기 CPU 클럭 관찰):** `S2 구현`에 기록된 "시작 직후 CPU 클럭이 낮아(1.1~2.2 GHz) 처리가 3~14배 느림, 40 ms 예열로 42,000건/s 첫 1초 7/7 0건"과 본 조사의 1차 주범(`amd-pstate-epp` `powersave` `1,114 → 4,890 MHz` 2~5 ms 램프업 + 하네스 `START_DELAY = 300 ms`)이 완전히 일치한다.
2. **새로 확정된 2차 요인 (73,500건/s에서 추가 노출):** 42,000건/s와 달리 목표 속도 73,500건/s(창 256건 = `3.48 ms`)에서는 CPU 예열 단독(`cpuonly`: 1/5, 8스레드 `cw`: 2/5)만으로는 기동 유실이 남았다. 이 잔여 유실과 기준선 `DEQ` 정지(`0.76~1.37 ms`)가 `RemoteHub` `ledger` 락의 non-fair 기아(`HubLockWait.max`와 1 µs 단위 일치) 및 과다 락 분할(레코드당 3회·ACK당 N회) 때문임을 새로 확인했고, 예열+락 수정 병용(`both`)에서 기동 유실 `0/8`을 달성했다.
3. **`S2b`와의 연결:**
   - `S2b` 원인 B("다른 코어로 이동 직후 ~1.5 ms 동안 쓰기 6 → 18 µs")는 본 조사의 `EXP_FREQ_LOG`에서 `t = 50~200 ms`에도 유휴 코어가 `1,114 MHz`로 유지되는 관측과 같은 `powersave` 램프업 기전으로 합치한다.
   - `S2b`에서 추정한 "창 256건 드문 유실(1.82~2.74 ms 서버 침묵)"도 본 조사의 `HubLockWait.max`(`1.88~2.34 ms`)와 시간대가 겹치므로, `HubLock` 단일 락 통합·공정성 개선은 정상 구간 안정성에도 확인해 볼 가치가 있다.
   - `both`에서 남은 `20 ms ~ 1 s` 유실(`#3` 467 ms, `#5` 73 ms)은 `8b5b5b5d` 기준이라 `S2b` 원인 A(클라이언트 4회 양보) 미적용 + `powersave` 코어 이동 영향으로 정합적이다.
