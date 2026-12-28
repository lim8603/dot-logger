# TASK-066 S2 — 로거 8개 × 6개 성질 (2026-12-29)

소스 조사는 서브에이전트(Sonnet)가 했고, 개발 세션이 판정에 걸리는 주장 일곱 개를 소스에서 다시 열어 모두 맞음을 확인했다(gRPC `Query`의 Unsupported, tracing 입력의 락, `Health`의 필드, fmtlog 기본값과 `fwrite`, Quill 기본값과 계수기, tracing-appender의 오류 삼킴, rosbag2 캐시 기본값). **rosbag2의 두 가지는 실행으로 확인했다**(아래 「실행으로 확인한 것」). 나머지 칸은 「코드상 그렇다」이고 동작 실측이 아니다. README만 보고 쓴 칸은 「문서」, 확인 못 한 것은 「미확인」이다.

## 1. 한눈에 보는 표

| 로거 | ① 안 멈춤 (큐가 차면) | ② 유실 계수 | ③ MCAP | ④ 네트워크 구독 | ⑤ 조회(시간·채널) | ⑥ 복구 · fsync |
|---|---|---|---|---|---|---|
| dot-logger | 버림 (기본 경로 고정). tracing 입력은 락 | 원인·생산자·채널·출력별, 파일 안 + API, 디스크 실패 포함 | 있음 | 있음 (gRPC, feature) | 있음 (닫힌 파일. 쓰는 중은 고급 경로) | recover 명령 · 주기 fsync |
| Quill 14.1.0 | 기본 늘림(2 GiB)→대기. 버림 선택 가능 | 스레드별, 알림 문자열(stderr)만. 디스크 실패는 안 셈 | 없음 | 없음 | 없음 | 텍스트 · fsync 선택 · 크래시 시그널 flush 선택 |
| spdlog 1.17.0 | 기본 로거는 동기 쓰기. async 기본 대기, 버림 선택 | 큐 카운터 2종(API). 디스크 실패는 안 셈 | 없음 | 없음 (밀어내는 tcp/udp/kafka sink만) | 없음 | 텍스트 · 주기 fsync 없음 |
| fmtlog 2.3.0 | 기본 버림. 대기 선택 | 내장 카운터 없음 (콜백으로 직접) | 없음 | 없음 | 없음 | 텍스트 · fsync 없음 |
| NanoLog 2a94d70 | 대기(바쁜 반복)만 | 버림 없음. 막힌 횟수는 셈 | 없음 (자체 바이너리) | 없음 | 없음 (해독기만) | 매 쓰기 O_DSYNC · 잘린 파일은 미확인 |
| tracing + appender | 기본 버림. 대기 선택. 호출마다 힙 할당 | 버린 줄 수(API). 디스크 실패는 조용히 삼킴 | 없음 | 없음 | 없음 | 텍스트 · fsync 없음 |
| rosbag2 저장부 (`Writer`) | 기본 캐시 0: 호출 스레드가 직접 씀. 캐시 켜면 버림 | 유실 콜백 + 경고 로그(캐시). 디스크가 가득 차도 오류 없이 계속 받음(실행) | 있음 | 없음 | 있음 (seek · topic 필터) | 잘린 파일의 앞부분을 읽고 `reindex`로 되살림(실행) · fsync 없음 |
| rosbag2 recorder | 기본 캐시 100 MiB, 넘으면 버림 | 위 + 총계 · 전송 계층 유실 · ROS 이벤트 토픽. bag 안에는 없음 | 있음 | 로그 구독 서버 없음 (입력이 ROS 토픽) | 위와 같음 (`ros2 bag play/info`) | 위와 같음 |

## 2. 존속 판정에 쓸 요약

