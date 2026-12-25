# REV-124 — v0.2.0 릴리즈 문서 독립 리뷰

| 항목 | 내용 |
|---|---|
| 일자 / 리뷰어 | 2026-12-25 / Gemini Neon (High) (독립 리뷰 전용 세션 `7953b2f3`, `orca_session_id:7953b2f3-4ad9-4d88-a152-e04cefda4b85`) |
| 요청 | 개발 세션 `90d9eaed`의 메시지(요청서 파일 없음) |
| 대상 | 브랜치 `release/0.2.0`, `git diff 474bb3f4..0de9b61f` 및 1차 재확인 `341886bf..367741c1` ([README.md](../../../README.md), [CHANGELOG.md](../../../CHANGELOG.md), [release_note.md](../../07_delivery/release_note.md), [TASK-059.md](../../04_implementation/tasks/TASK-059.md), [project_state.md](../../06_evolution/project_state.md), [CLAUDE.md](../../../CLAUDE.md), [.github/copilot-instructions.md](../../../.github/copilot-instructions.md)) 및 `v0.1.1..474bb3f4` 대비 `CHANGELOG.md [0.2.0]` 전체 누락 여부(문서만 변경, 제품 코드 변경 없음) |
| 종합 판정 | 최초 Conditional (P1 0, P2 3, P3 2) → **1차 재확인 Pass** (`341886bf..367741c1`, 잔여 · 신규 0건) |
| 상태 | **Closed** (2026-12-25, 1차 재확인 Pass. main CI `51753236489`(`22cb299c`) 19/19로 위임 수락) |

## 1. 요약정리

**`v0.1.1..474bb3f4`의 공개 API 추가·변경(`tests/api-surface/logger.txt` 전수 대조)과 0.1 vs 0.2 측정 버전·날짜 구분은 전반적으로 잘 맞지만, 태그 전에 고쳐야 할 문서 모순과 누락이 확인됐다(P2 3건, P3 2건).**

가장 큰 문제는 **`CHANGELOG.md [0.2.0]` 안에서 원격 `Subscribe` 프레임 송신 동작이 정반대로 적혀 있는 점(`RV-526`)**이다. `Added`는 "최대 32 KiB로 합치지 않고 frame마다 따로 넘긴다"고 쓰고, 55줄 아래 `Performance`는 "최대 32 KiB 한 번의 소켓 쓰기로 합친다"고 쓰며, `Fixed`의 "every 8 frames"와 `release_note.md` `I7`도 `ec1fbc4a` 이후의 현재 코드(`server.rs`: `join_limit` 합치기 + `CopyData` 64 KiB마다 양보)와 어긋난다. 그 외 `README.md` 각주 4(`profiling` off 누락)와 `CHANGELOG.md` `Verified`의 `1.8%` 시점 누락(`RV-527`), `release_note.md` v0.2.0 절의 TASK-060/기록 비용 변경 대거 누락(`RV-528`), `CHANGELOG.md` `Changed`의 기록 반환 예약 증가 누락과 SSD 256 B 2단계 측정 합침 표현(`RV-529`), `README.md` `Killed writers`의 `recover` `limit` 종료 코드 주의 미연결(`RV-530`)을 보완해야 한다.

