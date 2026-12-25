# 로거 비교 — SSD와 메모리 디스크 (TASK-061 S4)

**같은 간격(100 ms)으로 동기화하면 dot-logger는 SSD에서 Quill · rosbag2 저장부의 약 70%, fmtlog의 약 80%이고 spdlog와 비슷하다.** 이 값은 [REV-123](../../reviews/REV-123_LOGGER_COMPARE_REVIEW.md)이 잰 참고값이며 `/data/db`에서 다시 잴 예정이다. 아래 표처럼 다른 로거가 끝에 한 번만 동기화하면 Quill · rosbag2와 비슷해 보이지만, 그것은 다른 로거의 쓰기와 동기화가 겹치지 않아 시간이 더해지기 때문이다. 메모리 디스크에서는 dot-logger가 NanoLog · Quill · rosbag2 · fmtlog보다 느리고 spdlog · tracing보다 빠르다.

## 결과

256 B 기록 200만 건, 생산자 1, 각 3회 평균(괄호는 최소 ~ 최대), 만 건/s. 유실은 모두 0건이다.

| 로거 | SSD, 디스크에 남을 때까지(끝에 한 번 동기화, dot-logger는 100 ms마다, NanoLog는 쓸 때마다) | SSD, 로거가 끝났다고 할 때 | 메모리 디스크 | 기록당 파일 크기 |
|---|---|---|---|---|
| NanoLog(압축 이진) | 305 (303 ~ 309) | 306 | 1,016 | 263 B |
| Quill | 189 (185 ~ 191) | 322 | 416 | 341 B |
| rosbag2 저장부(기본 저장 형식, 버퍼 없음) | 187 (184 ~ 189) | 291 | 363 | 303 B |
| **dot-logger** | **181 (181 ~ 182)** | **182** | **229** | 377 B |
| fmtlog | 173 (171 ~ 174) | 259 | 317 | 302 B |
| rosbag2 저장부(CRC, 버퍼 없음) | 163 (162 ~ 164) | 235 | 274 | 303 B |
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

메모리와 CPU(메모리 디스크, 200만 건, 3회 평균, 시작부터 다 쓸 때까지):

| 로거 | 최대 메모리 | 기록당 CPU | 쓴 코어 |
|---|---|---|---|
| Quill | 338 ~ 346 MiB | 375 ns | 1.6 |
| NanoLog | 133 MiB | 248 ns | 2.5 |
| **dot-logger** | 26 MiB | 1,177 ns | 2.7 |
| rosbag2 저장부(기본 저장 형식 / CRC) | 11 MiB | 303 / 403 ns | 1.1 |
| spdlog | 10 MiB | 1,006 ns | 1.9 |
| tracing | 6 ~ 7 MiB | 1,920 ns | 2.0 |
| fmtlog | 5 MiB | 673 ns | 2.0 |

CPU에는 큐가 찼을 때 기다리거나 다시 부르는 생산자의 몫이 들어 있다.

## 로거별 설정

| 로거 | 설정 |
|---|---|
| dot-logger | 슬롯 16,384개, 메모리 상한 512 MiB, 동기화 100 ms(공개 수치를 재는 설정) |
| Quill | 기본값. 큐가 2 GiB까지 늘어난다 |
| fmtlog | 가득 차면 기다림(기본은 버림), 확인 간격 1 ns라 스레드가 쉬지 않는다(기본 1 s) |
| spdlog | 비동기, 큐 8,192칸, 가득 차면 기다림(모두 기본) |
| tracing | `non_blocking`, 버리지 않음, 줄마다 `write` 한 번(버퍼 없는 `File`) |
| NanoLog | 기본값(`O_DSYNC`) |
| rosbag2 | 저장부만, 버퍼 0, Docker 컨테이너 안. `ros2 bag record`의 기본은 버퍼 100 MiB이고 그 구성은 S3에서 12.8 ~ 14.6%를 잃었다 |

## 읽을 때 주의할 것

- **하는 일이 다르다.** dot-logger는 청크마다 CRC와 색인을 쓰고, 시각 · 순번 · 손실 계수를 파일에 함께 남기고, 100 ms마다 동기화해 완료를 알린다. Quill · fmtlog · spdlog · tracing은 텍스트 줄을 쓴다. NanoLog는 쓸 때마다 디스크에 남기고(`O_DSYNC`), 압축 이진이라 읽을 때 풀어야 한다.
- **가득 찼을 때:** 이 벤치에서는 모두 잃지 않게 맞췄다. fmtlog · spdlog · tracing · NanoLog는 호출이 기다리고, Quill은 큐를 메모리에 늘리고, rosbag2는 부른 스레드가 직접 쓰고, dot-logger는 거절을 돌려주므로 호출한 쪽이 다시 부른다(처리량 시험에서 실행마다 약 740만 번).
- **rosbag2는 버퍼 없이 저장부만** 잰 것이다. 호출한 스레드가 직접 파일을 쓴다. 토픽 발행부터 기록까지는 TASK-061 「S3 결과」.
- **README의 163만 건/s와 다른 까닭:** 그 값은 초당 250만 건을 2 s 동안 요청해 받아들인 수이고, 여기서는 200만 건이 다 들어갈 때까지 다시 부른다.
- 실행 하나가 1 ~ 3 s로 짧다. 한 PC, SSD 한 대, 생산자 하나의 값이다. 긴 실행에서는 SSD의 지속 쓰기 속도가 상한이 된다.
- 지연 시험은 10 µs 간격이라 큐가 차지 않는다. rosbag2의 수백 µs 호출의 원인은 재지 않았다.

## 조건과 재현

- dot-logger `0e5fa805`(`profiling` 끔, 링 4 GiB, 슬롯 16,384), Quill v14.1.0, fmtlog v2.3.0, spdlog v1.17.0, NanoLog `2a94d70`, tracing 0.1.45(appender 0.2.6, `lossy(false)`), rosbag2 0.33.4(`ros:lyrical-ros-base`).
- Ryzen 7 H 255, Linux `7.0.0-44-realtime`, HP SSD EX950 512 GB(ext4, noatime), g++ 15.2 `-O3`, Rust 1.96.0. 2026-12-25 SSD 10:16 ~ 10:18, 메모리 디스크 10:18 ~ 10:20 KST. 메모리 · CPU는 10:35 무렵 `s4/use.jsonl`. SSD에 쓴 양 15.7 GB.
- 「끝났다고 할 때」는 로거의 flush · 종료가 돌아온 때, 「디스크에 남을 때까지」는 그 뒤 파일과 폴더를 `fsync`한 때다. 매번 실행 전에 `sync`하고 순서를 돌렸다. 기록 수는 매 실행 파일에서 세었다(dot-logger는 완료 보고의 수).
- `s4/build.sh SRC`가 소스를 받아 빌드한다(새 사본에서 확인). `s4/run.py ROOT ROUNDS OUT CAP_GB JOB…`로 돌린 뒤(`sync`가 100 ms 동기화 조건) `s4/sum.py`로 집계한다. 원자료 `s4/ssd.jsonl` · `s4/tmpfs.jsonl`, 바이너리 해시 `s4/sha.txt`. 앞의 메모리 디스크 5회 측정은 이 폴더의 `runs.jsonl` · `ros.jsonl`이다.
