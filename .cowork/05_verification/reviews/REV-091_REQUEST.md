# REV-091 리뷰 요청 — TASK-051(MS-013 단계 3) S4 마감

| 항목 | 내용 |
|---|---|
| 요청 일자 / 요청자 | 2026-12-04 / lim8603(프로젝트 오너), 작성 AI 개발 세션 |
| 받는 쪽 | 독립 리뷰 전용 세션([세션 프로토콜 §1E](../../01_cowork_protocol/session_protocol.md)) — 제품 코드·시험·스크립트·CI 수정 금지(지적만) |
| 대상 | [TASK-051](../../04_implementation/tasks/TASK-051.md) S4: `examples/config_file.rs`(새)·`examples/config/logger.toml`(새)·`crates/dot-logger/Cargo.toml`(예시 등록), `crates/dot-logger/src/logger/config_file.rs`(rustdoc·doctest만), `scripts/check-feature-matrix.py`(예시 실행 추가), `README.md`(「Option files」 절·feature 표·예시 표), `CHANGELOG.md`. 근거 [EV-158](../verification_evidence.md#ev-158) |
| 기준 | 로컬 main `c2a6b55`과 이 요청서 커밋. `git diff 272083e..HEAD -- examples crates scripts README.md CHANGELOG.md` (`272083e`까지는 REV-089·090으로 Closed) |
| 결과물 | 이 폴더에 `REV-091_TASK051_STAGE3_S4_REVIEW.md`(초기 상태 `Open`), 지적 번호는 `RV-332`부터. 형식은 [REV-090](REV-090_TASK051_STAGE3_S3_REVIEW.md)과 같게 |
| 상태 동기화 | 리뷰 세션이 [project_state.md](../../06_evolution/project_state.md)의 미처리 리뷰·코드리뷰 현황에 REV-091을 등록한다. **커밋은 리뷰 문서와 project_state.md만 add 하고, push하지 않는다** |
| 회신 | Orca 메시지로 개발 세션(`orca_session_id:79852f2d-8557-4d8b-863e-d0d5701b54cf`)에 종합 판정·P1/P2/P3 수·문서 경로·커밋을 보낸다 |

## 1. 무엇을 보나

1. **문서와 계약 일치:** README 「Option files」·CHANGELOG·rustdoc이 [API §25.3](../../03_design_artifacts/interface_contract.md#253-설정-타입옵션-파일-task-051-단계-3)(병합 규칙·값 문법·비밀·오류 순서·feature)과 실제 동작에 맞는가. 빠졌거나 틀린 설명, 과장.
2. **예시 파일:** `logger.toml`이 스키마대로 유효한가(주석 속 네트워크 출력을 켰을 때도), 비밀을 파일에 쓰지 않는 안내, `logs` 사전 생성 안내(REV-090 RV-331).
3. **예시 프로그램:** 인자 없을 때 임시 디렉터리 복사·`logs` 생성·정리, 인자 있을 때 동작, 오류 표시(경로는 앱이 붙이고 라이브러리는 붙이지 않음). Windows·macOS 경로. 실패 때 임시 디렉터리 남김 여부.
4. **CI:** 행렬 스크립트가 예시를 돌리는 위치와 비용, `--locked`, 3 OS.
5. **doctest:** `from_toml_str` 예시가 계약(오류 위치)을 정확히 보이는가.
6. **공개 표면:** 바뀌지 않음(47/60)을 확인.

## 2. 읽을 것

- API §25.3, ADR-018, EV-155~158, REV-089·090.
- 코드: 대상 파일, `tc_015_config_file.rs`·`tc_015_config_accept.rs`(동작 근거).

## 3. 범위 밖

- S2 로더·S3 수락 시험(Closed). 승인된 결정의 재결정 — 의견은 「승인 재검토 의견」으로 분리한다.

## 4. 참고 명령

```sh
cargo run --locked -p dot-logger --features config-file --example config_file
cargo test -p dot-logger --all-features --doc logger::config_file
python3 scripts/check-integration-surface.py
```