| 확인한 것 | 결과 |
|---|---|
| 공개 API 표면 대조(`tests/api-surface/logger.txt`, `v0.1.1..474bb3f4`) | 누락 없음. 새 타입·변형·메서드·`#[non_exhaustive]` 15개 타입 모두 `CHANGELOG.md [0.2.0]`에 반영 |
| `scripts/check-integration-surface.py --no-run` | Pass — facade 53/60, 레시피 5개 수치(`20, 6` · `40, 7` · `+3` · `+5` · `+6`) 및 README L1 블록 일치 |
| 테스트 수(`README.md`, `CHANGELOG.md` "About 1,150") | 일치 — `cargo +1.96.0 test --workspace --all-features -- --list` 1,155개(5 ignored 제외 1,150개) |
| 버전 표기 | 일치 — `Cargo.toml`·`vendor/mcap-0.26.0/Cargo.toml` 모두 `0.2.0`, MCAP `library`는 `concat!("dot-logger/", env!("CARGO_PKG_VERSION"))` |
| 0.1 측정 날짜·버전 구분 | 일치 — LAN `2026-11-21`([EV-105](../verification_evidence.md#ev-105)), `try_log` 지연 `2026-11-25 and 26`([EV-129](../verification_evidence.md#ev-129)), 24h·4h 혼합·장애 주입 `0.1.1`([EV-120](../verification_evidence.md#ev-120)·[123](../verification_evidence.md#ev-123)·[126](../verification_evidence.md#ev-126)) |
| 내부 링크 앵커 | 일치 — `crates/dot-logger-cli/README.md#recovery`, `crates/dot-logger-client/README.md#choosing-the-receive-window` 모두 존재 |
| `CLAUDE.md`, `.github/copilot-instructions.md` | 일치 — `[프로젝트명]` → `dot-logger` 정리 |

### 검증 경계 (확인한 것 vs 확인하지 않은 것)

- **직접 실행 확인:** `git diff 474bb3f4..0de9b61f` 및 `v0.1.1..474bb3f4` 커밋·공개 API 스냅샷(`tests/api-surface/logger.txt`)·`Cargo.toml`/`Cargo.lock` 전수 대조, `adapters/remote/server.rs`·`routing/mod.rs` 코드 대조, `EV-104`·`105`·`120`·`123`·`126`·`129`·`175`~`193` 및 `perf_runs/` 보고서 4건 대조, `scripts/check-integration-surface.py --no-run` 실행(Pass), `cargo +1.96.0 test --workspace --all-features -- --list` 실행(1,155개).
- **확인하지 않은 것(미실행):** 전체 테스트 실행, `release/0.2.0` 브랜치 CI(Windows·macOS·Miri·외부 소비자), 태그 소비자 빌드, `scripts/check-feature-matrix.py` 실행.

## 2. 파일 변경표

| 구분 | 파일 | 내용 |
|---|---|---|
| 생성 | 이 리뷰 문서 | REV-124 판정과 근거 |
| 수정 | [project_state.md](../../06_evolution/project_state.md) | REV-124 Open 등록 |
| 검토 | [README.md](../../../README.md), [CHANGELOG.md](../../../CHANGELOG.md), [release_note.md](../../07_delivery/release_note.md), [TASK-059.md](../../04_implementation/tasks/TASK-059.md), [CLAUDE.md](../../../CLAUDE.md), [.github/copilot-instructions.md](../../../.github/copilot-instructions.md) | `474bb3f4..0de9b61f` 변경 문서 및 `CHANGELOG.md [0.2.0]` 전체 |

## 3. 클래스(타입) 변경표

문서만 변경된 범위로 제품 타입·함수 변경은 없다.

## 4. 리뷰 포인트

| ID | 중요도 | 위치·계약 | 문제 | 처리 제안 | 처리담당 판정 | 상태 |
|---|---|---|---|---|---|---|
| RV-526 | P2 | [CHANGELOG.md:176-184](../../../CHANGELOG.md#L176-L184), [235-239](../../../CHANGELOG.md#L235-L239), [390-393](../../../CHANGELOG.md#L390-L393), [release_note.md:74](../../07_delivery/release_note.md#L74) | `CHANGELOG.md` 안에서 원격 Subscribe 송신이 `Added`("최대 32 KiB로 합치지 않고 frame마다 넘긴다")와 `Performance`("최대 32 KiB로 합친다")로 정면 모순된다. `Fixed`의 "every 8 frames"와 `release_note.md` `I7`도 현재 코드(`server.rs`: `join_limit` 합치기 + `CopyData` 64 KiB 양보)와 다르다 | `Added`·`Fixed`·`release_note.md` `I7`을 현재 코드 동작(`join_limit` 최대 32 KiB 합치기, 각 조각 복사 전달, `CopyData` 64 KiB마다 양보, 송신 몫 `5 × message_bytes + 20`)에 맞게 정정·통일한다 | 수용 | Resolved |
| RV-527 | P2 | [README.md:334-337](../../../README.md#L334-L337), [361-364](../../../README.md#L361-L364), [CHANGELOG.md:442-445](../../../CHANGELOG.md#L442-L445) | `README.md:363`은 처리량 절 전체 조건을 `feature profiling on`으로 적었으나 각주 4(`1,935 rec/s`)는 원자료상 `profiling` off 측정값이다. `CHANGELOG.md:442-445`의 `"saturated throughput fell by at most 1.8%"`는 기록 비용·동기화 개선 전(`EV-175`, 2026-12-20) 값인데 시점 표시가 없어 최신 0.2.0 최종 코드 재측정처럼 읽힌다 | 각주 4에 `profiling` off를 명시(363줄은 `unless noted` 보완)하고, `CHANGELOG.md` `1.8%` 문장에 측정 시점(2026-12-20, 기록 비용·동기화 개선 전)을 밝힌다 | 수용 | Resolved |
| RV-528 | P2 | [release_note.md:9, 37-115](../../07_delivery/release_note.md#L37-L115) | `release_note.md` v0.2.0 절이 `릴리즈 범위`에는 TASK-060·061을 포함한다고 적었지만, 본문 표(`개선 사항`, `버그 수정`, `Breaking Changes`, `업그레이드 메모`, `문서 정보` 9줄)에 TASK-060 S1~S3·기록 비용 줄이기·동기화 표시 충돌 수정·예약 증가 4종이 대거 빠져 `CHANGELOG.md`와 어긋난다 | `CHANGELOG.md [0.2.0]`과 맞추어 `release_note.md`의 개선 사항·버그 수정·Breaking Changes·업그레이드 메모·문서 정보를 보완한다 | 수용 | Resolved |
| RV-529 | P3 | [CHANGELOG.md:221-228](../../../CHANGELOG.md#L221-L228), [248-254](../../../CHANGELOG.md#L248-L254), [268-353](../../../CHANGELOG.md#L268-L353) | 기록 반환(`aaa63b36`)의 계획 예약 증가(+32 B + 출력당 8 B, macOS +64 B)가 `Performance`에만 있고 `Changed (breaking for facade users)`에 빠져 있다. 또한 `248-254`줄의 `"385,000 → 1,630,000 records/s"`는 두 시점의 별도 전후 측정(`EV-191` `385k→1,114k`, `EV-193` `1,060k→1,630k`)을 한 화살표로 합쳐 앞 문구("each path when its last one was made")와 맞물려 오해 소지가 있다 | `Changed` 절에 기록 반환 예약 증가 한 줄을 추가(또는 `Performance` 연결)하고, SSD 256 B 수치를 두 측정 단계(`385k → 1,114k`, `1,060k → 1,630k`)로 밝혀 쓴다 | 수용 | Resolved |
| RV-530 | P3 | [README.md:493-496](../../../README.md#L493-L496) | `Verification`의 `Killed writers (on 0.2, Linux)`가 `recover` 복구 성공만 적고, 같은 실험(`EV-193`)에서 확인돼 `CHANGELOG.md:458-460`·`CLI README`에 적은 주의사항(chunk 중간 절단 시 앞부분 복구 뒤 `limit` 종료 코드 3, 출력당 최대 5개 `.active` 파일 잔존)이 빠져 외부 독자가 항상 종료 코드 0으로 오해할 수 있다 | `Killed writers` 문장에 `CLI README` `#recovery` 링크와 함께 chunk 중간 절단 시 `limit` 종료(쓰던 파일은 맨 뒤에 배치) 요지를 짧게 연결한다 | 수용 | Resolved |

## 5. 상세

### RV-526 — `CHANGELOG.md` 내부 및 `release_note.md`와 현재 원격 송신 코드의 모순

**[리뷰어]** `crates/dot-logger/src/adapters/remote/server.rs:392-498`(`ec1fbc4a`, `96668455`)을 직접 확인한 결과 현재 코드는 다음과 같다.

1. `SubscribeEncoder`(`server.rs:392-426`)는 대기 중인 프레임을 `join_limit(message_bytes) = (32 * 1024).min(message_bytes.saturating_sub(1024) / 2)`까지 고정 블록(`joining_block`)에 **합쳐** 인코딩한다.
2. `CopyData::poll_frame`(`server.rs:450-498`)은 각 DATA 조각을 정확한 길이의 새 `Bytes`로 복사해 넘기고, **`YIELD_BYTES`(64 KiB)**마다 `Poll::Pending`을 반환해 연결 태스크에 양보한다(`ec1fbc4a`에서 Tonic이 stream의 `Pending`을 버퍼링으로 흡수하는 문제를 고치며 8프레임 stream 양보를 대체).

그런데 공개 문서에는 옛 중간 단계 설명이 남아 현재 코드 및 같은 절의 다른 문장과 충돌한다.

- `CHANGELOG.md:176-179` (`Added`): *"Subscribe streams now **hand each encoded frame to HTTP/2 on its own instead of joining ready frames into one buffer of up to 32 KiB**..."* ↔ `CHANGELOG.md:235-239` (`Performance`): *"The network output **joins records that are already waiting into one socket write (up to 32 KiB, less with a small `message_bytes`)**..."*
- `CHANGELOG.md:390-393` (`Fixed`): *"It now lets the connection run **every 8 frames**."* (현재 코드는 응답 바디가 **64 KiB**마다 양보)
- `release_note.md:74` (`I7`): *"구독 송신을 **frame마다 HTTP/2에 넘기고** 송신 몫을 예약 산식에 포함(`5 × message_bytes + 20`)"*

`Added`는 송신 몫 예약(`5 × message_bytes + 20`)·`CopyData` 복사 전달·`http-body` 직접 의존을 설명하면서 `Performance`의 32 KiB 합치기와 충돌하지 않게 고치고, `Fixed`의 8프레임과 `release_note.md` `I7`도 현재 코드에 맞춘다.

**[처리담당]** 수용. `Added`에서 합치지 않는다는 문장을 빼고 `Performance`의 32 KiB 합치기와 맞췄다. `Fixed`는 64 KiB마다로, `I7`은 길이 예약과 조각별 복사로 고치고 합치기는 `I10`에 적었다.

### RV-527 — `README.md` 각주 4의 `profiling` off 누락 및 `CHANGELOG.md` `1.8%` 시점 누락

**[리뷰어]**

- `README.md:361-364`는 처리량 절 공통 조건으로 *"feature `profiling` on"*을 적는다. 각주 1과 본문 351·358줄은 예외적으로 `profiling` off를 표시했지만, 표의 각주 4(`README.md:323, 334-337`, 64 KiB `File and network` `1,935 rec/s`)는 원자료 보고서([task060-s4-max-2026-12-24/report.md:9](../perf_runs/task060-s4-max-2026-12-24/report.md#L9))상 **`profiling` 계측 없이(`profiling` off)** 빌드한 측정값인데 표시가 빠져 있다.
- `CHANGELOG.md:442-445` (`Verified`): *"Under a network output at 0.8 of the file-only limit, the file output lost nothing and its saturated throughput fell by at most 1.8%."* — 이 `1.8%`는 [EV-175](../verification_evidence.md#ev-175)(2026-12-20, TASK-053 S3)의 1.5P 포화 3쌍 결과다. 이후 기록 비용 줄이기([EV-189](../verification_evidence.md#ev-189))와 다 쓴 파일 동기화 분리([EV-193](../verification_evidence.md#ev-193))로 파일 포화가 크게 달라졌고, [EV-183](../verification_evidence.md#ev-183) 이후 이 포화 쌍을 다시 재지 않았다. 시점을 밝히지 않으면 외부 독자가 최신 0.2.0 파일 경로(1.63M rec/s)에서도 동일하게 검증됐다고 오해할 수 있다.

**[처리담당]** 수용. 각주 4에 `profiling` off, 공통 조건에 「unless noted」, 1.8% 문장에 날짜와 그 뒤 다시 재지 않았음을 적었다.

### RV-528 — `release_note.md` v0.2.0 절의 TASK-060·기록 비용 변경 누락

**[리뷰어]** `release_note.md:54`는 TASK-060(`REV-110~112·114~121`)과 TASK-061(`REV-122·123`)을 릴리즈 범위에 적었지만, 아래 항목들이 `개선 사항`·`버그 수정`·`Breaking Changes`·`업그레이드 메모`에서 빠져 `CHANGELOG.md [0.2.0]`과 불일치한다.

- **개선 사항 누락:** 기록 비용 줄이기([EV-189](../verification_evidence.md#ev-189)·[191](../verification_evidence.md#ev-191) — 묶음당 여유 공간 조회, MCAP 헤더 1회 쓰기, 기록 반환, 원격 대기 프레임 합치기·윈도우 선두 만료 확인), `Budget::idle_wait` 기본값 1 ms → 500 µs([EV-179](../verification_evidence.md#ev-179)).
- **버그 수정 누락:** raw 원본 small 한도 점유 거절(`3b437a05`), 쓰기 묶음 raw 전체 점유·종료 시 대기(`1e1d851d`), 원격 ACK 정체·연결/클라이언트 양보([EV-180](../verification_evidence.md#ev-180)·[181](../verification_evidence.md#ev-181)), 동기화 표시(`Synced` 훑기)와 작성자 슬롯 충돌 거절([EV-190](../verification_evidence.md#ev-190)), `Health::network` `ring` 1건 누락 순서(`7030d326`).
- **Breaking Changes / 예산 증가 누락:** raw 접수 큐 예약 증가(작성자당 40 B + raw 슬롯당 160 B + 작성자×파일 출력당 16 B, `CaptureOwner::input_reserved_bytes()`), `Budget::idle_wait` 500 µs 기본값 변경, `ring` 삭제 스레드(`dot-logger-del`, +256 KiB, `Shutdown::Closed` 대기), 기록 반환 예약 증가(+32 B + 출력당 8 B, macOS +64 B).
- **문서 정보(`release_note.md:9`):** *"0.2.0: 태그 전(TASK-059, TASK-060 처리량 개선 뒤)"*가 TASK-061 반영 전 문구로 남아 있다.

**[처리담당]** 수용. 개선 I9~I11, 수정 F6~F10, 필요 메모리와 동작 변경, 업그레이드 메모, 문서 정보를 더했다.

### RV-529 — `CHANGELOG.md` `Changed`의 예약 증가 1건 누락 및 SSD 256 B 수치 표기

**[리뷰어]**

1. `CHANGELOG.md`는 다른 4가지 예산·예약 증가를 모두 `Changed (breaking for facade users)`에 모았으나, 기록 반환(`aaa63b36`)으로 인한 `plan` 예약 증가(*"32 bytes and 8 per output more (64 more on macOS), plus the preset's margin"*)만 `Performance`(`CHANGELOG.md:226-228`)에만 있고 `Changed`에는 없다. 실제로 `EV-189`의 CI `51633148892`에서 macOS 고정 예산 시험 5개가 이 +64 B 차이로 실패한 바 있어, 업그레이드 체크리스트 성격의 `Changed` 절에도 함께 적어야 빠뜨리지 않는다.
2. `CHANGELOG.md:248-254`: *"Measured before and after these changes, each path when its last one was made, on one Linux PC ... one writer of 256 B into a file on an SSD 385,000 → 1,630,000 records/s"*. 원자료상 `385,000 → 1,114,000`은 기록 비용 개선 전후([EV-191](../verification_evidence.md#ev-191), 01:26 KST)이고, `1,060,000 → 1,630,000`은 동기화 분리 전후([EV-193](../verification_evidence.md#ev-193), 08:58 KST)다. 앞 문구("each path when its last one was made")와 합쳐 읽으면 마지막 변경 전후 한 쌍의 비교로 오해될 수 있으므로 두 단계임을 밝혀 쓰는 편이 정확하다.

**[처리담당]** 수용. `Changed`에 반환 예약 증가를 넣고, SSD 수치를 두 번의 측정으로 나눴다.

### RV-530 — `README.md` `Killed writers`의 `recover` 종료 코드 주의 미연결

**[리뷰어]** `README.md:493-496`은 *"after `SIGKILL` under load, with normal and with slowed synchronization, `recover` restored every unfinished file up to its last complete chunk, and the records of a logger continued without a gap across its files"*라고 적는다. [EV-193](../verification_evidence.md#ev-193)의 실제 실행(정상 동기화 3회 중 1회)에서는 마지막 chunk 중간에서 끊긴 파일 때문에 `recover`가 앞부분을 모두 복구하고도 `limit`(종료 코드 3)으로 끝났고, `CHANGELOG.md:458-460` `Known issues`와 `crates/dot-logger-cli/README.md#recovery`에도 그 점과 `.active` 최대 5개 잔존을 적어 두었다. `README.md` `Verification` 문장에도 해당 주의(또는 `#recovery` 링크)를 한 줄 연결해야 외부 독자가 오해하지 않는다.

**[처리담당]** 수용. 종료 코드 3과 「Recovery」 링크를 넣었다. 동작 자체는 다음 버전에서 바꾼다(이월 T9).

### 참고 (지적 아님)

- `Cargo.toml:42`의 `serde = { version = "1.0.229", features = ["derive"] }` 하한이 yanked 버전이나, `^` 범위라 외부 소비자는 `1.0.230` 이상을 받고 `Cargo.lock`도 `1.0.230`이다(코드/manifest 범위 밖이라 지적으로 올리지 않음; 차기 의존성 정리 시 하한을 `1.0.230`으로 올리면 더 깔끔하다).

## 6. 다음 액션

1. `RV-526` ~ `RV-530`을 `release/0.2.0` 문서에 반영한다(제품 코드 변경 불필요).
2. 반영 뒤 고친 커밋 범위로 1차 재확인을 요청한다.

## 7. 1차 재확인 (2026-12-25, `341886bf..367741c1`)

**Pass (Resolved).** `RV-526` ~ `RV-530` 5건이 모두 해소됐고, 새로 추가된 릴리즈 노트 `I9` ~ `I11` · `F6` ~ `F10` 및 `project_state.md` 이월 `T9`도 근거와 일치한다. 잔여 · 신규 지적은 0건이다(문서만 변경, 제품 코드 변경 없음).

| 항목 | 확인 결과 |
|---|---|
| RV-526 | `CHANGELOG.md` `Added`(173-174줄)에서 모순 문구를 제거해 `Performance`의 32 KiB 합치기와 일치시켰고, `Fixed`(395줄)를 `after every 64 KiB`로, `release_note.md` `I7`을 길이 예약·조각별 복사로 고쳐 현재 코드(`server.rs` `join_limit`·`CopyData` `YIELD_BYTES`)와 일치 확인 |
| RV-527 | `README.md` 각주 4에 `profiling` off, 공통 조건(369줄)에 `unless noted` 추가, `CHANGELOG.md` `Verified`(446-447줄) `1.8 %`에 `(2026-12-20, before the changes under Performance; not repeated since)` 명시 확인 |
| RV-528 및 `I9`~`I11` · `F6`~`F10` | `release_note.md` `문서 정보`(13줄), `I9`(SSD 256 B `38.5만 → 111.4만`, `EV-191`), `I10`(32 KiB 합치기 · 64 KiB 양보, 4 KiB 창 512칸 `341 → 784 MB/s`, `EV-189`), `I11`(`idle_wait` 1 ms → 500 µs, 유휴 CPU `2.0 → 3.4%`, `EV-179`), `F6`(`3b437a05`) · `F7`(`1e1d851d`) · `F8`(`EV-180·181`) · `F9`(`EV-190`, 3억 건 중 152건 ≈ 200만 건에 1건) · `F10`(`7030d326`), `Breaking Changes` · `업그레이드 메모` 모두 `CHANGELOG.md`·EV·커밋 근거와 일치 확인 |
| RV-529 | `CHANGELOG.md` `Changed`(347-349줄)에 기록 반환 예약 증가(+32 B + 출력당 8 B, macOS +64 B) 추가, `Performance`(247-253줄) SSD 256 B 수치를 두 측정(`385,000 → 1,114,000`, `1,060,000 → 1,630,000`)으로 분리 명시 확인 |
| RV-530 | `README.md`(496-497줄) `Killed writers`에 chunk 중간 절단 시 `limit`(exit 3) 주의와 `CLI README` `#recovery` 링크 추가 확인 |
| 이월 `T9` (`project_state.md`) | `다음 T = T10` 갱신, 트리거(`v0.2.0 다음 버전 착수`), Human 미결 사항(종료 코드 번호 · 뒤 파일 계속 복구 여부) 및 근거(`K16 / EV-193 / CLI README 「Recovery」`) 모두 정확히 기록됨 확인 |

### 검증 경계 (1차 재확인)

- **직접 확인:** `git diff 341886bf..367741c1` 전체, `README.md` · `CHANGELOG.md` · `release_note.md` · `project_state.md` · `REV-124` 수정 본문과 코드(`server.rs`) · EV(`EV-179` · `180` · `181` · `189` · `190` · `191` · `193`) 대조.
- **미실행(확인하지 않음):** `release/0.2.0` 브랜치 CI(dispatch), 태그 소비자 빌드.