**dot-logger만의 것이 아닌 성질**
- 「꽉 차도 안 기다린다」: fmtlog(기본값), Quill `BoundedDropping`, spdlog `discard_new`/`overrun_oldest`, tracing-appender(기본값), rosbag2 캐시. 이 가운데 fmtlog와 Quill 버림 모드는 `preallocate` 뒤 호출 경로에 할당 · 락 · 시스템 호출이 없어 dot-logger와 같은 급이다(각 §3 근거). spdlog는 락, tracing은 힙 할당, rosbag2는 둘 다 있다.
- 유실을 센다: Quill, spdlog, tracing-appender, rosbag2 (세는 범위와 보는 곳이 좁다).
- MCAP: rosbag2.
- 시간 · 채널 조회: rosbag2.
- 주기 동기화: Quill(선택), NanoLog(항상).
- **잘린 파일에서 앞부분 살리기: rosbag2도 한다**(실행 확인). 텍스트 로거는 그냥 읽힌다.

**8개 중 dot-logger에서만 확인한 성질**
1. 유실 계수가 **데이터 파일 안**에 남는다 (`.logger/loss` 토픽).
2. 유실을 **원인별**로 나누고, **디스크 쓰기 · 동기화 실패로 잃은 건수**까지 센다.
3. 라이브러리 안의 **구독 서버** (다른 로거는 밀어내는 sink이거나 없음).
4. 위에 더해 「버림 고정 + MCAP + 구독 + 조회 + 복구」를 **한 라이브러리**에 묶은 것. 낱개 성질은 3번을 빼면 대부분 다른 곳에 있다.

**dot-logger 쪽에서 같이 말해야 할 빈 곳**
- `tracing`/`log` 입력 경로는 Mutex를 잡고 호출 스레드에서 서식화한다(안 멈춤 보장 밖, 코드 주석에도 명시).
- 기본 경로의 gRPC 서버는 `Query`가 Unsupported다. 쓰는 중인 파일 조회는 고급 경로(`SegmentLog`)를 직접 조립해야 한다.
- 오프라인 조회 · 복구는 사용자가 manifest(세션 · 채널 · 파일 목록)를 써 줘야 한다.
- 크래시 시그널 · panic 훅이 없다. 프로세스가 죽으면 링에 남은 레코드는 사라진다(Quill은 시그널 핸들러 선택지가 있다).
- 실패한 출력의 유실 계수는 그 파일에 못 남는다(메모리의 `Health`·종료 보고에만).
- 기본 `Health`에는 RT 거절 건수 필드가 없다. 반환값, telemetry 선택, 파일의 loss 토픽으로 본다.

## 실행으로 확인한 것 (rosbag2 저장부 0.33.4, 컨테이너 안의 tmpfs)

| 상황 | 결과 |
|---|---|
| 32 MiB tmpfs에 256 B를 10만 건/s로 3 s(`rosbag2-full.sh`) | 디스크가 가득 찬 뒤에도 `write`와 `close`가 예외를 내지 않았다. `metadata.yaml`이 0바이트로 남아, 끝난 뒤 읽으려 할 때 처음으로 오류가 났다. 유실 콜백은 등록하지 않고 봤다 |
| 닫은 파일을 3분의 2로 자르고 `metadata.yaml`도 지움(`rosbag2-cut.sh`) | `ros2 bag reindex -s mcap`가 성공하고 62,000건 가운데 앞의 41,098건을 읽었다 |

dot-logger는 앞의 경우 그 출력을 실패로 표시하고 원인별로 센다(`path_tests.rs`의 쓰기 오류 시험).

## 3. 로거별 근거

### 3.1 dot-logger
경로 기준 `/home/lim8603/src/dot-logger/crates/dot-logger/src/`

**① 안 멈춤 — 버림, 고를 수 없음(기본 경로)**
- `Writer::try_log`/`try_log_at`: `logger/writer.rs:340-400`. 미리 잡은 scratch에 encode → `try_record_small`.
- 큐 · 완료 창이 차면 즉시 `Capacity` 반환, 재시도 · 대기 없음: `capture/mod.rs:968-1010`. 원자 연산과 SPSC 링뿐이다.
- 호출 경로의 힙 할당 · 락 · futex 깨우기: 코드에서 못 찾았다. `capture/`, `logger/writer.rs`, `completion/`, `control/config_update.rs:235-244`를 `Mutex|lock|unpark|Vec::|Box::`로 확인. 파일 스레드는 생산자가 깨우지 않고 스스로 주기적으로 깬다(`logger/host/direct.rs:492`). 시각은 `Instant`(Linux에서 vDSO, 시스템 호출 아님 — 일반 지식).
- 선택지: 고급 경로의 `GeneralProducer::record_until`은 마감까지 기다린다(`capture/mod.rs:1253-1300`). Important 예약 칸(`WriterQuota::important`, 문서).
- 예외: `tracing`/`log` 연결은 `Mutex`를 잡는다 — `logger/sink.rs:1-3, 71-84`.

