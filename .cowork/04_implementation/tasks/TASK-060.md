# TASK-060 — 네트워크 출력 처리량 개선: 로거 RT 거절과 client ACK 순환

| 항목 | 값 |
|---|---|
| Intent / Milestone | INT-001 / MS-013 |
| 요구사항 | NFR-009(내부 목표 「루프백 4 KiB 이상 ≥ 300 MB/s」) · NFR-001 · FR-020~022 |
| 담당 | AI |
| 상태 | In Progress |
| 마지막 갱신일 | 2026-12-22 |
| 다음 액션 | S2 브랜치 CI 초록 → develop 머지. 목표 속도(73,500건/s)에 남은 Gap 원인 조사 계속 → S3 재측정(Human 확인) |
| 의존 | TASK-053(측정·하네스) · TASK-058 |
| 브랜치 | `feature/task-060-s0-…`부터 단계마다(develop에서) |

## 배경

TASK-053 S3에서 4 KiB 이상 ≥ 300 MB/s 내부 목표에 못 미쳤다. 크기별 첫 손실(원자료 `perf_runs/task053-s3-2026-12-20/` sweep JSONL):

| 크기 | 무손실 최고(net) | 첫 손실 | 구간 |
|---|---|---|---|
| 64 B·256 B·4 KiB·h6·1 MiB | 53,125·50,000·29,292 건/s·k 7.75·575 건/s | 구독자 Gap(수신 창 참) | client ACK 순환 + host 묶음 주기 |
| 64 KiB | 3,050 건/s(file-net 953) | RT `Capacity` 거절 | 로거 — 슬롯 보유 약 21 ms(file-net 약 67 ms) 역산 |

2026-12-21 Human: 「클라이언트랑 로거 둘다 고치는 계획으로 가자」, 「최소한 고치려 시도는 해보고 출시」 — v0.2.0 릴리즈(TASK-059)·Probe 착수(TASK-026)는 이 Task 뒤.

## 작업 단계

