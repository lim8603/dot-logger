# TASK-060 S0 보고 — 처리량 상한 두 원인 확정

- 기준(base) 커밋: `8dabf91e15c3f5b492d608ba6bd79db2b4538b43`
- 결과 커밋: `99cc81faffe7ce517b519d6592c73a747898fa8f` (브랜치 `feature/task-060-s0-cause`, 푸시 안 함, 작업 트리 깨끗)
- 커밋 6개: `4fba5c3d` 로거 계측 · `f8ab61de` client 계측 · `393e3b1e` 하네스 플래그 · `bcc49c0f` 계획 크기 유지 + 시험 · `74b812b5` 하네스 `--raw-queue` `--client-threads` · `99cc81fa` 원자료(perf_runs)
- 임시 client 패치(P1, P2)는 모두 되돌림(`git diff` 깨끗). 패치 내용은 아래 §4.

## 0. 결론 (한 줄씩)

| 원인 | 판정 | 핵심 증거 |
|---|---|---|
| A. 로거 64 KiB RT 거절 | **확정, 단 가설과 다름** — 거절한 풀은 raw 슬롯 풀(64)이 아니라 **작성자별 기록 대기열 한도(`normal_limit`, 하네스에서 4)**. 기록 하나가 호스트의 다음 턴(idle_wait 1 ms)까지 대기열에 머문다. file-net은 raw 슬롯 풀 소진(파일 묶음 10 ms 보유) | 거절 계수 `RawRefusedQuota`=거절 건수와 같고 `AcquireRefusedPool`=0. 대기열 4→16/64 또는 idle_wait 100 µs로 한계 이동 |
| B. client ACK 순환 | **부분 확정.** (1) 64 B: 확정 — 완료된 ACK RPC를 ACK 기한 대기 중에 회수·대기하지 않아 끝난 RPC가 평균 0.5 ms 방치되고, 창이 가득 차 프레임이 끊기면 5 ms 기한까지 멈춘다. (2) host `idle_wait` 몫: 확정(64 B). (3) 4 KiB: **미확정/새 원인 후보** — 잔여 Gap은 P1·idle_wait로 줄지만 0이 안 됨 | 아래 표 |

## 1. 계측 (모두 `profiling` feature 안, 끄면 컴파일되지 않음)

경계 정의는 실제 코드의 상태 전이를 따른다. 슬롯은 `Free → Loaned(acquire) → Queued(publish) → InUse(dispatcher take) → ReturnPending(마지막 holder drop) → Free(reclaim)`.

| 계측 | 위치 | 설명 |
|---|---|---|
| 섹션 `RawLoaned/RawQueued/RawInUse/RawReturnPending` | `crates/dot-logger/src/pool/storage.rs` (`Slot::stamp`, `leave`, acquire/publish/read/Shared drop/Exclusive drop/reclaim) | 슬롯 전이마다 직전 단계 시간을 기록 |
| 섹션 `DispatchHold` | `crates/dot-logger/src/routing/mod.rs` (`take_shared` 앞 ~ observer 복사 뒤) | InUse 중 dispatcher 몫 |
| 섹션 `TargetQueue` | `routing/mod.rs` `TargetConsumer::try_next` | 파일 대기열 대기(submit → 파일 스레드 take) |
| 섹션 `BatchHold`, `BatchWrite`, 카운터 `FileBatches/FileBatchRecords` | `crates/dot-logger/src/logger/host.rs` `write_batch` | 파일 묶음의 보유 대기와 쓰기 시간 |
| 카운터 `AcquireRefusedPool/Other` + 거절 시 슬롯 상태 합(`AcquireRefusedLoaned/Queued/InUse/ReturnPending`) | `crates/dot-logger/src/capture/mod.rs` `acquire_inner`, `count_acquire_refusal` | raw 풀 거절과 그 순간 64 슬롯의 분포 |
| 카운터 `RawRefusedQuota/Queue/Completion` | `capture/mod.rs` `record_raw_inner` | `try_record_raw` 거절을 한도(normal_limit)/기록 큐/완료표로 분리 |
| 섹션 `ServerSendWait/ServerAckWait/ServerWindowHold` | `crates/dot-logger/src/adapters/remote/hub.rs` (`Transfer::queued_ns/sent_ns`) | 구독 창 안에 머문 시간(제안 → 마지막 청크 송신 → ACK) |
| 섹션 `ClientFrameToAck/ClientAckQueue/ClientAckRpc/ClientAckReapLag/ClientAckCycle` | `crates/dot-logger-client/src/transport.rs` `mod ack_profile` + `send_acks`, `reap`, `settle_one`, `next_inner`, `handoff` | 프레임 수신 → ACK 대기열 → RPC 송신 → RPC 완료 → 회수. RPC는 tokio task id로 도장을 보관 |
| 2 의 거듭제곱 히스토그램 + 분위수(`Timing::buckets`, `quantile_ns`) | `crates/dot-logger/src/profiling.rs` | 모든 섹션에 p50/p90/p99(2배 이내 상한) |
| 하네스 플래그 `--idle-wait-us`, `--batch-wait-ms`, `--raw-slots`, `--raw-queue`, `--client-threads`; JSON에 섹션 분위수·새 카운터 | `tests/throughput/src/{args,run,client,schedule}.rs` | 한 번에 하나씩 바꾸는 실험용 |

