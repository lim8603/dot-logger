# REV-085 — TASK-049 단계 1 core 복사 observer 독립 리뷰

| 항목 | 내용 |
|---|---|
| 일자 / 리뷰어 | 2026-11-29 / Codex |
| 대상 | [요청서](REV-085_REQUEST.md), main 문서 `4d152bc`, 제품·시험 `1091484..8dbe850`(S2 `65ba8a1`), API §25.1·EV-144 |
| 종합 판정 | 최초 **Conditional**, 최종 조치 재확인 **Pass** |
| 상태 | **Closed**(2026-11-29, RV-280~292 조치 확인·최종 추가 지적 0건) |

## 1. 요약정리

**최초 P1 1건, P2 4건, P3 3건.** 첫 조치 재확인에서 P2 2건과 P3 1건(RV-288~290), 이후 재확인에서 P3 2건(RV-291·292)을 추가했다. Registry는 같은 채널의 observe 유무만 비교한다. 그래서 Router에 observer가 없는 구성에서도 설정 bank가 observer를 활성화하는 패치를 받아, 수락한 기록을 내보낼 곳과 손실 계수가 모두 없는 상태를 만들 수 있다. 외부 예산은 다른 계획의 장부로 우회할 수 있고, reader가 링을 보유하는 동안 먼저 반환될 수도 있다.

| 확인 | 결과 |
|---|---|
| 독립 실행(Rust 1.96.0) | 격리 worktree에서 기존 observer 통합 시험 10개, 보유 턴 단위 시험 1개, all-features core 골든 4개 Pass. 별도 임시 probe 3개로 관측 대상 불일치와 external 예산 2건을 재현했다. |
| 링 게시 순서 | 잠금 파일의 rtrb 0.4.0 구현을 대조했다. 생산자는 payload를 Release 게시한 뒤 항목을 Release 게시한다. 소비자가 항목을 Acquire로 관측하면 그 앞 payload 게시도 관측된다. payload가 0 B면 항목만 이동하고, 짧은 출력 버퍼는 두 링의 읽기 위치를 이동시키지 않는다. |
| 예약 산식 | rtrb 0.4.0은 링마다 `Box<RingBuffer<T>>` 하나와 저장 배열 하나를 쓴다. 단일 Box를 두 끝이 소유하므로 링마다 별도 Arc 헤더를 추가할 이유가 없다. 현재 대상의 payload·항목 배열·두 링 헤더·`Arc<Stats>`·`Box<Observer>`를 산식에서 확인했다. 문제는 예산의 소유권과 수명에 있다. |
| F1 | `65ba8a1` 대비 `8dbe850`에서 Linux·Apple 고정값 6개씩을 다시 계산했다. 변경 필드는 `required`·`control`·`total`·`output`뿐이고 비교 방식은 그대로다. `required`는 104 + 10n, `control`은 40 + 2n만큼 증가했다. 자동 총예산의 10% 올림과 고정 총예산의 output 감소까지 12개 행이 일치한다. 두 Rust·macOS arm64 실측은 EV-144 기록을 대조했고 전체 CI 반입은 개발 세션이 맡는다. |
| S2·호환성 | 내부 출력 모델은 파일 선언 순서·숫자 인덱스·`Missing::FileOutput`을 유지한다. CHANGELOG에 공개 struct 필드 2개와 `Resource::External` 변형을 명시했다. `QueryBudget`의 Clone·Debug는 추가 구현이다. |

## 2. 파일 변경표