| 단계 | 목표 | 종료 상태 | 상태 |
|---|---|---|---|
| S0 | 원인 확정 | 로거: 64 KiB 거절이 어느 풀(`try_acquire` 슬롯 / `try_record_raw` 큐)인지, 슬롯 보유 시간 구간별(수집 → host → 파일 → 네트워크 복사 → 반납) — `profiling` feature 안 계측. client: ACK 순환 구간별(수신 → ACK 송신 → RPC 완료 → 회수), host `idle_wait` 몫. 후보를 하나씩 바꾼 짧은 net 실행(SSD 쓰기 0)으로 원인 판정. 독립 리뷰 | 계측·실험 Done(`8dabf91e..99cc81fa`, [EV-177](../../05_verification/verification_evidence.md#ev-177)) → REV-110 |
| S1 | 로거 수정 | S0 원인 제거, 64 KiB RT 거절 한계 상승 — 시험(실패 먼저)·독립 리뷰 | 구현·검증 Done(`3b437a05`·`1e1d851d`, [EV-178](../../05_verification/verification_evidence.md#ev-178)) → REV-111 |
| S1b | 원인 2 — `idle_wait` 기본값 | 500 µs(Human 결정), 근거 표·시험·독립 리뷰 | 구현·검증 Done(`38a8006c`, [EV-179](../../05_verification/verification_evidence.md#ev-179), REV-112 Pass) → 브랜치 CI |
| S2 | client 수정 | ACK 회수·묶음 단위(·host 주기는 S0 결과에 따라), 4 KiB 이상 Gap 한계 상승 — 시험·독립 리뷰 | Planned |
| S3 | 재측정·공개 | S3 표·H6 재측정(약 1.5 h, `/data/db` 약 100 GB — 시작 전 Human 확인), README 갱신, NFR-009 내부 목표 대조 | Planned |

## S0 결과 (2026-12-21, 서브 에이전트 Sonnet — 20 s 실행 기록 44회(조건당 1~3회 반복, 이분 탐색 없음), net 또는 tmpfs file-net, 보고서 `perf_runs/task060-s0-2026-12-21/report.md`)

- **로거 net 64 KiB — 확정, 가설 수정:** 거절은 raw 슬롯 풀이 아니라 작성자별 Normal 기록 한도(`normal_limit` = `small` 슬롯 수)다. 한도 4는 하네스의 선택(`WriterQuota::small(4, 256).with_raw(64, …)`)이고, 제품 쪽 구조는 `with_raw`가 raw 슬롯 수와 무관하게 `small` 슬롯 수를 대기열·한도로 공유한다는 점이다(`RawRefusedQuota` = 거절 수, `AcquireRefusedPool` 0). 슬롯 보유는 약 0.55 ms(그중 host 턴 대기 `Queued` 534 µs)로 「21 ms」 역산은 틀렸다. 한도 4 ÷ 약 1.05 ms ≈ 3.8 k/s. `--raw-queue 16·64`·`idle_wait` 100 µs로 7 k/s 이상 무손실.
- **로거 file-net 64 KiB — 확정(tmpfs):** raw 슬롯 풀 소진, 슬롯을 파일 묶음 대기(`batch_wait` 10 ms)가 쥔다. `batch_wait` 1 ms로 4 k/s 무손실, 슬롯 16이면 한계 하락. SSD 67 ms는 미측정.
- **client 64 B — 확정:** 대기 시한이 잡힌 `select!`가 끝난 ACK RPC를 기다리지 않아 창이 차면 5 ms까지 멈춘다. 끝난 RPC 회수(임시 패치)로 Gap 약 1,000 → 0(80 k/s까지), `idle_wait` 100 µs로 0, 묶음 16으로 1.
- **client 4 KiB — 부분:** 위 조치로 Gap 21 → 2 이벤트, 42 k/s에서 25~27 남음. 후보: 서버 gRPC 스레드 하나가 송신·ACK 처리를 함께 함(CPU 38% → 61%, 부하·패치에 따라) — 한계 요인인지 미측정.
- **표본:** 위 판정은 20 s 실행 1~3회로 얻은 것이다. 「한계가 움직인다」는 같은 속도의 무손실/손실과 거절·Gap 수로 본 것이고 60 s 한계는 재지 않았다.
- **S1 후보:** raw 작성자 기록 한도를 raw 슬롯 수와 맞춤, host 대기 방식(`idle_wait`), raw 기록의 파일 묶음 보유 제한. **S2 후보:** 시한 갈래에 RPC 완료 추가, 묶음 단위 축소, 4 KiB는 서버 스레드 측정 뒤.

## S1 설계 (2026-12-21, Fable 분석 — 코드 정적 확인만)

순서 원인 1 → 원인 3 → 원인 2(1·3 뒤 재측정, Human 결정).

- **원인 1 — raw 기록이 small 한도·입력 링을 공유(결함 수정):** 입력 링 용량 `producer.small.slots`(`capture/mod.rs:196-204`), `normal_limit = small − important`(`:225-228`)로 `record_raw_inner`가 거절(`:1045-1056`). 라우팅·완료표는 이미 `small + raw`(`budget.rs:104-106·771·843·854`). **안:** 입력 링 `small + raw`, raw는 `normal_limit` 검사 제외(대여 슬롯 수로 이미 묶임), small Normal 계수는 small만(`release_normal` `:1347`), `input_entry_bytes`(`:259`)가 링 용량 기준. 작성자당 `raw × size_of::<QueuedRecord>()` 증가 → 골든 갱신·CHANGELOG breaking(선례 TASK-058). 제품에도 해당: 명시 `with_raw`·옵션 `raw_slots`(`config_file.rs:714-732`), `Preset::sensor`(`preset.rs:119-124·148-157`)는 absorb 1 s가 약 0.6 s. 실패 먼저 시험: `small(4)+raw 64` 소비 턴 없이 raw 64건 Accepted(지금 5번째 `Capacity`), raw 대기 중 small Normal·Important 예약 유지, sensor 프리셋 각 수만큼, 계획 input 바이트 = 실제.
- **원인 3 — 파일 묶음이 raw 슬롯을 `batch_wait`까지 보유(결함 수정):** 묶음 상한 `min(batch_records, Σ(small+raw)/2)`(`budget.rs:726-735`)가 raw 풀 기준 절반 규칙을 깸(sensor 프리셋은 raw 풀 전체). **안:** 대상별로 묶음이 쥔 raw 기록 수를 세어 `raw_slots / 2`에 이르면 즉시 씀(`Delivery` `routing/mod.rs:155`에 raw 여부), 기본값·내구성 창 불변(sync 장벽 별개 `host.rs:1237`). 실패 먼저 시험: `batch_wait` 수 초, raw 8 슬롯에 32건 → 수정 전 막힘, 수정 후 1 s 안에 모두 Accepted. `RawRefusedCompletion` 1건(`batch_wait` 1 ms)은 재현 시험만. SSD 67 ms는 묶음 수정으로 안 줄어듦 → `raw_slots` 산정 지침 문서화.
- **원인 2 — host `idle_wait` 1 ms(Human 결정):** `host.rs:795-797`·`budget.rs:181`, IO 스레드 같은 값(`host.rs:1332-1338`). 1·3 뒤에는 손실이 아니라 지연 문제로 남을 것(추정). 후보: 적응형 대기(sleep 기반) 또는 기본 100~200 µs — 유휴 CPU 재고 결정.

## S1 구현 (2026-12-22, 원인 1·3)

설계대로 하고, 코드와 맞춰 보며 세 곳을 보강했다.

- **small 합계를 따로 센다:** 링 칸 수가 small 기록(중요 + 일반) 합계의 상한 노릇도 하고 있었다. 링만 `small + raw`로 키우면 중요 기록이 raw 자리를 차지하므로, `small_accepted`·`consumed.small` 계수로 small slots를 넘지 못하게 했다(RT 경로에 원자 읽기 1회 추가).
- **`try_read` 반납 순서:** raw 슬롯을 링 칸보다 먼저 돌려주던 것을 뒤로 옮겼다. 앞서면 돌아온 슬롯이 링이 꽉 찬 순간에 다시 들어올 수 있다.
- **묶음 한도는 작성자별·출력 수로 나눔:** 전체 raw 합의 절반이면 작성자나 출력이 여럿일 때 한 작성자의 풀이 다 잡힌다. 작성자마다 `max(1, ⌊raw slots ÷ 2 ÷ 파일 출력 수⌋)`건이면 쓴다.

메모리: 작성자당 40 B, raw 슬롯당 160 B, raw가 있으면 작성자 × 파일 출력당 16 B 증가(골든 `Plan` 갱신, Apple 줄은 같은 증가분으로 계산 — CI가 확인). 계수 `RawRefusedQuota`는 그 한도가 없어져 지웠다. 계약 [API §18.8](../../03_design_artifacts/interface_contract.md) 「raw 접수와 묶음」.

**효과(20 s 실행, 같은 날 전·후 번갈아, 네트워크 전용 또는 tmpfs file-net, 각 1회, [원자료](../../05_verification/perf_runs/task060-s1-2026-12-22/runs.jsonl)):**

| 조건 | 고치기 전 RT 거절 | 고친 뒤 |
|---|---|---|
| 64 KiB net 4,000 / 7,000 건/s | 5,366 / 63,259 | **0 / 0**(무손실) |
| 64 KiB file-net 2,000 건/s | 0 | 0 |
| 64 KiB file-net 4,000 건/s | 5,257 | **65**(반복 48) |
| 원인 3만 분리: 고치기 전 + `--raw-queue 64`, file-net 4,000 | 2,638 | — |
| 64 B net 50,000 · 4 KiB net 25,000 건/s | 0 · 0 | 0 · 0 |

- **file-net 4,000의 남은 거절 — 원인 2(host `idle_wait`)가 지배:** 고친 바이너리에서 한 가지씩 바꾼 20 s 실행이다. `--idle-wait-us`를 줄이면 0건(아래 표), `--raw-slots 96`은 0·1·0건(3회).
  - 구조: 슬롯 64개 = 16 ms분. 최대 보유가 `RawInUse` 16.0~16.6 ms(묶음 보유 + 쓰기 1회 최대 7.0 ms)로 이미 예산을 채우고, host 턴 2회(`RawQueued`·`RawReturnPending` 각 최대 1.2 ms)가 얹혀 넘친다. 거절 순간 평균 분포(65건 실행)는 `InUse` 32.8 · `ReturnPending` 29.0 · `Queued` 2.2개.
  - 값별 비교(고친 바이너리, 코어 1개 대비 %). 유휴는 1건/s로 15 s 1회, 부하는 file-net 64 KiB 4,000건/s로 20 s. 모두 이 Linux PC에서 잰 값이다(Windows·macOS는 타이머 해상도에 따라 다르다):

    | `idle_wait` | 유휴 CPU host + IO 스레드 | 부하 RT 거절(실행별) | 부하 host CPU |
    |---|---|---|---|
    | 1,000 µs(변경 전 기본) | 2.0% | 65 · 48 · 55 | 4.0~4.3% |
    | **500 µs(새 기본)** | 3.4% | 0 · 0 · 0 | 5.0~5.1% |
    | 200 µs | 6.9% | 0(1회) | 7.4% |
    | 100 µs | 10.9% | 0 · 0 · 0 | 8.9~9.1% |

  - **결정(2026-12-22 Human 「권고대로 500 µs로 줄여」):** 기본값 1 ms → 500 µs(`38a8006c`, 브랜치 `feature/task-060-s1b-idle-wait`). 잰 값 중 거절이 없던 가장 큰 값이고 유휴 비용 증가가 코어의 1.4%다.
- 60 s 한계와 SSD file-net, README 처리량 표(1 ms에서 잰 값)와 릴리즈 노트 K12 갱신은 S3에서 한다.

**종료가 묶음 대기를 기다리던 결함(시험 보강 중 발견, S1 이전부터 있던 것):** 종료를 시작해도 파일 묶음은 `batch_wait`가 끝나야 써져, `batch_wait`가 종료 기한보다 길면 기록 1건으로도 `Incomplete`가 됐다(`36b91239`에서 `batching(256, 4 s)`·기한 2 s로 재현. 기본값 10 ms에서는 최대 10 ms 지연). 종료가 시작되면 바로 쓴다(`Shared::closing`). 주기 sync는 여전히 묶음이 써진 뒤에 나가므로 손실 창은 `sync_every` + `batch_wait`다(기본값에서 +10 ms).

## S2 구현 (진행 중, 브랜치 `feature/task-060-s2-client-ack`)

- **끝난 ACK RPC 회수(`2e2c4161`):** `next`가 보낼 ACK를 쌓아 둔 채 프레임과 5 ms 기한만 기다리던 것을, 가장 오래된 RPC의 완료도 함께 기다리게 했다. 시험 `a_finished_ack_rpc_is_observed_while_queued_acks_wait`(멈춘 시계, 고치기 전 5 ms → 0).
- **효과(net, 20 s, S1b 바이너리와 번갈아 각 1회, [원자료](../../05_verification/perf_runs/task060-s2-2026-12-22/runs.jsonl)):**

| 조건 | Gap 기록 S1b → S2 | 창 보유 평균 / 최대 S1b → S2 |
|---|---|---|
| 64 B 60,000건/s | 0 → 0 | 0.67 / 6.4 ms → 0.16 / 1.0 ms |
| 64 B 80,000건/s | 55 → 0 | 0.70 / 6.4 ms → 0.19 / 1.5 ms |
| 4 KiB 36,000건/s | 148 → 0 | 0.81 / 6.5 ms → 0.31 / 3.1 ms |
| 4 KiB 42,000건/s | 205 → **140** | 0.84 / 6.5 ms → 0.35 / 4.2 ms |

- **4 KiB 42,000건/s의 남은 Gap(20 s, 원자료 `d-*`):**
  - 구조: 수신 창 128건 = 3.05 ms분인데 한 건의 창 보유 최대가 3.5~4.2 ms다(36,000건/s는 3.55 ms분에 최대 3.1 ms라 Gap 0). 지연은 `ClientAckRpc`(최대 2.9~3.9 ms)와 `ServerAckWait`에 있다.
  - 창 256건(1회): Gap 1회 5건, 창 보유 최대 6.2 ms.
  - **기각:** 「서버 gRPC 스레드 하나가 병목」 — 임시 패치로 서버를 2스레드로 바꿔도 Gap 33회(그대로 22·13회), client도 2스레드면 98회. 되돌렸다.
  - **기각(추가):** 수신·서버 스레드가 같은 코어에 놓임(서로 다른 코어에 고정해도 Gap 14·38회, 고정 없이 2·3회. 스케줄러 대기는 16 s 합계 20 ms 미만), 입력 몰림(생성 지연 대부분 0.5 ms 미만).
  - **원인(시간순 추적, 임시 코드 `instr.py`·`tr.py`):** 정상 구간 Gap 3회가 모두 같은 순서였다. client는 ACK를 제때 보내는데 서버 스레드가 약 3 ms 동안 소켓을 읽지 않고(읽기 시도 0.5 ms당 약 9회 → 0~2회), 창이 차서 보낼 것이 없어지는 순간 밀린 128건을 한꺼번에 읽는다. ① `current_thread` runtime은 할 일이 이어지면 IO 도착을 61번에 한 번만 확인한다(tokio 기본 `event_interval`). ② `LimitedIo`가 vectored write를 알리지 않아 기록 1건이 쓰기 2회(평균 2 KB)로 나가 서버가 더 쉽게 바빠진다.
  - **확인(하나씩, 20 s, 창 128건):**

    | 4 KiB | S2 그대로 | ① `event_interval(1)` | ② vectored write | ①+② |
    |---|---|---|---|---|
    | 42,000건/s Gap 회(건) | 12(210) · 8(335) · 10(112) | 5(55) | 5(145) | 1(9) · 2(76) · 9(50) |
    | 50,000건/s | 109(1,657) | — | — | 29(309) |
    | 서버 스레드 CPU(42,000) | 9.4~9.6 s | 9.7 s | 7.1 s | 7.3~7.4 s |

  - ①+②의 42,000건/s에서 남은 Gap은 3회 모두 첫 1초 안이다(S2 그대로는 20 s에 흩어짐). 50,000건/s도 첫 1초 285건, 그 뒤 24건. **시작 직후 Gap은 별개 원인**으로, 첫 쓰기가 60 µs로 느린 것(정상 약 9 µs)까지 봤고 원인은 미확정이다.
  - **독립 대조:** 리뷰 세션(`0a3f4ad9`)이 이 문서를 보기 전에 낸 결론이 같다 — 서버가 201~251회 연속으로 쓰는 2.3~3.1 ms 동안 도착한 ACK를 읽지 못함, client 2스레드·창 밖 원인 기각. 그쪽은 첫 Gap이 3회 모두 `seq=128`(시작 직후)이고, 첫 기록이 client에 닿기까지 2.05 ms가 걸린 것까지 봤다.
  - **수정(`5e87ead2`):** `serving_runtime`(`event_interval(1)`)과 `LimitedIo`의 vectored write. 시험 `a_busy_serving_thread_still_reads_what_arrived`(고치기 전 61턴 뒤 읽음)·`an_accepted_connection_writes_several_buffers_at_once`, 각각 수정을 빼면 실패.
  - **수정본 효과(20 s, 각 1회, S1b → S2):** 64 B 80,000건/s Gap 96건 → 0, 4 KiB 42,000건/s 262건 → 29건(모두 첫 1초), 64 KiB 10,000건/s 0 → 0.
  - **목표까지(수정본, 첫 1초 / 그 뒤 Gap 기록):** 50,000건/s 34 / 19, 60,000건/s 182 / 1,448, 73,500건/s(301 MB/s) 1,384 / 14,623(전체의 1.1%). 목표 속도에서 창 128건은 1.74 ms분이고 서버 스레드 CPU는 58%다.
  - **시작 직후 Gap(리뷰 세션 조사, 2026-12-22 Human 「둘이 같이 진행」):** 구독 스트림이 보낼 기록이 있는 동안 양보하지 않아, h2 송신 버퍼(400 KiB)가 찰 때까지 같은 스레드의 연결 작업이 쓰기도 ACK 읽기도 못 한다. 시작 직후에는 CPU 클럭이 낮아(1.1~2.2 GHz) 처리가 3~14배 느려 이 상태에 들어간다. 시작 전에 40 ms 예열하면 첫 1초 Gap 7회 모두 0.
  - **수정(`c2983bef`):** 8프레임마다 양보(4·8·16·32 비교는 리뷰 세션). 시험 `a_stream_with_a_backlog_yields_every_few_frames`(고치기 전 21프레임 연속).
  - **효과(20 s, 각 1회, Gap 기록 `5e87ead2` → `c2983bef`):** 4 KiB 42,000건/s 62 → 54(수정본 4회: 54[10 s에 한 번] · 0 · 68[첫 1초] · 0 — 양보가 시작 직후 Gap을 완전히 없애지는 않는다), 60,000건/s 2,272 → 124, 73,500건/s 15,763 → 3,865(0.26%). 256 B 80,000건/s 2,822 → 617, 64 B 80,000건/s 17 → 158(1회성 1구간), 64 KiB 10,000건/s 0 → 0.
  - **목표 속도(73,500건/s = 301 MB/s)에 남은 것:** 창 128건이면 20 s에 약 200회의 작은 Gap(5회 2,940~4,463건). 창 256건이면 5회 모두 첫 1초에 212~451건, 그 뒤는 3회 0, 2회 304·233건. 첫 1초 Gap은 창을 키워도 남는다.
  - **드문 큰 멈춤(창 256건에서 관찰):** 추적에서 client 연결 작업이 약 2 ms 동안 소켓만 읽고 기록을 넘기지 못했다. 16회마다 양보하게 한 수정(`client-yield-unproven.patch`)은 효과가 없어 넣지 않았고, client runtime의 `event_interval(1)`과 함께면 3회 모두 정상 구간 0이었지만 수정 없이도 3회 중 2회 0이라 판정하지 못했다. 원인 미확정.
- 내부 목표 300 MB/s는 4 KiB에서 약 73,000건/s = 창 128건이 1.75 ms분이다. 지금 꼬리 지연으로는 창을 키우거나 지연을 줄여야 한다.

## 완료 기준

- [ ] 두 원인을 계측으로 확정하고 각각 고친 뒤 재측정. 목표에 못 미치면 원인과 숫자를 그대로 기록.
