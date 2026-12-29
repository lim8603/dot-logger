# Release Note

> 릴리즈 노트 — 각 릴리즈의 변경 사항, 신규 기능, 버그 수정, 알려진 이슈를 기록한다

---

## 문서 정보

| 항목 | 내용 |
| --- | --- |
| 프로젝트 | dot-logger |
| 버전 | 0.3.0 (미리보기). 이전 0.2.0 (미리보기), 0.1.1 (패치 미리보기), 0.1.0 (첫 릴리즈, 미리보기) |
| 릴리즈 일자 | 0.3.0: 2026-12-30([TASK-071](../04_implementation/tasks/TASK-071.md)). 0.2.0: 2026-12-25([TASK-059](../04_implementation/tasks/TASK-059.md), TASK-060 · 061 뒤). 0.1.1: 2026-11-28 — 주석 태그 `v0.1.1`(`ed2b66a`), GitHub pre-release([TASK-041](../04_implementation/tasks/TASK-041.md), Human 「CI 통과하면 진행해」, EV-136). 0.1.0: 2026-11-22 — 주석 태그 `v0.1.0`, GitHub pre-release([TASK-037](../04_implementation/tasks/TASK-037.md), Human 「CI 통과하면 진행해」) |
| 상태 | 0.3.0 공개. 외부 공개본은 저장소의 `CHANGELOG.md`(영어, FR 번호 없음) |

---

## 작성 기준

- 실제 배포된 변경을 기준으로 짧게 적는다. 내부 작업 메모는 옮기지 않는다.
- 내용이 없으면 `없음`으로 적는다.
- 사용자 영향, 운영 영향, Breaking Change, 후속 조치를 드러낸다.

---

## 버전·호환 정책

2026-11-21 Human 결정(1 A·2 권장대로·3 미리보기·4 TASK-026 뒤·5 권장대로). 계획 단계와 조건은 [MS-010](../04_implementation/milestones/MS-010.md)에 있다.

- **버전 규칙:** SemVer. 1.0 전까지 워크스페이스의 공개 crate(`dot-logger`·`-client`·`-cli`·`-viewer`, 그리고 vendor 별칭 crate)는 같은 버전(`workspace.package.version`)을 쓴다. 0.x에서 호환이 깨지는 변경은 minor(0.1 → 0.2), 그 밖은 patch.
- **형식·프로토콜 버전은 crate 버전과 따로 둔다:** 파일 `dot-logger/standard/2`·manifest v2·손실 보고 v2, 원격 gRPC `PROTOCOL_MAJOR`, viewer WebSocket v1·대시보드 v1. 형식이 바뀌면 형식 버전과 crate minor를 함께 올리고, 각 릴리즈에 호환표를 적는다.
- **MSRV:** 현재 1.85. 올리면 minor로 취급한다.
- **배포 형태:** 1.0 전 릴리즈는 GitHub의 미리보기(pre-release)와 주석 태그(`v0.1.0`·`v0.1.1`·`v0.2.0`·`v0.3.0`)로 내고, 사용자는 git `tag = "v0.3.0"`처럼 의존한다. 버전 문자열은 위 규칙(MAJOR.MINOR.PATCH)대로 붙이고 사전 릴리즈 꼬리표(`-alpha.N` 등)는 쓰지 않는다. 버전 이름은 Human이 정한다(2026-12-21). crates.io 게시는 TASK-026 뒤. 1.0은 Gate 5 Pass 뒤.
- **저장소 안 변경 기록:** 공개용 `CHANGELOG.md`(영어)를 두고, 이 문서는 한국어 작업 문서로 유지한다.

---

## 릴리즈 이력

### v0.3.0 — 2026-12-30 (미리보기)