| 구분 | 파일 | 내용 |
|---|---|---|
| 생성 | 이 리뷰 문서 | 지적 8건과 근거 |
| 수정 | [project_state.md](../../06_evolution/project_state.md) | REV-085 상태 등록 |
| 검토 | [routing](../../../crates/dot-logger/src/routing/mod.rs), [observer](../../../crates/dot-logger/src/routing/observer.rs), [routing types](../../../crates/dot-logger/src/routing/types.rs), [query budget](../../../crates/dot-logger/src/query/mod.rs) | 분배 순서, 링과 예산, 공개 API |
| 검토 | [completion](../../../crates/dot-logger/src/completion/mod.rs), [config update](../../../crates/dot-logger/src/control/config_update.rs), [capture](../../../crates/dot-logger/src/capture/mod.rs), [output](../../../crates/dot-logger/src/logger/output.rs) | admission과 revision, RT 경로, facade 호환 |
| 검토 | [observer 통합](../../../crates/dot-logger/tests/tc_015_observer.rs), [보유 턴 계측](../../../crates/dot-logger/src/routing/observer_tests.rs), [골든](../../../crates/dot-logger/tests/tc_015_golden.rs), [EV-144](../verification_evidence.md#ev-144) | 시험과 F1 갱신 검증 |

## 3. 클래스(타입) 변경표

리뷰 세션의 타입 변경은 없었다. 대상 diff의 주요 타입은 아래와 같다.

| 대상 diff | 파일 | 타입 | 역할 |
|---|---|---|---|
| 수정·추가 | `routing/{mod,types,observer}.rs` | `Route`, `RoutingConfig`, `Router`, `Dispatcher`, `Observer`, `ObserverReader`, `ObserverConfig`, `ObserverCounts`, `Volume`, `ObservedRecord`, `ObserverReadError` | 분배 턴 내 복사·L1 계수·외부 수신 |
| 수정 | `completion/mod.rs`, `control/config_update.rs` | `RoutePlan`, `Reservation`, `State`, `Bank` | 초기·갱신 revision의 observe와 완료 등록 |
| 수정 | `config.rs`, `query/mod.rs` | `Resource`, `QueryBudget` | 외부 구획 오류와 공유 장부 |
| 추가 | `logger/output.rs` | `Outputs`, `OutputSpec`, `OutputKind` | facade 내부 출력 선언 |

## 4. 리뷰 포인트

### 지적 요약

| ID | 중요도 | 위치 | 문제 | 처리 제안 | 처리담당 판정 | 상태 |
|---|---|---|---|---|---|---|
| RV-280 | **P1** | [completion/mod.rs:358](../../../crates/dot-logger/src/completion/mod.rs#L358), [routing/mod.rs:517](../../../crates/dot-logger/src/routing/mod.rs#L517) | 설정 bank가 Router에 없는 observer를 활성화하면 기록이 누락되고 `NoRoute`도 집계되지 않음 | Registry·State·Router에서 구성된 observer ID(존재 포함)를 맞추고 patch 회귀를 추가 | 수용 — `Registry` observer ID·`matches` 대조, 시험 | Closed |
| RV-281 | P2 | [routing/observer.rs:59](../../../crates/dot-logger/src/routing/observer.rs#L59), [routing/mod.rs:722](../../../crates/dot-logger/src/routing/mod.rs#L722) | Router를 내리면 살아 있는 reader의 링 메모리까지 예약에서 빠짐 | 공유 링 메모리의 청구를 마지막 읽기·쓰기 끝이 사라질 때까지 유지 | 수용 — 예약을 공유 `Arc`로, 두 순서 시험 | Closed |
| RV-282 | P2 | [routing/mod.rs:630](../../../crates/dot-logger/src/routing/mod.rs#L630), [query/mod.rs:142](../../../crates/dot-logger/src/query/mod.rs#L142) | 다른 계획의 큰 장부를 넣으면 Router의 검증된 external 구획을 넘겨도 시작됨 | 해당 계획의 한도를 검증하고 세션 장부를 한 번만 생성·공유하는 계약을 명시 | 수용 — 장부 한도 확인·계약 명시, 시험 | Closed |
| RV-283 | P2 | [completion/mod.rs:943](../../../crates/dot-logger/src/completion/mod.rs#L943), [control/config_update.rs:268](../../../crates/dot-logger/src/control/config_update.rs#L268) | 기존 파일 경로에서도 RT admission에 채널 검색과 bank 조회가 추가됨 | observe가 필요한 분기에서 기존 채널 인덱스로 읽고 RT 경로 설명과 검증을 맞춤 | 수용 — 선택 0일 때만 인덱스로 조회 | Closed |
| RV-284 | P2 | [routing/observer.rs:23](../../../crates/dot-logger/src/routing/observer.rs#L23), [routing/observer.rs:195](../../../crates/dot-logger/src/routing/observer.rs#L195) | reader의 동시 L1 읽기가 비보존 값을 정상적으로 반환할 수 있음 | 일관된 스냅샷을 제공하거나 동시 표본의 의미와 보존식 판정 시점을 명문화 | 수용 — seqlock 스냅샷·계약 명시, 동시 시험 | Closed |
| RV-285 | P3 | [routing/mod.rs:559](../../../crates/dot-logger/src/routing/mod.rs#L559), [completion/mod.rs:141](../../../crates/dot-logger/src/completion/mod.rs#L141), API §25.1 | Router·Registry·State에 공통이라고 적힌 링 크기 검증은 Router에만 있음 | 공통 규칙을 검증하거나 단계별 검증 책임과 오류 타입을 계약에 명시 | 수용 — 검증 책임 분담 명시 | Closed |
| RV-286 | P3 | [tc_015_observer.rs:434](../../../crates/dot-logger/tests/tc_015_observer.rs#L434), [tc_015_observer.rs:473](../../../crates/dot-logger/tests/tc_015_observer.rs#L473) | 항목 제한·동시 소비·실제 입구 `Capacity`를 독립적으로 단언하지 않음 | 0 B 기록으로 항목 경계·별도 스레드 drain으로 wrap/FIFO를 확인하고 입구 오류를 그대로 비교 | 수용 — 0 B 항목 경계·동시 소비·실제 오류 비교 | Closed |
| RV-287 | P3 | [TASK-049 목표](../../04_implementation/tasks/TASK-049.md#목표), API §25.1 | Task 목표가 공개 변경을 Route 필드 하나로 적어 직접 소비자의 이관 범위를 축소 | API·CHANGELOG에 맞춰 두 필드와 enum 변형, 추가 공개 타입을 Task에 기록 | 수용 — TASK 목표·CHANGELOG | Closed |
| RV-288 | P2 | [routing/observer.rs:117](../../../crates/dot-logger/src/routing/observer.rs#L117), [observer.rs:139](../../../crates/dot-logger/src/routing/observer.rs#L139), [sync.rs](../../../crates/dot-logger/src/sync.rs) | Apple에서 snapshot 캐시 잠금을 처음 읽을 때 외부 예약 밖에 heap 할당이 생김 | 기존 warm mutex와 예약 계수를 사용하거나 reader 전용 캐시로 잠금을 제거 | 수용 — 원자 캐시로 교체 | Closed |
| RV-289 | P2 | [tc_015_observer.rs:871](../../../crates/dot-logger/tests/tc_015_observer.rs#L871), [tc_015_observer.rs:921](../../../crates/dot-logger/tests/tc_015_observer.rs#L921) | 동시 시험의 복사 건수와 포화 단언이 스케줄링에 의존해 정상 구현에서 실패함 | 신호를 주고받아 wrap·포화·관측을 각각 만들고 마지막 항목까지 동일한 검증을 실행 | 수용 — 신호 기반 포화·종료 뒤 검증, CPU 1개 Pass | Closed |
| RV-290 | P3 | [completion/mod.rs:361](../../../crates/dot-logger/src/completion/mod.rs#L361), [capture/mod.rs:317](../../../crates/dot-logger/src/capture/mod.rs#L317) | 같은 observer를 선언하더라도 초기 route가 다른 ID를 가리키면 설정 갱신이 이를 수락 | 초기 route의 `Some(id)`를 configured ID까지 대조 | 수용 — route별 ID 대조·단언 | Closed |
| RV-291 | P3 | [tc_015_observer.rs:940](../../../crates/dot-logger/tests/tc_015_observer.rs#L940) | 초기 포화는 제어하지만 이후 소비 진행과 payload wrap을 보장하지 않으며, 포화 계수 회귀 시 시험이 끝나지 않을 수 있음 | 생산·소비 진행을 제한 시간과 함께 동기화하고 실제 payload wrap을 단언 | 수용 — 제한 시간 진행 신호·링 8바퀴·split 직접 단언 | Closed |
| RV-292 | P3 | [tc_015_observer.rs:920](../../../crates/dot-logger/tests/tc_015_observer.rs#L920), [tc_015_observer.rs:963](../../../crates/dot-logger/tests/tc_015_observer.rs#L963) | 생산자 panic 시 reader가 종료 신호를 받지 못해 scoped join이 끝나지 않음 | 실패로 스코프를 빠져나갈 때도 종료를 알리고 reader의 대기에 상한을 적용 | 수용 — drop guard·reader 제한 시간, panic 주입 확인 | Closed |

### 상세 내역

**RV-280 [리뷰어]** 재현은 파일 대상 10이 있고 초기 route의 `observe=None`인 한 채널로 시작했다. `new_tracked`와 `Router::new`에는 observer가 없는 설정을, `enable_config_updates`에는 같은 초기 route와 observer 1이 있는 설정을 줬다. 세 호출이 모두 성공한다. 이후 `targets=[]`, `observe=Some(1)` 패치가 승인되고 다음 기록이 수락된다. 실제 결과는 Router의 `Unrouted` 이벤트 1건, observer 없음, loss bank의 `NoRoute=0`이었다. 반대쪽은 registry에 저장한 `observe` bool, 이쪽은 State에 따로 저장한 observer ID와 Router의 실제 observer 유무를 쓰기 때문이다. observer가 구성됐지만 초기 observe route가 없는 유효 구성을 유지하면서, 서로 다른 ID 또는 observer 유무에는 시작 단계에서 실패하게 한다.

**RV-281 [리뷰어]** 예약은 dispatcher 쪽 `Observer::_reservation`에 있다. `take_observer`로 꺼낸 reader는 `Send + 'static`이고, rtrb는 양쪽 핸들이 모두 내려갈 때 backing을 해제한다. probe는 Router와 CaptureOwner를 내린 뒤 `used_bytes()==0`을 읽고도 reader에서 정상 payload를 꺼냈다. 같은 장부에서 반납된 용량을 재예약하면 살아 있는 링 메모리가 상한 바깥에 쌓일 수 있다. 공유 backing·계수기의 예약을 공유 소유권에 연결하고, 먼저 내려가는 쪽이 어느 쪽이든 마지막 소유자가 정리될 때 링 예약을 돌려주는 시험을 둔다. Router 자체 Box를 별도 청구하는 경우는 실제 Box 수명에 맞출 수 있다.

**RV-282 [리뷰어]** `ObserverConfig.budget`은 공개 함수로 다른 계획에서 만들 수 있다. 현재 `Router::new`는 입력의 메모리 배치와 전달된 계획은 대조하지만 observer 요구량을 그 계획의 external 배치와 대조하지 않는다. external 0 B인 유효 계획으로 capture를 만들고 64 KiB 계획의 `QueryBudget`을 넣으니 링이 시작했다. 선언한 external 상한과 실제 장부를 시작 시점에 일치시키고, 정상 공유 장부의 기존 사용량도 포함해 경계 검증을 둔다.

**RV-283 [리뷰어]** `Writer`와 `Producer` 파일에 구현 diff가 없지만 소형·raw 수락 경로가 호출하는 `Reservation::commit`에는 diff가 있다. `selected>0`이어도 `State::observed`가 실행돼 채널 ID를 처음부터 검색하고 두 bank를 확인한다. 기존 facade도 설정 bank를 사용하므로 observer가 없는 일반 파일 경로에 적용된다. 할당이나 대기는 추가되지 않았고 지연은 측정하지 않았다. 등록 시 확정한 인덱스를 쓰고 `selected == 0` 등 실제 판정에 필요한 경우에만 읽으면 기존 경로 비용을 보존할 수 있다.

**RV-284 [리뷰어]** dispatcher는 `observed.records`, `observed.bytes`, 결과 계수의 records·bytes를 서로 다른 원자 연산으로 바꾼다. reader가 먼저 이전 observed를 읽고 생산자가 한 기록을 처리한 다음 copied를 읽으면, 그 단회의 조회가 정상 동작 중에도 `is_conserved()==false`를 반환할 수 있다. `Acquire` 각각은 여러 계수를 한 시점에 고정하지 않는다. `backlog()` 역시 두 링의 개별 표본이며 항목 게시 전의 payload가 집계될 수 있다. API가 동시 표본을 제공한다면 보존식 확인은 dispatcher 턴 경계 또는 생산 정지 뒤로 제한하고, 단계 2의 회계 입력에는 계약에 맞는 일관된 표본을 사용한다.

**RV-285 [리뷰어]** API §25.1의 공통 시작 검증 항목에는 `ring_records`, `ring_bytes`, `copy_bytes_per_turn` 하한이 들어 있다. `new_tracked`와 `enable_config_updates`는 해당 값이 잘못된 observer도 받아들이며, 최종 Router가 거절한다. 기존 하한 시험도 untracked owner에서 Router만 호출한다. observer 정체성 검증과 실제 할당 검증의 경계를 계약에 구체적으로 쓰거나, 공통이어야 할 정적 하한을 공통 검증으로 옮긴다.

**RV-286 [리뷰어]** 현재 시험은 129 B payload와 3개 항목을 동시에 채운 뒤 실패를 확인한다. 5개 제어 자리를 예약하지 않는 변이도 payload가 먼저 찼으므로 통과할 수 있다. 0 B 기록으로 항목만 채워 `ring_records+1`에서 `ring_full`을 확인하면 제어 자리 보존도 검증된다. 기존 reader 스레드 이동은 reader를 다른 스레드에서 버린다. publication 경계는 실제 다른 스레드에서 payload가 링 끝을 넘도록 순서를 검증하면 더 직접적으로 보호된다. 격리 시험은 두 reader 상태의 링 결과 차이를 직접 단언한다. 다만 `try_acquire`와 `try_record_small`의 모든 오류를 `capacity` 문자열로 치환하므로 실제 `CaptureError::Capacity`에 도달했는지는 판별하지 않는다. 양쪽 실행에서 구체적인 오류와 수락의 순서를 비교한다.

**RV-287 [리뷰어]** TASK-049 목표의 공개 변경 설명을 API §25.1 및 CHANGELOG와 일치시킨다. 직접 사용자에게는 `Route`와 `RoutingConfig`의 리터럴 변경, `Resource::External`에 대한 exhaustive match 변경이 필요하다. `QueryBudget`의 Clone·Debug와 나머지 observer 타입·메서드는 추가 API다.

### [처리담당] 반입·조치 (2026-11-29, 개발 세션)

8건 모두 수용·조치. 상세·시험·돌연변이·회귀는 [EV-145](../verification_evidence.md#ev-145). 골든 `Plan`은 다시 바뀌지 않았다(크기 측정). 두 Rust 각 773 Pass.


### [리뷰어] 조치 확인 (2026-11-29, Codex)

`73417f4`에서 최초 8건의 조치를 대조했다. Registry의 선언 자체 불일치 차단, 마지막 링 끝까지 예약 유지, 외부 구획 크기 대조, target 0일 때만 채널 인덱스로 보는 경로를 확인했다. 단일 기록자인 dispatcher는 홀수 sequence를 먼저 게시하도록 Release fence를 두며, reader는 계수를 읽은 뒤 Acquire fence를 두고 sequence를 재확인한다. 세 번의 실패 뒤에는 이전 성공값을 반환한다. Rust 1.96.0 격리 worktree의 all-features observer 15개와 core 골든 4개는 통과했다. 신규 지적은 다음과 같다.

**RV-288 [리뷰어]** snapshot의 마지막 성공값을 저장하는 `Shared.last`가 `Mutex::new`로 만들어진다. `reservation_bytes`는 `Shared`의 inline 크기와 Arc 머리를 합산하지만 이 잠금의 추가 할당은 세지 않는다. 프로젝트 `sync.rs`에 따르면 Apple에서는 첫 잠금에 64 B를 할당한다. 따라서 필요한 수치에 external 예산을 맞춘 경우에도 `ObserverReader::counts()`가 처음 실행되는 시점에 예산을 넘는다. 기존 `warm_mutex`와 `MUTEX_BYTES`를 적용하거나 공유 잠금 없이 reader의 마지막 표본을 유지한다. Apple 런타임은 이번 리뷰에서 직접 실행하지 않았다.

**RV-289 [리뷰어]** 스레드 시작과 진행 사이에 동기화가 없는데 `snapshots > 100`, `copied.records > 100`, `ring_full.records > 0`을 요구한다. 소비자가 늦으면 복사가 100건 이하로 끝나고, 자주 비우면 포화가 없을 수 있다. 원본 시험 바이너리는 일반 실행 12/12회 통과, 같은 프로세스를 Linux CPU 1개에 고정했을 때 5/5회 실패했다. 한 실패에서 실제 결과는 관측 3,000건, 복사·수신 24건, `ring_full` 2,976건이었고 검증이 실패한 것은 복사 건수 하한이었다. 단계별 동기화로 여러 차례 바이트 영역이 돌아갈 만큼 전송하고, 별도 정지 구간에서 포화를 유도한다. `done` 직후 재조회가 항목을 소비하는 분기에서도 공통 payload·순서 검증을 실행한다. 반복 동시 읽기와 seqlock fallback은 필요에 따라 별도 시험으로 붙일 수 있다.

**RV-290 [리뷰어]** 새 `matches`는 observer 선언의 유무·ID를 검사하지만 route별 값은 여전히 `is_some()`만 비교한다. 임시 probe에서 registry의 초기 route는 `Some(1)`이고, observer 선언은 1 그대로 두고 갱신 상태에만 초기 `Some(2)`를 전달했을 때 `enable_config_updates`가 `Ok(())`를 반환했다. 올바른 설정의 Router도 이어서 시작했다. State는 bool만 저장하므로 잘못된 초기 ID가 무시된다. 제품의 silent drop 재현(RV-280)은 막혔고, 이 후속 지적은 별도 시작 검증 누락이다. `matches`에서 유효한 ID도 검사하고 두 설정의 observer 선언이 같을 때 잘못된 route ID 시험을 보강한다.

### [처리담당] RV-288~290 조치 (2026-11-29, 개발 세션)

3건 모두 수용했다. RV-288은 reader 캐시를 원자값으로 바꿨다. RV-289는 신호로 포화를 유도하고, 종료 뒤에도 같은 검증을 하며, CPU 1개에서 6/6 Pass다. RV-290은 `matches`가 route별 ID를 대조하고, 돌연변이로 검출을 확인했다. 근거는 [EV-145](../verification_evidence.md#ev-145) 후속 조치 항목, 회귀는 두 Rust 각 773 Pass다.

### [리뷰어] RV-288~290 재확인 (2026-11-29, Codex)

- **RV-288·290:** `06ba9fd`에서 reader 캐시가 기존 공유 할당 안의 원자 배열로 바뀌어 첫 잠금 할당이 사라졌다. 캐시는 `!Sync`인 단일 reader만 접근한다. 설정 갱신에서 observer 선언은 같고 초기 route ID만 다른 경우도 거절한다.
- **RV-289:** 초기 포화를 reader 대기로 유도하고, 생산 종료 뒤에도 공통 payload·순서 검증을 실행한다. Rust 1.96.0 격리 worktree에서 all-features observer 15개와 core 골든 4개가 통과했다. 동시 시험은 일반 실행 12/12회, CPU 1개 고정 12/12회 통과했다.
- **RV-291:** `go`는 reader가 읽어도 되는 시점을 알리기만 한다. 생산자가 `yield_now()`를 호출해도 reader가 진행했다는 확인은 없다. 임시 시험에서 reader가 `done` 뒤까지 스케줄되지 않는 순서를 재현하니, 같은 제품 코드에서 복사 4건을 전부 정상 수신하고도 `copied.records > 4` 단언이 실패했다. 그 단언은 바이트 링 wrap도 증명하지 못한다. 예를 들어 첫 5개 payload의 합은 15 B이고 링 용량은 67 B다. 초기 `ring_full` 대기도 조건이 영원히 나타나지 않는 회귀에서는 끝나지 않는다. 포화는 제한된 횟수 안에 확인하고, 이후 reader가 확인한 슬롯을 신호로 받아 다음 publish를 진행한다. 알려진 payload 길이로 split write를 유도하고 확인하며, 스레드 대기와 종료는 실패 시에도 제한 시간을 두고 끝나도록 한다.

### [처리담당] RV-291 조치 (2026-11-29, 개발 세션)

수용했다. 동시 시험의 1단계 채움에 상한을 두었다. 2단계는 링이 차면 reader 진행을 제한 시간 안에서 기다리고, 복사 바이트가 67 B 링을 8바퀴 돌 때까지 진행한다. reader가 링 끝에서 나뉜 기록을 직접 세어 ≥ 1을 단언한다. CPU 1개 8/8·일반 8/8 Pass이고, 뒷조각을 버리는 돌연변이에서 실패한다(EV-145 후속 조치).

### [리뷰어] RV-291 재확인 (2026-11-29, Codex)

- **RV-291:** `7c7dc2c`는 초기 포화 확인 횟수와 생산 단계 대기 시간을 제한하고, 소비 신호로 생산을 재개한다. 소비자가 실제 바이트 오프셋으로 링 끝 분할을 세고 해당 payload까지 검사한다. Rust 1.96.0 격리 worktree에서 all-features observer 15개와 core 골든 4개가 통과했다. 동시 시험은 일반 12/12회, CPU 1개 고정 12/12회 통과했다.
- **RV-292:** `go` 이후 reader는 `done`이 참일 때만 읽기 루프를 종료한다. 생산자의 `turn().unwrap()` 실패 또는 10초 진행 단언 실패는 `done.store(true, …)`보다 앞에서 panic을 낸다. 그 경우 `thread::scope`가 reader를 기다리고, reader는 비어 있는 링을 계속 읽으며 양쪽이 끝나지 않는다. 임시 시험에서 `go` 직후 생산자 panic을 주입하니 panic 메시지가 출력된 뒤에도 프로세스가 종료되지 않아 외부 3초 제한으로 중단했다. 정상·실패 양쪽에서 reader 종료 신호를 보장하는 drop guard와 유한 대기를 사용하면 회귀 시 시험이 스스로 실패를 보고할 수 있다.

### [처리담당] RV-292 조치 (2026-11-29, 개발 세션)

수용했다. `done`을 drop guard로 세워 producer panic에서도 reader가 끝나게 했고, reader 루프 전체에 제한 시간을 두었다. `go` 직후 panic을 주입하면 1 s 안에 실패로 끝나고 매달리지 않는다. 정상 판은 CPU 1개·일반 각 8/8 Pass다(EV-145 후속 조치).

### [리뷰어] RV-292 재확인 및 마감 (2026-11-29, Codex)

`3bc8cdb`에서 생산 스코프가 정상 종료되거나 unwind될 때 `DoneOnDrop`이 reader에 종료를 알리는 것을 확인했다. reader의 시작 대기와 읽기 반복에도 상한이 있다. Rust 1.96.0 격리 worktree에서 all-features observer 15개와 core 골든 4개가 통과했고, 동시 시험은 일반과 CPU 1개 고정에서 각각 8/8회 통과했다. 임시 시험에 이전과 동일하게 `go` 직후 생산자 panic을 주입했을 때 약 0.003초 만에 예상된 시험 실패로 종료했다. 추가 지적 0건으로 REV-085를 Closed로 전환한다. TASK-049의 CI 확인·마감 반영은 개발 세션에 인계한다.

### [리뷰어] 마감 뒤 Router 저장 방식 변경 확인 (2026-11-29, Codex)

`e806590`의 Router는 두 끝을 한 `Box<Slot>`에 보관하고, external 예약은 `Slot` 전체 크기를 센다. `take_observer()`는 reader를 한 번 꺼내며, 두 끝의 공유 예약은 계속 마지막 끝까지 유지된다. dispatcher는 slot에서 기존 observer를 빌리므로 분배 경로의 소유 관계가 유지된다.

단계 1 전 `1091484`와 최종 후보 `e806590`의 Linux·Apple 고정값 12개를 다시 계산했다. `required`는 16 + 40 + 10n만큼, `control`은 40 + 2n만큼 바뀐다(n은 route 수). 자동 총예산의 10% 올림 여유와 고정 총예산의 `output` 감소도 모두 일치했다. 변경은 F1에서 허용한 바이트 필드의 고정값에 한정되며, 비교 코드와 기존 storage 시험은 그대로다.

Rust 1.96.0의 Linux 격리 worktree에서 all-features storage 26개, observer 15개, core 골든 4개가 통과했다. macOS arm64의 두 Rust에서 storage 26/26 통과는 [EV-146](../verification_evidence.md#ev-146)의 CI 기록을 대조했다. 새 지적 0건으로 **Closed**를 유지한다.
