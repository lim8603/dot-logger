# TASK-062 S1 — 검색(조회 · 재생) · 압축 · 검사값 조사

**결론: 새 논문 알고리즘보다 「이미 파일에 있는 chunk 색인으로 열고, 검사는 읽는 chunk에서 하고, 전체 검사는 따로 부르는 것」이 가장 크다. MCAP 공식 reader · Prometheus · RocksDB가 모두 읽을 때 검사하는 쪽이다. 다만 「열리면 전부 검사됨」이라는 지금 보장이 바뀌므로 Human 결정이 필요하다. 압축 · 검사값에는 지금 넣을 만한 것이 없다.**

조사일 2026-12-25. 빌드 · 벤치는 하지 않았다. 「어림」은 S0 값과 코드에서 계산한 것이고 잰 값이 아니다. 논문의 배수는 저자 조건의 값이다.

## 후보표

| 순위 | 후보 | 우리 효과(어림) | 파일 형식 | 보장 | 비용 · 위험 |
|---|---|---|---|---|---|
| 1 | 색인/요약으로 열기 + 3단 검사 | 좁은 조회(열기 포함) 0.35 s → 따뜻한 캐시에서 수 ms대. 전체 조회는 총량 같음 | 그대로(실시각 · 채널만) | **바뀜 — Human** | 큼. 요약 파서, 지연 적재 Snapshot |
| 2 | 파일별 병렬 검사 | 열기 0.34 s → 4스레드 0.11~0.16 s | 그대로 | 그대로 | 중. 스레드 · 메모리, 로봇의 실시간 스레드와 경합 |
| 3 | 메모리 안 chunk 요약(zone map) | 열린 뒤 1 ms 범위 12 ms → 1 ms 안팎 | 그대로 | 그대로 | 작음 |
| 4 | 열기의 CRC 이중 계산 제거(`Hasher::combine`) | 열기 340 ms 중 10~30 ms(3~9%) | 그대로 | 그대로(같은 값을 확인) | 아주 작음 |
| 5 | 색인에 mono · level · 순번 범위를 저장(파일 안 사설 기록 또는 옆 파일) | 1의 효과를 mono · source · level 조회와 파일 간 중복 검사까지 넓힘 | **바뀜 — Human** | 1에 딸림 | 중. 옛 reader 호환, 낡은 옆 파일 |
| 6 | 더 빠른 CRC(crc-fast, Chorba) | 거의 없음 | 그대로 | 그대로 | MSRV 초과 |
| 7 | 센서 · 실수 전용 압축(ALP, Pco, Chimp, Elf) | 지금 구조에서는 적용 불가에 가까움 | **바뀜** | — | 큼 |

## 1. 색인/요약으로 열기 + 검사 나누기

### 다른 시스템의 실제 방식

