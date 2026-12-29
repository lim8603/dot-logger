# TASK-059 — v0.2.0 릴리즈(0.2.0-alpha.1 철회·통합)

| 항목 | 값 |
|---|---|
| Intent / Milestone | INT-001 / MS-010 1b |
| Story | US-001·003·004 |
| 요구사항 | NFR-004 NFR-007 (포함 기능: FR-019a·020~023·NFR-009·010) |
| 설계 | [릴리즈 노트 §버전·호환 정책](../../07_delivery/release_note.md#버전호환-정책) · [MS-010](../milestones/MS-010.md) |
| ADR | ADR-009 개정 2 · ADR-017~019 |
| 담당 | AI |
| 상태 | Done |
| 마지막 갱신일 | 2026-12-25 |
| 다음 액션 | 없음. 다음은 MS-010 2단계(TASK-026) |
| 의존 | TASK-053·055·057·058 |
| 예상 소요 | 0.5 인일 |

## 배경

TASK-053이 끝나 Probe 착수판(TASK-026)을 정할 차례에, AI가 `v0.2.0-alpha.2`를 권했다. Human이 버전 이름을 누가 정했는지 물었고(2026-12-21 「태깅 이름에 알파.1 이런건 누가 맘대로 가져다 붙이는거야?」), 확인 결과 `-alpha.N` 꼬리표는 2026-11-21 SemVer 결정에 없던 것을 AI가 TASK-055에서 붙인 것이었다.

**결정(2026-12-21 Human 「응 지우고, 하나로 정리하자」):** 이미 낸 `v0.2.0-alpha.1` 태그·GitHub pre-release를 지우고, 그 내용과 TASK-053·056~058을 `v0.2.0` 하나로 낸다. 삭제 전 확인: dot-probe 저장소 3개(`dot-probe`·`-records`·`-temp`, 원격 기본 브랜치)에 dot-logger 태그 의존 없음, 릴리즈 첨부 0. 삭제 2026-12-21 21:5x KST(`gh release delete --cleanup-tag`, 원격 태그 0 확인).

**결과로 바뀌는 계획(AI, 2026-12-21):** MS-010 2단계 「v0.2.0 = TASK-026 반영판」은 0.2.0을 이번에 쓰므로 「TASK-026 반영판 — 호환이면 0.2.x, 깨지면 0.3.0」이 된다(SemVer 규칙 그대로). 앞으로 버전 문자열은 Human이 정한다([릴리즈 노트](../../07_delivery/release_note.md#버전호환-정책) 배포 형태).

## 작업 단계

| 단계 | 목표 | 종료 상태 | 상태 |
|---|---|---|---|
| S1 | 버전·공개 문서 | `workspace.package.version`·`mcap` 의존 `version`·vendor 별칭 crate 0.2.0-alpha.1 → 0.2.0, `Cargo.lock`(`cargo update --workspace` — 워크스페이스 crate 9개만), `CHANGELOG.md` `[Unreleased]`와 `[0.2.0-alpha.1]`을 `[0.2.0]` 하나로(사전 릴리즈 `version` 안내 삭제, Verified에 처리량·H6, Known issues 처리량 항목 교체), README 상태·설치 태그·시험 수, 릴리즈 노트 v0.2.0 절·배포 형태 규칙. 로컬 fmt·Clippy(워크스페이스 all-features, `-p dot-logger` 기본)·두 Rust 전체 시험·외부 소비자·rustdoc | Done(로컬, 2026-12-21 — [EV-176](../../05_verification/verification_evidence.md#ev-176)) |
| S2 | 독립 리뷰 | [REV-109](../../05_verification/reviews/REV-109_REQUEST.md) Pass, 지적 모두 처리 | Done(REV-109 1차 재확인 Pass, develop에 머지) |
| S3 | 릴리즈 커밋 CI·main 머지 | git-flow(2026-12-21 Human): 브랜치 `release/0.2.0`(옛 이름 `task-059` — REV-109 기준 `733387eb`) CI dispatch 19/19 → main에 `--no-ff` 머지 → main CI 19/19 | Done(2026-12-25, main `22cb299c` 19/19. `release/0.2.0` CI는 macOS 둘이 러너를 받지 못해 취소된 채 Human 「먼저 main에 합치기」) |
| S4 | 태그·pre-release·역머지 | 주석 태그 `v0.2.0`(main merge 커밋), GitHub pre-release(본문 = CHANGELOG `[0.2.0]`), 태그 소비자 빌드, `main` → `develop` 역머지(`--no-ff`)·develop push·develop CI, `release/0.2.0`·`task-059` 로컬 브랜치 삭제(원격에 올린 `release/0.2.0`도 삭제), Probe 착수판 신호(Pulse `eb625f31`, `msg_c5d3375278b4`에 회신) | Done(2026-12-25, [EV-194](../../05_verification/verification_evidence.md#ev-194)) |

## 완료 기준

- [x] 릴리즈 커밋 CI Pass, 독립 리뷰 Pass, 태그 소비자 빌드 확인, EV.