- **공개:** 2026-12-30 주석 태그 `v0.3.0`(main `2c9afc82`)과 [GitHub pre-release](https://github.com/lim8603/dot-logger/releases/tag/v0.3.0). 근거 [EV-198](../05_verification/verification_evidence.md#ev-198).

#### 핵심 요약

- 기록에 드는 CPU를 줄이고, 여러 스레드가 쓴 파일을 빠르게 읽는다. 파일만 쓰는 로거는 작성자의 큐에서 바로 파일로 쓴다.
- CLI `recover`가 복구한 파일을 온전한 파일과 구분해 알린다(종료 코드 5). 이 때문에 minor를 올린다.
- `continuous` 출력만 있는 로거도 미리 동기화할 수 있다(`sync_ahead`). 설정 안내 문서를 더했다.
- 형식과 프로토콜은 0.2와 같다(`dot-logger/standard/2`, `PROTOCOL_MAJOR` 1).

#### 릴리즈 범위

| 항목 | 내용 |
| --- | --- |
| 관련 Milestone / Intent | INT-001 / MS-010(TASK-071). 포함 작업: TASK-062(성능 공개), 063(`recover`), 065(기록 비용), 067(읽기), 068(정리와 속도 검사), 069(설정 안내), 070(`sync_ahead`) |
| 배포 대상 | GitHub pre-release와 주석 태그 `v0.3.0`, git 의존성 `tag = "v0.3.0"`. crates.io 미게시 |
| 버전 | 워크스페이스 공개 crate와 vendor 별칭 crate `dot-logger-mcap` 모두 0.3.0. MCAP 헤더 `library`는 `dot-logger/0.3.0` |
| 호환 | 파일 `dot-logger/standard/2` · manifest v2 · 손실 보고 v2, 원격 `PROTOCOL_MAJOR` 1, viewer WebSocket v1 · 대시보드 v1 모두 0.2.0과 같다. 0.2.0과 파일 · 원격을 양방향으로 확인([측정](../05_verification/perf_runs/task071-2026-12-29/notes.md)) |
| 외부 공개본 | `CHANGELOG.md` `[0.3.0]` 절(영어) |

#### 변경

| ID | 내용 | 사용자/운영 영향 | 근거 |
| --- | --- | --- | --- |
| R24 | 파일만 쓰는 로거의 직접 쓰기 경로, `Plan::write_path` · `Health::write_path` | Linux. SSD에서 256 B 한 건의 CPU 41%(10만 건/s) · 35%(50만) 감소, 최대 메모리 26 → 16 MiB. 메모리 디스크에서 호출 p99 371 → 200 ns | TASK-065 |
| R25 | 조회와 재생이 이어진 기록을 한 번에 읽는다 | 스레드 8개가 쓴 파일을 넘겨 읽기 0.48 µs/건(SSD) · 0.27 µs(메모리) | TASK-067 |
| R26 | `Budget::sync_ahead`(기본 꺼짐, Linux) | `continuous`에서 긴 `sync_every` 때문에 큰 기록이 거절되던 약 2% → 0. CPU는 코어의 0.18 → 0.24, 메모리 +256 KiB | TASK-070 |
| R27 | CLI `recover`의 결과 `recovered` | 종료 코드 5. 앞 파일이 끊겨도 뒤 파일을 이어서 복구한다. K16 해소 | TASK-063 |
| R28 | `docs/configuration.md` · `docs/performance.md` | 상황별 시작 값, 다른 로거와의 비교 | TASK-069 · 062 |
| F11 | `io_threads`의 배정과 메모리, 파일 스레드가 panic한 뒤의 손실 계수 | 여러 파일을 쓰는 로거 | TASK-068 S3 |

#### Breaking Changes

- CLI `recover`: 끊기거나 손상된 원본을 복구하면 종료 코드 5(전에는 0이나 3). 복구할 것이 하나도 없으면 4.
- 라이브러리의 `logger` API에서 없어진 것은 없다. 스레드 이름 `dot-logger-del` → `dot-logger-disk`. 채널이 수천 개이고 칸이 적은 드문 구성은 메모리가 더 들어, 딱 맞춘 예산이 `StartError::Budget`이 될 수 있다.

#### 알려진 이슈 (Known Issues)

| ID | 내용 | 심각도 | 우회 방법 |
| --- | --- | --- | --- |
| K17 | 4 KiB 기록을 재생할 때 호출 하나의 p99가 0.2.0보다 길다(메모리에서 1.7 ~ 2.0 → 8.5 µs, SSD에서 53 → 73 ~ 77 µs, 두 묶음). 여러 기록을 한 번에 읽는 일을 약 15번에 한 번의 호출이 맡는다. 전체 재생은 빨라졌다 | 낮음 | — |
| K15 | `continuous` 출력에서 `sync_ahead`를 켜지 않았거나 Linux가 아닌 곳에서 `sync_every`가 길면 큰 기록이 거절된다 | 중간 | Linux에서는 `sync_ahead`, 그 밖에는 `sync_every`를 줄이거나 raw 슬롯을 늘린다 |
| K12 | 작은 기록의 네트워크 출력은 기본 수신 창(128칸)에서 유실될 수 있다 | 중간 | 양쪽 창을 키운다([성능 문서](../../docs/performance.md)) |
| K14 | 24시간 · 4시간 혼합 · 장애 주입은 0.1.1의, 네트워크 출력만 켠 4시간 시험은 0.2.0의 결과다 | 중간 | 운영 전 자체 확인. 1.0.0 직전 재검증(T8) |
| K13 · K9' · K3 ~ K7 · K10 · K11 | 0.2.0과 같음 | — | 0.2.0 표 |

#### 업그레이드 / 배포 메모

- `tag = "v0.2.0"` → `tag = "v0.3.0"`. 0.2 코드는 고치지 않아도 된다. `recover`의 종료 코드를 보는 스크립트는 고친다.

### v0.2.0 — 2026-12-25 (미리보기)

- **공개:** 2026-12-25 주석 태그 `v0.2.0`(main `22cb299c`)과 [GitHub pre-release](https://github.com/lim8603/dot-logger/releases/tag/v0.2.0). 근거 [EV-194](../05_verification/verification_evidence.md#ev-194).

#### 핵심 요약

- MS-013 단계 0~5(TASK-048~053)와 정리 TASK-056~058의 출력 구성 선택을 낸다: 파일·네트워크 출력 하나·둘 다, 파일 없는 네트워크 전용 로거, 구독자 복사의 정산·손실 회계, 실행 중 네트워크 전송 스위치와 표시(epoch marker), 코드 + 옵션 파일 구성.
- 0.1 코드와 호환이 깨지는 변경이 있어 minor(0.2)다. 무손실 처리량은 README 「Network output throughput」에 공개했다(NFR-009, TASK-053 측정 뒤 TASK-060 개선을 반영해 다시 잼). DB 조합(FR-019b, TASK-054)은 들어 있지 않고, 0.2.x에 넣을지는 설계 게이트 뒤 Human 결정.
- 형식·프로토콜: 파일 `dot-logger/standard/2` 그대로, 원격 `PROTOCOL_MAJOR` 1 그대로(새 필드·frame은 요청한 구독에만 — v0.1.1과 양방향 호환 시험, EV-165).

#### 릴리즈 범위

| 항목 | 내용 |
| --- | --- |
| 관련 Milestone / Intent | INT-001 / MS-010 1b(TASK-055 → TASK-059). 포함 작업: MS-013 TASK-048~053(REV-084~097·103·104·108), TASK-056~058(REV-099~102·105~107), TASK-060(REV-110~112·114~121), TASK-061(REV-122·123) |
| 배포 대상 | GitHub pre-release와 주석 태그 `v0.2.0`, git 의존성 `tag = "v0.2.0"`. crates.io 미게시 |
| 버전 | 워크스페이스 공개 crate와 vendor 별칭 crate `dot-logger-mcap` 모두 0.2.0. MCAP 헤더 `library`는 `dot-logger/0.2.0` |
| 외부 공개본 | `CHANGELOG.md` `[0.2.0]` 절(영어) |
| 범위 밖 | DB 출력 조합(FR-019b 미수락 — 「DB 조합 미포함」), 네트워크 출력을 넣은 장시간·장애 주입 재실행 |

#### 신규 기능 (Features)

| ID | 기능 | 사용자/운영 영향 | 관련 근거 |
| --- | --- | --- | --- |
| R15 | core 복사 observer(`Route::observe`, `ObserverReader`) | 고급 경로에서 기록을 완료 추적 밖 제한 링으로 복사 | TASK-049 / EV-144~146 |
| R16 | facade 네트워크 출력(`network_output`, 출력 이름 선택), 네트워크 스레드, `Health::network` 3단 회계, `Health::durability` | 파일·네트워크를 골라 쓰고, 복사마다 정산 또는 손실로 한 번 센다 | TASK-050 / EV-147~153 |
| R17 | 네트워크 전용 로거(파일 IO 0, `Durability::None`), 출력별 종료 보고·`is_lossless()`, `loss_file` | 파일 없이 연구·전송용으로 쓴다 | TASK-050 / FR-021·022 |
| R18 | 공유 설정 타입·옵션 파일(TOML, feature), `explain()` 출처 | 같은 바이너리를 파일로 구성 | TASK-051 / EV-154~158 |
| R19 | 실행 중 전송 스위치(`set_output_enabled`·`output_state`·`switch_status`), 원격 표시·heartbeat·End frame, client `EpochMarkers`·`RemoteEvent::Epoch`·`End` | 켜고 끈 경계를 구독자가 생산자별로 안다 | TASK-052 / EV-159~165 / FR-023 |
| R20 | feature `profiling`(네트워크 경로 비용 계측, SemVer 대상 아님) | 측정 재현 | TASK-050 K14 / EV-148 |
| R21 | 기본 수신 창 128칸(구독 바이트 최대 8 MiB)·`NetworkOutput::window`·옵션 키 `window` | 작은 기록 처리량 약 2배, 구독당 예약 증가(64 KiB 기록 최대 약 40 MiB) | TASK-058 / EV-174 |
| R22 | `FacadeReport::tap`·`Health::tap`(`TapReport`: gap·cut·unacked) | `remote()` tap 손실을 세고 드러낸다 | TASK-057 / EV-171 |
| R23 | 오래된 파일을 닫고(`ring`) 다 쓴 파일을 동기화하는 일(Linux, `ring` 출력이 있는 로거의 모든 파일 출력)을 별도 스레드가 한다 | 오래된 파일을 지울 때 나던 RT 거절이 없어진다(Linux ext4, 64 KiB 100 MB/s, `sync_every` 100 ms, 38 s × 2회에서 280·268건 → 0건). `continuous` 출력만 있는 로거에서는 긴 `sync_every`의 거절이 남는다(K15). SSD에서 256 B 포화가 106만 → 163만 건/s가 된다(2 s × 3회). 포화 때는 동기화 확인이 전보다 늦어질 수 있다. 강제 종료 뒤 `.active`가 출력마다 최대 5개 남는다. `ring` 로거의 필요 메모리 +256 KiB | TASK-060 S4, TASK-061 S2 / EV-187, EV-193 |

#### 개선 사항 (Improvements)

| ID | 내용 | 기대 효과 | 관련 근거 |
| --- | --- | --- | --- |
| I7 | 구독 송신이 frame 길이를 먼저 예약하고 조각마다 복사해 넘기며, 송신 몫을 예약 산식에 포함(`5 × message_bytes + 20`) | 인코딩 버퍼가 커지지 않고 예약이 실제를 덮는다 | TASK-052 S3 / REV-095 RV-378 |
| I8 | 프로토콜 검사가 wire 코드표·중첩 타입까지 비교 | 스키마 회귀 검출 | TASK-052 S3 |
| I9 | 기록 비용 줄이기: 여유 공간을 묶음마다 한 번 조회, MCAP 기록 머리를 한 번에 쓰기, 끝난 기록의 메모리를 dispatcher로 반환 | SSD에서 256 B 포화 38.5만 → 111.4만 건/s(2 s × 3회) | EV-189·191 / REV-120 |
| I10 | 네트워크 출력이 이미 기다리는 frame을 32 KiB까지 한 번에 쓰고, 64 KiB마다 연결에 양보한다. 창 전체를 기록마다 훑지 않는다 | 4 KiB · 창 512칸에서 341 → 784 MB/s(루프백, 2 s × 3회) | EV-189 / REV-120 |
| I11 | `Budget::idle_wait` 기본값 1 ms → 500 µs | 새 기록 처리와 raw 슬롯 반환이 빨라진다. 쉴 때 CPU 2.0 → 3.4%(코어 하나 기준) | EV-179 |

#### 버그 수정 (Bug Fixes)

| ID | 내용 | 영향 범위 | 관련 이슈 |
| --- | --- | --- | --- |
| S2 | 보안: `Cargo.lock` `serde_json` 1.0.157(RUSTSEC-2026-0649·0650, `6c33e33`). 의존성은 범위라 자체 lock이 있는 사용자는 `cargo update -p serde_json` | `serde_json` 경유 전부 | `6c33e33` / main CI `47851855730` audit |
| F5 | `remote()` tap이 느린 구독자 Gap·종료 때 꼬리 잘림을 어디에도 세지 않던 것(동작은 그대로, 세고 드러냄) | `remote()` 구독 | TASK-057 / EV-171 |
| F4 | 기본 `Logger` `remote()` 구독자가 연속 보존이 꽉 차 묶음 일부가 실패할 때 그 뒤 파일에 들어간 기록을 못 받고 Gap도 없던 것 | `remote()` 구독 | TASK-048 S1 / EV-138 |
| F6 | raw 원본이 작성자의 small 슬롯 수에 묶여 raw 슬롯이 남아도 `Capacity`로 거절되던 것 | raw 기록 | TASK-060 / `3b437a05` |
| F7 | 파일 쓰기 묶음이 작성자의 raw 슬롯을 모두 쥐던 것, 종료가 묶음 대기 시간을 기다리던 것 | raw 기록 · 종료 | TASK-060 / `1e1d851d` |
| F8 | 원격 구독이 ACK를 늦게 읽어 감당할 수 있는 속도에서도 Gap이 나던 것(서버 · client 양쪽) | 원격 구독 | TASK-060 / EV-180·181 |
| F9 | 동기화 표시와 작성자의 추적 슬롯이 부딪혀 자리가 있는데 `Capacity`로 거절되던 것(초당 100만 건에서 약 200만 건에 하나) | 작은 기록 고속 수집 | EV-190 / REV-121 |
| F10 | `Health::network`의 `ring`이 최신 값에서도 한 건 모자라 보이던 것 | 상태 조회 | `7030d326` |

#### Breaking Changes

- client: `RemoteEvent`·`ClientError` `#[non_exhaustive]`.
- 필요 메모리(`plan().required_bytes`) 증가: raw 접수 큐(작성자당 40 B, raw 슬롯당 160 B, raw가 있으면 작성자 × 파일 출력마다 16 B — `CaptureOwner::input_reserved_bytes()`도 는다), 끝난 기록의 반환(32 B + 출력당 8 B, macOS 64 B 더), `ring` 로거의 스레드 하나(256 KiB). 딱 맞춘 `memory_bytes`는 `StartError::Budget`이 될 수 있다.
- 동작: `Budget::idle_wait` 기본값 500 µs. `ring` 로거의 `Closed`는 지운 파일이 모두 닫힐 때까지 기다린다.
- core routing: `Route.observe`·`RoutingConfig.observer` 필드, `config::Resource::External`. (`QueryBudget`의 `Clone`·`Debug`와 0.2 새 타입 `ObserverCounts`의 `#[non_exhaustive]`는 깨지지 않는 추가라 Breaking이 아니다 — REV-098 RV-393)
- facade: `is_success()` 의미 강화(파일 게시 기한), `budget()` 병합, 시작 오류 순서(이름 먼저), `Missing::Output`·`StartError::Conflict`·`Undeclared`, `Health` 새 필드(`durability`·`network`·`tap`)·`Degradation::OutputLosing`·`PlanWarning::Unused`, 보고·오류 타입 15개 `#[non_exhaustive]`. 목록은 `CHANGELOG.md` 세 Changed 절.
- 원격 예약 증가: `RemoteLimits::reservation()` 구독당 송신 몫 `2 × message_bytes` → `5 × message_bytes + 20`. 0.1부터 있던 `remote()` tap·고급 경로 `RemoteHub`에도 적용되어 기본 한도(구독 4 × 32 KiB)에서 +393,296 B — 0.1.1 예약에 딱 맞춘 예산은 `StartError::Budget`이 될 수 있다(REV-095 RV-378, REV-098 RV-394).
- 기본 수신 창 128칸(TASK-058): `remote()`·`network_output`의 파생 한도(명시 `RemoteLimits` 없음)가 구독 128칸·최대 8 MiB(0.1.1은 slot 합·최대 4 MiB)로 커져 `plan().required_bytes`가 는다 — 64 KiB 기록·slot 1개에서 네트워크 출력 약 +40 MiB·`remote()` 약 +32 MiB, 4 KiB 기록 약 +3 MiB. 딱 맞춘 예산은 `StartError::Budget` — `NetworkOutput::window` 또는 명시 `RemoteLimits`로 줄인다.

#### 알려진 이슈 (Known Issues)

| ID | 내용 | 심각도 | 우회 방법 |
| --- | --- | --- | --- |
| K12 | 4 KiB 이하 기록의 네트워크 출력 처리량은 CPU가 아니라 수신 창에 묶인다 — 무손실 최고 속도에서 128칸은 1.9~3.6 ms 분량이라 그보다 긴 멈춤에 Gap이 난다. 4 KiB는 기본 창에서 147 MB/s로 내부 목표 300 MB/s에 못 미치고, 512칸이면 332 MB/s다(60 s 한 번, 루프백, 구독자 1, 쉬던 PC, `profiling` 켬) | 중간 | README 표로 크기 산정, 양쪽 창을 키운다(client README 「Choosing the receive window」) |
| K15 | `continuous` 출력만 있는 로거와 Linux가 아닌 곳에서 `sync_every`가 길면 큰 기록이 RT 수집에서 `Capacity`로 거절된다. 한 번의 동기화가 내보낼 양이 많아져 파일 작업 스레드가 raw 슬롯 분량보다 오래 멈춘다(Linux, 64 KiB 100 MB/s, 슬롯 64개, 삭제 없는 9 s: 1 s에서 2.0%, 100 ms·20 ms에서 0건, EV-186). Linux에서 `ring` 출력이 있으면 미리 동기화해서 1 s에서도 0건이다([측정](../05_verification/perf_runs/b3-2026-12-29/notes.md)). 파일 삭제 때문에 나던 거절은 고쳤다(EV-187) | 중간 | `sync_every`를 줄이거나 raw 슬롯을 늘린다. 거절은 계수로 보인다 |
| K16 | 강제 종료 순간에 쓰던 파일이 chunk 중간에서 끊기면 CLI `recover`가 앞부분을 모두 복구하고도 `limit`(종료 코드 3)으로 끝난다(EV-193) | 낮음 | 쓰던 파일을 manifest 맨 뒤에 둔다 |
| K13 | DB 출력은 기본 `Logger` 출력과 조합 불가(FR-019b, TASK-054) | 낮음 | 고급 경로 `adapters::influxdb` |
| K14 | 24h·4시간 혼합·장애 주입은 0.1.1 근거(파일 경로)이고 네트워크 출력으로는 다시 하지 않음. 네트워크 출력만 켠 4시간 시험 1회는 유실 0(h6 섞음 20,040건/s·7.7 MB/s, 창 128칸, 루프백·TLS 없음·구독자 1, Linux, EV-184) | 중간 | 운영 전 자체 확인. 1.0.0 직전 재검증(T8) |
| K9' | 어떤 구독도 조용한 단절을 감지하지 못한다(keepalive 없음, 0.1.1과 같음). 표시 구독이 받는 서버 유휴 heartbeat는 서버 유휴 lease 유지용이고 단절 감지에 쓰지 않는다 | 중간 | 명령 기한 |
| K3·K4·K5·K6·K7·K10·K11 | 0.1.1과 같음 | — | 0.1.1 표 |

#### 업그레이드 / 배포 메모

- `tag = "v0.1.1"` → `tag = "v0.2.0"`(`version = "0.2"`를 함께 써도 맞는다). 0.1 코드는 Breaking Changes에 따라 고쳐야 할 수 있다(와일드카드 팔, 구조체 리터럴, `is_success()`·`budget()` 의미, `remote()` 예약 +393,296 B, 기본 창 128칸 예약 증가, 위 필요 메모리 증가 · `idle_wait` 기본값).
- 자체 `Cargo.lock`이 있으면 `cargo update -p serde_json`(S2).
- v0.1.1 client·서버와 섞어 써도 된다(표시 없이 동작, Required만 거절).

### v0.1.1 — 2026-11-28 (패치 미리보기)

#### 핵심 요약

- v0.1.0 알려진 이슈 K1(macOS·Windows에서 facade 파일 출력이 `start()`부터 `Unsupported`)을 고친 패치다(ADR-009 개정 2, `9f687dd`·`ad11ba3`).
- 검증 범위에 24h soak(EV-120), 4시간 혼합 실행(EV-126), 장애 주입 F1~F5(EV-123), 세 OS 간 파일 교환(EV-119)을 더했다.
- API 호환이 깨지는 변경은 없다(patch). 형식·프로토콜 버전은 0.1.0과 같다.

#### 릴리즈 범위

| 항목 | 내용 |
| --- | --- |
| 관련 Milestone / Intent | INT-001 / MS-010 1a(TASK-041). 포함 작업: TASK-024·038·039·040·042·045~047, REV-072·073 조치 |
| 배포 대상 | GitHub pre-release와 주석 태그 `v0.1.1`, git 의존성 `tag = "v0.1.1"`. crates.io 미게시 |
| 버전 | 워크스페이스 공개 crate와 vendor 별칭 crate `dot-logger-mcap` 모두 0.1.1. MCAP 헤더 `library`는 `dot-logger/<crate 버전>`(이전 `0.1.0` 고정 문자열) |
| 외부 공개본 | `CHANGELOG.md` `[0.1.1]` 절(영어) |

#### 신규 기능 (Features)

| ID | 기능 | 사용자/운영 영향 | 관련 근거 |
| --- | --- | --- | --- |
| R12 | `diagnostics::available_bytes` — Linux·macOS·Windows 여유 공간, 없는 경로는 모든 OS에서 오류 | 세 OS에서 같은 방식으로 공간을 본다 | ADR-009 개정 2 / REV-072 RV-195 |
| R13 | `ReceiverConfig::reservation_bytes`(client)·`Reassembler::reservation_bytes`(core) | 구독 수 × 이 값으로 `LiveBudget`·`QueryBudget`을 잡는다(macOS 잠금 바이트 포함) | REV-072 RV-199 / `e20aef4` |
| R14 | `influxdb_write` 예제, `scripts/check-influxdb.py --example`·`--server v3` | 고급 경로 InfluxDB 쓰기·조회 사용법과 InfluxDB 3 Core 확인 | TASK-045·046 / EV-133·134 |

#### 개선 사항 (Improvements)

| ID | 내용 | 기대 효과 | 관련 근거 |
| --- | --- | --- | --- |
| I5 | README·`adapters::influxdb`: InfluxDB 출력은 고급 경로이며 기본 `Logger`에는 DB 출력이 없음, 서버 버전 표(3 Core는 쓰기 동일·Flux 조회 없음·형 충돌 묶음 전체 거절) | 지원 범위를 사실대로 안다 | EV-134 |
| I6 | README 지연 분포 표(`try_log`, governor 2종) | RT 수집 비용을 숫자로 본다 | TASK-042 / EV-129·130 |

#### 버그 수정 (Bug Fixes)

| ID | 내용 | 영향 범위 | 관련 이슈 |
| --- | --- | --- | --- |
| F1 | macOS·Windows facade 파일 출력 `start()` `Unsupported` — 여유 공간을 Unix `statvfs`·Windows `fs4`로, Windows는 디렉터리 sync 생략(NTFS 저널, 로컬 NTFS 권장) | macOS·Windows 파일 출력 | v0.1.0 K1 / ADR-009 개정 2 / EV-119 |
| F2 | macOS 메모리 회계 — Apple std가 첫 잠금 때 할당하는 잠금 저장소(64 B)를 facade·원격 hub·receiver 예약에 포함 | macOS에서 예약이 실제보다 작던 문제. 0.1.0 공식에 딱 맞춘 예산은 조금 늘려야 할 수 있다 | REV-072 RV-199 / `156bd68`·`e20aef4` |
| F3 | MCAP 헤더 `library`가 버전과 무관하게 `dot-logger/0.1.0`이던 것 | 파일 출처 표시 | TASK-041 |
| S1 | 보안: `Cargo.lock` `url` 2.5.9(RUSTSEC-2026-0592, `reqwest` 경유, `influxdb` feature). 의존성은 범위라 자체 lock이 있는 사용자는 `cargo update -p url` | `influxdb` 사용 시 | `f30ae5a` |

#### Breaking Changes

- 없음. 단 F2로 macOS 예약 바이트가 늘어 경계에 딱 맞춘 예산은 `Limit`이 될 수 있다.

#### 알려진 이슈 (Known Issues)

| ID | 내용 | 심각도 | 우회 방법 |
| --- | --- | --- | --- |
| K1' | Windows·macOS 성능 실측 없음(CI·파일 교환만) | 낮음 | 운영 전 대상 OS에서 자체 확인 |
| K2' | 「회전·조회·전송 포함 24h」는 1.0.0 직전 재검증(T8)에서 충족 예정. 현재 근거는 24h 기록·회전(EV-120)과 4시간 혼합(EV-126) | 낮음 | — |
| K3 | 실사용처 적용 전 | 중간 | 예제로 통합 지점 확인 |
| K4 | 전원 경보는 시뮬레이션 신호 검증 | 중간 | 장비별 확인 |
| K5 | `paste` 유지보수 중단 경고 | 낮음 | 상위 갱신 시 재확인 |
| K6 | 이전 `standard/2` 일부 파일 Lichtblick 1970 시작 | 낮음 | `recover` |
| K7 | 재열기·압축·원격 일시정지/분할 범위 밖(B1) | 낮음 | 재시작 |
| K9 | 원격 구독 조용한 단절 미감지(keepalive 없음, EV-123 F4) | 중간 | 명령 기한(`--timeout-ms`) |
| K10 | 실제 ENOSPC 뒤 `IoPoisoned` 고착, RT 수락은 계속하고 실패로 집계(EV-123 F3b) | 중간 | 공간 회복 뒤 재시작 |
| K11 | InfluxDB 3 Core에서 `query_numeric` 불가(Flux 없음, EV-134) | 낮음 | 조회는 InfluxDB 2.x |

#### 업그레이드 / 배포 메모

- `tag = "v0.1.0"` → `tag = "v0.1.1"`. 코드 변경은 필요 없다(macOS 예산 경계는 Breaking Changes 참조).

### v0.1.0 — 2026-11-22 (미리보기)

#### 핵심 요약

- 로보틱스용 Rust 로그·텔레메트리 라이브러리의 첫 릴리즈 후보다.
- 실시간 스레드는 기다리거나 할당하지 않고 기록을 넘긴다. 기록은 표준 MCAP 파일로 남고, 모든 자원에 한도가 있으며, 남지 못한 기록은 개수로 보고된다.
- 라이브러리, `dot-logger` CLI, Rust 클라이언트, Foxglove bridge와 운영 대시보드(viewer)를 함께 낸다.
- pre-release다. API가 바뀔 수 있다. 실측은 Linux 한 대뿐이고, Windows·macOS는 CI 시험만 통과했다.

#### 릴리즈 범위

| 항목 | 내용 |
| --- | --- |
| 관련 Milestone / Intent | INT-001 / MS-001~006·008·009 Done, MS-007 진행 중(장기·OS 간 파일 교환·실사용처 잔여), MS-010 1단계 |
| 배포 대상 | GitHub pre-release와 주석 태그 `v0.1.0`, git 의존성 `tag = "v0.1.0"`(공개 저장소 `lim8603/dot-logger`, 2026-11-21 공개). crates.io 미게시(`publish = false`, TASK-026 뒤) |
| 라이선스 | `MIT OR Apache-2.0`. vendor `mcap` 0.26.0은 MIT(Foxglove) |
| 도구 체인 | MSRV Rust 1.85, 개발 1.96.0 |
| 비고 | 성능 수치는 단일 Linux PC 실측이며 보장이 아니다 |

#### 신규 기능 (Features)

| ID | 기능 | 사용자/운영 영향 | 관련 US/FR |
| --- | --- | --- | --- |
| R1 | 실시간 안전 수집 — `try_log` 무대기·무할당, 포화 시 개수 집계, Important 예약 slot | 제어 루프에 로깅을 넣어도 지연이 늘지 않는다 | US-001 / FR-001·008·009·012 |
| R2 | 메모리·큐·파일 예산 선언, 제어 주기 preset, `plan()` 미리보기, 장비 측정 프로필(`calibrate`) | 자원 사용이 시작 전에 정해진다 | US-002 / FR-007·014·015(측정 preset만) |
| R3 | native MCAP 저장(`dot-logger/standard/2`) — 사용자 schema·encoding 유지, `.logger/meta`·`.logger/loss` 채널 | Foxglove·Lichtblick·`mcap` 도구로 변환 없이 읽는다 | US-003 / FR-002·003·013 |
| R4 | 보존 — ring 상한, 이벤트 전후 보존(`mark_event`), 설정 revision 경계 회전 | 디스크 상한 안에서 사건 구간을 지킨다 | US-002 / FR-003·011 |
| R5 | 실행 중 level·샘플링 변경(`set_channel`, `config apply`) | 재시작 없이 기록량을 조절한다 | US-004 / FR-017 |
| R6 | 중단 파일 복구(`recover`)와 누적 손실 카운터(`loss`) | 비정상 종료 뒤 남은 기록과 손실 범위를 확인한다 | US-002 / FR-003 |
| R7 | gRPC 서버(구독·조회·재생·상태·완료), CLI, Rust 클라이언트, 묶음·파이프라인 ACK | 실행 중 기록을 원격으로 보고 받는다 | US-003 / FR-005·006·010 |
| R8 | viewer — Foxglove WebSocket v1 bridge(실시간·기록 재생), 읽기 전용 운영 대시보드(상태·비교·점검 계획) | 운영 PC에서 시각화와 상태 확인 | US-003·004 / FR-006 |
| R9 | 운영 — 텔레메트리 창(10/60/300초), 전후 비교, 파일 시스템 점검(`check`) | 설정 변경 효과와 장비 상태를 수치로 본다 | US-004 / FR-014·016·017 |
| R10 | 전원 경보 긴급 기록(고급 경로, 기본 꺼짐) | UPS 예고 시 중요 파일을 순위대로 동기화한다 | FR-018 |
| R11 | `tracing`/`log` 입력, InfluxDB v2 출력 | 기존 로깅·DB와 연결한다 | FR-002·004 |

> 관련 FR 번호는 작업 추적용이다. 릴리즈 시 외부 공개본에서는 뺀다.

#### 개선 사항 (Improvements)

| ID | 내용 | 기대 효과 | 관련 근거 |
| --- | --- | --- | --- |
| I1 | 손실 checkpoint에서 0인 행을 생략 | 대용량 부하에서 framing 25.90 GB → 0.94 GB | EV-103 |
| I2 | 묶음·파이프라인 ACK(64건 또는 5 ms, 동시 4 RPC) | LAN 소형 기록 10,000건/s 전량 ACK, p99 4.12 ms | EV-104·105 |
| I3 | 하드웨어 가속 CRC-32(crc32fast) | 8 MiB gRPC 115.9–116.4 MB/s, 원시 TCP의 99–100 % | EV-105 |
| I4 | Lichtblick 호환 — 등록을 메시지 chunk 앞에 배치 | 새 파일은 Lichtblick 색인 재생이 바로 된다 | TASK-031 |

#### 버그 수정 (Bug Fixes)

| ID | 내용 | 영향 범위 | 관련 이슈 |
| --- | --- | --- | --- |
| 없음 | 첫 릴리즈라 이전 릴리즈 대비 수정 사항이 없다 | - | - |

#### Breaking Changes

- 없음(첫 릴리즈). 단, 개발 중 형식은 지원하지 않는다.
  - 파일 profile `dot-logger/standard/1`은 입력으로 받지 않는다.
  - 오프라인 manifest는 `schema_version: 2`만 받는다(v1·전역 `revision` 미지원).

#### 알려진 이슈 (Known Issues)

| ID | 내용 | 심각도 | 우회 방법 |
| --- | --- | --- | --- |
| K1 | Windows·macOS는 CI 시험(3 OS × 2 Rust, RT 할당 시험 포함, EV-116)만 통과했다. **v0.1.0은 두 OS에서 facade 파일 출력이 `start()`부터 `Unsupported`로 실패한다** — main(`9f687dd`·`ad11ba3`, ADR-009 개정 2)에서 고쳤고 v0.1.1(TASK-041)로 낸다. 수정 뒤 세 OS 간 파일 생성·읽기 교환 9/9 Pass(EV-119). 성능 실측은 미실행 | 중간(해당 OS 사용 시) | v0.1.1 또는 main 사용. 성능은 운영 전 대상 OS에서 자체 확인 |
| K2 | 24시간 연속 운영은 이 PC(RT 커널)에서 기록·회전 부하(약 2.56 MB/s)로만 검증했다(EV-120: 손실·거절·deadline miss 0, 디스크 ≤ 링, fd·heap 증가 없음). 조회·전송을 섞은 장시간과 generic 커널 장기 실행은 미실행 | 낮음 | 운영 부하가 다르면 자체 장시간 시험. TASK-040 예정 |
| K3 | 실제 애플리케이션 적용 전(첫 사용처 dot-probe 적용은 마지막 단계) | 중간 | 예제(`dot_probe_*`)로 통합 지점 확인 |
| K4 | 전원 경보는 실물 UPS가 아닌 시뮬레이션 신호로 검증. 물리 전원 소실 내구성은 주장하지 않음 | 중간 | 장비별 확인 |
| K5 | 간접 의존성 `paste`가 유지보수 중단으로 보고됨(RustSec 경고 1건, 취약점 0) | 낮음 | 상위 의존성 갱신 시 재확인 |
| K6 | 일부 이전 `standard/2` 파일은 Lichtblick이 1970년 시작 범위로 보여 주며 미리 읽기 실패 | 낮음 | `recover`로 호환 사본 생성 |
| K7 | 쓰기 오류 후 자동 재열기, 압축 쓰기, 원격 일시정지·분할 등은 범위 밖(B1) | 낮음 | 재시작으로 대응 |
| K8 | crates.io 미게시 | — | git 의존성 `tag = "v0.1.0"` 사용 |

#### 업그레이드 / 배포 메모

- 첫 릴리즈라 업그레이드 절차는 없다.
- 라이브러리 의존성은 `^` 범위다(하한 = 검증한 lock 버전). 저장소 안 개발은 `Cargo.lock`과 `--locked`로 빌드한다. vendor MCAP은 별칭 crate `dot-logger-mcap`(lib 이름 `mcap`)으로 들어가 외부 프로젝트에서도 패치가 적용된다(`vendor/mcap-0.26.0/VENDORED.md`, TASK-036).
- `cargo audit`은 path 패키지를 검사하지 않는다. MCAP 보안 공지는 수동으로 확인한다.
- 릴리즈 시 남은 일: 태그와 날짜(TASK-037 S3). 공개 전환은 2026-11-21 완료, 외부 공개본은 `CHANGELOG.md`로 작성(2026-11-22).
