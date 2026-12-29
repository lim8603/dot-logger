# REV-125 — TASK-063 CLI `recover` 결과 「복구됨」(종료 코드 5) 독립 리뷰

| 항목 | 내용 |
|---|---|
| 일자 / 리뷰어 | 2026-12-25 / Gemini Neon (High) (독립 리뷰 전용 세션 `7953b2f3`, `orca_session_id:7953b2f3-4ad9-4d88-a152-e04cefda4b85`) |
| 요청 | 개발 세션 `90d9eaed`의 메시지(요청서 파일 없음) |
| 대상 | 작업 트리 `/data/build/wt-recover`, 브랜치 `feature/recover-result`, `git diff ee0fe33b..5a970527` 및 1차 재확인 `2af68bd2..f98cf150` ([TASK-063.md](../../04_implementation/tasks/TASK-063.md), [commands.rs](../../../crates/dot-logger-cli/src/commands.rs), [output.rs](../../../crates/dot-logger-cli/src/output.rs), [cli.rs](../../../crates/dot-logger-cli/tests/cli.rs), [CLI README](../../../crates/dot-logger-cli/README.md), [CHANGELOG.md](../../../CHANGELOG.md), [README.md](../../../README.md), [user_manual.md](../../07_delivery/user_manual.md), [ui_spec.md](../../03_design_artifacts/ui_spec.md), [runs.jsonl](../perf_runs/task063-recover-2026-12-25/runs.jsonl)) |
| 종합 판정 | 최초 Conditional (P1 0, P2 3, P3 2) → **1차 재확인 Pass** (`2af68bd2..f98cf150`, 잔여 · 신규 0건) |
| 상태 | **Closed** (2026-12-25, 1차 재확인 Pass. 브랜치 CI 및 `develop` 반영 시 `project_state.md` 동기화 대기). 브랜치 CI 19/19, 2026-12-26 Human 머지 확인 |

## 1. 요약정리

**`DataEnd` → `complete`(0), `EndOfInput` 또는 chunk ≥ 1 손상/절단 → `recovered`(5), chunk 0 손상 → `nothing_recovered`(`invalid_data`, 4) 및 뒤 파일 계속 복구의 기본 흐름과 예산 차감 로직은 잘 설계됐고 `dot-logger-cli` 전 시험(52 Pass)이 통과한다.** 실제 강제 종료 12회 원자료(`runs.jsonl`, 총 16행)도 모두 종료 코드 5 · 빈칸 0으로 서술과 일치한다.

다만 머지 전에 고쳐야 할 점이 **5건(P2 3, P3 2)** 확인됐다.

