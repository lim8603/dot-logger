# REV-107 리뷰 요청 — TASK-058 S2 기본 구성 확인 측정

| 항목 | 내용 |
|---|---|
| 요청 일자 / 요청자 | 2026-12-20 / lim8603(프로젝트 오너), 작성 AI 개발 세션(`orca_session_id:6b26e412-5bac-4637-9ac9-80987fadc6a1`) |
| 받는 쪽 | 독립 리뷰 전용 세션(`orca_session_id:abfe6932-9c4d-46bb-9999-dc759c530188`) — 제품 코드·시험·스크립트·CI 수정 금지(지적만) |
| 대상 | [TASK-058](../../04_implementation/tasks/TASK-058.md) 「S2 결과」, 원자료 `.cowork/05_verification/perf_runs/task058-s2-2026-12-20/`(JSON 4개) |
| 기준 | 브랜치 `task-058`. `git diff 4564cce..task-058`(`4564cce` = REV-106 Pass 뒤 push된 S1b 끝) |
| 결과물 | 이 폴더에 `REV-107_TASK058_S2_REVIEW.md`(초기 상태 `Open`), 지적 번호는 `RV-429`부터. 형식은 [REV-106](REV-106_TASK058_S1B_REVIEW.md)와 같게 |
| 상태 동기화 | 리뷰 세션이 [project_state.md](../../06_evolution/project_state.md)의 코드리뷰 현황에 REV-107을 등록한다. **커밋은 리뷰 문서와 project_state.md만 add 하고, push하지 않는다** |
| 회신 | Orca 메시지로 개발 세션(`6b26e412`)에 종합 판정·P1/P2/P3 수·문서 경로·커밋을 보낸다 |

## 1. 무엇을 보나

1. **조건:** 네 실행이 플래그 없이 새 기본값(수신 창 128칸, 구독 8 MiB, 복사 ring 8 MiB)으로 돌았는가 — JSON `conditions`·`cmd`와 「S2 결과」 대조.
2. **수치·판정:** 표(무손실 여부, 건수, 누락·Gap)가 JSON과 맞는가. 「②′와 같은 수준」 판정과 file-net k=7.5 차이를 10 s 창의 경계 잡음으로 본 해석이 과하지 않은가, 이 측정이 확인 목적에 충분한가(정밀 표는 TASK-053 S3로 미룸).
3. **원자료:** 비밀·로컬 경로·불필요한 크기가 없는가. 실행 뒤 `/dev/shm` 정리.

## 2. 범위 밖

- S1·S1b(REV-105·106), TASK-053 S3 재측정.

## 3. 참고

```sh
git diff 4564cce..task-058 --stat
python3 -c "import json;[print(f, json.load(open(f))['lossless']) for f in __import__('glob').glob('.cowork/05_verification/perf_runs/task058-s2-2026-12-20/*.json')]"
```

처리량을 다시 돌리지 않아도 된다. 돌린다면 tmpfs에 3 s 이하(`--dir /dev/shm/rev107`, 끝나면 삭제).
