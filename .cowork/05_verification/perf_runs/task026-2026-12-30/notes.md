# TASK-026 dot-probe의 첫 구성을 v0.3.0으로 (2026-12-30 11:05 ~ 11:10 KST)

공개된 태그 `v0.3.0`에 붙인 프로그램 `p026.rs`. 이 PC(Linux 7.0.0-44-realtime), 파일은 `/data/db`(SSD, ext4). 다른 일이 없을 때 이 SSD의 쓰기는 0이었다.

구성: `Preset::black_box(100)`에 `sync_every` 250 ms, `ring` 4 GiB, 사건 창(앞 30 s · 뒤 10 s, 64건 · 1 GiB), 작성자 셋(safety · control · general). 부하: safety 100건/s 64 B, control 50건/s 128 B, power 1건/s 64 B, 로그 0.5건/s 200 B. 합해 151.5건/s.

조건: `--release`로 빌드, CPU governor `powersave`, 단위는 10진(1 MB = 10^6 B, 1 GB = 10^9 B). MiB · GiB로 적은 것만 2진이다.

- 작성자 `general`의 칸은 256개 · 1,024 B로 쟀다. **Probe가 뒤에 정한 칸은 2,048 B**라, 그 구성의 `required_bytes`는 아래 표보다 조금 크다(다시 재지 않았다).
- 사건 창의 `hold`는 24 h다.
- 명령: `p026 plan`, `p026 run /data/db 58`(주기를 바꿀 때 `SYNC_MS=100` · `1000`과 16 s), `p026 many /data/db 6 <로거 수> 16`.

| 잰 것 | 값 |
|---|---|
| 쓰기 경로 | `Direct`. 사건 창을 켜도 같다 |
| `required_bytes` | 20.0 MB(4 GiB) · 20.6 MB(8 GiB) · 21.3 MB(12 GiB). 프리셋이 10%를 더해 잡는다 |
| 로거가 연 스레드 | 3개(프로그램의 주 스레드는 빼고 셈): `dot-logger-host` · `dot-logger-io` · `dot-logger-disk` |
| 거절 | 0 |
| 파일이 느는 속도(58 s) | 44 KB/s, **하루 3.80 GB**(기록 하나에 291 B. 내용은 85 B쯤이고 나머지는 기록마다의 메타와 색인) |
| 디스크에 실제로 쓴 양(250 ms · 58 s) | 하루 13.6 GB |
| 마지막 동기화가 끝난 뒤 지난 시간(1 ms마다 봄, 53,923번) | 중앙값 125 ms, 최대 251 ms |
| CPU | 코어 하나의 3.6%(1 ms마다 상태를 읽는 시험 프로그램을 포함) |

동기화 주기를 바꾸면(16 s씩):

| 주기 | 파일(하루) | 디스크에 쓴 양(하루) |
|---|---|---|
| 100 ms | 3.98 GB | 27 GB |
| 250 ms | 3.80 GB | 13.6 GB |
| 1 s | 3.75 GB | 5.5 GB |

한 프로세스에 로거 여러 개(링 16 MiB, 같은 부하, 6 s씩). 위의 실행과 다른 점: 사건 창이 없고, 재기 전에 1.5 s를 기다리지 않아 여는 직후의 쓰기가 들어 있으며, 상태를 1 ms가 아니라 100 ms마다 읽는다. 그래서 CPU와 디스크 쓰기를 위 표와 바로 견줄 수 없다.

| 로거 | 프로세스의 스레드(주 스레드 포함, 1 + 3 × 로거) | 열린 파일 | 늘어난 메모리 | CPU(코어) | 거절 | 여는 시간 | 디스크 쓰기 |
|---|---|---|---|---|---|---|---|
| 1 | 4 | 7 | 2 MiB | 2.7% | 0 | 3 ms | 0.15 MB/s |
| 10 | 31 | 25 | 13 MiB | 18.6% | 0 | 26 ms | 1.7 MB/s |
| 50 | 151 | 105 | 64 MiB | 72.6% | 0 | 0.11 s | 10 MB/s |

- 사건 창의 `protected_bytes`는 쓰는 중인 파일을 파일 상한(4 GiB 링에서 256 MiB)으로 셈한다. 1 GiB 링에 1 GiB 한도는 `StartError::Retention`으로 거절됐다(`protected_bytes` + 파일 둘이 링 안에 들어야 한다).
- 로그를 기존 출력 옆에 붙이는 것은 `TracingSink`를 감싼 `Layer`로 된다(`examples/tracing_layer.rs`). 처음에 만들어 본 방식(`tracing_event`와 `Writer`를 `try_lock`으로)은 여러 스레드가 함께 쓰면 버릴 수 있어 쓰지 않는다.
- 스레드 셋(`host` · `io` · `disk`)은 `start()`를 부른 스레드의 것을 그대로 물려받았다. 두 번 따로 돌려 `/proc/<pid>/task`로 확인했다: `chrt -f 10 p026 run …`에서 셋 다 `SCHED_FIFO` 10, `chrt -b 0 nice -n 5 taskset -c 2,3 p026 run …`에서 셋 다 `SCHED_BATCH` · nice 5 · 코어 2-3.

미확인: 실제 전원 차단에서 잃는 양, 로거 50개보다 많을 때, 몇 분보다 긴 실행, 메모리를 잠근 프로세스.
