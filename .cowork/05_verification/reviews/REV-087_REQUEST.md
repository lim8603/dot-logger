# REV-087 리뷰 요청 — TASK-051(MS-013 단계 3) S0 의존성 확인·API §25.3 계약 초안

| 항목 | 내용 |
|---|---|
| 요청 일자 / 요청자 | 2026-12-03 / lim8603(프로젝트 오너), 작성 AI 개발 세션 |
| 받는 쪽 | 독립 리뷰 전용 세션([세션 프로토콜 §1E](../../01_cowork_protocol/session_protocol.md)) — 제품 코드·시험·스크립트·CI·계약 문서 수정 금지(지적만) |
| 대상 | [TASK-051](../../04_implementation/tasks/TASK-051.md) S0: [API §25.3](../../03_design_artifacts/interface_contract.md#253-설정-타입옵션-파일-task-051-단계-3)(설정 타입·옵션 파일 계약 초안), [tech_stack](../../03_design_artifacts/tech_stack.md) 「옵션 파일」 행. 제품 코드 변경 없음 |
| 기준 | **로컬 main 커밋**(이 요청서를 넣은 커밋, 아직 push 안 함). 2026-12-03 Human 규칙: 단계(S) 끝 독립 리뷰 → 지적 모두 처리·재확인 Pass → 그 단계를 한 번에 push([coding_convention](../../04_implementation/coding_convention.md) 「push와 CI」). `git log origin/main..HEAD`로 범위를 본다 |
| 결과물 | 이 폴더에 `REV-087_TASK051_STAGE3_S0_REVIEW.md`(초기 상태 `Open`), 지적 번호는 `RV-309`부터. 형식은 [REV-086](REV-086_TASK050_STAGE2_REVIEW.md)과 같게 |
| 상태 동기화 | 리뷰 세션이 [project_state.md](../../06_evolution/project_state.md)의 미처리 리뷰·코드리뷰 현황에 REV-087을 등록한다. **커밋은 하되 push하지 않는다** |
| 회신 | Orca 메시지로 개발 세션(`orca_session_id:0143f126-e377-47c8-962f-031ae1728d04`)에 종합 판정·P1/P2/P3 수·문서 경로·커밋을 보낸다 |

## 1. 무엇을 보나

1. **의존성 판단(§25.3 「의존성 확인」):** `toml` 1.2.3 `default-features = false`(`std`·`serde`·`parse`)가 FR-020·ADR-018에 충분한가. MSRV 1.85·라이선스·audit 확인 방법과 결과가 맞는가. 기본 재귀 상한과 1 MiB 읽기 상한으로 악성 입력(깊은 중첩·큰 배열·긴 문자열)이 막히는가. 원하면 같은 시험 crate를 직접 만들어 확인한다.
2. **승인된 설계와의 일치:** §25.3이 MS-013 §5.5·§6, ADR-018 결정 1~6, §8.1 FR-020 행과 어긋나는 곳. 특히 병합표(출력 전체 교체, 교체 + 숫자 index 거절, 자동 이름, 채널·writer 병합, 오류 순서)와 「파일에만 있는 토픽·writer는 시작 거절」.
3. **공개 표면:** 새 항목 5개(`LoggerConfig`·`PlanSources`·`ValueSource`·`ConfigFileError`·`ConfigFileErrorKind`)와 기존 타입 재사용(`Budget`·`Retention`·`EventWindow`·`NetworkOutput`·`ChannelOptions`·`WriterQuota`)이 계약을 다 표현하는가. 기존 `Budget` 등에 필드별 병합을 위한 「설정됨」 표시를 넣는 일이 공개 의미를 바꾸는가. `#[non_exhaustive]` 지정이 Q7 기준과 맞는가.
4. **TOML 스키마 v1:** 키 이름·단위 문법·필수/선택이 코드 타입과 1:1로 대응하는가(`Budget`·`Retention`·`EventWindow`·`ServerConfig`·`RemoteLimits`·`WriterQuota`·`Level`·`Requirement`). 빠진 값, 표현할 수 없는 조합, 두 가지로 해석되는 값.
5. **비밀과 오류 노출(FR-020 「오류에 원문·값 미노출」):** 비밀 키 목록, `env`·`path` 토큰, TLS 파일 읽기 시점, `Debug`·`Display`·`source()`. 비밀이나 경로가 오류·`Debug`·`PlanSources`로 새는 경로가 있는가. `ConfigFileErrorKind::Io(ErrorKind)`가 정보를 너무 많이 혹은 적게 주는가.
6. **Human 결정 항목 1~4(§25.3 표):** 권고가 타당한가. 결정은 Human이 한다. 의견은 「결정 항목 의견」으로 분리하고 지적 수에 넣지 않는다.
7. **시험 계획:** S1~S3 시험 목록이 계약 문장을 모두 직접 단언하는가. 빠진 경우(예: `config()` 두 번 사이 코드 선언, 교체 뒤 코드 출력 추가와 같은 이름, 설정 → 코드 → 설정 순서).

## 2. 읽을 것

- TASK-051, MS-013 §5.5·§6·§7.1·§8.1·§9.2(Q5·Q8), ADR-018, API §25.2(형식·Q7 표·표면 예상), API §25.3, tech_stack, FR-020(requirement_spec).
- 코드(현재 동작 대조): `crates/dot-logger/src/logger/{mod.rs,budget.rs,output.rs,preset.rs}`, `crates/dot-logger/src/adapters/remote/types.rs`(`ServerConfig`·`RemoteLimits`·`AccessToken`·`TlsIdentity`), `crates/dot-logger/Cargo.toml`, 루트 `Cargo.toml`, `scripts/check-integration-surface.py`.

## 3. 범위 밖

- S1 이후 구현(아직 없음). 단계 4 이후(전송 스위치·wire·처리량·DB).
- MS-013 승인 결정의 재결정. 의견은 「승인 재검토 의견」으로 분리한다(지적 수에 넣지 않음).
- 워크스페이스 `pin-project-lite` yank(별건으로 Human에게 보고함).

## 4. 참고 명령

```sh
git log --oneline origin/main..HEAD
git diff origin/main..HEAD -- .cowork/03_design_artifacts
cargo info toml
cargo audit
python3 scripts/check-integration-surface.py
```
