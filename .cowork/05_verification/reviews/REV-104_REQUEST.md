# REV-104 리뷰 요청 — TASK-053 S2 측정 실행·하네스 `--window-mib`·`RunDir` 정리

| 항목 | 내용 |
|---|---|
| 요청 일자 / 요청자 | 2026-12-19 작성(발송은 다음 세션 시작 때 — Human 2026-12-19 「리뷰 요청은 작성만 해두고, 다음 세션 시작때 보내서 처리」) / lim8603(프로젝트 오너), 작성 AI 개발 세션(`orca_session_id:0ca99193-4a55-40ef-99d1-4df821fb5837`) |
| 받는 쪽 | 독립 리뷰 전용 세션(`orca_session_id:cd632386-7572-4d6a-b43c-5b9812161aa7`) — 제품 코드·시험·스크립트·CI 수정 금지(지적만) |
| 대상 | [TASK-053](../../04_implementation/tasks/TASK-053.md) 「S2 계획안」·「S2 실행 기록」·「S2 결과」, 원자료 `.cowork/05_verification/perf_runs/task053-s2-2026-12-19/`, 하네스 `tests/throughput`(`--window-mib`), `RunDir` 정리(`crates/dot-logger/examples/support/perf/mod.rs`·`tests/tc_012_performance.rs`) |
| 기준 | 브랜치 `task-053`. 코드: `git diff 0ac1672..task-053 -- crates tests scripts`(`0ac1672` = REV-103 Pass 뒤 push된 끝). 문서·원자료: `git diff 0ac1672..task-053 -- .cowork` |
| 결과물 | 이 폴더에 `REV-104_TASK053_S2_REVIEW.md`(초기 상태 `Open`), 지적 번호는 `RV-418`부터. 형식은 [REV-103](REV-103_TASK053_S0_S1_REVIEW.md)와 같게. Pass를 막는 지적(P1·P2·P3)과 막지 않는 「후속 의견」을 나눈다 |
| 상태 동기화 | 리뷰 세션이 [project_state.md](../../06_evolution/project_state.md)의 코드리뷰 현황에 REV-104를 등록한다. **커밋은 리뷰 문서와 project_state.md만 add 하고, push하지 않는다** |
| 회신 | Orca 메시지로 개발 세션에 종합 판정·P1/P2/P3 수·문서 경로·커밋을 보낸다 |

## 1. 무엇을 보나

측정 계획은 MS-013 §8.2(NFR-009·H6), 실행 순서·승인은 TASK-053 「S2 계획안」·「S2 실행 기록」.

1. **하네스 `--window-mib`:** 플래그가 없을 때 측정 경로가 변경 전과 같은가. 있을 때 서버 한도가 빌더 기본 파생값(`logger/remote.rs` `default_limits`)과 `subscription_bytes` 하나만 다른가, 복사한 파생식의 어긋남을 시험(`limits_copy_charges_what_the_builder_derives`)이 잡는가, JSON `server_limits`가 실제 값을 기록하는가. 네트워크 복사 ring이 창을 따라 커지는 것을 조건으로 두는 결정(TASK-053 「S2 실행 기록」)이 결과 해석과 맞는가.
2. **측정 방법:** 실행 조건(커널·CPU·60 s 창·`/data/db`·장치 쓰기 기록), sweep 탐색(올림 → 이분), 단계 2b의 H6 반복 실행(실행 스크립트 `run-s2.sh`·`run-s2-3.sh`·`h6-repeats.py`는 원자료 폴더에 복사본 — 스크래치 경로 그대로 실행됐다), 단계 ③ 크기별 `--max-rate` 상한이 결과를 왜곡하지 않는가(상한에 걸려 손실 지점을 못 찾은 칸이 있는가).
3. **판정과 수치:** TASK-053 「S2 결과」의 표·문장이 원자료 JSONL과 맞는가(무손실 최고·첫 손실 원인·쓰기량). **H6 예비 판정**(0.8P 거절 0·파일 실패 0 × 3, 포화 감소 6.5% 1쌍, P = 48~52 경계)이 MS-013 §3 H6 정의(RV-244)와 맞는가 — 네트워크 복사의 Gap을 H6 밖으로 둔 해석 포함. 표본 수(경계 단일 실행, 포화 1쌍)가 확정 판정에 충분한가.
4. **원인 분석:** 작은 기록 상한을 「ACK 순환에 묶인 수신 창」으로 본 분석(서브 에이전트 역산 + `dot-logger-client/src/transport.rs:1134-1139` 대조)이 원자료·코드와 맞는가, 빠진 대안 설명이 있는가.
5. **`RunDir` 정리:** `tc_012_performance.rs`의 IO 부하 `load-000`이 실행 뒤 `/dev/shm`에 남던 결함의 수정과 시험(실패 먼저 확인)이 맞는가, 다른 남는 경로가 없는가.
6. **원자료 공개 범위:** `perf_runs/task053-s2-2026-12-19/`에 비밀·개인 정보·불필요하게 큰 파일이 없는가.

## 2. 범위 밖

- README 처리량 표·EV·NFR-009 수락(S3). ACK RPC 겹쳐 보내기·바이트 기준 수신 창(제품 변경, 기능 논의 안건). 파일 전용 크기표(이번 S2에서 제외 — Human 2026-12-19).
- REV-103 범위(Closed).

## 3. 참고 명령

```sh
git diff 0ac1672..task-053 --stat
cargo +1.96.0 test -p dot-logger-throughput --locked
cargo +1.96.0 test -p dot-logger --test tc_012_performance --all-features --locked
python3 -c "import json; [print(json.loads(l)['cmd'][2:10], json.loads(l)['result']['lossless']) for l in open('.cowork/05_verification/perf_runs/task053-s2-2026-12-19/h6-repeats.jsonl')]"
```

처리량 실행은 다시 돌리지 않아도 된다. 돌린다면 tmpfs에 3 s 이하로(`--dir /dev/shm/rev104`, 끝나면 삭제) — `/data/db` 쓰기는 Human 승인 사항이다.
