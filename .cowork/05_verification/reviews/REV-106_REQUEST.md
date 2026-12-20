# REV-106 리뷰 요청 — TASK-058 S1b 창만 덮어쓰는 설정(`NetworkOutput::window`)

| 항목 | 내용 |
|---|---|
| 요청 일자 / 요청자 | 2026-12-20 / lim8603(프로젝트 오너), 작성 AI 개발 세션(`orca_session_id:6b26e412-5bac-4637-9ac9-80987fadc6a1`) |
| 받는 쪽 | 독립 리뷰 전용 세션(`orca_session_id:abfe6932-9c4d-46bb-9999-dc759c530188`) — 제품 코드·시험·스크립트·CI 수정 금지(지적만) |
| 대상 | [TASK-058](../../04_implementation/tasks/TASK-058.md) S1b(「S1b 결과」), `crates/dot-logger/src/logger/output.rs` `NetworkOutput::window`, `logger/mod.rs` 한도 결정, `logger/config_file.rs` `window` 키, 시험 3개, 공개 표면 스냅샷 `tests/api-surface/logger.txt`, 문서(API §25.2 S1 행·옵션 파일 키 표·CHANGELOG·README·client README) |
| 기준 | 브랜치 `task-058`. `git diff 3fe0f16..task-058`(`3fe0f16` = REV-105 Pass 뒤 push된 S1 끝, 브랜치 CI `50558415710` 진행 중) — 커밋 `6b71a1f` 뒤 이 요청서 커밋 |
| 결과물 | 이 폴더에 `REV-106_TASK058_S1B_REVIEW.md`(초기 상태 `Open`), 지적 번호는 `RV-427`부터. 형식은 [REV-105](REV-105_TASK058_S1_REVIEW.md)와 같게. Pass를 막는 지적(P1·P2·P3)과 막지 않는 「후속 의견」을 나눈다 |
| 상태 동기화 | 리뷰 세션이 [project_state.md](../../06_evolution/project_state.md)의 코드리뷰 현황에 REV-106을 등록한다. **커밋은 리뷰 문서와 project_state.md만 add 하고, push하지 않는다** |
| 회신 | Orca 메시지로 개발 세션(`6b26e412`)에 종합 판정·P1/P2/P3 수·문서 경로·커밋을 보낸다 |

## 1. 결정과 배경

- Human 2026-12-20 「권고대로」: 기본 128칸·8 MiB 유지(REV-105 RV-423에서 슬롯이 적은 64 KiB 구성의 예약 증가가 최대 약 40 MiB로 드러난 뒤), 대신 `RemoteLimits` 9개 필드를 다 쓰지 않고 창 두 값만 바꾸는 설정을 추가.
- AI 결정(TASK-058 「S1b 결과」): 모양은 형제 메서드 `ring(records, bytes)`를 따름, legacy tap에는 넣지 않음(`remote_with`가 있음, tap과 network_output은 함께 선언할 수 없음 — `logger/mod.rs:1278`), `limits`와 함께 주면 호출 순서와 무관하게 `window`가 두 값을 바꿈, 잘못된 값은 `ring`과 같은 `StartError::InvalidBudget`. 이 판단들도 봐 달라.

## 2. 무엇을 보나

1. **의미:** `window`가 `subscription_records`·`subscription_bytes`만 바꾸고 나머지(연결·메시지·`record_bytes`·시한)를 그대로 두는가. 덮어쓰기가 예약 계산(`reservation`·ledger·marker)과 복사 ring 기본(`logger/mod.rs` `RingSpec`)보다 앞에 있어 모두 바뀐 창을 쓰는가. hub의 구독 판정(`hub.rs` `records > subscription_records`·`bytes > subscription_bytes`)이 바뀐 창을 쓰는가.
2. **검증:** `records == 0`·`bytes < record_bytes` 거절이 충분한가(상한 쪽 — 매우 큰 값의 포화·`reservation` 오류 경로 — 이 다른 오류로 새지 않는가). `ring`을 따로 주면 `ring` 검증(≥ 가장 큰 기록)이 그대로인가.
3. **옵션 파일:** `window = { records, bytes }` 파싱·오류 종류(`MissingKey`·`Type`·위치), 키 목록·순서, 코드 builder와 같은 결과인가.
4. **시험:** 세 시험이 변경 전(메서드 없음)·덮어쓰기를 끈 상태에서 실패하는가(개발 세션 확인). 빠진 경우(실제 구독에서 바이트 쪽 거절, `window` + `ring`이 실제 실행에서 지켜지는지, marker 구독)가 있는가.
5. **공개 표면:** 스냅샷 한 줄 외 변화가 없는가, facade 이름 수 53 유지. rustdoc 문구가 동작과 맞는가.
6. **문서:** API §25.2·옵션 파일 키 표·CHANGELOG(Added·Changed)·README·client README가 코드와 맞는가.

## 3. 범위 밖

- S1(REV-105 Closed 예정 — 브랜치 CI 대기), TASK-058 S2 확인 측정, TASK-053 S3. ACK RPC 겹쳐 보내기.

## 4. 참고 명령

```sh
git diff 3fe0f16..task-058 --stat
cargo +1.96.0 test -p dot-logger --all-features --locked --test tc_015_network_output --test tc_015_config_file
cargo +1.96.0 test -p dot-logger-client --all-features --locked --test tc_015_network
python3 scripts/check-integration-surface.py
cargo +1.96.0 test --workspace --all-features --locked   # 개발 세션: 1.96.0·1.85.0 각 1074 Pass·5 ignored
```

처리량 실행은 하지 않아도 된다. `/data/db` 쓰기는 Human 승인 사항이다.