계획(메모리 plan) 영향: 슬롯 도장 8 B/슬롯은 `RawPool::metadata_bytes`가 실제 `size_of::<Slot>()`로 계상한다. `profiling`을 켜면 raw 슬롯이 있는 골든 계획 2건(`explicit_three_outputs`, `partial_budget_io_threads`)의 control·output이 달라지므로 `tc_015_golden`이 그 두 건의 기대값을 `profiling` 전용 표(`PROFILING_GOLDEN`)로 따로 둔다(Apple 줄은 기록이 없어 그 두 건을 건너뜀). `now_ns()`는 `RawPool::new`에서 미리 시작하고 0을 돌려주지 않는다(0 = 도장 없음).

## 2. 실험 (모두 `net` 20 s 또는 tmpfs `/dev/shm/t060-s0` file-net 20 s, 기록 44회(실행은 45회: 첫 64 B 기준 실행은 같은 파일 이름에 덮어써져 원자료가 없고 표에 넣지 않았다), 약 15분. 삭제 확인함. 원자료 `perf_runs/task060-s0-2026-12-21/runs.jsonl` 44줄)

하네스: `/data/build/target/release/dot-logger-throughput --mode net --profile size:<B> --rate <r> --seconds 20 [플래그]`. 비교는 같은 속도에서 한 번에 하나만 바꿨다. 기준 한계(TASK-053, 60 s 실행)는 64 B 53,125 · 4 KiB 29,292 · 64 KiB 3,050 건/s(net) · 953(file-net).

### A. 로거 64 KiB (`--profile size:65536`)

| 실행 | 속도 | 결과 | 거절(RT) | 거절 풀 계수 | 비고 |
|---|---|---|---|---|---|
| net 기준(대기열 4) | 3,000 / 3,300 | 무손실 | 0 | — | 20 s는 60 s보다 관대 |
| net 기준 | 4,000 | 손실 | 5,011 | **Quota 5,011**, Pool 0 | 받아들인 건 3.75 k/s로 막힘 |
| net 기준 | 5,000 / 7,000 | 손실 | 23,937 / 63,156 | Quota = 거절 수, Pool 0 | 처리 상한 약 3.8 k/s 일정 |
| net `--raw-queue 16` | 7,000 | **무손실** | 0 | — | 한도 이동 |
| net `--raw-queue 64` | 7,000 / 12,000 | 무손실 / (RT 거절 0, Gap 1회=client 한계) | 0 | — | RT 한계가 client 한계 뒤로 이동 |
| net `--idle-wait-us 100` | 7,000 | **무손실** | 0 | — | RawQueued 평균 531 → 80 µs |
| net `--idle-wait-us 100` | 12,000 | 손실 | 17 | Quota 17 | 한계 약 12 k/s로 이동 |

슬롯 단계(net, 3.3 k/s, 평균): `Loaned` 0 µs, `Queued` **534 µs**(≈ 호스트 턴 1 ms/2), `InUse` 6 µs, `ReturnPending` 14 µs → 한 슬롯 총 보유 ≈ 0.55 ms. 즉 "슬롯을 21 ms 쥔다"는 역산은 틀렸다. 64 슬롯이 아니라 대기열 4칸이 상한이고, 4 ÷ ≈1.05 ms ≈ 3.8 k/s가 관측 한계와 같다.

