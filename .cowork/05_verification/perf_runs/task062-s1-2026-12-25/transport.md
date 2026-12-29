# TASK-062 S1 — 전송 분야 후보 조사 (2026-12-25)

## 결론

**전송에서 먼저 할 일은 새 기법(복사 없는 송신, io_uring, QUIC, 공유 메모리)이 아니라 「소켓 쓰기 횟수」를 줄이는 것이다.**
h2 0.4.20은 256 B 이상 DATA frame을 쓰기 한 번에 하나씩만 내보낸다(코드 확인). 게다가 4 KiB 기록에서는 16 KiB frame을 넘친 수백 바이트가 따로 한 번 더 나가는 것으로 보인다(**코드 계산, 안 잼**). 뒤의 것은 우리 코드만으로 고칠 수 있다.

## 후보표

「어림」은 S0 값(1회 3 s, 루프백, 구독자 1)에서 계산한 상한이나 가정값이다. 잰 효과가 아니다.

| 순위 | 후보 | 어림 효과 (4 KiB 기록 기준) | 프로토콜 | MSRV · OS | 비용 · 위험 |
|---|---|---|---|---|---|
| 1 | Subscribe 조각을 16 KiB 경계에 맞춰 다시 자르기 | 쓰기 0.5 → 0.26회/기록. 서버 스레드 4.3 µs 중 0.2~0.7 µs | 그대로 | 1.85 · 3 OS | 작음. 메모리 예약 상한과 ACK 읽기 간격 확인 |
| 2 | h2가 여러 DATA frame을 writev 한 번에 쓰기 (h2 PR #903) | 대상은 소켓 쓰기 약 2.5 µs. 실제 몫은 모름 | 그대로 | h2 MSRV 영향 미확인 · 3 OS | upstream 미병합. fork하면 유지 부담 |
| 3 | 네트워크 복사 버퍼 재사용 + 서버에서 `Bytes` 공유 | 네트워크 스레드 1.6 µs 중 최대 0.4 µs, 서버 약 0.1 µs | 그대로 | 1.85 · 3 OS | 중간. 예산 계산·공개 `Chunk` 타입 주의 |
| 4 | 같은 PC용 Unix 도메인 소켓 | 모름(TCP/IP 처리 생략, 복사는 남음) | 메시지는 그대로, 접속 방식 추가(Human) | Linux · macOS만 | 중간. 인증의 peer 주소 처리 변경 |
| 5 | ACK를 unary RPC 대신 스트림 · 누적 ACK로 | 서버 스레드의 ACK 몫 약 7~10%(표본에서 대략) | **바뀜(Human)** | 1.85 · 3 OS | 중간~큼. 유실 계수 의미 재검토 |
| 보류 | 수신 창 자동 조절 | CPU 효과 없음. 유실에만 해당 | 도중에 바꾸려면 바뀜 | — | 아래 ③ |
| 보류 | 공유 메모리 | 모름 | 새 프로토콜(Human) | 아래 ④ | 큼 |

S0 값: 서버 스레드 4.3 µs × 58% ≈ 소켓 쓰기 2.5 µs, 네트워크 스레드 1.6 µs × 25% ≈ 복사 0.4 µs, × 10% ≈ 검사값 0.16 µs.
**58%는 4 KiB 표본에서만 쟀다.** 보고서의 「256 B에 약 1 µs」는 그 비율을 옮겨 곱한 값이다.

## 후보별 근거

### 1. 16 KiB 경계 맞춤 (우리 코드에서 나온 것, 논문 아님)

코드에서 확인한 것:
- `join_limit` = min(32 KiB, (`message_bytes` − 1024) / 2). 기본 `message_bytes` 32 KiB면 **15,872 B**.
- tonic 0.13.1은 버퍼가 그 값을 **넘은 뒤에** 조각을 낸다(`codec/encode.rs`). 조각 = 15,872 + 최대 frame 하나.
- 클라이언트(tonic 0.13.1 → hyper 1.12)가 알리는 최대 frame 크기는 16,384 B다.
- h2 0.4.20 `framed_write.rs`: DATA frame이 대기 중이면 다음 frame을 받지 않는다 → frame마다 쓰기 1회.

계산(안 잼): 4 KiB 기록 frame은 약 4.2 KB → 4개를 모은 약 16.8 KB 조각 → 16,384 B 쓰기 + **약 400 B 쓰기**. `TCP_NODELAY`라 작은 쪽도 바로 나간다.
- 256 B 기록은 조각이 약 16.2 KB 이하라 해당 없음. 약 512 B보다 큰 frame에서 생긴다.
- 64 KiB 기록은 31 KiB chunk가 2회 쓰기로 갈려 기록당 약 5회 → 이득 작음.

방법: 이미 조각마다 복사하는 `CopyData`(server.rs)에서 16 KiB 단위로 다시 자른다. 남은 꼬리는 다음 조각과 합치고, 스트림이 `Pending`이면 바로 낸다(기다리지 않음). 복사 횟수는 늘지 않는다.
어림: 줄어드는 쓰기 0.24회/기록 × 쓰기 한 번의 고정 비용 1~3 µs(**가정, 안 잼**) = 0.2~0.7 µs.
**S3의 첫 일:** 고치기 전에 쓰기 횟수와 크기 분포를 세어 계산이 맞는지 확인한다.

### 2. h2의 frame 여러 개 한 번에 쓰기

- [h2 issue #902](https://github.com/hyperium/h2/issues/902) · [PR #903](https://github.com/hyperium/h2/pull/903) — 2026-05 시작, **열림(미병합)**. 2026-12-15 관리자가 rebase와 제어 frame 지연 처리를 요청했고 이런 최적화는 환영한다고 했다. h2 0.4.21(2026-11-24)까지의 [CHANGELOG](https://github.com/hyperium/h2/blob/master/CHANGELOG.md)에 없음.
- 작성자 조건(Linux 6.6, arm64, h2 직접, TCP_NODELAY): 4 KiB 0.97 → 1.14 GB/s, 64 KiB 3.54 → 6.19 GB/s.
- issue의 다른 사용자(hyper 1.12, x86, 루프백, `current_thread` — 우리와 가장 비슷): 4 KiB 응답의 writev 1.00 → 0.11회/요청, 서버 CPU 6.25 → 4.92 µs. 1 MiB는 64 → 16.1회. **13 B 응답은 더 느려졌다**(3.62 → 4.37 µs).
- 코드: h2(MIT) fork. 마지막 활동 2026-12.
- 우리에게: 본문이 64 KiB마다 양보하므로 그 사이 쌓인 frame이 합쳐질 수 있다(추정). 그러면 4 KiB에서 쓰기 0.5 → 0.06회/기록 수준(계산). 바이트당 커널 비용은 남는다. 1번과 효과가 겹치므로 **합산하지 말 것**.
- 위험: 한 번에 쓰는 양이 커지면 ACK 읽기가 늦어질 수 있다(TASK-060 S2에서 겪은 증상) → Gap 재측정 필수. 저장소 밖 사본에서 `[patch]`로 재 보고, 반영은 upstream 병합을 기다리는 것을 권고.
- 참고: gRPC-Go도 DATA frame마다 flush하던 것을 묶어 고쳤다([gRPC 블로그](https://grpc.io/blog/grpc-go-perf-improvements/), 옛 글).

### 3. 복사와 할당 줄이기

지금 기록 하나의 사용자 공간 복사(코드 확인): 네트워크 링 → hub `Chunk::single`의 `to_vec`(기록마다 malloc) → 서버 `next_with`의 `to_vec` → prost 인코딩 → `CopyData` 복사 → 커널.
- 네트워크 스레드 표본에서 `types.rs:252 ← sysmalloc` 12.8%. 한 스레드에서 할당하고 다른 스레드(ACK)에서 해제하는 구조다. 표본 218개라 순위만 본다.
- 할 일: ① hub 안의 고정 버퍼 풀 ② 내부 보관형을 `Bytes`로 해 서버의 `to_vec` 제거([`Bytes::from_owner`](https://docs.rs/bytes/latest/bytes/struct.Bytes.html#method.from_owner)로 풀에 반납) ③ 구독자가 여럿이면 참조 계수로 공유(S0는 구독자 1이라 이 이득은 안 보인다).
- prost 인코딩까지 없애려고 본문을 별도 조각으로 내면 h2에서 쓰기가 늘어난다. 2번 없이는 하지 않는다.
- [Cornflakes (SOSP'23)](https://www.microsoft.com/en-us/research/wp-content/uploads/2023/09/cornflakes-sosp23.pdf)(본문 일부 읽음): NIC scatter-gather는 필드가 **512 B 이상일 때만** 복사보다 이득(Mellanox · Intel, 자체 네트워크 스택). 커널 TCP + h2인 우리에게 옮길 수 없고, 「작은 것은 복사가 낫다」만 참고. 코드 github.com/deeptir18/cornflakes(논문에 적힌 주소, 라이선스·갱신 미확인).
- `bytes`는 이미 의존성(MIT). 새 의존성 없음.

### 4. Unix 도메인 소켓 (같은 PC)

- tonic 0.13.1이 지원한다([UDS 예제](https://raw.githubusercontent.com/hyperium/tonic/v0.13.1/examples/src/uds/server.rs), `cfg(unix)`). 새 의존성 없음. Windows는 TCP 유지.
- 지금 `Security::check`는 `remote_addr()`가 없으면 거절한다. peer 식별과 익명 읽기 규칙을 다시 정해야 한다.
- 근거가 약하다. [Go 측정 글(2019, 하드웨어 미기재)](https://eli.thegreenplace.net/2019/unix-domain-sockets-in-go/): 128 B 왕복 TCP 3.6 µs, UDS 2.3 µs. 64 KiB 묶음에서는 TCP가 빨랐다. 우리 효과는 **재 봐야 안다**.

### 5. ACK 방식

- 지금: 묶음 ACK를 unary RPC로 보낸다(TASK-060에서 묶음·회수 개선 완료). 서버 표본에서 RPC 처리 7%, `ack_batch` 3.4%(겹칠 수 있음).
- 참고 설계: [QUIC ACK frequency 초안](https://datatracker.ietf.org/doc/draft-ietf-quic-ack-frequency/)(받는 쪽에 ACK 빈도를 요청. **만료된 초안**, 초록만 확인).
- 프로토콜 변경이라 Human 결정. 1·2 뒤에 ACK 몫을 다시 재고 판단.

## 질문 ③ 수신 창 · ACK를 지연·속도에 맞추기

- [gRPC BDP 추정](https://grpc.io/blog/grpc-go-perf-improvements/): ping으로 대역폭×지연을 재 창을 2배 BDP로 키움(상한 4 MB). [Netty PR #18470](https://github.com/netty/netty/pull/18470)(2026-12-17 닫힘, #18468로 대체): 100 ms 지연·100 Mbit/s에서 HTTP/2 업로드가 기본 64 KiB 창 3.2 → 자동 조절 약 89 Mbit/s(Apache-2.0).
- 이들은 **긴 지연**용이다. 우리 HTTP/2 창(클라이언트 기본 2 MiB/5 MiB)은 루프백·LAN에서 좁지 않다. 좁은 것은 앱의 **기록 수** 창이고, 필요한 크기를 정하는 것은 RTT가 아니라 1~4 ms(Windows 루프백 약 20 ms) 멈춤이다(TASK-060 S2b). BDP 식을 그대로 쓰면 창이 너무 작게 나온다.
- 자동화한다면 「초당 건수 × 견딜 멈춤 시간」, 상한은 설정값. 지금 프로토콜은 구독할 때만 창을 정하므로 도중 조절은 프로토콜 변경이다. **권고: 보류.**

## 질문 ④ 공유 메모리 · QUIC

| 대상 | 사실 | 판정 |
|---|---|---|
| [iceoryx2](https://crates.io/api/v1/crates/iceoryx2) 0.11.0 | MIT/Apache-2.0, 2026-12-23 갱신, **MSRV 1.89**. [README](https://raw.githubusercontent.com/eclipse-iceoryx/iceoryx2/main/README.md): 세 OS 모두 Tier 2, 성능은 그림뿐 | MSRV 1.85 초과 — 지금 불가 |
| [zenoh-shm](https://crates.io/api/v1/crates/zenoh-shm) 1.10.2 | EPL-2.0 OR Apache-2.0, MSRV 1.75, 2026-10-28 | 다른 미들웨어를 들이는 일. 전송 계층만 바꾸는 후보가 아님 |
| [Agnocast](https://arxiv.org/html/2506.16882v1) (2025) | Linux 커널 모듈, ROS 2 C++. Xeon E-2278GE에서 Autoware LiDAR 전처리 평균 64.5 → 54.5 ms. [코드](https://github.com/sykwer/agnocast)(라이선스·갱신 미확인) | 우리 제약(3 OS, Rust)에 안 맞음 |
| 자체 mmap 링 | 복사와 커널 호출을 없앨 수 있음 | 프로토콜·인증·유실 계수·죽은 구독자 처리를 새로 만듦. 4번을 재 보고 그래도 모자랄 때 Human 결정 |

QUIC: [QUIC is not Quick Enough (WWW'24)](https://arxiv.org/html/2310.09423v2) — 1 Gbps 유선, Ubuntu 18.04, Chrome 등에서 HTTP/2보다 최대 45.2% 느림. 가벼운 클라이언트는 약 600 Mbps 아래에서는 차이 없음. 원인은 받는 쪽 CPU(패킷 수, 사용자 공간 ACK). 우리 전송량(733~894 MB/s)은 그 위이고 프로토콜·스택 교체다. **버림.** 최신 QUIC 구현(GSO/GRO 사용)은 다를 수 있다.

## 질문 ⑤ 실제 네트워크(1 · 2.5 · 10 GbE)

아래는 선 속도를 frame 크기로 나눈 계산이다. 실제 NIC의 서버 CPU는 루프백과 다르며 **안 쟀다**.

| 링크 | 4 KiB | 256 B(frame 약 370 B) |
|---|---|---|
| 1 GbE (125 MB/s) | 약 3만 건/s. CPU 여유 큼(루프백 값이면 13%) | 약 33만 건/s. 루프백 43만 건/s보다 낮아 **링크가 한계** |
| 2.5 GbE | 약 7만 건/s. CPU 약 30% | CPU가 먼저 |
| 10 GbE | 약 29만 건/s. 루프백 18만 건/s를 넘어 **CPU가 한계** | CPU가 먼저 |

- 1 GbE의 작은 기록은 CPU보다 frame 머리(본문 256 B에 약 45% 추가)가 문제다. 줄이려면 프로토콜 변경.
- 1~3번은 실제 NIC에서도 유효하다(쓰기 횟수 · 복사). 4번과 공유 메모리는 같은 PC 전용이다.
- **루프백이 아닌 주소는 TLS가 필수다**(`ServerConfig::validate`). 실제 네트워크 경로에는 rustls 암호화·복사가 더 있고 S0에 없다. 1번의 쓰기 경계도 TLS record에서는 달라질 수 있다.

## 버린 것과 이유

- **MSG_ZEROCOPY** — [커널 문서](https://docs.kernel.org/networking/msg_zerocopy.html): 약 10 KB 이상 쓰기에서만 보통 효과, **루프백은 어차피 복사**(지연 복사라 더 비쌀 수 있음). 또 tokio `AsyncWrite`는 쓰기가 돌아오면 버퍼를 재사용하므로, 완료 통지까지 붙잡으려면 h2를 고쳐야 한다(코드 구조에서 판단).
- **io_uring 송신 · zero-copy 송신** — [Jasny 외, arXiv 2512.04859](https://arxiv.org/html/2512.04859v2): 400 Gbit/s ConnectX-7 6대에서 zero-copy는 약 1 KiB 아래면 손해, 큰 메시지는 등록 버퍼와 함께 바이트당 cycle 최대 3.5배 감소. [코드](https://github.com/mjasny/vldb26-iouring)는 라이선스 표시 없음(가져오지 않음). 우리는 Linux 전용 런타임 교체(tonic/hyper 아래)가 필요하고, 구독자 1의 쓰기 횟수는 1·2번으로 먼저 줄인다. 루프백의 io_uring zero-copy도 복사될 것으로 추정(미확인).
- **GSO · BIG TCP** — 루프백 TCP는 큰 조각을 이미 받는다. 문제는 앱이 16 KiB 이하씩 쓰는 것이다. BIG TCP는 관리자 설정이 필요하다.
- **클라이언트 최대 frame 크기 키우기** — tonic [0.14의 `Endpoint::max_frame_size`](https://docs.rs/tonic/latest/tonic/transport/channel/struct.Endpoint.html)로 가능하나 [tonic 0.14는 MSRV 1.88](https://crates.io/api/v1/crates/tonic/0.14.6). 0.13.1에는 없다. MSRV를 올리는 때 다시 본다(그때 `join_limit`도 함께 키워야 함).
- **검사값 교체** — 표본에 `crc32fast`의 AVX-512 경로가 이미 보인다. 최대치 0.16 µs/4 KiB. [crc32fast](https://docs.rs/crate/crc32fast/latest)의 넓은 벡터 경로는 rustc 1.89 이상에서만 켜지므로 1.85 빌드는 더 느릴 수 있다(안 잼). 알고리즘 변경은 프로토콜 변경.
- **[zIO (OSDI'22)](https://www.usenix.org/conference/osdi22/presentation/stamler)**(초록만) — 페이지 매핑으로 복사를 없앰(Redis 등 최대 1.8배). RT 로거에 page fault를 들이는 방식.
- **`ledger` 락 줄이기 · 서버 2스레드 · 양보 간격** — TASK-060에서 이미 시험(되풀이하지 않음).
- **배경**: [Cai 외, SIGCOMM'21](https://cs.cornell.edu/%7Eragarwal/pubs/network-stack.pdf)(일부만 읽음) — 100 Gbps에서 긴 흐름은 데이터 복사가 지배, 작은 RPC는 프로토콜 처리·스케줄링이 크다. 우리에게 바로 옮길 값은 없다.

## 미확인

- 4 KiB의 작은 꼬리 쓰기: 코드 계산이며 실제 쓰기 크기를 세지 않았다.
- 쓰기 한 번의 고정 비용과 바이트당 비용: 안 쟀다. 모든 µs 효과 어림의 가장 큰 불확실성.
- 64 KiB · 256 B의 서버 스레드 안 비중: 4 KiB 표본만 있다. S0 송신은 1회 3 s.
- TLS 경로와 실제 NIC의 CPU.
- h2 PR #903의 수치는 작성자·댓글 작성자가 잰 값이고 재현하지 않았다.
- Copier(SOSP'25, 커널 비동기 복사)는 검색 요약만 보고 원문을 열지 못해 후보에서 뺐다(OS 수정이 필요해 영향 낮음).
- 웹 원문은 대부분 요약 도구를 거쳐 읽었다. S2에서 고른 것은 수치를 원문에서 다시 확인할 것.
- 이 조사에서 빌드·시험·벤치는 하지 않았고 저장소 파일은 고치지 않았다.
