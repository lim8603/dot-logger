# REV-086 — TASK-050 단계 2 네트워크 출력·손실 회계·종료 독립 리뷰

| 항목 | 내용 |
|---|---|
| 일자 / 리뷰어 | 2026-12-02 / Codex |
| 대상 | [요청서](REV-086_REQUEST.md), 문서 `59ac332`, 제품·시험 `e806590..8afddc2`, API §25.2·EV-147~152 |
| 종합 판정 | 최초·1차·2차 재확인 **Conditional**, 최종 3차 재확인 **Pass** |
| 상태 | **Closed**(2026-12-02, RV-293~308 총 16건 조치 확인·최종 추가 지적 0건) |

## 1. 요약정리

**최초 P1 2건, P2 8건, P3 1건.** 마지막 구독 핸들이 해제되는 도중에는 봉인이 미정산 사본을 남긴 채 확정될 수 있다. 리스너 정지 요청은 host에서 차단 잠금을 잡아 종료 기한 보고를 지연시킬 수 있다. 재확인에서 지적 5건을 추가했고, 최종 3차 재확인에서 전체 16건의 조치를 수락했다.

| 확인 | 결과 |
|---|---|
| 독립 실행(Rust 1.96.0) | logger 단위 40개, ledger 13개, 네트워크 출력 통합 13개, client 네트워크 통합 10개, heap 1개가 통과했다. 아래 지적은 계약 대조와 코드 경로 분석으로 확인했다. |
| CI·품질 게이트 | `3b1ba5e`의 CI 19/19는 EV-149~151과 대조했다. `8afddc2` run 46878575775는 확인 시 진행 중이었다. fmt, 공개 표면 42/60, 레시피 5개, NFR-008 guard 및 외부 소비자 1.96.0(기본·remote 실행, full 빌드)이 통과했다. |
| 패리티·RT | S1의 파일 기본 경로, legacy tap과 네트워크 출력 동시 선언 거절, Q7 속성 16개를 대조했다. 복사는 host 분배 턴에서 이뤄지고 RT writer는 네트워크 잠금·IO를 잡지 않는다. K11은 복사한 턴에만 깨운다. K14는 기본 빌드에서 빈 계측 함수와 ZST이며 facade 표면 밖이다. |
| 종료 순서 | 마지막 분배 뒤 정지 플래그를 Release로 게시하고 worker가 Acquire로 먼저 읽은 뒤 빈 링을 확인하는 순서는 종료 표시를 대신할 수 있다. 스레드 종료 + 봉인은 정상 배수 완료의 판단에 쓸 수 있다. 비정상 종료와 구독 종료가 겹칠 때의 문제는 RV-293·299에 적었다. |
| 발행·호환 | 마지막 `finish` 직후 시각을 보관하고 marks를 정리한 뒤 셀을 게시하는 정상 경로, 파일 없음의 `Some(false)`, `Shutdown::is_success()`의 `Closed` 요건을 확인했다. CHANGELOG는 기한 뒤 발행의 의미 변경과 `files_late`·`files_settled()`를 통한 이관을 담고 있다. |
| 시험 기한 | 3 s 완화 뒤에도 의도한 훅은 첫 보고까지 유지된다. `Incomplete`·미확정·회수 뒤 `Closed`의 판정은 그대로 검증한다. ledger의 과반 문턱도 합리적이며, 쓰기와 읽기의 경합 여부 및 실패 시 정리는 RV-302에 적었다. |

## 2. 파일 변경표

