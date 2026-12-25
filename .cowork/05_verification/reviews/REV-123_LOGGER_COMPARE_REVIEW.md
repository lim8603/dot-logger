# REV-123 — REV-122 뒤의 시험 수정과 로거 비교(SSD) 독립 리뷰

| 항목 | 내용 |
|---|---|
| 일자 / 리뷰어 | 최초: 2026-12-25 / Claude Opus 5.6 (독립 리뷰 전용 세션 `20fd2703`, [REV-122](REV-122_PUBLISH_THREAD_REVIEW.md)와 같은 Human 예외 허락). 1차 재확인: 2026-12-25 / Gemini Neon (High) (독립 리뷰 전용 세션 `7953b2f3`, `orca_session_id:7953b2f3-4ad9-4d88-a152-e04cefda4b85`) |
| 요청 | 최초: 개발 세션 `90d9eaed` 메시지. 1차 재확인: 개발 세션 `90d9eaed` 메시지(`b13d05d4..4fb69b96`) |
| 대상 | **(1)** `0e5fa805`, `42c1aecd`: 문구 두 곳, 시험 `a_failed_publication_shows_in_a_quiet_logger`의 경합 수정. **(2)** `9c309137` 및 1차 재확인 `b13d05d4..4fb69b96`: [비교 보고서](../perf_runs/task061-compare-2026-12-25/report.md), `s4/`의 벤치와 원자료(`ssd-sync.jsonl` · `use.jsonl` 포함), [TASK-061](../../04_implementation/tasks/TASK-061.md), README |
| 종합 판정 | **(1) Pass. (2) 최초 Conditional** (P1 0, P2 3, P3 2) → **1차 재확인 Pass** (`b13d05d4..4fb69b96`, 잔여 · 신규 0건, S5 공개 전 후속 의견 4건) |
| 상태 | **Resolved** (2026-12-25, 1차 재확인 Pass. S5 공개 여부 및 Human 확인 대기) |

## 1. 요약정리

**(1)은 지적이 없다. 브랜치 CI가 통과하면 REV-122의 변경을 머지하는 데 걸리는 것이 없다.**

**(2)는 숫자가 원자료와 모두 맞지만, 지금 결론을 공개하면 안 된다.** 「SSD에서 디스크에 남을 때까지 재면 Quill · rosbag2와 비슷하다」는 결과는 다른 로거만 `fsync`를 끝에 몰아서 한 데서 나온다. 다른 로거도 dot-logger처럼 100 ms마다 동기화하면 Quill · rosbag2 · fmtlog가 dot-logger보다 빠르다(`RV-521`).

