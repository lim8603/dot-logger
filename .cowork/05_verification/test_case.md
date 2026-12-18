# 테스트 케이스와 요구사항 추적

- INT-001 / 2026-11-01 #008 / 상세 시험계획 Approved. TASK-017 고정 routed RunCheck·실제 ACK·export host 실행을 EV-035까지 로컬 수락(REV-001~033 Closed). 지속 실앱/화면·통합 실측/native 및 Task/MS/TC 전체 수락은 미완료다.
- TDD 방식은 승인됨. 아래 세부 기대값은 ADR-008·009/추가 AC와 함께 기준선으로 승인됐다. FR-015 관련 시험은 별도 범위 승인 후 활성화한다.
- TC는 12개 검증 묶음이며 각 파라미터·실패 시나리오는 실행 때 독립 결과를 남긴다. 한 하위 시험 Pass를 TC 전체나 요구 전체 Pass로 표시하지 않는다.

## 1. 운영 규칙

설계 검토 [x]는 Human 합의, 구현 [x]는 해당 MS의 코드/리뷰 완료, 테스트 [x]는 요구된 시나리오와 환경의 유효 EV가 있을 때만 표시한다. 일부 구현·모의 UPS 성공·교차 빌드만으로 나머지를 체크하지 않는다. 코드/계약 변경으로 근거가 무효가 되면 해당 검증을 재검증 상태로 되돌리고 과거 EV는 보존한다.

테스트 파일 후보는 `tests/tc_NNN_*.rs`이며 실제 이름·명령은 구현 Task에서 고정한다. TC-001의 TASK-002 실제 파일은 `crates/dot-logger/tests/tc_001_*.rs`와 독립 `tests/api-consumer`다. 나머지 계획 경로는 존재/실행된 것으로 오인하지 않는다. MS 인수 때 구현에는 commit/파일, 테스트에는 TC 하위 시나리오·EV/환경을 기록한다.

## 2. 케이스

<a id="tc-001"></a>
### TC-001 — 설정·공개 API·문서 계약

