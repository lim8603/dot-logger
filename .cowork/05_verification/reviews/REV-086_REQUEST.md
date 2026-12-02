# REV-086 리뷰 요청 — TASK-050(MS-013 단계 2) 네트워크 출력·손실 회계·종료 독립 리뷰

| 항목 | 내용 |
|---|---|
| 요청 일자 / 요청자 | 2026-12-02 / lim8603(프로젝트 오너), 작성 AI 개발 세션 |
| 받는 쪽 | 독립 리뷰 전용 세션([세션 프로토콜 §1E](../../01_cowork_protocol/session_protocol.md)) — 제품 코드·시험·스크립트·CI 수정 금지(지적만) |
| 대상 | [TASK-050](../../04_implementation/tasks/TASK-050.md) S1~S6: 코드 `24e45d6`(S1)·`27b3016`(S2)·`4453fce`·`69cb91e`(K14 `profiling`·CI)·`f949b6c`(S3)·`c0e07a9`·`29db630`(S4)·`9073a74`(S5)·`3b1ba5e`(시험 기한)·`8afddc2`(S6 문서·레시피·외부 소비자). 계약 [API §25.2](../../03_design_artifacts/interface_contract.md#252-facade-네트워크-출력보고종료-task-050-단계-2), 근거 [EV-147](../verification_evidence.md#ev-147)~[EV-152](../verification_evidence.md#ev-152), CHANGELOG Unreleased |
| 기준 | `git diff e806590..8afddc2 -- crates tests examples scripts .github CHANGELOG.md README.md`(약 7,300줄 추가). 문서는 이 요청서를 넣은 main 커밋 |
| 결과물 | 이 폴더에 `REV-086_TASK050_STAGE2_REVIEW.md`(초기 상태 `Open`), 지적 번호는 `RV-293`부터. 형식은 [REV-085](REV-085_TASK049_STAGE1_REVIEW.md)와 같게 |
| 상태 동기화 | 리뷰 세션이 [project_state.md](../../06_evolution/project_state.md)의 미처리 리뷰·코드리뷰 현황에 REV-086을 등록한다 |
| 회신 | Orca 메시지로 개발 세션(`orca_session_id:77fa464e-2f00-48cc-ad08-1524b6c6bbb9`)에 종합 판정·P1/P2/P3 수·문서 경로·커밋을 보낸다 |
| CI | `8afddc2` run `46878575775` 진행 중(요청 시점). S3~S5 코드는 `3b1ba5e` run `46659202182` 19/19 |

## 1. 무엇을 보나

1. **hub 손실 회계(MS-013 §5.4, `adapters/remote` hub `ledger`):**
   - L1~L3 누적식·순간값(`offer_pending`·`in_queue`·`ack_pending`)이 모든 전이(항목 시작·offer·항목 끝·송신·ACK·구독 종료·lease 만료·Disconnect)에서 건수·바이트 모두 성립하는가. 각 사본이 정확히 한 번 정산되는가.
   - 잠금 순서(ledger → registry → 구독 상태)와 봉인(`try_seal`, 멱등) 뒤 변경 0이 모든 경로에서 지켜지는가.
   - S3에서 바꾼 **묶음별 seqlock**(합계 묶음 + 칸마다, 바뀐 칸만 게시, 읽기 시도마다 짧은 spin): 읽는 쪽이 묶음 사이에서 등식이 깨진 조합을 볼 수 있는가. `stale` 판정이 맞는가.
2. **네트워크 스레드(`logger/remote.rs`, `host.rs`):** K11 이벤트 깨우기(턴에 복사가 있을 때만 `unpark`), 스레드 실패 격리(`OutputLosing`·이후 `output_failed`·잡힌 항목 `abandoned`), RT 경로 불변.
3. **네트워크 전용(§5.8·§5.10, S3):** `budget::derive`·`resolve`의 `sync_every` 처리(`Unused`·프리셋 채움 제외), IO 스레드 0, 예산 경계 ±1, 실행 중 예약이 `Plan` 합계를 넘지 않는가.
4. **종료(§5.9, S4) — 가장 위험한 부분:**
   - host 루프 비차단화: 기한 보고 1회, 봉인 `try_lock` 재시도, IO·네트워크·listener 회수.
   - 발행 셀(`AtomicU64`, 마지막 동작 CAS)과 파일 판정의 단조성(`files_settled()` 뒤 불변), 보조 CAS `Failed`.
   - `Closed` 조건이 모드별 표(API §25.2 「종료(S4)」)와 같은가. `finalized`·`reclaimed` 구분.
   - 설계와 다른 구현 2곳(`NetworkFinalized` 이벤트 대신 스레드 종료 + host 봉인, 링 종료 표시 대신 정지 플래그)이 §5.9의 순서 보장을 지키는가.
   - `shutdown()` 반환 상한(기한 + `REPORT_GRACE`)·`PendingShutdown::wait` 의미 유지.
5. **`loss_file`(S5, Human A안):** 10 ms 표본 → 1초 버퍼(1,024, 합침) → 4초 큐 → 기록 스레드. 건수 보존, `stale` 표본 건너뛰기의 손실 누락 가능성, 회전, 예산(control·worker 스택), 종료 순서(봉인 뒤 마지막 표본).
6. **K14 `profiling`:** feature 없을 때 비용 0(ZST·빈 함수), facade 표면 밖, SemVer 밖 명시.
7. **공개 표면·breaking:** 표면 35 → 42, Q7 `#[non_exhaustive]` 16개, CHANGELOG가 실제 변경과 맞는가 — 특히 `FacadeReport::is_success()`·`Shutdown::is_success()` 의미 변경(기한 뒤 발행 = 실패) 기술과 옮겨 갈 방법.
8. **시험 검출력:**
   - 결정적 훅(`hold_*`·`fail_finish`)이 `cfg(test)`에만 있고 제품 크기·`Plan`에 영향이 없는가.
   - `3b1ba5e`의 `HELD_DEADLINE = 3 s`와 ledger 문턱 `fresh > stale` 완화가 시험을 공허하게 만들지 않는가.
   - `tc_015_network`·`tc_015_network_output`·`ledger_tests`·`logger::tests`·`loss_file::tests`·`tests/network-heap`이 §5.4·§5.9 계약 문장을 직접 단언하는가.
9. **문서(S6, NFR-010):** README 「Outputs and what each guarantees」와 `logger` rustdoc 표가 코드 동작과 맞는가. facade에는 전원 경보 API가 없어 §5.8 「UPS 경보 뒤 마감」 열을 「종료 기한 안에 끝나는 일」로 바꿨다 — 그 표현이 맞는지. 레시피 `l3_network.rs`, 외부 소비자 `network_only_contract`.

## 2. 읽을 것

- TASK-050, MS-013 §5.2·§5.4·§5.8·§5.9·§5.10·§6·§8.1, ADR-017, API §25.2(S2·S3·S4·S5 「구현에서 정한 것」 표 포함), EV-147~152, REV-084(spike에서 넘긴 항목 RV-270·271·276).
- 코드: `crates/dot-logger/src/adapters/remote/`(hub·ledger), `crates/dot-logger/src/logger/{mod.rs,host.rs,remote.rs,health.rs,network.rs,output.rs,budget.rs,loss_file.rs,tests.rs}`, `crates/dot-logger/src/profiling.rs`, `crates/dot-logger-client/tests/tc_015_network.rs`, `crates/dot-logger/tests/tc_015_network_output.rs`, `tests/network-heap/`, `tests/api-consumer/src/main.rs`, `examples/recipes/l3_network.rs`.

## 3. 범위 밖

- 단계 3 이후(설정 파일·전송 스위치·wire `Epoch`/`End`·처리량 공개·DB 게이트).
- MS-013 승인 결정의 재결정. 의견은 「승인 재검토 의견」으로 분리한다(지적 수에 넣지 않음).
- 장시간 측정·OS별 처리량 수치(TASK-053).

## 4. 참고 명령

```sh
git diff e806590..8afddc2 --stat -- crates tests examples scripts CHANGELOG.md README.md
cargo test -p dot-logger --all-features --lib ledger_tests
cargo test -p dot-logger --all-features --lib logger::
cargo test -p dot-logger --all-features --test tc_015_network_output
cargo test -p dot-logger-client --all-features --test tc_015_network
cargo test -p dot-logger-network-heap
python3 scripts/check-integration-surface.py
python3 scripts/check-external-consumer.py --toolchain 1.96.0
```
