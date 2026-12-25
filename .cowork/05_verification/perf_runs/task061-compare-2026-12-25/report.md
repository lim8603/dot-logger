# 로거 비교 — SSD와 메모리 디스크 (TASK-061 S4)

**SSD에서 「파일이 디스크에 안전하게 남기까지」로 재면 dot-logger는 181만 건/s로 Quill · rosbag2(기본) 189 · 187만 건/s와 비슷하고, NanoLog 305만 건/s보다 느리다.** dot-logger는 100 ms마다 동기화했고, 다른 로거는 끝에 한 번만 했다(NanoLog는 쓸 때마다, `O_DSYNC`). 메모리 디스크에서는 dot-logger(229만)가 NanoLog · Quill · rosbag2 · fmtlog보다 느리고 spdlog · tracing보다 빠르다.

## 결과

256 B 기록 200만 건, 생산자 1, 각 3회 평균(괄호는 최소 ~ 최대), 만 건/s. 유실은 모두 0건이다.

| 로거 | SSD, 디스크에 남을 때까지 | SSD, 로거가 끝났다고 할 때 | 메모리 디스크 | 기록당 파일 크기 |
|---|---|---|---|---|
| NanoLog(압축 이진) | 305 (303 ~ 309) | 306 | 1,016 | 263 B |
| Quill | 189 (185 ~ 191) | 322 | 416 | 341 B |
| rosbag2 저장부(기본) | 187 (184 ~ 189) | 291 | 363 | 303 B |
| **dot-logger** | **181 (181 ~ 182)** | **182** | **229** | 377 B |
| fmtlog | 173 (171 ~ 174) | 259 | 317 | 302 B |
| rosbag2 저장부(CRC) | 163 (162 ~ 164) | 235 | 274 | 303 B |
| spdlog(비동기) | 138 (137 ~ 138) | 187 | 185 | 297 B |
| tracing | 70 (65 ~ 78) | 81 | 103 | 300 B |

호출 한 번에 걸린 시간(SSD, 10 µs 간격 20만 건, 3회. p50 · p99는 중앙값, 최대는 3회의 범위):

| 로거 | p50 | p99 | 최대 |
|---|---|---|---|
| fmtlog | 20 ns | 70 ns | 0.4 ~ 0.5 µs |
| NanoLog | 30 ns | 130 ns | 0.5 ~ 0.6 µs |
| Quill | 40 ns | 120 ns | 4.6 ~ 5.0 µs |
| rosbag2 저장부(기본) | 170 ns | 230 ns | **675 ~ 691 µs** |
| **dot-logger** | 230 ns | 361 ns | 1.7 ~ 9.5 µs |
| rosbag2 저장부(CRC) | 251 ns | 370 ns | **500 ~ 705 µs** |
| spdlog | 1,593 ns | 4,208 ns | 27 ~ 70 µs |
| tracing | 2,384 ns | 4,338 ns | 18 ~ 41 µs |

## 읽을 때 주의할 것

- **하는 일이 다르다.** dot-logger는 청크마다 CRC와 색인을 쓰고, 시각 · 순번 · 손실 계수를 파일에 함께 남기고, 100 ms마다 동기화해 완료를 알린다. Quill · fmtlog · spdlog · tracing은 텍스트 줄을 쓴다. NanoLog는 쓸 때마다 디스크에 남기고(`O_DSYNC`), 압축 이진이라 읽을 때 풀어야 한다.
- **가득 찼을 때:** 이 벤치에서는 모두 잃지 않게 맞췄다. 다른 로거는 호출이 기다리고, dot-logger는 거절을 돌려주므로 호출한 쪽이 다시 부른다(처리량 시험에서 실행마다 약 740만 번).
- **rosbag2는 버퍼 없이 저장부만** 잰 것이다. 호출한 스레드가 직접 파일을 쓴다. 토픽 발행부터 기록까지는 TASK-061 「S3 결과」.
- 실행 하나가 1 ~ 3 s로 짧다. 한 PC, SSD 한 대, 생산자 하나의 값이다. 긴 실행에서는 SSD의 지속 쓰기 속도가 상한이 된다.
- 지연 시험은 10 µs 간격이라 큐가 차지 않는다. rosbag2의 수백 µs 호출의 원인은 재지 않았다.

## 조건과 재현

- dot-logger `0e5fa805`(`profiling` 끔, 링 4 GiB, 슬롯 16,384), Quill v14.1.0, fmtlog v2.3.0, spdlog v1.17.0, NanoLog `2a94d70`, tracing 0.1.45(appender 0.2.6, `lossy(false)`), rosbag2 0.33.4(`ros:lyrical-ros-base`).
- Ryzen 7 H 255, Linux `7.0.0-44-realtime`, HP SSD EX950 512 GB(ext4, noatime), g++ 15.2 `-O3`, Rust 1.96.0. 2026-12-25 10:16 ~ 10:22 KST. SSD에 쓴 양 15.7 GB.
- 「끝났다고 할 때」는 로거의 flush · 종료가 돌아온 때, 「디스크에 남을 때까지」는 그 뒤 파일과 폴더를 `fsync`한 때다. 매번 실행 전에 `sync`하고 순서를 돌렸다. 기록 수는 매 실행 파일에서 세었다(dot-logger는 완료 보고의 수).
- `s4/build.sh SRC`로 빌드하고 `s4/run.py ROOT ROUNDS OUT CAP_GB`로 돌린 뒤 `s4/sum.py`로 집계한다. 원자료 `s4/ssd.jsonl` · `s4/tmpfs.jsonl`, 바이너리 해시 `s4/sha.txt`. 앞의 메모리 디스크 5회 측정은 이 폴더의 `runs.jsonl` · `ros.jsonl`이다.
