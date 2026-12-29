# REV-149 — TASK-070 `sync_ahead` 독립 리뷰

| 항목 | 내용 |
|---|---|
| 일자 / 리뷰어 | 2026-12-29 / Antigravity 독립 리뷰 세션 `8025001a` |
| 요청 | 개발 세션 `e0b99c9d`, Orca 메시지 `msg_65c461618a82`, 재확인 `msg_8530056d5180` |
| 대상 | `feature/task-070-sync-ahead`, `2f05ee80..8b15c942`. 조치 `1cbf2106` |
| 기준 | [TASK-070](../../04_implementation/tasks/TASK-070.md), [계약 §18.4 · §25.3 · §27](../../03_design_artifacts/interface_contract.md), ADR-012 §4 |
| 종합 판정 | 최초 **Conditional**(P1 0 · P2 3 · P3 3) → 1차 재확인 **Pass**(6건 해소, 신규 0건) |
| 상태 | **Closed**(브랜치 CI `52493975810`: Linux · Windows 통과). 다음 번호 REV-150 · RV-643 |

리뷰어가 메시지로 보낸 결과를 개발 세션이 옮겨 적었다. 제품 코드의 결함 지적은 없다. P2 셋은 문서와 측정 노트의 것이다.

## 지적과 조치

| ID | 심각도 | 지적 | 조치 |
|---|---|---|---|
| RV-637 | P2 | 강제 종료 뒤 `.active`가 다섯 개까지 남는다는 복구 안내(CLI README, 사용 설명서)가 `ring` 로거만 말한다 | 둘 다 고침. 같은 문장이 운영서에도 있어 함께 고침 |
| RV-638 | P2 | 측정 노트가 `red.txt`에 없는 실패(「nothing was synced ahead」)를 그 파일의 것처럼 적음 | 스레드를 띄우지 않는 판을 다시 돌려 `red-no-thread.txt`로 남기고 구분해 적음 |
| RV-639 | P2 | 1,000건/s의 사이클을 저하로 보지 않은 까닭을 틀리게 적음. 실제로는 `RARE_LIMITS`가 그 부하의 사이클을 판정에서 뺀다 | 까닭과 가장 좋은 회의 값(+8%)을 고쳐 적음 |
| RV-640 | P3 | 「1 ms 미만에서 25 ms로」가 켠 상태에만 맞다 | 비교 대상을 밝힘 |
| RV-641 | P3 | Linux가 아닌 곳의 `ring`에 맞지 않는 문구 둘, 옛 조건이 남은 주석 하나 | 셋 다 고침 |
| RV-642 | P3 | Linux가 아닌 곳에서 미리 동기화 0건을 단언하지 않음. 회전 · 보존 한도, 설정 파일 병합의 출처, `ring`의 `Health::sync_ahead` 시험이 없음 | 넷 다 더함. `a_full_continuous_output_keeps_the_same_records_when_synced_ahead`(두 경로), `a_ring_reports_sync_ahead_only_when_asked` |

## 확인한 것과 경계

- 리뷰어가 실행: 형식, rustdoc, clippy 세 조합, 관련 시험(`tc_015` 넷, `path_tests` 70개, `disk` · `retention`), API 표면 검사, 측정 원자료의 재계산.
- 정상으로 확인: 끈 상태가 전과 같음, 보존 한도 · `reserve` 부족 · 동기화와 발행의 실패 · 종료와 시한 · panic의 처리가 두 경로에서 맞고 유실을 적게 세는 길이 없음, 설정 병합과 출처.
- 재확인: 새 시험이 시간에 기대지 않고 결함을 잡는 것과, 이 문서가 보낸 내용과 같은 것까지 확인함.
- 리뷰어가 실행하지 않음: 작업 공간 전체 시험, Miri, 측정과 속도 검사의 재실행, Windows · macOS.
