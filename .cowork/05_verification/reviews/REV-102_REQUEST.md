# REV-102 리뷰 요청 — TASK-057 legacy tap 손실을 세고 드러내기

| 항목 | 내용 |
|---|---|
| 요청 일자 / 요청자 | 2026-12-19 / lim8603(프로젝트 오너), 작성 AI 개발 세션(`orca_session_id:07699dc0-2b07-4592-93fb-c939c52bb756`) |
| 받는 쪽 | 독립 리뷰 전용 세션(`orca_session_id:cd632386-7572-4d6a-b43c-5b9812161aa7`) — 제품 코드·시험·스크립트·CI 수정 금지(지적만) |
| 대상 | [TASK-057](../../04_implementation/tasks/TASK-057.md) 배경·「S1 결과」. 제품 코드(`adapters/remote/hub.rs`·`ledger.rs`, `logger/remote.rs`·`host.rs`·`health.rs`·`mod.rs`), 시험(`adapters/remote/tests.rs`, `dot-logger-client/tests/facade_remote.rs`·`tc_015_network.rs`), `tests/api-surface/logger.txt`, `CHANGELOG.md`, `interface_contract.md` |
| 기준 | **작업 트리 브랜치가 `task-057`로 바뀝니다**(main에서 갈라짐 — `task-053`은 그대로 둠). `git diff origin/main..task-057 -- crates tests CHANGELOG.md .cowork/03_design_artifacts .cowork/04_implementation/tasks/TASK-057.md` |
| 결과물 | 이 폴더에 `REV-102_TASK057_TAP_LOSS_REVIEW.md`(초기 상태 `Open`), 지적 번호는 `RV-407`부터. 형식은 [REV-101](REV-101_TASK056_S3_REVIEW.md)과 같게. Pass를 막는 지적(P1·P2·P3)과 막지 않는 「후속 의견」을 나눈다 |
| 상태 동기화 | 리뷰 세션이 [project_state.md](../../06_evolution/project_state.md)의 코드리뷰 현황에 REV-102를 등록한다. **커밋은 리뷰 문서와 project_state.md만 add 하고, push하지 않는다** |
| 회신 | Orca 메시지로 개발 세션에 종합 판정·P1/P2/P3 수·문서 경로·커밋을 보낸다 |

## 1. 무엇을 보나

원칙: RT는 빠르게, 비RT가 늦어도 SW가 터지지 않게 — 버릴 땐 버리고 보고를 정확히(2026-12-08 Human). 결정: 세고 드러낸다, 종료 때 tap을 기다리지 않는다(2026-12-19 Human).

1. **계수 완전성:** tap 복사본 하나가 `acked`·`gap`·`cut`·`unacked` 중 정확히 하나로 끝나는가(`offered = 합`). 빠지는 경로 — 스스로 끝난 스트림에 대한 offer를 세지 않는 판단, filter 불일치, 구독자 없음, `InvalidInput`, 부분 전송된 복사본, hub가 닫힌 뒤 offer.
2. **동시성·RT:** 원자 계수 갱신 위치(ledger 잠금 안 tap offer, `end`)와 읽기(host, `Health`)의 순서·가시성, `finalized`가 참일 때 정말 더 바뀌지 않는가. RT 경로(`try_log`, host 턴)에 대기·할당이 늘지 않았는가. 네트워크 출력(accounting hub)의 기존 회계가 바뀌지 않았는가.
3. **공개 의미:** `TapReport` 필드 의미·이름, `is_success()`·`is_lossless()`에서 tap을 뺀 판단(MS-013 §2.4 「구성 출력 기준」), 보장표·rustdoc·CHANGELOG·API 계약이 실제와 맞는가.
4. **시험:** 실패 시험이 먼저였는가, 시간 가정 없이 결정적인가(TASK-056 원칙), `unacked`에 받은 것이 섞이는 경계 처리.

## 2. 범위 밖

- TASK-053(브랜치 `task-053`의 하네스·문서) — 따로 리뷰한다.
- 바이트 기준 수신 창·tap 배치 몰아 넣기(기능 논의 안건), 종료 때 tap 배출 대기(결정으로 제외).

## 3. 참고 명령

```sh
git diff origin/main..task-057 --stat
cargo +1.96.0 test -p dot-logger --all-features --lib adapters::remote::
cargo +1.96.0 test -p dot-logger-client --all-features --test facade_remote -- tap
```
