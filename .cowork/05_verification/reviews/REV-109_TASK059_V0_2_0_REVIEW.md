# REV-109 — TASK-059 v0.2.0 릴리즈 S1 및 git-flow 전환 독립 리뷰

| 항목 | 내용 |
|---|---|
| 일자 / 리뷰어 | 2026-12-21 / Antigravity (독립 리뷰 전용 세션 `27bca39c`, `orca_session_id:27bca39c-b9ba-4b10-8a8a-65a913d3e34c`) |
| 대상 | [요청서](REV-109_REQUEST.md), 브랜치 `release/0.2.0`의 `4da4a23b..aeb65838` (`733387eb`[= `task-059`]·`77d658a4`·`4388818f`·`aeb65838`), `Cargo.toml`·`vendor/mcap-0.26.0/Cargo.toml`·`Cargo.lock`, [CHANGELOG.md](../../../CHANGELOG.md) `[0.2.0]`, [README.md](../../../README.md), [release_note.md](../../07_delivery/release_note.md), [MS-010.md](../../04_implementation/milestones/MS-010.md), [TASK-055.md](../../04_implementation/tasks/TASK-055.md), [TASK-059.md](../../04_implementation/tasks/TASK-059.md), [task_registry.md](../../04_implementation/task_registry.md), [EV-176](../verification_evidence.md#ev-176), [.github/workflows/ci.yml](../../../.github/workflows/ci.yml), [coding_convention.md](../../04_implementation/coding_convention.md), [project_state.md](../../06_evolution/project_state.md) |
| 종합 판정 | 최초 **Conditional** (P1 0건, P2 2건, P3 3건). 1차 재확인 **Pass** — 신규·잔여 P1 0건, P2 0건, P3 0건 (§5) |
| 상태 | **Closed** (2026-12-21) — RV-434~438 조치 확인(1차 재확인 Pass, `60d40cbb`·`2d647ffe`), main CI `51753236489`(`22cb299c`) 19/19로 위임 수락 |

## 1. 요약정리

버전 일관성(공개 4개·vendor 별칭 `dot-logger-mcap`·내부 시험 4개 총 9개 crate 모두 `0.2.0`, `Cargo.lock` 워크스페이스 9줄만 갱신, `.cowork` 제외 `0.2.0-alpha` 0건, `dot-logger --version` → `dot-logger 0.2.0`, MCAP 헤더 `dot-logger/0.2.0`, 골든·wire 호환·외부 소비자·fmt·Clippy 통과)과 `ci.yml`의 git-flow `push.branches: [main, develop]` 전환(YAML 유효, `concurrency` ref별 분리, 19개 job 호환)은 모두 건전하며 P1 결함은 없다.

다만 Pass를 막는 **P2 2건·P3 3건**이 확인되었다:
- **RV-434 (P2):** [README.md:281-287](../../../README.md#L281-L287)의 `Outputs and what each guarantees` 본문(`without counting them`)과 보장표(`Tap copies: only the subscriber, as gaps`)가 0.2.0에 포함된 TASK-057(`FacadeReport::tap`·`Health::tap`), [crates/dot-logger/src/logger/mod.rs:40-46](../../../crates/dot-logger/src/logger/mod.rs#L40-L46), [CHANGELOG.md:214-222](../../../CHANGELOG.md#L214-L222)와 정면 모순된다.
- **RV-435 (P2):** [release_note.md:102](../../07_delivery/release_note.md#L102) `K12`가 같은 문장 안에서 `"64 KiB는 RT raw 풀 Capacity 거절이 먼저(어느 풀인지 미측정)"`라고 적어, 미측정 항목을 앞부분에서 `"RT raw 풀"`로 단정하는 내부 모순이 발생한다.
- **RV-436 (P3):** [CHANGELOG.md](../../../CHANGELOG.md) `[Unreleased]`+`[0.2.0-alpha.1]` 병합 뒤 누락·참조 3건 — `Changed`의 `Health` 새 필드 목록에 `tap` 누락([#L260-L261](../../../CHANGELOG.md#L260-L261)), `Fixed` 첫 불릿의 `"as above"`가 사이에 `Changed` 3개 절(68줄)이 끼어 모호해짐([#L290-L294](../../../CHANGELOG.md#L290-L294)), 하단 참조 링크 `[0.2.0]` 정의 누락([#L536-L537](../../../CHANGELOG.md#L536-L537)).
- **RV-437 (P3):** 작업·계획 문서 정합성 누락 — [release_note.md:88-93](../../07_delivery/release_note.md#L88-L93) `Breaking Changes`에 기본 수신 창 128칸 예약 증가와 `Health::tap` 누락 및 [#L54](../../07_delivery/release_note.md#L54) `REV-102` 중복 기재, [MS-010.md](../../04_implementation/milestones/MS-010.md) `갱신` 날짜·`상태 메모`·`## 관련 Task`(`TASK-059`) 누락 및 삭제된 `v0.2.0-alpha.1` 404 링크 잔존.
- **RV-438 (P3):** 추가 범위(git-flow) — [coding_convention.md:88-89, 107](../../04_implementation/coding_convention.md#L88-L107)의 `.cowork/` 단독 `develop` 커밋의 push 시점(단독 push 시 `ci.yml`에 `paths-ignore`가 없어 19개 job 전체 실행)과 [TASK-059.md:31](../../04_implementation/tasks/TASK-059.md#L31)의 `release/0.2.0 → develop` 역머지(태그 달린 `main` 머지 커밋이 `develop` 조상에 들어오지 않음) 경계 명시 필요.

| 확인 항목(요청서 §1·§4) | 독립 결과 |
|---|---|
| §1.1 버전 일관성 | `cargo +1.96.0 metadata --format-version 1 --locked`로 워크스페이스·벤더 9개 crate(`dot-logger`, `-cli`, `-client`, `-viewer`, `-mcap`, `-api-consumer`, `-network-heap`, `-rt-allocation`, `-throughput`) 모두 `0.2.0` 일치 확인. `Cargo.lock` 변경은 해당 9줄뿐. 비-`.cowork` `git grep '0\.2\.0-alpha'` 0건, 하위 크레이트 README·예제 잔존 0건. `dot-logger --version` → `dot-logger 0.2.0`, `os_exchange` 생성 MCAP 4개 모두 `dot-logger/0.2.0` 포함·40,000건 검증 통과, `tc_015_golden`(4/4)·`tc_015_golden_tap`(2/2)·`tc_015_wire_compat`(5/5) Pass. |
| §1.2 CHANGELOG `[0.2.0]` | `[Unreleased]` 4개 불릿(128칸 창·`NetworkOutput::window`·`FacadeReport::tap`/`Health::tap`·tap 고정)이 누락·중복 없이 병합됐고, 0.1.1 대비 `"up from the slots' sum capped at 4 MiB"`는 `v0.1.1:logger/remote.rs:150`(`bytes.min(4 * 1024 * 1024)`)과 일치, 내부 기호(`TASK-`/`MS-0`/`REV-`/`EV-`/`FR-`/`NFR-`/`alpha`) 0건, 사전 릴리즈 `version` 안내 삭제 적정, Verified 처리량·H6(`≤ 1.8%`) 수치 일치. 단 `Health::tap` 누락·`Fixed`의 `"as above"` 모호화·하단 `[0.2.0]` 링크 누락(**RV-436**). |
| §1.3 README | Status(`pre-release (0.2)`), 설치 태그(`tag = "v0.2.0"`), 시험 수(`about 1,070` — `--list` 실측 1,079건 중 5 ignored = 1,074 실행, EV-176 일치) 적정. 단 `Outputs and what each guarantees`의 `remote()` tap 설명·표가 TASK-057과 정면 모순(**RV-434**). |
| §1.4 릴리즈 노트·계획 문서 | 배포 형태 규칙(꼬리표 미사용·버전 이름 Human 결정)과 MS-010 2단계 `"호환이면 0.2.x, 깨지면 0.3.0"`은 2026-11-21 SemVer·2026-12-21 Human 결정과 일치. `R21`·`R22`·`F5` 정확. 단 `K12`의 `"RT raw 풀 ... (어느 풀인지 미측정)"` 내부 모순(**RV-435**)과 `Breaking Changes`·`MS-010` 누락(**RV-437**). |
| §1.5 공개 이력 정직성 | 삭제된 `v0.2.0-alpha.1`이 공개 저장소에 2026-12-19~21 노출됐으나 `CHANGELOG.md`에는 언급이 없다. Human 철회 결정·§1.1 비-`.cowork` `0.2.0-alpha` 0건 기준과 상충하는 정책 선택이므로 **후속 의견(Human 확인 권장)**으로 기록. |
| §4 추가 범위(git-flow) | `ci.yml` YAML 정상, `push.branches: [main, develop]`과 `concurrency` ref별 그룹(`github.ref`)이 서로 간섭하지 않으며 모든 job이 ref 하드코딩 없이 호환. `git diff --check 4da4a23b..release/0.2.0` 공백 오류 0건. 단 `.cowork/` 단독 커밋의 `develop` push 정책과 `main` → `develop` 역머지 대상·브랜치 정리 경계 보완 필요(**RV-438**). |

## 2. 파일 변경표

| 구분 | 파일 | 내용 |
|---|---|---|
| 생성 | 이 리뷰 문서 | REV-109 독립 판정 및 검증 근거 |
| 수정 | [project_state.md](../../06_evolution/project_state.md) | 미처리 리뷰 및 코드리뷰 현황에 REV-109 Open 등록(세션 `27bca39c`) |
| 검토 | [Cargo.toml](../../../Cargo.toml), [vendor/mcap-0.26.0/Cargo.toml](../../../vendor/mcap-0.26.0/Cargo.toml), [Cargo.lock](../../../Cargo.lock) | 워크스페이스·벤더 9개 crate 버전 `0.2.0` 갱신 |
| 검토 | [CHANGELOG.md](../../../CHANGELOG.md), [README.md](../../../README.md) | `[0.2.0]` 병합·Verified·Known issues·Breaking 목록, README 상태·태그·시험 수·출력 보장표 |
| 검토 | [release_note.md](../../07_delivery/release_note.md), [MS-010.md](../../04_implementation/milestones/MS-010.md), [TASK-055.md](../../04_implementation/tasks/TASK-055.md), [TASK-059.md](../../04_implementation/tasks/TASK-059.md), [task_registry.md](../../04_implementation/task_registry.md), [verification_evidence.md](../verification_evidence.md) | v0.2.0 릴리즈 노트·배포 정책·계획 문서·EV-176 |
| 검토 | [.github/workflows/ci.yml](../../../.github/workflows/ci.yml), [coding_convention.md](../../04_implementation/coding_convention.md) | git-flow CI push 트리거(`main`, `develop`) 및 브랜치·머지·CI 규칙 |

## 3. 클래스(타입) 변경표

이번 범위(`4da4a23b..aeb65838`)는 제품 코드·시험·하네스의 `struct`/`enum`/`trait` 및 동작 변경이 없다(버전 문자열·공개/작업 문서·CI 설정만 변경). `v0.1.1..733387eb`의 `tests/api-surface/logger.txt` 대조 결과 확인된 문서 누락(`Health::tap`)은 §4 **RV-436·RV-437**에 기록했다.

## 4. 리뷰 포인트

| ID | 중요도 | 위치·계약 | 문제 | 처리 제안 | 처리담당 판정 | 상태 |
|---|---|---|---|---|---|---|
| RV-434 | P2 | [README.md:281-287](../../../README.md#L281-L287), [logger/mod.rs:40-46](../../../crates/dot-logger/src/logger/mod.rs#L40-L46), [CHANGELOG.md:214-222](../../../CHANGELOG.md#L214-L222) | `README.md`의 `Outputs and what each guarantees`가 `remote()` tap을 `"without counting them"`, `"Tap copies: only the subscriber, as gaps"`로 기술해 0.2.0에 포함된 TASK-057(`FacadeReport::tap`·`Health::tap`) 및 `CHANGELOG.md`·rustdoc과 정면 모순됨 | `README.md:281-287`의 본문과 `Files + remote() tap` 행을 `logger/mod.rs:40-46` 및 `CHANGELOG.md` `[0.2.0]`과 일치하게 갱신한다(`FacadeReport::tap`·`Health::tap`으로 `gap`·`cut`·`unacked` 집계, 종료 드레인 미대기) | 수용 — 조치 확인 (§5) | Resolved |
| RV-435 | P2 | [release_note.md:102](../../07_delivery/release_note.md#L102), [README.md:327-329](../../../README.md#L327-L329), [EV-175](../verification_evidence.md#ev-175) | `release_note.md` `K12`가 `"64 KiB는 RT raw 풀 Capacity 거절이 먼저(어느 풀인지 미측정)"`라고 적어, 미측정 항목을 앞부분에서 `"RT raw 풀"`로 단정하는 내부 모순 발생 | `K12`에서 `"RT raw 풀"`을 `"RT 수집 Capacity 거절이 먼저(완료 용량 아님, 어느 풀인지 미측정)"`로 정정한다(`project_state.md` 현재 줄의 같은 표현도 함께 맞추면 일관됨) | 수용 — 조치 확인 (§5) | Resolved |
| RV-436 | P3 | [CHANGELOG.md:260-261](../../../CHANGELOG.md#L260-L261), [#L290-L294](../../../CHANGELOG.md#L290-L294), [#L536-L537](../../../CHANGELOG.md#L536-L537) | `[0.2.0]` 병합 후 3건 누락·모호화: ① `Changed`의 `Health` 새 필드 목록에 `tap` 누락, ② `Fixed` 첫 불릿 `"as above"`가 사이에 `Changed` 3개 절(68줄)이 끼어 모호함, ③ 하단 `[0.2.0]` 참조 링크 정의 누락 | ① `Health` 새 필드에 `tap`(feature `remote`) 추가, ② `Fixed`의 `"as above"`를 `"see FacadeReport::tap and Health::tap in Added"`로 명시, ③ 파일 끝에 `[0.2.0]: https://github.com/lim8603/dot-logger/releases/tag/v0.2.0` 추가 | 수용 — 조치 확인 (§5) | Resolved |
| RV-437 | P3 | [release_note.md:54, 88-93](../../07_delivery/release_note.md#L88-L93), [MS-010.md:3-4, 23, 34-38](../../04_implementation/milestones/MS-010.md#L3-L38) | ① `release_note.md` `Breaking Changes`에 기본 수신 창 128칸 예약 증가(`remote()` 최대 +32 MiB·`network_output` 최대 +40 MiB)와 `Health::tap` 누락 및 [#L54](../../07_delivery/release_note.md#L54) `REV-102` 중복 기재, ② `MS-010.md` `갱신` 날짜(`2026-12-18`)·`상태 메모`·`## 관련 Task`(`TASK-059`) 누락 및 삭제된 `v0.2.0-alpha.1` 404 링크 잔존 | ① `release_note.md` `Breaking Changes`에 기본 창 128칸 예약 증가·`Health::tap`을 추가하고 [#L54](../../07_delivery/release_note.md#L54)의 `REV-102` 중복 제거, ② `MS-010.md` 갱신일(`2026-12-21`)·상태 메모·관련 Task(`TASK-059`)를 보완하고 삭제된 `v0.2.0-alpha.1` URL 링크(`MS-010`·`TASK-055`·`task_registry`)를 비링크 텍스트로 정리한다 | 수용 — 조치 확인 (§5) | Resolved |
| RV-438 | P3 | [coding_convention.md:88-89, 107](../../04_implementation/coding_convention.md#L88-L107), [TASK-059.md:31](../../04_implementation/tasks/TASK-059.md#L31) | ① `.cowork/` 문서만 `develop`에 바로 커밋할 때 푸시 시점이 미명시(`ci.yml`에 `paths-ignore`가 없어 단독 푸시하면 19개 job 전체 실행·macOS 취소 메일 유발), ② `TASK-059.md:31`이 `release/0.2.0 → develop` 역머지라 태그 달린 `main` 머지 커밋이 `develop` 조상에 들어오지 않음 | ① `coding_convention.md:89`에 `.cowork/` 단독 `develop` 커밋은 로컬에 두고 다음 단계 푸시에 합류(또는 단독 푸시 금지)를 명시, ② `main` 머지·태그 뒤 역머지 대상을 `main → develop`(`--no-ff`)으로 명시하고 역머지 푸시 뒤 `develop` CI 확인 및 `release/*` 브랜치 정리 여부를 함께 적는다 | 수용 — 조치 확인 (§5) | Resolved |

### RV-434 — `README.md`의 `remote()` tap 설명·보장표가 `0.2.0`(TASK-057) 및 `CHANGELOG.md`와 정면 모순

**[리뷰어]** [README.md:281-287](../../../README.md#L281-L287)에는 여전히 TASK-057 이전 설명이 남아 있다:
```markdown
The older `LoggerBuilder::remote` tap also serves copies next to
files, without counting them, and cannot be combined with a network output.

| Files + `remote()` tap | Files as above | Files only | Files: the logger. Tap copies: only the subscriber, as gaps | `File { .. }` |
```
반면 0.2.0에 포함된 TASK-057의 rustdoc([crates/dot-logger/src/logger/mod.rs:40-46](../../../crates/dot-logger/src/logger/mod.rs#L40-L46))과 [CHANGELOG.md:214-222](../../../CHANGELOG.md#L214-L222)·[#L290-L294](../../../CHANGELOG.md#L290-L294)는 `FacadeReport::tap`과 `Health::tap`으로 `gap`·`cut`·`unacked`를 모두 세고 드러낸다고 명시한다. 릴리즈 대표 문서인 `README.md`가 같은 릴리즈의 `CHANGELOG.md`·실제 동작과 정면 충돌하므로 `logger/mod.rs:40-46` 수준에 맞춰 갱신한다.

**[처리담당]** 수용. README 「Outputs and what each guarantees」 본문을 「tap은 잃은 복사를 세지만 종료가 기다리지 않는다」로, `Files + remote() tap` 행을 `logger/mod.rs:40-46` rustdoc 표와 같은 문장으로 맞춤. 같은 증상 전수: 비-`.cowork`에서 「without counting」·「only the subscriber, as gaps」는 README 두 곳뿐(`git grep`), 나머지 「not counted」는 다른 뜻.

### RV-435 — `release_note.md` `K12`의 `"RT raw 풀 Capacity 거절 ... (어느 풀인지 미측정)"` 내부 모순

**[리뷰어]** [release_note.md:102](../../07_delivery/release_note.md#L102) `K12`는 `"64 KiB는 RT raw 풀 Capacity 거절이 먼저(어느 풀인지 미측정)"`라고 적고 있다. [EV-175](../verification_evidence.md#ev-175)·[TASK-053.md:118](../../04_implementation/tasks/TASK-053.md#L118)·[README.md:327-329](../../../README.md#L327-L329)가 밝히듯 확인된 사실은 `CaptureError::Capacity`(완료 용량 `CompletionCapacity` 아님)뿐이며 어느 풀(`try_acquire` raw 풀 vs `try_record_raw` 큐)이 먼저 차는지는 미측정이다. 같은 문장에서 `"RT raw 풀"`로 단정한 뒤 괄호로 `"어느 풀인지 미측정"`이라 적으면 자체 모순이므로 `"RT 수집 Capacity 거절이 먼저(완료 용량 아님, 어느 풀인지 미측정)"`으로 정정한다.

**[처리담당]** 수용. K12를 「RT 수집 `Capacity` 거절이 먼저(완료 용량 아님, 어느 풀인지 미측정)」로, ACK 순환 기전에 「추정」 표시. project_state 현재 줄·세션 로그의 같은 표현도 정정.

### RV-436 — `CHANGELOG.md` `[0.2.0]` 병합 후 누락·참조 3건

**[리뷰어]**
1. [CHANGELOG.md:260-261](../../../CHANGELOG.md#L260-L261) `Changed (breaking for facade users)`: `` `Health` has new fields `durability` and (feature `remote`) `network` ``에 TASK-057에서 추가된 `tap`(feature `remote`, `tests/api-surface/logger.txt:193`)이 빠졌다(`Health`는 `#[non_exhaustive]`로 묶여 있으나 새 필드를 열거하는 문장이므로 `network` and `tap`으로 맞춘다).
2. [CHANGELOG.md:290-294](../../../CHANGELOG.md#L290-L294) `Fixed` 첫 불릿: `"They are now counted and reported as above; the tap's behavior itself is unchanged."`는 원래 `[Unreleased]`에서 `Added`의 `FacadeReport::tap` 불릿 바로 아래 있었으나, `[0.2.0]` 병합 뒤 사이에 `Changed` 3개 절(68줄, 바로 위 문단은 `remote()` 기본 창 128칸 예약 증가)이 끼어 `"as above"`의 지시 대상이 모호해졌다. 바로 위 `Changed` 불릿([#L281](../../../CHANGELOG.md#L281))이 `(see Added)`로 고쳐진 것처럼 `"see FacadeReport::tap and Health::tap in Added"`로 명시한다.
3. [CHANGELOG.md:536-537](../../../CHANGELOG.md#L536-L537): `## [0.2.0] — 2026-12-21 (preview)`에 대응하는 하단 링크 정의 `[0.2.0]: https://github.com/lim8603/dot-logger/releases/tag/v0.2.0`이 빠져 렌더링 시 `[0.2.0]`만 링크가 깨진다.

**[처리담당]** 수용. ① `Health` 새 필드에 `tap` 추가 ② Fixed 첫 불릿을 「see `FacadeReport::tap` and `Health::tap` under Added」로 ③ `[0.2.0]` 링크 정의 추가. 후속 의견대로 Known issues 「acknowledgement round trip」→「acknowledgement cycle」.

### RV-437 — `release_note.md` `Breaking Changes`·`MS-010.md` 메타데이터 누락 및 삭제된 404 링크 잔존

**[리뷰어]**
1. [release_note.md:88-93](../../07_delivery/release_note.md#L88-L93) `Breaking Changes`에 `RemoteLimits::reservation()` +393,296 B는 있으나, `CHANGELOG.md:270-286`이 facade Breaking으로 명시한 **TASK-058 기본 수신 창 128칸(최대 8 MiB) 파생 예약 증가(`remote()` 최대 +32 MiB·`network_output` 최대 +40 MiB, `StartError::Budget` 유발)**와 `Health::tap`이 빠졌다. 또한 [#L54](../../07_delivery/release_note.md#L54) 릴리즈 범위 표에 `REV-102`(TASK-057 전용)가 `TASK-048~053`과 `TASK-056~058` 양쪽에 중복 기재됐다.
2. [MS-010.md:3-4, 34-38](../../04_implementation/milestones/MS-010.md#L3-L38)의 `갱신: 2026-12-18`과 `상태 메모`가 2026-12-21 `1b` 대체 내용을 반영하지 않았고, `## 관련 Task`에 새로 등록된 [TASK-059.md](../../04_implementation/tasks/TASK-059.md)가 빠졌다.
3. 이미 삭제된 GitHub pre-release URL(`https://github.com/lim8603/dot-logger/releases/tag/v0.2.0-alpha.1`)이 [MS-010.md:23](../../04_implementation/milestones/MS-010.md#L23)·[TASK-055.md:27](../../04_implementation/tasks/TASK-055.md#L27)·[task_registry.md:72](../../04_implementation/task_registry.md#L72)에 살아 있는 마크다운 링크로 남아 404를 가리킨다. 일반 텍스트(또는 취소선)로 표기하는 편이 정확하다.

**[처리담당]** 수용. ① Breaking Changes에 기본 창 128칸 예약 증가 줄 추가, facade `Health` 새 필드에 `durability`·`network`·`tap` 명시, 범위 표 REV 번호를 TASK-048~053(REV-084~097·103·104·108)로 고쳐 REV-102 중복 제거 ② MS-010 갱신일 2026-12-21·상태 메모·관련 Task(TASK-059) 보완 ③ 삭제된 pre-release 링크 6곳(MS-010·TASK-055·task_registry·EV-168·project_state 2곳)을 「(2026-12-21 삭제)」 텍스트로. 후속 의견대로 R20을 R19 아래로.

### RV-438 — git-flow 규칙의 `.cowork/` 단독 푸시 정책 및 `main → develop` 역머지 대상 보완

**[리뷰어]**
1. [coding_convention.md:89](../../04_implementation/coding_convention.md#L89)는 `.cowork/` 문서만 변경 시 `"진행 중 feature 브랜치에 싣거나 develop에 바로 커밋한다"`라고 적었으나, [.github/workflows/ci.yml:8-9](../../../.github/workflows/ci.yml#L8-L9)는 `develop` push에 `paths-ignore` 없이 19개 job 전체를 실행한다. `coding_convention.md:107`("다음 단계 푸시에 함께 싣는다")과 어긋나지 않도록, `develop`에 바로 커밋한 `.cowork/` 변경은 로컬에 두었다가 다음 단계 푸시에 합류함(단독 푸시로 19/19 CI 및 macOS 러너 부족 취소를 유발하지 않음)을 `89`줄에 명시한다.
2. [TASK-059.md:31](../../04_implementation/tasks/TASK-059.md#L31) S4가 `release/0.2.0 → develop 역머지(--no-ff)`로 적혀 있고 [coding_convention.md:88](../../04_implementation/coding_convention.md#L88)도 역머지 출발 브랜치를 명시하지 않았다. `release/0.2.0`을 `main`에 `--no-ff` 머지해 태그 `v0.2.0`을 단 뒤 `release/0.2.0`만 `develop`에 역머지하면, 태그가 붙은 `main` 머지 커밋이 `develop`의 조상에 들어오지 않아 `develop`에서 `git describe --tags`가 여전히 `v0.1.1`을 가리키고 다음 릴리즈 머지 시 공통 조상 어긋남 위험이 남는다. 역머지 대상을 `main → develop`(`--no-ff`)으로 명시하고, 역머지 푸시 후 `develop` CI 확인과 `release/*` 브랜치 정리(삭제 여부)를 절차에 함께 적는다.

**[처리담당]** 수용. ① coding_convention: develop에 바로 커밋한 `.cowork` 문서는 로컬에 두었다가 다음 머지 push에 싣고 단독 push하지 않음 ② release·hotfix 마무리를 main 머지 → main CI → 태그 → `main` → `develop` 역머지(`--no-ff`) → develop push·CI → 브랜치 삭제로 명시, TASK-059 S4도 같게.

### 후속 의견 (Pass를 막지 않음)

**[처리담당]** 2·3번 반영(RV-436·437에 기재). 1번(공개 CHANGELOG 철회 고지)은 Human 확인 중.

- **공개 이력 정직성(요청서 §1.5 — Human 확인 권장):** 삭제된 `v0.2.0-alpha.1`은 2026-12-19~21 이틀간 공개 GitHub 저장소에 태그와 pre-release로 노출됐다. 내부 저장소(`dot-probe` 3개) 미참조·첨부 0은 확인됐으나, 공개 저장소 특성상 외부 사용자가 `tag = "v0.2.0-alpha.1"`을 참조했을 가능성은 완전히 배제할 수 없다. 다만 Human 결정("지우고 하나로 정리하자") 및 요청서 §1.1의 비-`.cowork` `0.2.0-alpha` 0건 기준과 상충하는 정책 선택이므로 결함으로 단정하지 않는다. `CHANGELOG.md` `[0.2.0]` 서두에 1줄 철회 고지(예: `v0.2.0-alpha.1`을 철회하고 `v0.2.0`으로 통합함)를 넣을지 현재처럼 비워 둘지 Human 확인을 권고한다.
- **`CHANGELOG.md` Known issues `"acknowledgement round trip"` 표현 참고([#L326-L329](../../../CHANGELOG.md#L326-L329)):** `TASK-053` S2 분석(REV-104 RV-420)에 따르면 서버 ACK 처리 자체는 3~13 µs이며 실제 병목은 host 1 ms `idle_wait` 주기와 client ACK 회수/배치 주기다. 영어 요약으로 틀린 것은 아니나 필요 시 `"acknowledgement cadence"` 또는 `"acknowledgement cycle"`로 다듬으면 내부 분석과 더 정확히 일치한다.
- **`release_note.md` 신규 기능 표 ID 순서([#L63-L70](../../07_delivery/release_note.md#L63-L70)):** 현재 `R19 → R21 → R22 → R20` 순서로 나열되어 있어 `R20`을 `R19` 바로 아래로 정리하면 가독성이 좋다.

### 독립 실행 및 검증 경계

- **독립 실행 확인 (모두 통과):**
  - `git diff --check 4da4a23b..release/0.2.0` → 공백 오류 0건.
  - `git grep -n '0\.2\.0-alpha' -- ':!.cowork'` → 0건, `crates/*/README.md`·`examples/` 구버전 참조 0건, `[0.2.0]` 절 내 내부 기호(`TASK-`·`MS-0`·`REV-`·`EV-`·`FR-`·`NFR-`·`alpha`) 0건.
  - `cargo +1.96.0 metadata --format-version 1 --locked` → 워크스페이스·벤더 9개 crate 모두 `0.2.0` 확인.
  - `cargo +1.96.0 run --locked -p dot-logger-cli -- --version` → `dot-logger 0.2.0` 출력 확인.
  - `cargo +1.96.0 run --locked -p dot-logger --example os_exchange -- write <tmp>` + `verify <tmp>` → MCAP 4개 파일 모두 `dot-logger/0.2.0` 헤더 포함(`0.2.0-alpha` 0건) 및 40,000건 검증 통과(임시 디렉터리 삭제).
  - `cargo +1.96.0 test --locked -p dot-logger-client --features remote --test tc_015_wire_compat` → 5/5 Pass.
  - `cargo +1.96.0 test --locked -p dot-logger --all-features --test tc_015_golden` → 4/4 Pass, `cargo +1.96.0 test --locked -p dot-logger-client --features remote --test tc_015_golden_tap` → 2/2 Pass.
  - `cargo +1.96.0 test --workspace --all-features --locked -- --list` → 총 1,079개(5 ignored → 1,074 실행, README `about 1,070`·EV-176과 일치).
  - `python3 scripts/check-external-consumer.py --toolchain 1.96.0 --offline` → `run`·`run --features remote`·`check --features full` 모두 Pass.
  - `cargo +1.96.0 fmt --all --check` → 통과.
  - `cargo +1.96.0 clippy --workspace --all-targets --all-features --locked -- -D warnings` 및 `cargo +1.96.0 clippy -p dot-logger --all-targets --locked -- -D warnings` → 경고 0건.
  - `yaml.safe_load(".github/workflows/ci.yml")` → 구문 정상, `on.push.branches == ['main', 'develop']`, `concurrency` 및 6개 job 확인.
  - 마크다운 상대 링크 검사(`README.md`, `CHANGELOG.md`, `release_note.md`, `MS-010.md`, `TASK-055.md`, `TASK-059.md`, `REV-109_REQUEST.md`) → 깨진 로컬 상대 링크 0건.
- **미실행/미확인:** Rust 1.85.0(MSRV) 개별 재실행, 워크스페이스 전체 1,074건 실행, feature 행렬 23/23, rustdoc, Windows·macOS CI, Miri, OS 간 파일 교환, 원격 GitHub 태그/릴리즈 상태 조회 및 S4 태그 소비자 빌드(EV-176 및 S3/S4 CI·검증에 위임).

## 5. 1차 재확인 (2026-12-21)

대상 `9ffd67bf..2d647ffe`(조치 커밋 `60d40cbb`·`2d647ffe`, 브랜치 `release/0.2.0`). **Pass — 신규·잔여 P1 0건, P2 0건, P3 0건.** RV-434~438 5건 및 후속 의견 2·3번의 해소와 회귀 없음을 확인했다(후속 의견 1번 공개 `CHANGELOG.md` 철회 고지 여부는 Human 확인 중 — Pass 차단 아님). 이제 `release/0.2.0` push·CI dispatch 19/19 및 S3/S4 절차가 남았다.

### 해소 확인

- **RV-434 (Resolved):** [README.md:279-290](../../../README.md#L279-L290) `Outputs and what each guarantees` 본문과 `Files + remote() tap` 행이 [crates/dot-logger/src/logger/mod.rs:40-46](../../../crates/dot-logger/src/logger/mod.rs#L40-L46) 및 `CHANGELOG.md` `[0.2.0]`과 일치하게 갱신됐다(`git grep -nE 'without counting|only the subscriber, as gaps' -- ':!.cowork'`로 다른 뜻 2줄 외 잔존 0건 확인).
- **RV-435 (Resolved):** [release_note.md:102](../../07_delivery/release_note.md#L102) `K12`가 `"RT 수집 Capacity 거절이 먼저(완료 용량 아님, 어느 풀인지 미측정)"` 및 ACK 순환 기전 `"— 추정"`으로 정정됐다(`project_state.md` 현재 줄 포함).
- **RV-436 (Resolved):** [CHANGELOG.md:275-276](../../../CHANGELOG.md#L275-L276)(`Health` 새 필드에 `tap` 추가), [#L310-L312](../../../CHANGELOG.md#L310-L312)(`Fixed` 첫 불릿 `see FacadeReport::tap and Health::tap under Added`), [#L538](../../../CHANGELOG.md#L538)(하단 `[0.2.0]: https://github.com/lim8603/dot-logger/releases/tag/v0.2.0` 링크 정의) 모두 반영을 확인했다.
- **RV-437 (Resolved):** [release_note.md:54](../../07_delivery/release_note.md#L54)(`REV-102` 중복 제거), [#L92-L94](../../07_delivery/release_note.md#L92-L94)(`Breaking Changes`에 `Health` 새 필드 `durability`·`network`·`tap` 및 기본 수신 창 128칸 예약 증가 추가), [MS-010.md:3-4, 23, 36-37](../../04_implementation/milestones/MS-010.md#L3-L37)(갱신일 `2026-12-21`·상태 메모·관련 Task `TASK-059` 추가) 반영 및 삭제된 `v0.2.0-alpha.1` pre-release 404 링크 전수 정리(`git grep 'releases/tag/v0\.2\.0-alpha\.1'` 결과 본 리뷰 RV-437 인용 1줄 외 0건)를 확인했다.
- **RV-438 (Resolved):** [coding_convention.md:84, 86](../../04_implementation/coding_convention.md#L84-L86) 및 [TASK-059.md:32](../../04_implementation/tasks/TASK-059.md#L32)에 `.cowork/` 단독 `develop` 커밋 로컬 보관(단독 push 금지)과 `main` → `develop` 역머지(`--no-ff`)·`develop` push·CI 확인·`release/*`/`hotfix/*` 브랜치 정리가 명시됐다.
- **후속 의견·위생 확인:** `CHANGELOG.md:349`(`acknowledgement cycle`) 및 `release_note.md:67`(`R20`을 `R19` 아래로) 반영 확인. `git diff --check 9ffd67bf..release/0.2.0` 공백 오류 0건, 비-`.cowork` `0.2.0-alpha` 0건, `[0.2.0]` 내부 기호 0건, 마크다운 상대 링크 깨짐 0건. 제품 코드·시험·`Cargo.toml`·`Cargo.lock` 변경 없음(문서만 수정, 정적 확인).