- 관련: MS-001·002·007 / FR-001 / NFR-004 / CON-001~007
- 상태: 로컬 실행 / 최근 실행: 2026-11-21 TASK-025 S4 — 두 Rust 회귀·feature 조합·독립 consumer·CLI/README 문서 대조·CI 범위 Miri [EV-110](verification_evidence.md#ev-110). native·3 OS(NFR-007): 2026-11-22 T3 CI 3 OS × 2 Rust Pass([EV-116](verification_evidence.md#ev-116)), OS 간 파일 교환 Pass([EV-119](verification_evidence.md#ev-119)). 이전: 2026-10-27 TASK-002 native CI 6조합+audit Pass([EV-001](verification_evidence.md)).

| 단계 | 입력·동작 | 기대 결과 |
|---|---|---|
| 1 | 설정 fixture: 총 64 MiB, quota 합 65 MiB; required 미지원 capability; default/각 feature 조합 | 재현 가능한 설정/입력·예산 기록 |
| 2 | 설정 검증·독립 consumer crate build·CLI API 문서 대조 | 잘못된 구성 시작 전 거절, 선택 의존성 없이 파일 API 사용 가능, 추적 누락 0 |
| 3 | 정리·카운터/원본/자원 대조 | 잔여 IO/메모리 수명 안전, 손실/미완료 범위 명시 |

수집 범위·artifact/기술/승인 일치 리뷰와 compile-fail 포함. 구현 전 문서 검사와 이후 실행을 분리.

TASK-002 하위 실행: 구성 경계 13개·전체 feature 의존 probe 6개·불변 구성 compile-fail 1개. Rust 1.85.0/1.96.0 각각 16 feature 조합·독립 consumer·clippy, 개발 fmt/rustdoc Pass. MCAP 왕복은 의존성 시험이며 제품 파일 API 완료가 아니다. 상세 명령·환경·source hash·로그는 EV-001, native CI는 GAP-004, `paste` 경고는 GAP-005다. Human 구현 리뷰는 2026-10-27 승인됐다. native CI는 2026-10-27 6조합+audit Pass(GAP-004 Closed). MS 전체 범위가 남아 있으므로 관련 MS 체크는 유지한다.

<a id="tc-002"></a>
### TC-002 — RT 수집·포화·원본 수명

- 관련: MS-002 / FR-002·007·008·009·012 / NFR-001·005
- 상태: 부분 실행 — TASK-003 소형 ingress 로컬/native CI Pass, TASK-004 원본/반환 로컬 Pass(2026-10-27), Human 리뷰 승인·TASK-004 native 계정 사유 실행 전 차단·후속/실장비 잔여 / EV: [EV-002](verification_evidence.md#ev-002--task-003-소형-수집예약일반-대기)

| 단계 | 입력·동작 | 기대 결과 |
|---|---|---|
| 1 | producer 2개 각각 slots=8, Important reserve=2; 원본 슬롯 4개; 할당/해제 감시 | 재현 가능한 설정/입력·예산 기록 |
| 2 | Normal 6개→추가 Normal→Important 2개→추가 Important; 거절/생략 loan Drop; 회수 중지→재개 | 예약 보호·즉시 거절/소유권 반환, RT allocation/deallocation 0, 재개 후 모든 슬롯 정확 1회 회수 |
| 3 | 정리·카운터/원본/자원 대조 | 잔여 IO/메모리 수명 안전, 손실/미완료 범위 명시 |

FIFO·중요도 매핑·동일 취급 모드(예약 0)·일반 deadline·owner보다 오래 사는 핸들 compile-fail·메모리 순서 모델/해석 검증. p99는 TC-012에서 별도.

TASK-003 하위 결과: 소형 통합 16개·경계 2개·수명 compile-fail 4개·allocator guard 1개 Pass. 두 생산자 동시 FIFO/고정 복사·예약 0/전체·513 B·예산 경계·sequence 소진·카운터 wrap·일반 대기 재개/close를 검증했다. guard의 소형 수락/거절/생략/마지막 핸들 Drop 구간 allocator 호출 0/0. 원본 loan/회수·원본 메모리 순서 모델은 TASK-004, p99·실제 RT는 TC-012다. 이 결과로 TC-002 전체 Pass를 표시하지 않는다.

TASK-004 하위 결과: [EV-003](verification_evidence.md#ev-003--task-004-원본-풀수명반환) 로컬 Pass. 원본 통합 17개·신규 private 경계 4개·신규 수명 compile-fail 7개·원본 allocator guard 1개, Miri(strict provenance, 8 seeds, lib 6개+원본 17개) Pass. 동일 loan 반환/생략·pool/producer/class 불일치·원본 예약 bytes·small/raw FIFO·no-copy 원본 reader·pin 중 재사용 금지·포화/coalescing 알림 이후 한정 스캔·stale/중복/최종 generation·동시 Drop/읽기·관리 host 예제를 검증했다. Human 리뷰 승인·변경분 native CI(계정 사유 차단)·실제 dot-probe 연결·p99/장비 시험은 잔여이며 TC-002 전체 Pass가 아니다.

<a id="tc-003"></a>
### TC-003 — fanout·완료·설정과 종료 경합

- 관련: MS-002 / FR-003·007·012·013 / NFR-003·005
- 상태: 부분 실행 — 기존 로컬 Pass·Human 승인 이력 유지. EV-006 RV-001~004는 EV-007, EV-008 RV-005는 EV-009 수정·로컬 회귀 Pass·Human 승인. native·runtime 설정/후속 writer·장비 경합 잔여 / EV: [EV-004](verification_evidence.md#ev-004--task-005-분배출력-격리예산), [EV-007](verification_evidence.md#ev-007), [EV-009](verification_evidence.md#ev-009)

| 단계 | 입력·동작 | 기대 결과 |
|---|---|---|
| 1 | 필수 파일 A, 선택 B, 완료 window=8, seq1 pending·seq2 완료 | 재현 가능한 설정/입력·예산 기록 |
| 2 | B 정지/포화·A sync 실패·조회 timeout·이력 축출·shutdown과 record/sync 게시 경쟁 | A/B 별도 상태, highest seq로 전체 완료 오판 없음, expired/unknown 구분, 안전한 owner 유지·진입한 sync 게시/IO 종료 전 Closed 금지 |
| 3 | 정리·카운터/원본/자원 대조 | 잔여 IO/메모리 수명 안전, 손실/미완료 범위 명시 |

입력 수락/대상 분배와 최종 상태 대조, 완료 추적 포화 시 신규 수락 거절, 예산 상한.

TASK-005 하위 결과: 분배 통합19·신규 compile-fail3, 두 Rust 각16 feature·독립 consumer·clippy/rustdoc/fmt·allocator 포화256회/512건·Miri8 seeds Pass. A 정지/B 지속, record/byte 공정성·혼합 FIFO·0-byte·startup 예산 경계, pending/queued/진행 IO 보유 한도·raw 최종 guard 회수·retry/expiry/cancel/close·event buffer 포화를 검사했다. 물리 원본은 한 번, 대상별 보유 원인/복사는 별도다. 완료 window·seq 공백/완료·sync 실패·이력/실제 shutdown 경합은 TASK-006 이후이며 TC-003 전체 Pass가 아니다. CI는 Human 확인 사용량 소진으로 미실행이다.

TASK-006 하위 결과: [EV-005](verification_evidence.md#ev-005--task-006-완료-추적명시-sync종료) 로컬 Pass. 완료 통합12·제어14·private publication 경계2·신규 lifetime compile-fail2, tracked RT 0/0·query/sync128회·두 Rust16 features/consumer/clippy/rustdoc·Miri70×8 seeds Pass. seq 공백/추적 포화/동일 loan 반환·단계별 확인/실패/Unknown·bounded page/scope/wait·retention age/Expired/retired 대조·유한 feedback Busy·stale generation/세션·동일 target sync 직렬화·기한 중 IO/loan 유지·전용 shutdown slot·수락/close 경합을 검사했다. 실제 파일 writer/OS sync/앱 thread join·runtime 설정 변경 경합·native/실장비는 남아 있어 TC-003 전체 Pass가 아니다.

TASK-001~006 후속 자가 리뷰: [EV-006](verification_evidence.md#ev-006). source36개가 EV-005와 같음을 확인했고, 두 Rust에서 신규 반례 3개가 각각 실패했다. writer 실패→뒤늦은 Enqueued feedback의 영구 fault, Normal의 완료창 점유에 따른 Important 예약 미보호, 필수 shutdown sync의 시작 전 만료 후 cleanup 정체다. 기존 성공 시나리오의 Pass는 보존하되 현 구현의 계약 충족으로 확대하지 않는다. 제품 테스트 파일은 변경하지 않았고 재현은 격리 복사본에서 수행했다. 수정 후 해당 반례를 회귀 시험에 포함해야 한다.

후속 수정 [EV-007](verification_evidence.md#ev-007): 정식 재현3개 Red 후 수정·통과, 추가 경계/allocator 포함 신규9개다. 완료 통합15·제어18·lib9, 두 Rust16 features/consumer/예제/clippy/rustdoc/fmt·RT allocation/deallocation0/0·Miri78×8 seeds Pass. Normal의 예약 소진/빈 cyclic hole/반복 wrap·소형/원본 예약 및 W<R/W=R, 지연 실패 feedback 이후 다음 입력 진행, 만료 shutdown의 유한 cleanup·늦은 raw write와 일반 sync 성공 보존·일반 request 만료 후 재요청을 검증했다. 수정분 리뷰/native·실장비는 잔여이며 TC-003 전체 Pass로 승격하지 않는다.

후속 수정 [EV-009](verification_evidence.md#ev-009): RV-005의 sync 열림 확인~게시 중 shutdown 경합을 두 Rust의 정식 반례2개로 먼저 실패시켰다. 진입 표시·열림 확인·close·정지 확인의 SeqCst 순서화/RAII 수정 후 게시 중 Closing/Incomplete 유지, 실제 IO 종료 뒤 성공 Closed, 만료 게시 뒤 실패 Closed 및 검증 오류 뒤 표시 해제를 private3개로 확인했다. 두 Rust 각16 features/consumer/예제/clippy/rustdoc/fmt·RT0/0·Miri lib12+raw17+routing19+completion15+control18=81×8(648) Pass다. source38개와 EV-007의 이전 수정 회귀·예산 exact-fit/반복 계측을 대조했으며 GAP-007 로컬 Closed다. 최종 Human 리뷰/native·실장비는 잔여다.

<a id="tc-004"></a>
### TC-004 — MCAP·시각·스키마·인덱스

- 관련: MS-003 / FR-002·003·013 / NFR-002·004·005
- 상태: TASK-007 하위 로컬 Pass, Human 리뷰/native·후속 active reader/OS 교환·장비 검증 잔여 / EV: [EV-010](verification_evidence.md#ev-010) · [EV-011](verification_evidence.md#ev-011)

| 단계 | 입력·동작 | 기대 결과 |
|---|---|---|
| 1 | 소형 256 B·원본 8 MiB, u32 초과 receipt, wall clock 역행, 두 schema version | 재현 가능한 설정/입력·예산 기록 |
| 2 | 다중 파일 쓰기→chunk 마감→sync→독립 reader 읽기, unknown encoding·잘못된 길이 주입 | receipt/원본 정확 일치, mono/real/source 보존, CRC/인덱스 검증, unknown payload opaque 반환 |
| 3 | 정리·카운터/원본/자원 대조 | 잔여 IO/메모리 수명 안전, 손실/미완료 범위 명시 |

chunk target 초과와 index 최대점유 계측. encoding 호환/구버전 golden 파일. 구현 선택 crate만의 roundtrip 외 독립 판독 포함.

TASK-007 초기 봉투·파일/CRC/index/golden·8MiB/시각·소유권/예산 검증은 [EV-010](verification_evidence.md#ev-010)에 보존한다. 리뷰 수정 후 [EV-011](verification_evidence.md#ev-011)의 저장 통합21개와 private Busy2개로 배치 단일 chunk·부분 수락/flush 실패·보고 재시도·active/finished SyncWork 반환·query permit 독립성·buffered short/Interrupted/부분 write 실패·Drop 무IO를 확인했다. 두 Rust 각16 features/2-record 실제 파일 consumer/예제·clippy/rustdoc/fmt·allocator7 Pass. Miri는 현재 core83×8=664이며 봉투2개는 변경되지 않은 EV-010 근거를 재사용한다. 파일 통합19개는 일반 로컬 실행이다. 버퍼 포함 peak/예약은256B 108926/236160,8MiB 8497278/17012864 bytes(각129 records/chunks),128채널4096레코드 sparse/dense peak2454992/611808 ≤ 예약5838400, 최종 잔여0이다. EV-011 source46개를 현재 기준으로 삼는다. TC 전체 완료로 승격하지 않는다.

<a id="tc-005"></a>
### TC-005 — 보존·회전·복구·디스크 장애

- 관련: MS-003 / FR-003·011 / NFR-001·003·005·007
- 상태: 부분 실행 — TASK-008 로컬 Pass, TASK-009 복구/장애 로컬 구현·native/장비 잔여 / 최근 실행: 2026-10-30 / EV: EV-012·EV-013·EV-014·EV-015

| 단계 | 입력·동작 | 기대 결과 |
|---|---|---|
| 1 | 작은 disk quota·짧은 pre/post 창·겹친 event·reader pin; partial chunk/CRC 손상 파일 | 재현 가능한 설정/입력·예산 기록 |
| 2 | bytes/time/count/index 회전 각각 유발; ENOSPC/write/sync/rename 실패; 프로세스 중단 후 복구 | 보호 파일 무단 삭제 없음, 원본 보존·완전한 구간만 복구, 손상/미완료 범위 보고, RT 대기 없음 |
| 3 | 정리·카운터/원본/자원 대조 | 잔여 IO/메모리 수명 안전, 손실/미완료 범위 명시 |

Linux/Windows/macOS 파일 공유/rename/durability 차이는 네이티브 실행. process kill은 실제 전원 차단과 다름.

TASK-008 하위 [EV-012](verification_evidence.md#ev-012): 보존 통합15개(실제 Unix 파일1개), 세 모드·bytes/time/count/index bytes/chunk 회전·overlap event/pre/post quota·reserve·pin bytes/deadline/실제 release 보호·file sync/rename/directory/delete 실패·multi-segment control/shutdown Pass. 두 Rust 각16 features/consumer/예제/clippy/rustdoc/fmt·allocator8, Miri97×8=776 Pass다. EV-012 source49개는 수정 전 이력이며 최신 REV-010 조치 근거는 EV-013이다. 새 FileStore 표준 directory sync는 Unix만 구현하며 unsupported는 거절한다. 실제 여유 probe/비Unix 어댑터·native/장비·중단/CRC 복구는 미검증이며 TC-005 전체 Pass가 아니다.

REV-010 조치 [EV-013](verification_evidence.md#ev-013): 보존 통합17개(신규2개), 회전 host probe 중복 제거와 다음 일반 append의 reserve 거절/재시도·독립 판독, 유실 pin의 만료 후 슬롯/삭제 보호 유지 계약을 검증한다. 두 Rust core/all-features workspace·consumer/예제·clippy/rustdoc/fmt·allocator8 및 보존 Miri16×8 범위다. pin 유실 위험 자체의 해소·리더 중단 후 안전 반환은 TASK-010 후속이다. TC-005 전체·native/장비 완료로 승격하지 않는다.

TASK-009 하위 [EV-014](verification_evidence.md#ev-014): 복구/장애19개(실제 Unix 파일1개), chunk 중간 절단·CRC/참조/봉투/길이 손상·손상 뒤 재동기화 금지·부분 chunk 미공개·opaque/full-width receipt/사용자 schema·index 재생성·원본 불변·IO/ENOSPC 원인 보존·file sync/rename/directory 순서/실패·취소/용량·다른 출력/수집 격리 Pass다. 두 Rust 각16 features/consumer/예제/lint/doc/fmt·allocator9, 확장 Miri117×8=936 Pass이며 source51개·명령/원본 로그는 EV-014로 고정했다. 과거 completion 응답 복원·자동 startup 발견/재개·worker/StorageDegraded·실제 전원/OS 장애 수락은 포함하지 않는다. 최신 REV-012 P3 조치는 [EV-015](verification_evidence.md#ev-015)로 재검증했다. 두 Rust workspace/all-features 각201개(복구19·allocator9 포함)·clippy/fmt Pass이며 현재 recovery.rs hash는 EV-015를 따른다. 이전 Miri/16-feature matrix/rustdoc은 EV-014 소스의 이력이다.

<a id="tc-006"></a>
### TC-006 — 조회·동시 쓰기·재생

- 관련: MS-004 / FR-005·010 / NFR-002·005
- 상태: 부분 실행 — TASK-010 조회/읽기 수명·TASK-011 local replay/진단 추가 조치 로컬 Pass, 실제 성능/native 후속 / 최근 실행: 2026-10-31 / EV: EV-016·017·018·019·020

| 단계 | 입력·동작 | 기대 결과 |
|---|---|---|
| 1 | active/closed 세그먼트, mono/real 역행·동일 시각 tie, 대용량 blob, controllable clock | 재현 가능한 설정/입력·예산 기록 |
| 2 | 기록 중 1,000건/256 KiB 페이지→cursor→만료; replay 0.5/1/2배속·pause·seek·느린 소비자 | safe offset 밖 비노출, 페이지 상한·결정적 tie-break, seek 뒤 old generation 제거, 제한 prefetch/핀 |
| 3 | 정리·카운터/원본/자원 대조 | 잔여 IO/메모리 수명 안전, 손실/미완료 범위 명시 |

SourceTime domain 불명은 오류. 손상 index 재생성·범위 bounds. P5 응답 p95는 TC-012.

TASK-010 하위 [EV-016](verification_evidence.md#ev-016): query9·retention의 reader-owned close/error/cancel/expiry 및 active→closed pin 수명2개·독립 실제 파일 API consumer·두 Rust16조합·allocator10·Miri1024 로컬 Pass. 고정 complete offset·시간/채널/level 필터·결정적 정렬·page metadata+inline bytes/count·큰 원본 descriptor/범위·cursor/handle identity/만료·공유 외부 예약/누적 IO·잘못된 파일/CRC/한도를 확인했다. closed도 bounded scan으로 index를 재구성하며 summary 기반 scan 생략은 미구현이다. 재생/prefetch/generation·live/remote/CLI·P5 실제 지연/OS/장비는 이 실행으로 완료하지 않는다.

REV-014 후속 [EV-017](verification_evidence.md#ev-017): query10·retention19·두 Rust core/all-features workspace·독립 실제 파일 consumer·allocator10·lint/doc/fmt·영향 Miri224 Pass. 모든 필터 교차/이전 cursor 재개·새 동일 Query cursor·취소 복귀/만료 역행을 확인했다. 동일 Query order 재사용·inline/누적 읽기 안내를 반영했으며 실제 p95/IO 간섭·재생/native·장비는 미검증이다.

TASK-011 하위 [EV-018](verification_evidence.md#ev-018): 가상시계 replay10·query10/retention19, 두 Rust16features·실제 File replay consumer·allocator10·lint/doc/fmt·영향 Miri304 로컬 Pass. mono 순서/leading gap·빈 범위 End·0.5/1/2배속·pause/resume/seek/stop·generation/미전달 폐기·늦은 소비/변속·1건 prefetch/누적 read·blob IO/취소/만료·실제 reader close/pin 반환을 확인했다. 실제 timer/p95/IO 간섭/native/장비·remote/live/CLI는 미검증이다. 후속 [EV-020](verification_evidence.md#ev-020)은 배속 동등 비율·오류 진단 2개 추가(replay14), 두 Rust 회귀/consumer/allocator/lint/doc/fmt·Miri14 단일 seed Pass이며 REV-017 추가 조치는 2026-10-31 Human 승인·Closed다.


<a id="tc-007"></a>
### TC-007 — 원격·Rust API·CLI 사용자 경로

- 관련: MS-004·006 / FR-005·006·010·013 / NFR-002·004·007
- 상태: 부분 실행 — TASK-012/013 원격·CLI 및 TASK-020 S1~S3 일반 로그/통합 비교/화면 불연속 예제 로컬 Pass, 지속 실앱/native·성능 후속 / 최근 실행: 2026-11-02 / EV: EV-022~026·040~042

| 단계 | 입력·동작 | 기대 결과 |
|---|---|---|
| 1 | loopback server/client, 느린 구독자, 8 MiB 원본, 불량 조각/미인증 요청 | 재현 가능한 설정/입력·예산 기록 |
| 2 | query/subscribe/replay→ACK 전 disconnect→재연결; CLI JSON/exit code/Ctrl-C | 완전 record 확인 뒤 ACK, 불명·Gap·cursor 만료 명시, reassembly/출력 bytes 상한, 비밀값 비노출 |
| 3 | 정리·카운터/원본/자원 대조 | 잔여 IO/메모리 수명 안전, 손실/미완료 범위 명시 |

네이티브 실제 소켓·TLS/권한, dot-probe 연동 예제 포함. 표시 렌더링 시간은 완료 지표와 구분.

TASK-012 하위 [EV-022](verification_evidence.md#ev-022): 원격 unit10/public3, 실제 loopback8MiB/32조각·CRC/소비 인계 ACK·Gap/Unknown·TLS/read-manage·version/auth/length/capacity/TTL/세대, File→Snapshot Query/ReadBlob3bytes·Replay/Completion 및 ACK/Unknown 모두에서 독립 파일Written을 확인했다. 두 Rust각16feature·독립core/remote consumer·RT allocator11/lint/doc/fmt·영향 Miri48 Pass. CLI JSON/exit/Ctrl-C·dot-probe/실제 관리 backend·LAN 정량 성능/전체RSS·다른 OS/native 공개 후는 미검증이며 TC 전체 완료로 표시하지 않는다.

TASK-012 후속 [EV-023](verification_evidence.md#ev-023): 연결 포화 자기 wake Red→10ms timer 대기 Green·permit 회수 뒤 재수락, 고정256B credential/길이 비교와 경계 입력, receiver gate 한도/이전 세대 handoff/연결별 예산 수명 회귀를 추가했다. 두 Rust각16feature·독립 consumer/allocator·lint/doc/fmt/proto·영향 Miri25 Pass. REV-018/019 Closed·위임에 따른 조치 검증 수락, CLI/실제 transport 재연결·실앱/LAN/RSS/native/성능은 잔여다.

TASK-013 착수 하위 [EV-024](verification_evidence.md#ev-024): ClientReceiver의 opaque 연결 identity·재연결 후 old fragment/ready handoff/ACK 차단·서버 ID 재사용·미인계 owner 실제 종료까지 예약 유지·generation/consumer 거절·invalid/foreign/중복 연결 거절 통합3개 Pass. 두 Rust workspace/default client/core consumer/lint/doc/fmt·Miri24 Pass, REV-020 첫 단위 자가 점검 Closed. 실제 transport 재연결 및 CLI JSON/exit/Ctrl-C·query→replay·dot-probe/native/성능은 미완료다.

TASK-013 현재 하위 [EV-025](verification_evidence.md#ev-025): native transport7·CLI process10·codec1·수신 수명3, 실제 8MiB32조각/CRC/인계 ACK·Gap/Unknown·TLS/권한·host 취소 후 실제 Command permit 수명·독립 파일 Query/ReadBlob→Replay start/pause/resume/seek/stop·offline query/timed replay·실제 Ctrl-C·stdout 실패 시 미ACK·출력 cap·복구/source bytes 불변을 확인했다. 두 Rust각16feature/workspace/core/default client/allocator·lint/doc/fmt/proto 두 사본·cached audit·Miri32 Pass, REV-021 RV-039~045 조치/로컬 수락 Closed다. SDK/CLI 예제·화면 API 계약은 제공했으며 실제 dot-probe 적용·다른 OS/native 공개 후T3·운영 backend/보안·LAN/RSS/PC/RT/UPS는 잔여다. 앞선 EV-022~024의 CLI/transport 미완료는 당시 이력이다. TC-007 전체 완료로 올리지 않는다.

<a id="tc-008"></a>
TASK-020 S1 [EV-040](verification_evidence.md#ev-040): 일반 경로 tracing/log 인코딩·명시 수집 연결 신규8개, 실제 scoped subscriber 5수준·own fields/JSON·문자열/수치 text·overflow/formatter failure·native capture identity/시각/중요도·포화/종료·Skipped/schema/slot 검증 Pass. 두 Rust workspace각409개/16features·독립 consumer/RT allocator·예제·fmt/clippy/doc Pass. S2 파일/DB/구독·조절 비교 및 S3 화면 불연속 예제·TASK-026 지속 실앱/PC·RT/native는 미완료다. TC 전체 Partial 유지.

TASK-020 S2 [EV-041](verification_evidence.md#ev-041): 실제 MCAP 독립 읽기45·loopback 소비 큐45·DB original numeric query10, before 수락30/skip0/DB20→after 수락15/의도적 skip15/DB할당0. session/epoch/조건 JSON 보존·DB transport Unknown·큐 Full의 미ACK/Unknown·초기 취소/기한·입력/런타임 경계 검증. 두 Rust workspace각413개, 별도 고정 실제DB각5개+CLI·정리0 Pass. 가상 session 시계의 기능 예제이며 변경 fanout의 인과적 비교는 Unavailable, S3 화면·지속 실앱/PC·RT/native 잔여로 TC 전체 Partial 유지.

TASK-020 S3 [EV-042](verification_evidence.md#ev-042): 신규8개·실제 loopback local timeout/같은 구독 재대기·서버 lease 종료 뒤 None·명시 새 TCP/구독·Gap·취소, 화면 이력 포화/연결 종료 미ACK→Unknown·실제 runtime 종료 뒤 예약0·한글 구분선·128bit ID/원 source clock·stale 호출·초기 취소/중첩 runtime 검증. 두 Rust workspace각421개(DB5개 ignore)·default/remote·fmt/clippy/doc·CLI0/4 Pass, REV-041/RV-083 Closed. S1~S3 로컬 기능만 수락하며 지속 화면/실앱·장기 tail/재구독 복원·PC/RT/UPS/성능/native는 잔여, TC 전체 Partial 유지.

### TC-008 — DB 매핑·충돌·재시도

- 관련: MS-006 / FR-004 / NFR-003·005
- 상태: Partial — TASK-019 S1/S2/S3 실제 DB·원 Delivery/완료·로컬 파일 격리 하위 Pass / 최근 실행: 2026-11-01 / EV: [EV-037](verification_evidence.md#ev-037)·[EV-038](verification_evidence.md#ev-038)·[EV-039](verification_evidence.md#ev-039). 실앱/정량 성능·환경/native 미완료

| 단계 | 입력·동작 | 기대 결과 |
|---|---|---|
| 1 | 선택 InfluxDB 실제 버전과 전용 namespace, 동일 series/timestamp 2개, timeout/부분 실패 서버 | 재현 가능한 설정/입력·예산 기록 |
| 2 | 수치·이벤트 write/query 대조→충돌/out-of-order→응답 전 단절/제한 retry | 무단 병합을 전량 성공으로 표시하지 않음, 파일 원본 유지, API ack/조회 확인/unknown 분리 |
| 3 | 정리·카운터/원본/자원 대조 | 잔여 IO/메모리 수명 안전, 손실/미완료 범위 명시 |

원본 bytes를 DB로 몰래 전송하지 않음. retry 배치 불변·queue/TTL 상한. v3 호환은 별도 프로필.

2026-11-27: 실DB 재실행 [EV-132](verification_evidence.md#ev-132)(2.9.1), v3 Core 3.12.3 호환 범위 [EV-134](verification_evidence.md#ev-134), 장시간 DB 단절 [EV-135](verification_evidence.md#ev-135)(f6a/b/c Pass).

<a id="tc-009"></a>
### TC-009 — 운영 리포트·변경·전후 비교

- 관련: MS-005 / FR-014·017 / NFR-006
- 상태: Partial — TASK-014/015/016 로컬 하위 Pass / 최근 실행: 2026-11-01 / EV: [EV-027](verification_evidence.md#ev-027)·[EV-028](verification_evidence.md#ev-028)·[EV-029](verification_evidence.md#ev-029)·[EV-030](verification_evidence.md#ev-030). TASK-017·실측/실앱을 포함한 TC 전체는 미완료. 운영 backend 하위는 [EV-044](verification_evidence.md#ev-044) 로컬 Pass

| 단계 | 입력·동작 | 기대 결과 |
|---|---|---|
| 1 | 검증 용량 없음/만료·계단 입력·counter reset·출력 정지/회복·샘플링 필터 | 재현 가능한 설정/입력·예산 기록 |
| 2 | 관측→필터/route patch→producer별 ack→before/after 비교 | 배출 뒤 카운터 정확 일치, observed/validated/estimated 분리, 손실 안정 상태는 Overloaded, 조건 차이 표시 |
| 3 | 정리·카운터/원본/자원 대조 | 잔여 IO/메모리 수명 안전, 손실/미완료 범위 명시 |

5초 이상 안정 예측 구간 오차 ≤20%, 기본 계측 처리량 overhead ≤5%는 2026-10-26 승인된 시험 목표이며 달성은 미검증임.

TASK-014 하위 실행: 수량/대상·retired 합계·counter reset/누락·301ring/시각·포화·control 부족·동시 관측 TC-009 로컬6개와 추가 allocator2개·Miri56 Pass. 조건/측정경계·미실행은 EV-027을 따른다.

TASK-015 하위 실행 [EV-028](verification_evidence.md#ev-028): 리포트14개·실제 telemetry window 연결1개·관리 allocator1024회 할당/해제0·Miri8seeds×(리포트14+계측7)=168 Pass. profile 조건/세션/유효성·Stale/누락/포화·정수 범위·폐기 안정 큐·미측정 분모·음수/0 증가율·buffer bytes/slots/출력정지·filesystem/quota/순환 보존 분리·합성12조합 step simulation 오차≤20%(5초 이상)를 검증했다. 실제 PC/RT IO 오차·비용≤5%·물리 gauge 수집/운영 backend·실앱/native는 미완료다.

REV-025 하위 조치 [EV-029](verification_evidence.md#ev-029): TooLarge/Closing/Unsupported 오진·poison reset 실패 Red2개→Green. 제출/대여 범주·raw 재시도·용량 압력 유지·합산/차분/포화·reset, actual window0~11초와 target10 complete2/failed1/dropped1/unknown1/pending2 정렬, 추가 RT allocator 할당/해제0. 계측10/리포트15/telemetry unit3개·Miri8seeds×28=224, 두 Rust16feature/consumer/workspace/lint/doc/fmt 검사14개 Pass. host 정렬·가까운 시점 혼합·시도율/고유 입력 구분과 실제 성능 미검증은 유지한다. REV-025 Closed이며 TC-009 전체는 Partial이다.

TASK-016 하위 [EV-030](verification_evidence.md#ev-030): 설정13개·비교3개·실제 MCAP writer1개·RT allocator1개 추가. old plan Busy/부분 producer ack/Conflict·기존 수락 revision/route/완료·raw guard·입력 유효성/Normal sampling/Important 우회·고정 예산/restart/닫힘/최대 revision·동시5세대/동일 base 경합을 검증했다. 전환 표본·혼합 revision Window를 거절하고 실제 before20→after10+skip10과 보고/비교를 연결했다. 입력/장비/workload/target/boundary/측정 scope 차이·자원 구간/미제공/Stale를 분리한다. source542c6e6/검사10개·두 Rust 각16feature/consumer/workspace/lint/doc/fmt·Miri496·RT 할당/해제0 Pass, REV-027 Closed. 운영 backend/CLI runtime·실앱·실측/native·TASK-017 잔여로 TC 전체는 Partial이다.

<a id="tc-010"></a>
### TC-010 — 간편 점검·선택 추천

- 관련: MS-005 / FR-016 / NFR-005·006; FR-015는 제안
- 상태: Partial — TASK-017 S1/S2·S3 host/CLI(EV-033), 생산 raw/routing·실제 loopback ACK·dot-probe export snapshot(EV-034) 하위 Pass / 최근 실행: 2026-11-01. 고정 routed RunCheck/CLI(EV-035) 하위 Pass. 지속 실앱/화면·통합 실측/native 수락은 미완료

| 단계 | 입력·동작 | 기대 결과 |
|---|---|---|
| 1 | 임시 전용 경로, 시간 10초·쓰기 32 MiB·메모리 16 MiB 예산, 수신자 부재 | 재현 가능한 설정/입력·예산 기록 |
| 2 | plan만 실행→run→예산 중 먼저 도달/취소/공간 reserve 위협 | plan에는 부하 없음, 중단 뒤 IO 정리·운영 파일 불변, 결과에 실제 범위·중단/불충분 이유 |
| 3 | 정리·카운터/원본/자원 대조 | 잔여 IO/메모리 수명 안전, 손실/미완료 범위 명시 |

TASK-017 S1 EV-031: CheckPlan 무부하·운영 파일 bytes 불변/전용 경로 미생성·선언 provenance/예산 보존·0/메모리 초과/경로 거절·시간/물리 쓰기 선도달·reserve·취소·u64 한계·수신자 부재/loopback/remote 미측정 선언5개 Pass. API 부재 Red→Green, workspace/all-features329개(문서 시험 포함)·MSRV 관련22개·fmt/clippy/rustdoc Pass. S1 당시에는 stateless 계산만 구현했고 실제 파일 실행/정리는 아래 S2에서 추가 수락했다. TC 전체는 여전히 Partial이다.

TASK-017 S2 [EV-032](verification_evidence.md#ev-032): 실제 임시 파일15개와 쓰기 backstop 내부3개 Pass. 기존 운영 bytes 보존·새 namespace·시간/쓰기/reserve/취소, 관측/시계 실패 뒤 prefix footer/sync/close, 공간 급감/정리 실패의 부분 결과, symlink/identity/foreign 파일 보존·writer 예약 회수·실제 단조 시계 확인. 원래 stop과 최종 Pass/Fail/Aborted/Inconclusive 및 원 OS 오류를 분리한다. workspace347·Rust1.96/MSRV1.85 관련40개 각각·fmt/clippy/rustdoc·Miri24 Pass. 실제 MCAP file scope이며 공간 probe는 제어 fixture다. 운영 free probe/Report·CLI·host/생산·실앱·실측/native는 후속이다.

TASK-017 S3 [EV-033](verification_evidence.md#ev-033): host3·공간 산술1·느린 probe1·실제 CLI5 신규10개. 실제 Linux statvfs·무부하 PlanCheck·Manage/단일 사용 RunCheck·원 Report/profile/만료/foreign·응답 부족 pre-IO·remote timeout pacing 취소 후 footer/sync/close/정리·기존 파일 보존·Fail/불충분 exit를 검증했다. probe 이후 시간/취소와 Inconclusive exit0 반례 Red→Green. Rust1.96 workspace357/core288·MSRV1.85 workspace357·fmt/clippy/doc/protocol/audit·Miri16 Pass, REV-031 Closed. 생산/실앱/PC/RT/UPS/장기/native·다른 OS가 남아 TC 전체 Partial이다.

TASK-017 S3 [EV-034](verification_evidence.md#ev-034): 신규 routed_check7개·Rust1.96/MSRV1.85 workspace 각364·fmt/clippy/doc/protocol/core 의존 격리·실제 app export 예제 Pass. 실제 CaptureOwner/Producer raw receipt→Router Delivery→TCP/gRPC 조립→bounded 소비 큐/ACK→원 receipt 완료·raw 회수1·외부 예약0, 큐 포화/연결 종료/큐 인계 후 ACK 불명 Unknown·입력/시간/취소 경계를 확인했다. dot-probe robot-serve 실행/종료0·원 export1618B 동일 전송. 단일 snapshot/loopback 실행 예제이며 routed RunCheck backend·지속 in-process capture/화면/전체 첫 적용·off/on 및 LAN/PC/RT/UPS/장기/native는 미완료다. [REV-032](reviews/REV-032_TASK-017_ROUTED_BRIDGE.md) Closed, 소스b196f06.


FR-015 승인 시만 unknown hardware/사용자 설정 보존/자동 적용 금지 검증. 수치는 단위 fixture이지 제품 기본값 아님.

TASK-017 S3 [EV-035](verification_evidence.md#ev-035): 고정 `register_routed/run_routed`·원 Report/source·check session/mono clock·단일 사용·메모리/target/network/worker/boundary·시계 deadline/초기 OS 오류를 client 통합7개로 검증했다. 기존 CLI→TCP→관리 권한→routed 실제 raw/ACK/원본 회수는3개로 검증(작은 응답 무실행·waiter timeout 뒤 native evidence/무수집 포함). 기존 file/ACK fault 경로 회귀와 실제 dot-probe exporter의 host 실행도 Pass다. 시계 deadline 초과 수집/최초 오류 원인 손실은 각각 Red→Green이다. 지속 실앱/화면(TASK-020/026)·통합 PC/RT/UPS/장기·native(T3) 미수락이 남아 TC 전체는 Partial을 유지한다.

<a id="tc-011"></a>
### TC-011 — UPS 옵션·기한·차단 시뮬레이션

- 관련: MS-006·007 / FR-018 / NFR-001·003
- 상태: Pass — 현재 PC generic/ext4의 승인된 UPS 시뮬레이션 하위 범위 / 최근 실행: 2026-11-02 / EV: EV-043. MS-007: RT 커널의 외부 경보 → 3초 뒤 강제 종료 [EV-118](verification_evidence.md#ev-118) 6/6 Pass, 24h RT [EV-120](verification_evidence.md#ev-120), native 3 OS CI [EV-116](verification_evidence.md#ev-116)(TASK-024)

| 단계 | 입력·동작 | 기대 결과 |
|---|---|---|
| 1 | off 및 on 계획, rank 1/2·snapshot quota·최대 미동기화량, 전달 지연/안전여유 | 재현 가능한 설정/입력·예산 기록 |
| 2 | off 통지→on 모의 신호→중복/더 이른 기한→큰 IO 중 신호→모의 차단 기한/중단·재개/복구 | off는 전이/전용 예약 없음, deadline 연장 없음, 중요 순위/부분 결과, 모의 기한 전 실제 파일 sync/부분 결과·중단 후 외부 receipt oracle 대조(ADR-011 시뮬레이션 수락) |
| 3 | 정리·카운터/원본/자원 대조 | 잔여 IO/메모리 수명 안전, 손실/미완료 범위 명시 |

2026-10-31 Human 승인 ADR-011: 실물 UPS 없이 현재 PC의 시뮬레이션 결과로 수락한다. 모의 신호 원점→모의 차단 기한 전체 약3초·전달 지연·실제 파일 sync와 복구를 기록하며 물리 전원 차단 내구성의 관측 결과로 표시하지 않는다. 2026-11-02 [EV-043](verification_evidence.md#ev-043)으로 현재 PC UPS 시뮬레이션을 실행·수락했다. 실물 UPS는 필수 입력이 아니다.


TASK-021 [EV-043](verification_evidence.md#ev-043): TC-011 신규11개·정상 종료/기한 보고 경합1개·할당1개, 두 Rust workspace각434/16features/RT allocator·fmt/clippy/doc Pass, Miri strict seeds0..7 총112 Pass. 실제 ext4의8/64MiB×전달4조건×두 Rust16조건에서8건씩 sync/복구·원 receipt/metadata/source clock/bytes·순위10→20·예약0 일치, 관측 최대1.803017545초<work 기한2.8초. child exit17·잘린 꼬리 제외·사전 외부 oracle8건·과거 completion 미복원 확인. ENOSPC/sync 실패/중복·더 이른/늦은 기한/진행 IO·raw guard/일반 종료 경합을 검증했다. 최종 snapshot 신규 수락량0의 사전 보호 범위이며 실앱·P3 동시/장기 부하·RT/다른 OS/native는 후속이다.

<a id="tc-012"></a>
### TC-012 — 플랫폼·실사용 성능·장시간 종합

- 관련: MS-007 / NFR-001~007 / 주요 FR 종단
- 상태: Partial. P1~P3 당시 근거는 EV-064~070. 루프백 포화 정량은 [EV-097](verification_evidence.md#ev-097)에 있다. 8 GiB P3·정식 P5 Pass는 [EV-103](verification_evidence.md#ev-103)이다. LAN P4 소형은 ADR-015 뒤 [EV-104](verification_evidence.md#ev-104)에서 충족됐다(Wi-Fi p99 10.86 ms). 유선 P4-bulk는 하드웨어 CRC 뒤 [EV-105](verification_evidence.md#ev-105)에서 쌍별 98.8–100.5%로 충족됐다. 장기 P6·native·3 OS는 TASK-024에 남는다. 2026-11-23: native 3 OS·파일 교환 [EV-116](verification_evidence.md#ev-116)·[EV-119](verification_evidence.md#ev-119), 정전 모의 [EV-118](verification_evidence.md#ev-118), P6 중 24h(기록·회전 부하, RT) [EV-120](verification_evidence.md#ev-120) Pass. 2026-11-23 P6 장애 주입 F1~F5 [EV-123](verification_evidence.md#ev-123)(F4 조용한 단절 1항목 Fail). 2026-11-24 TASK-024 S5로 아래 P6 하위 결과를 정리했다. 2026-11-25 조회·전송 동시 4시간(TASK-040) [EV-126](verification_evidence.md#ev-126) — 24h는 1.0.0 직전 T8. generic 커널 장기·dot-probe 조절 시나리오(TASK-026)는 남는다.

| 단계 | 입력·동작 | 기대 결과 |
|---|---|---|
| 1 | 승인된 OS/CPU/SSD/FS/NIC/제어 주기·P0 baseline, R1/P0~P6와 예산 512 MiB/2 GiB/4 GiB | 재현 가능한 설정/입력·예산 기록 |
| 2 | 현재 PC P1~P5 완전 경로 반복→P6 24시간/장애/UPS 시뮬레이션→공개 후 native/3 OS 파일 교환→dot-probe 조절 시나리오 | 요구 §12 수치·무손실 정상 부하·deadline miss 추가 0 목표·유한 자원·OS 기능 일치, 불충족별 Fail |
| 3 | 정리·카운터/원본/자원 대조 | 잔여 IO/메모리 수명 안전, 손실/미완료 범위 명시 |

#### TC-012 P6 하위 결과(TASK-024) — 2026-11-24 S5 정리

환경은 모두 이 PC(ADR-011)이며 RT 행은 `7.0.0-43-realtime`, 제어 스레드 FIFO 70·CPU 2·mlock, 대표 부하(제어 256 B 5,000건/s + 프레임 64 KiB 10건/s, 약 2.56 MB/s)다. TC-012 전체 판정이 아니라 P6·native·3 OS 하위 행이다.

| 하위 | 단계 | 근거 | 결과 | 범위 밖·남은 것 |
|---|---|---|---|---|
| native 3 OS | T3 CI 3 OS × 2 Rust | [EV-116](verification_evidence.md#ev-116) | Pass | — |
| OS 간 파일 교환 | S1 | [EV-119](verification_evidence.md#ev-119) | Pass 9/9(세 OS가 쓰고 세 OS가 읽음) | 성능·장기·전원 |
| 정전 모의(외부 경보 → 3초 뒤 SIGKILL) | S2-P | [EV-118](verification_evidence.md#ev-118) | Pass 6/6(경보 전 수락 기록 전부 존재, 손실 0) | 물리 전원 소실(페이지 캐시 유지) |
| 24시간 기록·회전 | S4 | [EV-120](verification_evidence.md#ev-120) | Pass(손실·거절·miss 0, 디스크 ≤ 링, fd 고정, RSS +328 KiB/22h는 할당기 보유로 누수 아님, 전 파일 읽기 대조) | generic 커널 장기. 조회·전송 동시 4h는 [EV-126](verification_evidence.md#ev-126), 24h는 T8 |
| 조회·전송 동시 4시간(외부 조회·구독 2·상태·이벤트 보호, 링 삭제와 겹침) | TASK-040 S2 | [EV-126](verification_evidence.md#ev-126) | Pass 12/13 — 기록·조회·상태·이벤트·남은 기록 모두 Pass. 구독 1건 Fail은 하네스 출력 상한 크기 오류(`b389360` 수정, 리허설 13/13) | 24h(T8), DB 내보내기(기능 논의) |
| 느린 파일 | S2 F1 | [EV-123](verification_evidence.md#ev-123) | Pass(거절 = 손실 보고, 해제 뒤 회복) | — |
| 느린 구독자 짧은·긴 정지 | S2 F2a·F2b | EV-123 | Pass(파일 손실 0, Gap·Disconnect 정책대로) | — |
| 공간 부족 probe 경로 | S2 F3a | EV-123 | Pass(실패 = 손실 보고 = 파일 빈칸, 회복 뒤 실패 멈춤) | 외부 압박 시 링이 자기 이력을 모두 지움(기능 논의) |
| 실제 ENOSPC | S2 F3b | EV-123 | Pass — 현재 동작 기록(D3): `IoPoisoned` 고착·RT 수락 지속, 실패 수 메모리 대조 일치 | 세션 내 회복(기능 논의) |
| 네트워크 단절 | S2 F4 | EV-123 | **Fail 1항목** — 끊김(kill)은 감지·재접속 Pass, 조용한 정지는 구독자가 감지 못함(keepalive 없음). 파일 손실 0 | keepalive(기능 논의) |
| DB 단절 | S2 F4-DB | EV-123 | 미실행 — D2로 tc_008 단기 가짜 서버 시험 갈음 | DB 장시간 단절, facade DB 출력(기능 논의) |
| 강제 종료 → 읽기 → 재시작 | S2 F5 | EV-123 | Pass 6/6(sync 하한 ≤ 복구 ≤ 수락 상한, 빈칸 0) | `.active` 자동 복구(기능 논의) |

공통: 모든 행에서 제어 루프 deadline miss 0. 기능 논의 안건은 `project_state.md` 다음 시작점 1에 모았다.

P3 최소60초 및 RAM2배 이상, 마지막 sync까지 시간 포함. P4 receiver ACK, P5 P3동시. ADR-011로 실제 장치 시험은 현재 PC 실측으로 대체하고 native는 공개 완료 후 진행한다. 일반/RT는 부팅한 커널별로 기록하며 실행 안 한 조합은 미검증이다.

<a id="tc-013"></a>
### TC-013 — 통합 접점·preset·레시피

- 관련: MS-008 / FR-001·003·008·012·013·015(장비 측정)·016 / NFR-001·004·005·006·008
- 상태: Partial — 기존 facade·auto preset·레시피 로컬 Pass([EV-071](verification_evidence.md#ev-071), [EV-075](verification_evidence.md#ev-075), [EV-081](verification_evidence.md#ev-081)). 최근 실행: 2026-11-16 REV-055 이벤트 rollback·만료·IO panic 하위 시험([EV-082](verification_evidence.md#ev-082)). TASK-034 실행 중 설정 변경은 저장 ADR 뒤, native·장기·실앱은 기존 이월.

| 단계 | 입력·동작 | 기대 결과 |
|---|---|---|
| 1 | preset·`Sizing` 상위 입력·명시 설정, 부족 예산·사용자 고정 값·미측정 장비 항목 | 재현 가능한 설정/근거 기록, 부족 항목·부족량 설명 |
| 2 | builder→start→typed/RT 기록→회전/sync→shutdown(정상·기한 초과·IO 실패·worker panic), auto preset 측정→프로필 저장→적용 | RT 무대기·할당0 유지, 손실/미확인 범위 보고, 과신 추천·자동 적용·고정 값 덮어쓰기 없음, TASK-023 정식 결과 대비 추정 오차 기록 |
| 3 | 레시피 L1~L3·api-consumer·접점 크기 측정, 정리·자원 대조 | support 모듈 없이 동작, NFR-008 승인 수치 충족, 공개 API 변경 감지, 잔여 IO/메모리 수명 안전 |

#### TC-013 facade 하위 시나리오(TASK-027) — 2026-11-05

ADR-012·API §18 승인에 따른 S2/S3 첫 실패 시험이다. 성능 수치는 TASK-023 S2/S3 범위다.

| ID | 입력·동작 | 기대 결과 |
|---|---|---|
| F1 | support 코드 없이 builder→start→`try_log`→`shutdown` | 최종 file·directory sync까지 Closed, 독립 판독으로 원 metadata·payload 일치 |
| F2 | `try_log`·`producer()` 뷰 생성 구간 allocator guard | 할당·해제 0, Arc clone 0 |
| F3 | Writer Drop: ① Logger 동작 중 ② shutdown 반환 뒤 ③ Logger Drop 뒤 | 세 순서 모두 Drop thread에서 할당·해제 0, 자원은 host/reaper가 management thread에서 해제 |
| F4 | 기한 초과 shutdown(느린 sink) | `Incomplete`와 미확인 producer 범위 보고, `pending.wait` 뒤 Closed, IO·guard 강제 해제 없음 |
| F5 | IO 실패(쓰기·sync)·worker panic | 실패/Unknown 분리 보고, `worker_failed`, 이후 `try_log`는 `Closing`, owner 해제는 management thread |
| F6 | 손실 값 누락(sync 주기·기한·메모리)·예산 부족 | `start()`가 빠진/부족 항목과 부족량을 들어 거절, 부분 시작 자원 없음 |
| F7 | `shutdown` 없이 Logger Drop | `drop_deadline` 안에서 최종 sync 완료, 기한 초과 시 detach |
| F8 | `take_writer` 중복·미등록 channel·타입 불일치 | `AlreadyTaken`·`LookupError`·`SchemaMismatch` |
| F9 | `health()`: 정상·유휴, 출력 디렉터리 소실, continuous 보존 가득(S3a) | `Running`과 출력별 `since_sync`(첫 sync 전 `None`, 유휴에도 갱신), `Failed(IoPoisoned)`, `Degraded(RecordsFailed)`와 실패 기록 수. 측정 안 된 값은 0이 아님 |
| F10 | `telemetry()` 선택 계측(S3a) | 꺼짐은 `None`, 켜면 1초 표본의 capture 수락 수가 실제 기록 수와 일치 |
| F11 | `worker_cpus` Required·미허용 CPU(S3a) | host·IO thread 모두 지정 CPU로 제한·`affinity = Some(true)`, 미허용 CPU는 `start()` 거절·namespace 없음 |
| F12 | `tracing(topic, min, quota)`·sink를 `tracing`/`log`로 사용, slot 초과·formatting 중 재진입, 미선언(S3b) | 최소 level 이상만 원 level·JSON으로 기록, 초과·재진입은 교착 없이 버리고 `tracing_dropped`에 계수, shutdown이 살아 있는 sink의 writer를 회수(`writers_outstanding` 0), 미선언은 `Unknown`·`None` |
| F13 | `remote(ServerConfig)`로 gRPC 구독·GetStatus·미지원 요청, 구독 중 shutdown(클라이언트 정지 상태), remote 한도 예산 초과, 사용 중 포트(S3c) | 첫 output이 쓴 기록 사본을 원 channel·payload로 수신, Status revision 1(telemetry 켜면 `dot_logger.status.v1`), ReadBlob은 Unsupported, shutdown 4초 미만·성공·listener 닫힘, 예산 초과는 `Budget{Total}`·bind 실패는 `StartError::Remote`이고 디렉터리 없음 |
| F14 | 명시 메모리 부족(다중 writer·raw·출력 2개·telemetry 포함 형태)(TASK-028 S1a) | 보고된 `required`로 시작·종료 성공, 1바이트 적으면 같은 `required`로 거절 — 보고값이 정확하고 충분 |
| F15 | `Preset::{control, sensor, black_box}`·custom `Sizing`·사용자 값 혼합·부하 대비 메모리 부족, `plan()`(TASK-028 S1b) | 비어 있는 손실 값만 채우고 `preset_filled`에 기록, 사용자 값 유지, slot = ⌈rate×흡수×1.25⌉, 메모리 = 요구량+10%, 부족은 plan·start가 같은 `required`로 거절, plan은 결정적·파일 없음 |
| F16 | 출력 2개에 `channel_with(.., ChannelOptions::new().outputs(&[i]))`·기본 채널·빈/범위 밖/중복 선택(TASK-023 S2a) | 선택한 출력에만 기록, 기본은 모든 출력, 잘못된 선택은 plan/start `InvalidOutputs`·파일 없음, 한 생산자의 기록을 전혀 받지 않는 출력도 주기·종료 sync 성공(발견 ①) |
| F17 | slot 16 writer를 1.5초 무제한 부하·sync 50 ms(TASK-023 S2b 발견 ②④) | 부하 중 마지막 1초 안에 주기 sync 성공, 필수 target 폐기 0, `sync_failed` 없음·성공 종료 |
| F18 | 64 MiB continuous 출력에 8B 기록 20만 건(TASK-023 S2b 발견 ⑥) | 기록당 상한 추정으로 작아진 segment가 10개를 넘어도 failed 0·성공 종료(설정 보존 바이트가 한도) |
| F19 | `Calibration::run` — 쓰기·시간 한도, disk reserve 부족, 취소, 측정 파일 정리, 읽을 수 없는 host 값(TASK-028 S2) | 먼저 닿은 한도로 멈추고 사유 기록, reserve로 블록 하나도 못 쓰면 거절·파일 없음, 취소·실패에도 측정 파일 없음, 처리량·IO 정체는 Observed, 지속 처리량은 Estimated(가정 명시), 못 읽은 값은 Unavailable(0 아님) |
| F20 | `Sizing::profile` 적용·JSON 저장/읽기 왕복·잘못된 형식/버전, 사용자 `.absorb` 고정, 메모리·부하 초과(TASK-028 S2) | 흡수 = max(기존, ⌈최대 정체×2⌉)이고 사용자 흡수는 유지, 왕복 동일·기존 파일 덮어쓰기 거절·잘못된 형식은 오류, 초과는 `plan().warnings`에 항목·수치로 남고 시작은 막지 않음, 프로필 없으면 S1과 같은 plan |
| F21 | `scripts/check-integration-surface.py`: rustdoc JSON(nightly-2026-10-26) `dot_logger::logger` 표면 snapshot·이름 있는 항목 수, `examples/recipes/` L1·L2·L3(tracing·remote) rustfmt·금지 항목·줄/개념 계수·실행(TASK-029 S1·S2) | 이름 있는 항목 ≤ 60, snapshot과 다르면 diff와 함께 실패, L1 ≤ 20줄·≤ 6개념, L2 ≤ 40줄·≤ 10개념, L3 L1 대비 +6줄 이하, support·`unsafe`·사용자 수명·`thread::scope`·메모리 분할 0, 모든 레시피 성공 종료 |
| F22 | `Shutdown::is_success()` — 정상 Closed, 기한 초과 Incomplete, 파일 실패 Closed(TASK-029, API §20.3) | 정상만 true, Incomplete·실패 Closed는 false, `FacadeReport::is_success`와 같은 판정 |

<a id="tc-014"></a>
### TC-014 — 표준 MCAP 판독·원격 시각화

- 관련: MS-009 / FR-003·005·006·010·014·016·017 / NFR-001·006·007·008
- 상태: **Pass(로컬, 2026-11-21 MS-009 마감)**. native 실행은 GAP-004(T3)에 남는다. TASK-030·035의 파일·손실은 EV-077·082~090. TASK-031 S2 실제 viewer와 Lichtblick 라이브, 종료/포화/자원 반환 로컬 Pass([EV-092](verification_evidence.md#ev-092)). S3 새 native 파일 및 복구 사본 재생([EV-093](verification_evidence.md#ev-093)), Query/ReadBlob·이동·배속·Lichtblick 원격 재생([EV-094](verification_evidence.md#ev-094)) 로컬 Pass. 구독 교체·스냅샷 만료·등록 검증 회귀는 [EV-095](verification_evidence.md#ev-095). Foxglove Desktop 실시간·원격 기록 재생 [EV-096](verification_evidence.md#ev-096) 및 루프백 포화 정량 [EV-097](verification_evidence.md#ev-097) 확인. T7 P3·P5([EV-103](verification_evidence.md#ev-103)), LAN P4([EV-104](verification_evidence.md#ev-104)·[EV-105](verification_evidence.md#ev-105)) Pass. TASK-031 수락(2026-11-21). TASK-032 S2 대시보드 상태 화면(값 상태 보존·연결 끊김·권한 없음) 로컬 Pass([EV-107](verification_evidence.md#ev-107)), S3 snapshot 비교·계획 미리보기 로컬 Pass([EV-108](verification_evidence.md#ev-108)), REV-070 조치([EV-109](verification_evidence.md#ev-109)). TASK-032 수락(2026-11-21).

| 단계 | 입력·동작 | 기대 결과 |
|---|---|---|
| 1 | native `dot-logger/standard/2` 파일·구형 profile 거절·사용자 schema(protobuf 등), 원격 서버 loopback/TLS 설정 | 재현 가능한 설정/입력 기록 |
| 2 | native 파일을 독립 MCAP reader·Foxglove 계열 도구로 판독, viewer 실시간 구독(느린 소비자·Gap·서버 종료·재연결)·Query/Replay, 대시보드 status/report/compare(연결 끊김·권한 없음) | 사용자 payload 원문 일치 디코딩·Envelope 필드 보존 위치/손실 명시, Gap/Unknown 표시, Unavailable/Stale을 0·정상으로 표시하지 않음, 로봇 프로세스 무변경 |
| 3 | viewer 종료·정리·카운터 대조 | 원격 구독 자원 실제 해제, 유한 자원, 미확인 범위 명시 |

#### TASK-030 S2 B 하위 시나리오 — 2026-11-17

근거: [EV-084](verification_evidence.md#ev-084), `tc_016_revision.rs` 8개·CLI 4개 및 기존 query/replay/retention/allocator 회귀. TC-014/MS-009 전체 완료를 뜻하지 않는다.

| 입력·동작 | 기대 결과 |
|---|---|
| 두 producer의 실제 delivery r1→r2→r1→r2·배치·sync work | 파일 4개에 원 receipt/revision/payload 보존, 도착 순서 유지, 별도 범위 sync만 Synced |
| 명시 revision budget·다른 router/target/등록/중복 sequence | 유효한 같은 router만 회전, 잘못된 record/budget은 IO 전 거절 |
| event·active pin이 revision을 걸친 파일 보호, max_segments 포화 | 보호 파일 삭제 없이 capacity, 기존 active 보존, 실제 해제 후 회전 가능 |
| 이전 publish 뒤 새 create/header/첫 pair 실패 | 이전 파일 유지, output poison·Drop IO 0, appended/written/reported prefix 정확 |
| source별 revision/sequence·여러 revision blob/replay·중복 receipt | identity 대조, 원 payload/시간/정렬 유지, 중복 receipt와 Header-only nonzero prefix 거절 |
| manifest v2·v1/전역 revision/중복 path·파일 identity 불일치 | v2만 수락, 잘못된 선언은 입력 오류·파일 불일치는 손상, 부분 snapshot 반출 0 |
| 여러 revision 파일 복구·전체 파일/바이트/기록 한도·뒤 파일 손상 | 독립 새 파일·원 revision/receipt와 sequence 보존, 앞 완료 결과 유지·개별 prefix 보고·덮어쓰기 금지 |

#### TASK-035 S2 C 하위 시나리오 — 2026-11-17

근거: [EV-085](verification_evidence.md#ev-085), `loss::tests` 4개·TC-017 14개·CLI4개·allocator1개 신규 및 기존 native/query/replay/retention 회귀. TC-014/MS-009 전체 완료와 GUI 판독은 별도다.

REV-059 후속 [EV-086](verification_evidence.md#ev-086): 완전 chunk 출력 한도·prefix finish/sync·루트 메타 InvalidRecord, 회전 Baseline/초기 replica/최신 꼬리·multipart time window, 종료 중 encode/Deadline·watermark, 초기 reader 등록 검증을 보강했다. 두 Rust 각672 Pass·5 ignored·Miri7·RT20 Pass. TC-014/MS-009 전체·GUI/호출 비용·커버리지 최종 판정은 미완료다.

D runtime 후속 [EV-087](verification_evidence.md#ev-087): facade set_channel/refresh·쉬는 held/tracing/반납 ack·Busy/Invalid/Closing/Failed, native r1/r2/r3·누적 Policy6건·예약 topic namespace 생성 전 거절, telemetry off/on 원격 ApplyConfig→로컬 변경·실제 payload/revision을 확인했다. f38~f44·logger 내부3·remote1·rustdoc1 신규, allocator refresh/skip0을 보강했다. E GUI/호출 비용/최종 커버리지·UC는 별도다.

| 입력·동작 | 기대 결과 |
|---|---|
| telemetry off·Capacity retry3·나중 수락·raw 대여/제출·encode 오류 | 시도별 누적·대여 미귀속·encode1회, telemetry reset에도 epoch/counter 유지 |
| level/sampling·명시 NoRoute·Unknown guard·공유 report256개/4thread·반복 report | skip 별도·원래 target assignment 최초1회·원자 갱신 유실/중복0 |
| control count/index 포화·회전 capacity·final 예약 | 기존 active/counter 보존, 누적 count3/delta3와 coalesced, 명시 상한 초과0 |
| part 누락·MAX/overflow·observer 감소·다중 출력 replica | 누적 증거 보존, 부정확 delta 없음, session/epoch/origin별 비교·합산0 |
| chunk 후반 잘못된 control·CRC 정상 observer 변조 | chunk 전체 거절, 앞 사용자 pair 반출0, 복구 prefix/InvalidRecord 명시 |
| baseline/periodic/final·미반납 writer·전 출력 IO 실패 | control에 가짜 사용자 identity 없음, 증명된 quiescence만 tail 확인, 저장 watermark 밖 RAM은 미관측 |
| 같은 sequence/다른 target의 loss-only CLI·복구 전체 part 상한 | explicit target 대조·사용자 fanout 미재생·replica 비합산·원 보고/시각 보존·부분 한도 보고 |
| 고정 control required-1/exact·RT guard·encoder/query 임시 할당 | 대여 전 부족 거절/정확 수락·RT 할당/해제0·각 예약 안 peak·최종 반환 |

#### ADR-013 E 최종 통합 — 2026-11-18

[EV-088](verification_evidence.md#ev-088)에서 facade의 runtime 설정·tracing 경합/복구(TC-013), native 파일 손상·조회·재생·손실·Foxglove 판독(TC-014) 하위를 최종 수락했다. MS-009의 viewer와 대시보드 시나리오는 TASK-031·032가 소유한다.

#### ADR-013 예약 토픽 개정 — 2026-11-18

[EV-090](verification_evidence.md#ev-090)은 `.logger/meta`·`.logger/loss` 및 `standard/2` 기록, 예약 토픽 충돌, 이전 개발용 `standard/1`의 판독·복구 거절, CLI와 Foxglove 실제 판독을 확인한다.

### TC-015 — 출력 구성·네트워크 전용·전송 스위치

- 관련: MS-013 / FR-019a·020·021·022·023 / NFR-001·008·009·010, ADR-017~019
- 상태: **단계 0~4 Pass**(TASK-048·049·050 Done 2026-12-03, TASK-051 Done 2026-12-04, TASK-052 Done 2026-12-18), 단계 5 Not Run(2026-11-28 등록). 단계별 Red 시험의 원본은 [MS-013 §8.1](../04_implementation/milestones/MS-013.md#81-시험-단계별-red-먼저)이고, 이 표는 단계와 Task를 연결한다.

| 단계 | 입력·동작 | 기대 결과 |
|---|---|---|
| 0 (TASK-048) | 지금 코드의 대표 구성 골든, spike ①~⑤, H6 프로필 | 골든 Pass, spike 판정 기록, H6 1차 go/no-go |
| 1 (TASK-049) | core `Route.observe`, §5.1 경우표 ①~⑤, 격리 계측 | 골든·기존 facade 회귀 수정 없이 Pass, 최대 보유 턴 0, 구독 정상/정지에서 파일 결과 동일 |
| 2 (TASK-050) | 조합 3종·출력 0개·`remote` 동시, 네트워크 전용, §5.4 회계 중단점, §5.9 판정표·모드 4종 | 로거 파일 0, 회계 등식·정확히 1회 정산, `Closed`·`files_complete()`·`is_lossless()`가 모드 표와 일치, `Health.durability` |
| 3 (TASK-051) | 병합표, 같은 바이너리 + 파일 3개, 교체 + 숫자 index, 오류 노출, feature 조합 | 같은 내용이면 같은 `Plan`, 명시 거절, 원문·값 미노출 |
| 4 (TASK-052) | §5.6 명령 결과표·End 수치·순서표·구독 상태 표, wire 호환 행렬 | 명령마다 결과 하나, epoch 판별, 표시 요청 구독만 새 frame, 옛 client 불변 |
| 5 (TASK-053) | 기록 크기 5종 무손실 최고 속도, H6 확정 | 조건 표 공개(NFR-009), H6 0.8P·포화 감소 ≤ 10% |

## 3. 요구사항–설계–구현–테스트 추적 체크리스트

**2026-11-13 갱신:** [완료 기준 변경](quality_gate.md#2026-11-13-taskms-완료-기준-변경--human-결정)으로 MS-002~006·008의 구현·시험 칸을 체크하고, TASK-026 칸을 MS-007로 옮겼다. MS-007에서 Done Task(TASK-022·023)만 있는 구현 칸도 체크했다. 「상태/공백」 열 앞부분은 이 기준으로 다시 쓴 남은 칸이고, 「이전:」 뒤는 당시 기록이다. native·장기·실사용처 시험은 계속 Not Run이다([EV-078](verification_evidence.md#ev-078)).


각 행의 MS/TASK/TC 링크는 계획과 현재 근거를 구분한다. TASK-002는 Human 리뷰·로컬/native CI 완료(EV-001, 2026-10-27)로 Done이지만 해당 MS 전체 시나리오·환경이 남아 있으므로 MS 전체 체크는 유지한다. 요구별 여러 MS의 칸은 각각 체크해 부분 완료를 유지한다. FR-015는 Must에서 제외하되 행은 유지한다(2026-11-04 장비 측정 auto preset만 선택 기능으로 TASK-028 S2 포함, 질문 프리셋은 제안). ADR-008·009 및 상세 기준선 승인에 따라 설계 검토 칸만 체크했다. 제품 구현·테스트의 MS 전체 칸은 계속 미완료다.

| 요구사항 | 의도·AC | 상세설계 | 설계 검토 | 구현 체크 — MS/TASK·코드 근거 | 테스트 체크 — MS/TC·EV | 상태/공백 |
|---|---|---|---|---|---|---|
| INT-001 | 기록 활용과 운영 조절의 전체 가치 | [설계](../03_design_artifacts/domain_model.md#1-규모에-맞춘-아키텍처) | [x] 기준선 승인 | MS-001: 설계 완료([TASK-001](../04_implementation/tasks/TASK-001.md)); 제품 구현 해당 없음<br>[x] MS-006: [TASK-020](../04_implementation/tasks/TASK-020.md)<br>[ ] MS-007: [TASK-026](../04_implementation/tasks/TASK-026.md)<br>[x] MS-007: [TASK-025](../04_implementation/tasks/TASK-025.md) | MS-001: [설계 리뷰 완료](quality_gate.md); 제품 TC 실행 해당 없음<br>[x] MS-002: [TC-001](#tc-001)<br>[x] MS-007: [TC-001](#tc-001)·[EV-110](verification_evidence.md#ev-110)(로컬; native는 TASK-024)<br>[x] MS-004: [TC-007](#tc-007)<br>[x] MS-006: [TC-007](#tc-007)<br>[x] MS-005: [TC-009](#tc-009)<br>[ ] MS-007: [TC-012](#tc-012) | 2026-11-13: 남은 칸 — 구현 MS-007(TASK-026), 구현 MS-007(TASK-025), 시험 MS-007(TC-001), 시험 MS-007(TC-012) · 이전: 설계 승인·코드/EV 없음 |
| FR-001 | 재사용 라이브러리/수명주기·US-001 AC1 | [설계](../03_design_artifacts/interface_contract.md#13-상세-api-설계안) | [x] 기준선 승인 | [x] MS-002: [TASK-002](../04_implementation/tasks/TASK-002.md)(구성 코드 구현·Human 리뷰 승인), [TASK-006](../04_implementation/tasks/TASK-006.md)<br>[x] MS-004: [TASK-013](../04_implementation/tasks/TASK-013.md)<br>[x] MS-006: [TASK-020](../04_implementation/tasks/TASK-020.md)<br>[ ] MS-007: [TASK-026](../04_implementation/tasks/TASK-026.md)<br>[x] MS-007: [TASK-025](../04_implementation/tasks/TASK-025.md) | MS-001: [설계 리뷰 완료](quality_gate.md); 제품 TC 실행 해당 없음<br>[x] MS-002: [TC-001](#tc-001)(TASK-002 하위 [EV-001](verification_evidence.md) 로컬/native CI Pass; 전체 미완료)<br>[x] MS-007: [TC-001](#tc-001)·[EV-110](verification_evidence.md#ev-110)(로컬; native는 TASK-024)<br>[x] MS-002: [TC-003](#tc-003)<br>[x] MS-004: [TC-007](#tc-007)<br>[x] MS-006: [TC-007](#tc-007) | 2026-11-13: 남은 칸 — 구현 MS-007(TASK-026), 구현 MS-007(TASK-025), 시험 MS-007(TC-001) · 이전: TASK-002 Done·EV-001 / Human 리뷰·native CI Pass(2026-10-27); 후속 범위 잔여 ; TASK-006 구현·RV-001~005 수정 [EV-009](verification_evidence.md#ev-009) 로컬 Pass(Human 승인/native 대기); TASK-013 [client](../../crates/dot-logger-client/src/lib.rs)/[CLI](../../crates/dot-logger-cli/src/main.rs)·[EV-025](verification_evidence.md#ev-025) 로컬 구현/위임 수락 완료(native/실앱·성능 잔여, MS 전체 체크 유지) |
| FR-002 | 로그·수치·원본·US-001 AC2 | [설계](../03_design_artifacts/data_model.md#1-논리-스키마) | [x] 기준선 승인 | [x] MS-002: [TASK-003](../04_implementation/tasks/TASK-003.md), [TASK-004](../04_implementation/tasks/TASK-004.md)<br>[x] MS-003: [TASK-007](../04_implementation/tasks/TASK-007.md)<br>[x] MS-006: [TASK-020](../04_implementation/tasks/TASK-020.md)<br>[ ] MS-007: [TASK-026](../04_implementation/tasks/TASK-026.md) | [x] MS-002: [TC-002](#tc-002)<br>[x] MS-003: [TC-004](#tc-004)<br>[x] MS-004: [TC-007](#tc-007)<br>[x] MS-006: [TC-007](#tc-007) | 2026-11-13: 남은 칸 — 구현 MS-007(TASK-026) · 이전: TASK-003 EV-002 로컬/native Pass; TASK-004 원본 구현·[EV-003](verification_evidence.md#ev-003--task-004-원본-풀수명반환) 로컬 Pass(Human 리뷰 승인/native 대기); 후속 범위 잔여  ; TASK-007 [storage](../../crates/dot-logger/src/storage/mod.rs)·[EV-011](verification_evidence.md#ev-011) 로컬 Pass·Human 승인(native 대기); TASK-008 [EV-012](verification_evidence.md#ev-012)·[EV-013](verification_evidence.md#ev-013) 회전/보존·리뷰 조치 로컬 Pass(Human 구현 승인/native·실측 잔여) |
| FR-003 | 파일·완료·복구·US-002 AC2~4 | [설계](../03_design_artifacts/data_model.md#3-인덱스동시-읽기회전) | [x] 기준선 승인 | [x] MS-002: [TASK-006](../04_implementation/tasks/TASK-006.md)<br>[x] MS-003: [TASK-007](../04_implementation/tasks/TASK-007.md), [TASK-008](../04_implementation/tasks/TASK-008.md), [TASK-009](../04_implementation/tasks/TASK-009.md)<br>[x] MS-009 표준 파일·손실: [TASK-030](../04_implementation/tasks/TASK-030.md), [TASK-035](../04_implementation/tasks/TASK-035.md) | [x] MS-002: [TC-003](#tc-003)<br>[x] MS-003: [TC-004](#tc-004)<br>[x] MS-003: [TC-005](#tc-005)<br>[x] MS-009 표준 파일·손실: [TC-014](#tc-014)·[EV-088](verification_evidence.md#ev-088) | 2026-11-13: 모든 MS 칸 완료 · 이전: 설계 승인 ; TASK-006 구현·RV-001~005 수정 [EV-009](verification_evidence.md#ev-009) 로컬 Pass(Human 승인/native 대기)  ; TASK-007 [storage](../../crates/dot-logger/src/storage/mod.rs)·[EV-011](verification_evidence.md#ev-011) 로컬 Pass·Human 승인(native 대기); TASK-008 [EV-012](verification_evidence.md#ev-012)·[EV-013](verification_evidence.md#ev-013) 회전/보존·리뷰 조치 로컬 Pass(Human 구현 승인/native·실측 잔여)  ; TASK-009 [recovery](../../crates/dot-logger/src/storage/recovery.rs)·[EV-014](verification_evidence.md#ev-014)·[EV-015](verification_evidence.md#ev-015) 복구/IO 장애·리뷰 조치 로컬 Pass·Human 승인(native·장비 잔여) |
| FR-004 | 시계열 DB·US-003 AC2~4 | [설계](../03_design_artifacts/data_model.md#5-db-projection과-장애-의미) | [x] 기준선 승인 | [x] MS-006: [TASK-019](../04_implementation/tasks/TASK-019.md)<br>[ ] MS-007: [TASK-026](../04_implementation/tasks/TASK-026.md) | [x] MS-006: [TC-008](#tc-008) | 2026-11-13: 남은 칸 — 구현 MS-007(TASK-026) · 이전: [S1~S3](../../crates/dot-logger/src/adapters/influxdb/mod.rs)·[EV-037](verification_evidence.md#ev-037)/[038](verification_evidence.md#ev-038)/[039](verification_evidence.md#ev-039) 로컬 기능 Pass; 실앱/정량 성능/환경·native 잔여 |
| FR-005 | 기록 조회·US-003 AC2/5 | [설계](../03_design_artifacts/interface_contract.md#14-조회재생원격-계약안) | [x] 기준선 승인 | [x] MS-004: [TASK-010](../04_implementation/tasks/TASK-010.md), [TASK-012](../04_implementation/tasks/TASK-012.md), [TASK-013](../04_implementation/tasks/TASK-013.md)<br>[ ] MS-007: [TASK-026](../04_implementation/tasks/TASK-026.md)<br>[x] MS-009 native 파일 조회: [TASK-030](../04_implementation/tasks/TASK-030.md) | [x] MS-004: [TC-006](#tc-006)<br>[x] MS-004: [TC-007](#tc-007)<br>[x] MS-006: [TC-007](#tc-007)<br>[ ] MS-007: [TC-012](#tc-012)<br>[x] MS-009 native 파일 조회: [TC-014](#tc-014)·[EV-088](verification_evidence.md#ev-088)<br>[x] MS-009 S3 원격 기록 조회: [EV-094](verification_evidence.md#ev-094)·[EV-096](verification_evidence.md#ev-096) | 2026-11-13: 남은 칸 — 구현 MS-007(TASK-026), 시험 MS-007(TC-012) · 이전: 설계 승인·코드/EV 없음  ; TASK-010 [query](../../crates/dot-logger/src/query/mod.rs)·[EV-016](verification_evidence.md#ev-016) 조회/읽기 수명 로컬 Pass(Human 구현 승인/native·실측 잔여)  ; TASK-012 [remote](../../crates/dot-logger/src/adapters/remote/mod.rs)·[EV-022](verification_evidence.md#ev-022) gRPC/수신ACK/host bridge·예산·TLS 로컬 Pass(Human 리뷰/native·실앱·성능 후속); TASK-013 [client](../../crates/dot-logger-client/src/lib.rs)/[CLI](../../crates/dot-logger-cli/src/main.rs)·[EV-025](verification_evidence.md#ev-025) 로컬 구현/위임 수락 완료(native/실앱·성능 잔여, MS 전체 체크 유지) |
| FR-006 | Rust API+CLI·기존 화면 연동 | [설계](../03_design_artifacts/ui_spec.md#2-명령-후보와-결과) | [x] 기준선 승인 | [x] MS-004: [TASK-012](../04_implementation/tasks/TASK-012.md), [TASK-013](../04_implementation/tasks/TASK-013.md)<br>[x] MS-006: [TASK-020](../04_implementation/tasks/TASK-020.md)<br>[ ] MS-007: [TASK-026](../04_implementation/tasks/TASK-026.md)<br>[x] MS-009: [TASK-031](../04_implementation/tasks/TASK-031.md), [TASK-032](../04_implementation/tasks/TASK-032.md) | [x] MS-004: [TC-007](#tc-007)<br>[x] MS-006: [TC-007](#tc-007)<br>[x] MS-009 S2 실시간: [EV-092](verification_evidence.md#ev-092)·[EV-096](verification_evidence.md#ev-096)<br>[x] MS-009 viewer/대시보드 전체: [TC-014](#tc-014)·[EV-107](verification_evidence.md#ev-107)·[EV-108](verification_evidence.md#ev-108)·[EV-109](verification_evidence.md#ev-109) | 2026-11-21: MS-009 viewer·대시보드 칸 완료(TASK-031·032, EV-092~109). 남은 칸 — 구현 MS-007(TASK-026) · 2026-11-13 이전: 설계 승인·코드/EV 없음  ; TASK-012 [remote](../../crates/dot-logger/src/adapters/remote/mod.rs)·[EV-022](verification_evidence.md#ev-022) gRPC/수신ACK/host bridge·예산·TLS 로컬 Pass(Human 리뷰/native·실앱·성능 후속) ; TASK-013 [client 수신 수명](../../crates/dot-logger-client/src/receiver.rs)·[EV-024](verification_evidence.md#ev-024) 첫 단위 Pass(transport/CLI 후속); TASK-013 [client](../../crates/dot-logger-client/src/lib.rs)/[CLI](../../crates/dot-logger-cli/src/main.rs)·[EV-025](verification_evidence.md#ev-025) 로컬 구현/위임 수락 완료(native/실앱·성능 잔여, MS 전체 체크 유지) ; MS-006 TASK-020 [화면 예제](../../crates/dot-logger-client/examples/dot_probe_tail.rs)·[EV-042](verification_evidence.md#ev-042) 로컬 Pass, TASK-026/환경·native 잔여 ; 2026-11-04 viewer·대시보드 범위 확장(MS-009) 계획 |
| FR-007 | 중요/동등 정책·US-001 AC3/4 | [설계](../03_design_artifacts/domain_model.md#4-수집소유권회수의-상세안) | [x] 기준선 승인 | [x] MS-002: [TASK-003](../04_implementation/tasks/TASK-003.md), [TASK-005](../04_implementation/tasks/TASK-005.md)<br>[x] MS-008 facade 중요도: [TASK-034](../04_implementation/tasks/TASK-034.md)<br>[x] MS-009 파일 내 손실: [TASK-035](../04_implementation/tasks/TASK-035.md) | [x] MS-002: [TC-002](#tc-002)<br>[x] MS-002: [TC-003](#tc-003)<br>[x] MS-008 facade 중요도: [TC-013](#tc-013)·[EV-088](verification_evidence.md#ev-088)<br>[x] MS-009 파일 내 손실: [TC-014](#tc-014)·[EV-088](verification_evidence.md#ev-088) | 2026-11-13: 모든 MS 칸 완료 · 이전: TASK-003 Done·[EV-002](verification_evidence.md#ev-002--task-003-소형-수집예약일반-대기) 로컬/native Pass / Human 리뷰 승인·후속 범위 잔여 ; TASK-005 구현·[EV-004](verification_evidence.md#ev-004--task-005-분배출력-격리예산) 로컬 Pass(Human 리뷰 승인/native 대기) |
| FR-008 | RT 무대기·일반 기한 대기 | [설계](../03_design_artifacts/interface_contract.md#13-상세-api-설계안) | [x] 기준선 승인 | [x] MS-002: [TASK-003](../04_implementation/tasks/TASK-003.md) | [x] MS-002: [TC-002](#tc-002) | 2026-11-13: 모든 MS 칸 완료 · 이전: TASK-003 Done·[EV-002](verification_evidence.md#ev-002--task-003-소형-수집예약일반-대기) 로컬/native Pass / Human 리뷰 승인·후속 범위 잔여 |
| FR-009 | 별도 중요도/레벨 mapping | [설계](../03_design_artifacts/interface_contract.md#17-첫-검증-구성과-상세-리뷰-경계) | [x] 기준선 승인 | [x] MS-002: [TASK-003](../04_implementation/tasks/TASK-003.md)<br>[x] MS-005: [TASK-016](../04_implementation/tasks/TASK-016.md)<br>[x] MS-008 runtime 레벨·중요도: [TASK-034](../04_implementation/tasks/TASK-034.md) | [x] MS-002: [TC-002](#tc-002)<br>[x] MS-005: [TC-009](#tc-009)<br>[x] MS-008 runtime 레벨·중요도: [TC-013](#tc-013)·[EV-088](verification_evidence.md#ev-088) | 2026-11-13: 모든 MS 칸 완료 · 이전: TASK-003 Done·[EV-002](verification_evidence.md#ev-002--task-003-소형-수집예약일반-대기) 로컬/native Pass / Human 리뷰 승인·후속 범위 잔여 ; TASK-016 [EV-030](verification_evidence.md#ev-030) 설정/비교 로컬 수락(source542c6e6)·REV-027 Closed, 운영 backend/실측/native/실앱 잔여 |
| FR-010 | 자체 시간 재생·US-003 AC1/5 | [설계](../03_design_artifacts/interface_contract.md#14-조회재생원격-계약안) | [x] 기준선 승인 | [x] MS-004: [TASK-011](../04_implementation/tasks/TASK-011.md), [TASK-013](../04_implementation/tasks/TASK-013.md)<br>[ ] MS-007: [TASK-026](../04_implementation/tasks/TASK-026.md)<br>[x] MS-009 native revision 재생: [TASK-030](../04_implementation/tasks/TASK-030.md) | [x] MS-004: [TC-006](#tc-006)<br>[x] MS-004: [TC-007](#tc-007)<br>[x] MS-006: [TC-007](#tc-007)<br>[x] MS-009 native revision 재생: [TC-014](#tc-014)·[EV-088](verification_evidence.md#ev-088)<br>[x] MS-009 S3 viewer 배속·이동: [EV-094](verification_evidence.md#ev-094)·[EV-096](verification_evidence.md#ev-096) | 2026-11-13: 남은 칸 — 구현 MS-007(TASK-026) · 이전: 설계 승인 ; TASK-011 [replay](../../crates/dot-logger/src/replay/mod.rs)·[EV-018](verification_evidence.md#ev-018)·[EV-019](verification_evidence.md#ev-019) 로컬 재생/리뷰 조치 Pass·EV-018/019 Human 승인, [EV-020](verification_evidence.md#ev-020) 추가 진단 조치 Human 승인/native·실측 잔여; TASK-013 [client](../../crates/dot-logger-client/src/lib.rs)/[CLI](../../crates/dot-logger-cli/src/main.rs)·[EV-025](verification_evidence.md#ev-025) 로컬 구현/위임 수락 완료(native/실앱·성능 잔여, MS 전체 체크 유지) |
| FR-011 | 연속/순환/이벤트·US-002 AC1 | [설계](../03_design_artifacts/data_model.md#4-보존과-복구) | [x] 기준선 승인 | [x] MS-003: [TASK-008](../04_implementation/tasks/TASK-008.md)<br>[x] MS-008 facade 이벤트 보존: [TASK-034](../04_implementation/tasks/TASK-034.md) | [x] MS-003: [TC-005](#tc-005)<br>[x] MS-008 facade 이벤트 보존: [TC-013](#tc-013)·[EV-088](verification_evidence.md#ev-088) | 2026-11-13: 모든 MS 칸 완료 · 이전: TASK-008 [retention/catalog](../../crates/dot-logger/src/storage/retention.rs)·[EV-013](verification_evidence.md#ev-013) 리뷰 조치 로컬 Pass·Human 리뷰/native 대기 |
| FR-012 | 다중 생산자·US-001 AC1~3 | [설계](../03_design_artifacts/domain_model.md#3-실행-구조와-병목-경계) | [x] 기준선 승인 | [x] MS-002: [TASK-003](../04_implementation/tasks/TASK-003.md), [TASK-004](../04_implementation/tasks/TASK-004.md), [TASK-005](../04_implementation/tasks/TASK-005.md) | [x] MS-002: [TC-002](#tc-002)<br>[x] MS-002: [TC-003](#tc-003)<br>[ ] MS-007: [TC-012](#tc-012) | 2026-11-13: 남은 칸 — 시험 MS-007(TC-012) · 이전: TASK-003 EV-002 로컬/native Pass; TASK-004 원본 구현·[EV-003](verification_evidence.md#ev-003--task-004-원본-풀수명반환) 로컬 Pass(Human 리뷰 승인/native 대기); 후속 범위 잔여 ; TASK-005 구현·[EV-004](verification_evidence.md#ev-004--task-005-분배출력-격리예산) 로컬 Pass(Human 리뷰 승인/native 대기) |
| FR-013 | 다중 파일/route·US-001 AC1 | [설계](../03_design_artifacts/domain_model.md#3-실행-구조와-병목-경계) | [x] 기준선 승인 | [x] MS-002: [TASK-005](../04_implementation/tasks/TASK-005.md), [TASK-006](../04_implementation/tasks/TASK-006.md)<br>[x] MS-003: [TASK-007](../04_implementation/tasks/TASK-007.md)<br>[x] MS-004: [TASK-012](../04_implementation/tasks/TASK-012.md)<br>[x] MS-005: [TASK-016](../04_implementation/tasks/TASK-016.md) | [x] MS-002: [TC-003](#tc-003)<br>[x] MS-003: [TC-004](#tc-004)<br>[x] MS-004: [TC-007](#tc-007)<br>[x] MS-006: [TC-007](#tc-007)<br>[x] MS-005: [TC-009](#tc-009) | 2026-11-13: 모든 MS 칸 완료 · 이전: 설계 승인 ; TASK-005 구현·[EV-004](verification_evidence.md#ev-004--task-005-분배출력-격리예산) 로컬 Pass(Human 리뷰 승인/native 대기) ; TASK-006 구현·RV-001~005 수정 [EV-009](verification_evidence.md#ev-009) 로컬 Pass(Human 승인/native 대기)  ; TASK-007 [storage](../../crates/dot-logger/src/storage/mod.rs)·[EV-011](verification_evidence.md#ev-011) 로컬 Pass·Human 승인(native 대기); TASK-008 [EV-012](verification_evidence.md#ev-012)·[EV-013](verification_evidence.md#ev-013) 회전/보존·리뷰 조치 로컬 Pass(Human 구현 승인/native·실측 잔여)  ; TASK-012 [remote](../../crates/dot-logger/src/adapters/remote/mod.rs)·[EV-022](verification_evidence.md#ev-022) gRPC/수신ACK/host bridge·예산·TLS 로컬 Pass(Human 리뷰/native·실앱·성능 후속) ; TASK-016 [EV-030](verification_evidence.md#ev-030) 설정/비교 로컬 수락(source542c6e6)·REV-027 Closed, 운영 backend/실측/native/실앱 잔여 |
| FR-014 | 병목·여유·잔여시간·US-004 | [설계](../03_design_artifacts/interface_contract.md#15-설정운영-계측점검-계약안) | [x] 기준선 승인 | [x] MS-005: [TASK-014](../04_implementation/tasks/TASK-014.md), [TASK-015](../04_implementation/tasks/TASK-015.md)<br>[x] MS-009 손실 카운터: [TASK-035](../04_implementation/tasks/TASK-035.md) | [x] MS-005: [TC-009](#tc-009)<br>[ ] MS-007: [TC-012](#tc-012)<br>[x] MS-009 손실 카운터: [TC-014](#tc-014)·[EV-088](verification_evidence.md#ev-088) | 2026-11-13: 남은 칸 — 시험 MS-007(TC-012) · 이전: TASK-014 [telemetry](../../crates/dot-logger/src/telemetry/mod.rs)·[EV-027](verification_evidence.md#ev-027), TASK-015 [report](../../crates/dot-logger/src/telemetry/report.rs)·[EV-028](verification_evidence.md#ev-028) 로컬 Pass/위임 수락; MS-005 후속 Task·TC 전체·실측/실앱 미완료 ; REV-025 [EV-029](verification_evidence.md#ev-029) 거절 범주/시도 부하·host 끝점·이력 복구 조치 로컬 수락(sourceeaf736c), 전체 MS/TC는 미완료 |
| FR-015 | 부분 채택: 장비 측정 auto preset / 제안: 질문 프리셋 | [설계](../03_design_artifacts/ui_spec.md#2-명령-후보와-결과) | [x] 장비 측정 부분 2026-11-11 Human 결정([API §19.8](../03_design_artifacts/interface_contract.md#198-task-028-s2-auto-preset-계약--2026-11-11))·질문 부분 별도 제안 | — MS-005: [TASK-018](../04_implementation/tasks/TASK-018.md)(질문 프리셋) Cancelled, 2026-11-22 B2 이관<br>[x] MS-008: [TASK-028](../04_implementation/tasks/TASK-028.md) S2(장비 측정) | [ ] MS-005(선택, 범위 미승인): [TC-010](#tc-010)<br>[x] MS-008: [TC-013](#tc-013) | 2026-11-22: 질문 프리셋은 하지 않기로 결정(TASK-018 Cancelled, B2). 2026-11-13: 장비 측정 부분(TASK-028 S2) 완료 · 이전: 장비 측정 부분 TASK-028 S2 로컬 Pass([EV-071](verification_evidence.md#ev-071), F19·F20, T500 정확도 3회)·2026-11-11 Human 승인, 질문 부분 범위 미승인 |
| FR-016 | 내장 간편 점검·US-004 | [설계](../03_design_artifacts/interface_contract.md#15-설정운영-계측점검-계약안) | [x] 기준선 승인 | [x] MS-005: [TASK-017](../04_implementation/tasks/TASK-017.md) | [x] MS-005: [TC-010](#tc-010)<br>[ ] MS-007: [TC-012](#tc-012) | 2026-11-13: 남은 칸 — 시험 MS-007(TC-012) · 이전: TASK-017 S1 계획·S2 [실제 합성 파일 실행/정리](../../crates/dot-logger/src/diagnostics/run.rs)·[EV-032](verification_evidence.md#ev-032)/REV-030 Closed·소스5d3349b. S3 로컬 free probe/Report/CLI/host [EV-033](verification_evidence.md#ev-033)/REV-031 Closed 수락; 생산 모듈/실제 ACK·dot-probe export snapshot [EV-034](verification_evidence.md#ev-034)/REV-032 Closed 추가 수락; 고정 routed RunCheck/원 source·CLI 권한 [EV-035](verification_evidence.md#ev-035)/REV-033 Closed 수락; 지속 실앱/화면·통합 실측/native와 전체 TC/MS 수락 잔여 |
| FR-017 | 개발자 조절·전후 비교·US-004 | [설계](../03_design_artifacts/interface_contract.md#15-설정운영-계측점검-계약안) | [x] 기준선 승인 | [x] MS-005: [TASK-016](../04_implementation/tasks/TASK-016.md)<br>[x] MS-006: [TASK-020](../04_implementation/tasks/TASK-020.md)<br>[ ] MS-007: [TASK-026](../04_implementation/tasks/TASK-026.md)<br>[x] MS-008 runtime 설정: [TASK-034](../04_implementation/tasks/TASK-034.md) | [x] MS-005: [TC-009](#tc-009)<br>[x] MS-004: [TC-007](#tc-007)<br>[x] MS-006: [TC-007](#tc-007)<br>[x] MS-008 runtime 설정: [TC-013](#tc-013)·[EV-088](verification_evidence.md#ev-088) | 2026-11-13: 남은 칸 — 구현 MS-007(TASK-026) · 이전: 설계 승인·코드/EV 없음 ; REV-025 [EV-029](verification_evidence.md#ev-029) 거절 범주/시도 부하·host 끝점·이력 복구 조치 로컬 수락(sourceeaf736c), 전체 MS/TC는 미완료 ; TASK-016 [EV-030](verification_evidence.md#ev-030) 설정/비교 로컬 수락(source542c6e6)·REV-027 Closed, 운영 backend/실측/native/실앱 잔여 |
| FR-018 | 기본 off·UPS 약3초·US-002 AC6~10 승인 | [설계](../03_design_artifacts/interface_contract.md#16-동기화긴급-동작의-구체안) | [x] 기준선 승인 | [x] MS-006: [TASK-021](../04_implementation/tasks/TASK-021.md)<br>[x] MS-007: [TASK-024](../04_implementation/tasks/TASK-024.md) | [x] MS-006: [TC-011](#tc-011)<br>[x] MS-007: [TC-011](#tc-011)·[EV-118](verification_evidence.md#ev-118)<br>[ ] MS-007: [TC-012](#tc-012) | 2026-11-24: 남은 칸 — 시험 MS-007(TC-012) · TASK-024 S5 Human 승인으로 구현 MS-007(TASK-024)·시험 MS-007(TC-011) 체크 · 2026-11-13 당시 남은 칸 — 구현 MS-007(TASK-024), 시험 MS-007(TC-011), 시험 MS-007(TC-012) · 이전: [emergency](../../crates/dot-logger/src/control/emergency.rs)·[EV-043](verification_evidence.md#ev-043) 로컬 구현/승인 UPS 시뮬레이션 Pass. 실물 필수 아님, MS-007 장기/RT/native 잔여 |
| FR-019a | 출력 임의 조합·파일 없는 시작 | [MS-013 §5.1·5.2](../04_implementation/milestones/MS-013.md#51-복사-observer와-자원-격리-p1p2-rv-213225235236248255260-h6h8)·[ADR-017](../03_design_artifacts/adrs/ADR-017_output_model_copy_observer.md) | [x] 2026-11-28 Human 승인·REV-083 Pass | [x] MS-013: [TASK-049](../04_implementation/tasks/TASK-049.md)·[TASK-050](../04_implementation/tasks/TASK-050.md) | [x] MS-013: [TC-015](#tc-015--출력-구성네트워크-전용전송-스위치) 1·2·[EV-144](verification_evidence.md#ev-144)·[EV-149](verification_evidence.md#ev-149) | 2026-12-03 TASK-050 Done으로 체크 · 2026-11-28 등록 |
| FR-019b | DB 출력 조합 | [MS-013 §5.7](../04_implementation/milestones/MS-013.md#57-db-출력-단계-6-설계-게이트-rv-220) | [ ] 단계 6 게이트 | [ ] MS-013: [TASK-054](../04_implementation/tasks/TASK-054.md)(설계 게이트) | — | 게이트 전 미수락 |
| FR-020 | 코드 + 옵션 파일 구성 | [ADR-018](../03_design_artifacts/adrs/ADR-018_config_file_and_merge.md)·MS-013 §5.5 | [x] 2026-11-28 Human 승인 | [x] MS-013: [TASK-051](../04_implementation/tasks/TASK-051.md) | [x] MS-013: [TC-015](#tc-015--출력-구성네트워크-전용전송-스위치) 3·[EV-154](verification_evidence.md#ev-154)~[EV-157](verification_evidence.md#ev-157) | 2026-12-04 TASK-051 Done으로 체크 · 2026-11-28 등록 |
| FR-021 | 네트워크 전용·메모리 상한 | ADR-017·MS-013 §5.8·5.10 | [x] 2026-11-28 Human 승인 | [x] MS-013: [TASK-050](../04_implementation/tasks/TASK-050.md) | [x] MS-013: [TC-015](#tc-015--출력-구성네트워크-전용전송-스위치) 2·[EV-149](verification_evidence.md#ev-149) | 2026-12-03 TASK-050 Done으로 체크. 남은 것: runtime·TLS 여유 측정 공개(TASK-053) · 2026-11-28 등록 |
| FR-022 | 송신 쪽 네트워크 손실 회계 | ADR-017·MS-013 §5.4 | [x] 2026-11-28 Human 승인 | [x] MS-013: [TASK-050](../04_implementation/tasks/TASK-050.md) | [x] MS-013: [TC-015](#tc-015--출력-구성네트워크-전용전송-스위치) 2·[EV-147](verification_evidence.md#ev-147)·[EV-150](verification_evidence.md#ev-150)·[EV-153](verification_evidence.md#ev-153) | 2026-12-03 TASK-050 Done으로 체크 · 2026-11-28 등록 |
| FR-023 | 실행 중 전송 스위치·경계 | [ADR-019](../03_design_artifacts/adrs/ADR-019_transmission_switch_wire.md)·MS-013 §5.6 | [x] 2026-11-28 Human 승인 | [x] MS-013: [TASK-052](../04_implementation/tasks/TASK-052.md) | [x] MS-013: [TC-015](#tc-015--출력-구성네트워크-전용전송-스위치) 4·[EV-159](verification_evidence.md#ev-159)~[EV-165](verification_evidence.md#ev-165) | 2026-12-18 TASK-052 Done으로 체크 · 2026-11-28 등록 |
| NFR-001 | RT 무대기·affinity·p99 진단 | [설계](../03_design_artifacts/domain_model.md#7-플랫폼과-보장의-범위) | [x] 기준선 승인 | [x] MS-002: [TASK-003](../04_implementation/tasks/TASK-003.md), [TASK-004](../04_implementation/tasks/TASK-004.md)<br>[x] MS-003: [TASK-009](../04_implementation/tasks/TASK-009.md)<br>[x] MS-006: [TASK-021](../04_implementation/tasks/TASK-021.md)<br>[x] MS-007: [TASK-022](../04_implementation/tasks/TASK-022.md), [TASK-023](../04_implementation/tasks/TASK-023.md)<br>[x] MS-011: [TASK-042](../04_implementation/tasks/TASK-042.md) | [x] MS-002: [TC-002](#tc-002)<br>[x] MS-003: [TC-005](#tc-005)<br>[x] MS-006: [TC-011](#tc-011)<br>[x] MS-007: [TC-011](#tc-011)·[EV-118](verification_evidence.md#ev-118)·[EV-120](verification_evidence.md#ev-120)<br>[ ] MS-007: [TC-012](#tc-012)<br>[x] MS-011 `try_log` 지연 분포(RT/generic × governor 2): [EV-129](verification_evidence.md#ev-129) | 2026-11-26: TASK-042 지연 분포 EV-129 추가(남은 칸 그대로 TC-012) · 2026-11-24: 남은 칸 — 시험 MS-007(TC-012) · TASK-024 S5 승인으로 시험 MS-007(TC-011) 체크 · 2026-11-13 당시 남은 칸 — 시험 MS-007(TC-011), 시험 MS-007(TC-012) · 이전: TASK-003 EV-002 로컬/native Pass; TASK-004 원본 구현·[EV-003](verification_evidence.md#ev-003--task-004-원본-풀수명반환) 로컬 Pass(Human 리뷰 승인/native 대기); 후속 범위 잔여  ; TASK-009 [recovery](../../crates/dot-logger/src/storage/recovery.rs)·[EV-014](verification_evidence.md#ev-014)·[EV-015](verification_evidence.md#ev-015) 복구/IO 장애·리뷰 조치 로컬 Pass·Human 승인(native·장비 잔여) ; TASK-021 [EV-043](verification_evidence.md#ev-043) UPS 모의/실제 파일·복구·수명 하위 Pass, RT/장기/native 전체는 미완료 |
| NFR-002 | RAM 이후 활용 완료·P0~P5 | [설계](../03_design_artifacts/interface_contract.md#14-조회재생원격-계약안) | [x] 기준선 승인 | [x] MS-003: [TASK-007](../04_implementation/tasks/TASK-007.md)<br>[x] MS-004: [TASK-010](../04_implementation/tasks/TASK-010.md), [TASK-012](../04_implementation/tasks/TASK-012.md)<br>[x] MS-007: [TASK-022](../04_implementation/tasks/TASK-022.md), [TASK-023](../04_implementation/tasks/TASK-023.md) | [x] MS-003: [TC-004](#tc-004)<br>[x] MS-004: [TC-006](#tc-006)<br>[x] MS-004: [TC-007](#tc-007)<br>[x] MS-006: [TC-007](#tc-007)<br>[ ] MS-007: [TC-012](#tc-012) | 2026-11-13: 남은 칸 — 시험 MS-007(TC-012) · 이전: 설계 승인·코드/EV 없음  ; TASK-007 [storage](../../crates/dot-logger/src/storage/mod.rs)·[EV-011](verification_evidence.md#ev-011) 로컬 Pass·Human 승인(native 대기); TASK-008 [EV-012](verification_evidence.md#ev-012)·[EV-013](verification_evidence.md#ev-013) 회전/보존·리뷰 조치 로컬 Pass(Human 구현 승인/native·실측 잔여)  ; TASK-010 [query](../../crates/dot-logger/src/query/mod.rs)·[EV-016](verification_evidence.md#ev-016) 조회/읽기 수명 로컬 Pass(Human 구현 승인/native·실측 잔여)  ; TASK-012 [remote](../../crates/dot-logger/src/adapters/remote/mod.rs)·[EV-022](verification_evidence.md#ev-022) gRPC/수신ACK/host bridge·예산·TLS 로컬 Pass(Human 리뷰/native·실앱·성능 후속) |
| NFR-003 | 24h·완료/복구·장애 | [설계](../03_design_artifacts/data_model.md#4-보존과-복구) | [x] 기준선 승인 | [x] MS-002: [TASK-006](../04_implementation/tasks/TASK-006.md)<br>[x] MS-003: [TASK-008](../04_implementation/tasks/TASK-008.md), [TASK-009](../04_implementation/tasks/TASK-009.md)<br>[x] MS-006: [TASK-019](../04_implementation/tasks/TASK-019.md), [TASK-021](../04_implementation/tasks/TASK-021.md)<br>[x] MS-007: [TASK-024](../04_implementation/tasks/TASK-024.md) | [x] MS-002: [TC-003](#tc-003)<br>[x] MS-003: [TC-005](#tc-005)<br>[x] MS-006: [TC-008](#tc-008)<br>[x] MS-006: [TC-011](#tc-011)<br>[x] MS-007: [TC-011](#tc-011)·[EV-118](verification_evidence.md#ev-118)·[EV-120](verification_evidence.md#ev-120)<br>[ ] MS-007: [TC-012](#tc-012) | 2026-11-24: 남은 칸 — 시험 MS-007(TC-012) · TASK-024 S5 승인으로 구현 MS-007(TASK-024)·시험 MS-007(TC-011) 체크 · 2026-11-13 당시 남은 칸 — 구현 MS-007(TASK-024), 시험 MS-007(TC-011), 시험 MS-007(TC-012) · 이전: 설계 승인 ; TASK-006 구현·RV-001~005 수정 [EV-009](verification_evidence.md#ev-009) 로컬 Pass(Human 승인/native 대기); TASK-008 [EV-012](verification_evidence.md#ev-012)·[EV-013](verification_evidence.md#ev-013) 회전/보존·리뷰 조치 로컬 Pass(Human 구현 승인/native·실측 잔여)  ; TASK-009 [recovery](../../crates/dot-logger/src/storage/recovery.rs)·[EV-014](verification_evidence.md#ev-014)·[EV-015](verification_evidence.md#ev-015) 복구/IO 장애·리뷰 조치 로컬 Pass·Human 승인(native·장비 잔여) ; TASK-019 S1~S3 [EV-037](verification_evidence.md#ev-037)/[038](verification_evidence.md#ev-038)/[039](verification_evidence.md#ev-039) DB·로컬 파일 격리 하위 Pass·실앱/환경·native 잔여 ; TASK-021 [EV-043](verification_evidence.md#ev-043) UPS 모의/실제 파일·복구·수명 하위 Pass, RT/장기/native 전체는 미완료 |
| NFR-004 | Rust 재사용·버전·호환 | [설계](../03_design_artifacts/domain_model.md#2-패키지와-의존-방향) | [x] 기준선 승인 | [x] MS-002: [TASK-002](../04_implementation/tasks/TASK-002.md)(구성 코드 구현·Human 리뷰 승인)<br>[x] MS-004: [TASK-013](../04_implementation/tasks/TASK-013.md)<br>[x] MS-006: [TASK-020](../04_implementation/tasks/TASK-020.md)<br>[x] MS-007: [TASK-025](../04_implementation/tasks/TASK-025.md) | MS-001: [설계 리뷰 완료](quality_gate.md); 제품 TC 실행 해당 없음<br>[x] MS-002: [TC-001](#tc-001)(TASK-002 하위 [EV-001](verification_evidence.md) 로컬/native CI Pass; 전체 미완료)<br>[x] MS-007: [TC-001](#tc-001)·[EV-110](verification_evidence.md#ev-110)(로컬; native는 TASK-024)<br>[x] MS-003: [TC-004](#tc-004)<br>[x] MS-004: [TC-007](#tc-007)<br>[x] MS-006: [TC-007](#tc-007) | 2026-11-13: 남은 칸 — 구현 MS-007(TASK-025), 시험 MS-007(TC-001) · 이전: TASK-002 Done·EV-001 / Human 리뷰·native CI Pass(2026-10-27); 후속 범위 잔여  ; TASK-012 [remote](../../crates/dot-logger/src/adapters/remote/mod.rs)·[EV-022](verification_evidence.md#ev-022) gRPC/수신ACK/host bridge·예산·TLS 로컬 Pass(Human 리뷰/native·실앱·성능 후속); TASK-013 [client](../../crates/dot-logger-client/src/lib.rs)/[CLI](../../crates/dot-logger-cli/src/main.rs)·[EV-025](verification_evidence.md#ev-025) 로컬 구현/위임 수락 완료(native/실앱·성능 잔여, MS 전체 체크 유지) ; MS-006 TASK-020 [화면 예제](../../crates/dot-logger-client/examples/dot_probe_tail.rs)·[EV-042](verification_evidence.md#ev-042) 로컬 Pass, TASK-026/환경·native 잔여 |
| NFR-005 | bytes/slots/인덱스/작업 예산 | [설계](../03_design_artifacts/domain_model.md#5-자원-예산과-설정) | [x] 기준선 승인 | [x] MS-002: [TASK-004](../04_implementation/tasks/TASK-004.md), [TASK-005](../04_implementation/tasks/TASK-005.md)<br>[x] MS-003: [TASK-007](../04_implementation/tasks/TASK-007.md), [TASK-008](../04_implementation/tasks/TASK-008.md)<br>[x] MS-004: [TASK-010](../04_implementation/tasks/TASK-010.md), [TASK-011](../04_implementation/tasks/TASK-011.md)<br>[x] MS-005: [TASK-015](../04_implementation/tasks/TASK-015.md), [TASK-017](../04_implementation/tasks/TASK-017.md)<br>[x] MS-007: [TASK-023](../04_implementation/tasks/TASK-023.md) | [x] MS-002: [TC-002](#tc-002)<br>[x] MS-002: [TC-003](#tc-003)<br>[x] MS-003: [TC-004](#tc-004)<br>[x] MS-003: [TC-005](#tc-005)<br>[x] MS-004: [TC-006](#tc-006)<br>[x] MS-005: [TC-010](#tc-010)<br>[ ] MS-007: [TC-012](#tc-012) | 2026-11-13: 남은 칸 — 시험 MS-007(TC-012) · 이전: TASK-004 원본 구현·[EV-003](verification_evidence.md#ev-003--task-004-원본-풀수명반환) 로컬 Pass(Human 리뷰 승인/native 대기); 후속 범위 잔여 ; TASK-005 구현·[EV-004](verification_evidence.md#ev-004--task-005-분배출력-격리예산) 로컬 Pass(Human 리뷰 승인/native 대기)  ; TASK-007 [storage](../../crates/dot-logger/src/storage/mod.rs)·[EV-011](verification_evidence.md#ev-011) 로컬 Pass·Human 승인(native 대기); TASK-008 [EV-012](verification_evidence.md#ev-012)·[EV-013](verification_evidence.md#ev-013) 회전/보존·리뷰 조치 로컬 Pass(Human 구현 승인/native·실측 잔여)  ; TASK-010 [query](../../crates/dot-logger/src/query/mod.rs)·[EV-016](verification_evidence.md#ev-016) 조회/읽기 수명 로컬 Pass(Human 구현 승인/native·실측 잔여) ; TASK-011 [replay](../../crates/dot-logger/src/replay/mod.rs)·[EV-018](verification_evidence.md#ev-018)·[EV-019](verification_evidence.md#ev-019) 1건 prefetch/기존 external 예약 공유·잔여0 로컬 Pass·Human 승인/native·장비 잔여  ; TASK-012 [remote](../../crates/dot-logger/src/adapters/remote/mod.rs)·[EV-022](verification_evidence.md#ev-022) gRPC/수신ACK/host bridge·예산·TLS 로컬 Pass(Human 리뷰/native·실앱·성능 후속)  TASK-015 [EV-028](verification_evidence.md#ev-028) bytes/slots·출력정지/디스크 quota 한계 산술 로컬 Pass; 실제 자원/PC 수락 잔여 ; TASK-017 S1 계획/예산 [EV-031](verification_evidence.md#ev-031) 로컬 수락 ; TASK-017 S2 합성 파일 실행/정리 [EV-032](verification_evidence.md#ev-032)/REV-030 Closed·소스5d3349b, S3 file/고정 routed 운영 연결 [EV-033](verification_evidence.md#ev-033)·[EV-035](verification_evidence.md#ev-035) 수락, 통합 실앱/실측/native·전체 TC/MS 잔여 ; TASK-019 S1~S3 [EV-037](verification_evidence.md#ev-037)/[038](verification_evidence.md#ev-038)/[039](verification_evidence.md#ev-039) DB·로컬 파일 격리 하위 Pass·실앱/환경·native 잔여 |
| NFR-006 | 관측/검증/추정·계측 비용 | [설계](../03_design_artifacts/interface_contract.md#15-설정운영-계측점검-계약안) | [x] 기준선 승인 | [x] MS-005: [TASK-014](../04_implementation/tasks/TASK-014.md), [TASK-015](../04_implementation/tasks/TASK-015.md), [TASK-016](../04_implementation/tasks/TASK-016.md), [TASK-017](../04_implementation/tasks/TASK-017.md)<br>[x] MS-007: [TASK-023](../04_implementation/tasks/TASK-023.md)<br>[x] MS-009 파일 손실·비용 검증: [TASK-035](../04_implementation/tasks/TASK-035.md) | [x] MS-005: [TC-009](#tc-009)<br>[x] MS-005: [TC-010](#tc-010)<br>[ ] MS-007: [TC-012](#tc-012)<br>[x] MS-009 파일 손실·비용 검증: [TC-014](#tc-014)·[EV-088](verification_evidence.md#ev-088) | 2026-11-13: 남은 칸 — 시험 MS-007(TC-012) · 이전: TASK-014 [telemetry](../../crates/dot-logger/src/telemetry/mod.rs)·[EV-027](verification_evidence.md#ev-027), TASK-015 [report](../../crates/dot-logger/src/telemetry/report.rs)·[EV-028](verification_evidence.md#ev-028) 로컬 Pass/위임 수락; MS-005 후속 Task·TC 전체·실측/실앱 미완료 ; REV-025 [EV-029](verification_evidence.md#ev-029) 거절 범주/시도 부하·host 끝점·이력 복구 조치 로컬 수락(sourceeaf736c), 전체 MS/TC는 미완료 ; TASK-016 [EV-030](verification_evidence.md#ev-030) 설정/비교 로컬 수락(source542c6e6)·REV-027 Closed, 운영 backend/실측/native/실앱 잔여 ; TASK-017 S1 계획/예산 [EV-031](verification_evidence.md#ev-031) 로컬 수락 ; TASK-017 S2 합성 파일 실행/정리 [EV-032](verification_evidence.md#ev-032)/REV-030 Closed·소스5d3349b, S3 file/고정 routed 운영 연결 [EV-033](verification_evidence.md#ev-033)·[EV-035](verification_evidence.md#ev-035) 수락, 통합 실앱/실측/native·전체 TC/MS 잔여 |
| NFR-007 | 3 OS·Tier별 검증·US-005 | [설계](../03_design_artifacts/domain_model.md#7-플랫폼과-보장의-범위) | [x] 기준선 승인 | [x] MS-002: [TASK-002](../04_implementation/tasks/TASK-002.md)(구성 코드 구현·Human 리뷰 승인)<br>[x] MS-003: [TASK-009](../04_implementation/tasks/TASK-009.md)<br>[x] MS-004: [TASK-013](../04_implementation/tasks/TASK-013.md)<br>[x] MS-007: [TASK-022](../04_implementation/tasks/TASK-022.md), [TASK-024](../04_implementation/tasks/TASK-024.md) | MS-001: [설계 리뷰 완료](quality_gate.md); 제품 TC 실행 해당 없음<br>[x] MS-002: [TC-001](#tc-001)(TASK-002 하위 [EV-001](verification_evidence.md) 로컬/native CI Pass; 전체 미완료)<br>[x] MS-007: [TC-001](#tc-001)·[EV-116](verification_evidence.md#ev-116)·[EV-119](verification_evidence.md#ev-119)<br>[x] MS-003: [TC-005](#tc-005)<br>[x] MS-004: [TC-007](#tc-007)<br>[x] MS-006: [TC-007](#tc-007)<br>[ ] MS-007: [TC-012](#tc-012) | 2026-11-24: 남은 칸 — 시험 MS-007(TC-012) · TASK-024 S5 승인으로 구현 MS-007(TASK-022·024)·시험 MS-007(TC-001) 체크 · 2026-11-13 당시 남은 칸 — 구현 MS-007(TASK-022·TASK-024), 시험 MS-007(TC-001), 시험 MS-007(TC-012) · 이전: TASK-002 Done·EV-001 / Human 리뷰·native CI Pass(2026-10-27); 후속 범위 잔여  ; TASK-009 [recovery](../../crates/dot-logger/src/storage/recovery.rs)·[EV-014](verification_evidence.md#ev-014)·[EV-015](verification_evidence.md#ev-015) 복구/IO 장애·리뷰 조치 로컬 Pass·Human 승인(native·장비 잔여); TASK-013 [client](../../crates/dot-logger-client/src/lib.rs)/[CLI](../../crates/dot-logger-cli/src/main.rs)·[EV-025](verification_evidence.md#ev-025) 로컬 구현/위임 수락 완료(native/실앱·성능 잔여, MS 전체 체크 유지) |
| NFR-008 | 통합 용이성·support 없는 연동 | [MS-008](../04_implementation/milestones/MS-008.md) · [MS-009](../04_implementation/milestones/MS-009.md) | [x] 2026-11-05 수치·facade 계약 승인([API §18](../03_design_artifacts/interface_contract.md#18-기본-실행-계층facade-계약안--2026-11-05)·ADR-012) | [x] MS-008: [TASK-027](../04_implementation/tasks/TASK-027.md), [TASK-028](../04_implementation/tasks/TASK-028.md), [TASK-029](../04_implementation/tasks/TASK-029.md), [TASK-034](../04_implementation/tasks/TASK-034.md)<br>[x] MS-009 표준 파일: [TASK-030](../04_implementation/tasks/TASK-030.md), [TASK-035](../04_implementation/tasks/TASK-035.md)<br>[x] MS-009 viewer·운영 화면: [TASK-031](../04_implementation/tasks/TASK-031.md), [TASK-032](../04_implementation/tasks/TASK-032.md) | [x] MS-008: [TC-013](#tc-013)<br>[x] MS-009 표준 파일: [TC-014](#tc-014)·[EV-088](verification_evidence.md#ev-088)<br>[x] MS-009 viewer·운영 화면: [TC-014](#tc-014)·[EV-107](verification_evidence.md#ev-107)·[EV-108](verification_evidence.md#ev-108)·[EV-109](verification_evidence.md#ev-109) | 2026-11-21: MS-009 viewer·운영 화면 칸 완료(TASK-031·032, EV-092~109). 남은 칸 없음 · 2026-11-18: facade와 표준 MCAP·손실 판독 하위 수락([EV-088](verification_evidence.md#ev-088)) · 이전: 2026-11-04 Human 승인 ; TASK-027 S2 [facade](../../crates/dot-logger/src/logger/mod.rs)·[EV-047](verification_evidence.md#ev-047) 로컬 Pass(F1~F8); S3a [EV-048](verification_evidence.md#ev-048) F9~F11·worker panic(GAP-009 Closed); S3b [EV-049](verification_evidence.md#ev-049) F12 tracing 연결; S3c [EV-050](verification_evidence.md#ev-050) F13 remote 연결; S3e [EV-051](verification_evidence.md#ev-051) api-consumer facade 경로. TASK-027 로컬 완료. TASK-029 S1~S4 로컬 Pass([EV-073](verification_evidence.md#ev-073)~[EV-075](verification_evidence.md#ev-075)): 표면 가드 이름 있는 항목 30/60·snapshot, L1 20줄·6개념, L2 40·7, L3 +3·+5, README·rustdoc quickstart, facade dot-probe 예제 support 0(pipeline support 889줄 대비, 범위 차이 기록). MS 전체 미완료 |
| NFR-009 | 무손실 최대 처리량 공개·H6 | MS-013 §8.2 | [x] 2026-11-28 Human 승인 | [ ] MS-013: [TASK-048](../04_implementation/tasks/TASK-048.md)(H6 1차)·[TASK-053](../04_implementation/tasks/TASK-053.md) | [ ] MS-013: [TC-015](#tc-015--출력-구성네트워크-전용전송-스위치) 0·5 | 2026-11-28 등록, Not Run |
| NFR-010 | 모드별 보장 표시 | MS-013 §5.8 | [x] 2026-11-28 Human 승인 | [x] MS-013: [TASK-050](../04_implementation/tasks/TASK-050.md) | [x] MS-013: [TC-015](#tc-015--출력-구성네트워크-전용전송-스위치) 2·[EV-152](verification_evidence.md#ev-152) | 2026-12-03 TASK-050 Done으로 체크 · 2026-11-28 등록 |
| CON-001 | Rust | [설계](../03_design_artifacts/tech_stack.md) | [x] 기준선 승인 | [x] MS-002: [TASK-002](../04_implementation/tasks/TASK-002.md)(구성 코드 구현·Human 리뷰 승인) | MS-001: [설계 리뷰 완료](quality_gate.md); 제품 TC 실행 해당 없음<br>[x] MS-002: [TC-001](#tc-001)(TASK-002 하위 [EV-001](verification_evidence.md) 로컬/native CI Pass; 전체 미완료)<br>[x] MS-007: [TC-001](#tc-001)·[EV-110](verification_evidence.md#ev-110)(로컬; native는 TASK-024) | 2026-11-13: 남은 칸 — 시험 MS-007(TC-001) · 이전: TASK-002 Done·EV-001 / Human 리뷰·native CI Pass(2026-10-27); 후속 범위 잔여 |
| CON-002 | Linux/macOS/Windows·Linux RT | [설계](../03_design_artifacts/domain_model.md#7-플랫폼과-보장의-범위) | [x] 기준선 승인 | [x] MS-007: [TASK-022](../04_implementation/tasks/TASK-022.md), [TASK-024](../04_implementation/tasks/TASK-024.md) | [ ] MS-007: [TC-012](#tc-012) | 2026-11-24: 남은 칸 — 시험 MS-007(TC-012) · TASK-024 S5 승인으로 구현 MS-007(TASK-022·024) 체크 · 2026-11-13 당시 남은 칸 — 구현 MS-007(TASK-022·TASK-024), 시험 MS-007(TC-012) · 이전: 설계 승인·코드/EV 없음 |
| CON-003 | dot-probe 첫 적용 | [설계](../03_design_artifacts/ui_spec.md#1-사용자-흐름) | [x] 기준선 승인 | [x] MS-006: [TASK-020](../04_implementation/tasks/TASK-020.md)<br>[ ] MS-007: [TASK-026](../04_implementation/tasks/TASK-026.md)<br>[x] MS-007: [TASK-025](../04_implementation/tasks/TASK-025.md) | [x] MS-004: [TC-007](#tc-007)<br>[x] MS-006: [TC-007](#tc-007)<br>[ ] MS-007: [TC-012](#tc-012) | 2026-11-13: 남은 칸 — 구현 MS-007(TASK-026), 구현 MS-007(TASK-025), 시험 MS-007(TC-012) · 이전: 설계 승인·코드/EV 없음 |
| CON-004 | 공식 조사·기록 | [설계](../03_design_artifacts/adrs/ADR-009_storage_transport_toolchain.md) | [x] 기준선 승인 | MS-001: 설계 완료([TASK-001](../04_implementation/tasks/TASK-001.md)); 제품 구현 해당 없음 | MS-001: [설계 리뷰 완료](quality_gate.md); 제품 TC 실행 해당 없음<br>[x] MS-002: [TC-001](#tc-001)<br>[x] MS-007: [TC-001](#tc-001)·[EV-110](verification_evidence.md#ev-110)(로컬; native는 TASK-024) | 2026-11-13: 남은 칸 — 시험 MS-007(TC-001) · 이전: 설계 승인·코드/EV 없음 |
| CON-005 | 조사 후 한 번에 한 질문 | [설계](../03_design_artifacts/domain_model.md#9-설계에서-남은-결정) | [x] 기준선 승인 | MS-001: 설계 완료([TASK-001](../04_implementation/tasks/TASK-001.md)); 제품 구현 해당 없음 | MS-001: [설계 리뷰 완료](quality_gate.md); 제품 TC 실행 해당 없음<br>[x] MS-002: [TC-001](#tc-001)<br>[x] MS-007: [TC-001](#tc-001)·[EV-110](verification_evidence.md#ev-110)(로컬; native는 TASK-024) | 2026-11-13: 남은 칸 — 시험 MS-007(TC-001) · 이전: 설계 승인·코드/EV 없음 |
| CON-006 | ROS2는 첫 적용 후 T1 | [설계](../03_design_artifacts/domain_model.md#9-설계에서-남은-결정) | [x] 기준선 승인 | MS-001: 설계 완료([TASK-001](../04_implementation/tasks/TASK-001.md)); 제품 구현 해당 없음<br>[x] MS-007: [TASK-025](../04_implementation/tasks/TASK-025.md) | MS-001: [설계 리뷰 완료](quality_gate.md); 제품 TC 실행 해당 없음<br>[x] MS-002: [TC-001](#tc-001)<br>[x] MS-007: [TC-001](#tc-001)·[EV-110](verification_evidence.md#ev-110)(로컬; native는 TASK-024) | 2026-11-13: 남은 칸 — 구현 MS-007(TASK-025), 시험 MS-007(TC-001) · 이전: 설계 승인·코드/EV 없음 |
| CON-007 | SSD·장비별 저장 예산 | [설계](../03_design_artifacts/domain_model.md#5-자원-예산과-설정) | [x] 기준선 승인 | [x] MS-007: [TASK-022](../04_implementation/tasks/TASK-022.md), [TASK-023](../04_implementation/tasks/TASK-023.md) | [ ] MS-007: [TC-012](#tc-012) | 2026-11-13: 남은 칸 — 시험 MS-007(TC-012) · 이전: 설계 승인·코드/EV 없음 |

### MS별 추적 요약 — 2026-11-21 (TASK-025 S4)

위 요구 행을 MS 기준으로 다시 묶은 색인이다. 칸의 체크 기준은 위 표가 원본이며, 이 표는 각 MS의 Task·TC·대표 EV와 남은 칸의 소유 Task만 보여 준다. 리뷰는 REV-001~071이 모두 Closed다([리뷰 목록](reviews/)).

| MS | 상태 | Task | TC | 대표 EV | 남은 칸 |
|---|---|---|---|---|---|
| MS-001 상세설계 | Done | TASK-001 | 해당 없음(설계 리뷰) | [Gate 3](quality_gate.md#dot-logger-gate-3-판정--2026-10-26), [EV-006](verification_evidence.md#ev-006) | 없음 |
| MS-002 수집 코어 | Done | TASK-002~006 | TC-001·002·003 | [EV-001](verification_evidence.md#ev-001)~[EV-009](verification_evidence.md#ev-009) | 없음(native 재실행은 TASK-024/T3) |
| MS-003 파일 영속성 | Done | TASK-007~009 | TC-004·005 | [EV-010](verification_evidence.md#ev-010)~[EV-015](verification_evidence.md#ev-015) | 없음 |
| MS-004 조회·재생·클라이언트 | Done | TASK-010~013 | TC-006·007 | [EV-016](verification_evidence.md#ev-016)~[EV-020](verification_evidence.md#ev-020), [EV-022](verification_evidence.md#ev-022)~[EV-026](verification_evidence.md#ev-026), [EV-045](verification_evidence.md#ev-045) | 없음 |
| MS-005 운영 관측·조절·점검 | Done | TASK-014~017 (TASK-018 선택·범위 미승인) | TC-009·010 | [EV-027](verification_evidence.md#ev-027)~[EV-036](verification_evidence.md#ev-036), [EV-044](verification_evidence.md#ev-044) | TASK-018 Cancelled(2026-11-22, B2) |
| MS-006 외부 연동·긴급 기록 | Done | TASK-019~021 | TC-007·008·011 | [EV-037](verification_evidence.md#ev-037)~[EV-043](verification_evidence.md#ev-043) | 없음 |
| MS-007 장비 검증과 인수 | In Progress | TASK-022·023·024·025·033 Done(TASK-024 2026-11-24 S5 수락), TASK-038·039·040 Done(2026-11-24~25), TASK-026 남음 | TC-001·011·012 | [EV-021](verification_evidence.md#ev-021), [EV-046](verification_evidence.md#ev-046)·[EV-054](verification_evidence.md#ev-054)~[EV-070](verification_evidence.md#ev-070), [EV-078](verification_evidence.md#ev-078)~[EV-080](verification_evidence.md#ev-080), [EV-089](verification_evidence.md#ev-089), [EV-110](verification_evidence.md#ev-110) | 구현: TASK-026. 시험: TC-012(generic 장기·실사용처 TASK-026, 조회·전송 동시 24h는 T8). TC-001 NFR-007·TC-011은 2026-11-24 체크([EV-116](verification_evidence.md#ev-116)·[EV-118](verification_evidence.md#ev-118)~[EV-120](verification_evidence.md#ev-120)·[EV-123](verification_evidence.md#ev-123)) |
| MS-008 통합 접점 경량화 | Done | TASK-027~029·034 | TC-013 | [EV-047](verification_evidence.md#ev-047)~[EV-053](verification_evidence.md#ev-053), [EV-071](verification_evidence.md#ev-071)~[EV-076](verification_evidence.md#ev-076), [EV-081](verification_evidence.md#ev-081), [EV-087](verification_evidence.md#ev-087), [EV-088](verification_evidence.md#ev-088) | 없음 |
| MS-009 표준 호환·원격 시각화 | Done | TASK-030~032·035 | TC-014 | [EV-077](verification_evidence.md#ev-077), [EV-082](verification_evidence.md#ev-082)~[EV-086](verification_evidence.md#ev-086), [EV-090](verification_evidence.md#ev-090)~[EV-096](verification_evidence.md#ev-096), [EV-106](verification_evidence.md#ev-106)~[EV-109](verification_evidence.md#ev-109) | 없음 |

- T7 성능 근거 [EV-097](verification_evidence.md#ev-097)~[EV-105](verification_evidence.md#ev-105)는 TASK-031의 원격 경로를 TC-012 P3~P5로 측정한 것이라 MS-007·009 양쪽에서 참조한다.
- 미체크 칸은 모두 MS-007 소유이거나 선택 기능(FR-015 질문 프리셋)이다. native·3 OS·24h·실사용처 시험은 Not Run이고 Pass로 바꾸지 않는다.

## 4. MS 인수 시 갱신 순서

1. Task 상세와 registry 상태를 코드·리뷰 결과에 맞춘다.
2. TC 하위 결과에 revision·환경·명령·기대/실제·결과 파일을 기록하고 verification_evidence에 EV를 등록한다.
3. 위 요구 행에서 해당 MS의 구현/테스트 칸만 체크한다. 미실행 환경·장비는 GAP로 연결한다.
4. MS Done은 관련 필수 요구의 해당 범위와 Human 리뷰가 완료된 때만 표시한다. Gate 4/5는 별도 판정한다.

최근 제품 실행 결과: TASK-002 구성/API·의존성 로컬/native CI Pass(EV-001). 나머지 TC·runtime·실장비는 미실행. 문서의 ID/링크 검사는 제품 테스트 통과 증거가 아니다.

## 2026-10-31 프로필 준비·구현 승인 반영

TASK-008/010/011 최종 구현 리뷰 승인으로 REV-009/010/013/014/017 Closed. TC 전체 및 MS 체크는 로컬 하위 검증/미실행 경계를 유지한다. [EV-021](verification_evidence.md#ev-021)은 TASK-022 local-pc-v1 Draft의 선언 검토/준비 점검만 수행했다. TC-012/011 제품 성능·RT·UPS 시뮬레이션 실행은 Not Run이다. 수치 프로필은 [TASK-022](../04_implementation/tasks/TASK-022.md#현재-pc-수치-프로필-초안--2026-10-31)에서10ms 조정 뒤 Human 승인으로 확정했다.

2026-10-31 local-pc-v1 수치 프로필 Approved. TC-011/012 제품 실행은 NotRun, [EV-021 승인 점검](verification_evidence.md#ev-021)은 선언 유효성/준비 잔여만 기록한다.

2026-11-01 #014 MS-006 추적: TASK-020 S1 일반 로그 입력은 EV-040으로 구현/검증했다(FR-001/002/004/006/017·NFR-004의 해당 하위 경로). S2/S3·TASK-026과 실제 통합/환경이 남아 해당 MS 전체 체크는 유지한다.

2026-11-01 #015 MS-006 추적: TASK-020 S2 파일·DB·구독/조절 비교 하위는 EV-041로 수락했다. S3·TASK-026 실앱/화면·환경이 남아 해당 MS 전체 체크는 유지한다.

2026-11-04 #001 MS-008/009 등록: NFR-008 행과 TC-013/014를 추가했다(추적표 34행). FR-006에 MS-009 viewer·대시보드, FR-015에 TASK-028 S2 장비 측정 부분을 연결했다. 모두 Planned·코드/EV 없음이며 기존 MS 체크는 변경하지 않는다.
