# 프로젝트 상태 (Project State)

## 현재 상태 요약

| 항목 | 내용 |
|---|---|
| 프로젝트 | dot-logger — 범용 로보틱스/RTOS Rust 로그 라이브러리(첫 사용처 dot-probe) |
| 팀/실행 모드 | lim8603 프로젝트 오너, AI 지원 / solo |
| 현재 Phase | Verify — Gate 4 Pass(이 PC 로컬 범위, 2026-11-21 Human 수락). MS-001~006·008·009 Done, MS-007 In Progress |
| 개발 방식 | TDD Approved — 실패 테스트 → 최소 구현 → 리팩토링 |
| 활성 Intent | INT-001 Approved |
| 활성 Milestone | MS-007 In Progress — 실사용처(TASK-026) 잔여(TASK-024·038·039 2026-11-24, TASK-040 2026-11-25 Done). [MS-011](../04_implementation/milestones/MS-011.md) RT 로거 비교 근거와 채택 편의 In Progress(2026-11-23 등록, TASK-042 2026-11-26 Done, 043·044 Planned). [MS-010](../04_implementation/milestones/MS-010.md) 릴리즈와 배포 In Progress — 0·1단계 Done(2026-11-22 [v0.1.0 미리보기](https://github.com/lim8603/dot-logger/releases/tag/v0.1.0)), 1a v0.1.1(TASK-041) Planned, 2단계부터 TASK-026 뒤이고 그 전에 추가 기능 논의(2026-11-23 Human). 3a 1.0.0 직전 재검증(24h·멀티 OS CI·게이트, T8) 2026-11-24 추가. [MS-012](../04_implementation/milestones/MS-012.md) InfluxDB 연동 재검증과 사용 안내 **Done**(2026-11-27, TASK-045~047, EV-132~135). [MS-013](../04_implementation/milestones/MS-013.md) 출력 구성 선택과 네트워크 전용 모드 **In Progress — TASK-048~050 Done**(2026-12-03, 다음 TASK-051). 설계 Approved r10(2026-11-28, REV-074~083 수렴·REV-083 Pass, 설계 결정 Human 승인, ADR-017~019, TASK-048~054 등록·[일정 §7.1](../04_implementation/milestones/MS-013.md#71-task와-일정-2026-11-28-등록), 착수 가능 — TASK-041 Done). MS-009 Done |
| 활성 Task | **MS-013 [TASK-052](../04_implementation/tasks/TASK-052.md) In Progress**(단계 4 스위치·wire, 2026-12-07 착수) — S1 Done(2026-12-09, REV-092 Closed). **S2 Done**(2026-12-09, REV-093 Closed — RV-367~373, 브랜치 CI `48292184312` 19/19, main 반영·main CI `48305610601`(`2d7856f`) 19/19, [EV-160](../05_verification/verification_evidence.md#ev-160)·[EV-161](../05_verification/verification_evidence.md#ev-161)). **S2-T Done**(2026-12-10, 종료 기한 시험 결정화 — REV-094 Closed(RV-374~377), 브랜치 CI `48514515205` 19/19, [EV-162](../05_verification/verification_evidence.md#ev-162)). **S3 Done**(2026-12-12, wire — REV-095 Closed(RV-378~383), 브랜치 CI `48801228602`(`5f7bb5f`) 19/19, [EV-163](../05_verification/verification_evidence.md#ev-163), main 반영). **S4 Done**(2026-12-12, client — REV-096 Closed(RV-384~387), 브랜치 CI `48919995243`(`476574b`) 19/19, [EV-164](../05_verification/verification_evidence.md#ev-164), serde 1.0.230 포함, main 반영). 다음 main CI 확인 → S5 호환·마감. 이전: TASK-051 Done · TASK-053·054 Planned · TASK-043·044 Planned(0.2 후보) · TASK-018 Cancelled(B2) |
| 미처리 리뷰 | 없음. 직전: [REV-096](../05_verification/reviews/REV-096_TASK052_STAGE4_S4_REVIEW.md) Closed(2026-12-12, TASK-052 S4 client, 브랜치 CI `48919995243`(`476574b`) 19/19) |
| 상태 | 47/54 Task Done(TASK-018 Cancelled, TASK-041 2026-11-28, TASK-048·049 2026-11-29, TASK-050 2026-12-03, TASK-051 2026-12-04), MS-009 Done. CI(3 OS × 2 Rust·exchange·audit·Miri) 최신 코드 커밋 Pass(`18f989f` run `46888975192` 19/19, 2026-12-03 — macOS 2개 러너 부족 취소 뒤 재실행 Pass). 최신 회귀 [EV-153](../05_verification/verification_evidence.md#ev-153)(TASK-050 REV-086 조치, 두 Rust 각 850 Pass·5 ignored), 이전 [EV-147](../05_verification/verification_evidence.md#ev-147)(802), 이전 [EV-138](../05_verification/verification_evidence.md#ev-138)(757), 이전 [EV-131](../05_verification/verification_evidence.md#ev-131): 두 Rust 각 750 Pass·5 ignored(이전 EV-115 742), Clippy(Linux·macOS·Windows 교차)·외부 소비자·feature 조합·CI 범위 Miri 통과. T3 해소: `a0fcfcf`에서 CI 9개 작업 Pass, macOS ignore 없음([EV-116](../05_verification/verification_evidence.md#ev-116)), GAP-004 Closed. **Gate 4 Pass(로컬 범위)·Gate 5 Not Ready** |
| 언어 | 대화·작업 문서 한국어. 공식 산출물 언어는 생성 전 확인 |
| 보고 형식 | 요약정리 → 파일 변경표 → 클래스 변경표 → 리뷰 포인트 — [소통 규칙](../01_cowork_protocol/communication_convention.md) |
| 갱신 | 2026-12-12 #001 — 브랜치 CI `48801228602`(`5f7bb5f`) 19/19 확인, TASK-052 S3 Done·REV-095 Closed, main 반영, serde 1.0.230, S4 client(EV-164)·REV-096 Closed·브랜치 CI `48919995243`(`476574b`) 19/19·S4 Done·main 반영 / AI |
| 세션 상태 | **진행 — 2026-12-12 #001.** 브랜치 CI `48801228602`(`5f7bb5f`) 19/19 → TASK-052 S3 Done → main 반영(main CI `48909476322` 19/19) → serde 1.0.230(`cccf978`) → S4 client(EV-164) → REV-096 Conditional → 조치 → 1차 재확인 Pass → 브랜치 CI `48919995243`(`476574b`) 19/19 → S4 Done → main 반영. 개발 세션 `71fa3de0`. 리뷰 세션 `c14e0ec8` 마감(2026-12-12 Human 요청), 후임 `751a1aca`(2026-12-12 Human 지정, REV-096 1차 재확인부터). RT 커널(7.0.0-44-realtime). 직전 2026-12-11 #002 마감(비공개 로그 `session_2026-12-11_002.md`). |
| 최근 완료 세션 | [최근 작업·이력](#최근-작업이력) 참조 |

## 현재 결정과 제약

- **2026-12-11 Human 「권고대로」 — serde yank:** `cargo audit`의 serde·serde_core·serde_derive 1.0.229 yank 경고는 S3 main 반영 뒤 별도 커밋으로 1.0.230 갱신(`cargo update -p serde`, 잠금 파일 3줄, MSRV 1.85 호환)하고 S4 리뷰 범위에 묶는다(pin-project-lite·REV-089 선례). CI는 `--deny unsound`만 막아 지금 실패하지 않는다.
- **2026-12-11 Human — TASK-052 S3 판단 3건:** ① REV-095 RV-378 「예약 산식에 포함」 — 구독당 송신 몫 `5 × message_bytes + 20`(인코딩 중 frame + 인코딩 버퍼 + HTTP/2가 쥔 앞 조각, 버퍼마다 두 배 증가 가능), 골든 `l1_remote` 1회 갱신(external +393,296 B). ② 링 제어 자리 5번째(종료 표시 예약)는 S5 마감 때 지운다. ③ 표시 요청 구독 수는 공개하지 않는다. ②③은 세션 관리자 전달.
- **2026-12-09 Human 「기한 시점을 직접 정하게(리뷰 후 별도 단계)」(세션 관리자 전달) — Windows 종료 판정 시험:** `logger/tests.rs`의 `HELD_DEADLINE` 시험 9개는 「붙잡지 않은 종료 단계가 3 s 안에 끝난다」는 실제 시간 가정 때문에 러너 부하에서 실패한다(main CI `48088465160` — 제품 보고는 정확, 2026-12-01 300·700 ms에 이어 두 번째). 기한을 늘리지 않고, 시험 전용 훅으로 시험이 기한 도래 시점을 정하게 바꾼다(`host.rs` 기한 판정에 `cfg(test)` 분기). REV-093이 닫힌 뒤 별도 단계로 하고 리뷰를 받는다.
- **2026-12-04 Human 「매번 리뷰 세션 새로 띄우지 말고, 리뷰 끝나고 대기 중인 세션으로 보내게」 — 리뷰 세션 재사용:** 대기 중인 리뷰 세션에 `orca orchestration send`로 요청을 보낸다. REV-091을 맡은 상시 세션(`orca_session_id:f96c79e1-2e95-44df-8ed1-7d1cbeed58d2`)은 2026-12-05 사용자 요청으로 마감했다. 2026-12-07 새 상시 리뷰 세션 `orca_session_id:b4d4920a-371b-4d5a-bcac-a8927c85ebb9`(Codex, REV-092 2차 재확인까지)은 2026-12-07 사용자 요청으로 마감했다. REV-092 3~10차는 `orca_session_id:4806fcfa-9c1f-4d50-ae79-a828df878b8c`(Codex)가 맡았다. REV-094 최초·1차 재확인은 `orca_session_id:916af655-b84f-4727-81a6-a414ce6258bf`가 맡았다. REV-094 2~4차 재확인을 맡은 `orca_session_id:50189319-d440-4816-a09f-6966b55c61ce`는 2026-12-10 Human 요청으로 마감했다. 2026-12-11 Human이 지정한 상시 리뷰 세션 `orca_session_id:c14e0ec8-af80-4e5d-b392-510b0dbd6033`(REV-095·096)은 2026-12-12 Human 요청으로 마감했다. **2026-12-12 Human이 후임 상시 리뷰 세션으로 `orca_session_id:751a1aca-c69c-471b-94e5-c316f7f4d1ce`를 지정했다(REV-096 1차 재확인부터).** 규칙 [coding_convention](../04_implementation/coding_convention.md) 「push와 CI」.
- **2026-12-03 Human 「초록색이 아니면 실패」·「지금과 같이 운용」 — CI 판정과 macOS:** 취소를 포함해 초록이 아닌 run은 모두 실패로 보고한다. macOS arm64 러너 부족 취소(최근 4 run 연속)는 지금처럼 push CI에 두고 실패 작업만 재실행한다. 근본 대안(self-hosted Mac — 공개 저장소라 PR에서는 돌지 않게, 유료 대형 러너, macOS 야간 분리)은 보류.
- **2026-12-03 Human 「권고대로」(세션 관리자 전달) — TASK-051 S0 결정 1~4:** 1 설정에만 있는 토픽·writer는 새 단위 변형 `StartError::Undeclared`, 2 코드 `budget()` 여러 번은 필드별 병합(의미 변경, CHANGELOG 예시), 3 네트워크 출력 시작 스위치 파일 키는 TASK-052, 4 preset은 0.2에서 코드만. REV-087 의견도 모두 같다. 근거 [API §25.3](../03_design_artifacts/interface_contract.md#253-설정-타입옵션-파일-task-051-단계-3). **`pin-project-lite` yank: 2026-12-04 Human 「권고대로」 — `Cargo.lock`만 0.2.19로(`b052dae`), S2 묶음에 넣어 REV-089 범위로 함께 리뷰·push. audit 허용 경고는 `paste`만 남음.**
- **2026-12-03 Human 「단계(S) 끝에 리뷰요청 꼭하고 지적사항 모두 처리하고 푸시」 — push 규칙:** CI 실패 메일 12건(2026-11-28~12-02) 회고. 단계 끝 독립 리뷰 → 지적 모두 처리·재확인 Pass → 한 번 푸시, 빨간 CI 위 푸시 금지, OS 민감 시험은 브랜치 수동 CI 먼저, 러너 부족은 실패 작업만 재실행. `ci.yml` push는 main만·concurrency cancel-in-progress. 「작업 단위별 커밋/푸시 위임」의 작업 단위는 리뷰를 통과한 단계다. 근거 [coding_convention](../04_implementation/coding_convention.md) 「push와 CI」·[retrospective](retrospective.md).
- **2026-11-30 Human 「profiling, 권고대로」 — K14 계측 방식(D안):** 선택 feature `profiling` + core 모듈 `dot_logger::profiling`(facade 표면 0), 처음 범위는 네트워크 경로 구간 8개 + 계수 10개, SemVer 대상 아님. 근거: 측정은 TASK-053·T8 재검증·이후 개선 비교로 반복되므로 같은 코드로 다시 재야 하고(spike·perf만으로는 비교가 어긋남), 기본 빌드 비용 0. 대안 A(스레드 분리만)·B(횟수만)·C(실행 중 켜기 — 켜는 API가 표면에 들어감)·E(perf, Linux 전용·권한)는 기각. 계약 [API §25.2](../03_design_artifacts/interface_contract.md#252-facade-네트워크-출력보고종료-task-050-단계-2) K14 행.
- **2026-11-29 Human 「권고안」 — Q7(`#[non_exhaustive]` 이관):** facade 보고·오류 15개 + core `ObserverCounts`는 TASK-050 S1, `RemoteEvent`·`ClientError`는 TASK-052, `Shutdown`·`Logged`·`Level`·설정 값 struct 제외([API §25.2](../03_design_artifacts/interface_contract.md#252-facade-네트워크-출력보고종료-task-050-단계-2) Q7 표, 저장소 안 실측 근거).
- **2026-11-29 Human 「승인」 — G0:** H6 1차 합격(EV-142)·TASK-048 Done(REV-084 Closed) 보고 뒤 단계 1(TASK-049) 착수 승인.
- **2026-11-29 Human 「승인」 — TASK-048 F1(EV-139):** observer 필드 때문에 골든 `Plan` 예약 바이트가 바뀌는 문제는 A안. 단계 1에서 `required`·`total`·`output` 기대값만 1회 갱신(조건은 [TASK-048](../04_implementation/tasks/TASK-048.md) Human 확인 사항). 같은 프로젝트 GPT 세션 교차 검토와 의견 일치. 설계(MS-013·ADR-017) 변경 없음.

- **2026-11-28 Human 「모두 권고대로 승인」 — MS-013 설계 결정:** P1~P7·H1·H3~H8(H6 0.8P·포화 감소 ≤ 10%)·Q1~Q8·리뷰 중 바뀐 공개 의미(MS-013 §2.4: `is_lossless()` 구성 출력 기준, `files_late: Option<bool>`·`files_settled()`, `network: Option`, `SwitchError` 변형, client `AckGone`, `shutdown()` 종료 조건). 독립 리뷰는 지적 0건까지 계속하고, 끝나면 재승인 없이 ADR-017~019·FR-019a~023·NFR-009·010·TASK 등록. 이후 개정이 승인된 결정을 바꾸면 그 항목만 다시 묻는다. 구현 착수는 TASK-041 v0.1.1 뒤(Q1). **등록(2026-11-28, REV-083 Pass 직후):** [ADR-017](../03_design_artifacts/adrs/ADR-017_output_model_copy_observer.md)~[019](../03_design_artifacts/adrs/ADR-019_transmission_switch_wire.md) Accepted, FR-019a·019b(게이트 전 미수락)·020~023·NFR-009·010, TC-015, TASK-048~054(단계 0~6, 인일 20~25 + 단계 6 설계 1~2, 게이트 G0 H6 go/no-go·0.2.0-alpha 여부·DB 범위는 Human).

- **2026-11-23 Human — S2·MS-011 결정:** TASK-024 S2 D1=Docker 쓰기 제한(실행 중 `io.max` 전환에 권한 있는 보조 컨테이너 허용 「privileged 써도 돼」), D2=tc_008 갈음, D3=현재 동작 기록. 외부 관점 지적 3건(RT 수집 비용 숫자·RT 글줄 경로·`Record` derive)을 [MS-011](../04_implementation/milestones/MS-011.md) TASK-042~044로 등록, M1=하나로 묶음·M2=TASK-042는 v0.1.1 전, TASK-042 D1=`powersave`·`performance` 둘 다(전환은 sudo, 실행 때 Human)·D2=자체 숫자만. TASK-043·044 채택은 기능 논의.
- **2026-11-26 측정 환경 주의(EV-130):** 이 PC의 지연 측정은 AI 세션이 대기 중일 때(백그라운드 실행) 약 600 ms마다 약 0.5 ms 코어가 약 9배 느려지는 사건이 섞인다. 세션이 작업 중일 때는 없다. 지연 측정 조건에 실행 방식을 적고, 기록 0건 행의 응답 시간으로 사건 유무를 본다. 기전(SoC 펌웨어·전원 추정) 확인은 루트 실험이라 Human 판단.
- **2026-11-23 사고 — 하네스 채움이 호스트 루트에:** S2 하네스 첫 구현의 tmpfs 마운트 경로 오류로 F3 디버그 채움이 T500 루트에 들어가 디스크 경고, 이어 832 GB 파일로 루트 100%(즉시 삭제, `fallocate`라 데이터 쓰기 없음). 채우기 직전 같은 chroot 안에서 tmpfs·크기 확인을 넣었고 본 실행 동안 루트 여유 변화 없음(EV-123).

- **2026-11-21 Human 결정 — 버전·릴리즈 계획([MS-010](../04_implementation/milestones/MS-010.md)):** ① MCAP는 vendor를 별칭 crate로(ADR-010 개정 2) ② 라이브러리 의존성 `^` 범위(ADR-009 개정) ③ v0.1.0은 Gate 5 전 GitHub 미리보기(Gate 5 예외) ④ crates.io는 TASK-026 뒤 ⑤ SemVer·0.x 동일 버전·형식 버전 분리([릴리즈 노트 정책](../07_delivery/release_note.md#버전호환-정책)). 계획은 ADR이 아니라 MS-010에 기록하고(Human 「ADR은 아닌 것 같은데」), 기존 ADR 내용이 바뀌는 ①②만 개정 절로 남겼다. 계기: 워크스페이스 밖 소비자 프로젝트가 vendor 전용 API 때문에 컴파일되지 않음(`E0599`) → [TASK-036](../04_implementation/tasks/TASK-036.md).

- **2026-11-21 Human 「INT-002로 하고싶다」 — 후속 Intent 아이디어:** AI가 로그와 소스코드에 접근해 애플리케이션의 자기개선(로그 기반 오류 분석·코드 개선·필요한 로그 추가 제안)을 돕는 분석 도구를 INT-002 Draft로 등록했다. 목표·범위는 미정이고, INT-001 마무리 뒤 구체화한다. 논의 기록은 [INT-002](../02_project_definition/intents/INT-002_ai_assisted_log_analysis.md).

- **완료·문서화된 결정(아카이브 #034):** 2026-11-21 T3 native CI(EV-113~116, GAP-004 Closed)·공개 전환(T2)·Gate 4 수락(로컬 범위, Phase Verify)·`imported_context` 비공개(.gitignore).
- **완료·문서화된 결정(아카이브 #033):** #004 공개 준비(이력 유지·`imported_context`만 제거·`MIT OR Apache-2.0`·단일 저장소, 원본 번들 `~/backup/dot-logger-original-2026-11-21.bundle`), TASK-025 README 영어화, TASK-032·MS-009 마감, ADR-013~016과 그 개정(0 행 생략, `.logger` 예약 토픽), TASK-027·029·030·033·034 범위 결정, 2026-11-15 일정 목표·커버리지 하한. 현재 효력은 각 ADR·Task·[quality_gate](../05_verification/quality_gate.md#2026-11-13-taskms-완료-기준-변경--human-결정)를 따른다.
- **완료 기준(2026-11-13·15, quality_gate):** dot-logger는 범용 라이브러리이고 dot-probe는 첫 사용처다. 실사용처(TASK-026)·native·24h(TASK-024)는 마지막 단계이며 일정 판단에 넣지 않는다.

- **probe 연동 순서:** dot-logger 자체 작업·TASK-025 인계 뒤 별도 dot-probe 세션에서 TASK-026을 진행한다. 원격 성능 잔여는 T7, native/장기는 TASK-024다. RT 재부팅은 ADR-011의 사전 승인·once/back 절차를 유지하며 이 세션에서 dot-probe 저장소를 수정하지 않는다.

- **2026-10-31 Human 승인·권한 위임:** TASK-012 기존 로컬 구현 수락 및 REV-019 개선·검증 후 마감 → TASK-013 착수 승인. 앞으로 승인된 목표의 구현·검증·리뷰 마감/작업 전환 판단과 작업 단위별 커밋·푸시는 AI가 수행·보고한다. 같은 범위 재승인은 받지 않는다. [위임 기준](../01_cowork_protocol/decision_authority_matrix.md#프로젝트-오너의-권한-위임--2026-10-31). 미실행 검증·native 공개 후 조건은 유지한다.

- **TASK-009~022 현재 계약:** 각 Task 문서와 [API §13~17](../03_design_artifacts/interface_contract.md#13-상세-api-설계안)을 따른다. 미수락 잔여(native T3·실앱·PC/RT 성능·장기)는 각 Task와 GAP-002/004에 유지된다. 이 문서에 있던 요약 원문은 [상태 아카이브](state_archive.md) #023으로 옮겼다.

- **2026-10-26 Human 승인:** 「권고 기준선 채택 — 장비·호환 검증은 계획대로 진행」. 상세설계·ADR-008/009·추가 시험 목표·MS 계획을 채택했다. 검증 이월은 면제가 아니다.

- **ADR-010 Accepted / 2026-10-26 Human 승인:** MCAP 0.26.0 채택. 0.25 선택 zstd 경로의 보안 공지를 해소했다. Tokio는 1.51.6 patch. 최종 audit 취약점/unsound 0, `paste` 유지보수 경고 1(GAP-005).

- Gate 1·2 Pass, ADR-003~006 기준선 유지. 1 GB/s 원본+10만 소형/s·32생산자/16파일/128채널·R1 2 GiB 및 512 MiB/4 GiB 비교는 조건부 목표이며 제품 기본값·달성 결과가 아니다.
- **ADR-007 Accepted:** dot-probe 내장형 Ports and Adapters + 제한된 생산자/소비자 파이프라인. 별도 데몬은 첫 범위에 넣지 않는다. 프로세스 장애까지 격리하지 않음.
- **클라이언트 형태 확정:** Rust API + CLI, dot-probe 기존 화면 연동. 명령/통신 상세도 ADR-009 기준선 채택 완료.
- **실제 장치 대체 환경 확정 — ADR-011 Accepted / 2026-10-31:** Human이 현재 Ubuntu PC 실측을 실제 장치 시험으로 대체 수락하고 실물 UPS 없이 시뮬레이션 결과로 판정하도록 승인했다. native는 GitHub 공개 완료 후 진행한다. 기본 부팅은 2026-11-24 7.0.0-44 설치 뒤 **RT 커널**(같은 버전에서 GRUB이 realtime을 앞에 둠, 2026-11-25 확인). generic 행이 필요하면 Human 승인 뒤 `sudo scripts/rt-boot.sh generic`(1회 generic 부팅), RT 행은 `once`, 기본으로 돌리기는 `back`(2026-11-11 실행 EV-070, generic 명령 2026-11-25 추가). 상세 [TASK-022](../04_implementation/tasks/TASK-022.md)·[ADR-011](../03_design_artifacts/adrs/ADR-011_local_pc_simulated_ups_verification.md).
- RT 무대기·별도 중요도·중요 우선 기본값, 보존 모드 옵션과 처리/저장 예산 분리 유지. FR-018은 선택 옵션·기본 off, 전체 약3초는 신호 발생→차단 예산.
- 플랫폼 Tier 1/2 유지. affinity는 간섭 감소이며 완전 격리/보편적 성능 보장 아님. Tier 2 고급 기능 미지원은 capability로 표시한다.
- FR-015는 장비 측정 auto preset만 2026-11-04 TASK-028 S2로 부분 채택(선택·기본 off). 질문 프리셋 TASK-018은 2026-11-22 Human 「하지 않음 — B2로 이관」(Cancelled).

## 활성 Task 요약

Done Task는 [Task 목록](../04_implementation/task_registry.md)을 따른다(47건: TASK-001~017·019~025·027~042·045~051).

| Task | 제목 | 담당 | 상태 | 갱신 | 다음 액션 |
|---|---|---|---|---|---|
| TASK-048 | MS-013 단계 0(골든·spike·H6) | AI | Done | 2026-11-29 | S1 골든 Done(EV-137)·S2 spike ①②⑤ 합격(EV-139) ·F1 A안 승인·S3(EV-140)·S4(EV-141) 합격·S5(EV-142·143)·S6 Done, REV-084 Closed(10건) → 완료. G0 승인(2026-11-29) |
| TASK-049 | MS-013 단계 1(core 복사 observer) | AI | Done | 2026-11-29 | 완료: REV-085 Closed(13건), CI `e806590` 19/19, [EV-144](../05_verification/verification_evidence.md#ev-144)~[146](../05_verification/verification_evidence.md#ev-146) |
| TASK-050 | MS-013 단계 2(네트워크 출력·회계·종료) | AI | Done | 2026-12-03 | 완료: REV-086 Closed(16건), CI `18f989f` 19/19, [EV-147](../05_verification/verification_evidence.md#ev-147)~[153](../05_verification/verification_evidence.md#ev-153). FR-021 runtime·TLS 측정 공개는 TASK-053 |
| TASK-051 | MS-013 단계 3(설정 타입·옵션 파일) | AI | Done | 2026-12-04 | 완료: REV-087~091 Closed, CI run `47316333532`(`ab617f6`) 19/19, EV-154~158 |
| TASK-052 | MS-013 단계 4(스위치·표시·wire·client) | AI | In Progress | 2026-12-12 | **S1 Done**(REV-092 Closed, [EV-159](../05_verification/verification_evidence.md#ev-159)). **S2 Done**(REV-093 Closed, 브랜치 CI `48292184312` 19/19, [EV-160](../05_verification/verification_evidence.md#ev-160)·[EV-161](../05_verification/verification_evidence.md#ev-161)). **S2-T Done**(REV-094 Closed, 브랜치 CI `48514515205` 19/19, EV-162). **S3 Done**(2026-12-12, REV-095 Closed, 브랜치 CI `48801228602`(`5f7bb5f`) 19/19, EV-163). **S4 Done**(2026-12-12, REV-096 Closed, 브랜치 CI `48919995243`(`476574b`) 19/19, EV-164). 다음 S5 |
| TASK-053·054 | MS-013 단계 5·6(처리량 공개 → DB 게이트) | AI | Planned | 2026-12-03 | 스텝·일정은 [MS-013 §7.1](../04_implementation/milestones/MS-013.md#71-task와-일정-2026-11-28-등록) |
| TASK-043 | RT용 미룬 서식 로그 | AI | Planned | 2026-11-23 | MS-011, 0.2 후보 — 기능 논의 |
| TASK-044 | `Record` derive 또는 prost 연동 | AI | Planned | 2026-11-23 | MS-011, 0.2 후보 — 기능 논의 |
| TASK-026 | dot-probe 실제 첫 적용과 화면 연동 | AI | Planned | 2026-11-13 | 프로젝트 마지막 단계(일정 판단 밖) |

## 코드리뷰 현황 (Reviews)

| ID | 범위 | 상태 | 현재 처리/후속 |
|---|---|---|---|
| REV-001~058 | 완료된 core·파일·조회·운영·facade·preset·통합 가드 및 ADR-013 A/B/C 개발 자가검토 | Closed | 회차별 근거는 [리뷰 문서](../05_verification/reviews/)(EV-082~085). native·실앱·성능 이월은 각 Task에 유지 |
| REV-059~072 | 네이티브 복구·runtime·ADR-013 E·`.logger`·viewer·MCAP·재생·T7 저장/ACK/CRC·대시보드·전체 코드·Gate 4 뒤 플랫폼/soak 리뷰 | **Closed** | 회차별 처리·EV는 각 [리뷰 문서](../05_verification/reviews/). 표 원문은 [상태 아카이브](state_archive.md) #035 |
| [REV-073](../05_verification/reviews/REV-073_HARNESS_AND_LATENCY_REVIEW.md) | `f30ae5a..2632b6c` — 플랫폼 후속·시험 검출력·CI·하네스·README 지연 수치 | **Closed** | 11건 수용·조치([EV-131](../05_verification/verification_evidence.md#ev-131)), CI run `45822618242` 19/19 Pass로 위임 수락 |
| REV-074~083 | MS-013 요구·리팩토링 설계 1~10회차(r1~r10) 독립 리뷰 | **Closed** | 지적 12→10→10→6→5→5→4→3→2→0, 57건 모두 수용·r2~r10 반영. [REV-083](../05_verification/reviews/REV-083_MS013_R10_DESIGN_REVIEW.md) Pass로 반복 종료(2026-11-28). 표 원문은 [상태 아카이브](state_archive.md) #037 |
| [REV-084](../05_verification/reviews/REV-084_TASK048_STAGE0_REVIEW.md) | TASK-048 단계 0 마감, 골든·tap·spike·판정·재산정 | **Closed** | 최초 Conditional, 조치 재확인 Pass(10건 조치·추가 지적 0건). `7f109c0` 종료 14개 Pass, 이전 동작은 5·55 ms 모두 실패 |
| [REV-085](../05_verification/reviews/REV-085_TASK049_STAGE1_REVIEW.md) | TASK-049 단계 1 core 복사 observer·revision 라우팅·외부 예약·F1 골든 | **Closed** | 최초 Conditional, 최종 조치 재확인 Pass(13건 조치·추가 지적 0건). `3bc8cdb`에서 producer panic 뒤 시험 종료 확인 |
| [REV-086](../05_verification/reviews/REV-086_TASK050_STAGE2_REVIEW.md) | TASK-050 단계 2 네트워크 출력·손실 회계·종료, `e806590..8afddc2` | **Closed** | 최초·1·2차 Conditional, 3차(`8eb05f9`) Pass. RV-293~308 총 16건 조치 확인·최종 추가 지적 0건. [EV-153](../05_verification/verification_evidence.md#ev-153) |
| [REV-087](../05_verification/reviews/REV-087_TASK051_STAGE3_S0_REVIEW.md) | TASK-051 S0 의존성·설정 계약, `7e5d547`..`cc20c49` | **Closed** | 최초·1차 재확인 Conditional, 2차 재확인 Pass(`cc20c49`). RV-309~320 총 12건 조치 확인·추가 지적 0건 |
| [REV-088](../05_verification/reviews/REV-088_TASK051_STAGE3_S1_REVIEW.md) | TASK-051 S1 `LoggerConfig`·병합·`explain()`, `660e10d`..`f15f847` | **Closed** | 최초·1차 재확인 Conditional, 2차 재확인 Pass. RV-321~324 4건 조치 확인·추가 지적 0건 |
| [REV-089](../05_verification/reviews/REV-089_TASK051_STAGE3_S2_REVIEW.md) | TASK-051 S2 TOML 옵션 파일 및 pin-project-lite yank 해소, `c5782af`..`8d9f9f8` | **Closed** | 최초·1차 Conditional, 2차 Pass(`233b682`..`d328c56`). RV-325~328 조치 확인, 신규·잔여 0건. Human 최종 승인 대기 |
| [REV-090](../05_verification/reviews/REV-090_TASK051_STAGE3_S3_REVIEW.md) | TASK-051 S3 수락 시험, `d721560`..`97e524a` | **Closed** | 최초 Conditional, 1차 재확인 Pass(`7759c3d`..`b01850c`). RV-329~331 조치 확인, 신규·잔여 0건. 최종 수락 대기 |
| [REV-091](../05_verification/reviews/REV-091_TASK051_STAGE3_S4_REVIEW.md) | TASK-051 S4 예시·README·rustdoc·CHANGELOG, `272083e`..`7a18e0b` | **Closed** | 최초·1차 재확인 Conditional, 2차 Pass(`6e2f22d..0769670`). RV-332~335 조치 확인, 신규·잔여 0건. 최종 수락 대기 |
| [REV-092](../05_verification/reviews/REV-092_TASK052_STAGE4_S1_REVIEW.md) | TASK-052 S1 스위치 API·명령 셀, `f4d974e..cad8b37` | **Closed** | 최초·1~9차 Conditional, 10차 Pass(2026-12-08). RV-336~366 31건 조치(호출자 무할당·잠금 무대기, host 잠금 무대기, 호출자 버퍼, 늦은 반환 계수, 마지막 관측값 반환 — RV-351 Human 결정). 브랜치 CI `48073635741` 19/19 |
| [REV-093](../05_verification/reviews/REV-093_TASK052_STAGE4_S2_REVIEW.md) | TASK-052 S2 링 제어 영역·hub fence, `6f8e165..2f3da93` | **Closed** | 최초·1차 Conditional, 2차 Pass, 3차 Conditional(브랜치 CI 실패 시험 조치), 4차 Pass. RV-367~373 조치 확인. 브랜치 CI `48292184312` 19/19(2026-12-09) |
| [REV-094](../05_verification/reviews/REV-094_TASK052_S2T_REVIEW.md) | TASK-052 S2-T 종료 기한 시험, `2d7856f..8c8534e` | **Closed** | 최초·1~3차 Conditional, 4차 Pass(`e9799aa..078d388`). RV-374~377 조치 확인, 신규·잔여 0건. 브랜치 CI `48514515205` 19/19 |
| [REV-095](../05_verification/reviews/REV-095_TASK052_STAGE4_S3_REVIEW.md#10-5차-재확인-2026-12-11) | TASK-052 S3 wire(표시·heartbeat·End frame), 5차 `169c433..0447015` | **Closed** | 최초·1~3차 Conditional, 4·5차 Pass. RV-378~383 조치 확인. 브랜치 CI `48801228602`(`5f7bb5f`) 19/19(2026-12-12) |
| [REV-096](../05_verification/reviews/REV-096_TASK052_STAGE4_S4_REVIEW.md) | TASK-052 S4 client(표시·End·구독 상태), `fca37c6..3a23d09` | **Closed** | 최초 Conditional(P2 4), 1차 재확인 Pass(2026-12-12, 신규·잔여 0건). RV-384~387 조치 확인, 후속 의견 1건(S5 행). 브랜치 CI `48919995243`(`476574b`) 19/19 |

이전 회차별 대상·판정·처리 이력은 [리뷰 문서](../05_verification/reviews/)와 [상태 아카이브](state_archive.md)의 #014·#024·#029 이관을 따른다.

## 다음 시작점

0. **다음 시작점(2026-12-12 #001, S4 Done 뒤):** ① S4 main 반영 main CI `48930237083`(`df8a924`) 19/19 확인됨(14:21 KST). ② TASK-052 S5 호환·마감(wire 호환 행렬 옛·새 client × 옛·새 서버 × Off/Preferred/Required, 링 제어 자리 5번째 제거(2026-12-11 Human), 외부 소비자·공개 표면 gate·CHANGELOG·Miri, REV-096 후속 의견). ③ TASK-052 Done 뒤 「TASK-052 뒤 정리 후보」(기능 논의 안건) 판단.
   - 이력 **(2026-12-12 #001 S3·S4):** ① 브랜치 CI `48801228602`(`5f7bb5f`) 19/19 → TASK-052 S3 Done·REV-095 Closed → main 반영·main CI 확인(초록이 아니면 실패로 보고). ② serde 1.0.230 갱신 Done(`cccf978`, S4 리뷰 범위). ③ S4 client 구현·로컬 검증(EV-164) → REV-096 RV-384~387 조치 → 리뷰 세션 `751a1aca`에서 재확인 Pass → 브랜치 CI → push → S5(호환 행렬·링 자리 5번째 제거). ④ `tc_015_network.rs` 300 ms 가정·기능 논의 안건은 그대로.
   - 이력 **(2026-12-11 #002 마감 시작점):** ① 브랜치 `task-052-s3` push됨(`5f7bb5f`), 마감 커밋 1개는 로컬. ② **브랜치 CI `48801228602` 결과 확인**(REV-095 5차 Pass 뒤 재실행 — 리뷰 문서 §9·§10) → 초록이면 main 반영·main CI → TASK-052 S3 Done·EV-163에 CI 줄. 초록이 아니면(취소 포함) 실패로 보고하고 원인부터 — macOS 러너 부족 취소면 실패 작업만 재실행. ②-1 **serde 1.0.230 갱신**(2026-12-11 Human 「권고대로」): S3 main 반영 뒤 별도 커밋, S4 리뷰 범위에 포함. ③ S4 client(`RemoteEvent::Epoch`·`End`, 구독 상태, `ack_unknown`). ④ S3에서 넘긴 판단 2건은 2026-12-11 결정(예약 자리 S5에서 지움, 구독 수 공개 안 함). ⑤ `tc_015_network.rs` 300 ms 가정·기능 논의 안건은 그대로.
   - 이력 **(2026-12-11 #002):** REV-095 4차 Pass(`169c433`) → push·브랜치 CI `48791600725` 실패 16/19(검사 스크립트 cp1252 읽기 — S3에서 처음 들어간 비ASCII, macOS 1개 러너 부족 취소, Apple 골든 Pass) → `cf12577` CI 검사 스크립트 7개 UTF-8 명시 → 5차 Pass → push·`48801228602`.
   - 이력 **(2026-12-10 #001 마감 시작점):** ① 브랜치 `task-052-s2t`(main `c5514ae`보다 문서 커밋 2개 앞섬)에서 시작한다. main CI `48528004086` 19/19 확인됨. ② S3(wire: 구독 요청 `epoch_markers`, 표시·heartbeat·End frame, 서버 heartbeat 타이머, 종료 표시, REV-093 후속 의견 2건 — TASK-052 S3 행). ③ 잔여 판단: 통합 시험 `tc_015_network.rs` `a_lingering_tap_client_delays_closed_but_not_the_file_verdict`의 300 ms 파일 게시 가정 — `cfg(test)` 훅을 쓸 수 없어 S2-T 범위 밖(TASK-052 S2-T 계획). ④ 기능 논의 안건 2건(아래 1번)은 TASK-052 뒤.
   - 이력 **(2026-12-09 #002):** REV-093 발송 → 최초 Conditional(RV-367~371: 기록 자리·표시 깨우기·ledger 선행 조회·시각 주입 시험·backlog) → 조치(EV-161) → 1차 Conditional(RV-372 조치 중 회귀 `next` 잠금 전 시각, RV-370 잔여) → 조치 → 2차 Pass → 브랜치 CI `48277549201` 18/19(기존 시험 `a_consistent_read…` 진행 가정) → 시험 조치 → 3차 Conditional(RV-373 첫 게시·경계 결정화) → 조치 → 4차 Pass → 브랜치 CI `48290810845` 취소(새 커밋으로 대체) → `48292184312` 19/19 → S2 Done·main 반영.
   - 이력 **(2026-12-09 #001 S2):** S2-a~e 구현(EV-160: 링 제어 영역 K = 4·hub 배포·가입 fence·구독 큐 fence·`MarkerOverflow`·유휴 heartbeat 판정·예약), 새 시험 13개, 돌연변이 8종 검출, 두 Rust 각 972 Pass·feature 23/23. 설계 동작 확인: 빠른 연속 변경 때 표시 구독이 `MarkerOverflow`로 끝남(API §25.4 S2에 명시).
   - 이력 **(2026-12-08~09 #001):** main CI `47851855730` 실패(macOS 시험 훅 잠금 미예열·serde_json `RUSTSEC-2026-0649`·`0650`) 조치 → REV-092 3~10차(RV-349~366: 호출자 버퍼·늦은 반환 계수·host 잠금 무대기·빈 큐 이관·기한 판정 위치·늦은 입장 금지·시험 순서 통제) → 10차 Pass → 브랜치 CI 19/19 → main 반영. Human 결정: RV-349 호출자 버퍼, RV-351 「실패보고가 정확하다면 마지막 상태 반환」, 원칙 「RT는 빠르게, 비RT가 늦어도 SW가 터지지 않게 — 버릴 땐 버리고 보고를 정확히」.
   - 이력 **(2026-12-07 #001):** TASK-052 S1 구현(EV-159) → REV-092 최초 Conditional(11건) → 조치 → 1차 Conditional(잔여 4 + 신규 1) → 조치 → 2차 Conditional(잔여 1 + 신규 1) → 조치·push(2026-12-08). 상시 리뷰 세션 `b4d4920a`는 사용자 요청으로 마감.
   - 이력 **(2026-12-04 #001 시작점):** TASK-051 **Done**(main CI run `47316333532`(`ab617f6`) 19/19). 다음은 **TASK-052**(MS-013 단계 4 — 스위치·표시·heartbeat·End frame, [MS-013 §7.1](../04_implementation/milestones/MS-013.md#71-task와-일정-2026-11-28-등록)) S0부터. 다음 리뷰 요청 시 새 세션을 지정한다(기존 리뷰 세션 마감). 비공개 로그 `session_2026-12-04_001.md`.
   - 이력 **(2026-12-04 #001):** `pin-project-lite` 0.2.19(`b052dae`), REV-089(S2) 1~2차 재확인 → Closed(RV-325~328), S3 수락 시험(REV-090 Closed, RV-329~331), S4 예시·문서(REV-091 Closed, RV-332~335), 브랜치 CI 3회·main CI 19/19, TASK-051 Done.
   - 이력 **(2026-12-03 #001 마감 시작점):** ① S1 push CI run `47126510520`(`c5782af`) 확인 — 초록이 아니면 실패로 보고하고 원인부터(러너 부족 취소면 실패 작업만 재실행). ② S2 후속 회귀는 두 Rust 각 908 Pass(EV-156). ③ [REV-089](../05_verification/reviews/REV-089_TASK051_STAGE3_S2_REVIEW.md) 2차 재확인 Pass → Human 최종 승인 → S2 push(로컬 커밋 묶음). ④ S3 수락 시험(같은 바이너리 + 파일 3개, feature 조합 4종). yank 해소는 `b052dae`(2026-12-04, REV-089 범위에 추가).
   - 이력 **(2026-12-03 #001 S0):** `toml` 1.2.3(`std`·`serde`·`parse`) MSRV 1.85·audit 0건·라이선스, tech_stack 행, API §25.3 초안 → REV-087 Conditional(9) → r2 → 1차 재확인 Conditional(4) → r3 → 2차 재확인 Pass → **S0 Done**, 결정 1~4 「권고대로」. 새 `ci.yml`의 main push 실행 확인(`c972f68` run `47077680807` — macOS 1개 러너 부족 취소로 실패 → 재실행 19/19). Human: 초록이 아니면 실패, macOS는 지금처럼 운용.
   - 이력 **(2026-12-03 #001):** CI `46888975192`(`18f989f`) — Windows contracts 6개 포함 Pass, macOS 2개 러너 부족 취소 → `--failed` 재실행 Pass → TASK-050 완료 기준 대조(FR-019a·021·022·NFR-010, EV-147~153) → **TASK-050 Done**. 실패 메일 12건에 대한 Human 지적으로 [회고](retrospective.md)·push 규칙·`ci.yml`(push=main, concurrency) 반영.
   - 이력 **(2026-12-02 #001 마감):** 최신 CI `46888975192`(`18f989f`) 19/19 확인 → TASK-050 완료 기준 대조(FR-019a·021·022·NFR-010 — 근거는 TASK-050 S1~S6·EV-147~153, FR-021의 「runtime·TLS 측정 공개」는 TASK-053 몫으로 적기) → TASK-050 Done·EV-152·153 CI 줄.** REV-086 Closed(16건, 3차 Pass `d72bdd3`). `9f2c646` run `46882796448`은 Windows contracts 6개가 `sampling_and_writing_allocate_nothing_after_start` 회전 할당(Windows std 경로 UTF-16 변환)으로 실패 → `18f989f`에서 시험 분리. 그 사이 커밋(`765c8c6`·`8eb05f9`·`debab23`) run도 같은 시험이라 Windows 실패가 예상되며 근거로 쓰지 않는다. 실패하면 `18f989f` run 로그부터 본다.
   - 이력 **(2026-12-01 #001):** S3~S5 run 4개 실패 — S3 ledger 문턱(Windows 6.8배) 외에 S4 종료 시험 6개가 Ubuntu·Windows에서 실패(붙잡지 않은 drain·sync·`finish`가 CI에서 200~700 ms 초과, 제품은 늦음을 정확히 보고). `HELD_DEADLINE = 3 s`·문턱 `fresh > stale`(`3b1ba5e`). macOS 취소는 GitHub 러너 부족(「not acquired by Runner」) → 재실행 Pass.
   - 이력 **(2026-11-30 #001):** S3 네트워크 전용 모드(파일 IO 0·§5.10 예약 합계·`Durability::None`·`Plan.sync_every = ZERO`·`PlanWarning::Unused`·`EventError::NotConfigured`·예산 경계 ±1·재연결 1,000회·최대 구독·포화 heap). S2 Done: hub `ledger` 회계·`dot-logger-network` 스레드(K11)·실패 격리·`Health.network`/`durability`, 표면 41/60, 두 Rust 각 802 Pass, CI `46385920050` 19/19([EV-147](../05_verification/verification_evidence.md#ev-147)). K14는 2026-11-30 Human 결정으로 feature `profiling`(EV-148, 첫 관측: hub 잠금 보유가 기록당 최대 항목·경합 1.7회 — TASK-053에서 판단). S4로 넘긴 것: 정지 요청 뒤 링 잔여 송신·ACK 대기·`NetworkFinalized`·기한, 감독 정산의 host 기한 감시.
   - 이력 **(2026-11-29 #002 마감):** CI run `46263172617`(`24e45d6`) → 19/19 Pass(2026-11-30 확인) → TASK-050 S2(네트워크 스레드·hub 회계 — 이벤트 깨우기 K11, 기록당 비용 계측 K14, host가 쥔 `ObserverReader`를 스레드로 넘김) — S0 Done, Q7 2026-11-29 Human 「권고안」 승인, S1 Done(선언·검증·H5 route·Q7 속성, 783 Pass). — [API §25.2](../03_design_artifacts/interface_contract.md#252-facade-네트워크-출력보고종료-task-050-단계-2)(facade 네트워크 출력·보고·종료·Q7 실측·표면 예상 35 → 42 → 53~55)를 썼다. Q7 권고: facade 보고·오류 15개 + core `ObserverCounts`는 0.2에서 `#[non_exhaustive]`(저장소 안 깨짐 0), `Shutdown`·`Logged`·`Level`·설정 값 struct 제외, `RemoteEvent`·`ClientError`는 TASK-052에서. TASK-048·049에서 넘긴 조건은 [TASK-050](../04_implementation/tasks/TASK-050.md) S2·S4 행에 있다. 로컬 spike 브랜치 `spike/task-048-s2-observer`(`7f109c0`)는 참고용, 병합 금지.
   - 이력 **(2026-11-29 #001):** TASK-048 S2 spike ①②⑤ 합격(EV-139). **F1:** 설계의 `Route.observe`·Router/Dispatcher 필드가 골든 `Plan`의 예약 바이트를 6개 구성 모두에서 +88~106 B 바꾼다(산식 값 불변, GPT 세션 교차 검토로 정정·A안 의견 일치) → 2026-11-29 Human 승인(A안: 단계 1에서 예약 바이트 1회 갱신). S3 spike ③ 합격(EV-140). S4 spike ④ 합격(EV-141). S5 H6 1차 합격(EV-142) → S5 잔여·S6 Done(EV-143: legacy tap 무손실 상한 k 0.9·K11 이벤트 깨우기 필요·남은 단계 1~5 = 20~24 인일). REV-084 Closed(RV-270~279 10건) → **TASK-048 Done**. **G0 승인(2026-11-29) → TASK-049 S1~S4 Done(EV-144: core observer·revision별 observe·`Plan` 골든 1회 갱신) → S5 [REV-085](../05_verification/reviews/REV-085_TASK049_STAGE1_REVIEW.md) Closed → 남은 CI 확인·TASK-049 마감 반영.** G0는 「S6까지 진행」 지시를 착수 승인으로 본 개발 세션 해석을 REV-084 의견에 따라 확인 대기로 고쳤다.
   - 이전 **(2026-11-28 #002 마감):** TASK-041 v0.1.1 Done([pre-release](https://github.com/lim8603/dot-logger/releases/tag/v0.1.1), EV-136), TASK-048 S1 골든 Done(EV-137)·tap flush 꼬리 수정(EV-138, CHANGELOG Unreleased). 다음은 **TASK-048 S2 spike ①②⑤**(일정 [MS-013 §7.1](../04_implementation/milestones/MS-013.md#71-task와-일정-2026-11-28-등록)) → S5 H6 go/no-go(Human 보고) → TASK-049~053.
1. **순서(2026-11-23 Human):** ~~TASK-024 S5~~(2026-11-24 Done) → ~~TASK-039 할당 경로~~(2026-11-24 Done, EV-125) → ~~TASK-040 혼합 장시간~~(2026-11-25 Done, EV-126) → ~~TASK-042 `try_log` 지연 분포~~(2026-11-26 Done, EV-129) → **REV-073 반입·조치 → MS-012(TASK-045~047)**(2026-11-26) → ~~TASK-041 v0.1.1~~(2026-11-28 Done, EV-136) → **MS-013 TASK-048~053**(기능 논의에서 채택한 출력 구성 안건, 2026-11-28 등록) → **MS-010 2단계 전 남은 기능 논의** → TASK-026.
   - 기능 논의 안건: facade DB 출력·재시작 자동 복구·ENOSPC 뒤 회복과 `IoPoisoned` 뒤 RT 수락 정책·Health 회복 표시(`RecordsFailed`가 `SyncOverdue`를 가림)·외부 공간 압박 시 링 최소 보존·**원격 구독 keepalive(조용한 단절 미감지, EV-123 F4)**·CLI `tail` 종료 결과 구분(`Gone`/초과 끊김이 `unknown`)·**원격 구독 실패 원인 구분(로컬 예산 부족과 서버 구독 한도가 같은 `ClientError::Remote(Limit)`, viewer는 둘 다 「upstream unavailable」로 알리고 재시도 — 설정 오류가 시간 초과로만 보임, EV-124. CLI `tail`도 출력 상한 도달과 서버 한도가 같은 `limit`·exit 3, EV-126)**·**Windows·macOS 짧은 대기 해상도(작은 슬롯 처리량 — Windows CI에서 작은 기록 약 1,300건/s, 링·이벤트 시험 5개가 조합당 약 6분, EV-128)**·**레벨 skip 호출의 시계 읽기 약 100 ns(레벨 확인을 앞당기면 거의 0, TASK-042 S1)**·**TASK-043 RT 미룬 서식 로그·TASK-044 derive/prost(0.2 후보)**·**`Writer` 연결 거부(요청 전송 전)도 `Unknown` — `NotSent` 구분 여부(EV-135 관찰 ①)**·**InfluxDB 3 조회(SQL/InfluxQL) — `query_numeric`은 v3에서 Flux 404(TASK-046, EV-134, MS-012 M3)**·**출력 구성 선택·네트워크 전용 연구 모드(2026-11-26 Human R1~R3 → [MS-013](../04_implementation/milestones/MS-013.md) Approved r10, TASK-048~054)**·B1/B2.
   - **기능 논의 안건 추가(2026-12-08 Human 「안건에 올리고 TASK-052 먼저 끝내」):**
     - **TASK-052 뒤 정리 후보(2026-12-12, 외부 AI 의견 검토 — Human 「꼭 필요한 것만 놓치지 말고」):** RV-336~383 48건을 제목으로 나누면 시험 결정성·검출력 15·스레드 타이밍 14·문서 불일치 7·상태·순서 누락 6·예산 4·도구 2. ① 시험 결정화 공통 도구(S2-T의 `cfg(test)` 기한 훅·`ObservedReceiver` 방식 일반화, `tc_015_network.rs` 300 ms 잔여 포함) — 가장 큰 묶음 ② MS-013 상태기계 그림 한 장(core·발행 셀·네트워크·tap의 `Closed` AND, 명령 셀, hub 기록 상태, 구독 상태 — 새 표가 아니라 §5.6·§5.9 기존 표에 연결) — TASK-053 측정 구간 정할 때 씀. `apply(event, state)` 전면 수렴은 소유자가 다른 CAS 셀을 한 잠금·한 스레드로 묶게 되어 RT 무대기 결정과 충돌하므로 제외, 단일 소유 전이(hub 기록·구독 상태)의 순수 함수 분리만 ① 중에 판단.
     - **로그 안의 손실·불확실성 표시(정책):** 「AI가 이 로거를 쓴 SW를 좋아하게」 — 물리적으로 못 버텨 버린 것이 있으면 기록 안에 「버림이 있었다·부정확할 수 있다」가 남아야 한다. 원칙 후보: 로그를 읽는 모든 기본 경로가 그 구간의 손실·불확실성을 함께 돌려준다. 2026-12-08 조사(현재 상태): 파일마다 `.logger/loss` 누적 계수(Baseline·sync마다·Quiescent/FinalPartial)와 생산자별 순번은 있음. 공백 — ① query·replay·CLI `query`가 손실 채널을 건너뛰고 경고 없음(`dot-logger loss`만 해석) ② 끝 잘림(crash·전원·단일 출력 IO 실패)은 순번 구멍 없음 ③ 입구 거절은 개수만, 시각 없음 ④ 네트워크 손실은 기록 파일에 없음(손실 JSONL은 선택·fsync 없음·재시작 때 밀림) ⑤ 보존 삭제·`Closing` 중 거절 미계수 ⑥ `FacadeReport`(종료 보고) 파일 미저장. INT-002와 같은 줄기. 원칙: RT는 빠르게, 비RT 저장은 늦어도 SW가 터지지 않게 — 버릴 땐 버리고 보고를 정확히(2026-12-08 Human).
     - **Probe 반입 요청 4건(2026-12-08, Probe TASK-259 S0 — 막는 것 없음·급하지 않음):** ① 이전 세션 파일 총량 관리(보존 상한이 세션마다라 재시작 잦은 이동로봇에서 쌓임) ② 기본 `Logger` 비상 flush(기한·파일 순위, 지금은 `control` 전용) ③ 작업 스레드 우선순위 지정(CPU는 `Budget::worker_cpus` 있음)·스레드 설정 상속 문서화 ④ 기존 tracing subscriber 위 `Layer` 또는 `tracing_event` + `Writer` 예제. 참고로 Probe는 v0.1.1 고정·로봇마다 Logger 하나·sync 250 ms로 계획을 확정했다. 결정 통보처: dot-probe Pulse 세션 `orca_session_id:a9b992b8-0dd7-4cfc-b8b8-23424658954b`(메인 PC, 2026-12-08 세션 관리자 통보로 교체).
   - 장시간·대용량 실행은 시간·쓰기량을 먼저 알리고 승인받는다. 채움 시험은 같은 실행 맥락에서 대상 tmpfs를 확인한 뒤에만.
2. **마지막 단계:** TASK-026 실사용처 적용은 일정 판단 밖이다. TASK-024는 2026-11-24 Done이고, 24h·멀티 OS CI·게이트는 1.0.0 직전에 다시 한다(MS-010 3a, T8). TASK-018은 Cancelled(B2).

### 기능 논의 안건 — 출력 구성 선택과 네트워크 전용 모드 → [MS-013](../04_implementation/milestones/MS-013.md)

Human 요구 R1~R3, 결정 C1~C11, 설계와 회차별 반영 이력은 [MS-013](../04_implementation/milestones/MS-013.md)에 있다. REV-074~082의 지적 57건은 r2~r10에 반영됐다. [REV-083](../05_verification/reviews/REV-083_MS013_R10_DESIGN_REVIEW.md)에서 이전 지적 해소와 새 지적 0건을 확인해 독립 재리뷰 반복 조건을 충족했다. 설계 결정(MS-013 §2.2 P1~P7·§2.3 H1·H3~H8·§2.4·§9.2 Q1~Q8)은 2026-11-28 Human 「모두 권고대로 승인」. 2026-11-28 개발 세션이 반입하고 ADR-017~019·FR/NFR·TC-015·TASK-048~054를 등록했다(MS-013 §7.1 일정). 구현은 TASK-048부터(TASK-041 2026-11-28 Done).

## 승인·재개 제약

기존 구현·검증·수락·작업 전환·작업 단위별 커밋/푸시 위임은 유지한다. 새 범위·공개 전환·선택 기능 자동 착수로 확대하지 않는다. native 공개 후(T3)·PC/RT/장기/실앱·설정/비교·지속 실앱 통합·Gate4/5 미완료 조건은 유지한다. 상세 승인/이전 에디터 진단 정정·과거 재개 메모는 [상태 아카이브](state_archive.md)의 #014 이관과 관련 Task/API를 따른다. 개발1.96.0·MSRV1.85·Miri nightly-2026-10-26 고정, 전역 rustup default/사용자 에디터 설정은 변경하지 않는다.

## 선택 로딩

- [도메인](../03_design_artifacts/domain_model.md), [API §13~17](../03_design_artifacts/interface_contract.md#13-상세-api-설계안), [데이터](../03_design_artifacts/data_model.md), [CLI](../03_design_artifacts/ui_spec.md).
- [MS 목록](../04_implementation/milestone_registry.md): 12개 MS, [Task 목록](../04_implementation/task_registry.md): 47개 Task(TASK-018 Cancelled). 선행조건·변경 대상·첫 실패/DoD·상대 인일 추정(계획 승인, 납기 확정 아님).
- [요구 추적표](../05_verification/test_case.md#3-요구사항설계구현테스트-추적-체크리스트): INT 1 + FR 24 + NFR 10 + CON 7 = 42행(2026-11-28 MS-013 FR-019a~023·NFR-009·010 추가, Not Run). MS별 구현/테스트 체크·코드/EV 연결. TC-001의 TASK-002 하위 EV-001 로컬/native, TC-002 소형 EV-002 로컬/native·원본 EV-003 로컬, TC-003 분배 EV-004·완료/제어 EV-005 로컬 Pass; 후속/native/장비 시험 잔여.
- 2026-10-26 조사(비공개 원시 근거: `imported_context/research_2026-10-26_detailed_design.md`): 공식 자료와 dot-probe 코드 관측, 기술 후보/사실/미검증 분리.
- 이전 결정 근거가 필요할 때만 ADR-003~006·요구 §12~17·Story 상세·개인 로그를 추가로 읽는다.

## 이월 백로그

다음 T = T9 / 다음 B = B3. 트리거 감시는 AI 책임이다.

| ID | 항목 | 트리거 | 관련 | 출처 |
|---|---|---|---|---|
| T1 | ROS 2 파일 호환·토픽 연동 필요/범위 검토 | dot-probe 첫 적용 완료가 확인된 때 | INT-001 / OQ-008 / TASK-026 | 2026-10-25 Human Q5 |
| T8 | 1.0.0 직전 재검증 — 후보 revision으로 24h soak(TASK-040 혼합 경로 포함)·멀티 OS CI(3 OS × 2 Rust·exchange)·Gate 4/5 재판정([MS-010](../04_implementation/milestones/MS-010.md) 3a) | MS-010 4단계(v1.0.0) 착수 또는 1.0.0 후보 revision 확정 시 | MS-010 / TASK-024 / quality_gate | 2026-11-24 Human 「모두 승인, 그러나 24시간 테스트와 멀티OS CI, 게이트는 최종 릴리즈 1.0.0 직전 다시 할 수있게」 |
| T4 | facade 소형 기록 slot 직접 encode 별도 설계(scratch encode + byte ring 복사 대체) | TASK-023 S2 P1(256B) 측정에서 encode·복사 비용이 의미 있게 나온 때 | NFR-001 / API §18.3 / TASK-027 S3d / TASK-023 S2 | 2026-11-07 Human 「승인」·백로그 기록 요청 |

범위 밖 백로그 B:

| ID | 항목 | 트리거 | 관련 | 출처 |
|---|---|---|---|---|
| B1 | TASK-033 S3 기능 공백(범위 밖, 일정 판단 제외): UC-02 오래된 기록 덮어쓰기·정책 선택, UC-05 high-water 지표, UC-07 시간 기준 rate·출력/상태별 rate, UC-10 정규식·프로필 채널 선택, UC-11 시계 객체 주입·epoch 이전 표시, UC-12 사용자 파일 metadata·첨부, UC-14 `log` kv·span, UC-16/19 요청 시 분할·sync(facade ④), UC-18 backtrace, UC-21 panic hook·signal, UC-22 쓰기 오류 재열기, UC-23 압축, UC-24 반복·step·remap·real 순서, UC-25 병합·필터 export, UC-28 원격 일시정지·분할·snapshot, UC-29 상태 기반 기록, UC-31 텍스트 검색 | 사용처 요구 또는 Human 요청 시 | [TASK-033](../04_implementation/tasks/TASK-033.md#uctc-대응--s3-2026-11-15) | 2026-11-15 Human 「모두 권고대로」 |
| B2 | FR-015 질문 프리셋 — 짧은 질문에 답하면 `Sizing`을 채워 주는 설정 추천 흐름(CLI 마법사 등). 과신 추천·자동 적용 금지는 TASK-028 규칙을 따른다 | 사용처 요구 또는 INT-002 구체화 시 | [TASK-018](../04_implementation/tasks/TASK-018.md) Cancelled / FR-015 | 2026-11-22 Human 「하지 않음 — B2로 이관」 |
**T2 해소**(2026-11-21 공개 전환), **T3 해소**(2026-11-22 EV-113~116, native CI 3 OS × 2 Rust Pass·GAP-004 Closed — 다른 OS 사이 파일 교환·24h는 TASK-024), **T5 해소**(EV-066~068), **T6 해소**(EV-083: Envelope scratch 복사 제거, 정량 효과 미측정). T1·T4는 미도래이며 EV-088 재측정에서도 256B 인코드·복사 p50은 시계 대조와 같은 21ns였다. **T7 해소**(포화 회복 EV-097, P5 EV-103, LAN P4 EV-104, 유선 P4-bulk EV-105). native 실행을 공개 후로 정한 것은 공개 전환 요청이 아니므로 T2를 발동하지 않는다. OQ는 T/B에 중복 등록하지 않는다.

## 열린 결정과 검증 공백

| ID | 상태/현재 제약 | 다음 행동 |
|---|---|---|
| OQ-002 | ADR-011로 현재 PC 실측·UPS 시뮬레이션 수락 확정. local-pc-v1 수치 Approved(EV-021), UPS 하위 EV-043 수락·성능/RT 실측 잔여 | 실앱/성능 harness·RT 부팅 확인 후 현재 PC 성능/TC-012·장기 통합 실행 |
| OQ-003 | 계약/US-002 AC6~10 승인. 장비별 보호량·실제 앱/장비 수명 수락은 미검증 | TASK-004~009·021·022 및 장비 검증 |
| OQ-004 | 구조·클라이언트·형식/DB/통신 채택. patch/MSRV 로컬/native CI 확인(EV-001), 실제 DB·장비 호환 잔여 | TASK-019·022 호환 확인 |
| OQ-005 | 계측 비용 ≤5%·안정 추정 오차 ≤20% 및 점검/변경/시험 계획 승인. FR-015 제안 | 관련 Task 실행 검증. 질문 프리셋은 B2 |
| ONB-001 | lim8603·solo 확인 완료, 공식 산출물 생성 세부 미정 | docs 공식 생성 전에만 확인 |
| GAP-001·002·005 | PC 환경 확정·프로필/후속 TC 실행 잔여·paste 경고. GAP-003 Closed, GAP-004 Closed(2026-11-22 native CI, EV-116) | [검증 근거](../05_verification/verification_evidence.md) 참조 |
| Closed GAP·RV | GAP-006~010·RV-006~035 로컬 조치/수락 완료(native는 GAP-004 이월) | 원문 [상태 아카이브](state_archive.md) #023 |

리스크 RSK-001~007은 [risk_register](../02_project_definition/risk_register.md) 유지. 특히 borrowed API의 실제 앱 수명 적합성, MCAP active reader/인덱스 예산, DB timestamp 충돌, gRPC 복사 비용은 해당 Task에서 검증한다.

## 최근 작업·이력

- 2026-12-12 #001 — 브랜치 CI `48801228602`(`5f7bb5f`) 19/19 확인 → TASK-052 S3 Done·REV-095 Closed, main 반영. 외부 AI 정리 제안 검토 → TASK-052 뒤 정리 후보로 기록.
- 2026-12-11 #002 마감 — REV-095 4·5차 Pass, 브랜치 CI `48791600725` 실패 16/19(Windows 검사 스크립트 cp1252 읽기) → `cf12577` CI 검사 스크립트 UTF-8 명시 → 브랜치 CI `48801228602` 재실행(결과는 다음 세션). serde 1.0.230 갱신은 S3 main 반영 뒤(Human 「권고대로」).
- 2026-12-10 #001 — REV-094 RV-374 조치 2회(수신 경계 기록 + 실제 시간 상한 → 리뷰 지적으로 시험용 수신기 주입 `ObservedReceiver`·`ReceiveProbe`, 상한 시간 단정 제거)·RV-377(주입 시험은 `Timeout` 변환·넘긴 값만) → 4차 재확인 Pass. 로컬 `--all-features` 978 Pass, 브랜치 CI `48514515205` 19/19 → **TASK-052 S2-T Done**·main 반영. 상시 리뷰 세션 `50189319`로 교체.
- 2026-12-02 #001 마감 — REV-086 1~3차 재확인 → Closed(RV-293~308 16건), `9f2c646` CI Windows 할당 시험 실패 → `18f989f` 수정(CI 대기), 손실 파일 시험 임시 디렉터리 drop guard(`debab23`).
- 2026-12-02 #001 — REV-086(Codex, Conditional P1 2·P2 8·P3 1) 11건 수용·조치: ledger 쪽 봉인 정산·칸 소유 확인·비차단 리스너 정지·네트워크 종료 실패 보고·게시 epoch 일관 읽기·손실 파일 기준선/남김 자리/할당 0·셀 실패 확정, 새 시험 11, 두 Rust 각 844 Pass. 1차 재확인 5건(registry 비차단·`(id, Weak)` 조회·퇴역 구간 닫기·쓰기 실패 집계) 조치 `765c8c6`, 새 시험 4, 848 Pass — [EV-153](../05_verification/verification_evidence.md#ev-153).
- 2026-12-02 #001 — CI 확인(고칠 것 없음), EV-149 CI 줄·[EV-150](../05_verification/verification_evidence.md#ev-150)(S4)·[EV-151](../05_verification/verification_evidence.md#ev-151)(S5) 작성, **TASK-050 S6**: 모드별 보장표(README·`logger` rustdoc, NFR-010), 레시피 `l3_network.rs`(L1 + 6), 외부 소비자 네트워크 전용 계약, CHANGELOG `is_success()` 강조 — [EV-152](../05_verification/verification_evidence.md#ev-152).
- 2026-12-01 #001 — **S3~S5 CI 실패 수정**(`3b1ba5e`, 시험만): S4 종료 시험 기한 `HELD_DEADLINE = 3 s`, S3 ledger 문턱 `fresh > stale`. 두 Rust 각 663 Pass(`-p dot-logger --all-features`), CI `46659202182` 19/19(macOS는 러너 부족 취소 후 재실행).
- 2026-11-30 #001 — **TASK-050 S3~S5**: S3 네트워크 전용(`f949b6c`, EV-149; heap 시험 패키지가 S2 단일 seqlock 결함 발견 → 묶음별 seqlock), S4 종료 판정(`c0e07a9`·`29db630`, 발행 셀·`NetworkReport`·판정표 행별 시험), S5 `loss_file`(`9073a74`, Human A안 시간 구간). 두 Rust 각 833 Pass. CI·EV-150·151은 다음 세션.
- 2026-11-30 #001 — K14 계측 방식 Human 결정(D안 「profiling, 권고대로」) → feature `profiling`·`dot_logger::profiling` 구현, 두 Rust 각 804 Pass, CI 디스크 부족(조합 21개) → 조합마다 `cargo clean -p dot-logger`(`69cb91e`), CI `46409458450` 19/19, 첫 관측(release 참고값) — [EV-148](../05_verification/verification_evidence.md#ev-148).
- 2026-11-30 #001 — **TASK-050 S2 Done**(`27b3016`): hub `ledger` 잠금 회계(L2·L3, 항목 시작·offer·항목 끝·봉인), `dot-logger-network` 스레드와 이벤트 깨우기(K11 돌연변이 검출), 스레드 실패 격리(`OutputLosing`), `Health.network`·`Durability`, 표면 36 → 41, 두 Rust 각 802 Pass — [EV-147](../05_verification/verification_evidence.md#ev-147). 자가검토에서 고친 것: 실패 봉인이 관리 요청(GetStatus·ApplyConfig)까지 막던 것.
- 2026-11-29 #001 — **TASK-049 Done**: CI에서 macOS `tc_004_storage` 예산 정확 맞춤 시험 실패 발견 → Router가 observer 두 끝을 상자 하나에 담음(+64 → +16 B, 시험 수정 없음), `Plan` 골든 단계 1 최종값(Linux·macOS 실측) — [EV-146](../05_verification/verification_evidence.md#ev-146). REV-085 Closed(13건), CI `e806590` 19/19.
- 2026-11-29 #001 — REV-085(Codex, Conditional P1 1/P2 4/P3 3) 8건 수용·조치, 시험 5개 추가(두 Rust 각 773 Pass), 골든 불변 — [EV-145](../05_verification/verification_evidence.md#ev-145).
- 2026-11-29 #001 — TASK-049 S1~S4: API §25.1, 내부 출력 모델(`65ba8a1`), core 복사 observer(`8dbe850`, `tc_015_observer` 10·단위 1, 두 Rust 각 768 Pass), F1 골든 바이트 1회 갱신(Linux·macOS arm64 실측, 임시 브랜치 삭제) — [EV-144](../05_verification/verification_evidence.md#ev-144). REV-085 요청.
- 2026-11-29 #001 — **TASK-048 Done**: REV-084(Codex) Conditional → RV-270~279 10건 수용·조치(spike `6a2cdfe`·`7f109c0` 모델 결함 수정·결정적 시험, EV·MS-013·TASK 정정) → 재확인 Pass·Closed. G0 단계 1 착수 승인은 Human 확인 대기.
- 2026-11-29 #001 — TASK-048 S5 잔여·S6: legacy tap 기준선(k 0.9 무손실 상한, 파일 P의 약 1/65, K14 등록)·K11 깨우기(임시 브랜치 CI, 이벤트 깨우기 필요)·S6 재산정·main 두 Rust 각 757 Pass — [EV-143](../05_verification/verification_evidence.md#ev-143). REV-084 독립 리뷰(Codex, Conditional P2 6/P3 3) → 9건 수용·조치(spike `6a2cdfe`).
- 2026-11-29 #001 — TASK-048 S5: H6 프로필 하네스(로컬 spike `6b1d755`, tmpfs·SSD 0·약 13분)로 P = k 58(112 MB/s), 파일 + observer 0.8P·P 무손실, 포화 감소 −5.1% — [EV-142](../05_verification/verification_evidence.md#ev-142). G0 Human 결정 대기.
- 2026-11-29 #001 — TASK-048 S4: 호출자 감독 종료 독립 모델(로컬 spike `86084cc`)로 §7 ④ 10개 합격, 돌연변이 6개 검출 — [EV-141](../05_verification/verification_evidence.md#ev-141).
- 2026-11-29 #001 — TASK-048 S3: 스위치 명령 CAS 독립 모델(로컬 spike `d0fd480`)로 §5.6 결과표·host 정지·경합·host 종료·IO panic·보관 조건 합격, 돌연변이 4개 검출 — [EV-140](../05_verification/verification_evidence.md#ev-140). F1 A안 Human 승인·GPT 세션 교차 검토.
- 2026-11-29 #001 — TASK-048 S2: 로컬 spike `8b4d7f3`(병합·push 안 함)에서 observer 분배 안 복사·보유 턴 0·tracked target 0(K12)·복사 예산·경우표 ①~⑤ 합격, 발견 F1(골든 `Plan` 바이트) — [EV-139](../05_verification/verification_evidence.md#ev-139).
- 2026-11-28 #002 — TASK-048 S1: 골든 6개(`tc_015_golden`·`tc_015_golden_tap`, macOS arm64 `Plan` 실측값), 발견한 tap flush 꼬리 결함을 Human 요청으로 수정(`2017ae3`, CI 19/19, [EV-137](../05_verification/verification_evidence.md#ev-137)·[EV-138](../05_verification/verification_evidence.md#ev-138)).
- 2026-11-28 #002 — TASK-041 v0.1.1: CHANGELOG `[0.1.1]`·README·버전 0.1.1·MCAP 헤더 버전 문자열, CI run `46141876909` 19/19, 태그 `v0.1.1`(`ed2b66a`)·pre-release·태그 소비자 Pass([EV-136](../05_verification/verification_evidence.md#ev-136)).
- 2026-11-28 #001(이어서) — REV-083 반입(Pass·0건, REV-074~083 Closed) → MS-013 Approved r10, [ADR-017](../03_design_artifacts/adrs/ADR-017_output_model_copy_observer.md)~019·FR-019a~023·NFR-009·010·TC-015·TASK-048~054 등록, 일정 MS-013 §7.1.
- 2026-11-27~28 — MS-013 r1~r10: REV-074~082 지적 57건 모두 수용(r2~r10), REV-083 Pass, 2026-11-28 설계 결정 Human 승인. 회차별 원문은 [상태 아카이브](state_archive.md) #037·MS-013 §11~19(비공개 세션 로그: `session_2026-11-27_00{1,2}.md`·`session_2026-11-28_001.md`).

완료 상세 원문과 이전 이력은 [상태 아카이브](state_archive.md) #030~031·#033~037 및 관련 EV·세션 로그에 보존한다.