**② 유실 계수**
- 원인 코드(Capacity, TooLarge, Closing, Io, Sync, Expired 등)와 범위(제출 거절 / 대여 거절 / 의도적 생략 / 출력 실패 · 버림 · 불명): `loss.rs:27-37, 49-80`. 생산자 · 채널 · 대상별 행 `loss.rs:85-100`.
- RT 거절을 그 자리에서 센다: `capture/mod.rs:945-962, 1093-1105`. 기본 로거는 항상 켠다: `logger/mod.rs:1627`.
- 파일 안: `.logger/loss` 토픽(`storage/codec.rs:12`). 파일 시작 · 주기 동기화 · 종료 때 기록(`storage/writer.rs:581, 697, 1089`, `logger/host/direct.rs:779-790`). CLI `loss`.
- 디스크 실패: `logger/host/direct.rs:171`(Sync), `:716-760`(Io).
- API: `Health.outputs[].failed_records`, `tracing_dropped`(`logger/health.rs:95-135`), 종료 보고 `FacadeReport`(`logger/mod.rs:394-431`).
- 한계: 실패한 파일에는 계수를 못 남긴다(`logger/path_tests.rs:510-512`가 그 동작을 단언).

**③ MCAP — 있음**: `storage/writer.rs:276, 453-454`(vendored `mcap::Writer`, 무압축).

**④ 네트워크 — 있음(feature `remote`, 기본 꺼짐)**: `logger/mod.rs:1061`(`network_output`), `:1139`(`remote`), 서버 메서드 `adapters/remote/server.rs:352-371`(Subscribe · Ack · GetStatus · Query …). 단 기본 경로 서버는 Subscribe · GetStatus · ApplyConfig만 처리하고 나머지는 Unsupported(`logger/remote.rs:960-1006`).

**⑤ 조회 — 있음**
- 시간축(mono/real/source) · 채널 · 최소 레벨: `query/mod.rs:22-44, 729-880`.
- 닫힌 파일: CLI `query`/`replay`, 클라이언트 `open_snapshot`(`../dot-logger-client/src/offline.rs:38`). manifest 필요(`../dot-logger-cli/README.md` 「Offline files」, 문서).
- 쓰는 중: `active_query_source`(`storage/retention.rs:1100-1118`), `QuerySource::active`(`query/mod.rs:216-231`). `logger/` 아래에 이를 여는 공개 API는 못 찾았다(`query|safe_offset` 검색).

**⑥ 복구 · 동기화**
- `recover_segment`(`storage/recovery.rs:98`), `recover_to_store`(`:156`), CLI `recover`(잘린 파일의 마지막 완전 chunk까지 새 파일로).
- 주기 동기화 `sync_every`: `logger/host/direct.rs:475-482`, `sync_all` `storage/writer.rs:73`. Linux에서는 1 MiB마다 앞선 `sync_data`(`logger/deleter.rs:52, 115`).
- 크래시 훅 없음: `sigaction|signal_hook|SIGSEGV|set_hook|atexit` 검색 0건. 전원 경보 비상 flush(`control/emergency.rs:269`)는 다른 기능.

### 3.2 Quill 14.1.0
경로 기준 `/data/build/s6/src/quill/include/quill/`

