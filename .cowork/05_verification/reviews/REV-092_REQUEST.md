# REV-092 리뷰 요청 — TASK-052(MS-013 단계 4) S1 스위치 API·명령 셀

| 항목 | 내용 |
|---|---|
| 요청 일자 / 요청자 | 2026-12-07 / lim8603(프로젝트 오너), 작성 AI 개발 세션 |
| 받는 쪽 | 독립 리뷰 전용 세션([세션 프로토콜 §1E](../../01_cowork_protocol/session_protocol.md)) — 제품 코드·시험·스크립트·CI 수정 금지(지적만) |
| 대상 | [TASK-052](../../04_implementation/tasks/TASK-052.md) S1: `crates/dot-logger/src/logger/switch.rs`(새)·`switch_tests.rs`(새), `logger/{host,mod,health,budget,output,config_file,tests}.rs`, `routing/{mod,observer}.rs`, `tests/tc_015_config_file.rs`, `tests/api-surface/logger.txt`(표면 스냅샷), `CHANGELOG.md`, [API §25.4](../../03_design_artifacts/interface_contract.md#254-전송-스위치-task-052-단계-4)(계약 초안). 근거 [EV-159](../verification_evidence.md#ev-159) |
| 기준 | 로컬 main, 이 요청서 커밋. `git diff f4d974e..HEAD -- crates tests CHANGELOG.md .cowork/03_design_artifacts/interface_contract.md` (`f4d974e`는 TASK-051 Done·push 지점) |
| 결과물 | 이 폴더에 `REV-092_TASK052_STAGE4_S1_REVIEW.md`(초기 상태 `Open`), 지적 번호는 `RV-336`부터. 형식은 [REV-091](REV-091_TASK051_STAGE3_S4_REVIEW.md)과 같게 |
| 상태 동기화 | 리뷰 세션이 [project_state.md](../../06_evolution/project_state.md)의 코드리뷰 현황에 REV-092를 등록한다. **커밋은 리뷰 문서와 project_state.md만 add 하고, push하지 않는다** |
| 회신 | Orca 메시지로 개발 세션(`orca_session_id:40f37df4-7eff-448a-bca5-f117b82e91be`)에 종합 판정·P1/P2/P3 수·문서 경로·커밋을 보낸다 |

## 1. 무엇을 보나

설계 원본은 MS-013 §5.6(명령 결과표)·[ADR-019](../../03_design_artifacts/adrs/ADR-019_transmission_switch_wire.md)이고 Human 승인된 결정이다. 이번 단계는 그 결정을 코드로 옮긴 것이 맞는지 본다.

1. **결과 유일성:** 모든 결과가 `Pending`(또는 `Committed`)에서 나가는 CAS 한 번으로 정해지는가. CAS에 진 쪽이 효과(observe 상태·receipt·epoch·이력)를 남기는 경로가 없는가. 특히 ② 같은 상태 응답에서 receipt를 CAS 전에 쓰는 것, 호출자 취소와 host 판정의 틈.
2. **종료 판별:** 셀을 host 밖에서 종결하는 근거가 `host_exited`뿐인가(`worker_failed`로 바꾸지 않음, RV-261). `host_exited`를 세우는 자리(`host_main`, `catch_unwind` 밖)가 맞는가 — 시작 실패·정상 종료·panic 경로 모두. `Committed` 셀의 epoch 판별(`epoch ≥ e` → `Applied`, 아니면 `HostFailed`).
3. **epoch·receipt 게시 순서:** epoch를 ⑥의 마지막에 게시하는가. receipt를 `Applied`·epoch 게시 전에 쓰고, 읽는 쪽은 `Applied`를 본 뒤에만 읽는가. `state()`가 epoch → enabled 순으로 읽는 것이 충분한가.
4. **보관:** 미종결 5개(큐 4 + 처리 중 1) 초과 → 즉시 `Busy`, 이력 먼저 넣고 자리 비우기(RV-272), 취소·거절 셀은 이력에 넣지 않음, 이력 8개 교체 뒤 `Unknown`. `find()`의 조회 순서(처리 중 → 이력 → 큐)에 공백이 없는가.
5. **경계(`boundary`):** dispatcher의 생산자별 `taken + 1`이 「이 결정이 처음 적용되는 `accepted_seq`의 하한」과 같은가 — observe가 take와 같은 분배 안에서 일어난다는 전제(`routing/mod.rs` `turn`), 명령을 분배 턴 사이에서 처리하는 위치(`host.rs`).
6. **반환 상한:** 호출자 대기 = 기한 + 100 ms 유예, 깨우기 + 10 ms 재확인. 깨우기를 놓치는 창, 기한 계산의 넘침(`budget::later`, `checked_add`).
7. **할당·잠금:** host 쪽 경로가 할당하지 않는가(큐·이력 용량, receipt 버퍼 용량). Apple 첫 잠금 할당(`warm_mutex`, condvar 예열). 잠금 순서(큐 → 처리 중)와 host 정지 훅이 잠금을 쥔 채 멈추지 않는가.
8. **예산:** `switch::control_bytes`가 실제 보관(셀·receipt 버퍼·`Arc` 머리·큐·이력)을 덮는가. 네트워크 출력이 없으면 0인가. 호출자가 들고 있는 `Arc<Cell>`이 예약 밖이 되는 경우(완료 뒤 호출자 소유)를 어떻게 볼지.
9. **공개 계약:** API §25.4 초안과 rustdoc·CHANGELOG가 일치하는가. `output_state`를 `Option`으로 둔 것, `deadline: Duration`(상대), `boundary: Vec<u64>`(index = `producer_id`), `at_ns` 기준, `subscribers`(활성 구독 수) 의미. `#[non_exhaustive]` 4개 타입. 표면 52/60 스냅샷 diff.
10. **시험 검출력:** 결정적 훅 5곳(판정 전·자기 CAS 직전·커밋 직후·epoch 게시 직전·직후·이력 이관 중), 돌연변이 7종(EV-159). 무작위 경합 시험·시간 단언이 CI(Windows·macOS)에서 흔들릴 여지.
11. **옵션 파일 `enabled` 키:** 스키마·기본값·`Type` 오류, API §25.3 표 행.

## 2. 읽을 것

- MS-013 §5.6(명령 결과표·host 종료 증거·보관·epoch 판별), ADR-019, API §25.4, EV-140(단계 0 spike ③ — 이번 코드의 원형)·EV-159.
- 코드: 대상 파일. host 루프의 명령 처리 위치와 `host_main`의 종료 경로.

## 3. 범위 밖

- 링 제어 영역 K = 4·hub fence·표시(S2), wire(S3), client(S4). 이번 단계는 ③ 「제어 영역 자리 없음」 판정 자리만 두고 실제 자리 수는 S2에서 채운다(시험은 훅).
- 승인된 결정의 재결정 — 의견은 「승인 재검토 의견」으로 분리한다.

## 4. 참고 명령

```sh
cargo test -p dot-logger --features remote --lib switch
cargo test -p dot-logger --features remote --lib logger::tests
cargo test -p dot-logger --features remote,config-file --test tc_015_config_file
python3 scripts/check-integration-surface.py
```
