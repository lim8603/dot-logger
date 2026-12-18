# REV-098 — TASK-055 v0.2.0-alpha.1 릴리즈 S1(공개 문서·버전) 독립 리뷰

| 항목 | 내용 |
|---|---|
| 일자 / 리뷰어 | 2026-12-18 / Antigravity (독립 리뷰 전용 세션 `2a4e063e`) |
| 대상 | [요청서](REV-098_REQUEST.md), 브랜치 `task-055-v0.2.0-alpha.1`의 `3c5b4ff..1ba22d9`, [TASK-055](../../04_implementation/tasks/TASK-055.md) S1, [CHANGELOG.md](../../../CHANGELOG.md) `[0.2.0-alpha.1]`, [README.md](../../../README.md), [release_note.md](../../07_delivery/release_note.md), [MS-010](../../04_implementation/milestones/MS-010.md) 1b 행, `Cargo.toml`·`vendor/mcap-0.26.0/Cargo.toml`·`Cargo.lock`, [EV-166](../verification_evidence.md#ev-166) |
| 종합 판정 | 최초 **Conditional** (P1 0건, P2 3건, P3 3건). 1차 재확인 **Pass** — 신규·잔여 P1 0건, P2 0건, P3 0건 (§5) |
| 상태 | **Closed**(2026-12-18) — RV-390~395 조치 확인(1차 재확인 Pass, `6f55e83`), main 반영(`5c63d2c`)·main CI `50302642968` 19/19로 위임 수락 |

## 1. 요약정리

버전 일관성(`0.2.0-alpha.1`), MCAP 헤더 `library`(`dot-logger/0.2.0-alpha.1`), CLI `--version`, 외부 소비자 오프라인 빌드, v0.1.1 wire 양방향 호환, 시험 수(실측 1,029 → 약 1,030) 및 0.1.1 장시간·장애 주입 근거 구분은 사실과 일치하며 P1 결함은 없다. 다만 공개 문서의 사실성·일관성 측면에서 **P2 3건**(미결정 DB 조합을 "0.2.0 전 예정"으로 단정, 표시 구독의 유휴 heartbeat를 keepalive 단절 감지로 오독하게 서술, 이미 포함된 클라이언트 표시 지원을 "TASK-052 S4에서 읽는다"로 남긴 모순)과 **P3 3건**(비파괴 항목의 Breaking 오분류, 0.1 `remote()`/`RemoteHub` 사용자의 예약 +393,296 B 증가 및 `StartError::Undeclared` 누락, `serde_json` RUSTSEC 보안 갱신 안내 누락)을 지적한다.

| 확인 | 독립 결과 |
|---|---|
| Breaking change 목록 완전성 | `v0.1.1..1ba22d9`의 `tests/api-surface/logger.txt`와 전 크레이트 `pub` API 전수 대조 결과, `#[non_exhaustive]` 15개·`Missing::Output`·`Route.observe`·`RoutingConfig.observer`·`Resource::External`·`RemoteEvent`/`ClientError`·`is_success()`·`budget()`·시작 오류 순서는 정확히 반영됐다. 단, 비파괴 항목 2건(`QueryBudget` `Clone`/`Debug`, 0.2 신규 타입 `ObserverCounts` `#[non_exhaustive]`)이 Breaking에 잘못 포함(RV-393)됐고, 기존 `remote()`/`RemoteHub` 예산 증가(+393,296 B)와 `StartError::Undeclared`가 누락됐다(RV-394). |
| 새 소개·Verified·Known issues 사실성 | 시험 수(EV-166 1,029 Pass → 약 1,030), CI 3 OS(Ubuntu 24.04·Windows Server 2025·macOS 15) × 2 Rust(1.96.0·1.85)·교환 시험·Miri 목록(`.github/workflows/ci.yml`), `PROTOCOL_MAJOR = 1`, MCAP `PROFILE = "dot-logger/standard/2"`, v0.1.1 wire 양방향 호환(`tc_015_wire_compat` 3/3 Pass), 0.1.1 장시간·장애 주입 구분은 모두 사실과 맞다. 반면 `CHANGELOG.md` 29줄의 "Both are planned before 0.2.0."(RV-390), keepalive 문장(RV-391), 188줄의 "reads these frames in TASK-052 S4."(RV-392), `serde_json` RUSTSEC 보안 안내 누락(RV-395)을 확인했다. |
| 범위 밖 표시 | 「DB 조합 미포함」과 처리량 미공개가 `README.md`·`CHANGELOG.md`·`release_note.md`·`MS-010.md`에 모두 적혀 있으나, `CHANGELOG.md` 29줄의 "Both are planned before 0.2.0."이 미수락·미결정인 DB 조합(FR-019b, TASK-054)을 예정으로 오인시킨다(RV-390). |
| 버전 일관성·MCAP·CLI | `cargo metadata`로 워크스페이스 8개 크레이트(공개 4 + `dot-logger-mcap` + 시험 3) 모두 `0.2.0-alpha.1` 일치, `Cargo.lock` 변경도 워크스페이스 8개만 해당함을 확인. `dot-logger --version` → `dot-logger 0.2.0-alpha.1`, `os_exchange`로 쓴 MCAP 헤더에 `dot-logger/0.2.0-alpha.1` 기록 및 읽기 검증 통과. 저장소 잔여 `0.1.1`은 `tc_015_wire_compat.rs`·`tc_015_golden.rs` 주석·`README.md` 0.1.1 근거 표기뿐이다. |
| SemVer 사전 릴리즈(`0.2.0-alpha.1`) | `README.md`·`CHANGELOG.md`의 git 의존(`tag = "v0.2.0-alpha.1"`, `version` 미지정)과 내부 `dot-logger-mcap` 의존(`version = "0.2.0-alpha.1", path = "vendor/mcap-0.26.0"`)은 `check-external-consumer.py --offline`에서 정상 해석·실행됐다. 외부 소비자가 `version = "0.2"`를 병기할 때의 주의점은 후속 의견에 남겼다. |
| 한국어 릴리즈 노트 대조 | `release_note.md`의 EV-144~166·TASK-048~055·REV-084~097·마크다운 링크는 모두 실재하며 일치한다. 단, 영어 CHANGELOG와 공통인 K9' keepalive 문구(RV-391), `ObserverCounts` Breaking 기재(RV-393), `remote()` 예약 증가·`StartError::Undeclared`(RV-394), `serde_json` 보안 갱신 누락(RV-395)을 함께 맞춰야 한다. |

## 2. 파일 변경표

| 구분 | 파일 | 내용 |
|---|---|---|
| 생성 | 이 리뷰 문서 | REV-098 독립 판정 및 검증 근거 |
| 수정 | [project_state.md](../../06_evolution/project_state.md) | 코드리뷰 현황에 REV-098 Open 등록 |
| 검토 | [CHANGELOG.md](../../../CHANGELOG.md) | `[0.2.0-alpha.1]` 소개·설치·범위 밖·Added·Changed(3절)·Fixed·Verified·Known issues |
| 검토 | [README.md](../../../README.md) | Status(0.2 alpha)·설치 태그(`v0.2.0-alpha.1`)·Verification 절 |
| 검토 | [Cargo.toml](../../../Cargo.toml), [vendor/mcap-0.26.0/Cargo.toml](../../../vendor/mcap-0.26.0/Cargo.toml), [Cargo.lock](../../../Cargo.lock) | 워크스페이스 8개 crate 버전 `0.2.0-alpha.1` 갱신 |
| 검토 | [release_note.md](../../07_delivery/release_note.md), [MS-010.md](../../04_implementation/milestones/MS-010.md), [TASK-055.md](../../04_implementation/tasks/TASK-055.md), [task_registry.md](../../04_implementation/task_registry.md), [verification_evidence.md](../../05_verification/verification_evidence.md) | 릴리즈 노트 v0.2.0-alpha.1 절·버전 정책·MS-010 1b·EV-166 |

## 3. 클래스(타입) 변경표

이번 S1 커밋(`3c5b4ff..1ba22d9`)은 제품 코드의 `struct`/`enum`/`trait` 변경이 없다(버전 문자열과 공개·작업 문서 변경만 포함). `v0.1.1..1ba22d9`의 공개 타입 변화 대조 결과는 §1·§4(RV-393·RV-394)에 기록했다.

## 4. 리뷰 포인트

| ID | 중요도 | 위치·계약 | 문제 | 처리 제안 | 처리담당 판정 | 상태 |
|---|---|---|---|---|---|---|
| RV-390 | P2 | [CHANGELOG.md](../../../CHANGELOG.md#L26-L29), [MS-013 §5.7](../../04_implementation/milestones/MS-013.md#L413), [TASK-054](../../04_implementation/tasks/TASK-054.md#L19-L30) | DB 출력 조합(FR-019b)은 설계 게이트 전 미수락이며 0.2 포함 여부 자체가 Human 미결정인데 "Both are planned before 0.2.0."으로 단정했다 | 처리량 측정·공개(0.2.0 전 예정)와 DB 출력 조합(설계 검토 뒤 결정, 0.2.0 포함 미정)을 구분해 적는다 | 수용 — 조치 확인 (§5) | Resolved |
| RV-391 | P2 | [CHANGELOG.md](../../../CHANGELOG.md#L294-L296), [release_note.md](../../07_delivery/release_note.md#L95), [transport.rs](../../../crates/dot-logger-client/src/transport.rs#L1231-L1232) | 표시 구독의 서버 idle heartbeat는 유휴 lease 유지 전용이고 클라이언트 단절 감지가 없는데, 비표시 구독만 keepalive가 없는 것처럼 서술해 오해를 유발한다 | 모든 구독에서 조용한 단절을 감지하는 keepalive는 여전히 없으며, 표시 구독의 heartbeat는 서버 유휴 lease 유지 전용임을 명시한다 | 수용 — 조치 확인 (§5) | Resolved |
| RV-392 | P2 | [CHANGELOG.md](../../../CHANGELOG.md#L188-L189) (참고: [#L62-L63](../../../CHANGELOG.md#L62-L63), [#L154-L156](../../../CHANGELOG.md#L154-L156)) | `[0.2.0-alpha.1]`에 S3 당시 Unreleased 문장 "The client reads these frames in TASK-052 S4."가 남아 바로 다음 불릿과 모순된다 | 188줄을 삭제하고, 0.1.1 대비가 아닌 개발 중 상대 문구(`ObservedRecord` "new field"·5번째 자리 제거)와 내부 TASK/MS 기호를 릴리즈 관점으로 정리한다 | 수용 — 조치 확인 (§5) | Resolved |
| RV-393 | P3 | [CHANGELOG.md](../../../CHANGELOG.md#L225-L226), [#L260-L261](../../../CHANGELOG.md#L260-L261), [release_note.md](../../07_delivery/release_note.md#L86) | 0.1 코드를 깨지 않는 `query::QueryBudget`의 `Clone`/`Debug` 추가와 0.2 신규 타입 `routing::ObserverCounts`의 `#[non_exhaustive]`가 Breaking Changes에 들어 있다 | `QueryBudget` 트레이트 추가와 `ObserverCounts`의 `#[non_exhaustive]`를 `Added`로 옮기고 `release_note.md` Breaking Changes에서도 뺀다 | 수용 — 조치 확인 (§5) | Resolved |
| RV-394 | P3 | [CHANGELOG.md](../../../CHANGELOG.md#L228-L264), [release_note.md](../../07_delivery/release_note.md#L82-L86), [#L98-L101](../../07_delivery/release_note.md#L98-L101) | 0.1 기존 `remote()` tap·`RemoteHub`에도 적용되는 `RemoteLimits::reservation()` +393,296 B 증가가 Breaking/업그레이드 메모에 없고, `StartError::Undeclared`도 `Changed` 나열에서 빠졌다 | 0.1 `remote()`/`RemoteHub` 사용자의 예약 메모리 증가 영향(+393,296 B, 기본 한도)을 `Changed`와 업그레이드 메모에 명시하고 `StartError::Undeclared`를 함께 적는다 | 수용 — 조치 확인 (§5) | Resolved |
| RV-395 | P3 | [CHANGELOG.md](../../../CHANGELOG.md#L265-L273), [release_note.md](../../07_delivery/release_note.md#L76-L81), 커밋 `6c33e33` | `v0.1.1..HEAD`에서 `Cargo.lock`의 `serde_json`을 1.0.157로 올려 `RUSTSEC-2026-0649`·`0650`을 해소했으나, v0.1.1(`### Security`/`S1`)과 달리 안내가 누락됐다 | `CHANGELOG.md`에 `### Security` 절과 `release_note.md`에 보안 행을 추가해 자체 `Cargo.lock` 사용자에게 `cargo update -p serde_json`을 안내한다 | 수용 — 조치 확인 (§5) | Resolved |

### RV-390 — 미수락·미결정인 DB 조합을 "Both are planned before 0.2.0."으로 단정했다

**[리뷰어]** [CHANGELOG.md](../../../CHANGELOG.md#L26-L29)는 범위 밖 두 항목(DB 출력 조합과 네트워크 출력 무손실 처리량 공개)을 적은 직후 **"Both are planned before 0.2.0."** 이라고 단정한다. 그러나 [MS-013 §5.7](../../04_implementation/milestones/MS-013.md#L413)은 "FR-019b는 단계 6까지 미수락"이라고 못 박고 있고, [TASK-054](../../04_implementation/tasks/TASK-054.md#L19-L30)는 설계 게이트만 맡으며 **"0.2에 넣을지, 다음 버전으로 미룰지(H)"** 가 아직 Human 미결정 상태다. 외부 공개 문서에 미승인 약속을 남기지 않도록, 처리량 측정·공개는 0.2.0 전 예정이고 DB 출력 조합은 별도 설계 검토 후 결정(0.2.0 포함 미정)임을 분리해 적는다.

**[처리담당]** 수용. CHANGELOG 소개를 「처리량은 0.2.0 전에 공개, DB 조합을 0.2.0에 넣을지는 설계 검토 뒤 결정」으로 나눴다. 릴리즈 노트 핵심 요약도 같은 구분(TASK-054 Human 결정·TASK-053 0.2.0 전 예정)으로 고쳤다.

### RV-391 — 표시 구독의 유휴 heartbeat를 keepalive 단절 감지로 오독하게 서술했다

**[리뷰어]** [CHANGELOG.md](../../../CHANGELOG.md#L294-L296)은 `"Subscriptions that do not ask for markers still have no keepalive (as in 0.1.1); only the command timeout ends one whose connection stops silently."`로, [release_note.md](../../07_delivery/release_note.md#L95) `K9'`은 `"표시를 요청하지 않은 구독은 여전히 keepalive 없음(표시 구독만 서버 heartbeat)"`로 적었다. 그러나 `crates/` 전체에 HTTP/2·TCP keepalive 설정이 없고, [MS-013 §1.4](../../04_implementation/milestones/MS-013.md#L94)·[§5.6](../../04_implementation/milestones/MS-013.md#L405) 및 [transport.rs](../../../crates/dot-logger-client/src/transport.rs#L1231-L1232)(`// Heartbeats only keep the server's idle lease; nothing to report.`)가 명시하듯 표시 구독의 서버 idle heartbeat는 건강한 연결의 서버 유휴 lease 만료를 막는 용도일 뿐이며, 클라이언트가 heartbeat 부재로 조용한 단절을 감지하지 못한다(클라이언트 `next()`는 표시 구독이든 아니든 heartbeat를 삼키고 `self.timeout` 동안 이벤트가 없으면 스트림을 닫지 않은 채 `TimedOut`만 반환한다). 현재 문장은 표시 구독에는 keepalive 단절 감지가 있다고 오독하게 만들고, [README.md](../../../README.md#L415-L416)(`"A connection that stops silently is not detected by a subscriber (no keepalive yet)."`)와도 어긋난다. 두 문서 모두 **조용한 단절을 감지하는 keepalive는 여전히 없고(명령 기한으로 호출을 끊어 대응), 표시 구독의 서버 heartbeat는 유휴 lease 유지용일 뿐**임을 정확히 적는다.

**[처리담당]** 수용. CHANGELOG Known issues를 「어떤 구독도 조용한 단절을 감지하지 못함(keepalive 없음, 0.1.1과 같음), 호출은 기한에 끝남, 표시 구독의 유휴 heartbeat는 서버 유휴 lease 유지용이고 단절 감지에 쓰지 않음」으로, 릴리즈 노트 K9'도 같은 뜻으로 고쳤다. README 문장(`no keepalive yet`)과 맞는다.

### RV-392 — `CHANGELOG.md`에 S3 당시 Unreleased 미래형 문장과 개발 중 상대 서술이 남아 있다

**[리뷰어]** [CHANGELOG.md](../../../CHANGELOG.md#L188)의 스위치 표시 원격 프로토콜 불릿 끝에 **`"The client reads these frames in TASK-052 S4."`** 가 그대로 남아 있다. 바로 다음 줄([#L189](../../../CHANGELOG.md#L189))이 클라이언트 표시 지원(`Client switch markers`)을 이미 이 릴리즈의 `Added` 기능으로 소개하고 있으므로, 188줄은 이 릴리즈에 클라이언트 지원이 없는 것처럼 보이는 직접적 사실 모순이다. 아울러 같은 `[0.2.0-alpha.1]` `Added` 절에 0.1.1 대비가 아닌 개발 중 Unreleased 잔재도 함께 남아 있다: [#L62-L63](../../../CHANGELOG.md#L62-L63)(v0.1.1에 없던 0.2 신규 타입 `ObservedRecord`를 `"has a new original field"`로 서술), [#L154-L156](../../../CHANGELOG.md#L154-L156)(0.1.1에 없던 네트워크 출력의 S2→S5 5번째 자리 제거 서술), 그리고 `[0.1.0]`·`[0.1.1]` 공개 절에는 없던 내부 기호(`MS-013 stage 1~4`, `TASK-051/052 S*`, `C1`, `K14`). 최소한 모순 문장인 188줄을 제거하고, 위 개발 중 상대 서술과 내부 작업 기호도 0.1.1 대비 공개 릴리즈 관점으로 정리한다.

**[처리담당]** 수용. 「The client reads these frames in TASK-052 S4.」를 지웠다. `[0.2.0-alpha.1]` 절의 내부 기호(MS-013 stage·TASK-051/052 S*·C1·K14)를 모두 뺐고(`awk` 범위 grep 0건), 개발 중 상대 서술은 0.1.1 대비로 고쳤다 — `ObservedRecord::original`은 새 필드가 아니라 원본을 싣는다는 설명으로, 5번째 자리 제거 서술은 삭제(「ring reserves exactly those four control slots」만 남김).

### RV-393 — 0.1 코드를 깨지 않는 항목 2건이 Breaking Changes로 분류됐다

**[리뷰어]** 1) [CHANGELOG.md](../../../CHANGELOG.md#L225-L226)(`Changed (breaking for direct users of the core routing types)`): `query::QueryBudget`에 표준 트레이트 `Clone`과 `Debug`를 추가 구현한 것은 orphan rule상 기존 0.1 코드를 깨지 않는 순수 추가 변경이다. `### Added`로 옮겨야 맞다.
2) [CHANGELOG.md](../../../CHANGELOG.md#L260-L261)(`Changed (breaking for facade users)`) 및 [release_note.md](../../07_delivery/release_note.md#L86): `routing::ObserverCounts`는 `git show v0.1.1:crates/dot-logger/src/routing/types.rs` 확인 결과 v0.1.1에 존재하지 않았던 0.2 신규 타입이다(TASK-049에서 추가, TASK-050에서 `#[non_exhaustive]` 부여). 0.2 신규 타입의 `#[non_exhaustive]`는 0.1 사용자 코드를 깨지 않으며, core routing 타입이 facade breaking 절에 섞여 있기도 하다. `ObserverCounts`의 `#[non_exhaustive]`는 `Added`의 observer 항목으로 옮기고 `release_note.md` Breaking Changes에서도 뺀다.

**[처리담당]** 수용. `QueryBudget`의 `Clone`·`Debug`를 Added로 옮기고 core routing Breaking 절에서 뺐다. `ObserverCounts`의 `#[non_exhaustive]`는 facade Breaking 나열에서 빼고 core copy observer Added 항목에 적었다. 릴리즈 노트 Breaking Changes에서도 빼고, 깨지지 않는 추가라는 한 줄을 남겼다.

### RV-394 — 기존 0.1 `remote()`/`RemoteHub` 사용자의 예약 메모리 증가(+393,296 B)와 `StartError::Undeclared`가 Breaking·업그레이드 안내에서 빠졌다

**[리뷰어]** [adapters/remote/types.rs](../../../crates/dot-logger/src/adapters/remote/types.rs#L62-L103)에서 `RemoteLimits::reservation()`의 구독당 송신 몫이 `2 * message_bytes` → `5 * message_bytes + 20`으로 늘면서 기본 한도(4구독 × 32 KiB) 기준 예약이 **+393,296 B** 커졌다. 이 함수는 새 `network_output`뿐 아니라 0.1.1부터 있던 `LoggerBuilder::remote()`(legacy tap, [logger/mod.rs](../../../crates/dot-logger/src/logger/mod.rs#L1271))와 고급 경로 `RemoteHub`([hub.rs](../../../crates/dot-logger/src/adapters/remote/hub.rs#L690))에서도 동일하게 호출되므로, v0.1.1에서 `remote()` 또는 `RemoteHub` 메모리를 예약 경계에 맞춰 둔 0.1 사용자는 업그레이드 시 `StartError::InsufficientMemory` / `BudgetError`를 겪을 수 있다(v0.1.1에서는 macOS +64 B 증가도 `release_note.md` Breaking Changes에 별도 명시했다). 현재는 `CHANGELOG.md` `Added`의 스위치 표시 문단([#L180-L186](../../../CHANGELOG.md#L180-L186))에만 묻혀 있어 0.1 `remote()` 사용자가 놓치기 쉽다. 아울러 `StartError::Undeclared`도 `StartError::Conflict`·`Degradation::OutputLosing`·`PlanWarning::Unused`와 달리 [CHANGELOG.md](../../../CHANGELOG.md#L251-L256) `Changed`와 [release_note.md](../../07_delivery/release_note.md#L86)에 빠졌다. 두 문서의 `Changed`/업그레이드 메모에 `remote()`·`RemoteHub` 예약 증가 영향과 `StartError::Undeclared`를 보강한다.

**[처리담당]** 수용. facade Breaking 절에 「Remote reservations are larger, also for the 0.1 `remote()` tap and an advanced-path `RemoteHub`」 항목(구독당 송신 몫 두 메시지 → 다섯 메시지 + 20 B, 기본 한도 +393,296 B, 기본 `Logger`는 `StartError::Budget`, external 파티션에 더할 것)을 넣고, `StartError` 새 변형에 `Undeclared`를 더했다. 릴리즈 노트 Breaking Changes·업그레이드 메모에도 같은 내용.

### RV-395 — `serde_json` 보안 권고(`RUSTSEC-2026-0649`·`0650`) 갱신 안내가 누락됐다

**[리뷰어]** `v0.1.1..1ba22d9` 사이 커밋 `6c33e33`에서 `Cargo.lock`의 `serde_json`을 `1.0.154` → `1.0.157`로 올려 `RUSTSEC-2026-0649`·`RUSTSEC-2026-0650`을 해소했다(그 외 yanked 해소로 `pin-project-lite` 0.2.19 `b052dae`, `serde` 1.0.230 `cccf978`). `Cargo.toml`의 `serde_json = "1.0.154"`는 하한 범위이므로, v0.1.1에서 자체 `Cargo.lock`을 유지한 채 `v0.2.0-alpha.1` 태그로 올리는 소비자는 `cargo update -p serde_json`을 실행하지 않으면 1.0.154가 남을 수 있다. v0.1.1([CHANGELOG.md](../../../CHANGELOG.md#L354-L359) `### Security`, [release_note.md](../../07_delivery/release_note.md#L142) `S1`)과 같은 형식으로 `serde_json 1.0.157` 보안 갱신 안내를 추가한다.

**[처리담당]** 수용. CHANGELOG에 `### Security`(`serde_json` 1.0.157, RUSTSEC-2026-0649·0650, `cargo update -p serde_json`)를, 릴리즈 노트 버그 수정 표에 S2 행과 업그레이드 메모 한 줄을 넣었다.

### 후속 의견 (Pass를 막지 않음)

- **SemVer 사전 릴리즈(`0.2.0-alpha.1`) 사용·후속 승격 주의:** 현재 안내(`git = "...", tag = "v0.2.0-alpha.1"`, `version` 미지정)는 Cargo에서 정상 해석되나, 외부 소비자가 `version = "0.2"` 또는 `"^0.2.0"`을 함께 적으면 SemVer 사전 릴리즈 규칙상 `0.2.0-alpha.1`과 매치하지 않아 실패한다(`version` 생략 또는 `"0.2.0-alpha.1"` 명시 필요). 또한 다음 alpha(`0.2.0-alpha.2`) 승격 시 [Cargo.toml](../../../Cargo.toml#L24)의 `mcap` 의존 `version`과 [vendor/mcap-0.26.0/Cargo.toml](../../../vendor/mcap-0.26.0/Cargo.toml#L9)을 함께 올려야 한다.
- **`lib.rs` `# Features` 표 누락(범위 밖):** [crates/dot-logger/src/lib.rs](../../../crates/dot-logger/src/lib.rs#L43-L50)의 `# Features` 표에 `config-file` feature가 빠져 있다(`README.md:368`에는 존재). 이번 S1 diff 범위 밖이나 0.2.0 전 함께 보강할 만하다.
- **참고(공백 검사):** `git diff --check 3c5b4ff..1ba22d9`에서 [verification_evidence.md](../../05_verification/verification_evidence.md#L2898) 끝의 빈 줄 1건이 감지됐다.

**[처리담당] 후속 의견 처리:** ① SemVer — CHANGELOG 설치 블록 아래와 릴리즈 노트 업그레이드 메모에 「태그 옆에 `version`을 쓰지 않거나 `"0.2.0-alpha.1"`로, `"0.2"`는 사전 릴리즈와 맞지 않음」을 넣었다. 다음 alpha 때 `mcap` 의존 버전을 함께 올리는 것은 TASK-055 절차로 남긴다. ② `lib.rs` `# Features` 표에 `config-file` 행을 넣었다(rustdoc `-D warnings` Pass). ③ `verification_evidence.md` 끝 빈 줄을 지웠다(`git diff --check` 0).

### 독립 실행

- 버전·CLI·MCAP 확인:
  - `cargo +1.96.0 metadata --format-version 1 --locked` → 워크스페이스 8개 crate(`dot-logger`, `dot-logger-api-consumer`, `dot-logger-cli`, `dot-logger-client`, `dot-logger-mcap`, `dot-logger-network-heap`, `dot-logger-rt-allocation`, `dot-logger-viewer`) 모두 `0.2.0-alpha.1` 확인.
  - `cargo +1.96.0 run --locked -p dot-logger-cli -- --version` → `dot-logger 0.2.0-alpha.1` 출력 확인.
  - `cargo +1.96.0 run --locked -p dot-logger --example os_exchange -- write <tmp>` + `verify <tmp>` → 생성된 MCAP 헤더에 `dot-logger/0.2.0-alpha.1` 바이트 포함 및 4개 파일 40,000건 읽기 검증 통과 확인.
- 호환·외부 소비자·정적 검사:
  - `cargo +1.96.0 test --locked -p dot-logger-client --features remote --test tc_015_wire_compat` → 3/3 Pass.
  - `python3 scripts/check-external-consumer.py --toolchain 1.96.0 --offline` → 기본·`remote`·`full` 모두 Pass.
  - `cargo +1.96.0 fmt --all --check` → 통과.
  - `cargo +1.96.0 clippy --workspace --all-targets --all-features --locked -- -D warnings` → 경고 0.
  - 마크다운 상대 링크 검사(`README.md`, `CHANGELOG.md`, `release_note.md`, `TASK-055.md`, `MS-010.md`) → 깨진 링크 0건.
  - `git diff --check 3c5b4ff..1ba22d9` → `verification_evidence.md:2898` EOF 빈 줄 1건(후속 의견 참고).
- **미실행/미확인:** Rust 1.85.0(MSRV) 개별 재실행, 워크스페이스 전체 1,029건·feature 행렬 23/23·rustdoc·Windows·macOS CI·Miri·태그 소비자 빌드(EV-166 및 main CI·S4 근거로 위임).

## 5. 1차 재확인 (2026-12-18)

대상 `8d0c01f..6f55e83`(조치 커밋 `6f55e83`). **Pass — 신규·잔여 P1 0건, P2 0건, P3 0건.** RV-390~395 6건 및 후속 의견 3건의 해소와 회귀 없음을 확인했다. main 반영·main CI 19/19(S3) 및 Human 확인 뒤 태그·pre-release(S4)가 남았다.

### 해소 확인

- **RV-390 (Resolved):** [CHANGELOG.md](../../../CHANGELOG.md#L33-L35)와 [release_note.md](../../07_delivery/release_note.md#L45)가 처리량 측정·공개(0.2.0 전 예정)와 DB 출력 조합(설계 검토·게이트 뒤 Human 결정)을 정확히 분리해 서술한다.
- **RV-391 (Resolved):** [CHANGELOG.md](../../../CHANGELOG.md#L313-L316)과 [release_note.md](../../07_delivery/release_note.md#L97)(`K9'`) 모두 어떤 구독도 조용한 단절을 감지하지 못하며(keepalive 없음, 호출은 기한에 끝남) 표시 구독의 유휴 heartbeat는 서버 유휴 lease 유지 전용임을 명시해 [README.md](../../../README.md#L415-L416)와 일치한다.
- **RV-392 (Resolved):** [CHANGELOG.md](../../../CHANGELOG.md#L188-L194)에서 `"The client reads these frames in TASK-052 S4."`가 제거됐고, `[0.2.0-alpha.1]` 절 내 내부 작업 기호(`TASK-`·`MS-0`·`REV-`·`EV-`·`FR-`·`NFR-`·`C1`·`K14`) 재검색 0건 및 개발 중 상대 서술(`ObservedRecord::original` [#L68-L69](../../../CHANGELOG.md#L68-L69), 제어 자리 4개 [#L159-L160](../../../CHANGELOG.md#L159-L160)) 정리를 확인했다.
- **RV-393 (Resolved):** `query::QueryBudget` `Clone`/`Debug`([#L217-L218](../../../CHANGELOG.md#L217-L218))와 `routing::ObserverCounts` `#[non_exhaustive]`([#L48](../../../CHANGELOG.md#L48))가 `Added`로 이동하고 [CHANGELOG.md](../../../CHANGELOG.md#L225-L276)·[release_note.md](../../07_delivery/release_note.md#L86) Breaking 목록에서 제외됐다.
- **RV-394 (Resolved):** [CHANGELOG.md](../../../CHANGELOG.md#L257-L266)과 [release_note.md](../../07_delivery/release_note.md#L87-L88)·[#L102](../../07_delivery/release_note.md#L102)에 0.1 `remote()` tap·`RemoteHub`의 `RemoteLimits::reservation()` +393,296 B 증가(`StartError::Budget` 변형명 코드 일치 확인)와 `StartError::Undeclared`가 모두 반영됐다.
- **RV-395 (Resolved):** [CHANGELOG.md](../../../CHANGELOG.md#L286-L290) `### Security`와 [release_note.md](../../07_delivery/release_note.md#L80)·[#L103](../../07_delivery/release_note.md#L103)(`S2`)에 `serde_json` 1.0.157(`RUSTSEC-2026-0649`·`0650`, `cargo update -p serde_json`) 안내가 추가됐다.
- **후속 의견 3건 확인:** ① SemVer 사전 릴리즈 주의([CHANGELOG.md](../../../CHANGELOG.md#L25-L27), [release_note.md](../../07_delivery/release_note.md#L102), [TASK-055.md](../../04_implementation/tasks/TASK-055.md#L32-L34)) ② [lib.rs](../../../crates/dot-logger/src/lib.rs#L50) `# Features` 표 `config-file` 행 추가 ③ [verification_evidence.md](../../05_verification/verification_evidence.md) 끝 빈 줄 제거 확인.

### 독립 실행

- `cargo +1.96.0 fmt --all --check` → 통과.
- `RUSTDOCFLAGS="-D warnings" cargo +1.96.0 doc -p dot-logger --all-features --no-deps --locked` → 경고 0 통과.
- `git diff --check 3c5b4ff..6f55e83` → 출력 0건 통과.
- `awk '/^## \[0\.2\.0-alpha\.1\]/,/^## \[0\.1\.1\]/' CHANGELOG.md | grep -E 'TASK-|MS-0|REV-|EV-|FR-|NFR-|\bC1\b|\bK14\b'` → 0건 확인.
- **미실행/미확인:** Rust 1.85.0(MSRV) 개별 재실행, 워크스페이스 전체 시험·feature 행렬·Windows·macOS CI·Miri·태그 소비자 빌드(코드 로직 변경은 `lib.rs` 문서 주석 1줄뿐이며 main CI S3·태그 S4에서 확인).
