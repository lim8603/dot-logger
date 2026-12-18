# REV-099 리뷰 요청 — TASK-056 S1 시험의 실제 시간 가정 정리

| 항목 | 내용 |
|---|---|
| 요청 일자 / 요청자 | 2026-12-18 / lim8603(프로젝트 오너), 작성 AI 개발 세션(`orca_session_id:ca87f1af-9d88-4b30-9dc5-b9e2ee152258`) |
| 받는 쪽 | 독립 리뷰 전용 세션(`orca_session_id:2a4e063e-4d5d-4e8e-b293-5eafb29113db`) — 제품 코드·시험·스크립트·CI 수정 금지(지적만) |
| 대상 | [TASK-056](../../04_implementation/tasks/TASK-056.md) S0 분류표·원칙과 S1 결과 절. 시험 코드 9개 파일(`crates/dot-logger/src/logger/tests.rs`, `crates/dot-logger/src/adapters/remote/tests.rs`, `crates/dot-logger/tests/tc_013_facade.rs`·`tc_012_performance.rs`·`tc_008_influxdb.rs`·`tc_008_influx_query.rs`, `crates/dot-logger-client/tests/tc_015_network.rs`, `crates/dot-logger-cli/tests/cli.rs`·`check_host.rs`) |
| 기준 | 브랜치 `task-056-s0`. `git diff b45a54f..HEAD -- crates tests .cowork/04_implementation/tasks/TASK-056.md` (`b45a54f` = S0 분류 커밋, main `5c63d2c` 위) |
| 결과물 | 이 폴더에 `REV-099_TASK056_S1_REVIEW.md`(초기 상태 `Open`), 지적 번호는 `RV-396`부터. 형식은 [REV-098](REV-098_TASK055_V0_2_0_ALPHA1_REVIEW.md)과 같게. Pass를 막는 지적(P1·P2·P3)과 막지 않는 「후속 의견」을 나눈다 |
| 상태 동기화 | 리뷰 세션이 [project_state.md](../../06_evolution/project_state.md)의 코드리뷰 현황에 REV-099를 등록한다. **커밋은 리뷰 문서와 project_state.md만 add 하고, push하지 않는다** |
| 회신 | Orca 메시지로 개발 세션(`orca_session_id:ca87f1af-9d88-4b30-9dc5-b9e2ee152258`)에 종합 판정·P1/P2/P3 수·문서 경로·커밋을 보낸다 |

## 1. 무엇을 보나

원칙(TASK-056 배경): 시험은 「무엇이 일어났는가」를 단정하고 「얼마나 빨리」는 단정하지 않는다. 시간이 계약인 시험만 하한을 단정하고, 상한은 기한보다 훨씬 작지만 러너 지연을 견딜 만큼 넉넉하게 둔다. 기한만 늘려 덮지 않는다.

1. **의미 보존:** 각 시험이 고치기 전과 같은 것을 단정하는가. 특히 ① 「기다리지 않고 돌아온다」를 기한 30 s·10 s 안 반환으로 바꾼 곳(`logger/tests.rs`) ② f9의 진행 판정(「휴지 0.5 s 뒤 완료된 sync」) ③ **f17에서 부하 중 sync 나이 1.2 s 상한을 지운 것** — 이 상한이 지키던 제품 보장(부하 중에도 health lateness 상한 안)이 다른 시험에 남아 있는가, 없다면 약해진 것으로 볼지 ④ f40·f41 `drop_deadline` 3 s에서 Busy 단정이 여전히 「idle writer 때문」을 보는가 ⑤ 깨우기 시험(150 ms 휴지·700 ms 상한)이 여전히 「대체 대기가 아니라 복사로 깨어남」을 구별하는가.
2. **빠진 것:** S0 표의 (가)·(다) 행 가운데 고치지 않은 시험, 같은 가정이 남은 다른 시험(정적 조사·이 diff 밖).
3. **되돌린 방식의 판단:** 연결 RPC 기한과 `next()` local timeout을 나누려고 `next()`를 `tokio::time::timeout`으로 감싸 drop하는 방식을 검수에서 되돌렸다(TASK-056 S1 결과). 이 판단이 맞는가, 연결 핸드셰이크 200~500 ms 위험을 다른 방법으로 줄일 수 있는가.
4. **f15(`tc_013_preset.rs`, Linux 전용 `< 10 s`)를 그대로 둔 판단.**
5. **새 실패 가능성:** 넓힌 기한 때문에 실패 시 시험이 오래 걸리거나 매달리는 곳, 시험 시간 증가(약 +12 s).

## 2. 범위 밖

- S2(크레이트 안 훅·정지 시계: `switch_tests.rs`, client `transport.rs` 시험, `ledger_tests.rs` 429, `marker_wire_tests.rs` 707, `logger/tests.rs` 1782)·S3.
- 제품 코드 변경 제안은 「후속 의견」으로(예: 공개 깨우기 계수, `Busy`가 「host가 기한 안에 명령을 못 집음」도 뜻하는 보고 정확성).

## 3. 참고 명령

```sh
git diff b45a54f..HEAD --stat
cargo +1.96.0 test -p dot-logger --all-features --lib logger::tests
cargo +1.96.0 test -p dot-logger --all-features --test tc_013_facade
cargo +1.96.0 test -p dot-logger-client --features remote --test tc_015_network
stress-ng --cpu 4 --taskset 0 --timeout 120s --quiet &   # 참고용 경합, 끝나면 끌 것
```
