# REV-088 리뷰 요청 — TASK-051(MS-013 단계 3) S1 `LoggerConfig`·병합·`explain()`

| 항목 | 내용 |
|---|---|
| 요청 일자 / 요청자 | 2026-12-03 / lim8603(프로젝트 오너), 작성 AI 개발 세션 |
| 받는 쪽 | 독립 리뷰 전용 세션([세션 프로토콜 §1E](../../01_cowork_protocol/session_protocol.md)) — 제품 코드·시험·스크립트·CI 수정 금지(지적만) |
| 대상 | [TASK-051](../../04_implementation/tasks/TASK-051.md) S1: `crates/dot-logger/src/logger/{config.rs(새),mod.rs,budget.rs,output.rs}`, 시험 `crates/dot-logger/tests/tc_015_config.rs`(새), `tests/api-surface/logger.txt`, `CHANGELOG.md`, `crates/dot-logger/tests/tc_013_facade.rs`(CI 흔들림 수정). 계약 [API §25.3](../../03_design_artifacts/interface_contract.md#253-설정-타입옵션-파일-task-051-단계-3)(S0 r3, REV-087 Closed), 근거 [EV-154](../verification_evidence.md#ev-154) |
| 기준 | **로컬 main 커밋**(이 요청서를 넣은 커밋, 아직 push 안 함). `git diff origin/main..HEAD -- crates tests CHANGELOG.md` |
| 결과물 | 이 폴더에 `REV-088_TASK051_STAGE3_S1_REVIEW.md`(초기 상태 `Open`), 지적 번호는 `RV-321`부터. 형식은 [REV-087](REV-087_TASK051_STAGE3_S0_REVIEW.md)과 같게 |
| 상태 동기화 | 리뷰 세션이 [project_state.md](../../06_evolution/project_state.md)의 미처리 리뷰·코드리뷰 현황에 REV-088을 등록한다. **커밋은 하되 push하지 않는다** |
| 회신 | Orca 메시지로 개발 세션(`orca_session_id:0143f126-e377-47c8-962f-031ae1728d04`)에 종합 판정·P1/P2/P3 수·문서 경로·커밋을 보낸다 |

## 1. 무엇을 보나

1. **계약 일치:** §25.3 「선언과 대입」·「출력 병합」·「출처 키」·오류 순서(RV-318)와 구현이 어긋나는 곳. 특히 `merge()`(`mod.rs`)의 판정 순서와, `resolve()`에서 옮겨 온 기존 검사(`Duplicate`·`Conflict`·선택)가 빠지거나 두 번 되지 않는지.
2. **기존 동작 보존:** 코드만 쓰는 구성에서 바뀐 것이 CHANGELOG 두 항목(`budget()` 필드별 병합, 이름 오류 우선)뿐인가. `channel_with`·`writer_with`를 등록 + 대입으로 나눈 뒤 `start()`·`plan()`·`tracing` 채널·writer, `NoImportantReserve` 경고(`writers[..self.writers.len()]`), H5 기본 경로가 이전과 같은가. `Budget::new()` 대신 `Budget::default()`를 넘긴 경우처럼 병합 기반이 바뀐 경계.
3. **`Budget` 병합:** 「준 필드」 비트(`given`)가 모든 setter에서 서는가, `merge`가 짝 필드(`batching`)·`worker_cpus(&[])`·preset의 `memory_auto`와 어떻게 맞물리는가, 출처(`budget_sources`)와 preset 채움·`Derived` 판정.
4. **출력 교체:** 교체 표시의 유지, 교체된 출력의 출처, `names_valid`의 `#` 규칙이 기존 이름 규칙과 충돌하지 않는지, `Outputs::sources`의 `file#<N>`.
5. **`LoggerConfig`:** 공개 메서드·rustdoc이 계약과 맞는지, `Debug`가 비밀(토큰 값·TLS 바이트)을 내지 않는지(`remote` feature), `Clone` 없음.
6. **공개 표면:** 42 → 45, 스냅샷 diff가 계약 범위만인지. `#[non_exhaustive]`(`PlanSources`·`ValueSource`).
7. **CI 흔들림 수정:** `crates/dot-logger/tests/tc_013_facade.rs`의 `f9_health_is_running_and_tracks_periodic_sync_per_output` — S0 push run `47122013354`의 Windows 1.85.0 실패(EV-154). 한 번 읽은 `since_sync < 500 ms`를 「3 s 안에 그런 표본이 나옴」으로 바꿨다. 보호 대상(쉰 로거의 sync 지속)을 여전히 잡는지, 공허해지지 않았는지.
8. **시험 검출력:** `tc_015_config.rs` 25개가 계약 문장을 직접 단언하는가. EV-154의 돌연변이 5종 외에 살아남을 만한 변경(예: 출처 순서, `Derived` 조건, writer quota 대입 순서, 오류 순서의 한 단계 교환).

## 2. 읽을 것

- API §25.3(S0 r3), ADR-018, MS-013 §5.5, REV-087(지적과 조치), EV-154, CHANGELOG Unreleased.
- 코드: 위 대상 파일과 `crates/dot-logger/src/logger/mod.rs`의 `LoggerBuilder`·`merge`·`resolve`·`sources`·`explain`.

## 3. 범위 밖

- S2 이후(TOML 파일·`ConfigFileError`·비밀 읽기·feature `config-file`, 수락 시험). S2 계약 문장은 S0에서 리뷰했다.
- MS-013·§25.3 승인 결정의 재결정. 의견은 「승인 재검토 의견」으로 분리한다(지적 수에 넣지 않음).

## 4. 참고 명령

```sh
git log --oneline origin/main..HEAD
git diff origin/main..HEAD --stat -- crates tests CHANGELOG.md
cargo test -p dot-logger --all-features --test tc_015_config
cargo test --workspace --all-features
python3 scripts/check-integration-surface.py
```