**①**
- 기본 `UnboundedBlocking`, 초기 128 KiB, 최대 2 GiB, 재시도 간격 800 ns: `core/FrontendOptions.h:71, 76, 85, 93`. 선택: `UnboundedDropping`, `BoundedBlocking`, `BoundedDropping`(같은 파일 설명). 컴파일 시간 선택.
- 가득 찬 경우: `Logger.h:1297-1395` — 버림 모드는 계수 후 `nullptr`, 대기 모드는 `sleep_for_ns`(시스템 호출) 반복.
- 늘림 모드는 호출 스레드가 `new (std::nothrow)`로 새 큐를 만든다: `core/UnboundedSPSCQueue.h:332-355`.
- 스레드의 첫 로그는 컨텍스트 할당 + spinlock 등록: `core/ThreadContextManager.h:345`, `Frontend.h:52-57`(`preallocate`). 이후 버림 · 고정 모드의 경로에 할당 · 락 · 시스템 호출 없음(TSC `Logger.h:1263`). 문자열 · POD 외 모든 인자 타입의 할당 여부는 **미확인**.

**②**
- 스레드별 `_failure_counter`(버림 또는 막힌 횟수)와 `_oversized_drop_counter`: `core/ThreadContextManager.h:217-229, 288-289`.
- 보는 곳: 백엔드가 `error_notifier` 문자열로 알리고 0으로 되돌린다 — `backend/BackendWorker.h:2295-2360`. 기본 notifier는 stderr(`backend/BackendOptions.h:32`), 비우면 확인 자체를 안 한다(`:2299`). 값을 읽는 공개 API는 못 찾았다(`failure|dropped`를 `Frontend.h`·`Logger.h`에서 검색; 로그 함수의 `bool` 반환은 있다).
- 원인 구분: 큐 가득 / 너무 큼 / 막힘. 파일 안에는 없음.
- 디스크 실패: 예외를 잡아 알리기만 하고 건수를 세지 않는다(`backend/BackendWorker.h:311, 489-512, 1851`, `sinks/StreamSink.h:318-345, 407-417`). 부분 쓰기는 다시 시도하는 경로가 있다(`sinks/FileSink.h:896-903, 1262-1268`).

**③ 없음** — `include/`에서 `mcap` 0건. `BinaryWriter.h`, `PcapWriter.h`, `CsvWriter.h`, `JsonSink.h`는 다른 형식. 사용자 `Sink`는 만들 수 있다(`sinks/Sink.h:50, 147`).

**④ 없음** — `socket|udp|tcp|grpc|network` 검색. `SystemdSink`(로컬 유닉스 소켓) · `SyslogSink`는 밀어내기, `sinks/metrics/PrometheusSink.h`는 메트릭 노출(로그 구독 아님).

**⑤ 없음** — `query|seek` 검색, sink 목록 확인.

**⑥** 텍스트라 잘려도 읽힘. `set_fsync_enabled`(기본 false) · 최소 간격: `sinks/FileSink.h:202, 277, 383, 1129-1160`(`fsync` `:1949`). 크래시 시그널 flush는 `Backend::start`에 옵션을 줄 때: `Backend.h:107`, `backend/SignalHandler.h:58-65, 433`. 우리 측정(`quill.cpp`)은 둘 다 안 쓰고 하네스가 100 ms `fdatasync`.

### 3.3 spdlog 1.17.0
경로 기준 `/data/build/s6/src/spdlog/include/spdlog/`

**①**
- 기본 로거는 동기: 호출 스레드가 서식화하고 sink에 쓴다(`logger.h:324-332`). 아래는 async 로거.
- 정책 `block`(기본) / `overrun_oldest` / `discard_new`: `async_logger.h:22-27, 43`, 큐 8192: `async.h:28`.
- 어느 정책이든 `std::mutex` + condvar notify: `details/mpmc_blocking_q.h:31-66`. 호출 스레드에서 서식화하며 250바이트를 넘으면 힙(`common.h:178`, `details/log_msg_buffer-inl.h:13-17`). 우리 256바이트 메시지는 여기 해당.

**②** `thread_pool()->overrun_counter()`(덮어씀) · `discard_counter()`(새 것 버림): `details/thread_pool-inl.h`, `details/circular_q.h:51-54, 95`, `details/mpmc_blocking_q.h:150-167`. 파일 안 없음. 디스크 실패는 예외 → error handler: 기본 처리기는 stderr에 오류 일련번호를 초당 1번까지 찍는다(`logger-inl.h:171-195`). 잃은 레코드 수 API는 없다.

