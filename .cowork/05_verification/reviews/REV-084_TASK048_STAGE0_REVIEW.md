# REV-084 — TASK-048 단계 0 마감 독립 리뷰

| 항목 | 내용 |
|---|---|
| 일자 / 리뷰어 | 2026-11-29 / Codex |
| 대상 | [요청서](REV-084_REQUEST.md), main 문서 `1091484`, 제품·골든 `472c5fc..2017ae3`, spike `aee1c01..bfa5fa1`, EV-137~143 |
| 종합 판정 | **Conditional** |
| 상태 | **Open** |

## 1. 요약정리

**P1 0건, P2 6건, P3 3건.** 종료 모델에서 네트워크 스레드 회수와 봉인 잠금 실패가 겹치면 정산을 재시도하지 않는다. 같은 모델의 무손실 판정은 네트워크 계수 확정만으로 손실이 없다고 본다. 스위치 모델에서는 처리 자리에서 이력으로 옮기는 동안 명령 조회가 비어 보일 수 있다. H6 수치는 로컬 복사 비용의 1차 근거로 쓸 수 있으며, legacy tap 수치는 측정한 클라이언트와 수신 창 조건에 한정된다.

| 확인 | 결과 |
|---|---|
| 로컬 / Rust 1.96.0 | 격리 worktree `bfa5fa1`에서 observer 8개, switch 12개, shutdown 13개 Pass. `spike-probe`를 켠 observer 8개도 Pass. main의 골든 6개(all-features)와 tap f13 Pass. |
| diff / 기존 증거 | main과 spike의 대상 diff에서 `git diff --check` Pass. 두 Rust·멀티 OS CI, 돌연변이 결과, 장시간 측정은 EV 기록을 코드와 대조했다. |
| 제품 변경 | `settle`이 확정한 `Written` prefix를 tap에 복사하고 guard를 유지한다. flush 실패 시 prefix는 기존 `written`에서 늘지 않는다. 뒤의 sync·최종 발행에서 실패하면 더 강한 내구성 판정에 반영된다. IO panic은 기존 감독 경로에서 처리하며 이번 f13은 그때의 tap 배출을 검증하지 않는다. RT 생산자 호출 경로는 diff에 없다. |

## 2. 파일 변경표