| 시스템 | 열 때 | 읽을 때 | 전체 검사 | 원문(직접 확인) |
|---|---|---|---|---|
| MCAP Rust `IndexedReader`(0.26.0, 저장소 vendor 코드) | footer → summary, 시간 · topic으로 chunk를 고름 | chunk CRC를 **확인하지 않음**. 요약 CRC 확인 코드도 못 찾음 | 없음 | `vendor/mcap-0.26.0/src/sans_io/{indexed_reader,summary_reader}.rs` |
| MCAP Go | 같음 | 색인 반복자 파일에는 CRC 비교가 안 보임(부른 함수 안은 미확인) | — | [indexed_message_iterator.go](https://raw.githubusercontent.com/foxglove/mcap/main/go/mcap/indexed_message_iterator.go) |
| MCAP Python `SeekingReader` | footer → summary | `validate_crcs`를 켜면 chunk CRC(기본 꺼짐). data section CRC는 안 함 | `NonSeekingReader` | [reader.py](https://raw.githubusercontent.com/foxglove/mcap/main/python/mcap/mcap/reader.py) |
| Prometheus TSDB | chunk 파일은 크기 · magic · 버전만 | chunk를 꺼낼 때마다 CRC32 | — | [chunks.go](https://raw.githubusercontent.com/prometheus/prometheus/main/tsdb/chunks/chunks.go) |
| RocksDB | — | block을 읽을 때 checksum | 파일 전체 checksum은 backup · ingest 때 | [wiki](https://github.com/facebook/rocksdb/wiki/Full-File-Checksum-and-Checksum-Handoff) |
| Kafka | 정상 종료면 복구 생략, 아니면 recovery point 뒤 segment만. 색인은 모두 sanity check | consumer `check.crcs`(기본 켬) | — | [LogLoader.java](https://raw.githubusercontent.com/apache/kafka/trunk/storage/src/main/java/org/apache/kafka/storage/internals/log/LogLoader.java), [consumer 설정](https://docs.confluent.io/platform/current/installation/configuration/consumer-configs.html) |
| ZFS | — | — | 따로 돌리는 scrub | [zpool-scrub](https://openzfs.github.io/openzfs-docs/man/master/8/zpool-scrub.8.html) |

MCAP 형식은 CRC 값 0을 「확인하지 않음/없음」으로 정할 뿐, reader에게 검증을 요구하거나 면제한다는 문장은 없었다([spec](https://mcap.dev/spec)).

### 우리에게 맞춘 모양(제안)

- **열 때:** magic, footer, 요약 CRC, chunk index의 범위 검사(파일 안, 겹침 없음). 손실 보고는 `message_index_offsets`에 loss 채널이 있는 chunk만 읽어 **지금처럼 모두** 낸다(loss는 기록과 chunk를 섞지 않는다).
- **chunk를 읽을 때:** chunk CRC, 기록 · 메타 짝, chunk 안 생산자 순번. 통과하기 전에는 그 chunk의 기록을 주지 않는다.
- **따로 부르는 `verify`:** 지금의 전체 검사(data section CRC, 등록, 파일 간 순번 중복).
- **드러내기:** 「검사한 chunk n / 전체 m」을 API가 말한다. 읽지 않은 부분을 정상으로 보이게 하지 않는다.
- **요약이 없는 파일**(기록 중, 비정상 종료): 지금처럼 전체 scan. 기록 중 파일은 writer가 이미 만드는 메모리 색인(`ChunkIndexEntry`: chunk · 채널별 mono/real 최소 · 최대, `FinishedFile::index()`)을 연결할 수 있는지 먼저 본다. 지금 조회 경로는 이것을 쓰지 않는다.

### 제약 · 위험

- 파일에 이미 있는 것: chunk별 시간 범위(**log_time = real_ns**), 채널별 message index, chunk CRC. **mono · source 시각과 level은 없다** → 그 조건은 후보 5 없이는 chunk를 못 거른다. 실시각이 뒤로 가도 chunk의 최소 · 최대는 유효하지만, 음수 `real_ns`는 `as u64`에서 감겨 처리 규칙이 필요하다.
- vendor `mcap`의 요약 · 색인 reader는 손상 파일에서 panic · 과할당할 수 있어 쓰지 않기로 되어 있다(VENDORED.md, RV-180). 크기 한계를 지키는 자체 파서가 필요하다.
- 손상이 「열기 실패」가 아니라 **페이지 도중의 오류**로 나타난다. 앞 페이지는 이미 호출자에게 갔다. 이것이 Human이 정할 핵심이다.
- 시간 범위가 겹치는 chunk는 병합하며 읽어야 한다(MCAP reader도 겹치면 여러 chunk를 함께 들고 있는다).
- 효과 어림: 618 MB는 chunk 약 6,400개, chunk index 약 100 B씩이라 요약 합계 0.6~0.8 MB. 1 ms 범위는 chunk 1~2개만 읽는다. SSD 첫 읽기는 파일 100개의 작은 읽기라 수십 ms로 본다. S0의 16 GiB 어림(10~15 s)은 요약 수십 MB 이하의 읽기로 바뀐다. 전체를 넘기면 검사 비용(210 ns/건)이 열기에서 페이지로 옮겨 갈 뿐이다.

## 2. 파일별 병렬 검사

- `Snapshot::build`는 파일을 하나씩 검사한다. 파일 사이에 의존하는 것은 마지막의 순번 중복 비교뿐이라 파일 단위로 나눌 수 있다.
- 보장 · 형식 그대로. 열기 시간의 70~90%가 CPU라고 **가정**하면 4스레드에서 0.11~0.16 s.
- 비용: 스레드마다 `max_record_bytes` 버퍼, 예산(`QueryBudget`) 계산 변경, `R: Send`. 스레드 수는 호출자가 정하고 기본 1이 안전하다(로봇에서 실시간 스레드와 경합).
- 논문에서 온 것이 아니라 일반적인 방법이다(외부 원문 미확인).

## 3. 메모리 안 chunk 요약(zone map / sparse index)

- 검사 scan 때 chunk마다 시간 최소 · 최대, 채널 bitmap, 최고 level, 첫 row를 적고, `start`/`page`가 row 전체를 훑는 대신 맞는 chunk만 본다. 지금 1 ms 범위 12 ms 중 기록 읽기는 1,000 × 0.86 µs ≈ 0.9 ms이고 나머지 대부분이 1.64M row 훑기 · 정렬로 보인다(어림).
- 같은 방식: [Parquet page index](https://parquet.apache.org/docs/file-format/pageindex/)(page별 최소 · 최대), [ClickHouse skip index](https://clickhouse.com/docs/optimize/skipping-indexes)(minmax · set), [Snowflake pruning](https://arxiv.org/abs/2504.11540)(SIGMOD '25, 초록만. 저자 플랫폼에서 min/max로 micro-partition 99.4% 건너뜀).
- 채널 수가 적어 bloom이 필요 없고 정확한 bitmap이면 된다. 후보 1을 하면 그 안에 들어간다.

## 4. 열기의 CRC 이중 계산

- `query/mod.rs`의 `scan`은 `validation.chunk`에서 chunk 본문 CRC를 계산한 뒤, data section CRC를 위해 **같은 본문을 다시** 계산한다. writer 쪽은 2026-11-11에 같은 중복을 이미 없앴다(vendor 패치).
- chunk 머리(40 B)만 계산하고 확인된 chunk CRC를 `crc32fast::Hasher::combine`으로 합치면 두 검사가 그대로 남는다. `recovery.rs`의 같은 경로(492행 부근)도 해당하는지 본다.
- 어림: 618 MB ÷ 20~60 GB/s = 10~30 ms. 열기 시간의 내역(읽기 · CRC · 해석 · 중복 검사)은 S0에 없으므로 먼저 표본을 뜬다.

## 5. 색인에 mono · level · 순번 범위 저장 (Human 결정)

- 방법 둘: (a) MCAP 사설 opcode(0x80–0xFF, [spec](https://mcap.dev/spec)) 또는 Metadata 기록으로 파일 안에 (b) 옆 파일(Kafka의 `.index`처럼 확인 실패 시 다시 만듦, 위 LogLoader).
- (a)를 데이터 영역에 두면 옛 버전이 거절한다(모르는 Metadata · opcode는 손상 처리, `recovery.rs`의 `metadata`와 `scan`의 `_` 가지). 요약 영역(DataEnd 뒤)은 지금 조회 scan이 읽지 않아 호환 여지가 있지만, `mcap` writer의 `write_private_record`는 데이터 영역에 쓰므로 vendor 패치가 필요하다(recovery · CLI 경로의 호환은 미확인). (b)는 MCAP 그대로지만 보존(retention) · 용량 계산에 새 파일이 들어온다.
- 파일마다 생산자별 (첫, 끝) 순번을 두면 구간이 겹치지 않는 파일끼리는 읽지 않고 중복 없음을 말할 수 있다(겹치면 지금 검사). writer는 이미 `first`/`last`를 갖고 있다. 다만 저장된 요약을 믿는 것이라 `verify`와 보장 수준이 다르다. Kafka도 producer 상태를 snapshot에서 되살린다([ProducerStateManager](https://raw.githubusercontent.com/apache/kafka/trunk/storage/src/main/java/org/apache/kafka/storage/internals/log/ProducerStateManager.java), snapshot 언급만 확인).

## 6. 검사값

- **MCAP은 CRC32(IEEE)를 요구해 CRC32C · xxHash로 바꿀 수 없다.**
- 이 PC에서는 `crc32fast` 1.5.3이 이미 VPCLMULQDQ(AVX-512) 경로를 쓴다(S0 `profiles.txt`의 `calculate_avx512`). build.rs가 rustc 1.89 이상에서만 켜므로 **MSRV 1.85 빌드는 SSE PCLMULQDQ**로 내려간다. aarch64는 CRC32 명령을 쓴다.
- 파일 스레드 표본에서 CRC는 1~2% 이하라 줄여도 기록당 10 ns 안팎이다.

| 것 | 저자 값 | 라이선스 · 최신 · MSRV | 판단 |
|---|---|---|---|
| [crc-fast](https://github.com/awesomized/crc-fast-rust) | CRC-32/ISO-HDLC 1 MiB: Sapphire Rapids 약 88 GiB/s, Genoa 55, Graviton2 17. `crc32fast`와의 비교표는 없음 | MIT/Apache, 1.10.0, MSRV 1.89(crates.io) | 버림: MSRV 초과, 이득 작음. ARM 대상에서 CRC가 병목으로 잡히면 다시 |
| [Chorba](https://arxiv.org/abs/2412.16398) (arXiv 2024, 초록만) | 표 · clmul 없이 처리량 100% 증가, 하드웨어 경로 5~20% 개선 주장 | 코드 미확인 | 버림: 저자 주장만, 직접 구현 필요 |

## 7. 압축 · 압축한 채 찾기

**막는 것 셋**(논문 성능과 무관):
1. 본문은 앱이 주는 불투명 바이트다. 실수 전용 codec은 필드 배치를 알아야 한다(API 추가).
2. chunk 88 KB ≈ 256건이라 필드당 값이 256개다. ALP는 1,024개 벡터 단위이고, Pco는 chunk당 10,000개 이상을 권한다([README](https://github.com/pcodec/pcodec)).
3. MCAP의 압축은 chunk 단위이고 알려진 이름은 `zstd` · `lz4` · 없음이다. 다른 codec은 표준 reader가 못 읽는다.

| 것 | 저자 값(조건) | Rust 구현 · MSRV(crates.io 최신) |
|---|---|---|
| [ALP](https://ir.cwi.nl/pub/33334/33334.pdf) (SIGMOD '24, 본문 일부) | 1,024값 벡터, Ice Lake 등. 비율이 Gorilla · Chimp류보다 24~49% 좋고 평균은 zstd가 조금 앞섬(시계열은 ALP). 속도는 1~2자릿수 빠르다는 주장 | [spiraldb/alp](https://github.com/spiraldb/alp) Apache-2.0, 0.0.6, **1.91**. `vortex-alp` **1.95**. [C++](https://github.com/cwida/ALP) MIT |
| [Pco](https://arxiv.org/abs/2502.06112) (arXiv 2025, 초록만) | 실데이터 열 6개에서 다른 수치 codec보다 비율 29~94% 높음 | `pco` 1.1.0 Apache-2.0, **1.87** |
| [Chimp](https://www.vldb.org/pvldb/vol15/p3058-liakos.pdf) (VLDB '22, 초록 · 앞부분) | 기존 스트리밍 방식의 약 50% 공간 | 널리 쓰는 crate 미확인 |
| [Elf](https://www.vldb.org/pvldb/vol16/p1763-li.pdf) (VLDB '23, 본문 일부) | 22개 데이터, 비율이 Chimp128보다 평균 12.4% 좋음. ALP 저자 측정에선 ALP가 부호화 약 47배, 복호 약 215배 빠름 | 널리 쓰는 crate 미확인 |
| FastLanes | ALP의 바탕(원문 따로 안 읽음) | `fastlanes` 0.8.3 Apache-2.0, **1.91** |

- **효과 어림: S0의 파일 스레드 451 ns/건에서 압축은 줄일 것이 커널 쓰기 · 복사 쪽뿐이다.** 실시간 기록 중 압축은 CPU가 늘어난다. 쓸모가 있다면 「닫힌 파일을 나중에 다시 압축」하는 별도 도구인데, 형식 결정과 실제 로봇 데이터 측정이 먼저다.
- 표준 형식 안에서 남은 시험거리는 S0에서 안 잰 `lz4` 하나다(효과 미확인).
- **압축한 채 찾기:** dot-logger의 조회 조건은 시간 · 채널 · level이고 본문을 찾지 않는다. 지금 요구(FR-010)에서는 대상이 없다.

## 버린 것과 이유

| 버린 것 | 이유 |
|---|---|
| [CLP](https://www.usenix.org/conference/osdi21/presentation/rodrigues)(OSDI '21, [코드](https://github.com/y-scope/clp) Apache-2.0), [μSlope](https://www.usenix.org/conference/osdi24/presentation/wang-rui)(OSDI '24), LogGrep(EuroSys '23, 원문 안 엶) | 글 · JSON 로그의 압축 · 검색. 우리 본문은 불투명 이진이고 본문 검색이 없다 |
| [FSST](https://www.vldb.org/pvldb/vol13/p2649-boncz.pdf)(VLDB '20, 초록) | 짧은 문자열용. 같은 이유(`fsst-rs` MSRV 1.86) |
| Loki [bloom filter](https://grafana.com/docs/loki/latest/operations/bloom-filters/) | 고유 ID 찾기용. 실험 기능이고 월 75 TB 초과 규모를 겨냥. 우리 조건은 종류가 적다 |
| [Ribbon](https://arxiv.org/abs/2103.02515), [binary fuse](https://arxiv.org/abs/2201.01174) filter(초록) | 같은 이유. 채널 · level은 bitmap이 정확하고 더 작다 |
| [OpenZL](https://github.com/facebook/openzl) | BSD, C/C++, 공식 Rust binding 안 보임, API · 형식 변동 중. MCAP 표준 압축이 아님 |
| [TDT](https://arxiv.org/abs/2506.18062) byte 재배열(arXiv 2025, 초록. zstd 대비 비율 1.16배 주장) | 필드 형식을 알아야 하고, 표준 reader가 읽지 못하는 chunk가 된다 |
| [Cloudini](https://github.com/facontidavide/cloudini) | 점구름 전용, 실수 좌표는 손실 압축. 로거가 아니라 앱이 본문을 만들 때 쓸 것 |

## 미확인

- 열기 210 ns/건의 내역(표본 없음). 후보 2 · 4의 어림은 여기에 달렸다.
- 1 ms 조회 12 ms의 내역(row 훑기라는 것은 코드 읽기에서 나온 추정).
- 후보 1의 요약 크기 · 읽기 시간, SSD 첫 읽기, 본문이 큰 기록과 여러 파일이 섞이는 조회.
- mcap Go의 chunk CRC(부른 함수 안), 다른 MCAP 도구(C++ reader, Foxglove)의 검증 방식.
- Chimp · Elf의 유지되는 Rust 구현, 각 crate의 옛 버전이 MSRV 1.85를 만족하는지, ARM 대상에서의 CRC 비중.
- 실제 로봇 데이터의 압축률(S0은 흉내 데이터).
- [FCBench](https://arxiv.org/abs/2312.10301)(실수 압축 13종 비교)는 초록만 봐서 결론에 쓰지 않았다.