**③ 없음** — `mcap` 0건.

**④ 구독 없음** — `sinks/tcp_sink.h`(클라이언트로 접속 `:57`), `udp_sink.h`, `kafka_sink.h`, `mongo_sink.h`, `syslog_sink.h`는 모두 밖으로 밀어내기. `callback_sink.h`·`dist_sink.h`로 사용자가 만들 수는 있다.

**⑤ 없음** — `ringbuffer_sink.h`는 메모리의 마지막 N건 조회(`last_raw`)뿐. 시간 · 채널 파일 조회 없음.

**⑥** 텍스트. `flush_on`/`flush_every`(`spdlog.h:81-87`)는 `fflush`(`details/file_helper-inl.h:65-73`). `file_helper::sync`(fsync, `:76-80`)는 있으나 라이브러리 안에서 부르는 곳을 못 찾았다. 크래시 처리 없음(`sigaction|signal(|SIGSEGV|set_terminate|atexit` 0건 — fmtlog · NanoLog · tracing 두 크레이트도 같은 검색에서 0건). `enable_backtrace`는 메모리 링을 사용자가 덤프하는 기능이다.

### 3.4 fmtlog 2.3.0
경로 기준 `/data/build/s6/src/fmtlog/`

**①** 기본 `FMTLOG_BLOCK 0`(버림), 1이면 바쁜 반복: `fmtlog.h:44-47, 682-693`. 스레드당 1 MiB 고정 큐 `:60-61, 188-215`. 첫 호출에 버퍼 `new` + `gettid` + mutex(`fmtlog-inl.h:288-303`), 로그 위치마다 첫 호출에 mutex 등록(`:494-502`). 이후 할당 · 락 · 시스템 호출 없음(서식화는 폴링 스레드). 우리 측정(`fmtlog.cpp`)은 `FMTLOG_BLOCK 1`.

**②** 카운터 없음. 가득 차면 `logQFullCB`를 호출(기본은 빈 함수): `fmtlog-inl.h:42, 246, 524-530`. 콜백 설정 `:613-616`. 디스크 실패: `fwrite` 반환값 무시 `:314-323`. `drop|count|stat` 이름의 API는 헤더에 없음.

**③④⑤ 없음** — `mcap|socket|query|seek` 0건. `setLogCB`(`fmtlog.h:138-143`, `fmtlog-inl.h:397-400`)로 사용자가 밖으로 보낼 수는 있다.

**⑥** 텍스트. 기본 flush 지연 3 s · 버퍼 8 KiB(`fmtlog-inl.h:96, 227`), `flushOn`. `fsync|sync(` 0건, 크래시 처리 없음.

### 3.5 NanoLog 2a94d70
경로 기준 `/data/build/s6/src/nanolog/runtime/`

**①** 스레드당 1 MiB(`Config.h`의 `STAGING_BUFFER_SIZE`). 가득 차면 빌 때까지 반복(`RuntimeLogger.cc:752-800`), `blocking` 인자는 시험용(`RuntimeLogger.h:427`). `BENCHMARK_DISCARD_ENTRIES_AT_STAGINGBUFFER`는 벤치마크용 버림(계수 없음). 첫 호출에 `new` + mutex(`RuntimeLogger.h:173-181`), 로그 위치 등록 mutex(`:52-62`). 이후 경로는 TSC + 버퍼 쓰기.

**②** 버리지 않으므로 유실 계수 없음. 막힌 횟수 `numTimesProducerBlocked`(`RuntimeLogger.cc:810`)를 `getStats()`로 봄(`:274`). 디스크 실패: AIO 오류를 stderr에 출력만(`RuntimeLogger.cc:565-575, 615-616`), 건수 없음.

**③④** 없음 — 자체 압축 바이너리. `mcap|socket` 0건.

**⑤ 없음** — `LogDecompressor.cc:134-176`: `decompress`, `decompressUnordered`, `rcdfTime`. 시간 · 채널 필터 없음.