file-net(tmpfs, `--dir /dev/shm/t060-s0 --ring-mib 256`):

| 실행 | 속도 | 결과 | 거절 | 풀 계수 | 슬롯 InUse 평균 | 비고 |
|---|---|---|---|---|---|---|
| 기준(대기열 4) | 2,000 | 무손실 | 0 | — | 7.3 ms | |
| 기준 | 4,000 | 손실 | 5,073 | Quota 4,969 + Pool 104 | 6.8 ms | |
| 기준 + `--batch-wait-ms 1` | 2,000 | 손실(1건) | 1 | `RawRefusedCompletion` 1(완료표 한도, `completion_capacity`) | 1.46 ms | 묶음을 1 ms로 줄이면 첫 거절 원인이 완료표 한도로 바뀐다(1건만, 재현 안 해 봄) |
| `--raw-queue 64` | 4,000 | 손실 | 2,500 | **Pool 2,500**, 그 순간 64 슬롯 중 InUse 평균 50, ReturnPending 13 | 8.5 ms | 파일 묶음 보유 `BatchHold` 평균 9.05 ms(상한 10 ms=`batch_wait`) |
| 위 + `--batch-wait-ms 1` | 4,000 | **무손실** | 0 | — | 1.8 ms | |
| 위 + `--raw-slots 16` | 4,000 | 손실 | 55,869 | Pool 55,869 | 10.2 ms | 슬롯 수와 한계가 함께 움직임 |

file-net 슬롯 보유(tmpfs): Queued 0.53 + **InUse 7~8.5 ms**(파일 묶음 대기 `BatchHold` ≈ 9 ms + 쓰기 0.8~1.4 ms) + ReturnPending 0.5 ms ≈ 9 ms. SSD에서 S3가 역산한 67 ms는 **미확인**(SSD 쓰기 금지 규칙으로 측정 안 함; 차이 ≈ 58 ms는 쓰기·fsync 지연으로 추정되나 증거 없음).

### B. client ACK 순환

64 B @ 60,000 건/s (기준 한계 53,125):

| 실행 | Gap 이벤트 / 기록 | 무손실 | 창 보유 평균 | ACK 순환 평균 | 회수 지연 평균 |
|---|---|---|---|---|---|
| 기준 ×3 | 915 / 978 · 1,066 / 1,137 · 1,178 / 1,263 | 아니오 | 357~386 µs | 1.04~1.10 ms | **0.51~0.53 ms**(p50 ≤ 1 ms) |
| `--idle-wait-us 100` | 0 / 0 | **예** | 228 µs | 338 µs | 107 µs |
| `--idle-wait-us 0` | 14 / 27 | 아니오 | 162 µs | 119 µs | 6 µs |
| 임시 P1(끝난 RPC를 기한 대기 중에도 회수) ×2 | 0 / 0 · 0 / 0 | **예 ×2** | 235~249 µs | 206~212 µs | **2 µs** |
| 임시 P2(`ACK_BATCH` 16) | 1 / 12 | 아니오(거의) | 245 µs | 486 µs | 202 µs |
| 기준 + `--client-threads 2`(다중 스레드 런타임) | 855 / 929 | 아니오 | 463 µs | 958 µs | 391 µs |
| P1 @ 80,000 | 3 / 32 | 아니오(거의) | 284 µs | 220 µs | 2 µs |
| P1 + idle 100 µs @ 80,000 | 0 / 0 | **예** | 123 µs | 88 µs | 2 µs |

기준 실행에서 `ClientAckQueue` 최대 6.3 ms, `ClientAckReapLag` 최대 6.2 ms ≈ `ACK_DELAY` 5 ms: 창이 128로 가득 차면 서버가 프레임을 못 보내 스트림이 멈추고, 대기열에 64 미만의 ACK가 남아 있는 동안 끝난 RPC는 `select!`(기한 갈래)에서 기다려지지 않아 5 ms 기한까지 아무 일도 안 일어난다. P1은 이 갈래에 `rpc` 완료를 추가한 것으로 이 정지를 없앤다.

4 KiB @ 36,000 (기준 한계 29,292; 20 s는 관대. 33,000 기준 실행도 8 이벤트/92 기록 1회, 0 1회로 한계 부근):

