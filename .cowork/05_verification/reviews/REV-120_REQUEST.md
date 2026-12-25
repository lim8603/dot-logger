# REV-120 리뷰 요청 — 기록 하나를 처리하는 비용 줄이기

| 항목 | 내용 |
|---|---|
| 요청 일자 / 요청자 | 2026-12-25 / lim8603(프로젝트 오너), 작성 AI 개발 세션(`orca_session_id:b2c44e74-23d5-47d1-808d-1856136aa7b5`) |
| 받는 쪽 | 독립 리뷰 전용 세션(`orca_session_id:98cdd0cb-a5ef-42f0-aefe-4472b8b43958`) — 제품 코드·시험·스크립트·CI 수정 금지(지적만) |
| 대상 | `storage/retention.rs`·`storage/writer.rs`, `routing/mod.rs`(기록 돌려주기), `completion/mod.rs`, `logger/host.rs`, `adapters/remote/{hub,server,types}.rs`, `vendor/mcap-0.26.0/src/write.rs`와 시험, [EV-189](../verification_evidence.md#ev-189)와 [보고서](../perf_runs/record-cost-2026-12-24/report.md), 인터페이스 계약의 여유 공간·Subscribe 송신 경로 행, CHANGELOG 「Performance」 |
| 기준 | `git diff fbd357d9..feature/record-cost`(이 요청서 커밋까지) |
| 결과물 | 이 폴더에 `REV-120_RECORD_COST_REVIEW.md`, 지적 번호는 `RV-489`부터. 형식은 [REV-119](REV-119_TASK060_S4_DELETER_REVIEW.md)와 같게 |
| 상태 동기화 | 리뷰 문서와 [project_state.md](../../06_evolution/project_state.md)만 커밋, push하지 않는다. 작업 트리의 브랜치를 바꾸지 않는다 |
| 회신 | Orca 메시지로 개발 세션(위 ID)에 종합 판정·P1/P2/P3 수·커밋 |

## 1. 무엇을 보나

1. **데이터 유실:** 여유 공간과 보관 한도를 묶음마다 확인해도 디스크 예약과 `Capacity`·`Io`의 의미, 부분 실패의 `appended`·`written`·`reported`가 전과 같은가. 회전·revision 변경·단독 `append`가 섞일 때 확인을 건너뛰는 순서가 있는가.
2. **스레드 사이 기록 돌려주기:** 한도(`shared_records`, `small_copy_bytes`), 설정 revision guard, 완료 추적, 여러 출력이 나눠 쥔 기록, 종료 drain이 전과 같은가. 어느 쪽이든 상대를 기다리거나 기록이 갇히는 순서가 있는가.
3. **네트워크:** lease 만료를 맨 앞 사본만으로 판단해도 되는가. `discard_generations`의 계수, 이어 붙이기의 메모리 상한(구독당 `5M + 20`), 양보 위치가 맞는가. 기다림이 새로 생기는가.
4. **MCAP:** 파일 바이트가 같은가. `local-changes.patch`가 `src/`를 그대로 재현하는가.
5. **시험의 힘:** 성질이 깨져도 통과할 시험, 느린 CI·macOS·윈도우에서 흔들릴 시험이 있는가.
6. **숫자와 문구:** 보고서 값이 원자료(`runs.jsonl`)와 맞는가. 잰 조건(tmpfs·루프백, 2~5 s, 한 PC)보다 넓게 읽히는 문구가 있는가.

## 2. 이미 아는 것

- SSD에 쓰는 측정은 하지 않았다. macOS·윈도우에서도 아직 돌리지 않았다(리뷰 뒤 브랜치 CI).
- 필요 메모리 골든의 Apple 값은 계산값이다.
- 같은 디스크에 다른 프로그램이 쓴 양은 다음 묶음의 확인에서 보인다(의도한 변경).
- 개발 세션의 서브 에이전트가 교차 검토를 한 번 했고 지적을 처리했다. 독립 리뷰가 아니므로 결론을 넘겨받지 말고 새로 본다.

## 3. 범위 밖

- NFR-009 수락(Human), README 수치 갱신(정식 측정 뒤), 구독당 송신 예약을 늘리는 선택(Human).

빌드·시험을 해도 된다. 할 때는 `flock /tmp/dot-logger-measure.lock`을 잡는다. `/data/db`에는 쓰지 않는다.
