# REV-090 리뷰 요청 — TASK-051(MS-013 단계 3) S3 수락 시험

| 항목 | 내용 |
|---|---|
| 요청 일자 / 요청자 | 2026-12-04 / lim8603(프로젝트 오너), 작성 AI 개발 세션 |
| 받는 쪽 | 독립 리뷰 전용 세션([세션 프로토콜 §1E](../../01_cowork_protocol/session_protocol.md)) — 제품 코드·시험·스크립트·CI 수정 금지(지적만) |
| 대상 | [TASK-051](../../04_implementation/tasks/TASK-051.md) S3: `crates/dot-logger/tests/tc_015_config_accept.rs`(새), `crates/dot-logger/tests/fixtures/config/{file_only,network_only,mixed}.toml`(새). 제품 코드 변경 없음. 계약 [API §25.3](../../03_design_artifacts/interface_contract.md#253-설정-타입옵션-파일-task-051-단계-3) 「수락(S3)」, MS-013 §5.5 「지원 패턴」, FR-020, 근거 [EV-157](../verification_evidence.md#ev-157) |
| 기준 | 로컬 main `4d3dd63`(S3 시험 커밋)과 이 요청서 커밋. `git diff d721560..HEAD -- crates` (`d721560`까지는 REV-089로 리뷰·Closed된 S2) |
| 결과물 | 이 폴더에 `REV-090_TASK051_STAGE3_S3_REVIEW.md`(초기 상태 `Open`), 지적 번호는 `RV-329`부터. 형식은 [REV-089](REV-089_TASK051_STAGE3_S2_REVIEW.md)와 같게 |
| 상태 동기화 | 리뷰 세션이 [project_state.md](../../06_evolution/project_state.md)의 미처리 리뷰·코드리뷰 현황에 REV-090을 등록한다. **커밋은 리뷰 문서와 project_state.md만 add 하고, push하지 않는다** |
| 회신 | Orca 메시지로 개발 세션(`orca_session_id:79852f2d-8557-4d8b-863e-d0d5701b54cf`)에 종합 판정·P1/P2/P3 수·문서 경로·커밋을 보낸다 |

## 1. 무엇을 보나

1. **수락 기준 충족:** 「같은 바이너리 + 파일 3개(파일만/네트워크만/혼합) 시작·종료, 같은 내용이면 같은 `Plan`(코드만 vs 파일만), feature 조합 4종, feature 없을 때 `Unsupported`」를 이 시험이 실제로 보이는가. `app()`이 바뀌지 않는 하나의 코드인가, 파일만 바뀌는가.
2. **판정의 검출력:** 회계(records/assigned/complete), 디렉터리 수, 리스너 유무, 디스크 기록 유무, `Plan` 비교가 각 파일의 의도(파일만·네트워크만·혼합 라우팅)를 구별하는가. 혼합 파일의 `status`를 디스크로도 보내는 변형은 잡혔다(EV-157). 살아남을 만한 다른 변형.
3. **같은 바이너리의 해석:** 프로세스를 다시 띄우지 않고 한 시험 바이너리 안의 같은 함수로 세 파일을 돌린다. 수락 기준에 충분한가.
4. **배포 가정:** 출력 디렉터리 `logs`는 시험 준비가 만든다(파일 출력은 기존 디렉터리가 필요 — 코드와 같은 계약). 옵션 파일 예시(S4 문서)로 쓰기에 이 가정이 드러나는가.
5. **feature 경계:** `config-file`만(2개), `remote,config-file`(4개), all-features(4개), 없음·`remote`(컴파일 제외). CI 행렬(23조합)에서 이 파일이 도는 조합.
6. **정리:** 임시 디렉터리 drop 정리, 리스너 포트 `127.0.0.1:0`, Windows·macOS에서의 경로·포트 차이.

## 2. 읽을 것

- API §25.3(스키마·오류 순서·수락), MS-013 §5.5, EV-155~157, REV-089(S2 리뷰).
- 코드: 대상 파일, `tc_015_config_file.rs`(S2 시험 — 중복 여부), `tc_015_network_output.rs`(네트워크 전용·혼합 시작 종료의 기존 판정).

## 3. 범위 밖

- S2 로더(REV-089 Closed)와 S4 문서(README·예시 파일·CHANGELOG).
- 승인된 결정의 재결정. 의견은 「승인 재검토 의견」으로 분리한다.

## 4. 참고 명령

```sh
cargo test -p dot-logger --no-default-features --features config-file --test tc_015_config_accept
cargo test -p dot-logger --no-default-features --features remote,config-file --test tc_015_config_accept
cargo test -p dot-logger --all-features --test tc_015_config_accept
```
