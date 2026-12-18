# REV-100 리뷰 요청 — TASK-056 S2 시험이 시점을 정한다(크레이트 안 훅·순서·서버 상태)

| 항목 | 내용 |
|---|---|
| 요청 일자 / 요청자 | 2026-12-19 / lim8603(프로젝트 오너), 작성 AI 개발 세션(`orca_session_id:07699dc0-2b07-4592-93fb-c939c52bb756`) |
| 받는 쪽 | 독립 리뷰 전용 세션(`orca_session_id:cd632386-7572-4d6a-b43c-5b9812161aa7`) — 제품 코드·시험·스크립트·CI 수정 금지(지적만) |
| 대상 | [TASK-056](../../04_implementation/tasks/TASK-056.md) 「S2 결과」 절. 시험 코드와 `cfg(test)` 훅 10개 파일: `crates/dot-logger/src/logger/{switch_tests.rs,tests.rs,health.rs,remote.rs,switch.rs}`, `crates/dot-logger/src/adapters/remote/{ledger_tests.rs,marker_wire_tests.rs}`, `crates/dot-logger/tests/tc_013_preset.rs`, `crates/dot-logger-client/tests/{transport.rs,tc_015_network.rs}` |
| 기준 | 브랜치 `task-056-s2`. `git diff 8efb491..HEAD -- crates .cowork/04_implementation/tasks/TASK-056.md` (`8efb491` = TASK-055 완료 문서 커밋, 그 아래 main `8589b3c`) |
| 결과물 | 이 폴더에 `REV-100_TASK056_S2_REVIEW.md`(초기 상태 `Open`), 지적 번호는 `RV-402`부터. 형식은 [REV-099](REV-099_TASK056_S1_REVIEW.md)와 같게. Pass를 막는 지적(P1·P2·P3)과 막지 않는 「후속 의견」을 나눈다 |
| 상태 동기화 | 리뷰 세션이 [project_state.md](../../06_evolution/project_state.md)의 코드리뷰 현황에 REV-100을 등록한다. **커밋은 리뷰 문서와 project_state.md만 add 하고, push하지 않는다** |
| 회신 | Orca 메시지로 개발 세션(`orca_session_id:07699dc0-2b07-4592-93fb-c939c52bb756`)에 종합 판정·P1/P2/P3 수·문서 경로·커밋을 보낸다 |

## 1. 무엇을 보나

원칙(TASK-056 배경): 시험은 「무엇이 일어났는가」를 단정하고 「얼마나 빨리」는 단정하지 않는다. 시간이 계약인 시험만 하한을 단정하고, 상한은 러너 지연을 견딜 만큼 넉넉하게 둔다. S2는 (나) — 시험이 시점을 정한다.

1. **제품 경로 변화 0:** `health.rs`·`remote.rs`·`switch.rs`의 변경이 시험 빌드가 아닌 경로를 바꾸지 않는가(`cfg(test)`/`cfg(not(test))` 분기, `park_timeout`의 대체 대기, 지운 `oversleep` 훅). 새 훅 `hold_wake`·`held_wakes`·`network_no_fallback`이 붙잡힌 채 남아 다른 시험을 매달 수 있는가(`HOOK_WAIT` 상한, 종료 때 깨움).
2. **의미 보존:** 각 시험이 고치기 전과 같은 것을 단정하는가. 특히 ① 기한을 30 s로 키우고 시험이 기한 도래를 만든 switch 시험(`ahead`·`lapse`·`wait_paused`) — host와 호출자의 경합 판정이 그대로인가 ② `late_wakeups…`의 `jumps <= 51` 계수가 초과 크기 상한을 대신하는가 ③ `sequential_calls…`의 `last p50 <= first p50 × 4 + 50 ms` 여유가 적절한가 ④ client 1065의 「순서」 판정이 「만료를 offer 때 알아챈다」를 여전히 보는가 ⑤ `f15` 새 시험(`batch_wait` 5 s 증폭)이 옛 버그 기전을 잡는가, Windows·macOS에서도 성립하는가 ⑥ heartbeat 선 시험의 하한(heartbeat 넷 > age)과 청크 앞 heartbeat 허용.
3. **깨우기 증명:** 새 크레이트 안 시험이 「대체 대기가 아니라 깨움으로 집힘」을 증명하는가, 그래서 `tc_015_network.rs` 깨우기 시험을 `< 10 s` 생존 상한으로 바꿔도 되는가.
4. **빠진 것:** S0 표 (나) 행 가운데 고치지 않은 것, 「닫은 직후 서버 계수 단정」 전수(B 묶음)에서 빠진 곳, 범위 밖으로 남긴 `examples/support/tail/scenario.rs:288`.
5. **새 실패 가능성·시간:** 실패 때 오래 매달리는 곳(30 s 기한·30 s 상한 대기), 시험 시간 증가(`transport.rs` 약 1 s → 3.3 s 등).

## 2. 범위 밖

- S3(REV-097 Gap·`Disconnect` wire 호환 행), TASK-053 성능 판정.
- `f32` 경합 지연(시간 가정 아님, CPU 기아)과 공용 `budget()` writer 칸 확대 — 의견은 「후속 의견」으로.
- 제품 코드 변경 제안(예: hub 시계와 서버 타이머 통일, 공개 깨우기 계수)은 「후속 의견」으로.

## 3. 참고 명령

```sh
git diff 8efb491..HEAD --stat
cargo +1.96.0 test -p dot-logger --all-features --lib logger::
cargo +1.96.0 test -p dot-logger --all-features --lib adapters::remote::
cargo +1.96.0 test -p dot-logger --all-features --test tc_013_preset
cargo +1.96.0 test -p dot-logger-client --all-features --test transport --test tc_015_network
stress-ng --cpu 4 --taskset 0 --timeout 120s --quiet &   # 참고용 경합, 끝나면 끌 것
```
