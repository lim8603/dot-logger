# TASK-063 — CLI `recover`의 결과 「복구됨」

| 항목 | 값 |
|---|---|
| Intent / Milestone | INT-001 / 정하지 않음 |
| 요구사항 | FR-003 |
| 담당 | AI |
| 상태 | Done |
| 마지막 갱신일 | 2026-12-26 |
| 다음 액션 | 없음(develop 머지, 2026-12-26 Human 「둘다 합치자」) |
| 의존 | v0.2.0 릴리즈(TASK-059) |
| 브랜치 | `feature/recover-result`(`release/0.2.0` `ee0fe33b`에서) |

## 배경

이월 T9. 2026-12-25 Human: 「복구했다고 정상이 아니라, 코드 자체가 복구됨을 알리게 해야되. 복구됨 자체가 결과인거지.」 같은 강제 종료라도 마지막 chunk가 끝난 자리에서 끊기면 `complete`(0), chunk 중간이면 `limit`(3)으로 갈렸고, 뒤의 파일은 읽지 않았다.

## 정한 것

| 원본 | 행 `result` | 전체 outcome (종료 코드) |
|---|---|---|
| 작성자가 닫은 파일(`DataEnd`) | `complete` | 모두 그러면 `complete` (0) |
| 끊기거나 손상됐고 chunk를 하나라도 살림, 또는 기록 경계에서 끝남(`EndOfInput`) | `recovered` | `recovered` (**5**, 새 번호) |
| 살린 chunk가 없음(빈 파일, 앞부분 손상, manifest 불일치) | `nothing_recovered` | `invalid_data` (4, 전에는 `limit` 3이나 `io_or_transport` 4). 압축 파일은 `unsupported` (2). 처음 나온 이유가 전체 결과이고 `recovered`보다 앞선다 |
| manifest 한도 | `stopped` | `limit` (3), 거기서 멈춤 |

- `recovered`와 `nothing_recovered`는 작업을 멈추지 않는다. 뒤의 파일도 복구한다.
- 라이브러리(`recover_segment`, `RecoveryReport`)는 바꾸지 않았다.
- 종료 코드 5: Human 2026-12-25 「5로 하기」(세션 관리자 전달). 0 · 2 · 3 · 4는 쓰는 중이고 1은 다른 도구의 일반 오류와 섞인다.

## 확인

- 시험: `an_interrupted_file_is_reported_as_recovered_and_the_rest_goes_on`(원본의 끝 모양 10가지 × 뒤 파일이 온전하거나 끊긴 경우), 기존 시험 4개의 기대값 변경. 고치기 전 셋이 실패하는 것을 봤다.
- 실제 강제 종료 12회([runs.jsonl](../../05_verification/perf_runs/task063-recover-2026-12-25/runs.jsonl), 도구는 `task061-ssd-2026-12-25/crash/crash.py`): 모두 종료 코드 5, 기록 번호 빈칸 0. `EndOfInput`과 `InvalidRecord`가 섞여도 같다. 앞 파일을 망가뜨려도 뒤 파일까지 복구했다.
- [REV-125](../../05_verification/reviews/REV-125_TASK063_RECOVER_RESULT_REVIEW.md) Pass, 전체 로컬 검사 27항목 통과, 브랜치 CI `51788259122`(`350a7664`) 19/19.
