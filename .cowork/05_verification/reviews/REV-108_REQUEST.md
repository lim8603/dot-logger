# REV-108 리뷰 요청 — TASK-053 S3 새 기본값 처리량 공개·H6 확정

| 항목 | 내용 |
|---|---|
| 요청 일자 / 요청자 | 2026-12-20 / lim8603(프로젝트 오너), 작성 AI 개발 세션(`orca_session_id:6b26e412-5bac-4637-9ac9-80987fadc6a1`) |
| 받는 쪽 | 독립 리뷰 전용 세션(`orca_session_id:abfe6932-9c4d-46bb-9999-dc759c530188`) — 제품 코드·시험·스크립트·CI 수정 금지(지적만) |
| 대상 | [TASK-053](../../04_implementation/tasks/TASK-053.md) 「S3 결과」, README 「Network output throughput」, CHANGELOG `[Unreleased]` 수치 정정, [TASK-058](../../04_implementation/tasks/TASK-058.md) S2 정정 줄, EV-175, 원자료 `.cowork/05_verification/perf_runs/task053-s3-2026-12-20/`. 함께 들어간 앞선 문서 커밋 `897db39`(main CI 기록)·`d4d0f68`(Pulse 답 — TASK-026·TASK-053) |
| 기준 | 브랜치 `task-053-s3`(main `2e44940`에서). `git diff 2e44940..task-053-s3` — 끝 커밋 `41ac9fa` 뒤 이 요청서 커밋. 코드 변경 없음 |
| 결과물 | 이 폴더에 `REV-108_TASK053_S3_REVIEW.md`(초기 상태 `Open`), 지적 번호는 `RV-430`부터. 형식은 [REV-104](REV-104_TASK053_S2_REVIEW.md)와 같게 |
| 상태 동기화 | 리뷰 세션이 [project_state.md](../../06_evolution/project_state.md)의 코드리뷰 현황에 REV-108을 등록한다. **커밋은 리뷰 문서와 project_state.md만 add 하고, push하지 않는다** |
| 회신 | Orca 메시지로 개발 세션(`6b26e412`)에 종합 판정·P1/P2/P3 수·문서 경로·커밋을 보낸다 |

## 1. 무엇을 보나

1. **수치:** README 표·각주·본문, TASK-053 「S3 결과」, EV-175의 모든 수치가 원자료(sweep JSONL 5개, `h6-confirm.jsonl`, `h6-net-repeats.jsonl`, `stage-*.txt`, `device-writes.txt`)와 맞는가. 특히 H6 세 지표(건/s·B/s·기울기)의 감소율, 창 64 대비 배수(S2 원자료 `perf_runs/task053-s2-2026-12-19/`와 대조), 스레드 CPU.
2. **조건:** 측정이 플래그 없는 TASK-058 기본값으로 돌았는가(JSON `conditions`), README 조건 문장(CPU·커널·장치·`profiling` 켬)이 맞는가.
3. **H6 확정:** MS-013 §2.3·§8.2(RV-244)와 REV-104 RV-421의 확정 조건(P 반복 3 seeds, 포화 3쌍 순서 교차, 세 지표)을 채웠는가. P = 50 선택(k=52를 다시 재지 않음 — 파일 전용 경로는 TASK-058과 무관하다는 판단)이 타당한가.
4. **판정의 정직성:** h6 net k=7.75를 「하한」으로 적은 것, 64 KiB 거절을 「`Capacity`까지만 확인」으로 적은 것, 「2.6배」 정정, NFR-009 내부 목표 미달 기록이 과하거나 모자라지 않은가.
5. **방법:** 스크립트(`run-s3.sh`·`run-s3-supplement.sh`·`h6-confirm.py`)가 기록된 순서대로 돌았는가, C 상한 실수와 보충 측정(C-4096b·E)의 처리가 결과를 왜곡하지 않는가, 장치를 `findmnt`로 찾은 것과 쓰기량 기록.
6. **원자료 공개 범위:** 로컬 경로·개인 정보·비밀·불필요한 크기(2.3 MB)가 없는가.

## 2. 범위 밖

- 제품 코드(변경 없음), TASK-058(REV-105~107 Closed). NFR-009 수락·새 태그 여부는 Human 결정. ACK RPC 겹쳐 보내기(기능 논의 안건).

## 3. 참고

```sh
git diff 2e44940..task-053-s3 --stat
python3 -c "import json;[print(json.loads(l)['cmd'][1:8], json.loads(l)['result']['lossless']) for l in open('.cowork/05_verification/perf_runs/task053-s3-2026-12-20/h6-confirm.jsonl')]"
```

처리량을 다시 돌리지 않아도 된다. 돌린다면 tmpfs에 3 s 이하(`--dir /dev/shm/rev108`, 끝나면 삭제) — `/data/db` 쓰기는 Human 승인 사항이다.
