# REV-098 리뷰 요청 — TASK-055 v0.2.0-alpha.1 릴리즈 S1(공개 문서·버전)

| 항목 | 내용 |
|---|---|
| 요청 일자 / 요청자 | 2026-12-18 / lim8603(프로젝트 오너), 작성 AI 개발 세션(`orca_session_id:ca87f1af-9d88-4b30-9dc5-b9e2ee152258`) |
| 받는 쪽 | 독립 리뷰 전용 세션(`orca_session_id:2a4e063e-4d5d-4e8e-b293-5eafb29113db`, 2026-12-18 Human 지정 — 처음 보낸 `5ce15937`에서 바꿈) — 제품 코드·시험·스크립트·CI·공개 문서 수정 금지(지적만) |
| 대상 | [TASK-055](../../04_implementation/tasks/TASK-055.md) S1. `CHANGELOG.md` `[0.2.0-alpha.1]` 절(새로 쓴 소개·설치·범위 밖·Verified·Known issues, 그리고 그 아래로 옮겨진 기존 Unreleased 항목 전체), `README.md`(상태·설치 태그·검증 절), 버전(`Cargo.toml`·`vendor/mcap-0.26.0/Cargo.toml`·`Cargo.lock`), [릴리즈 노트](../../07_delivery/release_note.md) v0.2.0-alpha.1 절·버전 정책, [MS-010](../../04_implementation/milestones/MS-010.md) 1b 행. 근거 [EV-166](../verification_evidence.md#ev-166) |
| 기준 | 브랜치 `task-055-v0.2.0-alpha.1`. `git diff 3c5b4ff..HEAD` (`3c5b4ff` = main `75ebea7` + TASK-052 Done 문서 2개). 이전 릴리즈는 태그 `v0.1.1`(`ed2b66a`) |
| 결과물 | 이 폴더에 `REV-098_TASK055_V0_2_0_ALPHA1_REVIEW.md`(초기 상태 `Open`), 지적 번호는 `RV-390`부터. 형식은 [REV-097](REV-097_TASK052_STAGE4_S5_REVIEW.md)과 같게. Pass를 막는 지적(P1·P2·P3)과 막지 않는 「후속 의견」을 나눠 적는다 |
| 상태 동기화 | 리뷰 세션이 [project_state.md](../../06_evolution/project_state.md)의 코드리뷰 현황에 REV-098을 등록한다. **커밋은 리뷰 문서와 project_state.md만 add 하고, push하지 않는다** |
| 회신 | Orca 메시지로 개발 세션(`orca_session_id:ca87f1af-9d88-4b30-9dc5-b9e2ee152258`)에 종합 판정·P1/P2/P3 수·문서 경로·커밋을 보낸다 |

## 1. 무엇을 보나

이 릴리즈는 외부 사용자가 태그로 가져다 쓰는 첫 0.2 alpha다. 코드 변경은 버전 숫자뿐이고, 판단 대상은 **공개 문서가 사실과 맞는가**다.

1. **Breaking change 목록의 완전성:** `v0.1.1..HEAD`의 공개 표면 변화(facade·core routing·client) 가운데 0.1 사용자 코드를 깨는 것이 CHANGELOG 세 「Changed (breaking …)」 절에 빠짐없이 있는가. 반대로 깨지지 않는데 깨진다고 적은 것은 없는가. 의미만 바뀐 것(`is_success()`·`budget()`·시작 오류 순서)도 포함.
2. **새 소개·Verified·Known issues 문장의 사실성:** 시험 수(약 1,030 — EV-166 실측 1,029), 세 OS·두 Rust, OS 간 파일 교환, v0.1.1과의 wire 양방향 호환(EV-165, `tc_015_wire_compat.rs`), 프로토콜 major 1·파일 형식 `standard/2` 불변, 「표시를 요청하지 않은 구독은 keepalive 없음」, 장시간·장애 주입이 0.1.1 근거라는 것. 과장·누락·근거 없는 단정이 있는가.
3. **범위 밖 표시:** 「DB 조합 미포함」(FR-019b, MS-013 §2.4·§5.7)과 처리량 미공개(NFR-009, TASK-053)가 사용자가 오해하지 않게 적혔는가.
4. **버전 일관성:** 워크스페이스 공개 crate·vendor 별칭 crate·그 의존 선언·`Cargo.lock`(워크스페이스 crate 8개만 바뀜)·README 설치 태그·CHANGELOG·릴리즈 노트가 `0.2.0-alpha.1`로 맞는가. MCAP 헤더 `library`(`env!("CARGO_PKG_VERSION")`)와 CLI `--version`이 사전 릴리즈 문자열에서 문제없는가. 저장소에 `0.1.1`이 남아야 할 곳(v0.1.1 호환 시험·골든 주석)과 남으면 안 되는 곳을 가렸는가.
5. **SemVer 사전 릴리즈 선택:** `0.2.0-alpha.1`(AI 결정, TASK-055 배경)이 git 태그 의존·Cargo 해석에서 문제를 만들 곳이 있는가(예: 외부 소비자가 `version` 요구를 쓸 때 사전 릴리즈 매칭 규칙).
6. **한국어 릴리즈 노트:** 영어 CHANGELOG와 내용이 어긋나는 곳, 근거 링크(EV·TASK·REV)가 틀린 곳.

## 2. 범위 밖

- MS-013 기능 자체의 설계·구현 — REV-084~097에서 끝났다. 새로 발견한 결함은 「후속 의견」으로 적어도 된다.
- 태그·GitHub pre-release 실행(S4, Human 확인 뒤).
- 승인된 결정의 재결정 — 의견은 「승인 재검토 의견」으로 분리한다.

## 3. 참고 명령

```sh
git diff 3c5b4ff..HEAD --stat
git diff v0.1.1..HEAD --stat -- crates/*/src
git grep -n "0\.1\.1" -- ':!.cowork' ':!CHANGELOG.md'
cargo +1.96.0 test -p dot-logger-client --features remote --test tc_015_wire_compat
```