| 실행 | Gap 이벤트 / 기록 | 창 보유 평균 | ACK 순환 평균 |
|---|---|---|---|
| 기준 ×2 | 21 / 329 · 6 / 136 | 1.53 ms | 2.10 ms |
| `--idle-wait-us 100` | 11 / 56 | 267 µs | 325 µs |
| `--idle-wait-us 0` | 40 / 111 | 273 µs | 140 µs |
| P1 ×2 | 3 / 93 · 4 / 69 | 571~583 µs | 515~518 µs |
| P1 + idle 100 | 2 / 50 | 172 µs | 100 µs |
| P2(배치 16) ×2 | 3 / 66 · 2 / 45 | 650 µs | 1.24 ms |
| 4 KiB @ 42,000 P1 / P1+idle100 / P1+`--client-threads 2` / 그 + idle100 | 62 / 726 · 27 / 125 · 64 / 794 · 25 / 244 | — | — |

4 KiB 순환 기준 2.1 ms vs 64 B 1.06 ms의 차이: 구간 분해로 설명됨 — 4 KiB는 `ClientAckRpc`가 평균 0.48 ms(64 B는 0.16 ms), `ClientAckQueue` 1.03 ms(배치 64가 차는 시간 + 5 ms 기한 영향이 적음), 회수 지연 0.6 ms. 즉 RPC 자체가 3배 길고(서버 gRPC 스레드 `dot-logger-remo` 하나가 4 KiB 프레임 송신과 ACK 처리를 함께 수행: 기준 36 k/s 실행의 CPU는 7.6 s/20 s ≈ 38%, 42 k/s + P1은 9.5 s ≈ 47%, 42 k/s + P1 + idle 100 µs는 12.2 s ≈ 61%) 배치 채우기가 길다.

## 3. 판정

**A (로거) — 확정(가설 수정).** 거절은 `try_record_raw`의 작성자별 Normal 기록 한도(`normal_limit` = 기록 대기열 `small` 슬롯 수, 하네스 4)다. 증거: 거절 건수 = `RawRefusedQuota`, `AcquireRefusedPool` = 0, `RawRefusedQueue` = 0. 기록이 호스트 턴(idle_wait 1 ms)까지 대기열에 머물러 4/≈1.05 ms ≈ 3.8 k/s가 상한. 원인을 바꾸면 한계가 움직였다: 대기열 16·64 → 7 k/s 무손실(64는 12 k/s까지 RT 거절 0), `idle_wait` 100 µs → 12 k/s 근처. raw 슬롯 풀은 net에서 거절 0건(슬롯 총 보유 0.55 ms).
- file-net은 다른 풀: raw 슬롯 풀 소진(`AcquireRefusedPool`). 슬롯을 쥐는 구간은 파일 묶음 보유(`BatchHold`, 상한 `batch_wait` 10 ms)이고, `--batch-wait-ms 1`로 4 k/s 무손실, `--raw-slots 16`이면 한계가 크게 내려감(슬롯 수와 연동) → 확정(tmpfs 기준). SSD의 67 ms는 미확인.

**B (client) — 64 B 확정, 4 KiB 부분.**
- 64 B: ① 끝난 RPC 회수 누락(P1이 Gap 약 1,000건 → 0, 80 k/s까지 이동), ② host `idle_wait`(100 µs로 0건, 80 k/s 무손실), ③ 배치 크기(16이 약 1,100 → 1건) 세 후보 모두 효과 확정. `reap` 호출 자체는 매 프레임 `next_inner` 위에서 하지만, 기한 갈래에서 RPC 완료를 기다리지 않아 프레임이 끊기는 순간 정체한다는 점이 가설의 정확한 형태다. 다중 스레드 런타임은 효과 없음(855 건) → 런타임 공유는 원인 아님.
- 4 KiB: 기준 Gap은 P1 + idle_wait로 21 → 2 이벤트까지 줄지만 42 k/s에서 62 → 25~27 이벤트가 남는다(다중 스레드 client도 효과 없음). 남은 꼬리(창 보유 최대 3.6~6 ms)의 원인은 **미확정**, 새 후보: 서버 gRPC 스레드(`dot-logger-remo`) 한 개가 프레임 송신과 ACK 처리를 모두 수행(CPU 38% → 61%, 부하·패치에 따라). 한계 요인인지는 측정하지 않았다.

## 4. 임시 패치(커밋 안 함, 되돌림)

