# REV-109 리뷰 요청 — TASK-059 v0.2.0 릴리즈(0.2.0-alpha.1 철회·통합)

| 항목 | 내용 |
|---|---|
| 요청 일자 / 요청자 | 2026-12-21 / lim8603(프로젝트 오너), 작성 AI 개발 세션(`orca_session_id:4229e74d-5bbe-4266-850b-908e0b7efd2d`) |
| 받는 쪽 | 독립 리뷰 전용 세션(`orca_session_id:27bca39c-b9ba-4b10-8a8a-65a913d3e34c`) — 제품 코드·시험·스크립트·CI 수정 금지(지적만) |
| 대상 | [TASK-059](../../04_implementation/tasks/TASK-059.md) S1: 버전 문자열(`Cargo.toml`·`vendor/mcap-0.26.0/Cargo.toml`·`Cargo.lock`), `CHANGELOG.md` `[0.2.0]`, README 상태·설치 태그·시험 수, [릴리즈 노트](../../07_delivery/release_note.md) 배포 형태·v0.2.0 절, MS-010·TASK-055·task_registry 표기, EV-176 |
| 기준 | 브랜치 `task-059`(main `4da4a23b`에서). `git diff 4da4a23b..task-059` |
| 결과물 | 이 폴더에 `REV-109_TASK059_V0_2_0_REVIEW.md`(초기 상태 `Open`), 지적 번호는 `RV-434`부터. 형식은 [REV-108](REV-108_TASK053_S3_REVIEW.md)과 같게 |
| 상태 동기화 | 리뷰 세션이 [project_state.md](../../06_evolution/project_state.md)의 코드리뷰 현황에 REV-109를 등록한다. **커밋은 리뷰 문서와 project_state.md만 add 하고, push하지 않는다** |
| 회신 | Orca 메시지로 개발 세션(`4229e74d`)에 종합 판정·P1/P2/P3 수·문서 경로·커밋을 보낸다 |

## 배경

2026-12-18 `v0.2.0-alpha.1`을 냈으나, `-alpha.N` 꼬리표는 2026-11-21 SemVer 결정에 없던 것이었다. 2026-12-21 Human 결정으로 그 태그·pre-release를 지우고(원격에서 삭제 완료) 그 내용과 이후 변경(TASK-053 처리량 공개, TASK-056~058)을 `v0.2.0` 하나로 낸다.

## 1. 무엇을 보나

1. **버전 일관성:** 공개 crate 4개·vendor 별칭 crate·내부 시험 crate가 모두 0.2.0인가, `Cargo.lock`이 워크스페이스 crate만 바뀌었는가, 저장소(`.cowork` 기록 문서 제외)에 `0.2.0-alpha`가 남지 않았는가. MCAP 헤더 `library` 값·골든·시험이 버전 문자열에 묶여 있지 않은가.
2. **CHANGELOG `[0.2.0]`:** `[Unreleased]`(TASK-057·058)와 옛 `[0.2.0-alpha.1]` 내용이 빠짐·중복 없이 합쳐졌는가. 옮긴 항목의 위치(Added·Changed·Fixed)와 앞뒤 참조(「see Added」·「as above」)가 맞는가. 0.1.1 대비로 읽어도 맞는 문장인가(예: 기본 창 「up from the slots' sum capped at 4 MiB」). Verified의 처리량·H6 문장과 Known issues 처리량 항목이 README 「Network output throughput」·TASK-053 「S3 결과」·EV-175와 맞는가. 사전 릴리즈 `version` 안내를 지운 것이 맞는가.
3. **README:** 설치 태그·상태 문구·시험 수(로컬 두 Rust 각 1074 Pass)가 맞는가.
4. **릴리즈 노트·계획 문서:** 배포 형태 규칙(꼬리표 안 씀, 버전 이름은 Human), v0.2.0 절의 표(R21·R22·F5·K12), MS-010 2단계를 「호환이면 0.2.x, 깨지면 0.3.0」으로 바꾼 것이 SemVer 규칙·지난 결정과 어긋나지 않는가.
5. **공개 이력의 정직성:** 지운 태그를 받아 썼을 수 있는 외부 사용자에게 CHANGELOG가 무엇을 알려야 하는지 — 지금은 CHANGELOG에 alpha.1 언급이 없다(내부 릴리즈 노트·TASK-055·059에만 기록). 필요하면 지적한다.

## 2. 범위 밖

- 제품 코드 동작(버전 문자열 외 변경 없음). 태그·pre-release 생성(S4, main CI 뒤). 처리량 수치 자체(REV-108 Closed).

## 3. 참고

```sh
git diff 4da4a23b..task-059 --stat
git grep -n '0\.2\.0-alpha' -- ':!.cowork'
```

## 4. 추가 범위 (2026-12-21, 요청 뒤 — git-flow 전환)

Human 「브랜치 정책도 gitflow 따라가자」로 브랜치 `task-059`는 `release/0.2.0`으로 이어간다(`task-059`는 `733387eb`에 남겨 둔다 — §1의 기준은 그대로). 추가 커밋 `77d658a4`(`ci.yml` push 트리거 `main`·`develop`)·`4388818f`(coding_convention 「Git Workflow」 git-flow, TASK-059 S3·S4, project_state 결정)도 본다: `git diff 733387eb..release/0.2.0`.

- push 트리거 변경이 다른 job·`concurrency`·dispatch 경로를 깨지 않는가, 실패 메일 규칙(초록이 아니면 실패)과 맞는가.
- coding_convention의 git-flow 규칙이 기존 「push와 CI」 규칙(단계 끝 리뷰 뒤 푸시, 빨간 CI 위 푸시 금지)과 모순되지 않는가, release → main → 태그 → develop 역머지 순서에 빠진 단계가 없는가.