**⑥** 파일을 `O_DSYNC`로 연다(`Config.h:28`) — 쓸 때마다 내구성. 잘린 파일: 해독기는 짧은 조각에서 오류를 내고 그 조각을 버린다(`Log.cc:1193-1211, 1742-1746`). 앞부분이 온전히 출력되는지는 **미확인**(실행 금지). 정상 종료 시 `sync()`(`RuntimeLogger.cc:110`), 크래시 처리 없음.

### 3.6 tracing + tracing-appender
경로 기준 `~/.cargo/registry/src/index.crates.io-*/`

**①**
- appender 없이 `fmt` 구독자에 파일을 직접 주면 호출 스레드가 쓴다.
- `NonBlocking`: 기본 `lossy=true`(버림), `lossy(false)`는 대기. 큐 128,000줄: `tracing-appender-0.2.6/src/non_blocking.rs:67, 155, 229-236, 240-250`.
- 이벤트마다 `buf.to_vec()` 힙 할당(`:242, 246`), 그 앞에 thread-local `String`에 서식화(`tracing-subscriber-0.3.24/src/fmt/fmt_layer.rs:1017-1068`). 받는 쪽이 자고 있으면 채널이 mutex를 잡고 깨운다(`crossbeam-channel-0.5.17/src/waker.rs:221-230`). 우리 측정(`rs/src/main.rs`)은 `lossy(false)`.

**②** `error_counter().dropped_lines()`: `non_blocking.rs:178, 242-243, 313`. 큐 가득(또는 끊김)만, 원인 구분 없음, 파일 안 없음. 작업 스레드의 쓰기 오류는 **아무 표시 없이 삼킨다**: `src/worker.rs:81-83`(TODO 주석).

**③④⑤ 없음** — 두 크레이트에서 `mcap|TcpStream|grpc` 검색 0건. 임의의 `Write`를 꽂을 수는 있다. (생태계의 다른 크레이트는 조사 범위 밖.)

**⑥** 텍스트. `fsync|sync_all|sync_data` 0건. `WorkerGuard` drop 때 flush(최대 1 s, `non_blocking.rs`), 크래시 처리 없음.

### 3.7 rosbag2 0.33.4 저장부 (`rosbag2_cpp::Writer`)
.cpp는 이미지에 없어 github `ros2/rosbag2` 태그 0.33.4, MCAP은 벤더 버전인 `foxglove/mcap` `releases/cpp/v2.1.3`을 읽었다. 헤더 · 버전은 `ros:lyrical-ros-base`에서 확인.

**①**
- 라이브러리 기본 캐시 0(`rosbag2_storage/storage_options.hpp:53, 60`) → 호출 스레드가 `writer_mutex_`를 잡고(`writer.cpp:127`) 저장소 mutex를 잡아(`mcap_storage.cpp:873`) 직접 쓴다(`sequential_writer.cpp:517-525`). 우리 측정(`rb.cpp`, `cost.py:39`의 캐시 0)이 이 경우.
- 캐시를 켜면 이중 버퍼, 차면 **새 메시지를 버림**: `cache/message_cache_buffer.cpp:64-87`, `message_cache.cpp:47-68`. 넣을 때 mutex + notify.
- 메시지마다 `shared_ptr`·버퍼 힙 할당(호출자가 만든다, `rb.cpp`).
- 파일 분할은 `write()` 안에서 하고 캐시 스레드를 join(남은 것을 다 쓸 때까지 대기)한다: `sequential_writer.cpp:495-498, 372-429`.
- 늘림 선택지는 없다. `snapshot_mode`는 원형 버퍼(오래된 것을 덮음).