| 구분 | 파일 | 내용 |
|---|---|---|
| 생성 | 이 리뷰 문서 | 지적 11건과 근거 |
| 수정 | [project_state.md](../../06_evolution/project_state.md) | REV-086 Open 등록 |
| 검토 | [hub](../../../crates/dot-logger/src/adapters/remote/hub.rs), [ledger](../../../crates/dot-logger/src/adapters/remote/ledger.rs), [remote](../../../crates/dot-logger/src/logger/remote.rs), [host](../../../crates/dot-logger/src/logger/host.rs) | 회계, 봉인, 수명, 종료 판정 |
| 검토 | [loss_file](../../../crates/dot-logger/src/logger/loss_file.rs), [budget](../../../crates/dot-logger/src/logger/budget.rs), [output](../../../crates/dot-logger/src/logger/output.rs), [profiling](../../../crates/dot-logger/src/profiling.rs) | 구성 검증, 예산, 손실 요약, 선택 계측 |
| 검토 | [README](../../../README.md), [CHANGELOG](../../../CHANGELOG.md), [EV-147~152](../verification_evidence.md#ev-147), [외부 소비자](../../../tests/api-consumer/src/main.rs) | 공개 계약과 검증 근거 |

## 3. 클래스(타입) 변경표

리뷰 세션에서 수정한 타입은 없다. 대상 diff의 주요 타입은 아래와 같다.

| 대상 diff | 파일 | 타입 | 역할 |
|---|---|---|---|
| 수정·추가 | `adapters/remote/{hub,ledger}.rs` | `Subscription`, `RemoteHub`, `Ledger`, `Progress`, `Published`, `Group` | 구독, 전이 계수, 구간별 게시 |
| 추가 | `logger/{remote,host,loss_file}.rs` | `Network`, `NetworkThread`, `Files`, `LossFile`, `Sampler`, `Sample` | 스레드 감독, 파일 발행 판정, 손실 파일 |
| 수정·추가 | `logger/{mod,output,network,health}.rs` | `NetworkOutput`, `FacadeReport`, `NetworkReport`, `NetworkHealth`, `SubscriptionCounts`, `RingCounts`, `Durability` | 구성과 공개 보고 |

## 4. 리뷰 포인트

### 지적 요약

| ID | 중요도 | 위치·계약 | 문제 | 처리 제안 | 처리담당 판정 | 상태 |
|---|---|---|---|---|---|---|
| RV-293 | **P1** | [hub.rs:694](../../../crates/dot-logger/src/adapters/remote/hub.rs#L694) · §5.4 | 마지막 구독 Drop과 봉인이 겹치면 미정산 상태를 확정하고 이후 계수가 변한다 | 구독 핸들의 강한 참조 수와 무관하게 봉인 구간에서 전 사본을 정산 | 수용 | Closed |
| RV-294 | **P1** | [remote.rs:897](../../../crates/dot-logger/src/logger/remote.rs#L897) · §5.9 | host가 리스너 정지 중 ledger를 차단 대기해 기한 보고를 놓칠 수 있다 | 리스너가 자체 정리를 하게 하거나 정지 절차 전체를 비차단화 | 수용 | Closed |
| RV-295 | P2 | [ledger.rs:435](../../../crates/dot-logger/src/adapters/remote/ledger.rs#L435) · §5.4 | 퇴역 구독의 미정산 사본이 같은 칸에 들어온 새 구독에 기록된다 | 정산 시 구독 ID 확인 또는 칸을 항목 끝까지 보유 | 수용 | Closed |
| RV-296 | P2 | [ledger.rs:644](../../../crates/dot-logger/src/adapters/remote/ledger.rs#L644), [loss_file.rs:206](../../../crates/dot-logger/src/logger/loss_file.rs#L206) · §5.4 | 서로 다른 시점의 합계·구독 표본이 파일에 같은 손실을 두 번 쓸 수 있다 | 파일용 합계와 구독 상세를 같은 게시 시점에서 취득하고 stale 표시 유지 | 수용 | Closed |
| RV-297 | P2 | [loss_file.rs:195](../../../crates/dot-logger/src/logger/loss_file.rs#L195) · S5 | 첫 성공 표본 이전 손실을 기준선으로 흡수한다 | 세션 시작의 0 표본을 사용하고 첫 표본이 마지막인 경우도 기록 | 수용 | Closed |
| RV-298 | P2 | [loss_file.rs:262](../../../crates/dot-logger/src/logger/loss_file.rs#L262) · S5 | 1,024칸을 채운 원인들과 다른 원인이 들어오면 합치지 못하고 버린다 | 원인별 집계 자리를 예약해 과밀 시에도 건수·바이트 보존 | 수용 | Closed |
| RV-299 | P2 | [remote.rs:587](../../../crates/dot-logger/src/logger/remote.rs#L587) · §5.9 | 정지 요청 뒤 네트워크 panic·오류를 정상 종료와 같은 상태로 보고한다 | 정상 배수·기한 취소·실패를 구분하고 종료 중 실패도 기록 | 수용 | Closed |
| RV-300 | P2 | [loss_file.rs:149](../../../crates/dot-logger/src/logger/loss_file.rs#L149), [ledger.rs:228](../../../crates/dot-logger/src/adapters/remote/ledger.rs#L228) · §5.10 | 관리 대상 표본·증분·기록 버퍼의 동시 할당이 예약 산식에서 빠진다 | 작업 버퍼를 선할당하고 동시 보유 피크를 예약에 반영 | 수용 | Closed |
| RV-301 | P2 | [host.rs:754](../../../crates/dot-logger/src/logger/host.rs#L754), [mod.rs:442](../../../crates/dot-logger/src/logger/mod.rs#L442) · §5.9 | 보조 CAS의 `Failed`가 다른 셀이 Pending인 보고를 실패 확정으로 바꾸지 못한다 | 셀 실패를 판정과 진단에 전달하고 두 셀 시험 추가 | 수용 | Closed |
| RV-302 | P2 | [ledger_tests.rs:549](../../../crates/dot-logger/src/adapters/remote/ledger_tests.rs#L549) | freshness 시험이 경합 없이 통과할 수 있고 독자 단언 실패 뒤 writer가 종료하지 않는다 | 시작 동기화와 unwind 안전한 종료를 적용하고 돌연변이 재확인 | 수용 | Closed |
| RV-303 | P3 | [README.md:200](../../../README.md#L200), [logger rustdoc](../../../crates/dot-logger/src/logger/mod.rs#L43) · NFR-010 | 기한까지 ACK를 보장하는 듯하고 네트워크 전용의 무파일 설명에 명시적 파일 옵션 예외가 빠졌다 | 기한 내 시도와 기한 시 정산을 구분하고 무파일 기본 동작에 예외 표기 | 수용 | Closed |

### 상세 내역

#### RV-293 — 봉인이 해제 중인 구독을 건너뛴다

**[리뷰어]** registry는 `Weak<Subscription>`만 보관한다. 마지막 strong 참조가 내려가 `Subscription::drop`이 시작되면, destructor가 ledger를 잡기 전이라도 `Weak::upgrade`는 실패한다. 예를 들어 ACK 대기 사본 한 건을 가진 구독의 마지막 참조가 내려가고, 그 스레드가 ledger 획득 직전 선점되면 host가 먼저 `try_seal`할 수 있다. `end_all`은 그 구독을 건너뛰고 `sealed`를 게시한다. 기한 보고의 `finalized`가 참이어도 `ack_pending`이 남으며, 다른 손실이 없다면 `is_lossless()`가 참일 수 있다. Drop이 재개되면 `close`에 봉인 이후 전이 방지가 없어 `unacked`가 뒤늦게 증가한다. 이미 poison된 구독 상태를 `end_all`이 만났을 때도 `ended`만 세우고 큐 계수는 남긴다. 구독 수명과 독립된 정산 자료를 사용해 마지막 strong 해제·봉인·늦은 Drop 순서에서 건수와 바이트, 최종 순간값 0 및 봉인 뒤 변화 0을 확인한다.

#### RV-294 — 리스너 정지 호출이 host의 기한 감시를 막는다

**[리뷰어]** host는 파일+tap이면 core Closed 직후, 네트워크 출력이면 `network.done()` 뒤 `remote.request_stop()`을 호출한 다음 기한 보고를 점검한다. 이 호출은 `hub.close()`에서 `Shared::ledger()`의 차단 잠금을 쓰고 구독도 정리한다. 리스너가 잠금을 쥔 채 지연되면 host가 `Incomplete`를 보낼 수 없고, 지연이 수신 상한을 넘으면 호출자는 `Unresponsive`를 받는다. 봉인 뒤에도 리스너의 늦은 `next`·ACK가 ledger 획득을 시도하므로 같은 문제가 가능하다. 계수 게시의 `Published::snapshot`과 health 캐시 또한 host 보고에서 차단 잠금을 사용한다. 봉인 재시도 시험과 별도로, tap 정지 및 보고 캐시 경합 중에도 기한 보고가 나오는지 검증한다.

#### RV-295 — 항목 진행 정보의 칸이 새 구독을 가리킨다

**[리뷰어]** `Progress`에는 구독 ID와 슬롯 인덱스가 함께 있다. `finish`는 ID를 버리고 슬롯 인덱스만 `step`에 넘긴다. offer 이전에 해당 구독이 종료되고, 최근 8개에서 밀려난 뒤 새 구독이 같은 칸을 받으면 새 구독은 `targeted = 0`인 상태에서 이전 구독의 `not_offered`를 받는다. 전체 합계는 맞아도 새 구독의 보존식과 손실 귀속이 틀린다. 항목을 시작한 뒤 offer를 보류하고, 구독 종료·퇴역·재가입을 차례로 수행한 뒤 합계와 새 구독을 모두 검증한다.

#### RV-296 — 묶음별 게시를 손실 파일에서 같은 시점처럼 사용한다

**[리뷰어]** 묶음 각자의 보존식은 독립적인 seqlock으로 유지된다. 합계와 구독 칸은 별도 시각이며 둘 다 읽기 성공이면 `stale = false`다. 예를 들어 합계를 읽은 직후 손실 1건이 게시되고 최신 구독 칸을 읽으면 첫 표본의 합계 증분은 0, 구독 증분은 1이다. sampler는 구독 1건을 기록한다. 다음 표본에서 합계가 따라오면 구독 증분은 0이고 같은 손실을 구독 0으로 또 기록한다. 반대 순서의 시차는 잘못된 구독 귀속을 만든다. 손실 파일에는 일관된 표본 또는 처리 순서가 검증된 증분을 사용한다. 별도로 `Network::report`가 봉인 전 기한 보고에서도 `counts.stale = false`를 강제하므로 fallback을 사용한 보고에 그 표시를 유지한다. 재현 시험은 합계와 구독 칸 사이에서 게시를 진행시킨 뒤 최종 파일의 건수·바이트와 합계를 비교한다.

#### RV-297 — 첫 표본까지 발생한 손실이 사라진다

**[리뷰어]** `Sampler::new`는 `last = None`으로 시작한다. 첫 표본은 증분 계산 없이 저장하고, `last = true`여도 같은 분기에서 반환한다. host의 첫 표본은 ready 통지와 첫 분배 이후라 그전에 접수·복사된 기록이 손실로 정산될 수 있다. stale 표본을 건너뛰면 이 구간은 더 길어진다. 세션 원점의 손실 0을 기준으로 첫 표본을 계산하고, 첫 성공 표본이 종료 표본인 경우도 flush한다.

#### RV-298 — 가득 찬 초 버퍼에 새 원인이 들어오면 구간을 버린다

**[리뷰어]** 기존 1,024개 구간 중 같은 원인이 없으면 `close`가 `coarsened`와 `dropped`를 올리고 새 구간을 폐기한다. 이 경로는 다수 구독에서 한 원인의 증감이 반복되어 버퍼가 가득 찬 뒤 다른 원인이 처음 생기면 큐 공간이 충분해도 발생한다. S5의 버퍼 합침은 건수·바이트 보존이고 큐 포화가 별도의 폐기 조건이다. 원인별 합침 자리를 확보하고, 한 원인으로 한도까지 채운 뒤 다른 원인을 종료시키는 경계 시험에 건수·바이트를 넣는다.

#### RV-299 — 정지 요청 뒤 발생한 네트워크 실패 표시가 없다

**[리뷰어]** `failed()`는 stop 이전에 끝난 스레드만 검사한다. stop 이후 `poll()`은 `join()` 오류를 버리고, `drain()`의 hub 오류도 정상과 같은 `()`로 돌아온다. 예를 들어 ACK 대기 중의 panic은 위치 정산을 거치지만 최종 `counts.failed`는 거짓으로 남는다. `Closed`는 정리 완료로 유지하되 정상 배수·취소·비정상 반환을 보존해 `failed`를 맞춘다. ACK 대기에서 실패를 주입해 파일 판정과 네트워크 실패 표시를 함께 검증한다.

#### RV-300 — 관리 예약에 동시에 살아 있는 버퍼가 빠진다

**[리뷰어]** `control_bytes`는 초 버퍼·큐·열린 구간과 표본 2개를 예약한다. `sample()`은 두 표본을 보유한 채 매회 구독 수에 비례하는 `grown` Vec를 새로 만들고 기록 스레드도 별도 `BufWriter`를 가진다. `mem::take(&mut self.open)`은 초마다 선할당 용량을 버려 이후 다시 할당한다. hub 산식은 각 묶음의 게시 배열과 캐시를 예약하지만, snapshot용 복제 배열 및 구독 반환 Vec와 `Sample::new`의 변환 목록이 동시에 존재하는 내부 경로도 있다. 사용자에게 이미 반환된 보고를 제외하더라도 관리 경로의 피크는 적힌 두 표본과 캐시만으로 산정되지 않는다. 선할당 또는 재사용으로 상한을 정하고 최대 구독의 loss_file 표본·회전·종료가 겹치는 경우의 피크를 확인한다.

#### RV-301 — Failed 셀과 Pending 셀이 함께 있으면 실패가 확정되지 않는다

**[리뷰어]** host의 보조 CAS는 스레드가 셀을 게시하지 않고 끝나면 `CELL_FAILED`로 바꾸지만 `io_failed`를 세우지 않는다. `files()`는 하나가 Failed이고 하나가 Pending인 상태에서 `published = false`·`late = None`을 반환한다. `files_settled()`는 Failed 여부를 받지 않아 core 성공과 `io_failed = false`에서 미확정으로 남는다. §5.9는 Failed 하나로 실패 확정이다. 기존 finish 실패 주입은 `io_failed`를 함께 올리므로 이 경로를 검출하지 못한다. 셀 게시 전에 반환하는 스레드 하나와 셀 게시가 보류된 스레드 하나를 조합해 실패 확정을 검증한다. 마지막 finish 뒤 정리 panic 주입도 별도로 필요하다. 현재 `marks` 정리는 `io_main`의 catch 바깥이다.

#### RV-302 — freshness 시험의 경합과 실패 종료를 확인하지 않는다

**[리뷰어]** 독자가 쓰기 첫 게시 전 2,000회를 읽어도 과반 fresh를 충족할 수 있다. 또한 보존식 단언이 독자 스레드에서 실패하면 `reader.join().unwrap()`이 stop 설정 전 panic하고, scope가 종료되지 않는 writer를 기다린다. 쓰기 시작을 동기화하고 읽는 동안 게시가 진행됐는지 확인한다. 독자의 성공 여부를 받은 뒤에 writer를 끄고 단언을 전파한다. 기존 단일 seqlock으로 되돌린 검사용 빌드와 보존식 단언 실패를 각각 제한된 시간 안에 검출한다.

#### RV-303 — 보장표에 기한 정산과 선택 파일 쓰기를 명시한다

**[리뷰어]** README·rustdoc 표의 기한 열은 “Subscribers' acknowledgements”라고만 적는다. 정지 때 ACK 대기는 기한 또는 lease까지이며, 기한 시에는 미전송·미확인 사본이 손실 회계로 넘어간다. 이 차이를 표에 명시하고 README의 네트워크 전용 무파일 설명에 명시적 `loss_file` 예외를 함께 둔다. 실시간 스냅샷의 보존식 보장도 묶음 내부와 정상 표본 조건을 명시한다.

### 처리담당

| 지적 | 판정(수용·보류·대안·기각) | 처리 내용 | 검증 근거 |
|---|---|---|---|
| RV-293 | 수용 | 봉인을 ledger 쪽 정산으로 바꿨다. `Ledger::seal`이 열린 항목을 닫은 뒤 아직 Active인 칸을 칸 자체의 순간값으로 정산한다(`in_queue` → `cut`, `ack_pending` → `unacked`, 칸 종료). 핸들 도달 여부(해제 중·poison)와 무관하다. 봉인 뒤에는 `step`·`end`가 아무것도 세지 않는다. `try_seal`은 `seal_held`(핸들로 끝낼 수 있는 구독 → ledger 정산 → `abandon` → 게시) | `ledger_tests::a_seal_settles_a_stream_whose_last_handle_is_being_dropped`(잠금을 쥔 채 다른 스레드가 마지막 핸들을 내리고 `strong_count == 0` 확인 뒤 봉인: `unacked` 1·`cut` 1·순간값 0, 늦은 destructor 뒤 스냅샷 불변), `…a_seal_settles_a_poisoned_stream_from_the_ledger`. 칸 정산을 끈 돌연변이에서 둘 다 실패 |
| RV-294 | 수용 | host의 리스너 정지가 ledger를 기다리지 않는다. `RemoteHub::try_close`(입장은 바로 닫고 `try_lock`으로 구독 종료)를 쓰고, 못 잡으면 `poll_stopped`가 매 턴 다시 시도한다. host가 쓰는 다른 hub 경로는 이미 비차단이다(봉인 `try_lock`, `Published` 읽기). `Published.last`·`network_last` 잠금은 독자끼리 값 복사 동안만 쥐어 IO·대기가 없으므로 그대로 두었다 | `logger::tests::a_listener_holding_the_hub_lock_does_not_delay_the_deadline_report`(파일 + tap, ledger를 쥔 채 종료 → 기한에 `Incomplete`·파일 판정 확정, 놓으면 `Closed`). `hub.close()`로 되돌린 돌연변이는 8 s 뒤 `Unresponsive`로 실패 |
| RV-295 | 수용 | 항목 정산이 칸 번호만 믿지 않는다. `Ledger::slot_of(id, slot)`로 그 칸이 아직 같은 구독인지 확인하고, 아니면 합계에만 센다(`finish`·`owed`) | `…an_owed_copy_of_a_retired_stream_does_not_land_on_the_slot_reused`(항목 시작 → 종료 → 8개 종료로 퇴역 → 새 구독이 같은 칸 → 항목 끝: 합계 `not_offered` 1, 새 구독 0·보존식). 확인을 뺀 돌연변이에서 실패 |
| RV-296 | 수용 | `Published`에 게시 전체를 감싸는 `epoch`(게시 중 홀수)를 두었다. 손실 파일은 `consistent_into`로 모든 묶음을 한 게시 시점으로 읽고, 실패한 표본은 건너뛴다(다음 표본이 증분을 덮음). 마지막 표본은 성공할 때까지 매 턴 재시도한다. `Health` 독자는 묶음별 seqlock 그대로다. `Network::report`의 `stale = false` 강제를 없앴다(최종 보고는 모든 writer가 join된 뒤 읽어 fresh) | `…a_consistent_read_matches_the_totals_to_the_streams`(writer가 게시하는 동안 일관 읽기마다 L3 합계 = 구독 합, 할당 0). epoch 확인을 뺀 돌연변이에서 실패 |
| RV-297 | 수용 | 표본기가 원점의 0 표본에서 시작한다. 첫 표본도 증분을 계산하고, 첫 표본이 마지막이어도 기록한다 | `loss_file::tests::losses_before_the_first_sample_count_from_the_origin`, `…growth_of_a_retired_subscription…` 기대값 갱신(첫 3건이 구독 7로 남음) |
| RV-298 | 수용 | 초 버퍼의 마지막 `CAUSES.len()`(11)칸을 아직 없는 원인용으로 남긴다(`MERGE_AT = 1,013`). 그 위에서는 같은 원인으로만 합쳐 건수·바이트가 보존되고 `dropped`는 큐 포화·쓰기 실패에서만 생긴다 | `…a_cause_new_to_a_full_second_takes_a_kept_place`(한 원인으로 1,024건을 닫은 뒤 11개 원인 × 3회: 원인별 건수 일치·`dropped` 0). 옛 동작 돌연변이에서 실패 |
| RV-299 | 수용 | 네트워크 스레드가 끝난 이유를 돌려준다(`drain` → `Result`: 비우기·봉인 `Gone`·기한 취소는 `Ok`, hub·링 오류는 `Err`, panic은 join 오류). 정지 뒤 `poll`이 실패를 보면 host가 `network_failed`를 세워 보고의 `failed`가 참이 된다. `Closed` 의미는 그대로 | `logger::tests::a_network_failure_while_finishing_is_reported`(읽지 않는 구독 + ACK 대기 중 결함 주입 → `Closed`·`failed`·`cut` 1·`finalized && reclaimed`). 플래그를 빼면 실패 |
| RV-300 | 수용 | 손실 파일 경로가 시작 뒤 할당하지 않는다. 표본 두 개·증분 목록·hub 스냅샷을 미리 잡아 재사용하고, 열린 구간은 `pop`으로 닫아 용량을 유지한다. 기록기는 줄을 스택에서 서식하고 고정 8 KiB 버퍼에 모은다(회전 경로 포함, `<path>.1` 이름도 시작 때 계산). 네트워크 스레드의 ACK 대기는 합계 묶음만 스택으로 읽는다(`pending`). `control_bytes`에 증분 목록·스냅샷·기록 버퍼를 더했다 | `loss_file::tests::sampling_and_writing_allocate_nothing_after_start`(시험 빌드 전용 스레드별 계수 할당자 `test_alloc`: 표본 300회·초 경계 3번·마지막 표본 할당 0, `MIN_BYTES` 회전을 포함한 200줄 기록 할당 0), RV-296 시험의 일관 읽기 할당 0 |
| RV-301 | 수용 | 셀 하나라도 `Failed`면 보고의 `io_failed`가 서서 판정이 확정된다(host 보조 CAS 경로 포함 — `Files.failed`). 마지막 `finish` 뒤 정리(이벤트 창 해제)를 별도 `catch_unwind` 안으로 옮겨, 거기서 panic이 나도 셀이 `Failed`로 끝나고 `worker_failed`·`io_failed`가 선다 | `logger::tests::a_backup_failed_cell_settles_failure_while_another_is_pending`(시험 훅 `skip_io_cell`로 셀 없이 끝난 스레드 + 셀 보류 스레드 → 기한 보고 확정 실패), `…a_panic_in_the_io_cleanup_fails_the_files_and_still_closes`. 각 수정을 되돌린 돌연변이에서 실패 |
| RV-302 | 수용 | 독자는 writer의 첫 게시를 기다린 뒤 읽고, 읽는 동안 게시가 진행됐는지 단언한다. 독자 안의 drop guard가 실패 때도 writer를 멈추고 panic을 전파한다 | 단언 실패 주입 → 즉시 실패 보고(매달림 없음). S2 구조(단일 seqlock·대기 없음) 돌연변이 3/3회 실패, 묶음별·대기 없음도 실패. 단일 seqlock + 짧은 대기는 이 시나리오에서 통과 — 대기만으로도 fresh가 유지된다 |
| RV-303 | 수용 | README·`logger` rustdoc 표의 기한 열을 「가능한 만큼 송신·확인, 기한에 남은 것은 손실로 셈」으로 고치고, 네트워크 전용에 명시적 `loss_file` 예외를 적었다. `NetworkHealth`·README·CHANGELOG에 「등식은 각 fresh 묶음 안에서, 묶음 사이는 순간 어긋날 수 있음, 최종 보고는 전체 일치」를 명시했다 | rustdoc `-D warnings`(기본·all-features·remote) |

**공통 검증(2026-12-02, 조치 커밋):** 두 Rust(1.96.0·1.85.0) 워크스페이스 all-features 각 **844 Pass**·5 ignored(이전 833 + 새 시험 11), Clippy `-D warnings`(워크스페이스 all-features 두 Rust, dot-logger no-default·remote·profiling·remote+profiling, 1.85 no-default), fmt, 공개 표면 42/60 변화 없음, NFR-008 guard·외부 소비자(1.96.0) Pass, Miri(nightly-2026-10-26) `pool::` 부분 Pass(새 시험 할당자 확인). 시험 전용 `test_alloc`은 `unsafe`가 들어간 시험 빌드 전용 모듈이다 — 제품 unsafe 경계(pool/storage)는 그대로이고, Cargo.toml 설명에 적었다.

### [리뷰어] 1차 조치 재확인 (2026-12-02, Codex)

대상 `178f9f0..9f2c646`. 판정 **Conditional 유지**. 최초 11건 중 9건의 조치를 확인했다. RV-294·300은 일부 조치만 확인했으며 추가 지적은 P1 1건·P2 2건이다.

| 확인 | 결과 |
|---|---|
| 조치 확인 | RV-293 봉인 시 ledger 자체 정산·봉인 뒤 전이 차단, RV-295 칸 소유 확인, RV-296 epoch 일관 읽기·stale 보존, RV-297 원점 기준선, RV-298 원인별 자리, RV-299 종료 중 실패 전달, RV-301 실패 셀·정리 panic 처리, RV-302 시험 진행 확인·종료 guard, RV-303 보장표와 예외 기록 |
| 일부 조치 | RV-294는 ledger 경합 시험을 통과했지만 해당 잠금 안의 registry 차단 대기가 남았다. RV-300은 고정 ID의 정상 표본·기록 경로를 선할당했지만 퇴역 ID가 쌓이는 경로가 예약 상한을 넘는다. |
| 독립 실행(Rust 1.96.0) | logger 단위 47개·ledger 17개·네트워크 출력 통합 13개·client 네트워크 통합 10개·heap 1개, fmt 및 diff 공백 검사 통과. 임시 독립 probe에서 실제 `Sampler`와 저장소의 계수 할당자를 사용해 RV-305를 재현했다. RV-294 잔여·RV-304·306은 코드 경로로 확인했다. |
| CI | 마지막 확인 시 S6 `46878575775` 진행 중, 조치 `46882796448` 대기 중. |

**RV-294 잔여 · P1.** `try_close`는 ledger에는 `try_lock`을 쓰지만, 획득 뒤 `end_all`에서 registry를 `lock()`으로 잡는다. `try_seal`도 같은 경로다. 리스너의 `ack_batch → find`나 네트워크 스레드의 `offer_item → find`는 ledger 없이 registry만 보유할 수 있다. 이 스레드가 registry를 가진 채 지연되면 host는 ledger 획득에 성공하고도 기한 보고 전에 막힌다. ledger만 잡는 기존 시험은 이 경우를 검출하지 못한다. host가 호출하는 정산·정지 경로 전체를 비차단으로 만들고, registry만 보류한 기한 보고 시험을 추가한다. [hub.rs:489](../../../crates/dot-logger/src/adapters/remote/hub.rs#L489) · [hub.rs:723](../../../crates/dot-logger/src/adapters/remote/hub.rs#L723) · [hub.rs:856](../../../crates/dot-logger/src/adapters/remote/hub.rs#L856)

| ID | 중요도 | 위치·계약 | 문제 | 처리 제안 | 처리담당 판정 | 상태 |
|---|---|---|---|---|---|---|
| RV-304 | **P1** | [hub.rs:408](../../../crates/dot-logger/src/adapters/remote/hub.rs#L408), [hub.rs:489](../../../crates/dot-logger/src/adapters/remote/hub.rs#L489) · §5.4 | registry 안에서 소멸하는 임시 구독 핸들이 역순으로 ledger를 잡아 교착할 수 있다 | registry 보호 중 strong 핸들의 마지막 해제가 일어나지 않게 조회 구조 변경 | 수용 | Closed |
| RV-305 | P2 | [loss_file.rs:261](../../../crates/dot-logger/src/logger/loss_file.rs#L261) · §5.10 | 새 표본에서 사라진 구독의 열린 구간이 남아 선할당 한도를 넘는다 | 표본에서 사라진 키를 새 키 생성 전에 닫고 건수·바이트와 무할당을 검증 | 수용 | Closed |
| RV-306 | P2 | [loss_file.rs:454](../../../crates/dot-logger/src/logger/loss_file.rs#L454), [loss_file.rs:521](../../../crates/dot-logger/src/logger/loss_file.rs#L521) · API §25.2 S5 | 쓰기 버퍼 배출 실패 시 유실된 구간 수가 `loss_file_dropped`에 반영되지 않는다 | 버퍼에서 아직 확정되지 않은 구간 수를 추적하고 배출 실패 경계 시험 추가 | 수용 | Closed |

#### RV-304 — 조회가 registry를 잡은 채 ledger를 다시 잡는다

**[리뷰어]** `find(B)`는 registry guard 안에서 `Weak::upgrade`한 후보 A가 불일치하면 그 임시 Arc를 바로 내린다. A의 실제 스트림이 다른 스레드에서 먼저 참조를 내렸다면 이 임시 Arc가 마지막이다. 이 상태에서 `Subscription::drop → close → ledger()`가 실행된다. 한편 host가 ledger를 먼저 잡고 `end_all`에서 registry를 기다리면 양쪽 모두 진행할 수 없다. `subscriptions()`도 registry guard 안에서 임시 Arc를 해제한다. 단순한 host의 registry 재시도와 함께, 이 조회들이 registry를 쥔 채 destructor를 실행하지 않도록 고친다. 조회 중 마지막 strong 참조 해제와 종료 경로를 겹치는 회귀를 추가한다. [hub.rs:195](../../../crates/dot-logger/src/adapters/remote/hub.rs#L195) · [hub.rs:352](../../../crates/dot-logger/src/adapters/remote/hub.rs#L352)

#### RV-305 — 퇴역한 구독의 열린 구간이 초 경계까지 쌓인다

**[리뷰어]** `grown`은 현재 표본에 들어 있는 구독 ID만 다룬다. 직전 표본의 구독이 다음 표본 전에 퇴역하면 그 열린 구간에는 증분이 0인 항목이 들어오지 않아 초 경계까지 남는다. 따라서 `open`의 동시 키 수가 한 표본의 활성 + 최근 구독 수로 제한되지 않는다. 실제 sampler를 사용한 독립 probe에서 구독 한도 4, 매 10 ms의 최근 종료 구독 8개 전부 교체, 구독마다 Gap 1건을 입력했다. 18번째 표본(180 ms)에 열린 구간 144개가 예약한 143칸을 넘어 추가 할당 1회가 발생했다. 직전 표본에서 사라진 ID의 열린 구간을 새 ID 처리 전에 닫고, 퇴역 사이에 증가한 손실은 기존 방식대로 구독 0으로 귀속한다. 누적 건수·바이트와 시작 뒤 무할당을 같은 시험에서 확인한다.

#### RV-306 — 쓰기 오류가 버퍼의 유실 구간 수를 잃는다

**[리뷰어]** `write_out()`은 `write_all()`의 결과와 무관하게 버퍼를 비운다. 여러 구간이 버퍼에 들어간 뒤 최종 flush가 실패하면 `failed`만 올라가고 그 구간들의 `dropped`가 늘지 않는다. 회전이나 버퍼 부족으로 기존 버퍼를 배출하다 실패하면 호출부에서 새 구간 1개만 센다. 따라서 Degraded는 맞지만 보고의 `loss_file_dropped`가 실제로 잃은 요약 구간 수를 과소보고한다. 여러 줄 버퍼의 첫 쓰기 실패 및 부분 쓰기를 주입해 배출을 완료한 줄과 실패로 유실된 줄의 집계를 확인한다.

### [처리담당] 1차 재확인 지적 조치 (2026-12-02, 개발 세션)

| 지적 | 판정 | 처리 내용 | 검증 근거 |
|---|---|---|---|
| RV-294 잔여 | 수용 | host가 부르는 봉인(`try_seal`)과 리스너 정지(`try_close`)가 registry도 `try_lock`으로 잡는다. 못 잡으면 ledger를 놓고 `false`(다음 턴 재시도). `end_all`은 잡은 registry를 받는다 | `logger::tests::a_held_stream_registry_does_not_delay_the_deadline_report`(registry만 붙잡고 파일 + tap 종료·네트워크 전용 종료 둘 다 기한에 `Incomplete`, 네트워크는 `finalized` 거짓, 놓으면 `Closed`). `try_close`·`try_seal`을 각각 차단 잠금으로 되돌린 돌연변이에서 실패 |
| RV-304 | 수용 | registry가 `(id, Weak)`를 보관한다. `find`는 맞는 ID의 `Weak`만 복사해 registry를 놓은 뒤 올리고, `subscriptions`는 `strong_count`만 본다. 조회가 registry를 쥔 동안 남의 핸들을 올리지 않으므로 destructor(ledger 획득)가 registry 아래에서 돌지 않는다. `end_all`은 이미 ledger를 쥐고 구독을 먼저 끝내므로 그 안의 해제는 잠금을 잡지 않는다 | 시험 빌드 불변식: 조회 표시(스레드 지역) 중 끝나지 않은 구독의 destructor가 돌면 panic. `ledger_tests::lookups_never_drop_another_streams_last_handle`(가입·해제 반복 + 조회 2 스레드 300 ms). 옛 조회로 되돌린 돌연변이 3/3회 실패(0.3 s, 매달림 없음) |
| RV-300 잔여·RV-305 | 수용 | 표본 처리 끝에 이번 목록에 없는 구독의 열린 구간을 닫는다(새 키보다 먼저). 열린 구간은 한 표본의 키 수 안에 머문다. 퇴역 뒤 증가는 기존대로 구독 0 | `loss_file::tests::intervals_of_streams_no_longer_listed_close_without_allocating`(매 표본 새 구독 8개·Gap 1씩 300회: 할당 0, Gap 합 2,400 = 입력, `dropped` 0). 닫기를 끈 돌연변이에서 실패 |
| RV-306 | 수용 | `write_out`이 직접 쓰기 반복으로 몇 바이트가 나갔는지 알고, 실패하면 완전히 쓰지 못한 줄(부분 줄 포함) 수를 `lost`로 남긴다. 기록 스레드가 매 구간·flush 뒤 `take_lost`를 `loss_file_dropped`에 더한다 | `…a_failed_write_counts_every_buffered_line_it_lost`(3줄 버퍼, 첫 줄 + 5 B만 받고 실패 → `lost` 2, 파일에 완전한 줄 1 + 머리). 집계를 뺀 돌연변이에서 실패 |

**공통 검증:** 두 Rust 워크스페이스 all-features 각 **848 Pass**·5 ignored(새 시험 4), Clippy `-D warnings`(두 Rust 워크스페이스, dot-logger feature 4조합), fmt, rustdoc(기본·all-features), 공개 표면 42/60.

### [리뷰어] 2차 조치 재확인 (2026-12-02, Codex)

대상 `0905896..765c8c6`. 판정 **Conditional 유지**. RV-294·304를 확인했다. RV-300·305·306은 기존에 지적한 대표 사례가 개선됐으며, 아래 두 경계에서 추가 조치가 필요하다. 미해결 P1은 없다.

| 확인 | 결과 |
|---|---|
| RV-294·304 | host 경로의 ledger·registry 획득에 모두 `try_lock`을 쓴다. 일반 조회는 registry 아래에서 strong 참조를 만들거나 해제하지 않는다. `end_all`의 구독 상태 잠금은 ledger 순서 아래에 있고, 구독은 임시 strong 참조를 해제하기 전에 종료된다. 파일+tap 및 네트워크 전용의 registry 경합 시험이 통과했다. |
| RV-300·305 | 퇴역 구간이 표본 간 누적되는 문제와 기존 Gap 단일 원인 시험은 해결됐다. 표본 하나 안에서 구·신 키가 겹치는 피크는 RV-307에 남겼다. |
| RV-306 | 정상 데이터 구간의 부분 쓰기에서는 오류 지점 뒤 개행만 세며, 끝나지 않은 줄을 포함한다. 회전 머리 실패에서 데이터 구간과 머리가 함께 집계되는 문제는 RV-308에 남겼다. |
| 독립 실행 | Rust 1.96.0으로 logger 단위 50개, ledger 18개, 네트워크 출력 통합 13개, client 네트워크 통합 10개, heap 1개가 통과했다. fmt·diff 공백 검사 통과. 저장소의 실제 `Sampler`·`Writer`를 임시 harness로 불러 RV-307·308을 각각 재현했다. |
| CI | 마지막 확인 시 S6 `46878575775` 진행 중, `9f2c646` run `46882796448` 및 `765c8c6` run `46884598247` 대기 중. |

| ID | 중요도 | 위치·계약 | 문제 | 처리 제안 | 처리담당 판정 | 상태 |
|---|---|---|---|---|---|---|
| RV-307 | P2 | [loss_file.rs:277](../../../crates/dot-logger/src/logger/loss_file.rs#L277), [loss_file.rs:307](../../../crates/dot-logger/src/logger/loss_file.rs#L307) · §5.10 | 사라진 키를 제거하기 전에 새 키를 넣어 한 표본 처리 도중 예약을 넘을 수 있다 | 퇴역 키를 증분 적용 전에 닫고 최대 표본 크기에서 무할당 단언 | 수용 | Closed |
| RV-308 | P2 | [loss_file.rs:450](../../../crates/dot-logger/src/logger/loss_file.rs#L450), [loss_file.rs:491](../../../crates/dot-logger/src/logger/loss_file.rs#L491) · API §25.2 S5 | 회전 뒤 JSON 머리 쓰기 실패를 잃은 손실 구간 1건으로 더 센다 | 머리 기록과 구간 버퍼 집계를 분리하고 회전 중 머리 실패 검증 | 수용 | Closed |

#### RV-307 — 새 키를 먼저 넣어 예약 한도를 일시적으로 넘긴다

**[리뷰어]** `take()`는 277~301행에서 새 구간을 push한 뒤 307~316행에서 퇴역한 구독의 기존 구간을 닫는다. 따라서 한 번의 처리 도중 구·신 ID가 함께 버퍼를 점유한다. 실제 sampler에 합성 표본 두 개를 넣어 확인했다. 구독 한도 4의 표본당 최대 12개 ID를 서로 겹치지 않게 교체하고 각 ID의 L3 원인 6개에 증분을 주면, 최대 144개 키가 143칸 예약을 넘어 2번째 표본에서 할당 1회가 발생한다. 이 probe는 sampler의 입력 상한을 확인한 것이며, 실제 hub 부하에서 여섯 원인을 동시에 발생시키지는 않았다. 사라진 ID는 새 증분의 push 전에 닫고, 전체 원인·최대 ID 수가 겹치는 표본에서 건수·바이트 보존과 무할당을 단언한다.

#### RV-308 — 회전 머리 실패가 손실 구간을 한 건 더 센다

**[리뷰어]** 회전은 기존 파일의 구간 버퍼를 먼저 정상 배출하고, 새 파일에서 `start_file()`의 머리를 같은 버퍼로 써서 즉시 flush한다. 머리가 일부만 쓰이고 실패하면 `write_out()`은 그 개행을 `lost = 1`로 센다. `run()`은 실제로 쓰지 못한 새 구간 1건과 `take_lost()`의 머리 1건을 합쳐 `loss_file_dropped`를 2만큼 올린다. 실제 writer로 1,024 B 회전을 유도하고 새 머리를 5 B만 받은 뒤 실패하도록 주입해, 유실된 버퍼 구간이 0인데 `take_lost() == 1`인 것을 확인했다. 머리 실패 시에는 Degraded 상태와 쓰지 못한 새 구간 1건만 반영한다.

### [처리담당] 2차 재확인 지적 조치 (2026-12-02, 개발 세션)

| 지적 | 판정 | 처리 내용 | 검증 근거 |
|---|---|---|---|
| RV-307 | 수용 | 퇴역 구독의 열린 구간 닫기를 `take()` 맨 앞(증분 적용과 새 키 push 전)으로 옮겼다. 열린 구간은 어느 순간에도 한 표본의 키 수를 넘지 않는다 | `loss_file::tests::a_full_turnover_of_streams_never_exceeds_the_reserved_keys`(구독 한도 4, 표본마다 서로 다른 12개 ID × L3 원인 6개 증가, 20표본: 할당 0, 기록 건수 1,440 = 입력, `dropped` 0). 닫기를 뒤로 되돌린 돌연변이에서 실패 |
| RV-308 | 수용 | `start_file`은 머리 쓰기 앞뒤로 `lost`를 보존한다 — 머리는 구간이 아니므로 실패해도 잃은 구간 수에 들어가지 않는다(쓰려던 구간 1건은 호출부가 센다) | `…a_failed_header_after_rotation_counts_no_lost_interval`(1,024 B 회전, 새 머리 5 B 뒤 실패 → `take_lost()` 0). 보존을 뺀 돌연변이에서 실패 |

**공통 검증:** 두 Rust 워크스페이스 all-features 각 **850 Pass**·5 ignored(새 시험 2), Clippy `-D warnings`(두 Rust 워크스페이스, dot-logger no-default·remote), fmt.

### [리뷰어] 3차 조치 재확인 및 마감 (2026-12-02, Codex)

대상 `48255d2..8eb05f9`. 판정 **Pass**. RV-293~308 총 16건 조치를 확인했고, 이번 재확인에서 추가 지적은 0건이다.

- **RV-307 및 RV-300·305 잔여.** `Sampler::take()`가 현재 표본에서 사라진 구독의 열린 구간을 새 키를 넣기 전에 닫는다. 유지되는 구간과 새 구간의 키가 현재 표본 안에 있으므로 동시 보유 상한을 확인했다. 실제 sampler의 독립 probe에서 매번 12개 ID를 교체한 20표본 × L3 원인 6개를 처리해 입력과 출력이 1,440건·14,400 B로 일치했고, 추가 할당과 폐기는 각각 0이었다.
- **RV-308 및 RV-306 잔여.** 회전 전에 기존 구간 버퍼를 성공적으로 배출하고, 새 머리 기록 전후로 구간 유실 계수를 보존한다. 기록 스레드 경로의 독립 probe에서 1,024 B 회전 뒤 새 머리 5 B만 기록되도록 실패를 주입했다. 이전 6개 구간은 회전 파일에 남았고, 실패가 표시되며 `loss_file_dropped`는 새 구간 1건만 셌다.
- **검증.** Rust 1.96.0에서 logger 단위 52개, ledger 18개, 네트워크 출력 통합 13개, client 통합 10개, heap 1개가 모두 통과했다. 독립 probe 2개와 fmt·diff 공백 검사도 통과했다. 조치 커밋 CI run `46885581527`은 마지막 확인 시 대기 중이었다. TASK-050의 CI 확인과 완료 기준 수락은 개발 세션에서 이어 간다.