1. **분류·경계 결함(`RV-531`, P2):** 0바이트 `.active` 파일이나 magic/MCAP Header가 손상된 파일은 `recover_segment`가 `Err(RecoveryError)`를 돌려주므로 `nothing_recovered`로 뒤 파일을 계속 복구하지 못하고 `result: "failed"` + `io_or_transport`(4)로 즉시 멈춘다. 또한 여러 파일 중 `nothing_recovered`가 여럿일 때 `unusable = Some(...)`이 앞 실패(`UnsupportedCompression`, 2)를 뒤 실패(`Corrupt`, 4)로 덮어쓰며, 문서에는 `UnsupportedCompression` 시 종료 코드 2가 적혀 있지 않다.
2. **시험 검출력 공백(`RV-532`, P2):** 임시 복제본에서 10개 변형을 돌려 확인한 결과 **6개가 살아남았다**(`"stopped"` 라벨, `"failed"` 라벨, `UnsupportedCompression` 분기, `unusable` vs `recovered` 우선순위, chunk 0개 `EndOfInput`, 다중 파일 `read_bytes` 차감).
3. **문서 누락(`RV-533`, P2):** 같은 [user_manual.md](../../07_delivery/user_manual.md#L207)의 CLI 공통 종료 코드 요약과 [ui_spec.md](../../03_design_artifacts/ui_spec.md#L35)에 종료 코드 5가 빠졌고, [cli.rs:1755-1756](../../../crates/dot-logger-cli/tests/cli.rs#L1755-L1756) 주석에 옛 동작(exit 3)이 남아 있다.
4. **세부 보완(`RV-534`·`RV-535`, P3):** `CHANGELOG.md`의 `recovered_files` 지시어 모호성 및 `CLI README`의 `recovered_files` 누락, `commands.rs:731-741`의 `Cancelled`/`Failed` 방어 분기가 `Failure::Limit`으로 매핑되는 문제.

| 요청 검토 항목 | 판정과 근거 |
|---|---|
| (1) 복구 결과 오분류 여부 | 기본 6종(`DataEnd`, `EndOfInput`, `Truncated`, `InvalidRecord`, `Checksum`, 첫 chunk 전 절단)은 맞다. `storage/recovery.rs:473-478`이 등록 미완료 `DataEnd`/`EndOfInput`을 `InvalidRecord`로 바꾸므로 불완전 등록이 `complete`/`recovered`로 새지 않는다. 다만 **헤더 전 절단(0바이트)/magic 손상은 `failed`/`io_or_transport`로 즉시 중단**되고, `nothing_recovered` 다중 실패가 덮어쓰인다(`RV-531`) |
| (2) 한도 · 취소 · IO 오류 중단 및 코드 | `Limit`은 `stopped` + exit 3 중단, `Cancelled`/`Deadline`은 루프 진입 전·`recover_segment` 내부에서 각각 3 중단, `max_records == 0 && max_loss_reports > 0`은 `WriterConfig::reservation`(`writer.rs:222`)과 정합한다. 단 `commands.rs:731-741` 방어 분기가 `Cancelled`/`Failed`를 `Limit`으로 묶는다(`RV-535`) |
| (3) 다중 파일 예산 계산 | `commands.rs:581-590`에서 `report.loss_reports` · `report.source_bytes` · `report.records`를 모두 `checked_sub`로 차감하고 다음 `recover_one`에 전달해 로직은 맞다. 단, 앞 파일이 `recovered`로 끝난 뒤 뒤 파일이 `read_bytes`/`max_records`/`max_loss_reports` 한도에 걸리는 **시험이 없다**(`RV-532`, `M9 SURVIVED`) |
| (4) 종료 코드 문서 정합 | `CLI README` 종료 코드 표 · `CHANGELOG.md` · `README.md` · `user_manual.md:280` 반영됨. 그러나 `user_manual.md:207` · `ui_spec.md:35` · `cli.rs:1755-1756` 누락, `CLI README` `nothing_recovered`의 `unsupported (2)` 및 `recovered_files` 누락(`RV-531`·`RV-533`·`RV-534`) |
| (5) 시험 검출력(변형 확인) | 임시 사본 10개 변형 중 4개만 잡히고 **6개 생존**(`RV-532`) |

### 검증 경계 (확인한 것 vs 확인하지 않은 것)

- **직접 실행 확인**(작업 트리 `/data/build/wt-recover`, `flock /tmp/dot-logger-measure.lock`, 독립 `CARGO_TARGET_DIR=/data/build/target-rev125`, Linux x86-64, Rust 1.96.0):
  - `cargo +1.96.0 fmt --check` — 통과
  - `cargo +1.96.0 clippy -p dot-logger-cli --all-targets --all-features -- -D warnings` — 경고 0
  - `cargo +1.96.0 test -p dot-logger-cli --all-features` — **52 Pass, 0 failed, 0 ignored**(단위 2, `check_host` 5, `cli` 41, `operations_host` 1, `routed_check_host` 3)
  - 임시 사본(`/data/build/rev125-mut`, `git archive HEAD`, 실행 후 삭제)에서 변형 10개 실행(`cargo +1.96.0 test -p dot-logger-cli --test cli`) — 4개 CAUGHT, 6개 SURVIVED
  - 정적 대조: `ee0fe33b..5a970527` 전체 diff, `commands.rs`, `output.rs`, `main.rs`, `storage/recovery.rs`, `storage/writer.rs`, `runs.jsonl`(16행: 강제 종료 12회 + 손상 비교 4행 모두 exit 5 · gaps 0), `user_manual.md`, `operation_guide.md`, `ui_spec.md`
- **확인하지 않은 것(미실행):** Rust 1.85.0 빌드·시험, 전체 워크스페이스 시험, macOS · Windows 실행, 실제 `SIGKILL` 재실행, 브랜치 CI. (`project_state.md`는 요청 제약에 따라 수정하지 않음.)

## 2. 파일 변경표

| 구분 | 파일 | 내용 |
|---|---|---|
| 생성 | 이 리뷰 문서 | REV-125 판정과 근거(`wt-recover` 브랜치에 단독 커밋) |
| 검토 | [commands.rs](../../../crates/dot-logger-cli/src/commands.rs), [output.rs](../../../crates/dot-logger-cli/src/output.rs), [cli.rs](../../../crates/dot-logger-cli/tests/cli.rs) | `recover` 분류·다중 파일 진행·종료 코드 5·시험 |
| 검토 | [CLI README](../../../crates/dot-logger-cli/README.md), [CHANGELOG.md](../../../CHANGELOG.md), [README.md](../../../README.md), [user_manual.md](../../07_delivery/user_manual.md), [TASK-063.md](../../04_implementation/tasks/TASK-063.md), [runs.jsonl](../perf_runs/task063-recover-2026-12-25/runs.jsonl) | 공개 · 작업 문서 및 강제 종료 원자료 |
| 검토 | [recovery.rs](../../../crates/dot-logger/src/storage/recovery.rs), [writer.rs](../../../crates/dot-logger/src/storage/writer.rs), [ui_spec.md](../../03_design_artifacts/ui_spec.md), [operation_guide.md](../../07_delivery/operation_guide.md) | 라이브러리 계약 및 타 문서 누락 대조 |

## 3. 클래스(타입) 변경표

| 소속 파일 | 타입·함수 | 변경 내용 |
|---|---|---|
| `crates/dot-logger-cli/src/output.rs` | `RECOVERED`, `RECOVERED_CODE`, `Output::finish` | `outcome == "recovered"` 시 `summary`에 `exit_code: 5` 기록 및 종료 코드 5 반환 |
| `crates/dot-logger-cli/src/commands.rs` | `Recovered`, `recovered`, `unusable_source`, `recover`, `recover_one` | 행 `result`(`complete`/`recovered`/`nothing_recovered`/`stopped`/`failed`) 추가, `recovered`/`nothing_recovered` 뒤 다음 소스 계속 복구, `summary`에 `recovered_files` 추가 |

## 4. 리뷰 포인트

| ID | 중요도 | 위치·계약 | 문제 | 처리 제안 | 처리담당 판정 | 상태 |
|---|---|---|---|---|---|---|
| RV-531 | P2 | [commands.rs:593-597, 719-728](../../../crates/dot-logger-cli/src/commands.rs#L593-L597), [CLI README:170-177](../../../crates/dot-logger-cli/README.md#L170-L177) | (1) 0바이트 `.active` 파일이나 magic/MCAP Header 손상 파일은 `recover_segment`가 `Err(RecoveryError)`를 돌려줘 `result: "failed"` + `io_or_transport`(4)로 즉시 멈춰 뒤 파일을 복구하지 않는다. (2) 여러 `nothing_recovered` 파일에서 `unusable = Some(...)`이 앞 실패(`UnsupportedCompression`, 2)를 뒤 실패(`Corrupt`, 4)로 덮어쓰며, 문서 표에 `unsupported`(2)가 빠져 있다 | (1) 헤더 전 절단/손상의 동작 경계를 정해(계속 진행으로 바꿀지, `failed`로 멈춘다고 문서에 명시할지) 코드와 문서를 맞춘다. (2) `unusable` 우선순위를 고정하고(예: 첫 실패 유지 또는 명시적 우선순위) 문서 표에 `UnsupportedCompression` 시 `unsupported`(2)를 적는다 | 수용 | Resolved |
| RV-532 | P2 | [cli.rs:2560-2642](../../../crates/dot-logger-cli/tests/cli.rs#L2560-L2642), [commands.rs:584, 599-627, 724, 736](../../../crates/dot-logger-cli/src/commands.rs#L584) | 임시 복제본 변형 시험 10개 중 6개가 살아남았다: `stopped` 라벨(`M1`), `failed` 라벨(`M2`), `UnsupportedCompression` 분기(`M3`), `unusable` vs `recovered` 우선순위(`M4`), chunk 0개 `EndOfInput`(`M5`), 다중 파일 `read_bytes` 차감(`M9`) | 위 6개 변형이 모두 실패하도록 시험 케이스와 단언을 추가한다(아래 상세) | 수용 | Resolved |
| RV-533 | P2 | [user_manual.md:207](../../07_delivery/user_manual.md#L207), [ui_spec.md:35](../../03_design_artifacts/ui_spec.md#L35), [cli.rs:1755-1756](../../../crates/dot-logger-cli/tests/cli.rs#L1755-L1756) | `user_manual.md:207`의 CLI 공통 종료 코드 요약과 `ui_spec.md:35`에 종료 코드 5(및 4의 잘못된 데이터)가 빠졌다. `cli.rs:1755-1756` 주석에 옛 동작(exit 3)이 남아 있다 | 세 곳을 현재 종료 코드 표와 동작에 맞게 갱신한다 | 수용 | Resolved |
| RV-534 | P3 | [CHANGELOG.md:16-17](../../../CHANGELOG.md#L16-L17), [CLI README:167-188](../../../crates/dot-logger-cli/README.md#L167-L188) | `CHANGELOG.md:16-17`의 *"Every source's row has a `result`, and the summary counts them in `recovered_files`"*가 `recovered_files`를 전체 파일 수로 읽히게 한다. `CLI README`에도 `summary.recovered_files` 설명이 없다 | `CHANGELOG.md`에서 `recovered_files`가 `result == "recovered"`인 파일 수(전체는 `files`)임을 분명히 하고, `CLI README`에도 한 줄 적는다 | 수용 | Resolved |
| RV-535 | P3 | [commands.rs:731-741](../../../crates/dot-logger-cli/src/commands.rs#L731-L741) | `limited` 방어 분기가 `RecoveryStop::Cancelled` · `Failed`도 `Failure::Limit`(exit 3)으로 매핑한다. 현재 `Ok` 경로에선 미도달이나 향후 라이브러리 변경 시 취소/실패를 한도로 오분류한다 | `RecoveryStop::Limit`만 `Failure::Limit`으로, `Cancelled` → `Failure::Cancelled`, `Failed` → `Failure::Io`로 분리한다 | 수용 | Resolved |

## 5. 상세

### RV-531 — 헤더 이전 절단/손상의 즉시 중단 경계와 `nothing_recovered` 다중 실패 덮어쓰기

**[리뷰어]**

1. `crates/dot-logger/src/storage/recovery.rs:256-282`는 파일이 8바이트 미만이면 `StorageError::Io(UnexpectedEof)`, magic 불일치나 MCAP Header 절단/프로필 불일치면 `StorageError::CorruptData`를 반환하고, `recover_at`이 이를 `Err(RecoveryError { report: { stop: Failed } })`로 감싼다. 그러면 `commands.rs:719-728`은 `result: "failed"`를 출력하고 `Failure::Io`(`io_or_transport`, 4)로 **즉시 작업을 중단**한다.
   - 실제 크래시에서 파일 회전 직후 생성된 0바이트 `.active` 파일이 앞 순서에 있거나 앞 파일의 첫 바이트가 깨진 경우, 뒤의 온전한 `.active` 파일들이 복구되지 않는다.
   - 반면 헤더 뒤에 잘린 파일은 `nothing_recovered` + `invalid_data`(4)로 뒤 파일을 계속 복구한다.
   - 기존 시험 `cli.rs:1786`(`bytes[0] = 0` → `io_or_transport`, `published: false`, `stop: "Failed"`)이 이 동작을 고정하고 있으므로, ① 헤더 전 손상/0바이트 파일도 `nothing_recovered`로 뒤를 이어 갈지, ② 기존처럼 `failed`로 멈추는 경계를 유지한다면 `CLI README:175-177`의 `nothing_recovered`/`failed` 설명에 *"MCAP 헤더가 없거나 깨진 파일은 `failed`로 여기서 멈춘다"*를 명시해야 한다.
2. `commands.rs:596`: `Recovered::Nothing => unusable = Some(unusable_source(&report))`은 뒤의 `Nothing` 파일이 앞의 `unusable`을 덮어쓴다. 첫 파일이 `UnsupportedCompression`(exit 2)이고 둘째 파일이 `Truncated`(exit 4)이면 exit 4가 되고, 반대 순서면 exit 2가 된다. 또한 `CLI README:175` · `TASK-063.md:21` · `CHANGELOG.md:18` · `user_manual.md:280` 모두 `nothing_recovered`의 전체 outcome을 `invalid_data`(4) 하나만 적어 실제 코드(`unusable_source` → `unsupported`, 2)와 어긋난다.

**[처리담당]** 수용. 빈 파일과 앞부분이 깨진 파일도 `nothing_recovered`로 두고 뒤를 계속한다(`unreadable`: 살린 chunk 0개이고 원인이 `CorruptData`이거나 `UnexpectedEof`). 기존 시험의 `io_or_transport`는 `invalid_data`로 바꿨다. 여러 파일이면 처음 나온 이유가 남고, `unsupported`(2)를 문서에 적었다.

### RV-532 — 변형 시험 10개 중 6개 생존

**[리뷰어]** 임시 사본(`/data/build/rev125-mut`)에서 `cargo +1.96.0 test -p dot-logger-cli --test cli`로 10개 변형을 돌린 결과다.

| 변형 | 대상 위치 | 결과 | 이유 |
|---|---|---|---|
| `M1_stopped_label` | `commands.rs:736` `"stopped"` → `"recovered"` | **SURVIVED** | `Limit` 중단 시 `result == "stopped"` 단언 없음 |
| `M2_failed_label` | `commands.rs:724` `"failed"` → `"complete"` | **SURVIVED** | `broken.mcap` 시험이 `result == "failed"` 미단언 |
| `M3_unsupported_compression` | `commands.rs:624` `Unsupported` → `Corrupt` | **SURVIVED** | 압축 chunk 복구 시험 없음 |
| `M4_unusable_after_recovered` | `commands.rs:599-605` `recovered_files > 0`을 `unusable` 앞으로 | **SURVIVED** | `nothing_recovered` + `recovered` 조합 시험 없음 |
| `M5_end_of_input_empty` | `commands.rs:618` `EndOfInput => Prefix` 삭제 | **SURVIVED** | `"boundary"`가 chunk 1개라 `_ if chunks > 0`에 가려짐 |
| `M6_data_end_as_prefix` | `commands.rs:617` `DataEnd` → `Prefix` | CAUGHT | — |
| `M7_chunks_gt0_as_nothing` | `commands.rs:619` `chunks > 0` → `Nothing` | CAUGHT | — |
| `M8_no_stop_on_limited` | `commands.rs:739` `if limited` 무력화 | CAUGHT | — |
| `M9_read_bytes_no_sub` | `commands.rs:584` `source_bytes` 차감 제거 | **SURVIVED** | 다중 파일에서 누적 `read_bytes` 한도 시험 없음 |
| `M10_no_exit_code_field_5` | `output.rs:175` `exit_code: 5` 생략 | CAUGHT | — |

특히 `M4`(살린 것 없는 파일과 끊긴 파일이 함께 있을 때 exit 4가 아닌 5로 내려앉는 결함), `M5`(chunk 0개 `EndOfInput` 전용 분기), `M9`(다중 파일 `read_bytes` 예산 누적)는 이번 변경의 핵심 규칙이므로 시험으로 직접 잠가야 한다.

**[처리담당]** 수용. M1~M5를 시험으로 잠갔다(`stopped`, `failed`, 압축 chunk, 살린 것 없는 파일 + 끊긴 파일, chunk 없이 경계에서 끝난 파일). M9는 같은 동작이다: 작업을 시작하기 전에 모든 원본 길이의 합을 `read_bytes`와 비교하므로 뒤의 차감은 파일이 그 사이 커진 경우만 막는다.

### RV-533 — 종료 코드 5 문서 누락 및 옛 주석 잔존

**[리뷰어]**

- [user_manual.md:207](../../07_delivery/user_manual.md#L207): *"종료 코드는 0(완료), 2(입력·설정·권한·미지원), 3(부분 결과·취소·기한·한도·알 수 없는 ACK), 4(IO·전송·잘못된 응답)다."* — 같은 파일 280줄의 종료 코드 5(`recovered`) · 4(`invalid_data`)와 어긋난다.
- [ui_spec.md:35](../../03_design_artifacts/ui_spec.md#L35): *"종료 코드는 0 성공, 2 입력/설정 오류, 3 부분 완료/기한 초과, 4 통신/IO 실패다."* — 종료 코드 5 누락.
- [cli.rs:1755-1756](../../../crates/dot-logger-cli/tests/cli.rs#L1755-L1756): *"a truncated source recovers its verified prefix but is partial (exit 3)."* — 1806줄이 `invalid_data`(4)로 바뀌었는데 주석이 옛 동작 그대로 남아 있다.

**[처리담당]** 수용. 세 곳을 고쳤다.

### RV-534 — `CHANGELOG.md`의 `recovered_files` 표현 및 `CLI README` 요약 필드

**[리뷰어]** `CHANGELOG.md:16-17`은 *"Every source's row has a `result`, and the summary counts them in `recovered_files`"*로, 대명사 `them`이 `Every source's row`를 가리키는 것처럼 읽힌다. 실제로는 `summary.files`가 전체 소스 수이고 `summary.recovered_files`가 `result == "recovered"`인 소스 수다. `CLI README`의 `Recovery` 절에도 `summary.recovered_files`의 의미를 한 줄 덧붙이면 스크립트 작성자가 혼동하지 않는다.

**[처리담당]** 수용. CHANGELOG 문장을 고치고 CLI README에 `files`와 `recovered_files`를 적었다.

### RV-535 — `commands.rs:731-741` 방어 분기의 오분류

**[리뷰어]** `commands.rs:731-741`은 `RecoveryStop::Limit | RecoveryStop::Cancelled | RecoveryStop::Failed`를 모두 `limited`로 묶어 `result: "stopped"`와 `Err(Failure::Limit)`을 반환한다. 현재 `recover_segment`는 `Cancelled`/`Failed`를 `Err`로만 돌려주어 도달하지 않지만, 방어 코드로서 `Cancelled`는 `Failure::Cancelled`, `Failed`는 `Failure::Io`로 매핑하는 편이 안전하다.

**[처리담당]** 수용. `Cancelled`는 `Cancelled`, `Failed`는 `Io`로 나눴다.

## 6. 다음 액션

1. `RV-531` ~ `RV-535`를 `wt-recover`(`feature/recover-result`)에서 조치한다.
2. 조치 후 고친 커밋 범위로 1차 재확인을 요청한다.

## 7. 1차 재확인 (2026-12-25, `2af68bd2..f98cf150`)

**Pass (Resolved).** `RV-531` ~ `RV-535` 5건이 모두 해소됐고, 잔여 · 신규 지적은 0건이다.

| 지적 | 확인 결과 |
|---|---|
| RV-531 | `unreadable()`로 빈 파일(0바이트, `UnexpectedEof`)과 앞부분/헤더 손상(`CorruptData`)도 `chunks == 0`일 때 `nothing_recovered`(`published: false`, `file_synced: false`)로 보고하고 뒤 소스를 계속 복구한다. `unusable = unusable.or(Some(unusable_source(&report)))`로 첫 실패 이유가 유지되며, `CLI README` · `TASK-063` · `user_manual.md` · `CHANGELOG.md`에 빈/헤더 손상 파일과 `unsupported`(2)가 일치하게 반영됐다 |
| RV-532 | 임시 사본(`/data/build/rev125-mut2`, 실행 후 삭제)에서 이전 생존 변형 5개(`M1_stopped_label`, `M2_failed_label`, `M3_unsupported_compression`, `M4_unusable_after_recovered`, `M5_end_of_input_empty`)와 새 규칙 변형 3개(`N1_unusable_overwrite`, `N2_unreadable_corrupt`, `N3_unreadable_eof`) **총 8개 모두 `CAUGHT`** 확인. `M9`(`read_bytes` 차감)는 `commands.rs:515-525`의 작업 시작 전 총합 사전 검사를 직접 확인해 동등 판단에 동의 |
| RV-533 | `user_manual.md:207`, `ui_spec.md:35`, `cli.rs:1755-1756` 모두 종료 코드 5 및 현재 동작과 일치 확인 |
| RV-534 | `CHANGELOG.md:16-17` 및 `CLI README:179-182`에 `files`와 `recovered_files`의 의미가 분명히 적힘 확인 |
| RV-535 | `commands.rs:738-743`에서 `RecoveryStop::Limit` → `Failure::Limit`, `Cancelled` → `Failure::Cancelled`, `Failed if published` → `Failure::Io`로 분리 확인 |

### `unreadable()` 출력 쪽 오류 오분류 여부 감사

**출력 쪽 오류를 원본 탓(`nothing_recovered`)으로 잘못 보는 경우는 없다.** `crates/dot-logger/src/storage/` 전체를 전수 검색해 확인했다.

- `StorageError::CorruptData`는 원본 메타데이터·헤더·chunk 파싱(`codec.rs`, `writer.rs::recovery_chunk_fits`, `recovery.rs`, `read.rs`)에서만 반환되며 출력 쓰기·동기화 경로에서는 반환되지 않는다.
- `ErrorKind::UnexpectedEof`를 낼 수 있는 `read_exact` 호출은 `recovery.rs:280, 520, 537`의 원본 `source` 읽기 세 곳뿐이다. 출력 `File` 쓰기·`seek`·`sync_all` 오류(`StorageFull`/`ENOSPC`, `PermissionDenied`, `WriteZero`, `EIO` 등)는 `UnexpectedEof`가 아니므로 `unreadable()`이 `false`를 반환하고 기존대로 `result: "failed"` + `Failure::Io`로 즉시 중단된다.
- 원본이 복구 도중 외부에서 잘려 `chunks > 0` 상태에서 `UnexpectedEof`가 나더라도 `error.report.chunks == 0` 조건으로 걸러져 `failed` + `Failure::Io`로 중단된다.

### 검증 경계 (1차 재확인)

- **직접 실행 확인**(`/data/build/wt-recover`, `flock /tmp/dot-logger-measure.lock`, `CARGO_TARGET_DIR=/data/build/target-rev125`, Linux x86-64, Rust 1.96.0):
  - `cargo +1.96.0 fmt --check` — 통과
  - `cargo +1.96.0 clippy -p dot-logger-cli --all-targets --all-features -- -D warnings` — 경고 0
  - `cargo +1.96.0 test -p dot-logger-cli --all-features` — **53 Pass, 0 failed, 0 ignored**(단위 2, `check_host` 5, `cli` 42, `operations_host` 1, `routed_check_host` 3)
  - 임시 사본 8개 변형(`M1`~`M5`, `N1`~`N3`) 실행 — **8/8 CAUGHT**
  - `storage/` 전체 `CorruptData`·`UnexpectedEof`·`read_exact` 전수 감사 및 `2af68bd2..f98cf150` 전체 diff 대조
- **확인하지 않은 것(미실행):** Rust 1.85.0 빌드·시험, 전체 워크스페이스 시험, macOS · Windows 실행, 브랜치 CI. (`project_state.md`는 요청 제약에 따라 미수정.)
