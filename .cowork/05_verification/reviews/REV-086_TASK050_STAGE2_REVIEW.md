# REV-086 — TASK-050 단계 2 네트워크 출력·손실 회계·종료 독립 리뷰

| 항목 | 내용 |
|---|---|
| 일자 / 리뷰어 | 2026-12-02 / Codex |
| 대상 | [요청서](REV-086_REQUEST.md), 문서 `59ac332`, 제품·시험 `e806590..8afddc2`, API §25.2·EV-147~152 |
| 종합 판정 | **Conditional** |
| 상태 | **Open** |

## 1. 요약정리

**P1 2건, P2 8건, P3 1건.** 마지막 구독 핸들이 해제되는 도중에는 봉인이 미정산 사본을 남긴 채 확정될 수 있다. 리스너 정지 요청은 host에서 차단 잠금을 잡아 종료 기한 보고를 지연시킬 수 있다. 구독 칸 교체, 손실 파일 집계, 종료 실패 보고와 함께 수정한 뒤 재확인이 필요하다.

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
| RV-293 | **P1** | [hub.rs:694](../../../crates/dot-logger/src/adapters/remote/hub.rs#L694) · §5.4 | 마지막 구독 Drop과 봉인이 겹치면 미정산 상태를 확정하고 이후 계수가 변한다 | 구독 핸들의 강한 참조 수와 무관하게 봉인 구간에서 전 사본을 정산 | — | Open |
| RV-294 | **P1** | [remote.rs:897](../../../crates/dot-logger/src/logger/remote.rs#L897) · §5.9 | host가 리스너 정지 중 ledger를 차단 대기해 기한 보고를 놓칠 수 있다 | 리스너가 자체 정리를 하게 하거나 정지 절차 전체를 비차단화 | — | Open |
| RV-295 | P2 | [ledger.rs:435](../../../crates/dot-logger/src/adapters/remote/ledger.rs#L435) · §5.4 | 퇴역 구독의 미정산 사본이 같은 칸에 들어온 새 구독에 기록된다 | 정산 시 구독 ID 확인 또는 칸을 항목 끝까지 보유 | — | Open |
| RV-296 | P2 | [ledger.rs:644](../../../crates/dot-logger/src/adapters/remote/ledger.rs#L644), [loss_file.rs:206](../../../crates/dot-logger/src/logger/loss_file.rs#L206) · §5.4 | 서로 다른 시점의 합계·구독 표본이 파일에 같은 손실을 두 번 쓸 수 있다 | 파일용 합계와 구독 상세를 같은 게시 시점에서 취득하고 stale 표시 유지 | — | Open |
| RV-297 | P2 | [loss_file.rs:195](../../../crates/dot-logger/src/logger/loss_file.rs#L195) · S5 | 첫 성공 표본 이전 손실을 기준선으로 흡수한다 | 세션 시작의 0 표본을 사용하고 첫 표본이 마지막인 경우도 기록 | — | Open |
| RV-298 | P2 | [loss_file.rs:262](../../../crates/dot-logger/src/logger/loss_file.rs#L262) · S5 | 1,024칸을 채운 원인들과 다른 원인이 들어오면 합치지 못하고 버린다 | 원인별 집계 자리를 예약해 과밀 시에도 건수·바이트 보존 | — | Open |
| RV-299 | P2 | [remote.rs:587](../../../crates/dot-logger/src/logger/remote.rs#L587) · §5.9 | 정지 요청 뒤 네트워크 panic·오류를 정상 종료와 같은 상태로 보고한다 | 정상 배수·기한 취소·실패를 구분하고 종료 중 실패도 기록 | — | Open |
| RV-300 | P2 | [loss_file.rs:149](../../../crates/dot-logger/src/logger/loss_file.rs#L149), [ledger.rs:228](../../../crates/dot-logger/src/adapters/remote/ledger.rs#L228) · §5.10 | 관리 대상 표본·증분·기록 버퍼의 동시 할당이 예약 산식에서 빠진다 | 작업 버퍼를 선할당하고 동시 보유 피크를 예약에 반영 | — | Open |
| RV-301 | P2 | [host.rs:754](../../../crates/dot-logger/src/logger/host.rs#L754), [mod.rs:442](../../../crates/dot-logger/src/logger/mod.rs#L442) · §5.9 | 보조 CAS의 `Failed`가 다른 셀이 Pending인 보고를 실패 확정으로 바꾸지 못한다 | 셀 실패를 판정과 진단에 전달하고 두 셀 시험 추가 | — | Open |
| RV-302 | P2 | [ledger_tests.rs:549](../../../crates/dot-logger/src/adapters/remote/ledger_tests.rs#L549) | freshness 시험이 경합 없이 통과할 수 있고 독자 단언 실패 뒤 writer가 종료하지 않는다 | 시작 동기화와 unwind 안전한 종료를 적용하고 돌연변이 재확인 | — | Open |
| RV-303 | P3 | [README.md:200](../../../README.md#L200), [logger rustdoc](../../../crates/dot-logger/src/logger/mod.rs#L43) · NFR-010 | 기한까지 ACK를 보장하는 듯하고 네트워크 전용의 무파일 설명에 명시적 파일 옵션 예외가 빠졌다 | 기한 내 시도와 기한 시 정산을 구분하고 무파일 기본 동작에 예외 표기 | — | Open |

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
| RV-293~303 | 미기록 | 개발 세션에서 기록 | — |