**②**
- 캐시 버림: topic별 `messages_dropped_per_topic_`, close/split 때 경고 로그(`message_cache.cpp:65, 124-147`) + `MESSAGES_LOST` 콜백(`sequential_writer.cpp:531-536, 859-867`).
- 저장소가 쓰기를 거절한 건: 콜백(`:593-621`). 누적 카운터 API는 `Writer`에서 못 찾았고 콜백을 등록해야 본다.
- **디스크 쓰기 실패**: MCAP `FileWriter::handleWrite`가 `fwrite` 반환값을 `assert`로만 본다(`writer.inl:56-62`). `NDEBUG` 빌드면 감지 · 계수가 안 된다. 배포된 `librosbag2_storage_mcap.so`에는 `__assert_fail`이 없어 그 경우다(`nm -D`).
- 파일 안: `bag_metadata.hpp`에 lost/drop 필드 없음.

**③ 있음** — `mcap_storage.cpp:366-391`(기본 `noChunkCRC=true`, 무압축).

**④ 없음** — `rosbag2_cpp`는 저장 · 읽기 API다.

**⑤ 있음** — `Reader::seek` · `set_filter`(`rosbag2_cpp/reader.hpp:186, 196`, `mcap_storage.cpp:824-841`). 채널은 topic. 쓰는 중인 파일을 보호하며 읽는 API는 못 찾았다(`active|snapshot` 관점; `take_snapshot`은 메모리 캐시를 파일로 내리는 것). 쓰는 중 읽기의 동작은 **미확인**.

**⑥**
- 요약이 없는 파일은 앞에서부터 다시 훑어 색인을 만든다: `mcap_storage.cpp:713`(`AllowFallbackScan`), `reader.inl:420-427, 515-588` — 잘린 레코드에서 `next()`가 false가 되어 그 앞까지로 성공 처리되는 코드다. `ros2 bag reindex`는 `metadata.yaml`을 다시 만든다(`reindexer.cpp:273-298`). 새 파일로 살려 내는 `recover` 명령은 rosbag2에 없다(`ros2bag/verb/` 목록: burst, convert, info, list, play, record, reindex). 실제 잘린 파일로 확인했다(「실행으로 확인한 것」). 메모리에 있던 chunk(기본 768 KiB)는 잃는다(문서: 저장부 README의 chunkSize).
- `fsync|fdatasync`: rosbag2 · mcap 헤더에서 0건, chunk마다 `flush`(`fflush`)뿐(`writer.inl:64-68, 967`). 우리 측정은 하네스가 100 ms `fdatasync`.

### 3.8 rosbag2 recorder (저장부와 다른 점만)
`rosbag2_transport/src/rosbag2_transport/`

**①** `ros2 bag record`의 기본 `--max-cache-size`는 100 MiB(`ros2bag/verb/record.py:212-213`) → 별도 소비 스레드(`cache/cache_consumer.cpp:64-78`), 넘으면 버림. 기록 호출은 구독 콜백 안의 `writer_->write`(`recorder.cpp:1647-1670`).

**②** 저장부에 더해:
- 전송 계층(QoS) 유실: `recorder.cpp:1756-1759`(RMW 지원에 의존, RMW별 동작 미확인).
- 총계 2종(recorder / transport)을 녹화 종료 때 경고 로그(`recorder.cpp:661-674`).
- ROS 토픽 `events/rosbag2_messages_lost`로 발행(`recorder_event_notifier_impl.hpp:51, 115`).
- topic별은 있으나 원인 분류는 recorder/transport 두 갈래. bag 안에는 남기지 않는다.

**④** 로그 구독 서버는 없다. 다만 입력이 ROS 토픽이므로 **실시간 구독은 ROS 2 자체가 준다**(로거 기능은 아님). `player`는 녹화분을 다시 발행한다. ROS 환경을 전제하면 dot-logger의 구독 서버가 갖는 차별성은 그만큼 작다.

## 4. 미확인 목록
- NanoLog: 잘린 파일에서 앞부분이 실제로 출력되는가.
- rosbag2: 쓰는 중인 파일을 읽을 때의 동작, 유실 콜백을 등록했을 때 디스크가 가득 찬 것이 통지되는가.
- rosbag2 recorder: RMW별 전송 계층 유실 통지.
- Quill: 문자열 · POD 외 인자 타입의 호출 경로 할당.
- 모든 로거: 「호출 경로에 할당 · 락 · 시스템 호출 없음」은 코드 읽기이며 실측(strace, 할당 계수)이 아니다.
