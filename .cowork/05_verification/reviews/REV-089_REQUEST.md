# REV-089 리뷰 요청 — TASK-051(MS-013 단계 3) S2 TOML 옵션 파일

| 항목 | 내용 |
|---|---|
| 요청 일자 / 요청자 | 2026-12-03 작성, 2026-12-04 전달 / lim8603(프로젝트 오너), 작성 AI 개발 세션 |
| 받는 쪽 | 독립 리뷰 전용 세션([세션 프로토콜 §1E](../../01_cowork_protocol/session_protocol.md)) — 제품 코드·시험·스크립트·CI 수정 금지(지적만) |
| 대상 | [TASK-051](../../04_implementation/tasks/TASK-051.md) S2: `crates/dot-logger/src/logger/config_file.rs`(새), `logger/mod.rs`(모듈·재수출), `Cargo.toml`·`crates/dot-logger/Cargo.toml`(feature `config-file`, `toml`)·`Cargo.lock`, 시험 `crates/dot-logger/tests/tc_015_config_file.rs`(새), `scripts/check-feature-matrix.py`·`.github/workflows/ci.yml`(조합 21 → 23), `tests/api-surface/logger.txt`, `CHANGELOG.md`. **추가(2026-12-04):** `b052dae` `Cargo.lock`의 `pin-project-lite` 0.2.17 → 0.2.19(yank 해소, lock만 — Human 「권고대로」). 계약 [API §25.3](../../03_design_artifacts/interface_contract.md#253-설정-타입옵션-파일-task-051-단계-3), 근거 [EV-155](../verification_evidence.md#ev-155) |
| 기준 | **로컬 main 커밋**(이 요청서를 넣은 커밋, 아직 push 안 함). `git diff origin/main..HEAD -- crates tests scripts .github Cargo.toml Cargo.lock CHANGELOG.md` |
| 결과물 | 이 폴더에 `REV-089_TASK051_STAGE3_S2_REVIEW.md`(초기 상태 `Open`), 지적 번호는 `RV-325`부터. 형식은 [REV-088](REV-088_TASK051_STAGE3_S1_REVIEW.md)과 같게 |
| 상태 동기화 | 리뷰 세션이 [project_state.md](../../06_evolution/project_state.md)의 미처리 리뷰·코드리뷰 현황에 REV-089를 등록한다. **커밋은 하되 push하지 않는다** |
| 회신 | Orca 메시지로 개발 세션(`orca_session_id:79852f2d-8557-4d8b-863e-d0d5701b54cf`, 2026-12-04 #001)에 종합 판정·P1/P2/P3 수·문서 경로·커밋을 보낸다 |

## 1. 무엇을 보나

1. **계약 일치(§25.3 「TOML 스키마」·「값 문법」·「비밀」·오류 13종·위치):** 키마다 필수·기본·짝·코드 대응, 개수 상한, 크기·시간 문법과 범위, `Type`/`InvalidValue` 구분, 위치(줄·문자 열, CRLF, UTF-8 아님). 빠진 키나 계약과 다른 해석.
2. **설계 변경 하나:** S0 계약은 `serde` derive를 전제했지만 S2는 `toml`의 `parse` 기능만 켜고 위치가 붙은 파싱 트리(`DeTable`)를 직접 걷는다(§25.3 의존성 표에 기록). 의존성·MSRV·lock 변화(새 crate 6개, `toml_writer`는 lock에만)가 적절한가.
3. **순서 보장:** 읽기(1 MiB) → 파싱 → 스키마 전체 → 비밀 읽기. 스키마 오류나 `Unsupported`가 있는 문서에서 환경 변수·비밀 파일을 읽는 경로가 없는가. 한 표 안에서 금지 키가 모르는 키보다 먼저, 버전 검사가 다른 키보다 먼저인가. 문서 순서(키를 span 순으로 정렬)의 첫 오류.
4. **비밀:** 금지 키 검사 위치(출력 표·토큰 항목만, 사용자 이름은 제외), 토큰 파일 259바이트 읽기·258 초과 거절·끝 개행 하나, TLS 64 KiB, 환경 변수, 중복 토큰, 오류 분류. 비밀이나 경로·변수 이름이 `ConfigFileError`의 `Display`·`Debug`·`source()`, `LoggerConfig` `Debug`로 새는 경로.
5. **자원:** 1 MiB 상한 아래 큰 배열·긴 문자열의 처리 비용, `entries()` 정렬, 경로 결합, `from_toml_path`의 base(`parent`가 빈 경우 `.`).
6. **feature 경계:** `config-file`만 켠 빌드(`remote` 없음)의 `Unsupported`·사용하지 않는 코드, 행렬 스크립트 변경(조합 23개, 외부 소비자에 `toml` 금지).
7. **공개 표면:** 45 → 47(`ConfigFileError`·`ConfigFileErrorKind`, `LoggerConfig::from_toml_path`·`from_toml_str`). `#[non_exhaustive]`, 공개 필드.
8. **yank 해소(`b052dae`):** lock 한 항목만 바뀌었는지, `cargo audit` 허용 경고가 `paste` 하나만 남는지.
9. **시험 검출력:** `tc_015_config_file.rs` 23개(remote 없는 빌드 20개). EV-155 돌연변이 6종 외에 살아남을 만한 변경.

## 2. 읽을 것

- API §25.3(S0 r3 + S1·S2 상태), ADR-018, REV-087(스키마·비밀 지적과 조치), EV-155, CHANGELOG Unreleased.
- 코드: 위 대상 파일, `crates/dot-logger/src/adapters/remote/types.rs`(`AccessToken`·`TlsIdentity`·`ServerConfig`·`RemoteLimits`), `logger/config.rs`.

## 3. 범위 밖

- S3 수락 시험(같은 바이너리 + 파일 3개, feature 조합 실행)과 S4 문서(README·예시 파일).
- 승인된 결정의 재결정. 의견은 「승인 재검토 의견」으로 분리한다.

## 4. 참고 명령

```sh
git log --oneline origin/main..HEAD
cargo test -p dot-logger --all-features --test tc_015_config_file
cargo test -p dot-logger --no-default-features --features config-file --test tc_015_config_file
cargo tree -p dot-logger --features config-file -e normal
python3 scripts/check-integration-surface.py
```