| 구분 | 파일 | 내용 |
|---|---|---|
| 생성 | 이 리뷰 문서 | 지적, 근거 및 개발 세션 후속 제안 |
| 수정 | [project_state.md](../../06_evolution/project_state.md) | REV-084를 Open으로 등록 |
| 검토 대상 | [core 골든](../../../crates/dot-logger/tests/tc_015_golden.rs), [tap 골든](../../../crates/dot-logger-client/tests/tc_015_golden_tap.rs), [host](../../../crates/dot-logger/src/logger/host.rs), [tap f13](../../../crates/dot-logger-client/tests/facade_remote.rs#L493) | 예산·출력·sync·시작 정리, 실패 배치 prefix |
| 검토 대상 | 로컬 spike `bfa5fa1`의 routing/completion, `spike_048_{observer,switch,shutdown,wake}.rs`, `h6.rs`, `tap_baseline.rs` | observer 동작, 종료·명령 모델과 측정 |
| 검토 대상 | [TASK-048](../../04_implementation/tasks/TASK-048.md), [MS-013](../../04_implementation/milestones/MS-013.md), TASK-049~053, [EV-137~143](../verification_evidence.md#ev-137), ADR-017·019 | 승인 조건, 검증 범위, 일정과 후속 항목 |

## 3. 클래스(타입) 변경표

리뷰에서 타입 변경은 없었다. 대상 diff의 주요 spike 타입은 아래와 같다.

| 대상 diff | 파일 | 타입 | 역할 |
|---|---|---|---|
| 수정·추가 | `routing/{types,mod,observer}.rs`, `completion/mod.rs` | `Route`, `Router`, `Dispatcher`, `Observer`, `ObserverReader`, `RoutePlan` | 원본을 보유하지 않는 분배 턴 내 복사와 완료 회계 분리 |
| 추가 | `spike_048_switch.rs` | `Cell`, `Shared`, `Status` | 명령 CAS·epoch·종결 이력 모델 |
| 추가 | `spike_048_shutdown.rs` | `Model`, `Cell`, `Report`, `Pending` | 발행·회수와 호출자 대기 모델 |
| 추가 | `h6.rs`, `tap_baseline.rs` | `Side`, `Seen` | 수락·거절 집계 및 수신 일련번호 중복 검사 |

## 4. 리뷰 포인트

### 지적 요약

| ID | 중요도 | 위치 | 문제 | 처리 제안 | 처리담당 판정 | 상태 |
|---|---|---|---|---|---|---|
| RV-270 | P2 | `bfa5fa1:spike_048_shutdown.rs:356–397` | join한 턴에 봉인 잠금을 놓치면 정산이 종료 기한까지 지연됨 | 회수 여부와 재시도 조건 분리, 겹친 장애를 TASK-050에 단언 | 대기 | Open |
| RV-271 | P2 | `bfa5fa1:spike_048_shutdown.rs:62–65,109–111,539–559,634–651` | 모델은 네트워크 실패로 정산한 상태도 무손실로 판정할 수 있음 | 모델의 한계로 EV를 정정하고 TASK-050에서 두 상태의 차이를 검증 | 대기 | Open |
| RV-272 | P2 | `bfa5fa1:spike_048_switch.rs:241–253,358–383` | 종결 셀이 처리 자리와 이력 양쪽에서 빠져 `Unknown`이 될 수 있음 | 조회와 이력 이관을 일관되게 관측하고 TASK-052 결정적 경합 시험에 추가 | 대기 | Open |
| RV-273 | P2 | `bfa5fa1:h6.rs:135–225,230–257`, EV-142 | 입력과 완료율 검증이 H6의 동일 순서·지속 파일 완료율 조건보다 약함 | 1차 근거의 범위를 명시하고 TASK-053 하네스에서 생성·수락·완료와 drain을 대조 | 대기 | Open |
| RV-274 | P2 | `bfa5fa1:tap_baseline.rs:219–267,374–400`, EV-143·K14 | 생성과 수락을 합치고 logger 종료 전에 관측을 닫아, 프로필 전체 무손실·종료 배출을 판별하지 못함 | 측정 범위를 명시하고 TASK-053에서 독립 생성·수락·수신 집계와 종료 배출 검증 | 대기 | Open |
| RV-275 | P2 | [sync 골든](../../../crates/dot-logger/tests/tc_015_golden.rs#L428), MS-013 §7 | 두 출력의 sync 도달 여부만 확인해 barrier 접두 범위·순서 회귀를 놓침 | 기존 골든을 보존하고 facade 경계의 순서 시험을 보강하거나 수락 주장의 범위를 정리 | 대기 | Open |
| RV-276 | P3 | `bfa5fa1:spike_048_observer.rs:167–185,232–237,279–313`, EV-139 | 종료 성공·오류 종류·입구 거절 비교에 일부 간접 단언 사용 | EV 문장을 좁히고 계획된 TASK-049·050 시험에서 직접 단언 | 대기 | Open |
| RV-277 | P3 | `bfa5fa1:spike_048_wake.rs:46–147`, EV-143·K11 | 400회 게시 중 관측 누락을 허용해 분위수가 게시 전체를 대표하지 않음 | 관측 표본 수와 합쳐진 알림을 함께 기록하고 단계 2에서 실제 큐 조건 검증 | 대기 | Open |
| RV-278 | P3 | MS-013 §7·§7.1, TASK-049 S2·S3, TASK-050 S2·S4 | 이전 인일이 현재 열에 남고 일부 인계 항목의 실행 단계가 불명확 | 수치와 스텝별 완료 조건을 정렬 | 대기 | Open |

### 상세 내역

**RV-270 [리뷰어]** `JoinHandle::is_finished()` 뒤 `h.take().join()`을 하고 봉인을 한 번 시도한다. 그 턴에 hub 잠금을 잡지 못하면 `h`는 이후 `None`이고 `finalized`는 false다. 회수 분기에서는 더 시도하지 않는다. 바깥 `Option`은 유지되므로 종료 기한 뒤 별도 경로가 다시 시도한다. **회수 직후부터 기한 전까지** 재시도가 비어 있다. 잠금이 다음 턴에 풀려도 기한까지 기다리고, 시점에 따라 기한 보고 대신 늦은 `Closed`가 된다. EV-141의 별도 판정 두 개(기한 턴의 잠금 실패, 잠금 경합 없는 panic)는 이 조합을 검증하지 않는다. 회수 완료와 아직 필요한 정산을 독립적으로 추적하고, panic → 회수 → 봉인 1회 실패 → 기한 전 다음 턴 정산을 직접 확인한다.

**RV-271 [리뷰어]** `Report::is_lossless()`는 파일 성공과 `network.finalized`만 확인한다. 감독 정산은 cut·unacked·기타 손실을 확정할 수 있으며, 실패 정산 뒤에도 `finalized`는 true다. 모델은 L1 고정도 생략하므로 core가 아직 닫히지 않은 기한 보고에서도 네트워크 스레드의 통지만으로 `finalized = true`가 될 수 있다. 따라서 EV-141의 “식을 그대로 옮겼다”는 설명을 파일 판정과 네트워크 모드의 완료 조건으로 한정한다. §5.8·§5.9의 실제 무손실 계약은 TASK-050에서 정상 무손실과 손실을 동반한 확정 두 경우에 각각 검증한다.

**RV-272 [리뷰어]** host는 `processing = None`을 먼저 기록하고 별도 lock으로 이력에 push한다. 이미 `Committed`를 받은 호출자가 그 사이에 조회하면 두 곳 모두 비어 `Unknown`이 된다. 일반 성공·이력 교체·host 종료 시험으로 이 이관 경합을 검증할 수 없다. 보관 규칙(§5.6)에 맞춰 관측을 일관되게 하고, 이력에서 밀리기 전에는 이미 발급한 ID가 이관 때문에 `Unknown`으로 보이지 않는 시험을 TASK-052에 남긴다.

**RV-273 [리뷰어]** 하네스는 tmpfs·quota·크기·100 ms sync 조건을 확인한다. 두 writer는 각자 시계와 수락 번호로 부하를 생성하므로 채널을 합친 입력 순서나 포화에서의 크기 비율은 두 경로에서 같다고 단언할 수 없다. 출력률은 수락 바이트를 지정 시간으로 나누며, shutdown 뒤의 `complete == assigned`는 생성/수락과 배정의 일치나 60초 동안의 파일 완료율을 직접 검증하지 않는다. `Incomplete`에서도 내부 보고를 꺼내므로 `Shutdown::is_success()`와도 판단이 다르다. k 58은 60초 검증을 마친 가장 높은 표본이며, k 60의 10초 단발 거절은 그 위의 지속 가능한 속도를 배제하지 못한다. EV-142의 −5.1%와 crc32 대용은 1차 비교 결과로 보존하고, TASK-053에서 입력·크기별 수락/완료·종료 후 배출을 대조하고 후보 부하의 지속·반복 시험으로 P를 확정한다.

**RV-274 [리뷰어]** `generated_accepted`는 두 writer의 수락 합계이며, `tap_lossless`는 수락 대비 수신 개수·중복·Gap만 본다. 거절이 있어도 수락한 기록을 모두 받으면 true다. 수신자는 writer 종료 후 idle 또는 EOF로 먼저 끝나고, 그 뒤 logger를 shutdown하므로 종료 정리에서 나온 기록은 기준선에 포함되지 않는다. 일련번호 bitset과 Gap 범위 합은 해당 실험의 수신·누락 추적에 유효하다. 수신 창 64와 레코드마다 `block_on(next)`·`block_on(handoff)`는 측정 조건이다. `handoff`는 ACK를 등록하고 RPC를 묶을 수 있으므로 기록마다 RPC가 왕복한다고 읽히지 않게 기록한다. k 0.9는 이 하네스에서 확인한 60초 무손실 최고 표본으로 표기한다.

**RV-275 [리뷰어]** 골든은 실행 중 두 출력의 `since_sync`가 모두 `Some`이 되고 종료 후 파일을 읽을 수 있는지 단언한다. barrier를 앞선 기록이 아직 확인되지 않은 상태에서 먼저 완료하거나 출력 간 작업 순서를 바꿔도 최종 파일과 상태가 같으면 통과한다. 기존 storage 시험은 파일 adapter 계약을 일부 보호한다. MS-013 §7의 facade sync/barrier 순서를 마감 조건으로 쓰려면 기한·cut 또는 barrier 앞의 확인 경계를 관측하는 독립 단언이 필요하다.

**RV-276 [리뷰어]** 빈 sync 대상은 `is_err()`만 확인하고, `sync_files: true` 시험은 `Closed` 변형만 확인한다. 성공 보고는 별도의 `sync_files: false` 시험에 있다. 격리 시험의 두 입구 호출 결과는 버리고 분배 이후 결과만 비교한다. 현재 core의 관찰은 유효하며, EV-139의 오류 종류·즉시 성공 표현과 TASK-049의 RT `Capacity` 비교는 각각 직접 단언으로 맞춘다. facade 주기 sync 생략·observer-only 보고 산식은 TASK-050 범위다.

**RV-277 [리뷰어]** 세 관측 루프 모두 게시 사이에 공유 timestamp를 덮어쓸 수 있고, 시험은 결과가 절반보다 많으면 통과한다. 따라서 EV-143의 “각 400회”는 시도 횟수로 쓰고 실제 관측 수가 있으면 함께 싣는다. 표의 중앙값 차이는 이벤트 깨우기 선택의 초기 근거가 되지만, macOS max의 원인이나 실제 링의 처리량은 이 시험으로 확인할 수 없다.

**RV-278 [리뷰어]** §7.1의 새 범위 합은 남은 20~24 인일과 누적 23~28 인일에 맞는다. §7의 인일 열과 누적 합계 20~25는 이전 값으로 남아 있다. TASK-049의 F1 예외는 observer 도입 S3에 붙여 S2의 기존 골든을 그대로 확인하는 순서로 읽히게 하고, 단계 1 최종 후보의 고정 바이트를 확인한다. TASK-049의 revision bank 동작과 `Registry::matches` 대조, TASK-050 S2의 K11 턴당 깨우기·K14 계측 및 S4의 보조 CAS 실패 주입을 각 스텝의 완료 조건에서 찾을 수 있게 한다.

### 승인 재검토 의견

F1 A안은 실제 레이아웃 차이에 한한 1회 고정값 교체, 독립 리뷰 근거, macOS arm64 포함 두 Rust 확인을 유지한다. EV-143은 “S6까지 진행하면 … 독립리뷰요청”을 단계 1 착수까지의 G0 go로 기록했다. 해당 문구가 직접 지시한 범위는 S6와 리뷰 요청까지이므로, 프로젝트 오너에게 단계 1 착수 의도도 포함됐는지 확인할 수 있게 기술 판정·직접 인용·개발 세션의 해석을 기록에서 구분한다. 리뷰 세션은 G0 결정을 변경하지 않았다.

### [처리담당]

개발 세션 반입 대기. 지적별 수용 여부, 변경과 검증 근거는 처리담당이 기록한다.