- P1: `transport.rs` `next_inner`의 `select!`에서 `(Some(deadline), _)` 갈래를 `(Some(deadline), Some(rpc))`로 나눠 `result = rpc` 갈래를 추가(기존 `(None, Some(rpc))`와 같은 `settled` 처리).
- P2: `const ACK_BATCH: usize = 64` → `16`.

## 5. 제안 (수정은 S1/S2; 지금은 하지 않음)

S1 로거:
1. 원시 기록 쓰기 작성자의 대기열 깊이를 raw 슬롯 수와 맞춘다(`normal_limit` 이 `small.slots` 에서 오므로 raw를 쓰는 작성자는 `small.slots + raw_slots` 또는 별도 raw 대기열 한도). 현재 `with_raw(64, …)`는 슬롯 64를 약속하지만 4건만 대기열에 올릴 수 있다.
2. 호스트가 입력 대기열을 기다리는 방식 개선: 쉬는 호스트가 `idle_wait` 1 ms 동안 자지 말고 새 기록에 깨어나거나(작성자는 깨우지 않는다는 RT 규칙이 있으니 단기 스핀/더 짧은 `idle_wait` 적응형), 최소한 `idle_wait`를 100 µs 수준으로 낮출 때의 CPU 비용을 재 본다.
3. file-net 슬롯 보유: 파일 묶음은 `batch_records` 가 슬롯 수보다 크면 `batch_wait` 만큼 슬롯을 붙잡는다 — 묶음 크기를 raw 슬롯 수의 일부로 제한하거나 raw 기록은 `batch_wait`를 짧게.

S2 client:
1. `next_inner`의 기한(`deadline`) `select!`에 `in_flight.front()` 완료를 추가(P1) — 가장 작은 변경, 64 B 한계 53 k → 80 k+ 이동 확인.
2. `ACK_BATCH`를 창 크기에 비례해 더 작게(창/8 정도, 16) 하거나 창이 가득 찰 낌새(대기열 ACK ≥ 창의 1/4)에 즉시 송신.
3. 4 KiB 꼬리는 S2에서 서버 gRPC 스레드 수·ACK 처리 분리를 별도 측정한 뒤 판단.

## 6. 시험 결과

- `cargo +1.96.0 fmt --all -- --check`: 통과
- `cargo +1.96.0 clippy --workspace --all-targets --all-features --locked -- -D warnings`: 통과
- `cargo +1.96.0 clippy -p dot-logger --all-targets --locked -- -D warnings`: 통과(추가로 `-p dot-logger-client` 기본/`remote`도 통과)
- `cargo +1.96.0 test --workspace --all-features --locked`: **1087 통과, 0 실패, 5 무시**
- `cargo +1.85.0 test --workspace --all-features --locked`: **1087 통과, 0 실패, 5 무시**
- 계측으로 `Slot`이 커져 골든 계획 시험이 달라진 것은 계획이 실제 크기를 계상하고 `profiling` 전용 기대값 표를 두는 것으로 처리했다. K14 시험은 새 섹션의 하한을 0으로 두되, 파일 경로(`tc_015_profiling`)와 raw 거절(`tc_002_pool`) 시험이 그 계측 지점을 1 이상으로 검증한다. 완료표 거절(`RawRefusedCompletion`)은 이 층에서 만들 수 없어 시험이 없다.

## 7. 확인하지 못한 것(미확인)

- SSD(`/data/db`)의 file-net 슬롯 보유 67 ms — 규칙상 측정하지 않음. tmpfs 결과만.
- 60 s 장기 실행의 한계 값 — 모든 실험은 20 s(관대). "한계가 움직임"은 같은 속도의 손실/무손실과 거절·Gap 수로 판단했고 이분 탐색은 하지 않음. 20 s에서 우연히 무손실인 실행 존재(기준 3,300건/s 등) — 반복 횟수는 1~3회.
- 4 KiB 잔여 Gap의 원인, H6 혼합 부하, 다중 구독자 경로.
- 하네스의 기록 대기열 4는 하네스 선택이다(제품 기본 아님). 제품 `WriterQuota` 기본으로 raw 작성자를 선언하면 같은 제약이 있는지는 문서/코드 구조상 같지만 별도 실행은 안 함.
- 프로파일링 계측이 켜진 실행이므로 절대 처리량 수치에는 계측 비용이 들어 있다(섹션당 시계 2회).
