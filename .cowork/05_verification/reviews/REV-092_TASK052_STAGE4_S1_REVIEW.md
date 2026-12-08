# REV-092 — TASK-052 단계 4 S1 스위치 API·명령 셀 독립 리뷰

| 항목 | 내용 |
|---|---|
| 일자 / 리뷰어 | 2026-12-07 / Codex |
| 대상 | [요청서](REV-092_REQUEST.md), 로컬 `main` 기준 `f4d974e..e503203`, S1 구현 `05e2dfc`, [MS-013 §5.6](../../04_implementation/milestones/MS-013.md#L328), [ADR-019](../../03_design_artifacts/adrs/ADR-019_transmission_switch_wire.md), [API §25.4](../../03_design_artifacts/interface_contract.md#L1755), [EV-140](../verification_evidence.md#ev-140)·[EV-159](../verification_evidence.md#ev-159) |
| 종합 판정 | 최초~9차 재확인 **Conditional** · 10차 재확인 **Pass** |
| 상태 | **Resolved** — RV-366 조치 확인, 신규 지적 0건. 최종 수락 대기 |

## 1. 요약정리

**P1 2건, P2 6건, P3 3건.** 취소 CAS가 끝나도 큐 잠금 때문에 호출자가 기한 내에 반환하지 못한다. 명령을 계속 보충하면 host가 같은 분배 턴 사이에서 큐를 무제한 처리한다. epoch 게시 전 panic 뒤 미게시 `enabled`가 공개 상태에 남으며, 현재 공개 표면 스냅샷으로는 CI 통합 가드가 실패한다.

| 확인 | 결과 |
|---|---|
| 기준 | 리뷰 시작 시 HEAD `2402657`에는 상시 리뷰 세션 등록을 위한 `project_state.md` 변경만 더 있었다. 제품·시험·CHANGELOG·API diff는 지정 기준 `e503203`과 같음을 확인했다. |
| 결과 전이·종료 | 변경은 커밋 CAS 성공 뒤에만 observe를 바꾼다. 같은 상태 응답은 취소가 이겨도 셀의 비공개 receipt를 쓸 수 있다(RV-344). 영수증을 읽는 경로는 `Applied` 확인 뒤에만 읽는다. host 외 정산은 `host_exited`에만 의존하며, `host_main`은 배치 설정 실패·`run` 반환·unwind를 모두 지난 자리에서 표시를 세운다. 정산의 `epoch ≥ e` 분기는 게시 후 종료를 `Applied`로 복원한다. |
| 보관·잠금 | 큐 4 + 처리 중 1, 이력 8의 저장소 용량을 지킨다. 이력에 넣고 처리 중 자리를 비워, 외부로 받은 ID는 이관 중에도 처리 중 또는 이력에서 찾는다. 조회는 세 잠금을 따로 잡고, 이동과 제출만 큐 → 처리 중 순으로 잡는다. 정지 훅은 큐·처리 중·이력·receipt 잠금을 놓은 다음 실행한다. 취소·거절은 이력에 남지 않는다. 살아 있는 셀 전체의 상한은 별도 문제다(RV-340). |
| 경계·예산 | dispatcher가 같은 턴에서 dequeue와 observe를 하고 host는 턴 사이에서 스위치를 적용한다. 채널이 다른 출력에만 연결된 기록도 포함하므로 생산자별 `taken + 1`은 네트워크로 실제 복사되는 첫 번호의 하한이다. writer와 host는 같은 시간 원점을 쓰며, 개별 적용 시각의 채취는 RV-339에 기록했다. 큐·이력과 호출자 선할당 receipt 버퍼는 host에서 증설하지 않는다. Apple 잠금과 condvar는 예열한다. 네트워크 출력 없이 스위치 예산 가산은 0이다. |
| API·옵션 파일 | `remote`에서 공개 타입 5개·메서드 3개, `#[non_exhaustive]` 타입 4개를 확인했다. 네트워크 외 이름은 `NotFound`/`None`이다. TOML `enabled` 기본 참·참/거짓·타입 오류가 §25.3 및 Linux 통합 시험과 일치한다. |
| 독립 실행 | Linux Rust 1.96.0 `remote,config-file`의 `logger::` 72개(스위치 모델 15개 포함), `tc_015_config_file` 29개, `remote` 스위치 doctest 1개와 일반 rustdoc이 통과했다. Rust 1.85.0의 `remote` 스위치 필터는 17개가 통과했다. fmt 및 기준 diff의 공백 검사도 통과했다. 고정 nightly의 통합 가드는 실행 2회 모두 52/60·레시피 실행 성공 후 스냅샷 비교에서 실패했다(RV-342). |
| 재현·미확인 | 고정 커밋의 `switch.rs`를 독립 Rust 검증에 사용해 잠금 대기, 큐 보충과 시각 재사용, epoch 게시 전 panic, 같은 상태 취소의 receipt 쓰기, 훅 미도달 조건을 재현했다. **미확인** macOS·Windows 실기 시간, 전체 CI 행렬, EV-159의 돌연변이 7종 개별 재실행. |

## 2. 파일 변경표

| 구분 | 파일 | 내용 |
|---|---|---|
| 생성 | 이 리뷰 문서 | 최초 판정과 지적 |
| 수정 | [project_state.md](../../06_evolution/project_state.md) | REV-092 Open 등록 |
| 검토 | [switch.rs](../../../crates/dot-logger/src/logger/switch.rs), [switch_tests.rs](../../../crates/dot-logger/src/logger/switch_tests.rs) | 명령 셀·큐·이력·기한·종료 정산과 모델 시험 |
| 검토 | [host.rs](../../../crates/dot-logger/src/logger/host.rs), [mod.rs](../../../crates/dot-logger/src/logger/mod.rs), [health.rs](../../../crates/dot-logger/src/logger/health.rs), [budget.rs](../../../crates/dot-logger/src/logger/budget.rs), [output.rs](../../../crates/dot-logger/src/logger/output.rs) | host 연결, facade, 상태·예산·출력 이름 |
| 검토 | [routing/mod.rs](../../../crates/dot-logger/src/routing/mod.rs), [observer.rs](../../../crates/dot-logger/src/routing/observer.rs) | 복사 스위치와 생산자별 경계 |
| 검토 | [config_file.rs](../../../crates/dot-logger/src/logger/config_file.rs), [tc_015_config_file.rs](../../../crates/dot-logger/tests/tc_015_config_file.rs), [logger/tests.rs](../../../crates/dot-logger/src/logger/tests.rs) | 시작값 파싱과 facade·host 회귀 시험 |
| 검토 | [logger.txt](../../../tests/api-surface/logger.txt), [CHANGELOG.md](../../../CHANGELOG.md), [API 계약](../../03_design_artifacts/interface_contract.md#L1755) | 공개 표면과 계약 |

## 3. 클래스(타입) 변경표

| 대상 diff | 파일 | 타입 | 역할 |
|---|---|---|---|
| 추가 | `logger/switch.rs` | `CommandId`, `SwitchReceipt`, `SwitchError`, `SwitchStatus`, `OutputState` | 명령 식별, 영수증, 오류, 사후 조회, 게시 상태 |
| 추가 | `logger/switch.rs` | `Switch`, `Cell`, `Stored`, `Target` | 공유 저장소, 단일 CAS 상태, 영수증 버퍼, dispatcher 연결 계약 |
| 추가 | `logger/switch.rs`, `switch_tests.rs` | `At`, `Act`, `Gate`, `Hooks`, `World`, `Model` | 중단·panic 주입과 모델 host |
| 추가 | `logger/host.rs` | `Switching` | dispatcher에 `Target` 구현 |
| 수정 | `logger/{mod,health,budget,output,config_file}.rs` | `LoggerBuilder`, `Logger`, `Shared`, `Extra`, `Outputs`, `Network` | 스위치 준비·공개 API·공유 상태·예약·옵션 연결 |
| 수정 | `routing/{mod,observer}.rs` | `Dispatcher`, `Observer` | 다음 생산자 시퀀스와 스위치 읽기 |

## 4. 리뷰 포인트

| ID | 중요도 | 위치·계약 | 문제 | 처리 제안 | 처리담당 판정 | 상태 |
|---|---|---|---|---|---|---|
| RV-336 | P1 | [`wait`·`unqueue`](../../../crates/dot-logger/src/logger/switch.rs#L522) | 취소 확정 뒤에도 큐 잠금에서 기한을 넘긴다 | 취소 이후 큐 회수를 반환 경로에서 분리하고 나머지 잠금 대기 점검 | — | Open |
| RV-337 | P1 | [`serve`](../../../crates/dot-logger/src/logger/switch.rs#L390) | 명령 보충이 이어지면 분배·종료 단계가 밀린다 | 한 턴에서 처리하는 개수 또는 시작 시점의 대상 범위를 제한 | 수용 · 조치 확인 | Resolved |
| RV-338 | P2 | [`state`](../../../crates/dot-logger/src/logger/switch.rs#L314), [게시](../../../crates/dot-logger/src/logger/switch.rs#L432) | 이전 epoch와 미게시 `enabled`가 함께 보이고 host 실패 뒤에도 남는다 | 공개 epoch와 enabled를 같은 게시 단위로 읽고 쓰기 | 수용 · 조치 확인 | Resolved |
| RV-339 | P2 | [host 명령 처리](../../../crates/dot-logger/src/logger/host.rs#L707) | 큐 전체에 과거 종료 상태와 시각을 재사용한다 | 셀별로 판정 자료와 적용 시각을 갱신 | 수용 · 2차 조치 확인 | Resolved |
| RV-340 | P2 | [`control_bytes`](../../../crates/dot-logger/src/logger/switch.rs#L281), [`submit`](../../../crates/dot-logger/src/logger/switch.rs#L483) | 저장소 상한이 실행 중 셀 할당 상한을 보장하지 않는다 | 실제 셀 소유권을 예약에 맞추고 초과 요청은 할당 전에 거절 | 수용 · 2차 조치 확인 | Resolved |
| RV-341 | P2 | [스위치 예약·예열](../../../crates/dot-logger/src/logger/switch.rs#L281) | macOS condvar가 예열 시 할당하는 메모리가 예약에서 빠졌다 | 잠금 4개에 condvar 저장 공간을 더하고 경계 시험 | 수용 · 조치 확인 | Resolved |
| RV-342 | P2 | [표면 스냅샷](../../../tests/api-surface/logger.txt#L294) | 공개 항목 순서가 CI 가드의 생성 결과와 다르다 | 최종 소스 기준 스냅샷과 검사 결과를 일치시킴 | 수용 · 조치 확인 | Resolved |
| RV-343 | P2 | [시험 훅 대기](../../../crates/dot-logger/src/logger/switch.rs#L339), [경합 시험](../../../crates/dot-logger/src/logger/switch_tests.rs#L229) | host가 훅에 닿기 전 취소되면 시험이 무기한 대기할 수 있다 | 훅 도달을 먼저 동기화하고 대기·정리 상한 지정 | 수용 · 조치 확인 | Resolved |
| RV-344 | P3 | [같은 상태 응답](../../../crates/dot-logger/src/logger/switch.rs#L413) | CAS 패자가 비공개 셀 receipt를 쓰며 계약의 무효과 범위가 모호하다 | 준비와 게시를 명시하고 취소 경계 시험에 포함 | 수용 · 조치 확인 | Resolved |
| RV-345 | P3 | [`output_state`](../../../crates/dot-logger/src/logger/mod.rs#L1785) | 활성 구독 수에 stale 보고의 이전 값이 들어갈 수 있다 | 활성 수를 단일 값으로 게시하고 가입·해지 시험 추가 | 수용 · 조치 확인 | Resolved |
| RV-346 | P3 | [`SwitchError` rustdoc](../../../crates/dot-logger/src/logger/switch.rs#L60), [스위치 계약](../../03_design_artifacts/interface_contract.md#L1779) | 반환 타입과 버퍼 확보 시점 설명이 코드와 다르다 | 실제 `Option`·버퍼 수명·스위치 읽기를 문서에 반영 | 수용 · 2차 조치 확인 | Resolved |

### RV-336 — 취소가 끝난 호출자가 큐 회수를 기다리며 반환 상한을 넘긴다

**[리뷰어]** 호출자가 기한 만료 또는 host 종료를 보고 `Pending → Cancelled/Exited` CAS에 성공한 뒤 `unqueue`에서 큐 Mutex를 무기한 기다린다. host도 `step`에서 큐를 잡고 처리 중 잠금을 잡는다. 큐 잠금을 다른 스레드가 쥔 채 멈출 수 있어, 호출자에게 실행 기회가 계속 주어져도 상한을 보장하지 못한다. Linux 독립 재현에서 기한이 지난 셀이 `Cancelled`로 바뀐 것을 확인한 뒤 큐 잠금을 150 ms 더 유지했다. 그동안 반환이 없었고 잠금을 놓자 `Timeout`을 받았다. 제출의 두 잠금과 대기용 Mutex 재획득도 상한을 둔 경로가 아니다. 정상적인 condvar 깨우기는 잠금 아래에서 술어를 재확인해 놓치는 창을 막고, `later`는 큰 기한을 제한한다. 두 장치는 Mutex 취득 시간까지 제한할 수 없다. [큐 이동](../../../crates/dot-logger/src/logger/switch.rs#L396), [대기·취소](../../../crates/dot-logger/src/logger/switch.rs#L522), [기한 계산](../../../crates/dot-logger/src/logger/budget.rs#L539)

취소의 종결 상태를 즉시 반환할 수 있게 하고 큐 회수는 host 또는 다음 제출 경로에서 한다. 제출·대기·영수증 읽기에도 다른 스레드의 잠금 보유가 기한을 연장하지 않는 불변식을 두고, 잠금을 쥔 상대가 멈춘 상태를 시험한다.

### RV-337 — 큐 상한이 한 분배 턴의 명령 처리량을 제한하지 않는다

**[리뷰어]** `serve`는 `step`이 빈 큐를 볼 때까지 돈다. 꺼낸 자리는 바로 다음 요청이 채울 수 있고, 종결 시 깨운 호출자도 다시 제출할 수 있다. 큐가 비지 않으면 dispatcher 다음 턴, 파일·네트워크 상태 처리, shutdown 명령 수신과 정산이 모두 밀린다. 독립 재현에서 현재 처리 중인 명령마다 반대 상태 요청 하나를 넣어, 큐에 1개만 유지하면서 한 `serve` 호출이 32개를 처리하는 것을 확인했다. 같은 상태 명령도 반복 공급할 수 있으므로 S2의 링 제어 자리 검사는 턴 상한이 되지 않는다. [명령 반복](../../../crates/dot-logger/src/logger/switch.rs#L390), [host 분배·명령·종료](../../../crates/dot-logger/src/logger/host.rs#L622)

턴당 명령 처리량에 고정 상한을 두고 나머지는 다음 턴으로 넘긴다. 명령이 계속 도착하는 상황에서도 분배 및 종료가 진행되는지 확인한다.

### RV-338 — 게시되기 전의 enabled가 공개 상태에 남는다

**[리뷰어]** host는 `enabled`를 먼저 저장하고 epoch를 따로 저장한다. 독자는 이전 epoch를 읽은 뒤 새 `enabled`를 읽을 수 있다. Acquire는 새 epoch에서 앞선 쓰기를 보는 데 도움이 되지만 두 필드를 같은 값으로 묶지 않는다. 독립 재현에서 OFF로 시작해 `BeforeEpoch`에서 panic시켰다. 명령은 `HostFailed { epoch: 1, .. }`로 정산됐고 `state()`는 계속 `(0, true)`였다. facade는 이 값을 그대로 반환한다. 일부 바뀐 내부 observe 상태는 HostFailed 계약이 허용한다. 공개 `OutputState.enabled`는 마지막으로 게시된 스위치 상태여야 한다. [상태 읽기](../../../crates/dot-logger/src/logger/switch.rs#L314), [게시 순서](../../../crates/dot-logger/src/logger/switch.rs#L429), [공개 상태 계약](../../03_design_artifacts/interface_contract.md#L1770)

공개 epoch와 enabled를 원자적으로 함께 게시한다. 기존 테스트 훅에서 게시 직전과 그 자리에서 panic한 뒤 모두 이전 쌍이 보이고, 게시 직후에는 새 쌍이 보이는지 확인한다.

### RV-339 — 한 번 읽은 종료 상태와 시각으로 이후 명령도 처리한다

**[리뷰어]** host는 `closing`, `now`, `at_ns`를 `serve` 진입 전에 한 번 정한다. 첫 명령이 커밋된 뒤 IO panic으로 `worker_failed`가 올라와도 같은 호출에서 꺼낸 다음 `Pending` 명령은 옛 `closing=false`로 적용할 수 있다. 그 사이 들어온 명령의 `at_ns` 역시 해당 호출보다 앞설 수 있다. 독립 모델에서 처음 꺼낸 시점보다 실제로 늦게 추가한 31개 모두 같은 `at_ns`를 받았고, 모델의 호출자 CAS를 보류하자 기한이 지난 변경도 옛 시계값으로 커밋됐다. 기존 모델 시험은 매 `step`마다 닫힘과 현재 시각을 새로 읽고, 실제 host의 IO panic 시험은 기존 커밋이 완전히 끝난 뒤에 새 요청을 넣는다. [host의 스냅샷](../../../crates/dot-logger/src/logger/host.rs#L707), [결과표 분기](../../../crates/dot-logger/src/logger/switch.rs#L396), [시험 모델](../../../crates/dot-logger/src/logger/switch_tests.rs#L89), [IO panic 시험](../../../crates/dot-logger/src/logger/tests.rs#L1723)

셀마다 판정 시점의 닫힘과 기한을 읽고, 적용 시각을 실제 변경 또는 무효과 판단에 맞춰 채취한다. 첫 명령 정지 중 IO panic과 다음 요청 제출을 겹쳐 첫 명령은 `Applied`, 다음은 `Closing`인지 확인한다.

### RV-340 — 13개 저장 공간으로 실제 셀의 최대 보유량을 덮지 못한다

**[리뷰어]** `submit`이 여유 확인 전에 `Arc<Cell>`, receipt 버퍼, Apple receipt Mutex를 만든다. 큐가 꽉 차더라도 동시 호출 수만큼 임시 셀이 생기며, `Busy` 시험은 ID와 큐 길이만 검사한다. 또한 호출자가 제출 후 또는 결과 확인 중 멈추면 history에서 밀린 셀도 내부 `Arc`가 계속 보유한다. 독립 모델에서 큐에 최대 1개를 유지하며 32개를 처리한 뒤 호출자 참조를 남겼다. 이력은 8개였지만 32개 셀과 버퍼가 살아 있었다. API에서 반환한 `SwitchReceipt`의 복제 버퍼는 호출자가 소유한다. 라이브러리 내부 셀은 현재 예약에 포함된 자료구조와 동일한 메모리다. [예약](../../../crates/dot-logger/src/logger/switch.rs#L278), [선할당·입장](../../../crates/dot-logger/src/logger/switch.rs#L483), [메모리 피크 계약](../../04_implementation/milestones/MS-013.md#L487)

입장 가능 여부를 할당 전에 정하고, 호출자가 셀을 보유하는 동안 예산에서 제한하거나 고정 용량으로 회수할 수 있게 한다. 대기 호출자를 멈춰 둔 채 이력을 교체하고 큐 가득 참에 동시 제출해 피크를 확인한다.

### RV-341 — macOS condvar 힙이 예약에서 빠졌다

**[리뷰어]** `wake.1.notify_all()`은 macOS에서 condvar를 올바르게 예열한다. Rust 1.85.0과 1.96.0의 pthread 구현은 이 호출에서 `Box::pin`으로 할당한다. 64비트 Darwin `pthread_cond_t`는 8바이트 서명과 40바이트 본체를 갖는다. `size_of::<Switch>()`는 내부 포인터 등 인라인 크기만 포함하고, 산식은 별도 힙으로 Mutex 4개만 더한다. macOS 예산이 condvar 48바이트만큼 작게 계산된다. **미확인:** macOS 실행에서의 allocator 실측. [예약·예열](../../../crates/dot-logger/src/logger/switch.rs#L281), [Rust 1.85.0](https://raw.githubusercontent.com/rust-lang/rust/1.85.0/library/std/src/sys/sync/condvar/pthread.rs), [Rust 1.96.0](https://raw.githubusercontent.com/rust-lang/rust/1.96.0/library/std/src/sys/sync/condvar/pthread.rs), [Darwin 타입](https://raw.githubusercontent.com/apple-oss-distributions/libpthread/main/include/sys/_pthread/_pthread_types.h#L30-L66)

대상 OS의 condvar 힙 크기를 예약에 포함하고, macOS에서 예산 경계와 예열 뒤 할당을 각각 확인한다.

### RV-342 — 스냅샷 순서가 현재 소스와 달라 통합 가드가 실패한다

**[리뷰어]** 고정 nightly로 실행한 통합 가드 두 번 모두 `Preset`·`Sizing`·`TracingSink`가 현재 소스의 re-export 순서대로 새 스위치 타입 앞에 나왔다. 커밋의 스냅샷은 세 타입을 뒤에 둔다. 공개 항목 수는 52/60이고 시그니처 차이는 없지만 가드가 순서까지 비교해 종료 코드 1을 반환한다. 레시피 실행과 README 비교는 통과했다. [re-export 순서](../../../crates/dot-logger/src/logger/mod.rs#L112), [스냅샷](../../../tests/api-surface/logger.txt#L294), [CI 가드](../../../.github/workflows/ci.yml#L108)

최종 소스에서 생성한 결과와 스냅샷을 맞추고, 수정 후 `--bless` 없이 CI 명령을 실행한다.

### RV-343 — 시간으로 훅 도달을 가정하면 시험이 멈출 수 있다

**[리뷰어]** 취소 경합 시험은 host를 띄운 뒤 30 ms로 `set`을 호출하고, `Timeout`을 받은 다음 `wait_paused`를 무기한 호출한다. 느린 러너에서 host가 첫 명령을 꺼내기 전에 호출자가 취소해 큐에서 제거하면 훅에 갈 명령이 없다. 독립 재현에서 host를 취소 뒤에 실행시키자 큐가 비었고 훅은 도달하지 않았다. 또한 3,000회 경합 두 시험이 3 ms 안에 host의 첫 실행을 전제로 양쪽 승리를 강제하고, `Busy` 5 ms 단언은 스케줄링 지연만으로 실패할 수 있다. 영수증 적용 폴링에도 무한 대기가 있다. 기존 Linux 실행은 통과했다. [훅 대기](../../../crates/dot-logger/src/logger/switch.rs#L339), [취소 경합](../../../crates/dot-logger/src/logger/switch_tests.rs#L298), [승자 분포](../../../crates/dot-logger/src/logger/switch_tests.rs#L229), [`Busy` 시간](../../../crates/dot-logger/src/logger/switch_tests.rs#L429), [적용 폴링](../../../crates/dot-logger/src/logger/switch_tests.rs#L211)

양쪽 CAS 승리를 훅으로 각각 확정한 다음 순서를 검증한다. 훅 대기와 종료 정리에 상한을 두고, 시간 단언은 스케줄링 지연과 제품의 잠금 대기를 구분할 수 있게 구성한다.

### RV-344 — 같은 상태 응답에서 CAS 패자가 준비한 receipt의 의미를 명시한다

**[리뷰어]** ②는 셀 receipt를 기록한 후 `Pending → Applied` CAS를 한다. 독립 모델에서 receipt 준비 중 호출자 취소 CAS를 이기게 하자 셀 내부 `boundary=[7]`가 남았다. 호출자는 `Timeout`을 받았고 epoch·observe·이력에는 효과가 없었다. §25.4는 receipt를 CAS 전에 기록하라고 명시하고, MS-013 §5.6은 패자가 아무 효과도 내지 않는다고 설명한다. 두 문서에서 셀의 비공개 준비와 공개 결과를 구별하고, CAS가 실패하면 읽히거나 이력에 편입될 수 없다는 조건을 시험에 남긴다. [같은 상태 분기](../../../crates/dot-logger/src/logger/switch.rs#L413), [receipt 게시 계약](../../03_design_artifacts/interface_contract.md#L1782)

### RV-345 — 활성 구독 수가 이전 보고에서 들어올 수 있다

**[리뷰어]** `output_state`는 `NetworkHealth.recent`에서 종료되지 않은 항목을 센다. `recent`에는 활성 슬롯 전체가 포함되지만, 출처인 snapshot은 구독 그룹을 따로 읽고 일부가 경합하면 이전 그룹 값을 사용한다. `NetworkHealth`는 이 경우 `stale`을 올린다. `OutputState`는 그 표시 없이 활성 구독 수를 돌려준다. 활성 수 자체를 hub의 가입·종결과 함께 한 값으로 게시하면 전체 건강 스냅샷과 Vec을 매번 생성할 필요도 없다. 가입·해지 뒤의 수와 교차 갱신을 검증한다. [상태 조회](../../../crates/dot-logger/src/logger/mod.rs#L1785), [건강 스냅샷](../../../crates/dot-logger/src/logger/health.rs#L367), [그룹별 스냅샷](../../../crates/dot-logger/src/adapters/remote/ledger.rs#L721)

### RV-346 — 공개 설명을 반환 타입과 저장 시점에 맞춘다

**[리뷰어]** 오류와 상태 조회 rustdoc의 `output_state().epoch`는 해당 함수가 반환하는 `Option<OutputState>`를 생략한다. CHANGELOG의 `output_state` 항목에도 알려지지 않은 이름이 `None`이라는 설명이 빠졌다. §25.4의 host 처리 행은 receipt 버퍼를 시작 때 확보한다고 설명하나 구현은 호출자 제출 때 확보한다. OFF의 스위치 판정은 observer가 소유한 `bool`을 읽으며, 관측 카운터 갱신에는 별도의 원자 연산이 들어간다. rustdoc의 원자 읽기 설명을 지금의 판정과 회계에 맞춘다. [오류 rustdoc](../../../crates/dot-logger/src/logger/switch.rs#L60), [공개 메서드](../../../crates/dot-logger/src/logger/mod.rs#L1739), [CHANGELOG](../../../CHANGELOG.md#L105), [옵션·host 계약](../../03_design_artifacts/interface_contract.md#L1777), [OFF 분기](../../../crates/dot-logger/src/routing/observer.rs#L235)

### 처리담당 (개발 세션)

| ID | 판정 | 조치 | 검증 근거 |
|---|---|---|---|
| RV-336 | 수용 | 호출자 경로에서 잠금을 기다리지 않는다: 제출은 `lock_until`(기한까지 `try_lock`, 못 잡으면 `Timeout` — 명령 없음), 취소 CAS에 이긴 호출자는 큐 정리 없이 바로 반환(`unqueue` 삭제 — 정리는 host가 꺼낼 때·다음 제출이 `retain`), 깨우기 잠금도 `try_lock`이고 못 잡으면 1 ms 뒤 재확인 | `a_held_lock_does_not_extend_the_callers_bound`(큐 잠금 보유 중 제출, 큐·깨우기 잠금 보유 중 대기 — 둘 다 기한 + 유예 안 `Timeout`). 돌연변이 8(`try_lock` → `lock`) 검출 |
| RV-337 | 수용 | `serve`는 진입 때 큐 길이만큼만 처리, 그동안 들어온 명령은 다음 턴 | `a_turn_settles_only_the_commands_queued_when_it_began`(판정마다 새 요청 보충 → 2개만 처리, 2개 대기). 돌연변이 9 검출 |
| RV-338 | 수용 | 공개 `(epoch, enabled)`를 `AtomicU64` 하나(`epoch << 1 \| enabled`)로 ⑥ 마지막에 함께 게시, `state()`는 한 번 읽기 | `the_published_state_is_one_pair`(epoch 게시 직전 정지 → `(0, false)`, 거기서 panic 뒤에도 `(0, false)`, 게시 직후 `(1, true)`). 돌연변이 7·11 검출 |
| RV-339 | 수용 | host가 닫힘 판정과 시각을 클로저(`switch::Now`)로 넘기고, 명령마다 판정 직전에 읽음 | `each_command_reads_closing_and_the_clock_anew`(첫 명령 뒤 닫힘 → 첫째 `Applied` at_ns 100, 둘째 `Closing`, 시계 2회). 돌연변이 10 검출 |
| RV-340 | 수용 | 살아 있는 셀 계수(`live`, 상한 13 = 미종결 5 + 이력 8)를 셀 할당 **전에** 확보, 셀 해제 때 반환(`Live` drop). 몫이 없으면 큐의 종결 셀을 정리하고 한 번 더 시도, 그래도 없으면 `Busy`. 예약 산식에 계수 `Arc` 포함 | `live_cells_are_bounded_before_allocation`(호출자가 13개를 쥐면 다음 요청 `Busy`·계수 불변, 놓으면 이력 8만 남고 요청 성공). 돌연변이 12 검출 |
| RV-341 | 수용 | `sync::CONDVAR_BYTES`(Apple 48 B, 다른 OS 0)를 스위치 예약에 더함. 산식 주석에 근거 | 예약 산식 시험 그대로 Pass. **미확인:** macOS 실측 — 브랜치 CI의 macOS RT 할당 시험으로 확인 예정 |
| RV-342 | 수용 | 원인: fmt가 `pub use` 순서를 바꾸기 전에 `--bless`했다. 최종 소스로 다시 생성 | `check-integration-surface.py`(`--bless` 없이) 52/60·NFR-008 Pass |
| RV-343 | 수용 | 취소 경합 결정적 시험은 host를 훅에 먼저 세운 뒤 호출자 취소 CAS(`Switch::cancel`)를 직접 실행, host가 이기는 반대 순서 시험 추가. 무작위 3,000회 시험은 양쪽 승리를 강제하지 않고 일관성만 단언. 훅 대기·정지 10 s 상한, 적용 폴링 상한, `Busy` 시간 단언 1 s | `caller_cancel_inside_the_host_decision_window_wins_cleanly`·`the_host_wins_when_it_commits_before_the_caller_cancels`. 돌연변이 1·2 검출 |
| RV-344 | 수용 | 코드 주석·§25.4 「receipt 게시 순서」 행: receipt는 셀 안 비공개 준비, CAS 패자의 receipt는 어떤 경로도 읽지 않고 이력에 없음 | 결정적 취소 시험(같은 상태)에서 `switch_status` `Unknown`·이력 비어 있음·효과 0 |
| RV-345 | 수용 | hub `Published.active`(ledger 게시 때 활성 칸 수를 같이 저장), `RemoteHub::active_subscriptions`. `output_state`는 이 값 하나만 읽음(`Health`·Vec 생성 없음) | client 시험 `the_switch_gates_a_real_subscriber_and_counts_it`(가입 1 → 해지 0, 끈 동안 기록 미수신·켠 뒤 첫 수신 = 경계 이후 기록) |
| RV-346 | 수용 | rustdoc: `output_state(name)`의 `epoch`, OFF 판정은 dispatcher 스레드 소유 플래그 + `switched_off` 계수. CHANGELOG에 알 수 없는 이름 `None`. §25.4: receipt 버퍼는 입장 뒤 제출 때 호출자가 확보, 명령 경로·host 처리·게시 상태·메모리 행 갱신 | rustdoc `-D warnings` |

후속 재확인은 RV-336~346의 조치와 통합 가드 성공을 확인한다. 링 제어 영역·hub fence(S2), wire(S3), client(S4)는 각 단계의 리뷰에서 다룬다. 승인 재검토 의견은 없다.

## 5. 1차 재확인 (2026-12-07)

**Conditional.** 로컬 `main`의 `a41628b..b5e90d8`(코드 `9e8e764`)에서 기존 11건 중 7건의 조치를 확인했다. 기존 잔여 4건에 신규 RV-347 1건을 더해 **P1 1건 · P2 3건 · P3 1건**이다. 반환 상한은 condvar가 깨우기 잠금을 다시 잡는 곳에서 여전히 깨진다.

| ID | 중요도 | 판정 | 재확인 근거 |
|---|---|---|---|
| RV-336 | P1 | 일부 조치 · Open | 제출은 기한을 두고 잠금을 시도하며, 취소 CAS 승자는 큐 회수를 기다리지 않는다. 이미 condvar에서 기다리던 호출자는 타임아웃 뒤 깨우기 잠금을 다시 잡을 때 막힌다. 아래 재현 참조. |
| RV-337 | P1 | 조치 확인 | `serve`의 호출 횟수는 진입 때 큐 길이(최대 4)로 제한된다. 명령을 보충하는 회귀 시험을 통과했다. 취소와 보충이 섞일 때 명령의 범위를 설명한 문구는 RV-346에 남긴다. [host 반복](../../../crates/dot-logger/src/logger/switch.rs#L466), [보충 시험](../../../crates/dot-logger/src/logger/switch_tests.rs#L594) |
| RV-338 | P2 | 조치 확인 | 게시 쌍을 한 번에 저장·조회한다. 게시 직전 및 그 자리에서 panic한 뒤에는 이전 값, 게시 뒤에는 새 값이 보이는 시험을 통과했다. [게시](../../../crates/dot-logger/src/logger/switch.rs#L523), [시험](../../../crates/dot-logger/src/logger/switch_tests.rs#L649) |
| RV-339 | P2 | 일부 조치 · Open | 다음 셀에서 종료 상태와 기한 판정을 새로 읽는다. 변경 receipt의 적용 시각은 여전히 커밋 전 시계값을 사용한다. 아래 재현 참조. |
| RV-340 | P2 | 일부 조치 · Open | 13개 몫은 할당 전에 확보한다. 이력 밖 셀을 호출자가 쥔 경우도 계수에 남는다. 실제 명령 자리가 가득 차고 13개 몫에는 여유가 있으면 새 셀과 영수증 버퍼를 할당한 뒤 `Busy`를 반환한다. 아래 재현 참조. |
| RV-341 | P2 | 조치 확인 | Apple의 48 B condvar와 계수 `Arc`가 산식에 들어갔다. **미확인** macOS 실제 할당량. 상수의 기본 feature 빌드 문제는 신규 RV-347이다. [예약](../../../crates/dot-logger/src/logger/switch.rs#L340), [상수](../../../crates/dot-logger/src/sync.rs#L18) |
| RV-342 | P2 | 조치 확인 | `--bless` 없이 52/60·스냅샷·레시피·README 비교를 모두 통과했다. [표면 스냅샷](../../../tests/api-surface/logger.txt#L294) |
| RV-343 | P2 | 조치 확인 | 경합 훅의 도달과 정지에 10 s 상한이 있고, 취소 승리와 host 승리를 각기 통제한다. 무작위 경쟁은 승자 분포 대신 결과 일관성을 검사한다. 관련 Linux 시험이 통과했다. [훅 대기](../../../crates/dot-logger/src/logger/switch.rs#L403), [경합 시험](../../../crates/dot-logger/src/logger/switch_tests.rs) |
| RV-344 | P3 | 조치 확인 | CAS 전에 만든 receipt는 비공개 준비이며, 취소 시 읽히거나 이력에 들어가지 않는다는 코드·계약·결정적 시험을 확인했다. [계약](../../03_design_artifacts/interface_contract.md#L1782), [같은 상태 분기](../../../crates/dot-logger/src/logger/switch.rs#L505) |
| RV-345 | P3 | 조치 확인 | 단일 활성 구독 수를 읽는다. 실제 client 시험에서 가입 1, 해지 0 및 재개 경계를 검증했다. [활성 계수](../../../crates/dot-logger/src/adapters/remote/ledger.rs#L561), [실제 구독 시험](../../../crates/dot-logger-client/tests/tc_015_network.rs#L693) |
| RV-346 | P3 | 일부 조치 · Open | rustdoc·CHANGELOG의 반환형·OFF 및 버퍼 설명은 고쳤다. API §25.4에 남은 상태 접근 예시와 취소·턴 처리 문구는 아래 참조. |
| RV-347 | P2 | 신규 · Open | `CONDVAR_BYTES`가 `remote` 없는 기본 feature에서 미사용이라 Clippy `-D warnings`가 실패한다. 아래 실행 근거 참조. |

### RV-336 후속 — condvar가 잠금을 다시 잡을 때 반환 상한을 넘긴다

**[리뷰어]** `try_lock`에 성공하면 호출자는 `Condvar::wait_timeout(g, wait)`로 들어간다. condvar는 잠금을 놓고 기다린 뒤, 대기 시간이 끝났더라도 같은 Mutex를 다시 잡아야 반환한다. Linux 독립 재현에서 기한 60 ms인 셀을 기다리는 스레드가 condvar에 들어간 것을 확인한 뒤 다른 스레드가 깨우기 Mutex를 잡았다. 180 ms 동안 셀은 `Pending`이고 호출자는 반환하지 않았다. 잠금을 놓자 `Timeout`이 반환됐다. 기존 시험은 호출자가 시작되기 전에 깨우기 잠금을 잡으므로 `try_lock` 실패 후 재확인만 검사한다. [호출자 대기](../../../crates/dot-logger/src/logger/switch.rs#L646), [기존 시험](../../../crates/dot-logger/src/logger/switch_tests.rs#L563), [Rust Condvar 계약](https://doc.rust-lang.org/std/sync/struct.Condvar.html#method.wait_timeout)

제출에서 큐를 잡은 채 `processing`을 기한까지 반복 시도하는 경로도 host의 큐 진입을 막는다. 큐가 4개 미만이면 처리 중 셀을 더해도 5개 미만이므로 현재 용량 검사에서 `processing`을 읽을 이유가 없다. 깨우기는 타임아웃 뒤에 공유 Mutex 재획득이 필요 없는 방식으로 바꾸고, 대기 진입 **뒤** 잠금이 점유되는 시험을 추가한다. [제출](../../../crates/dot-logger/src/logger/switch.rs#L613), [host 진입](../../../crates/dot-logger/src/logger/switch.rs#L470)

### RV-339 후속 — 커밋 직후 host가 멈추면 at_ns가 실제 적용보다 앞선다

**[리뷰어]** 판정용 시계를 읽은 뒤 커밋 CAS를 하고 observe를 바꿀 때 같은 `at_ns`를 쓴다. `AfterCommit` 훅에서 정지시킨 독립 재현에서 호출자는 `Committed`를 받았고, 그때 공개 상태와 실제 observe는 아직 OFF였다. 초기 시각에서 약 160.46 ms에 host를 풀었지만 반환된 영수증의 `at_ns`는 약 0.084 ms였다. §25.4는 적용 시각으로 정의한다. 기한 판정용 시각과 ⑥의 실제 적용 시각을 따로 채취하고, 커밋 직후 정지 시험에서 그 차이를 확인한다. [판정 시각](../../../crates/dot-logger/src/logger/switch.rs#L499), [커밋·적용](../../../crates/dot-logger/src/logger/switch.rs#L519), [receipt 계약](../../03_design_artifacts/interface_contract.md#L1766)

### RV-340 후속 — 명령 자리 5개가 꽉 차도 임시 셀을 할당한다

**[리뷰어]** 13개 계수 몫을 받으면 제출은 `Arc<Cell>`과 `Vec`을 먼저 만든다. 이후에야 큐 용량을 검사한다. 빈 이력으로 시작해 커밋한 셀 한 개를 정지시키고 큐 네 개를 채운 뒤, 생산자 2개인 스위치에 여섯 번째 명령을 냈다. 스레드별 할당 계수는 `Err(Busy)`를 반환하기 전에 할당 2회를 기록했다. 기존 13개 포화 시험은 이 경로를 지나지 않는다. 13개 상한 조치는 유지하고, 명령 자리의 입장 실패도 셀과 버퍼 확보 전에 판정한다. 큐 4 + 처리 중 1에 이력 여유가 있는 경우 할당 0을 단언한다. [할당과 큐 검사](../../../crates/dot-logger/src/logger/switch.rs#L589), [13개 시험](../../../crates/dot-logger/src/logger/switch_tests.rs#L685), [Busy 계약](../../03_design_artifacts/interface_contract.md#L1776)

### RV-346 후속 — 상태 조회와 큐 처리 설명을 실제 계약에 맞춘다

**[리뷰어]** §25.4의 `SwitchStatus` 행은 여전히 이름과 `Option`을 생략한 `output_state().epoch`를 쓴다. 같은 절의 「취소된 셀」 행은 호출자가 큐에서 제거한다고 설명하는 것으로 읽힌다. 수정된 명령 경로에 맞춰 host 또는 다음 제출이 제거한다고 명시한다. `serve`에서 제한하는 것은 시작 큐 **길이**다. 취소 한 개와 유효 요청 한 개로 길이가 2일 때 첫 `step`이 취소 셀을 건너뛰고 유효 요청을 처리했다. 그 사이 보충한 명령을 두 번째 `step`이 같은 호출에서 적용하는 것을 재현했다. 진입 시점의 명령 집합이 계약이면 이를 식별해 제한하고, 처리 개수만 계약이면 API와 코드 주석을 그에 맞춘다. [API 표](../../03_design_artifacts/interface_contract.md#L1769), [취소 셀 설명](../../03_design_artifacts/interface_contract.md#L1784), [`serve`와 `step`](../../../crates/dot-logger/src/logger/switch.rs#L466)

### RV-347 신규 — 기본 feature Clippy에서 CONDVAR_BYTES가 미사용이다

**[리뷰어]** 상수는 항상 컴파일되고, 유일한 사용처인 스위치는 `remote`에서만 컴파일된다. Linux에서 Rust 1.96.0과 1.85.0의 `clippy --locked -p dot-logger --all-targets -- -D warnings`가 모두 `sync.rs:22`의 `dead_code`로 종료 코드 101을 반환했다. `remote`를 쓰지 않는 레시피에서도 동일 경고가 출력됐다. 상수의 feature 조건을 사용처와 일치시키고 두 Rust의 기본 feature Clippy를 다시 실행한다. [상수](../../../crates/dot-logger/src/sync.rs#L18), [스위치 feature](../../../crates/dot-logger/src/logger/mod.rs#L90)

### 독립 검증

Linux Rust 1.96.0에서 `remote,config-file`의 logger 시험 78개·옵션 파일 시험 29개와 `remote`의 실제 client 구독 시험 1개가 통과했다. fmt 및 범위 diff 공백 검사와 공개 표면 통합 가드도 통과했다. 고정 커밋의 스위치 코드를 저장소 밖에서 실행해 condvar 재획득, 적용 시각 지연, 큐 포화 할당, 취소 후 같은 턴 보충을 각각 재현했다. **미확인** macOS·Windows 실기, 전체 feature 행렬 및 돌연변이 12종의 개별 재실행. [개발 검증 기록](../verification_evidence.md#ev-159)

### 처리담당 (개발 세션) — 1차 재확인 조치

| ID | 판정 | 조치 | 검증 근거 |
|---|---|---|---|
| RV-336 | 수용 | condvar·깨우기 잠금 삭제. 호출자는 셀에 자기 스레드를 등록하고 `park_timeout`(10 ms 재확인), host는 셀 종결·`host_exited` 때 `unpark` — 대기 중 재획득할 공유 잠금이 없다. 제출은 큐 잠금만 `lock_until`로 잡고 처리 중 자리를 읽지 않는다(큐 ≤ 4 ⇒ 미종결 ≤ 5) | `a_held_lock_does_not_extend_the_callers_bound` 둘째 부분: 호출자가 대기에 들어간 것을 확인한 **뒤** 큐·처리 중·이력 잠금을 모두 쥠 → 기한 60 ms + 유예 안 `Timeout`. 돌연변이 13(대기 중 이력 잠금) 검출 |
| RV-339 | 수용 | ⑤에서 커밋(·`AfterCommit` 훅) 뒤 실제 적용 직전에 시계를 다시 읽어 receipt `at_ns`로 쓴다. 판정 시각은 기한 판정에만 | 모델 `each_command_reads_closing_and_the_clock_anew`(판정 100 → `at_ns` 101, 시계 3회), facade `a_committed_command_is_applied_once_when_the_host_resumes`(`at_ns ≥` 풀어 준 시각). 돌연변이 14 검출 |
| RV-340 | 수용 | 제출 순서: 큐 잠금 → 종결 셀 정리 → 큐 4면 `Busy` → 셀 몫 확보(없으면 `Busy`) → 큐 잠금 아래에서 셀 생성(할당 2회) → 넣기 | `a_full_queue_is_busy_without_allocating`(큐 4 + 처리 중 1, 몫 여유 → `Busy`·할당 0), `the_host_side_settles_a_change_without_allocating`(host 할당 0). 돌연변이 15 검출 |
| RV-346 | 수용 | §25.4 `SwitchStatus` 행(`output_state(name)`의 `Some(state).epoch`), 명령 경로 행(대기 방식·`Busy` 조건), host 처리 행(상한 = 시작 길이 개수 — 건너뛴 종결 셀 자리만큼 새 요청이 같은 턴에 처리될 수 있음을 명시), 취소된 셀 행(host·다음 제출이 치움), 메모리 행. `serve` rustdoc 같은 내용 | 문서 대조 |
| RV-347 | 수용 | condvar를 없애 `CONDVAR_BYTES` 자체를 삭제(RV-341의 condvar 몫도 함께 해소) | `cargo clippy --locked -p dot-logger --all-targets -- -D warnings`(기능 없음·`remote`) 1.85.0·1.96.0 경고 0. 두 Rust 워크스페이스 각 944 Pass |

## 6. 2차 재확인 (2026-12-07)

**Conditional.** 로컬 `main`의 `6d063ac..11723c3`(코드 `94666e8`)에서 직전 잔여 5건 중 4건의 조치를 확인했다. RV-336 잔여와 신규 RV-348을 합해 **P1 1건 · P2 1건 · P3 0건**이다. 큐 포화의 할당은 없어졌으나, 정상 제출의 할당이 지연되면 제출자와 host가 함께 정지한다. 스위치 대기는 애플리케이션이 먼저 설정한 깨우기 토큰도 소비할 수 있다.

| ID | 중요도 | 판정 | 재확인 근거 |
|---|---|---|---|
| RV-336 | P1 | 일부 조치 · Open | 대기 중 condvar 재획득과 제출 시 처리 중 자리 잠금은 제거됐다. 공유 잠금을 쥔 상태에서도 이미 대기 중인 호출자는 `Timeout`을 반환한다. 제출에서 큐 잠금을 쥔 채 allocator가 멈추면 호출자 기한과 host 진행이 함께 지연된다. 아래 재현 참조. |
| RV-339 | P2 | 조치 확인 | 판정 시각은 기한 비교에 쓰고, 적용 시각은 커밋 뒤 정지 훅을 지난 다음 읽는다. 모델에서 판정 100·적용 101, facade에서 정지 해제 시점 이상의 receipt를 검증했다. [적용](../../../crates/dot-logger/src/logger/switch.rs#L530), [실제 host 시험](../../../crates/dot-logger/src/logger/tests.rs#L1663) |
| RV-340 | P2 | 조치 확인 | 큐 4개 + 처리 중 1개에서 13개 몫에 여유가 있어도 `Busy` 할당은 0이다. 13개 제한과 host에서 변경을 적용할 때 할당 0도 시험으로 확인했다. [입장 순서](../../../crates/dot-logger/src/logger/switch.rs#L606), [할당 시험](../../../crates/dot-logger/src/logger/switch_tests.rs#L729) |
| RV-346 | P3 | 조치 확인 | `output_state(name)`의 `Some` 처리, 취소 셀의 회수 주체, 시작 큐 길이만큼 처리하는 규칙을 API와 코드 주석에 맞췄다. [API §25.4](../../03_design_artifacts/interface_contract.md#L1769), [host 처리 주석](../../../crates/dot-logger/src/logger/switch.rs#L472) |
| RV-347 | P2 | 조치 확인 | 제품 스위치에서 condvar와 `CONDVAR_BYTES`가 제거됐다. 독립 실행한 기본 feature Clippy가 Rust 1.85.0과 1.96.0에서 모두 통과했다. [잠금 예약](../../../crates/dot-logger/src/logger/switch.rs#L348), [공통 잠금 상수](../../../crates/dot-logger/src/sync.rs#L12) |
| RV-348 | P2 | 신규 · Open | 스위치가 호출 스레드의 `park` 토큰을 애플리케이션과 공유한다. 스위치가 다른 코드에 전달된 토큰을 소비할 수 있다. 아래 재현 참조. |

### RV-336 후속 — 큐 잠금 아래의 할당 지연이 반환 상한과 host 진행을 함께 막는다

**[리뷰어]** `submit`은 큐 잠금을 잡은 채 receipt 버퍼, 예열된 receipt Mutex와 `Arc<Cell>`을 만든다. 할당 크기가 작아도 allocator의 대기 시간 상한은 없다. host는 다음 dispatcher 턴과 종료 정산 전에 `serve`에서 같은 큐 잠금을 잡는다. 고정 커밋의 `Switch::set`을 사용한 Linux 독립 재현에서 제출 스레드의 첫 할당을 180 ms 멈췄다. 기한 60 ms인 호출과 큐를 읽으려던 host 작업이 모두 그동안 반환하지 않았고, 할당을 풀고 나서 호출자가 `Timeout`으로 돌아왔다. 앞선 시험은 이미 제출이 끝난 호출이 큐 잠금과 독립적으로 반환하는 경우를 검사한다. [제출](../../../crates/dot-logger/src/logger/switch.rs#L606), [host 진입](../../../crates/dot-logger/src/logger/switch.rs#L478), [분배 뒤 호출](../../../crates/dot-logger/src/logger/host.rs#L707), [API 반환 계약](../../03_design_artifacts/interface_contract.md#L1763)

정상 제출에 필요한 저장 공간을 시작 때 확보하는 등 호출 기한 안의 할당 대기와 host에 대한 잠금 전파를 함께 제거한다. 자리가 가득 찼을 때의 무할당 `Busy`와 살아 있는 셀의 13개 상한도 함께 검증한다.

### RV-348 신규 — 스위치 대기가 애플리케이션의 깨우기 토큰을 소비한다

**[리뷰어]** Rust의 `park_timeout`은 스레드당 하나인 토큰을 소비한다. `set_output_enabled`를 호출하는 관리 스레드는 라이브러리가 소유하지 않는다. Linux 독립 재현에서 애플리케이션이 현재 스레드를 먼저 `unpark`한 뒤, 큐에 제출된 스위치 명령이 30 ms 기한으로 `Timeout`되게 했다. 직후 애플리케이션의 `park_timeout(80 ms)`는 약 80.5 ms 대기했다. 대조 실행에서 같은 스레드를 `unpark`하고 애플리케이션이 바로 기다리면 즉시 반환했다. 스위치가 별도 동기화에 쓰일 깨우기를 소비하면, 그 코드의 대기가 지연되거나 다음 깨우기를 계속 기다릴 수 있다. 명령 단위로 격리된 깨우기와 기한 확인을 사용하고 애플리케이션의 토큰이 보존되는지 검증한다. [스위치 대기](../../../crates/dot-logger/src/logger/switch.rs#L693), [Rust park 토큰 계약](https://doc.rust-lang.org/std/thread/fn.park.html#park-and-unpark)

### 독립 검증

Linux Rust 1.96.0의 `remote,config-file` logger 시험 80개, Rust 1.85.0의 `remote` 스위치 필터 25개, 두 Rust의 패키지 기본 feature Clippy(`--all-targets -- -D warnings`)와 공개 표면 52/60 통합 가드가 통과했다. 저장소 밖에서 고정 커밋의 스위치 코드를 실행해 할당 지연과 깨우기 토큰 소실을 재현했다. **미확인** macOS·Windows 실기, 전체 feature 행렬 및 돌연변이 15종의 개별 재실행. [개발 검증 기록](../verification_evidence.md#ev-159)

### 처리담당 (개발 세션) — 2차 재확인 조치

| ID | 판정 | 조치 | 검증 근거 |
|---|---|---|---|
| RV-336 | 수용 | 셀 13개·receipt(원자 필드)·경계 버퍼를 시작 때 만들고, 제출은 큐 잠금 아래에서 빈 셀(`Arc::strong_count == 1`, 재사용 전 Acquire fence)을 골라 필드만 다시 쓴다. 제출·host·조회 모두 실행 중 할당 0, receipt 읽기 잠금 없음 | `a_submit_takes_a_prebuilt_cell_without_allocating`(성공 제출 할당 0), `a_full_queue_is_busy_without_allocating`, `the_host_side_settles_a_change_without_allocating`, `live_cells_are_bounded_before_allocation`(13개 상한) |
| RV-348 | 수용 | 대기는 1 ms마다 셀 상태를 다시 읽는 `sleep` 재확인 — 잠금·park 토큰을 쓰지 않는다(host의 `unpark`도 삭제) | `a_switch_call_keeps_the_callers_park_token`(앱이 먼저 `unpark` → 스위치 `Timeout` → 앱의 `park_timeout(2 s)` 즉시 반환). 대기를 `park_timeout`으로 되돌린 돌연변이 검출 |

두 Rust 워크스페이스 각 946 Pass, Clippy(`-p dot-logger` 기능 없음 포함)·rustdoc 0, 통합 가드 52/60. 3차 재확인은 Human 지시로 다음 세션에 요청한다(이 조치는 재확인 전 push).

### 처리담당 (개발 세션) — main CI 실패 조치 (2026-12-08, 3차 재확인 범위에 추가)

2차 재확인 조치를 재확인 전에 push한 main run [`47851855730`](https://github.com/lim8603/dot-logger/actions/runs/47851855730)(`fe095d8`)이 실패했다. 실패 작업 4개 — macOS contracts 2개(1.85.0·1.96.0), audit 1개, macOS exchange-read 1개(러너 부족 취소). 앞의 두 원인을 같은 커밋에서 고쳤다.

| 구분 | 원인 | 조치 | 검증 근거 |
|---|---|---|---|
| macOS 할당 시험 | `the_host_side_settles_a_change_without_allocating`가 macOS 두 Rust에서 할당 1건으로 실패했다(Linux·Windows는 통과). 시험 전용 `Hooks`가 `#[derive(Default)]`라서 `armed` 잠금이 예열되지 않았다. host `step`의 첫 `hook(At::BeforeDecision)`이 이 잠금을 처음 잡을 때 Apple `pthread_mutex_t`를 할당한다(`crate::sync`). 스위치 자체 잠금은 이미 `warm_mutex`라서 제출 할당 시험은 통과했다. 제품 빌드에는 `Hooks`가 없다. 같은 증상 세기: `test_alloc::allocations` 사용처 3개 파일(`switch_tests`·`ledger_tests`·`loss_file`) 중 측정 구간에서 시험 전용 잠금을 잡는 곳은 이 한 곳 | `Hooks`에 수동 `Default` — `armed`·`gate` 잠금을 `warm_mutex`로 만든다 | 브랜치 `task-052-s1-ci-fix`(`6c33e33`) 수동 CI run [`48029274274`](https://github.com/lim8603/dot-logger/actions/runs/48029274274) — 결과는 개발 세션이 이 줄에 적는다 |
| audit | `serde_json` 1.0.154에 새 공지 `RUSTSEC-2026-0649`(RawValue 검증 누락)·`RUSTSEC-2026-0650`(스택 넘침) | `Cargo.lock`만 1.0.157로(`cargo update -p serde_json`, Rust 1.85 호환 최신). `pin-project-lite` yank(`b052dae`)와 같은 방식 | 로컬 `cargo audit` 취약점 0 — 허용 경고는 `paste`(RUSTSEC-2024-0436)만 |

로컬: fmt, Clippy `-D warnings` 6조합(두 Rust), rustdoc 0, 두 Rust 워크스페이스 각 946 Pass·5 ignored, feature 행렬 23/23. 코드 커밋 `6c33e33`([EV-159](../verification_evidence.md#ev-159) 끝 항목). **미확인:** macOS 실기 — 이 PC에서는 Apple 잠금 할당이 재현되지 않는다(`MUTEX_BYTES` 0).

## 7. 3차 재확인 (2026-12-08)

**Conditional.** `task-052-s1-ci-fix`의 `0650c66..635be49`(코드 `4aa76c1`·`6c33e33`)에서 2차 잔여 두 건의 조치를 확인했다. 신규 **P1 1건 · P2 1건 · P3 0건**이다. 제출 중 큐 잠금 아래의 할당과 애플리케이션 깨우기 토큰 소비는 해소됐다. 성공 반환은 여전히 영수증 경계 벡터를 할당하며, 1 ms는 대기 요청 길이로만 성립한다.

| ID | 중요도 | 판정 | 재확인 근거 |
|---|---|---|---|
| RV-336 | P1 | 조치 확인 | 시작 때 만든 셀·경계 버퍼를 사용한다. 측정한 성공 제출은 할당 0이며 취소 대기는 공유 잠금을 잡지 않는다. 성공 영수증 반환에서 호출자만 지연되는 경로는 RV-349에서 다룬다. [제출](../../../crates/dot-logger/src/logger/switch.rs#L631), [시험](../../../crates/dot-logger/src/logger/switch_tests.rs#L764) |
| RV-337 | P1 | 조치 유지 | 시작 큐 길이만큼만 처리하는 시험이 통과했다. [host 반복](../../../crates/dot-logger/src/logger/switch.rs#L513) |
| RV-338 | P2 | 조치 유지 | 공개 epoch·enabled가 한 원자 값에 게시되며 관련 시험이 통과했다. [게시](../../../crates/dot-logger/src/logger/switch.rs#L579) |
| RV-339 | P2 | 조치 유지 | 커밋 뒤 채취한 적용 시각을 원자 영수증에 쓴다. 모델 및 facade 시험이 통과했다. [적용](../../../crates/dot-logger/src/logger/switch.rs#L573) |
| RV-340 | P2 | 조치 확인 | 셀은 13개(큐 4 + 처리 중 1 + 이력 8)를 한 번 만들며 외부 참조가 없어야 재사용한다. 포화·반납·예약 시험이 통과했다. 결과로 넘기는 `Vec`은 RV-349 참조. [예약](../../../crates/dot-logger/src/logger/switch.rs#L373), [포화 시험](../../../crates/dot-logger/src/logger/switch_tests.rs#L702) |
| RV-341 | P2 | 조치 유지 | 제품 스위치에 condvar가 없으며 Apple 예열 잠금 4개 몫을 예약한다. Apple 할당 바이트 실측은 미확인이다. [예약·생성](../../../crates/dot-logger/src/logger/switch.rs#L373) |
| RV-342 | P2 | 조치 유지 | 직전 회차의 표면 조치를 유지한다. 이번 diff에 표면 스냅샷·공개 시그니처 변경이 없다. |
| RV-343 | P2 | 조치 유지 | 양쪽 CAS 승리, 종료, 이력 이관 시험이 Linux에서 통과했다. [스위치 시험](../../../crates/dot-logger/src/logger/switch_tests.rs) |
| RV-344 | P3 | 조치 유지 | 패자의 준비 값은 비공개다. `Applied`를 본 Acquire 읽기 이후에만 영수증을 복사하며, 패자가 만든 값을 읽는 경로는 없다. [쓰기](../../../crates/dot-logger/src/logger/switch.rs#L548), [읽기](../../../crates/dot-logger/src/logger/switch.rs#L679) |
| RV-345 | P3 | 조치 유지 | 활성 구독 수를 읽는 facade와 hub 구현은 이번 diff 밖이다. |
| RV-346 | P3 | 조치 유지 | `Some(state)` 조회, 큐 회수 주체, 턴당 처리 수 설명이 유지된다. 이번 diff의 버퍼·대기 설명은 RV-349·350 참조. [API §25.4](../../03_design_artifacts/interface_contract.md#L1769) |
| RV-347 | P2 | 조치 유지 | Rust 1.85.0의 패키지 기본 feature Clippy가 통과했다. |
| RV-348 | P2 | 조치 확인 | `sleep`은 park 토큰을 쓰지 않으며, 애플리케이션이 먼저 설정한 토큰이 남는 시험이 통과했다. [대기](../../../crates/dot-logger/src/logger/switch.rs#L725), [토큰 시험](../../../crates/dot-logger/src/logger/switch_tests.rs#L779) |
| RV-349 | P1 | 신규 · Open | 성공 응답의 `boundary` 할당만 지연시켜도 호출자가 기한 + 100 ms를 넘긴다. |
| RV-350 | P2 | 신규 · Open | 1 ms sleep의 실제 대기가 더 길어져 완료 관측과 유예 종료가 늦어질 수 있다. |

### 셀 재사용과 CI 조치 확인

- 큐 잠금이 셀 선택과 최초 참조 발급을 직렬화한다. 이후 참조 복제는 큐·처리 중 자리·이력에 있는 살아 있는 참조에서만 시작하며 `Weak<Cell>` 경로가 없다. 이전 제출의 참조 증가가 큐 잠금 해제 전에 일어나므로 후속 제출은 이전 세대의 시작 전 계수 1을 읽을 수 없다. 계수 1을 읽고 Acquire fence를 지나면 마지막 Release 감소 이전의 접근과 순서가 잡힌다. 조회가 ID를 비교해 `Arc`를 얻은 뒤에는 결과를 복사할 때까지 셀이 재사용되지 않는다. 명령 재사용에서 ABA 경로를 찾지 못했다. 예약은 셀 13개와 각 셀의 경계, 슬롯의 참조, host 작업용 경계 한 벌과 잠금 4개를 포함한다. 이력에서 밀려난 셀을 호출자가 쥐고 있으면 그 셀은 계속 13개에 포함된다. [슬롯 선택](../../../crates/dot-logger/src/logger/switch.rs#L631), [조회](../../../crates/dot-logger/src/logger/switch.rs#L732), [예약](../../../crates/dot-logger/src/logger/switch.rs#L373)
- macOS 할당 1건은 시험 경로의 첫 `Hooks.armed` 잠금과 일치한다. 측정 전에 `submit`은 큐를 쓰고, 측정 중 첫 `BeforeDecision`은 예전 `Default`가 만든 `armed`를 처음 잡는다. 이 시험은 훅을 걸지 않아 `gate`와 condvar에 진입하지 않는다. Apple의 Rust Mutex는 첫 접근에 boxed pthread 상태를 만들며, 새 `Default`는 두 잠금을 측정 전에 예열한다. 제품에서는 훅이 컴파일되지 않으며 스위치 잠금 4개는 모두 생성 시 예열된다. 실제 host의 스위치 대상은 dispatcher 플래그와 경계 배열을 접근한다. `test_alloc::allocations` 9곳도 확인했다. `switch_tests` 3곳 중 시험 훅을 실행하는 측정은 이 1곳이다. `ledger_tests` 1곳은 원자 게시 스냅샷, `loss_file` 5곳은 준비된 샘플러·writer 경로다. 같은 첫 잠금 패턴은 발견하지 못했다. [측정 구간](../../../crates/dot-logger/src/logger/switch_tests.rs#L748), [훅](../../../crates/dot-logger/src/logger/switch.rs#L319), [제품 대상](../../../crates/dot-logger/src/logger/host.rs#L876), [Rust 1.85 pthread Mutex](https://github.com/rust-lang/rust/blob/1.85.0/library/std/src/sys/sync/mutex/pthread.rs#L11-L31)
- 두 RustSec 공지의 수정 범위는 모두 `>=1.0.157`이다. 잠금 파일이 1.0.157을 선택하며 배포판 manifest의 `rust-version`은 1.71이다. Rust 1.85.0에서 해당 crate의 잠금 버전 빌드 확인이 통과했다. 로컬 audit는 취약점 0, 허용한 `paste` 미유지보수 경고 1건이었다. [Cargo.lock](../../../Cargo.lock#L1267), [RUSTSEC-2026-0649](https://rustsec.org/advisories/RUSTSEC-2026-0649.html), [RUSTSEC-2026-0650](https://rustsec.org/advisories/RUSTSEC-2026-0650.html)

### RV-349 신규 — 성공 영수증 할당이 호출자의 반환 상한을 넘긴다

**[리뷰어]** `Applied`에서 `wait`는 `Cell::receipt()`가 원자 경계를 새 `Vec<u64>`로 모은 뒤 결과를 반환한다. `switch_status`의 `Applied`도 같은 할당을 한다. 성공 제출과 host 할당 시험은 이 복사 전에 측정을 끝낸다. 고정 커밋의 `Switch::set`으로 생산자 7개, 기한 60 ms에서 호출자 스레드의 56 B 할당만 가로막았다. 호출자는 기한 + 유예인 160 ms를 넘겨 184.180 ms에 성공을 반환했고, 그 사이에 두 번째 명령은 epoch 2를 게시했다. 따라서 큐 잠금 전파를 제거한 조치는 유효하며 성공 응답의 반환 상한은 별도로 지켜야 한다. API §25.4의 「실행 중 할당 0」과 「호출자가 제출 때 버퍼 확보」도 실제 경로와 어긋난다. 성공 반환의 경계 저장 공간을 기한이 적용되는 구간 안에서 새로 할당하지 않는 방법을 정하고, 제출·host·성공 반환·성공 조회를 각각 측정한다. [경계 복사](../../../crates/dot-logger/src/logger/switch.rs#L208), [성공 반환](../../../crates/dot-logger/src/logger/switch.rs#L687), [성공 조회](../../../crates/dot-logger/src/logger/switch.rs#L755), [API 반환·메모리 계약](../../03_design_artifacts/interface_contract.md#L1763)

### RV-350 신규 — 1 ms 재확인에 실제 시간 상한이 없다

**[리뷰어]** `sleep(min(1 ms, 남은 시간))`은 요청 시간을 제한한다. Rust는 스케줄링·플랫폼 때문에 더 오래 잘 수 있음을 명시한다. 완료 또는 host 종료가 sleep 직후 발생하면 다음 실행까지 관측이 늦어지며, 유예 끝까지 요청한 sleep의 초과분은 기한 + 100 ms 뒤로 이어진다. Linux에서 1 ms sleep 100회는 최소/p50/p99/최대 1,062/1,065/1,199/1,267 µs였고, host를 가동하지 않은 기한 200 µs 스위치 100회는 262/265/390/397 µs에 `Timeout`을 반환했다. 별도 실행에서 커밋 뒤 host 적용을 멈추면 기한 40 ms + 유예 100 ms인 호출은 140.063 ms에 `Committed`를 반환했다. 기존 EV-143의 1 ms sleep p50은 Windows 약 1.53 ms, macOS 러너 약 11.04 ms였다. [대기](../../../crates/dot-logger/src/logger/switch.rs#L725), [EV-143](../verification_evidence.md#ev-143), [Rust sleep 계약](https://doc.rust-lang.org/std/thread/fn.sleep.html)

Linux에서 host 없는 1초 대기 네 건에 대해 별도 `strace` 실행으로 `clock_nanosleep` 3,546회, 추적기 없는 실행에서 사용자 CPU 0.01 s와 커널 CPU 0.03 s가 관측됐다. 블로킹 대기에는 매회 타이머 호출과 재스케줄 비용이 따른다. Windows의 Rust 1.85.0은 고해상도 경로에서 sleep마다 타이머 핸들을 만들고 닫는다. OS별 수치와 공개 계약에 맞춰 깨우기 방식을 검증한다. API와 MS-013 §5.6의 host 종료 시 대기자를 즉시 깨운다는 설명도 실제 동작에 맞춰 정리한다. [종료 표시](../../../crates/dot-logger/src/logger/switch.rs#L414), [Windows 타이머](https://github.com/rust-lang/rust/blob/1.85.0/library/std/src/sys/pal/windows/time.rs#L208-L242)

### 독립 검증

| 실행 | 결과 |
|---|---|
| `cargo test -p dot-logger --features remote --lib switch` | Rust 1.96.0에서 27개 통과 |
| `cargo +1.85.0 test -p dot-logger --features remote --lib --locked switch` | 27개 통과 |
| `cargo test -p dot-logger --features remote --lib logger::tests` | Rust 1.96.0에서 41개 통과 |
| `cargo +1.85.0 clippy -p dot-logger --all-targets --locked -- -D warnings` · `cargo +1.85.0 check -p serde_json --locked` | 모두 통과 |
| `cargo audit` | 취약점 0, 허용 경고 1 |
| `cargo fmt --check` · `git diff --check 0650c66..635be49` | 모두 통과 |
| `rustc +1.96.0 --edition=2024`로 임시 검증 프로그램 빌드·실행, `/usr/bin/time` · `strace -f -c -e clock_nanosleep,nanosleep` | 저장소 밖에서 `635be49`의 제품 `switch.rs`·`sync.rs`와 `budget::later`를 사용했다. RV-349의 할당 지연과 RV-350의 Linux sleep·호출자 대기 표본을 확인했다. |

**미확인** macOS·Windows에서 현재 코드의 대기 시간 및 Apple 잠금 할당 실측, 전체 feature 행렬과 돌연변이 개별 재실행. 18:30 KST에 `gh run view 48029274274`로 `6c33e33`의 브랜치 CI를 확인했다. audit와 macOS exchange 읽기·쓰기는 성공, macOS contracts 두 건은 대기열에 있었다. [브랜치 CI run 48029274274](https://github.com/lim8603/dot-logger/actions/runs/48029274274), [개발 검증 EV-159](../verification_evidence.md#ev-159)

### 처리담당 (개발 세션) — 3차 재확인 조치 (2026-12-08)

Human 결정(2026-12-08): RV-349는 **호출자 버퍼 방식**. RV-350은 반환 상한을 계약에서 「제외」하지 않는다. 라이브러리가 고칠 수 있는 것은 고치고, 고칠 수 없는 것(OS가 늦게 깨우는 시간)은 센다. 지연이 누적되지 않는다는 것은 시험으로 보인다.

| ID | 판정 | 조치 | 검증 근거 |
|---|---|---|---|
| RV-349 | 수용 | `set_output_enabled(name, enabled, deadline, boundary: &mut [u64])`·`switch_status(id, boundary: &mut [u64]) -> Result<SwitchStatus, SwitchError>`. 버퍼는 비어 있으면(받지 않음) 쓰지 않고, 길이가 `OutputState::producers`면 `Ok`/`Applied`일 때만 채운다. 그 밖의 길이는 명령을 만들기 전에 `SwitchError::BoundaryLength { producers }`를 낸다. `SwitchReceipt`에서 `boundary`를 빼고 `Copy`로 했다. 성공 반환·조회까지 호출 전체에서 할당 0. API §25.4 「호출자가 제출 때 버퍼 확보」 문구를 실제와 맞췄다 | `a_successful_call_and_its_status_allocate_nothing`(스레드 첫 호출, 예열 없이 제출·대기·영수증 할당 0, 조회 할당 0), `a_wrong_boundary_length_is_refused_before_anything`. 돌연변이: 영수증에서 Vec 복사 부활 → 검출, 길이 검사 제거 → 검출 |
| RV-350 | 수용(계측·공개) | 반환이 기한 + 100 ms를 넘으면 `OutputState::late_returns`(횟수)·`max_late`(최대 초과)에 센다. `Committed` 반환은 유예 끝을 확인한 직후라 보통 수 µs로 세어진다는 점을 rustdoc·API에 적었다. API·rustdoc의 「host가 대기자를 깨운다」를 「다음 1 ms 재확인에서 본다」로 고쳤다(RV-348 뒤 실제 동작). 대기 루프 주석의 「지연은 최대 재확인 1회」도 OS 지연이 빠진 표현이라 고쳤다. **누적 없음:** 호출마다 기한은 절대 시각 하나이고 마지막 sleep은 남은 시간만큼만이라, 넘치는 양은 마지막 sleep 한 번의 OS 지연이다. 멈춘 호출자는 셀 하나만 쥐고 잠금은 쥐지 않는다 | `late_returns_count_only_overruns_and_keep_the_largest`(주어진 시각으로 계수·최댓값), `a_return_after_the_grace_is_counted`(`Committed` 경로 ≤ 1회·< 60 ms — 거친 시계에서 같은 값을 두 번 읽을 수 있어 1회 단정은 하지 않음), `stalled_callers_do_not_delay_the_next_caller`(제출 뒤 멈춘 호출자 4개 — host가 그들 없이 정산, 다음 호출 상한 안 적용), `sequential_calls_do_not_build_up_delay`(400회 연속, 마지막 100회 p50 ≤ 처음 100회 p50 × 2 + 5 ms). 돌연변이: 호출마다 0.1 ms씩 늘어나는 지연 → 검출, 계수 끔 → 검출. **Linux 실측(400회):** p50 1.065 ms·p99 1.074 ms·최대 1.093 ms, 처음 100회 p50 1.065 ms·마지막 100회 p50 1.065 ms, 늦은 반환 0 |

로컬(`4d7d205`): fmt, Clippy `-D warnings` 6조합(워크스페이스 all-features, `-p dot-logger` 기능 없음·`remote`, 1.96.0·1.85.0) 0, rustdoc 0, 두 Rust 워크스페이스 각 **952 Pass**·5 ignored(+6), feature 행렬 23/23(19:51~20:03 KST), 통합 가드 52/60 Pass(표면 스냅샷 fmt 뒤 `--bless` — 필드·변형·시그니처 변경만). 처음 검사에서 `dot-logger-client/tests/tc_015_network.rs`의 옛 호출 2곳을 놓쳐 워크스페이스 빌드가 실패했고, 고친 뒤 처음부터 다시 돌렸다.

**미확인:** macOS·Windows의 호출 시간 분포 — 새 시험이 CI에서 돌며 상한·누적 단언은 확인하지만 숫자는 출력하지 않는다. 이전 커밋 `6c33e33`의 브랜치 CI run `48029274274`는 macOS 1.85.0 contracts Pass(할당 시험 macOS 통과), macOS 1.96.0은 러너 부족 취소 뒤 재실행 중이다.

## 8. 4차 재확인 (2026-12-08)

**Conditional.** `task-052-s1-ci-fix`의 `21f0dfe..152759b`(코드 `4d7d205`)에서 성공 반환·조회에 남았던 할당을 제거한 것을 확인했다. 지연 계측은 추가됐으며 판정·계측·정지 격리 설명에 후속 지적이 있다. 신규 **P1 0건 · P2 3건 · P3 1건**이다.

| ID | 중요도 | 판정 | 재확인 근거 |
|---|---|---|---|
| RV-336~348 | 기존 | 조치 유지 | 이번 변경은 호출자 버퍼와 지연 계수에 집중한다. 기존 스위치 회귀 시험이 두 Rust에서 통과했다. 정지 격리에 관해 새로 추가된 주장은 RV-353이다. |
| RV-349 | P1 | 조치 확인 | 성공 반환·조회에서 호출자 버퍼를 채우며 동적 할당 0이다. 빈 버퍼는 복사를 생략하고 길이 오류는 제출·조회 전에 확인한다. 범위와 예외는 아래 참조. |
| RV-350 | P2 | 계측 도입 확인 · 후속 지적 | 절대 기한과 남은 시간 기준의 대기를 확인했다. 유예 이후 관측 결과와 실제 반환 시간의 범위, 시험이 보장하는 범위는 RV-351~353 참조. |
| RV-351 | P2 | 신규 · Open | 호출자가 유예 이후에 깨어나면 그 사이 게시된 결과를 우선 반환한다. 공개 문서의 「결과는 이미 기한 안에 정해지고 전달만 늦다」와 다르다. |
| RV-352 | P2 | 신규 · Open | 반환 직전 시계 표본 뒤에 생긴 지연은 계수에서 빠진다. 기존 통합 계수 시험은 0도 통과시킨다. |
| RV-353 | P2 | 신규 · Open | 제출 중 큐 잠금을 쥔 호출자가 멈추면 host와 뒤 호출에 영향이 있다. 두 새 시험이 보여 주는 범위보다 격리·누적 방지 설명이 넓다. |
| RV-354 | P3 | 신규 · Open | CHANGELOG의 조회 반환형과 스위치 없는 logger의 길이 규칙 등 공개 설명이 실제 API와 일부 다르다. |

### 호출자 버퍼와 메모리 확인

- `Logger::set_output_enabled`의 이름 확인과 `switch_status`의 `OnceLock::get`은 할당하지 않는다. 양쪽에서 `check_out`을 통과해야 명령 제출 또는 ID 검색에 들어간다. 셀은 미리 만든 풀에 있고, 결과는 `Copy`이며, `Applied` 분기만 원자 경계를 슬라이스에 복사한다. 따라서 유효한 이름과 스위치에 대해 `Err` 경로와 조회의 `Unknown`·`Committed`·`HostFailed`가 버퍼를 쓰지 않는다. 이번 지연 재현에서도 `Err(Committed)` 시 센티널이 보존됐다. 기존 할당 계측은 첫 `Switch::set_into` 호출과 `status_into` 전체를 재지만 facade 래퍼와 다른 스레드는 계측 밖이다. 래퍼는 코드로, host는 별도 할당 시험으로 확인했다. [검증·복사](../../../crates/dot-logger/src/logger/switch.rs#L219), [제출](../../../crates/dot-logger/src/logger/switch.rs#L666), [조회](../../../crates/dot-logger/src/logger/switch.rs#L840), [호출 전체 계측 시험](../../../crates/dot-logger/src/logger/switch_tests.rs#L799)
- `OutputState::producers`와 셀 13개의 경계 및 host 경계 작업 버퍼는 같은 `plan.config().producers.len()`을 사용한다. dispatcher의 생산자별 입력 커서를 순서대로 복사하며, 실제 facade 시험에서 생산자 1개와 앞선 기록 5건 이후 경계 6을 확인했다. 추가 계수는 `size_of::<Switch>()`에 들어가고 외부 슬라이스는 호출자 소유다. API의 메모리 행과 `host_exited`의 재확인 방식은 구현과 일치한다. [시작](../../../crates/dot-logger/src/logger/mod.rs#L1469), [예약·생성](../../../crates/dot-logger/src/logger/switch.rs#L397), [dispatcher 경계](../../../crates/dot-logger/src/routing/mod.rs#L858), [facade 시험](../../../crates/dot-logger/src/logger/tests.rs#L1529), [계약](../../03_design_artifacts/interface_contract.md#L1781)

### RV-351 신규 — 유예 이후 관측한 게시 결과가 첫 반환값을 바꾼다

**[리뷰어]** `wait_into`는 먼저 셀을 읽고, `Committed` 태그일 때만 유예를 검사한다. host 종료 정산도 이 검사보다 먼저 한다. 유예 끝에 아직 커밋 상태였더라도 호출자가 깨어날 때 `Applied`면 성공을 반환하며 버퍼를 채운다. Rust의 sleep 호출을 Linux에서 가로채 고정 커밋의 호출자만 멈췄다. 기한 50 ms, 유예 끝 150 ms, host 게시 허용을 호출 시작 약 165 ms 뒤로 둔 두 실행에서 대조군은 150.216 ms에 `Err(Committed)`와 기존 버퍼 `[7]`을, 멈춘 호출자는 170.853 ms에 `Ok`와 `[42]`를 받았다. CAS로 결정되는 명령의 효과와 최초 호출자의 반환 결과를 구분하고, 유예 시점 결과를 보장하려는 계약이라면 유예를 기준으로 결과를 판정할 근거가 필요하다. OS 지연이 있더라도 원래 승인한 기한 요구를 유지한 채 이 경쟁 순서를 검증한다. [대기 분기](../../../crates/dot-logger/src/logger/switch.rs#L763), [rustdoc](../../../crates/dot-logger/src/logger/mod.rs#L1758), [계약](../../03_design_artifacts/interface_contract.md#L1763)

### RV-352 신규 — 지연 계수는 실제 반환까지의 모든 지연을 보지 못한다

**[리뷰어]** `set_into`는 결과 계산·버퍼 복사·셀 참조 해제 후 시계를 읽는다. 이후 초과량 계산, 늦은 경로의 두 원자 갱신, 함수 복귀가 남는다. 그 사이 지연은 계수에 반영되지 않는다. 반대로 시계 표본이 늦으면 앞선 경계 복사나 제출 지연도 포함되므로 OS의 sleep 깨우기만 분리한 값은 아니다. Linux에서 마지막 시계 표본을 얻은 직후 그 값을 호출자에게 돌려주기까지 150 ms를 추가했다. 기한 0인 호출은 150.373 ms에 `Timeout`을 반환했지만 `lateness()`는 `(0, 0 ns)`였다. 유예 100 ms 검사를 통과한 뒤에도 실제 복귀까지 지연될 수 있으므로 계측 기준을 공개하고 호출 실행의 가능한 마지막 표본을 사용한다. `a_return_after_the_grace_is_counted`는 `late <= 1`, `max_late < SLACK`이라 `set_into`에서 계측 연결이 끊겨도 통과한다. 실제 늦은 반환을 주입해 양의 계수와 연결을 검사한다. 유예 끝 `Committed`의 정상 초과분 역시 OS별 실측값 없이 수 µs로 일반화하기 어렵다. [계측 위치](../../../crates/dot-logger/src/logger/switch.rs#L672), [계수 시험](../../../crates/dot-logger/src/logger/switch_tests.rs#L924), [필드 설명](../../../crates/dot-logger/src/logger/switch.rs#L143), [계약](../../03_design_artifacts/interface_contract.md#L1769)

### RV-353 신규 — 멈춘 호출자 격리와 지연 누적 설명이 검증 범위를 넘는다

**[리뷰어]** `stalled_callers_do_not_delay_the_next_caller`는 제출을 끝낸 뒤 셀 참조 네 개를 쥔 경우만 검증한다. 잠금을 쥔 채 멈추는 지점은 만들지 않는다. 호출자가 `submit`의 큐 잠금을 잡은 뒤 선점되면 host의 `serve`·`step`은 같은 잠금에서 멈춘다. 다음 호출은 그 잠금을 잡을 때까지 지연되거나, 기존 보유 잠금 시험처럼 기한 후 `Timeout`한다. 잠금 밖에서 정지한 호출자와 제출 중 정지한 호출자의 영향을 명시하고 검증한다. [제출 임계 구역](../../../crates/dot-logger/src/logger/switch.rs#L709), [host 진입](../../../crates/dot-logger/src/logger/switch.rs#L562), [보유 잠금 시험](../../../crates/dot-logger/src/logger/switch_tests.rs#L568), [정지 시험](../../../crates/dot-logger/src/logger/switch_tests.rs#L850)

400회 시험은 모두 5초 기한을 준 정상 성공 호출의 처음과 마지막 100회 중앙값을 비교한다. Linux에서 처음/마지막 중앙값 1.065/1.064 ms와 늦은 반환 0을 다시 확인했다. 이 결과로 유예 끝 또는 여러 차례 늦게 깨어나는 경우의 지연을 판정할 수는 없다. 절대 기한을 매번 적용하므로 타이머 요청 기간들의 합으로 기한이 늘어나지 않는다는 설명은 맞다. 「초과분은 마지막 sleep 한 번의 OS 지연」이라는 문구에는 sleep 외의 선점·처리 및 RV-352의 측정 경계가 빠져 있다. 요구한 검증이 유예 경로까지라면 같은 호출 안의 과도한 재확인 지연과 다음 호출의 독립 기한을 통제한 표본으로 보인다. [순차 시험](../../../crates/dot-logger/src/logger/switch_tests.rs#L877), [절대 기한 대기](../../../crates/dot-logger/src/logger/switch.rs#L763), [계약](../../03_design_artifacts/interface_contract.md#L1776)

### RV-354 신규 — 조회 반환형과 버퍼 예외 설명을 맞춘다

**[리뷰어]** CHANGELOG는 `switch_status`를 `SwitchStatus` 반환으로 표기하지만 호출자는 `Result<SwitchStatus, SwitchError>`를 받는다. 상태 조회 rustdoc의 길이 규칙에는 스위치 없는 logger에서 슬라이스 길이와 무관하게 `Ok(Unknown)`을 반환하는 예외가 없다. 다른 logger에서 받은 불투명 ID로 이 경로에 들어갈 수 있으므로 ID의 적용 범위와 예외를 명시한다. `set_output_enabled`의 첫 설명은 여전히 영수증에 `boundary`가 있는 것으로 읽히고, `Committed` 변형 설명은 host가 epoch 게시 후 종료하면 `Applied`가 되는 경우를 빠뜨린다. 공개 문구와 예시를 시그니처 및 정산 조건에 맞춘다. MS-013 §5.6과 ADR-019의 초기 시그니처에는 최신 API §25.4를 가리키는 갱신 주석이 필요하다. [CHANGELOG](../../../CHANGELOG.md#L105), [조회 rustdoc·분기](../../../crates/dot-logger/src/logger/mod.rs#L1823), [영수증 설명](../../../crates/dot-logger/src/logger/mod.rs#L1739), [종료 정산](../../../crates/dot-logger/src/logger/switch.rs#L741), [MS-013 §5.6](../../04_implementation/milestones/MS-013.md#L328), [ADR-019](../../03_design_artifacts/adrs/ADR-019_transmission_switch_wire.md#L13)

### 독립 검증

| 실행 | 결과 |
|---|---|
| `cargo +1.96.0 test -p dot-logger --features remote --lib --locked switch` · `cargo +1.85.0 test -p dot-logger --features remote --lib --locked switch` | Linux에서 각 33개 통과 |
| `cargo +1.96.0 test -p dot-logger --features remote --lib --locked logger::tests` | 41개 통과 |
| `cargo +1.96.0 test -p dot-logger-client --features remote --locked --test tc_015_network the_switch_gates_a_real_subscriber_and_counts_it` · `cargo +1.96.0 test -p dot-logger --features remote --locked --doc set_output_enabled` | 실제 구독 시험 1개 및 rustdoc 컴파일 시험 1개 통과 |
| `cargo +1.96.0 test -p dot-logger --features remote --lib --locked sequential_calls_do_not_build_up_delay -- --nocapture` | p50 1.064 ms, p99 1.122 ms, 최대 1.176 ms, 늦은 반환 0 |
| `cargo +1.85.0 clippy -p dot-logger --features remote --all-targets --locked -- -D warnings` · `cargo fmt --check` · `git diff --check 21f0dfe..152759b` | 모두 통과 |
| `rustc +1.96.0 --edition=2024`에 `--wrap=clock_nanosleep`·`--wrap=clock_gettime` 링크 옵션을 붙여 임시 검증 프로그램 빌드·실행 | 저장소 밖에서 `152759b`의 `switch.rs`·`sync.rs`·`budget::later`를 실행해 RV-351·352를 재현했다. |

**미확인** macOS·Windows의 현재 호출 시간·할당 실측, 전체 feature 행렬 및 돌연변이 개별 재실행. 20:11 KST에 `gh run view 48046527926`으로 `152759b`의 통합 표면·audit·macOS exchange 읽기/쓰기 성공을 확인했다. macOS contracts는 Rust 1.85.0이 실행 중, 1.96.0이 대기 중이었다. [브랜치 CI run 48046527926](https://github.com/lim8603/dot-logger/actions/runs/48046527926), [개발 검증 EV-159](../verification_evidence.md#ev-159)

### 처리담당 (개발 세션) — 4차 재확인 조치 (2026-12-08)

| ID | 판정 | 조치 | 검증 근거 |
|---|---|---|---|
| RV-351 | 수용(문서·시험으로 동작 고정) | 유예 시점 결과로 되돌리지 않고 **마지막으로 본 셀 상태를 반환한다**고 정했다. 근거: 효과는 CAS 한 번으로 이미 확정됐고 `Applied`가 더 정확한 정보다. `Committed`를 돌려주면 이미 적용된 변경을 미확인으로 보고하게 된다. rustdoc·API §25.4의 「결과는 기한 안에 정해지고 전달만 늦다」를 「효과는 CAS로 정해지고, 반환값은 마지막으로 본 상태 — 유예 뒤 깨어난 호출자는 `Ok`를 받을 수 있다」로 고쳤다 | `a_caller_waking_after_its_grace_returns_what_it_finds`(유예가 끝난 셀이 `Applied` → `Ok`·경계 채움) |
| RV-352 | 수용 | 시험 전용 `Hooks::oversleep`(재확인마다 추가 sleep)으로 실제 늦은 반환을 만든다. 약한 `a_return_after_the_grace_is_counted`는 삭제했다. 시계 표본은 이미 반환 직전 마지막 단계다. 그 뒤 호출자 코드로 돌아가는 동안의 지연은 함수 안에서 잴 수 없으므로, 측정 지점과 포함 범위(호출 안의 모든 지연 — sleep 깨어남·선점·큐 잠금 대기)를 rustdoc·API에 적었다. `Committed`의 「수 µs」 일반화는 지웠다 | `late_wakeups_are_counted_and_do_not_add_up`(재확인마다 +30 ms: 계수 정확히 1, 초과 < 30 ms + 1 ms + 60 ms — 합산이면 약 150 ms. 다음 호출은 제 상한 안, 계수 불변). 돌연변이: 계수 연결 끊기 → 검출, 기한을 요청 sleep 합으로 재는 합산 구현 → 검출 |
| RV-353 | 수용(코드) | **host는 호출자가 쥘 수 있는 잠금을 기다리지 않는다:** `serve`·`step`의 큐, 꺼낸 명령의 처리 중 자리, 종결 뒤 이력을 모두 `try_lock`으로 잡는다. 잡혀 있으면 그 턴의 스위치 처리를 건너뛰고 분배는 계속한다. 처리 중 자리를 못 잡으면 명령을 큐 앞에 되돌리고, 이력을 못 잡으면 처리 중 자리에 둔 채 다음 턴에 옮긴다(`relocate`, 중복 삽입 방지 표시 `relocated`). 어느 경우든 조회에서 빠지지 않는다. 제출 중 큐 잠금을 쥐고 멈춘 호출자가 다른 호출자에게 주는 영향(자기 기한에 `Timeout`, 미적용)은 API에 따로 적었다 | `the_host_does_not_wait_for_a_lock_a_caller_holds`(큐 잠금 — `serve`·`step` 즉시 반환, 처리 중 잠금 — 큐에 남음, 빈 자리 확인 뒤 꺼내기 직전에 처리 중 잠금을 잡는 경합 — 새 훅 `At::BeforeTake`, 이력 잠금 — 정산 뒤 처리 중 자리에 남았다가 다음 턴에 이관·`Applied` 조회). 돌연변이: `serve` 큐·처리 중·이력 각각 대기 잠금으로 되돌리기 → 모두 검출(처리 중은 처음에 시험이 그 자리에 닿지 않아 통과했고, 훅을 넣어 검출되게 했다) |
| RV-354 | 수용 | CHANGELOG `switch_status` 반환형 `Result<SwitchStatus, SwitchError>`, rustdoc·API: `id`는 같은 logger의 것(다른 logger ID는 다른 명령을 가리킬 수 있음), 네트워크 출력이 없으면 모든 ID가 `Ok(Unknown)`이고 버퍼를 검사하지 않음, `set_output_enabled` 첫 문장(경계는 영수증이 아니라 버퍼), `Committed` 설명(host가 먼저 끝나면 epoch 게시 뒤였으면 `Applied`, 아니면 `HostFailed`). MS-013 §5.6·ADR-019 결정 1에 API §25.4를 가리키는 갱신 주석 | 문서 대조 |

로컬(`534b141`): fmt, Clippy `-D warnings` 6조합 0, rustdoc 0, 두 Rust 워크스페이스 각 **954 Pass**·5 ignored(약한 시험 −1, 새 시험 +3), feature 행렬 23/23(20:20~20:33 KST), 통합 가드 52/60 Pass(표면 변경 없음). 400회 연속 정상 호출(Linux) p50 1.065 ms·p99 1.197 ms·최대 1.226 ms, 처음·마지막 100회 p50 1.065·1.064 ms, 늦은 반환 0.

**미확인:** macOS·Windows의 호출 시간 분포와 새 시험의 시간 여유 — 브랜치 CI로 확인한다.

## 9. 5차 재확인 (2026-12-08)

**Conditional.** `task-052-s1-ci-fix`의 `be1e7aa..11a21b9`(코드 `534b141`)에서 host의 호출자 잠금 대기 제거를 확인했다. 큐가 빈 턴에서 이력 이관을 다시 시도하지 않아, 이미 풀린 잠금 경합이 이후 스위치 요청의 계속된 `Busy`로 이어질 수 있다. 새 반환 정책은 구현과 맞지만 승인된 유예 판정과 다르다. 신규 **P1 1건 · P2 2건 · P3 0건**, 기존 **P2 1건(RV-351)**이 남았다.

| ID | 중요도 | 판정 | 재확인 근거 |
|---|---|---|---|
| RV-336~350 | 기존 | 조치 유지 | 이전 회차의 할당·버퍼·대기 조치와 해당 회귀 시험을 확인했다. 이번 회차의 후속은 아래에 기록했다. |
| RV-351 | P2 | 승인 재확인 · Open | 유예 뒤 `Applied`를 본 첫 호출이 `Ok`를 받는다는 공개 설명과 구현은 일치한다. 승인된 유예 시점의 `Committed` 반환 기준과 다르다. 아래 승인 재검토 의견 참조. |
| RV-352 | P2 | 조치 확인 | 호출 내부 시계 표본과 그 뒤에 생긴 지연의 제외를 명시했다. 늦은 반환이 양의 초과량으로 정확히 한 번 기록되는 통합 시험이 통과했다. 시간 단언의 범위는 RV-357 참조. |
| RV-353 | P2 | 잠금 대기 제거 확인 | 큐·처리 중·이력의 `try_lock`과 처리 중 자리를 못 잡았을 때의 큐 복원을 확인했다. 제품 경로에서 유휴 이관을 놓치는 신규 RV-355가 남는다. |
| RV-354 | P3 | 조치 확인 | 조회 반환형, 다른 logger의 ID 주의, 스위치 없는 logger의 길이 검사 예외, 호스트 종료 정산 및 설계 문서의 최신 API 링크를 확인했다. |
| RV-355 | P1 | 신규 · Open | `serve`가 빈 큐에서 종결 셀을 이력으로 옮기지 않는다. 재현에서는 이력 잠금 해제 뒤에도 새 호출이 계속 `Busy`였다. |
| RV-356 | P2 | 신규 · Open | host의 기한 표본과 실제 커밋 사이에 선점되면 기한 뒤에 처음 커밋·적용할 수 있다. 새 공개 보장과 다르다. |
| RV-357 | P2 | 신규 · Open | 지연 시험은 계수 연결을 검증하지만 명시된 31 ms 상한을 검증하지 않으며, 짧은 wall-clock 단언이 러너 선점에 영향을 받는다. |

### 명령 셀 이관과 종료 정산 확인

큐 잠금을 잡은 채 선두의 유효 셀을 꺼내므로 처리 중 잠금에 실패해 다시 앞에 넣어도, 살아 있는 명령의 순서와 큐 용량 4는 유지된다. `serve`가 성공시킬 명령 수는 처음 읽은 큐 길이 이하이며, 이관 재시도는 새 명령 커밋이 아니다(RV-337). 정상 이관은 이력 삽입 뒤 슬롯을 비우므로 발급된 ID에는 조회 공백이 없다(RV-272). `relocated`는 host만 바꾸고, 삽입을 마친 뒤 슬롯 잠금에 실패하면 다음 시도에서 삽입을 건너뛴다. 슬롯을 실제로 비울 때 함께 초기화한다. ⑦은 이관 앞에서 실행된다. host가 끝났을 때 슬롯에 남은 `Committed`는 이전과 같이 `host_exited`와 게시 epoch를 확인한 호출자가 정산할 수 있고, 이미 종결된 슬롯도 조회할 수 있다. 종료 후 슬롯을 이력으로 밀어 넣는 작업은 없다. 빈 큐에서의 지연 이관과 이에 따른 보관 개수는 RV-355에서 다룬다. [host 호출](../../../crates/dot-logger/src/logger/host.rs#L707), [분배당 처리·큐 복원](../../../crates/dot-logger/src/logger/switch.rs#L588), [이관](../../../crates/dot-logger/src/logger/switch.rs#L690), [종료 표시](../../../crates/dot-logger/src/logger/host.rs#L233), [상태 조회](../../../crates/dot-logger/src/logger/switch.rs#L916)

### RV-355 신규 — 빈 큐에서 이력 이관이 멈춰 스위치가 계속 Busy를 반환할 수 있다

**[리뷰어]** `step`은 시작과 끝에 이관을 시도한다. 이력 잠금 때문에 마지막 명령의 끝 이관에 실패한 다음에는, 큐 길이 0을 읽은 실제 host의 `serve`가 `step`을 한 번도 부르지 않는다. 최신 종결 셀이 처리 중 자리에 남아 직전 이력 8개와 함께 보인다. 새 명령이 제출되면 회복할 여지가 있지만, 이력에서 이미 밀려난 셀 네 개를 멈춘 호출자가 계속 쥐고 있으면 총 13개가 차서 새 명령을 제출할 수 없다. 고정 커밋의 모델에서 이력 8개·유지 참조 4개를 만든 뒤 명령 13을 이력 잠금 아래 처리했다. 잠금과 최신 호출자 참조를 놓고 `serve`를 20번 호출해도 ID 13은 처리 중 자리에 남았고, 밀려나야 할 ID 5는 여전히 `Applied`였다. 후속 요청 세 건 모두 `Busy`였다. 시험처럼 `step`을 한 번 직접 호출하자 ID 5가 `Unknown`이 되고 새 제출이 성공했다. 큐가 비어 있어도 host 턴마다 유한한 이관 재시도를 보장하고, `step` 대신 `serve`를 호출하는 포화·유휴 회귀 시험을 둔다. [제품 진입](../../../crates/dot-logger/src/logger/switch.rs#L588), [지연 이관](../../../crates/dot-logger/src/logger/switch.rs#L678), [현재 시험의 직접 호출](../../../crates/dot-logger/src/logger/switch_tests.rs#L990), [보관 계약](../../04_implementation/milestones/MS-013.md#L353)

### RV-356 신규 — 기한 전 시계 표본으로 기한 이후 커밋할 수 있다

**[리뷰어]** 공개 문서는 「기한까지 커밋되지 않은 명령은 적용되지 않는다」고 명시한다. host는 판정 시각을 먼저 읽고 대상 상태·제어 자리와 기한을 확인한 뒤 그 표본으로 커밋 CAS를 시도한다. 그사이 host가 멈추고 호출자의 취소 CAS도 아직 실행되지 않으면 기한을 넘긴 CAS가 이긴다. 고정 커밋으로 기한 20 ms, host 시계 표본 직후의 대상 조회를 60 ms 멈추고 호출자가 대기 루프에 들어가기 전 멈춘 경우를 재현했다. 새 epoch 1이 적용됐고 영수증의 적용 시각은 시작 후 60.502 ms였다. 실제 승인 기준을 지키면서 판정 표본·취소·커밋 사이에서 보장하는 조건을 명시하고, 그 순서를 다룬다. CAS 패자의 무효과와 이미 커밋된 명령의 종료 정산은 별도 성질이다. [시계 표본과 CAS](../../../crates/dot-logger/src/logger/switch.rs#L635), [호출자 취소](../../../crates/dot-logger/src/logger/switch.rs#L853), [rustdoc](../../../crates/dot-logger/src/logger/mod.rs#L1762), [API 계약](../../03_design_artifacts/interface_contract.md#L1763)

### RV-357 신규 — 초과량 시험의 검증 범위와 플랫폼 여유를 명시한다

**[리뷰어]** 새 시험은 재확인마다 30 ms를 주입한 첫 호출의 계수 1과, 주입을 끈 다음 호출의 계수 불변을 검사한다. 계측 연결과 이 두 호출의 독립을 확인한다. 다만 현재 판정은 초과량 `< 30 ms + 1 ms + 60 ms`와 `World::set`의 유예 뒤 60 ms 여유이고, §25.4의 「시험에서 31 ms 이내」를 보장하지 않는다. host가 처음 20 ms 안에 커밋해야 하며 다음 명령도 50 ms 안에 커밋돼야 성공한다. 첫 턴 시작을 장벽으로 맞추지 않아 느린 CI 러너에서는 스케줄링만으로도 실패할 수 있다. 시험 전용 `sleep(0)`도 무조건 실행되며 Windows Rust 1.85.0은 이 호출을 `Sleep(0)`에 전달한다. 합산 여부는 시간 입력을 제어해 확인하고, 실제 OS 지연을 재는 시험에는 그에 맞는 목표와 여유를 적는다. [시험](../../../crates/dot-logger/src/logger/switch_tests.rs#L1009), [주입](../../../crates/dot-logger/src/logger/switch.rs#L883), [계약](../../03_design_artifacts/interface_contract.md#L1763), [Windows Rust 1.85 sleep](https://github.com/rust-lang/rust/blob/1.85.0/library/std/src/sys/pal/windows/thread.rs#L87-L98)

### 승인 재검토 의견 — RV-351

**[리뷰어]** 승인된 MS-013 §5.6은 커밋을 관측한 뒤 유예 100 ms까지 `Applied`를 기다리고 그때까지 확인되지 않으면 `Err(Committed)`를 반환한다고 정한다. OS가 늦게 깨우는 경우에도 이 판정 기준과 실제 전달 시각은 구분할 수 있다. 새 API는 유예 이후에 일어난 게시를 첫 응답의 `Ok`로 받아들이므로, 늦은 전달을 계측하는 것과 별개로 판정 기준을 바꾼다. 기한 50 ms, 유예 끝 150 ms, host 게시를 약 165 ms 뒤로 고정한 Linux 독립 재현에서 보통 호출은 150.214 ms에 `Err(Committed)`와 기존 버퍼를, 늦게 깬 호출은 170.565 ms에 `Ok`와 채워진 버퍼를 받았다. 효과와 epoch는 같았다. 더 최신인 적용 상태를 주는 선택에는 근거가 있지만 설계 문서의 시그니처 갱신 주석은 이 반환 정책을 승인한 기록이 아니다. 기존 판정 기준을 유지하거나, 변경을 Human에게 따로 승인받고 §5.6·API·수락 시험을 함께 맞춘다. 기존 신규 시험은 이미 `Applied`인 셀의 기한을 뒤에서 바꾸므로 실제 유예 후 게시 순서는 위 재현으로 확인했다. [승인된 결과표](../../04_implementation/milestones/MS-013.md#L334), [현재 API](../../03_design_artifacts/interface_contract.md#L1763), [대기 분기](../../../crates/dot-logger/src/logger/switch.rs#L834), [추가 시험](../../../crates/dot-logger/src/logger/switch_tests.rs#L1044)

### 독립 검증

| 실행 | 결과 |
|---|---|
| `cargo +1.96.0 test -p dot-logger --features remote --lib --locked switch` · `cargo +1.85.0 test -p dot-logger --features remote --lib --locked switch` | Linux에서 각 35개 통과 |
| `cargo +1.96.0 test -p dot-logger --features remote --lib --locked logger::tests` | 41개 통과 |
| `cargo +1.85.0 clippy -p dot-logger --features remote --all-targets --locked -- -D warnings` · `cargo fmt --check` · `git diff --check be1e7aa..11a21b9` | 통과 |
| `rustc +1.96.0 --edition=2024`로 저장소 밖의 임시 검증 프로그램 두 개 빌드·실행 | `11a21b9`의 스위치를 사용해 빈 큐·포화 이관과 기한 전 표본/기한 후 커밋을 재현했다. `--wrap=clock_nanosleep`·`--wrap=clock_gettime` 링크 옵션으로 유예 후 첫 반환과 표본 후 지연도 재확인했다. |

**미확인** macOS·Windows의 새 시험 여유와 호출 시간, 전체 feature 행렬 및 돌연변이 개별 재실행. 20:39 KST에 `gh run view 48051466570`으로 `11a21b9`의 통합 표면 및 macOS·Windows exchange 쓰기 성공을 확인했다. macOS·Windows contracts는 실행 중이었다. [브랜치 CI run 48051466570](https://github.com/lim8603/dot-logger/actions/runs/48051466570), [개발 검증 EV-159](../verification_evidence.md#ev-159)

### 처리담당 (개발 세션) — 5차 재확인 조치 (2026-12-08)

| ID | 판정 | 조치 | 검증 근거 |
|---|---|---|---|
| RV-351 | **Human 결정**(2026-12-08 「실패보고가 정확하다면 마지막 상태 반환」) | 반환값 = 호출자가 마지막으로 본 셀 상태. 조건(실패 보고 정확)은 두 가지로 보인다 — 실패 반환은 그 순간의 셀 상태와 같고, 유예 뒤 늦게 받은 `Ok`도 `late_returns`에 센다. MS-013 §5.6 결과표에 개정 문구, API §25.4에 승인 기록 | `a_late_ok_is_counted`(재확인에 250 ms 지연 주입, host가 약 50 ms에 적용, 유예 끝 120 ms → `Ok`·경계 채움·늦은 반환 1회·초과 ≥ 100 ms). 돌연변이: 계수 연결 끊기 → 이 시험 검출 |
| RV-355 | 수용 | `serve`가 큐가 비어 있어도 매 턴 먼저 `relocate`로 남은 이관을 마친다. 큐 처리는 이관이 끝나야 진행한다 | `serve_finishes_a_left_over_move_with_an_empty_queue`(이력 8 + 멈춘 호출자가 쥔 밀려난 셀 4 + 13번째 명령을 이력 잠금 아래 정산 → 빈 큐 `serve` 한 번에 이관, ID 5 `Unknown`, 새 제출 성공 — `step` 직접 호출 없음). 돌연변이: `serve`의 이관 제거 → 검출 |
| RV-356 | 수용(틈 축소 + 남는 경우 문서·시험) | ④ 기한 판정을 커밋 CAS 바로 앞으로 옮기고 그 판정만을 위해 시각을 새로 읽는다(판정용 첫 표본은 ②의 `at_ns`에만). 판정과 CAS 사이의 선점은 일반 OS에서 없앨 수 없다 — 호출자가 아직 취소하지 않았으면 기한 뒤 커밋이 가능하고, 호출자는 `Committed`/`Ok`를 받는다. rustdoc·API의 「기한까지 커밋되지 않은 명령은 적용되지 않는다」를 「CAS 승자 — `Timeout`이면 미적용, 판정·CAS 사이 선점 때 기한 뒤 커밋 가능」으로 고쳤다 | `a_host_stopped_after_its_deadline_check_commits_unless_cancelled`(판정 뒤·CAS 앞 정지 중 기한 경과 → 호출자 미대기면 적용 1회, 호출자가 먼저 취소하면 `Timeout`·효과 0), `each_command_reads_closing_and_the_clock_anew`(시각 읽기 4회 — 판정·기한·적용·다음 판정). 돌연변이: 기한 판정 제거 → 검출 |
| RV-357 | 수용 | 지연 시험을 기한 200 ms·주입 60 ms·상한 121 ms로 바꿨다(합산이면 약 300 ms, host 커밋 여유 200 ms, 다음 호출 기한 1 s). 주입 값이 0이면 sleep 자체를 하지 않는다(Windows `Sleep(0)` 방지). API의 「31 ms 이내」를 시험이 실제로 단언하는 값과 「OS 지연 분포를 재는 시험이 아님」으로 고쳤다 | `late_wakeups_are_counted_and_do_not_add_up` |

로컬(`66087ad`): fmt, Clippy `-D warnings` 6조합 0, rustdoc 0, 두 Rust 워크스페이스 각 **956 Pass**·5 ignored(새 시험 `a_late_ok_is_counted` 전, 20:43~20:58 KST), feature 행렬 23/23, 통합 가드 52/60. 그 뒤 `a_late_ok_is_counted`를 더해 스위치 시험 두 Rust 각 38 Pass, Clippy(워크스페이스 all-features 1.96.0, `-p dot-logger` `remote` 1.85.0) 0. 400회 연속(Linux) p50 1.064 ms·p99 1.075 ms·최대 1.178 ms, 늦은 반환 0.

**미확인:** macOS·Windows에서 새 시험들의 여유와 호출 시간 — 브랜치 CI로 확인한다.

**브랜치 CI 추가(2026-12-08 21:1x KST):** run `48051466570`(`11a21b9`)에서 macOS contracts 두 개(1.85.0·1.96.0)가 **실패**했다. 원인: 당시 `late_wakeups_are_counted_and_do_not_add_up`의 고정 상한(30 ms 주입, 91 ms)을 macOS 러너의 늦은 깨어남이 넘었다(91.4 ms·106.7 ms). RV-357 지적이 실제로 나타난 것이다. 나머지 작업은 새 run 때문에 취소됐다. 5차 조치판(60 ms·121 ms)도 같은 위험이 있어 고정 상한을 버렸다. 시험 전용으로 재확인 한 번의 실제 길이를 재고(`Hooks::longest_recheck`), 「초과 ≤ 가장 긴 재확인 + 20 ms, 주입 100 ms」를 단언한다. 합산 돌연변이·계수 끊기 돌연변이 모두 검출.

## 10. 6차 재확인 (2026-12-08)

**Conditional.** `task-052-s1-ci-fix`의 `e561d6e..c5477be`에서 빈 큐 이관과 host의 커밋 직전 기한 재확인을 확인했다. Human이 승인한 마지막 관측값 반환은 구현과 일치한다. 공개 문구가 말하는 실제 반환 시점의 상태 일치와 늦은 반환 전수 계측은 별도 성질이다. 신규 **P1 0건 · P2 3건 · P3 0건**이다.

| ID | 중요도 | 판정 | 재확인 근거 |
|---|---|---|---|
| RV-336~350·352~354 | 기존 | 조치 유지 | 이전 회차의 무할당 버퍼·계측·host 잠금 대기 제거와 기존 회귀 시험을 확인했다. 이번 검토의 제출 기한 예외는 RV-359 참조. |
| RV-351 | P2 | Human 승인 반영 확인 · 조건 표현 후속 | 마지막 관측값을 반환한다. 유예 뒤에 `Applied`를 관측하고 최종 시계 표본도 유예 뒤라면 `Ok`를 계수한다. 실제 반환 순간과 구별할 부분은 RV-358 참조. |
| RV-355 | P1 | 조치 확인 | `serve`가 큐 스냅샷을 얻기 전에 남은 셀을 이관하기 때문에 빈 큐의 포화가 풀린다. 관련 회귀 시험을 두 Rust에서 확인했다. |
| RV-356 | P2 | 조치 확인 | 상태·제어 자리 판정 뒤 기한 표본을 새로 읽는다. 표본과 커밋 CAS 사이에 남은 선점과 취소 경쟁은 문서와 두 분기 시험에 들어갔다. |
| RV-357 | P2 | 고정 상한 문제 조치 확인 · 시험 검출력 후속 | OS가 실제로 실행한 재확인 최대 길이를 기준으로 하므로 sleep 지연을 그대로 실패 처리하지 않는다. 재확인이 여러 번 실행됐는지는 RV-360 참조. |
| RV-358 | P2 | 신규 · Open | 실패의 마지막 관측 상태와 실제 복귀 시점의 상태가 다를 수 있다. 시계 표본 뒤 늦어진 성공은 계수에 들어가지 않는다. |
| RV-359 | P2 | 신규 · Open | 큐 잠금 재시도에서 기한이 지난 뒤 잠금을 얻어도 명령을 발급할 수 있다. `Timeout`의 미적용은 성립하지만 「기한 안에 잠금을 못 잡으면 명령 없음」은 성립하지 않는다. |
| RV-360 | P2 | 신규 · Open | 계수·적응 상한 단언은 유효하지만 재확인 한 번만 거쳐도 통과할 수 있어 그 실행은 합산 여부를 검증하지 못한다. |

### host 진행과 기한 판정 확인

- 이전 턴 이관이 끝나지 않았으면 해당 턴의 스위치 처리만 건너뛰고 분배로 돌아간다. 큐나 이력 잠금을 풀면 다음 `serve`에서 이관을 다시 시도한다. 이관 자체는 새 명령 처리 횟수에 들어가지 않으며 큐 길이 스냅샷 뒤 반복 횟수는 여전히 최대 4다(RV-337). 처리 중·이력·큐는 모두 `try_lock`을 사용한다. receipt 작업용 잠금은 host 전용이다. 검토한 스위치 경로에서 관리 호출자가 분배를 멈추게 하는 잠금이나 호출자에게 결과 없이 새 명령을 버리는 경로는 발견하지 못했다. 취소된 셀 회수는 이미 결정된 `Timeout`·`WorkerFailed`의 저장 공간 정리다. [분배 뒤 호출](../../../crates/dot-logger/src/logger/host.rs#L707), [이관 및 큐 상한](../../../crates/dot-logger/src/logger/switch.rs#L592), [이력 처리](../../../crates/dot-logger/src/logger/switch.rs#L703), [포화 회귀](../../../crates/dot-logger/src/logger/switch_tests.rs#L1072)
- host는 ②의 같은 상태 영수증에 첫 표본을 쓰고, 실제 변경은 ③ 제어 자리 확인 이후 새 시각으로 기한과 비교한 뒤 커밋한다. 그 뒤 ⑥ 적용 시각도 따로 읽는다. 커밋 표본과 CAS 사이에 epoch 계산과 선점 가능성이 남는다. 시험은 해당 창에서 취소가 먼저 이기면 미적용이고, 취소가 없으면 기한 뒤 적용될 수 있음을 확인한다. `Closing`·`Busy`·같은 상태 응답이 기한 판정보다 먼저인 순서는 승인된 결과표와 일치한다. [기한 검사와 커밋](../../../crates/dot-logger/src/logger/switch.rs#L644), [기한 경합 시험](../../../crates/dot-logger/src/logger/switch_tests.rs#L1113), [결과표](../../04_implementation/milestones/MS-013.md#L334)

### RV-358 신규 — 정확성 조건에서 셀 관측과 지연 계측의 시점을 구분한다

**[리뷰어]** 종결 오류는 읽은 종결 태그에서 반환하고, 취소를 시도한 호출자는 다시 셀을 읽는다. `Committed`는 전이 중 상태이므로 셀을 읽고 유예 시각을 검사하는 사이에도 `Applied`가 될 수 있다. 기한 50 ms, 유예 100 ms인 호출에서 `Committed`를 읽은 직후 호출자를 멈추고 host의 게시를 완료했다. 호출자는 약 166.557 ms에 `Err(Committed)`를 반환했지만 재개 전 조회는 이미 `Applied`였다. 마지막으로 **읽은** 값으로서는 정확하다. §5.6과 API §25.4의 「실패 반환은 그 순간의 셀 상태와 일치」가 실제 복귀 시점의 보장으로 읽히는 문제를 정리한다. 같은 공개 행의 「결과는 기한 안에 정해진다」와 「기한 뒤 커밋 시 `Committed` 또는 `Ok`」도, 앞 문장의 기한 뒤 커밋 및 이후 epoch 게시 전 host 종료의 `HostFailed` 가능성과 맞춰야 한다. [대기 분기](../../../crates/dot-logger/src/logger/switch.rs#L847), [종료 정산](../../../crates/dot-logger/src/logger/switch.rs#L824), [API §25.4](../../03_design_artifacts/interface_contract.md#L1763), [MS-013 결과표](../../04_implementation/milestones/MS-013.md#L344)

늦은 `Ok`를 처리하는 경로도 오류와 같은 `note_return`을 지난다. 추가 시험은 표본까지 늦었을 때 정확히 1회 세는 것을 확인한다. 별도 실험에서 기한 50 ms인 성공 호출의 최종 시계 표본 직후만 멈추자 실제로는 165.784 ms에 `Ok`를 받았지만 계수는 0이었다. `OutputState` 행에는 이미 표본 이후가 계측 밖이라고 적혀 있다. 승인 조건을 설명하는 §5.6과 API 반환 행에도 관측 시점과 계측 시점의 경계를 같은 표현으로 적는다. 호출자 복귀 시각까지 전수 계측하는 조건이라면 호출자 쪽 관측이 필요하다. [계측](../../../crates/dot-logger/src/logger/switch.rs#L750), [늦은 성공 시험](../../../crates/dot-logger/src/logger/switch_tests.rs#L1150), [API 계측 경계](../../03_design_artifacts/interface_contract.md#L1769)

### RV-359 신규 — 큐 잠금 재시도에서 기한을 넘긴 뒤 명령이 발급된다

**[리뷰어]** `lock_until`은 잠금 시도에 실패했을 때만 현재 시각을 검사한다. 첫 실패 뒤 잠든 호출자는 기한이 지난 뒤 재시도에 성공하면 입장하고 ID를 발급한다. Linux 독립 재현에서 큐 잠금을 기한 30 ms인 호출의 첫 잠금 실패 뒤 60 ms까지 쥐었다. 호출은 `Timeout`을 반환했지만 큐에는 ID 1의 `Cancelled` 셀이 남았고 다음 ID는 2였다. host가 다른 턴을 도는 동안 불필요한 셀 점유도 생긴다. 잠금 경합 뒤 기한이 끝난 요청을 예약하기 전에 확인한다. 기존 0 기한의 즉시 시도처럼 의도한 입력은 계약과 회귀 시험으로 구분한다. [재시도 순서](../../../crates/dot-logger/src/logger/switch.rs#L273), [ID 발급](../../../crates/dot-logger/src/logger/switch.rs#L793), [기존 잠금 시험](../../../crates/dot-logger/src/logger/switch_tests.rs#L568), [입장 계약](../../03_design_artifacts/interface_contract.md#L1776)

### RV-360 신규 — 실측 상한 시험이 합산을 가르려면 여러 재확인이 필요하다

**[리뷰어]** `longest_recheck`는 `cfg(test)` 전용으로 시작·끝 시계와 Relaxed 원자 갱신을 더한다. 제품 대기 경로에는 들어가지 않고, 시험에서 0 주입이면 추가 sleep도 없다. `longest >= 100 ms`는 한 차례 주입만 보장한다. 첫 재확인이 OS 정지로 450 ms 걸렸다고 놓으면, 300 ms 유예 경계에 100 ms를 잘못 더하는 구현도 첫 확인에서 반환한다. 측정 초과 150 ms는 최대 재확인 450 ms + 여유 20 ms보다 작아 이 단언을 통과할 수 있다. 여러 재확인이 실제로 발생했는지 확인하거나 시간 입력을 제어해 합산 검출을 보장한다. 또한 실측 구간이 끝난 뒤의 선점은 20 ms 여유에만 들어가며, 다른 새 시험은 host의 첫 커밋에 20·30 ms를 준 채 정지 훅 진입을 기다린다. macOS·Windows에서 실측 상한이 완화하는 것은 sleep 구간으로, 이 다른 선점 창은 남는다. [계측 구간](../../../crates/dot-logger/src/logger/switch.rs#L898), [합산 시험](../../../crates/dot-logger/src/logger/switch_tests.rs#L1014), [짧은 기한 시험](../../../crates/dot-logger/src/logger/switch_tests.rs#L1113)

### 독립 검증

| 실행 | 결과 |
|---|---|
| `cargo +1.96.0 test -q -p dot-logger --features remote --lib --locked switch` · `cargo +1.85.0 test -q -p dot-logger --features remote --lib --locked switch` | Linux에서 각 38개 통과 |
| `cargo +1.96.0 test -q -p dot-logger --features remote --lib --locked logger::tests` | 41개 통과 |
| `cargo +1.85.0 clippy -p dot-logger --features remote --all-targets --locked -- -D warnings` · `cargo fmt --check` · `git diff --check e561d6e..c5477be` | 통과 |
| `rustc +1.96.0 --edition=2024`, 링크 옵션 `--wrap=clock_nanosleep`·`--wrap=clock_gettime`로 임시 검증 프로그램 빌드·실행 | 저장소 밖에서 `c5477be`의 스위치·동기화·기한 함수를 사용했다. RV-358 두 스케줄과 RV-359의 큐 잠금 재시도를 재현했다. |

**미확인** macOS·Windows의 새 시험 시간 여유와 호출 시간, 전체 feature 행렬 및 돌연변이 개별 재실행. 21:09 KST에 `gh run view 48056050992`로 통합 표면·audit·macOS exchange 쓰기 성공을 확인했다. macOS contracts는 Rust 1.96.0 실행 중, 1.85.0 대기 중이었다. [브랜치 CI run 48056050992](https://github.com/lim8603/dot-logger/actions/runs/48056050992), [개발 검증 EV-159](../verification_evidence.md#ev-159)

### 처리담당 (개발 세션) — 6차 재확인 조치 (2026-12-08)

| ID | 판정 | 조치 | 검증 근거 |
|---|---|---|---|
| RV-358 | 수용(문서) | 승인 조건 문구를 관측 시점·계측 시점에 맞게 고쳤다. **실패 반환은 호출자가 마지막으로 읽은 셀 상태와 일치하며, 반환 뒤 셀은 더 진행할 수 있다(`Committed` → `Applied`/`HostFailed`) — 최종 결과는 `switch_status`로 본다.** 늦은 반환 계수는 호출 안 마지막 시계 표본 기준이고, 표본 뒤 지연은 계측 밖이다. MS-013 §5.6 개정 문구, API §25.4 반환 행, rustdoc에 같은 표현으로 적었다. 기한 뒤 커밋 문장에 `HostFailed` 가능성을 더했다 | 문서 대조 |
| RV-359 | 수용 | `lock_until`이 잠금을 잡은 직후에도 기한을 확인한다. 지났으면 잠금을 놓고 `Timeout`을 반환하며 명령·ID를 만들지 않는다(첫 시도 포함 — 기한 0 호출도 명령 없음. 이전에도 host ④가 바로 취소해 `Timeout`이었으니 호출자 결과는 같다). 재시도 간격 시험 훅 `lock_retry_extra`. 무작위 경합 시험 2개는 제출 단계 `Timeout`을 「`Timeout`·효과 0·셀 0」으로 센다 | `a_lock_got_after_the_deadline_admits_nothing`(잠금 보유 중 첫 시도 실패 → 재시도 60 ms 지연 사이 잠금 해제 → 기한 30 ms 뒤 획득 → `Timeout`·큐 비어 있음·셀 0·다음 ID 1). 돌연변이: 획득 뒤 기한 확인 제거 → 검출 |
| RV-360 | 수용 | 시간 입력을 제어한다. 시험 전용 호출자 시계(`caller_now`, `Hooks::skew`·`ahead`)를 재확인마다 100 ms 앞당겨 크기를 아는 늦은 깨어남을 만든다(실제로는 자지 않음). 재확인 횟수(`Hooks::rechecks`) **≥ 3**을 단언해 그 실행이 합산과 단일 초과를 가를 수 있음을 보이고, 초과 ≤ 100 ms + 실제 sleep 한 번의 최대 + 20 ms를 단언한다. 제품 빌드의 호출자 시계는 `Instant::now()` 그대로다 | `late_wakeups_are_counted_and_do_not_add_up`. 돌연변이: 기한을 요청 sleep 합으로 재는 합산 구현 → 검출, 계수 끊기 → 검출 |

로컬(`e708a10`): fmt, Clippy `-D warnings` 6조합 0, rustdoc 0, 두 Rust 워크스페이스 각 **958 Pass**·5 ignored, feature 행렬 23/23(21:16~21:28 KST), 통합 가드 52/60. 400회 연속(Linux) p50 1.065 ms·p99 1.149 ms·최대 1.204 ms, 늦은 반환 0.

**브랜치 CI run `48056050992`(`c5477be`):** Windows 1.85.0 shard 1이 **실패**했다. 원인은 러너의 링커 내부 오류(`link.exe` `LNK1000`, 종료 코드 `0xc0000006` 페이지 입출력 오류)이고, 의존 crate(`syn`·`yoke-derive` 등) 빌드 중에 났다. 시험은 실행되지 않았다. 코드와 무관한 러너 장애로 보이며, 다음 run에서 다시 빌드된다.

## 11. 7차 재확인 (2026-12-08)

**Conditional.** `task-052-s1-ci-fix`의 `99e8623..fa09b2a`(코드 `e708a10`)에서 기한 뒤 큐 잠금을 얻은 요청이 명령과 ID를 만들지 않는 것을 확인했다. 마지막 관측값과 지연 계측 표본의 구분도 반영됐다. 새 시험 두 곳의 실행 순서가 스케줄러에 의존하며, 공개 문구에 이전 기한 설명이 남아 있다. 신규 **P1 0건 · P2 2건 · P3 1건**이다.

| ID | 중요도 | 판정 | 재확인 근거 |
|---|---|---|---|
| RV-336~357 | 기존 | 조치 유지 | 제품의 큐·이력 이관, 호스트 잠금 대기 제거, 피해 없는 취소 및 반환 유형 회귀가 두 Rust에서 통과했다. |
| RV-358 | P2 | 관측·계측 경계 조치 확인 | MS-013과 API는 마지막 셀 읽기, 호출 안 마지막 시계 표본, 그 뒤 실제 복귀를 구분한다. 늦은 `Ok`와 `Committed` 사례를 독립 재실행했다. 공개 설명의 남은 문구는 RV-363 참조. |
| RV-359 | P2 | 제품 조치 확인 | 정상·poisoned 잠금 획득에 동일하게 기한 검사를 적용한다. 기한 뒤 재시도는 `Timeout`, 빈 큐, 다음 ID 1을 확인했다. 시험의 실행 순서는 RV-362 참조. |
| RV-360 | P2 | 여러 재확인 검증 추가 · 시험 순서 후속 | 통과한 실행에는 재확인 ≥ 3이라는 조건이 있으며 그 실행의 상한을 검증한다. 시계가 가속되는 동안 host가 커밋할 순서를 보장하지 않는다(RV-361). |
| RV-361 | P2 | 신규 · Open | 가상 시계가 host의 첫 커밋보다 빨리 기한에 도달할 수 있어 합산 시험이 스케줄링만으로 `Timeout`이 된다. |
| RV-362 | P2 | 신규 · Open | 잠금 재시도 시험이 첫 실패를 기다리지 않는다. 두 무작위 경합 시험도 제출 오류의 실제 종류를 확인하지 않는다. |
| RV-363 | P3 | 신규 · Open | API의 기한 안 결과 확정 문구와 이전 0 기한 동작 설명을 실제 동작에 맞춘다. |

### 입장 경로·시계·호스트 진행 확인

- `submit`에서 큐나 ID를 바꾸기 전 유일한 입장 함수인 `lock_until`이 잠금 획득 직후 시계를 검사한다. 첫 시도·후속 시도·poisoned guard 모두 검사를 거친다. 잠금 실패 뒤 기한이 끝나는 경로도 이전처럼 명령 없이 반환한다. 잠금 획득 검사를 통과한 순간을 입장 판정으로 보면 이후 큐 삽입은 그 승인된 요청의 기록이다. 제품 설정의 독립 검증에서 기한 30 ms인 첫 실패 뒤 60 ms에 큐 잠금을 풀었더니 `Timeout`, 빈 큐, 다음 ID 1이었다. 자유로운 큐에서도 0 기한은 `Timeout`으로 끝나고 ID를 쓰지 않았다. [입장 검사](../../../crates/dot-logger/src/logger/switch.rs#L274), [큐와 ID](../../../crates/dot-logger/src/logger/switch.rs#L823), [API 명령 경로](../../03_design_artifacts/interface_contract.md#L1776)
- 제품의 `caller_now`는 `Instant::now()`다. 시험 시계 앞당김과 횟수·최장 재확인 기록은 `cfg(test)` 안에 있다. 시험 시작 때 `ahead = 0`이므로 실시간 `base`에서 셀 기한을 표현하는 방식과 첫 제출 기한은 일치한다. 다음 호출 전에도 `skew`·`ahead`를 0으로 되돌린다. 첫 명령이 이미 커밋됐다면, ≥ 3 재확인은 한 번만 주입한 경우의 우연한 통과를 막는다. 독립 기준인 원래 기한과 최대 단일 재확인으로 상한을 정하므로 정상 스케줄에서 여러 100 ms를 더하는 계산과 한 번의 초과를 가른다. 공유된 시험용 시계에 대한 여러 동시 호출의 격리는 시험 범위에 없다. [시계 정의](../../../crates/dot-logger/src/logger/switch.rs#L496), [기한·계측](../../../crates/dot-logger/src/logger/switch.rs#L780), [대기 주입](../../../crates/dot-logger/src/logger/switch.rs#L931), [합산 시험](../../../crates/dot-logger/src/logger/switch_tests.rs#L1033)
- 스위치 처리 중 host의 큐·처리 중·이력 접근은 계속 `try_lock`이다. 이번 추가 대기 지점은 호출자의 큐 잠금 재시도에만 있다. 검토한 경로에서 관리 호출자의 스케줄이 분배를 멈추게 하거나 보고 없이 새 명령을 버리는 동작은 발견하지 못했다. [분배 뒤 호출](../../../crates/dot-logger/src/logger/host.rs#L707), [host 처리](../../../crates/dot-logger/src/logger/switch.rs#L618), [호출자 재시도](../../../crates/dot-logger/src/logger/switch.rs#L823)

### RV-361 신규 — 가상 시계 시험에서 host 커밋의 순서를 보장하지 않는다

**[리뷰어]** 시험은 host 스레드를 띄우고 바로 `set(200 ms)`를 실행한다. host의 기한 검사는 실제 시간이고, 호출자는 첫 재확인부터 100 ms씩 앞서 간다. host의 시작이나 첫 턴이 밀리면 호출자는 실제로 약 두 번의 sleep만 지난 뒤 기한이 찬 `Pending`을 보고 취소한다. 고정 커밋을 임시 시험에서 실행해 host의 첫 턴을 두 번째 재확인 뒤로 미루자 약 2.135 ms에 `Timeout`이 반환됐다. 시험이 기대하는 `Committed`는 나오지 않았다. 또한 실제 sleep 둘의 합이 100 ms를 넘으면 커밋된 경로도 3회보다 먼저 유예에 닿을 수 있다. 합산 검증의 시작점을 host 커밋 뒤로 맞추고, 최소 재확인 횟수와 OS 실제 지연의 상한을 시험 입력에서 분리한다. [가상 시계 시험](../../../crates/dot-logger/src/logger/switch_tests.rs#L1033), [취소·재확인](../../../crates/dot-logger/src/logger/switch.rs#L887)

### RV-362 신규 — 입장 시험이 의도한 잠금 실패와 반환 오류를 확인하지 않는다

**[리뷰어]** `a_lock_got_after_the_deadline_admits_nothing`은 스레드를 띄운 뒤 10 ms만 자고 잠금을 푼다. 호출자가 그 뒤 처음 실행되면 자체 기한은 그때부터 시작하고 정상 입장한다. 고정 커밋의 임시 재현에서 잠금을 푼 다음 호출자를 실행시키자 `Timeout`과 함께 큐 길이 1, 다음 ID 2가 관측됐다. 기존 단언은 올바른 실행을 실패 처리한다. 첫 `try_lock` 실패 뒤 기한이 지나 재시도 전에 종료한 실행은 반대로 재획득 경로를 거치지 않고도 시험을 통과할 수 있다. 첫 실패와 재시도 순서를 장벽으로 확인한다. 두 무작위 경합 시험은 입장에 성공한 셀의 결과와 효과 검사를 그대로 수행하고, 결정적 CAS 승패 시험도 남아 있다. 다만 새 `let Ok(cell) ... else`는 모든 입장 오류를 `Timeout`으로 센다. `Busy` 등 예상 밖 오류를 실패 처리해야 제출 경로의 검출력을 유지한다. [잠금 시험](../../../crates/dot-logger/src/logger/switch_tests.rs#L1208), [경합 시험](../../../crates/dot-logger/src/logger/switch_tests.rs#L262), [결정적 경합](../../../crates/dot-logger/src/logger/switch_tests.rs#L345)

### RV-363 신규 — 공개 기한 설명과 0 기한 변경 기록을 맞춘다

**[리뷰어]** API §25.4 첫 문장은 여전히 「결과는 기한 … 안에 정해진다」고 하고 바로 뒤에서 기한 뒤 커밋과 마지막 관측값 반환을 허용한다. 기한은 재확인·취소·유예의 기준이며 모든 결과 확정 시각의 상한으로 읽히지 않아야 한다. 또 개발 조치 표는 이전 코드에서도 0 기한이면 host의 ④가 바로 취소해 호출자 결과가 같았다고 설명한다. 이전 `99e8623`에서 0 기한으로 셀을 제출하고 host의 같은 상태 응답 ②가 먼저 이기면 `Ok(changed: false)`가 나오는 순서를 재현했다. 새 코드의 0 기한은 문서대로 `Timeout`이며 미제출이다. 변경 이력을 그 차이에 맞추고, 공개 함수의 0 기한 의미를 예시나 전용 단언으로 고정한다. [API §25.4](../../03_design_artifacts/interface_contract.md#L1763), [결과표](../../04_implementation/milestones/MS-013.md#L334), [새 입장 검사](../../../crates/dot-logger/src/logger/switch.rs#L274)

### 독립 검증

| 실행 | 결과 |
|---|---|
| `cargo +1.96.0 test -q -p dot-logger --features remote --lib --locked switch` · `cargo +1.85.0 test -q -p dot-logger --features remote --lib --locked switch` | Linux에서 각 39개 통과 |
| `cargo +1.96.0 test -q -p dot-logger --features remote --lib --locked logger::tests` | 41개 통과 |
| `cargo +1.85.0 clippy -p dot-logger --features remote --all-targets --locked -- -D warnings` · `cargo fmt --check` · `git diff --check 99e8623..fa09b2a` | 통과 |
| `rustc +1.96.0 --edition=2024 --test`로 고정 커밋의 스위치를 쓰는 임시 시험 빌드·실행 | 5개 통과. `fa09b2a`의 시계·잠금 시험 실행 순서, `99e8623`과 `fa09b2a`의 0 기한 차이를 확인했다. |
| `rustc +1.96.0 --edition=2024`, 링크 옵션 `--wrap=clock_nanosleep`·`--wrap=clock_gettime`로 제품 설정 임시 프로그램 빌드·실행 | `fa09b2a`로 마지막 상태·표본 경계를 재확인했다. 기한 뒤에 얻은 큐 잠금으로 ID를 발급하지 않았다. |

**미확인** macOS·Windows 새 시험 실행 및 시간 여유, 전체 feature 행렬과 돌연변이 개별 재실행. 21:36 KST에 브랜치 CI의 통합 표면·audit 성공과 macOS contracts 두 건 대기 상태를 확인했다. [브랜치 CI run 48060651992](https://github.com/lim8603/dot-logger/actions/runs/48060651992), [개발 검증 EV-159](../verification_evidence.md#ev-159)

### 처리담당 (개발 세션) — 7차 재확인 조치 (2026-12-08)

| ID | 판정 | 조치 | 검증 근거 |
|---|---|---|---|
| RV-361 | 수용 | 합산 시험은 host가 커밋하고 `AfterCommit`에서 멈춘 것을 `wait_paused`로 확인한 **뒤에** 호출자 시계 앞당김(`skew`)을 켠다. 호출은 별도 스레드에서 실행한다. 기한은 400 ms(유예 끝 500 ms)이고, 앞당김을 켠 뒤의 재확인 **≥ 3**을 단언한다 | `late_wakeups_are_counted_and_do_not_add_up`. 돌연변이: 합산 구현 → 검출 |
| RV-362 | 수용 | 잠금 시험은 재시도 횟수(`Hooks::lock_retries`)가 1이 될 때까지, 즉 첫 시도가 실패하고 재시도에 들어갈 때까지 잠금을 쥔다. 기한 뒤 획득 횟수(`Hooks::late_locks`) **= 1**을 단언해 그 실행이 늦은 획득 경로를 거쳤음을 보인다. 무작위 경합 시험 2개는 `Timeout` 외의 제출 거절이면 실패한다 | `a_lock_got_after_the_deadline_admits_nothing`. 돌연변이: 획득 뒤 기한 확인 제거 → 이 시험과 아래 시험이 검출 |
| RV-363 | 수용(문서·시험) | API §25.4 첫 문장 「결과는 기한 안에 정해진다」를 「기한은 입장·취소·재확인의 기준이고 대기는 기한 + 100 ms까지 — 결과 확정 시각의 상한은 아님」으로 고쳤다. **기한 0 = 명령 없이 `Timeout`**(같은 상태 요청도)을 API·CHANGELOG에 적었다. **정정:** 6차 조치 표의 「이전에도 host ④가 바로 취소해 `Timeout`이었으니 호출자 결과는 같다」는 틀렸다. 이전 코드에서 기한 0으로 같은 상태를 요청하면 host의 ② 응답이 ④보다 먼저라 `Ok(changed: false)`가 나올 수 있었다(리뷰어 재현). 지금은 항상 `Timeout`이다 | `a_zero_deadline_makes_no_command`(꺼짐·켜짐 두 상태에서 `set(true, 0)` → `Timeout`·셀 0·효과 0), facade `the_switch_copies_from_its_boundary_and_counts_switched_off`의 기한 0 단언 |

로컬(`6b9a3c6`): fmt, Clippy `-D warnings` 6조합 0, rustdoc 0, 1.85.0 워크스페이스 **959 Pass**·5 ignored, feature 행렬 23/23(21:43~21:55 KST), 통합 가드 52/60. 400회 연속(Linux) p50 1.067 ms·p99 1.263 ms, 늦은 반환 0.

**간헐 실패 1건(원인 미확인):** 같은 검사의 1.96.0 워크스페이스 시험은 검사 단계에서는 통과했다. 그런데 이어서 합계를 세려고 다시 돌린 실행에서 **1개가 실패**했다(871 Pass·1 failed에서 중단). 그 실행은 결과 줄만 남겨 어느 시험인지 기록이 없다. 재현 시도는 워크스페이스 `--no-fail-fast` 8회 + 3회, `-p dot-logger --lib` 15회, 스위치 시험 40회로 모두 통과했다. 따라서 1.96.0 워크스페이스 13회 중 1회 실패다. 앞으로 검사 출력은 전부 남긴다. 리뷰와 브랜치 CI에서 같은 실패가 보이면 그 기록으로 원인을 찾는다.

## 12. 8차 재확인 (2026-12-08)

**Conditional.** `task-052-s1-ci-fix`의 `0d4c2dd..0e7b4db`(코드 `6b9a3c6`)에서 새 순서 제어를 독립 실행했다. 호출자의 시계 앞당김을 실제로 한 번도 실행하지 않은 합산 시험이 통과했고, 잠금 재시도 시험은 올바른 제품의 `Timeout`에 실패할 수 있었다. 두 건을 통과를 막는 지적으로 남긴다. 신규 **P1 0건 · P2 2건 · P3 0건**이다. 일반 워크스페이스 재실행에서 기록이 없던 간헐 실패는 재현되지 않았다.

| ID | 중요도 | 판정 | 재확인 근거 |
|---|---|---|---|
| RV-336~360 | 기존 | 조치 유지 | 변경 범위에 host 분배나 제품 커밋·취소 순서 변경은 없다. Linux 워크스페이스에서 관련 회귀가 통과했다. |
| RV-361 | P2 | 커밋 선행 확인 · 시험 후속 | `wait_paused` 이후에만 `skew`를 켜므로 가상 시계가 host 커밋을 앞지르는 7차 사례를 막는다. 그 뒤 실제 주입 횟수는 RV-364가 남는다. |
| RV-362 | P2 | 첫 실패·오류 분류 확인 · 시험 후속 | 첫 잠금 실패 뒤의 재시도 진입을 확인하고 예상 밖 제출 오류는 실패 처리한다. 잠금 해제와 두 번째 시도 순서에는 RV-365가 남는다. |
| RV-363 | P3 | 조치 확인 | API는 기한의 역할과 기한 후 결과 가능성을 함께 설명한다. 두 초기 상태의 단위 시험과 유효한 네트워크 facade에서 0 기한 `Timeout`을 확인했다. CHANGELOG와 이전 기록 정정도 일치한다. |
| RV-364 | P2 | 신규 · Open | 합산 시험의 차분 계수가 시계 앞당김 0회를 468회로 세어도 전체 시험이 통과했다. |
| RV-365 | P2 | 신규 · Open | 잠금을 풀기 전에 두 번째 시도가 끝날 수 있다. 실제 늦은 잠금 획득을 검사해야 하는 시험이 정상 `Timeout` 경로에서 실패했다. |

### RV-364 신규 — 가상 시계 주입 없이 합산 시험을 통과할 수 있다

**[리뷰어]** 시험은 host 커밋 완료를 기다린 뒤 `rechecks`를 읽고, 별도 원자 쓰기로 `skew`를 켠다. 그 사이에 호출자가 수행한 일반 재확인도 `rechecks - before`에 들어간다. 통상적인 순서에서는 시계가 앞당겨지지만, 단언은 실제 앞당김이 최소 세 번 일어났음을 보이지 못한다. 저장소 밖에 복사한 `0e7b4db`에서 시험 스레드를 두 연산 사이에 두고 호출자가 유예로 반환할 때까지 진행시켰다. 기존 단언과 다음 호출은 모두 통과했으며, 출력은 `claimed jumps=468, actual skew=0 ns`였다. 실제 주입량이나 주입 횟수를 검사하고, 주입을 켜기 전 호출자가 유예를 끝낼 수 없는 시험 순서를 사용한다. [시험](../../../crates/dot-logger/src/logger/switch_tests.rs#L1042), [주입과 일반 횟수 갱신](../../../crates/dot-logger/src/logger/switch.rs#L969)

### RV-365 신규 — 재시도 신호가 잠금 해제와 재획득 순서를 보장하지 않는다

**[리뷰어]** `lock_retries`가 1이면 최초 실패를 거쳐 호출자가 대기 함수에 들어왔다는 뜻이다. 이후 시험 스레드가 큐 잠금을 풀 때까지 호출자를 막는 신호는 없다. 시험 스레드가 60 ms 주입 뒤까지 선점되면 호출자는 두 번째 `try_lock`도 실패하고 기한 확인에서 정상 `Timeout`을 반환한다. 저장소 밖의 동일 시험에서 이 순서를 제어하자 `late_locks`가 0이어서 실패했다. 기존 \(늦게 획득하는 제품 경로\) 검출용 단언을 유지하고, 첫 실패·잠금 해제·기한 뒤 재시도 순서를 제어한다. [시험](../../../crates/dot-logger/src/logger/switch_tests.rs#L1222), [잠금 시도](../../../crates/dot-logger/src/logger/switch.rs#L274), [재시도 훅](../../../crates/dot-logger/src/logger/switch.rs#L841)

### 후속 의견

- 과거 워크스페이스 간헐 실패의 시험 이름과 실패 줄은 **미확인**이다. 이번 범위에서 재현한 실패 후보는 `a_lock_got_after_the_deadline_admits_nothing`이다. 스케줄 민감도가 있는 인접 시험은 `a_late_ok_is_counted`(host가 20 ms 안에 커밋해야 정지 훅 도달)와 `a_host_stopped_after_its_deadline_check_commits_unless_cancelled`(30 ms 안에 커밋 직전 훅 도달)다. 둘 다 독립 기본 실행에서는 통과했다. 이 후보들은 당시 실패로 판정할 근거가 없으므로 별도 통과 조건으로 두지 않는다. 개발 기록대로 실패 이름·단언을 포함한 전체 로그를 남긴다. [간헐 실패 기록](#처리담당-개발-세션--7차-재확인-조치-2026-12-08), [20 ms 시험](../../../crates/dot-logger/src/logger/switch_tests.rs#L1187), [30 ms 시험](../../../crates/dot-logger/src/logger/switch_tests.rs#L1150)

### 독립 검증

| 실행 | 결과 |
|---|---|
| `cargo +1.96.0 test --workspace --all-features --locked --no-fail-fast` | Linux에서 959개 통과, 5개 제외, 0개 실패. 전체 출력은 `/tmp/rev092-eighth-0e7b4db-workspace.log`에 보존했다. |
| `rustc +1.96.0 --edition=2024 --test`로 저장소 밖에서 `0e7b4db` 스위치 시험 빌드·실행 | 기본 39개 통과. 별도 실행에서 시험 스레드의 순서만 주입해 두 지적을 재현했다. |
| `cargo fmt --check` · `git diff --check 0d4c2dd..0e7b4db` | 통과 |

**미확인** macOS·Windows의 최신 contracts 최종 결과, 이전에 기록을 잃은 실패의 원인. 22:12 KST에 `gh run view 48067238165`로 확인한 macOS contracts는 1.85.0 실행 중, 1.96.0 대기 중이었다. [브랜치 CI run 48067238165](https://github.com/lim8603/dot-logger/actions/runs/48067238165), [개발 검증 EV-159](../verification_evidence.md#ev-159)

### 처리담당 (개발 세션) — 8차 재확인 조치 (2026-12-08)

| ID | 판정 | 조치 | 검증 근거 |
|---|---|---|---|
| RV-364 | 수용 | 시계 앞당김은 호출자가 셀을 `Committed`로 **본 뒤에만** 적용하고, 적용한 그 자리에서 `Hooks::jumps`를 센다. `skew`는 호출 전에 켠다 — host 커밋 전에는 적용되지 않으므로 RV-361 순서도 유지된다. 시험은 적용 횟수 **≥ 3**과 `ahead = 100 ms × 적용 횟수`를 단언한다 | `late_wakeups_are_counted_and_do_not_add_up`. 돌연변이: 앞당김 적용 끄기(앞당김 0회) → 검출, 합산 → 검출, 계수 끊기 → 검출 |
| RV-365 | 수용 | 재시도 보류 시험 훅 `Hooks::hold_retry`(`lock_retry_extra` 대체): 호출자의 재시도는 시험이 풀 때까지 기다린다. 시험은 「첫 시도 실패(재시도 진입 관측) → 잠금 해제 → 기한 30 ms + 10 ms 경과 → 보류 해제」 순서로 진행한다. 그래서 재시도가 반드시 기한 뒤의 빈 잠금을 얻는다. `late_locks = 1` 단언은 유지한다 | `a_lock_got_after_the_deadline_admits_nothing`. 돌연변이: 획득 뒤 기한 확인 제거 → 검출 |

로컬(`4712b03`): fmt, Clippy `-D warnings` 6조합 0, rustdoc 0, 두 Rust 워크스페이스 각 **959 Pass**·5 ignored(`--no-fail-fast`, 전체 로그 보존), feature 행렬 23/23(22:21~22:33 KST), 통합 가드 52/60. `-p dot-logger --all-features --lib` 15회 반복 모두 통과.

## 13. 9차 재확인 (2026-12-08)

**Conditional.** `task-052-s1-ci-fix`의 `6894c44..84f310a`(시험 `4712b03`)에서 시계 주입 0회가 합산 시험을 통과하던 문제를 해소한 것을 확인했다. 잠금 시험은 첫 실패와 잠금 해제 순서를 제어하지만, 호출 스레드가 늦게 시작되면 호출의 실제 기한 전에 보류를 풀어 버린다. 신규 지적은 **P1 0건 · P2 1건 · P3 0건**이다.

| ID | 중요도 | 판정 | 재확인 근거 |
|---|---|---|---|
| RV-364 | P2 | 조치 확인 | 호출자가 `Committed`를 관측한 반복에서만 100 ms를 주입하고 실제 적용 분기에서 횟수를 센다. 0회 주입 실험은 횟수 단언에서 실패했다. |
| RV-365 | P2 | 첫 실패·잠금 해제 순서 확인 · 기한 후속 | 잠금을 풀고 나서 보류를 해제하며, 보류를 풀지 않은 독립 실행은 약 10초에 종료됐다. 보류 종료와 실제 호출 기한의 순서는 RV-366 참조. |
| RV-366 | P2 | 신규 · Open | 보류 해제의 기준 시계가 호출자 기한보다 먼저 시작한다. 호출 스레드 시작을 늦추면 정상 동작하는 코드가 `late_locks == 1` 단언에 실패한다. |

### RV-364 시계 주입 확인

대기 루프가 읽은 셀 태그가 `Committed`일 때에만 `ahead`와 `jumps`를 올린다. `Pending`인 동안에는 테스트에서 `skew`를 켜 두어도 앞당김이 없어 host의 커밋보다 가상 기한이 앞서지 않는다. 제품 빌드의 시계와 잠금 재시도에는 시험용 분기가 포함되지 않는다. 다른 시험은 새 스위치마다 주입값 0을 사용하며, 주입 시험의 두 번째 호출 앞에서도 두 시계 값을 0으로 돌린다. [시계 정의](../../../crates/dot-logger/src/logger/switch.rs#L511), [실제 주입 분기](../../../crates/dot-logger/src/logger/switch.rs#L974), [시험](../../../crates/dot-logger/src/logger/switch_tests.rs#L1043)

독립 표본에서는 5회 주입으로 시계가 500 ms 앞으로 갔지만 계측 초과는 6.407 ms였다. 단일 초과 상한은 주입 한 번 100 ms에 실측 최장 재확인 약 1.080 ms와 20 ms를 더한 값이다. 주입 횟수 및 전체 이동량의 단언은 통과 표본에서 여러 지연을 시험했다는 조건을 확보하고, 그 초과량 단언은 합산과 단일 초과를 가른다. 저장소 밖의 동일 시험에서 주입값만 0으로 바꾸면 `jumps = 0`에서 실패했다. [횟수·이동량·초과량 단언](../../../crates/dot-logger/src/logger/switch_tests.rs#L1055)

### RV-366 신규 — 잠금 재시도 보류가 실제 호출 기한 전에 풀릴 수 있다

**[리뷰어]** `begun`은 시험 스레드가 `spawn` 전에 잡고, `set_into`는 새 스레드가 실행돼야 30 ms 기한을 정한다. 시험은 첫 잠금 실패를 확인하고 큐 잠금을 푼 뒤 `begun + 40 ms`를 기준으로 보류를 해제한다. 호출 시작이 10 ms보다 늦으면 실제 기한까지 남은 시간에 잠금을 얻을 수 있다. 저장소 밖에서 시험 호출 스레드의 `set` 진입만 120 ms 늦춘 실행은 `Timeout`을 반환했지만, 기한 뒤 잠금 획득이 없어서 `late_locks = 0`으로 시험이 실패했다. 최초 실패 뒤 보류가 실제 호출 기한을 지난 다음에만 풀리도록 호출자의 기한을 공유하거나, 재시도 진입을 확인한 시점부터 기한 길이만큼 대기한다. 첫 재시도 진입 전에 긴 선점을 주는 경우까지 다루려면 시험용 시계를 제어한다. [시험의 시작점·해제](../../../crates/dot-logger/src/logger/switch_tests.rs#L1221), [실제 기한 계산](../../../crates/dot-logger/src/logger/switch.rs#L795), [재시도 보류](../../../crates/dot-logger/src/logger/switch.rs#L844)

`hold_retry`를 끝까지 켜 두고 시험 스레드가 큐 잠금을 유지한 독립 실행에서는, 호출자가 `HOOK_WAIT = 10 s` 뒤 재시도하고 `Timeout`으로 약 10.0005초에 끝났다. 이 상한은 보류 루프의 안전장치다. 기한 뒤 획득 시나리오의 순서 보장은 RV-366과 별개다. [상한](../../../crates/dot-logger/src/logger/switch.rs#L410), [잠금 재시도](../../../crates/dot-logger/src/logger/switch.rs#L274)

### 후속 의견

- 합산 시험은 실시간 400 ms 입장 기한과 500 ms 유예를 사용하므로 큰 선점이 있으면 유효한 최소 세 번의 주입 표본을 얻기 전에 종료할 수 있다. 이 경우 단언이 실패하므로 RV-364의 거짓 통과는 재현되지 않는다. 긴 선점이 실제 CI에서 문제가 되면 시간 입력 전체를 제어하는 시험으로 옮길 수 있다. 일반 재확인 계수 `rechecks`는 이번 변경 뒤 소비처가 없으므로 다음 시험 정리 때 제거할 수 있다. [합산 시험](../../../crates/dot-logger/src/logger/switch_tests.rs#L1043), [일반 재확인 계수](../../../crates/dot-logger/src/logger/switch.rs#L981)

### 독립 검증

| 실행 | 결과 |
|---|---|
| `cargo +1.96.0 test -q -p dot-logger --features remote --lib --locked switch` · `cargo +1.85.0 test -q -p dot-logger --features remote --lib --locked switch` | Linux에서 각 40개 통과 |
| `cargo +1.85.0 check -q -p dot-logger --features remote --locked` · `cargo fmt --check` · `git diff --check 6894c44..84f310a` | 통과 |
| `rustc +1.96.0 --edition=2024 --test`로 저장소 밖에서 고정 커밋 시험 빌드·실행 | 주입 기본 표본과 주입 0회 검출, RV-366의 호출 시작 지연, 보류 미해제 시 10초 종료를 확인했다. |

**미확인** 이번 커밋의 macOS·Windows CI와 전체 feature 행렬 독립 재실행. 22:35 KST에 직전 코드 `0e7b4db`의 run을 조회했으며 macOS contracts 두 건은 실행 중이었다. [직전 브랜치 CI run 48067238165](https://github.com/lim8603/dot-logger/actions/runs/48067238165), [개발 검증 EV-159](../verification_evidence.md#ev-159)

### 처리담당 (개발 세션) — 9차 재확인 조치 (2026-12-08)

| ID | 판정 | 조치 | 검증 근거 |
|---|---|---|---|
| RV-366 | 수용 | 보류 해제 시점을 시험 시작이 아니라 **재시도 진입을 관측한 시각**부터 잰다(기한 30 ms + 10 ms). 호출자는 첫 시도가 실패하기 전에 기한을 정하므로, 이 시점은 호출 스레드가 아무리 늦게 시작해도 호출자의 기한 뒤다 | `a_lock_got_after_the_deadline_admits_nothing`(두 Rust 통과). 돌연변이: 획득 뒤 기한 확인 제거 → 검출 |

로컬(`a84d306`): 스위치 시험 두 Rust 각 40 Pass, 두 Rust 워크스페이스 각 **959 Pass**·5 ignored(`--no-fail-fast`), `-p dot-logger --all-features --lib` 10회 반복 통과, Clippy(워크스페이스 all-features 1.96.0, `-p dot-logger` `remote` 1.85.0) 0. 시험 한 개만 바뀌어 feature 행렬은 다시 돌리지 않았다(직전 `84f310a` 23/23).

## 14. 10차 재확인 (2026-12-08)

**Pass.** `task-052-s1-ci-fix`의 `4c096aa..e137bc3`에서 잠금 재시도 시험 하나의 변경을 확인했다. 재시도 신호를 본 뒤부터 보류 해제까지 기다리므로 호출 스레드가 늦게 시작해도 보류가 실제 호출 기한 전에 풀리지 않는다. 신규 차단 지적은 **P1 0건 · P2 0건 · P3 0건**이다.

| ID | 중요도 | 판정 | 재확인 근거 |
|---|---|---|---|
| RV-366 | P2 | 조치 확인 | 호출 시작을 120 ms 늦췄던 9차 재현 순서가 통과했다. 늦은 잠금 획득을 확인하는 단언은 그대로이며, 기한 검사를 제거한 대조 실행은 그 단언에서 실패했다. |

`set_into`는 잠금을 시도하기 전에 실제 시계에서 30 ms 뒤를 기한으로 정한다. 시험 스레드의 `seen`은 첫 잠금 획득 실패 후 호출자가 재시도 횟수를 올린 다음에 읽은 값이다. 호출자의 시작 시각을 `t0`로 두면 `t0 ≤ seen`이고, 잠금을 푼 뒤 보류를 해제하는 시각은 `seen + 40 ms` 이후다. 따라서 관측에 성공해 보류를 해제하는 모든 실행에서 실제 기한 `t0 + 30 ms`보다 늦다. 선점이 추가되면 해제 시점은 더 늦어진다. `late_locks = 1`, 큐 비어 있음, 다음 ID 1은 실제 재획득 경로와 미입장을 함께 확인한다. [호출자 기한 계산](../../../crates/dot-logger/src/logger/switch.rs#L795), [재시도 신호](../../../crates/dot-logger/src/logger/switch.rs#L843), [보류 해제 및 단언](../../../crates/dot-logger/src/logger/switch_tests.rs#L1224)

### 후속 의견

- 극단적인 선점으로 호출자가 첫 실패 뒤 이미 기한을 넘긴 경우에는 재시도 신호 자체가 없을 수 있다. 시험은 이 경우 관측 대기 상한에서, 보류 훅은 미해제 시 기존 10초 상한에서 끝난다. 이는 관측 뒤 보류가 기한 전에 풀리던 RV-366과 별개의 시험 스케줄 한계다. 기존에 로그가 남지 않은 워크스페이스 간헐 실패의 시험 이름도 미확인이다. [재시도 전 기한 검사](../../../crates/dot-logger/src/logger/switch.rs#L274), [보류 훅](../../../crates/dot-logger/src/logger/switch.rs#L848), [과거 검증 기록](../verification_evidence.md#ev-159)

### 독립 검증

| 실행 | 결과 |
|---|---|
| `cargo +1.96.0 test -q -p dot-logger --features remote --lib --locked switch` · `cargo +1.85.0 test -q -p dot-logger --features remote --lib --locked switch` | Linux에서 각 40개 통과 |
| `rustc +1.96.0 --edition=2024 --test`로 고정 커밋 복사본의 시험 실행 | 시작 지연 120 ms를 재현한 실행은 통과했다. 같은 실행에서 획득 직후 기한 검사를 제거하자 `late_locks = 0`으로 실패했다. |
| `cargo fmt --check` · `git diff --check 4c096aa..e137bc3` | 통과 |

**미확인** 이번 시험 변경을 포함한 macOS·Windows CI. 22:43 KST 조회에서 직전 코드 `0e7b4db`의 macOS contracts 두 건은 실행 중이고 macOS exchange 쓰기는 취소 상태였다. [직전 브랜치 CI run 48067238165](https://github.com/lim8603/dot-logger/actions/runs/48067238165), [개발 검증 EV-159](../verification_evidence.md#ev-159)

### 개발 세션 — 최종 수락 (2026-12-09)

10차 재확인 Pass 뒤 최종 후보 `cad8b37`의 브랜치 CI run [`48073635741`](https://github.com/lim8603/dot-logger/actions/runs/48073635741)이 **19/19 Pass**했다(3 OS × 2 Rust contracts·exchange·audit·통합 표면·raw-memory). Human 지시(2026-12-08 「리뷰 완료하고 푸쉬해」)대로 main에 반영한다. **REV-092 Closed.**