| 확인한 것 | 결과 |
|---|---|
| 문구 두 곳(`Ahead::file` 주석, CHANGELOG) | 맞다. REV-122의 의견을 그대로 반영했다 |
| 시험의 경합 | 맞게 고쳤다. 보조 스레드를 0.3 s 늦추면 이전 시험은 3번 모두 CI와 같은 `still being published`로 실패하고, 고친 시험은 3번 모두 통과한다. 9개면 첫 파일만 차고 둘째 교체(15번째)에 이르지 않는다 |
| 보고서의 표 | `sum.py`로 다시 집계해 두 표의 모든 값이 맞다. SSD 쓰기 15.7 GB도 맞다 |
| ms → µs 수정 | 맞다. `ros.jsonl`의 최대값은 338,864 ~ 505,722 ns처럼 나노초다 |
| dot-logger의 유실 0 | 맞다. 완료 보고만 있던 값을 파일 123개에서 직접 세어 2,002,000건을 확인했다 |
| 바이너리 | 남아 있는 것이 `sha.txt`와 일치한다. 비교는 이 바이너리로 했다 |
| README의 163만 건/s | [EV-193](../verification_evidence.md#ev-193)의 원자료와 맞다 |

### 검증 경계

- **직접 실행:** 위 확인과 아래 측정. 이 PC의 다른 SSD(`/data/build`, 같은 모델, ext4)에 약 24 GB를 썼고 `/data/db`에는 쓰지 않았다. 원자료는 저장소에 넣지 않았으니, 표에 쓸 값은 개발 세션이 다시 재야 한다.
- **확인하지 않은 것:** 진행 중인 브랜치 CI `51701337299`, 긴 실행, 다른 디스크, 생산자 여럿. `ros/`의 토픽 발행 측정은 단위만 보았다.

## 2. 파일 변경표

| 구분 | 파일 | 내용 |
|---|---|---|
| 생성 | 이 리뷰 문서 | REV-123 판정과 근거 |
| 수정 | [project_state.md](../../06_evolution/project_state.md) | REV-123 Open 등록 |
| 검토 | [tests.rs](../../../crates/dot-logger/src/logger/tests.rs), [deleter.rs](../../../crates/dot-logger/src/logger/deleter.rs), CHANGELOG, EV-193 | (1) |
| 검토 | 비교 보고서, `s4/` 전체, [TASK-061](../../04_implementation/tasks/TASK-061.md), README | (2) |

제품의 타입 · 함수 변경은 없다(주석과 시험만).

## 3. 리뷰 포인트

| ID | 중요도 | 위치·계약 | 문제 | 처리 제안 | 처리담당 판정 | 상태 |
|---|---|---|---|---|---|---|
| RV-521 | P2 | [report.md:3, 9-18](../perf_runs/task061-compare-2026-12-25/report.md#L3), TASK-061 「S4 결과」 | 첫 문장의 순위가 재는 방식에 달려 있다. dot-logger는 쓰면서 동기화하고 다른 로거는 다 쓴 뒤 한꺼번에 해서, 그 시간이 통째로 더해진다 | 다른 로거도 100 ms마다 동기화한 열을 더하고, 결론을 그 값으로 다시 쓴다 | 수용 | Resolved |
| RV-522 | P2 | [build.sh](../perf_runs/task061-compare-2026-12-25/s4/build.sh), [ros/CMakeLists.txt:11-12](../perf_runs/task061-compare-2026-12-25/s4/ros/CMakeLists.txt#L11-L12) | 저장소에서 받은 그대로는 빌드되지 않는다. `bin/`이 없고, `s4/ros/`에 없는 `pub.cpp`를 빌드하려 한다 | `mkdir -p bin`을 넣고 `pub`을 뺀다. 소스를 받는 명령과 커밋도 적는다 | 수용 | Resolved |
| RV-523 | P2 | [report.md:36](../perf_runs/task061-compare-2026-12-25/report.md#L36) | 「다른 로거는 호출이 기다리고」가 Quill에는 틀렸다. 큐가 2 GiB까지 늘어나 이 시험에서는 기다리지 않는다. 메모리와 CPU 사용량도 적지 않았다 | Quill을 따로 적고 최대 메모리와 CPU를 표에 넣는다 | 수용 | Resolved |
| RV-524 | P3 | [report.md:9-18, 43-45](../perf_runs/task061-compare-2026-12-25/report.md#L43-L45) | 로거마다 다른 설정이 보고서에 없고, 「rosbag2(기본)」은 `ros2 bag record`의 기본과 다르다 | 설정표를 넣고 이름을 「기본 저장 형식, 버퍼 없음」으로 바꾼다 | 수용 | Resolved |
| RV-525 | P3 | [report.md:14, 44](../perf_runs/task061-compare-2026-12-25/report.md#L44), README, [project_state.md](../../06_evolution/project_state.md) | 같은 SSD의 같은 코드가 README에는 163만, 여기에는 181만인데 이유가 없다. 측정 시각의 끝도 원자료와 다르다 | 재는 방식이 다르다는 한 줄을 넣고 시각을 고친다 | 수용 | Resolved |

## 4. 상세

### RV-521 — 동기화를 언제 하느냐가 순위를 바꾼다

**[리뷰어]** Quill은 0.61 s에 다 쓰고 0.44 s 동안 `fsync`한다. 이 실행은 파일이 0.7 GB라 커널의 자동 내려쓰기(여유 메모리의 10%, 이 PC에서 약 5 GB)가 시작되지 않는다. 그래서 쓰기와 동기화가 겹치지 못하고 차례로 더해진다. dot-logger는 100 ms마다 동기화하므로 둘이 겹친다.

다른 로거의 파일을 별도 프로세스가 100 ms마다 `fdatasync`하게 하고 쟀다. 로거와 바이너리는 그대로이고, 끝의 `fsync`도 그대로 포함한다. 단위는 만 건/s, 디스크에 남을 때까지다.

| 로거 | 끝에 한 번 | 100 ms마다 |
|---|---|---|
| Quill | 191, 192, 190, 190 | **252, 256, 254, 252** |
| rosbag2 저장부(버퍼 없음) | 187, 186 | **253, 262, 254, 217, 254** |
| fmtlog | 172, 172 | **227, 230** |
| spdlog | 재지 않음(보고서 138) | 166, 179 |
| dot-logger | 해당 없음 | 176, 179, 172, 179 (다른 1회는 125) |

Quill 값은 실행 사이에 4 s씩 쉰 네 번이다. 0.5 s만 쉰 앞의 다섯 번은 두 조건 모두 SSD가 느려지는 때가 섞였다(끝에 한 번 191, 101, 192, 53, 189 / 100 ms마다 262, 156, 146, 50, 263).

즉 같은 간격으로 동기화하면 dot-logger는 Quill · rosbag2의 약 70%, fmtlog의 약 80%이고 spdlog와 비슷하다. 「끝에 한 번」 열도 틀린 값은 아니다. 다만 그 열만으로 「비슷하다」고 하면 공개한 뒤 반박당할 수 있다. dot-logger가 완료를 알리고 손실을 세는 등 더 하는 일은 그 옆에 적으면 된다. TASK-061과 `project_state.md`의 요약도 함께 고친다.

**[처리담당]** 수용. 결론을 고쳤고, 재는 도구(`run.py`의 `sync`)를 넣었다. Human 허용을 받아 `/data/db`에서 3회 다시 재서 열을 넣고 결론을 그 값으로 썼다(`s4/ssd-sync.jsonl`).

### RV-522 — 저장소의 벤치가 빌드되지 않는다

**[리뷰어]** 새로 받은 `42c1aecd`에서 돌려 확인했다. `g++`는 `cannot open output file bin/spdlog`, CMake는 `Cannot find source file: pub.cpp`로 끝난다. 원래 폴더(`/data/build/logcmp/s4`)에는 둘 다 있어서 드러나지 않았다. `bin/`을 만들고 `pub` 두 줄을 빼면 일곱 개 모두 빌드된다. TASK-061 S5는 「벤치를 누구나 다시 돌릴 수 있게」를 요구한다. 지금은 Quill · fmtlog · spdlog · NanoLog 소스를 어디서 어떤 커밋으로 받는지도 `build.sh`에 없다.

**[처리담당]** 수용. `bin/` 생성, `pub` 제거, 소스를 받는 주소와 태그 · 커밋을 `build.sh`에 넣었다. 저장소 밖의 새 사본에서 소스를 새로 받아 모두 빌드했다.

### RV-523 — 가득 찼을 때의 설명과 자원 사용

**[리뷰어]** Quill v14.1.0의 기본 큐는 `UnboundedBlocking`이고 상한이 2 GiB다(`FrontendOptions.h`). 실제로 큐가 512 MiB까지 늘었고, 호출은 0.25 s에 끝났지만 기록은 0.61 s까지 이어졌다. 기다린 것이 아니라 메모리에 쌓은 것이다. 메모리 디스크에서 한 번씩 잰 값이다.

| 로거 | 최대 메모리 | 기록당 CPU | 쓴 코어 |
|---|---|---|---|
| Quill | **390 MiB** | 462 ns | 1.6 |
| NanoLog | 133 MiB | 251 ns | 2.6 |
| dot-logger | 26 MiB | 1,201 ns | 2.7 |
| fmtlog | 14 MiB | 646 ns | 2.0 |
| spdlog | 14 MiB | 1,010 ns | 1.9 |
| tracing | 14 MiB | 1,907 ns | 2.0 |

CPU에는 큐가 찼을 때 다시 부르거나 기다리는 생산자의 몫이 들어 있다. 메모리는 dot-logger에 유리하고 CPU는 불리한 사실이니 둘 다 적어야 공정하다. rosbag2는 컨테이너 안이라 재지 않았다.

**[처리담당]** 수용. 가득 찼을 때의 설명을 로거별로 고치고 최대 메모리 · CPU 표를 넣었다(rosbag2 포함, 프로세스 안에서 잼).

### RV-524 — 설정이 보고서에 없다

**[리뷰어]** 코드에만 있고 결과에 영향을 줄 수 있는 것:

- **rosbag2:** 「기본」은 저장 형식의 기본값이고 버퍼는 0이다. `ros2 bag record`의 기본 버퍼는 100 MiB이고(`--help`로 확인), 그 구성은 S3에서 12.8 ~ 14.6%를 잃었다. 표만 보면 rosbag2를 기본 설정으로 쓴 값으로 읽힌다. Docker 컨테이너 안에서 돌린 것도 적지 않았다.
- **fmtlog:** 확인 간격을 1 ns로 두어 스레드가 쉬지 않고 돈다(기본 1 s). 기본값은 가득 차면 버리는데 기다리게 바꿨다.
- **tracing:** 줄마다 `write`를 한 번씩 부른다(버퍼 없는 `File`). 느린 이유의 하나다.
- **spdlog:** 큐 8,192칸, 기다림(둘 다 기본).
- **dot-logger:** 슬롯 16,384와 메모리 512 MiB는 공개 수치를 잴 때 쓰는 설정이다.

**[처리담당]** 수용. 설정표를 넣고 rosbag2의 이름을 고쳤다.

### RV-525 — 다른 문서와 맞추기

**[리뷰어]**

- README의 163만은 초당 250만 건을 2 s 동안 요청해 받은 수이고, 181만은 200만 건이 들어갈 때까지 다시 부른 값이다. 둘을 나란히 공개하면 어느 쪽이 맞는지 묻게 된다.
- 보고서의 「10:16 ~ 10:22」는 원자료로는 10:16 ~ 10:20:33이고, 커밋이 10:21:21이다.
- `project_state.md`의 다음 시작점에 「로컬만, 푸시 안 함」과 「푸시함」이 함께 있다.

**[처리담당]** 수용. 보고서에 이유를 적고 시각과 `project_state.md`를 고쳤다.

## 5. 다음 액션

1. (1)은 브랜치 CI 통과와 Human 확인 뒤 머지할 수 있다. (2)의 지적은 제품 코드와 무관하다.
2. `RV-521`의 열을 `/data/db`에서 다시 재고 결론을 고친다. `RV-522` · `RV-523`과 함께 공개(S5) 전에 끝낸다.
3. 재확인은 고친 커밋 범위만 본다.

## 6. 1차 재확인 (2026-12-25, `b13d05d4..4fb69b96`)

**Pass (Resolved).** `RV-521` ~ `RV-525` 5건이 모두 해소됐고, 잔여 · 신규 지적은 0건이다. 제품 코드 변경은 없다(문서 · 벤치 · 원자료 12개 파일만).

| 지적 | 확인 결과 |
|---|---|
| RV-521 | `s4/ssd-sync.jsonl`(21행, 7개 로거 × 3회, 누락 0건, SSD 쓰기 합계 13.412 GB)을 독립 재집계해 `report.md` 표 · 결론과 [TASK-061](../../04_implementation/tasks/TASK-061.md) 「S4 결과」의 모든 숫자 일치 확인(`rosbag2-default` 254.68→255, `Quill` 253.78→254, `fmtlog` 224.52→225, `rosbag2-crc` 209.11→209, `dot-logger` 180.87→181, `spdlog` 168.32→168, `tracing` 88.74→89; 비율 71.0% · 71.3% · 80.6% · 107.5% · 203.8%). `s4/run.py`의 `sync` 모드(100 ms마다 `fdatasync` + 끝의 `fsync`, 4 s 휴지, 라운드별 순서 회전) 확인 |
| RV-522 | `s4/build.sh`에 `mkdir -p bin`과 4개 C++ 로거 저장소 · 태그/커밋(`quill v14.1.0`, `spdlog v1.17.0`, `fmtlog v2.3.0` + `fmt` 서브모듈, `nanolog 2a94d70`) 자동 clone/checkout 추가, `s4/ros/CMakeLists.txt`에서 없는 `pub.cpp` 및 `rclcpp` · `std_msgs` 제거, `s4/rs/Cargo.lock` 동봉(`--locked` 및 `tracing 0.1.45` · `tracing-appender 0.2.6` 일치)을 정적 확인 |
| RV-523 | `s4/use.jsonl`(24행, 8개 로거 × 3회, 메모리 디스크)을 독립 재집계해 `report.md` 「메모리와 CPU」 표의 최대 메모리 · 기록당 CPU · 쓴 코어 전 항목 일치 확인(`Quill` 338~346 MiB · 374.6 ns · 1.58코어, `NanoLog` 133 MiB · 248.1 ns · 2.47, `dot-logger` 26 MiB · 1177.2 ns · 2.69, `rosbag2` 11 MiB · 303.0/402.9 ns · 1.09/1.07, `spdlog` 10 MiB · 1005.7 ns · 1.85, `tracing` 6~7 MiB · 1919.7 ns · 1.99, `fmtlog` 5 MiB · 672.7 ns · 2.02). `common.h`(`getrusage` + `VmHWM`)와 `rs/src/main.rs`(`/proc/self/stat` `utime+stime` ÷ 100 Hz + `VmHWM`, `getconf CLK_TCK == 100`) 산식 및 측정 지점(`done()` 직후) 일치 확인. 가득 찼을 때 로거별 동작과 dot-logger 재시도 횟수(약 740만 번: `ssd.jsonl` 평균 741만, `ssd-sync.jsonl` 평균 743만) 일치 |
| RV-524 | `report.md` 「로거별 설정」 표 신설(각 `*.cpp` · `rb.cpp` · `main.rs`와 일치), rosbag2 표기 수정(`기본 저장 형식, 버퍼 없음` / `CRC, 버퍼 없음`), Docker 실행과 `ros2 bag record` 기본 100 MiB 버퍼(S3 유실 12.8 ~ 14.6%) 대비 차이 명시 확인 |
| RV-525 | `report.md` 「읽을 때 주의할 것」에 README 163만 건/s와의 측정 방식 차이 명시, `ssd.jsonl`(`10:16 ~ 10:18`) · `tmpfs.jsonl`(`10:18 ~ 10:20`) · `use.jsonl`(`10:35 무렵`) · `ssd-sync.jsonl`(`10:40 ~ 10:43`) 시각 반영, `project_state.md` 모순 문구 정리 확인 |

### README 공개 적합성 판정

**이 비교 결과와 공정성 수준이면 S5에서 README에 공개해도 된다.** 같은 100 ms 동기화 기준으로 순위 왜곡이 해소됐고, 불리한 사실(Quill · rosbag2 저장부 대비 약 70% 처리량, CPU 3 ~ 4배)과 유리한 사실(최대 메모리 26 MiB, 유실 0, 최대 지연 1.7 ~ 9.5 µs vs rosbag2 500 ~ 705 µs, CRC · 색인 · 손실 계수 · 완료 통지) 및 비기본 설정 · 측정 한계가 균형 있게 기술됐다.

### 검증 경계 (1차 재확인)

- **직접 실행 확인:** `s4/ssd-sync.jsonl` · `s4/ssd.jsonl` · `s4/tmpfs.jsonl` · `s4/use.jsonl` Python 독립 재집계, `s4/sum.py` 실행(`ssd.jsonl` · `tmpfs.jsonl` 정상, `ssd-sync.jsonl` 예외 확인 — 아래 후속 의견 1), `getconf CLK_TCK`(100), `s4/rs/Cargo.lock` 의존성 버전 대조, `b13d05d4..4fb69b96` 전체 diff 및 벤치 소스 · 문서 정적 대조.
- **확인하지 않은 것(미실행):** 새 클론에서의 `s4/build.sh` 실제 빌드 · Docker 실행, `/data/db` · tmpfs 재측정(요청 제약에 따라 미실행), 진행 중인 브랜치 CI.

### 후속 의견 (S5 공개 전 보완 권고 — 이번 S4 재확인 통과를 막지 않음)

1. **`s4/sum.py`가 `mode == "lat"` 행이 없는 파일(`s4/ssd-sync.jsonl` · `s4/use.jsonl`)에서 크래시한다:** 직접 실행 결과 `python3 s4/sum.py s4/ssd-sync.jsonl`이 `statistics.StatisticsError: no median for empty data`(종료 코드 1)로 실패한다. `report.md`가 `run.py ... sync` 뒤 `sum.py`로 집계한다고 안내하므로, S5에서 벤치를 공개하기 전에 `l`이 비어 있을 때 지연 열을 생략하고(`cpu_s` · `peak_mib`도 함께 요약하면 더 좋다) 안전하게 집계되도록 고친다.
2. **SSD 실행에서의 최대 메모리 차이 병기:** 보고서의 메모리 표는 메모리 디스크(`use.jsonl`: Quill 338 ~ 346 MiB, tracing 6 ~ 7 MiB) 기준이며, SSD(`ssd-sync.jsonl`)에서는 백엔드 쓰기 지연으로 Quill 446 ~ 447 MiB, tracing 45 MiB까지 올라간다(dot-logger는 25 ~ 26 MiB 유지). README에 메모리 수치를 실을 때 「메모리 디스크 기준(SSD에서는 Quill 약 446 MiB, tracing 45 MiB)」처럼 기준을 함께 적으면 원자료와 어긋나 보이지 않는다.
3. **예열 2,000건 포함 산식 및 미세 재현 세부 정리:** `common.h` · `rs/src/main.rs`는 타이머 시작 전에 2,000건을 예열하지만 `sum.py`는 `records`(2,002,000건)를 경과 시간으로 나눠 모든 로거가 약 +0.1% 높게 집계된다(`n = 2,000,000` 기준이면 `rosbag2-default` 254.4→254, `fmtlog` 224.3→224; 순위 · 비율 결론은 불변). S5 공개 시 계산 기준을 짧게 적거나 `n`으로 통일한다. 함께 `s4/sha.txt` 두 번째 해시 묶음에 `ssd-sync.jsonl`도 동일 바이너리임을 병기하고, `report.md`의 `ssd-sync` 끝 시각(`10:42:32`, 현 표기 `10:43`)과 `build.sh`의 `set -e` · 인자 검사(`$1`)를 다듬으면 재현성이 더 깔끔해진다.
4. **README 게재 시 표 구성:** 오해 소지가 있는 「끝에 한 번 동기화」 열은 제외하고 「100 ms마다 동기화」 열 · 호출 지연(p50/p99/최대) · 메모리/CPU · 하는 일과 설정의 차이 · 한계(1 ~ 3 s 단기, 단일 생산자, 단일 SSD, rosbag2는 저장부 단독 · 버퍼 0 · 토픽 제외)를 나란히 싣는다.
