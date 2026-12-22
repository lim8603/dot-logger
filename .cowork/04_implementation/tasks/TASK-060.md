# TASK-060 — 네트워크 출력 처리량 개선: 로거 RT 거절과 client ACK 순환

| 항목 | 값 |
|---|---|
| Intent / Milestone | INT-001 / MS-013 |
| 요구사항 | NFR-009(내부 목표 「루프백 4 KiB 이상 ≥ 300 MB/s」) · NFR-001 · FR-020~022 |
| 담당 | AI |
| 상태 | In Progress |
| 마지막 갱신일 | 2026-12-21 |
| 다음 액션 | S0 브랜치 CI 확인 → develop 머지 → S1(원인 1·3) |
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
| S1 | 로거 수정 | S0 원인 제거, 64 KiB RT 거절 한계 상승 — 시험(실패 먼저)·독립 리뷰 | Planned |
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

## 완료 기준

- [ ] 두 원인을 계측으로 확정하고 각각 고친 뒤 재측정. 목표에 못 미치면 원인과 숫자를 그대로 기록.
