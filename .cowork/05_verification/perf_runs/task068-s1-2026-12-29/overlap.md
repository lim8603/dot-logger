# TASK-068 S1 — 두 파일 쓰기 경로의 겹치는 책임

> 서브 에이전트(Opus)가 읽기만 해서 쓴 조사다. 개발 세션이 결함 1 ~ 4를 재현했고(`probes.rs`) 후보의 순위를 바꿨다. **결론은 [TASK-068](../../../04_implementation/tasks/TASK-068.md)의 「S1의 결과」를 따른다.**

기준: `feature/task-068-tidy` `3dfbef5e`. 읽기만 했다. 빌드 · 시험 · 측정은 돌리지 않았다.
경로 줄임: H = `crates/dot-logger/src/logger/host.rs`, D = `crates/dot-logger/src/logger/host/direct.rs`, R = `crates/dot-logger/src/storage/retention.rs`, B = `crates/dot-logger/src/logger/budget.rs`, PT = `logger/path_tests.rs`, LT = `logger/tests.rs`, 계약 = `.cowork/03_design_artifacts/interface_contract.md`.
표시: [코드] = 코드에서 직접 본 것, [추론] = 코드에서 끌어낸 것(실행 안 함). 줄 수는 모두 어림이다.

## 결론

**두 경로의 큰 틀은 이미 나눠 쓰고 있고, 남은 겹침은 「출력 하나에 하는 일」과 「시작 · 끝의 껍데기」 두 군데다.** 합칠 것은 여섯 개(약 150 ~ 190줄)이며 모두 기록마다 도는 코드가 아니다. 유실 세기 · 묶음 시점 · 동기화 장벽 · panic 처리는 겉모습만 비슷하고 바탕(기록마다의 장부 대 번호 셋)이 달라 그대로 두는 것을 권한다.

이미 함께 쓰는 것 [코드]: `host_main` · `pin` · `open_logs` · `remove_created` · `serve_configure`/`configure`/`acknowledge` · `file_thread` · `publish_files` · `files` · `facade_report` · `idle_sleep` · `raw_holds` · `failure` · `tail_reason` · `StopOnExit` · `CloseOnExit` · `Marks` · `DeletionThread` · `SegmentLog`(`begin_batch` · `append_next` · `flush` · `checkpoint` · `synchronize_through` · `finish`).

## 1. 합칠 후보 (효과 대 위험 순)

| 순위 | 후보 | 모양 | 한 곳만 고치면 되는 규칙 | 줄 수(두 쪽 합에서 줄어드는 몫) | CPU 위험 | 정확성 위험 | 지금 두 경로를 지키는 시험 | 확신 |
|---|---|---|---|---|---|---|---|---|
| 1 | **출력 하나의 파일 쪽 일** | 작은 타입 `FileOutput { log, status, marks }`에 `fail` · `expire_events` · `serve_events` · `checkpoint` · `finish`. `IoTarget`과 `Output`이 이것을 품는다 | 「어떤 오류가 출력을 끝내는가」(파일 오류만), 「체크포인트의 `Capacity` · `EventQuota`는 넘어간다」, 이벤트 만료 · 응답 | 60 ~ 80 | 없음(묶음 · 동기화마다) | 낮음 | 있음: PT의 `events_protect_only_…`, `a_write_error_…`, `an_output_that_*` 셋, `a_last_file_that_cannot_…` | 높음 |
| 2 | **묶음이 일부만 됐을 때의 판정** | 함수 하나: (오류, `appended`, `written`) → (파일에 남은 수, 원인). H `settle`의 앞부분과 D `Output::flush` | 앞부분을 한 번 더 내보낼지, 원인을 `Adapter`에서 `Io`로 올릴지 | 15 ~ 20 | 없음(실패한 묶음만. 성공 쪽의 `flush` 한 번은 그대로) | **중간**: 유실 집계에 바로 닿는다 | 있음: PT `a_refused_batch_tail_…`, `a_write_error_…`, `refused_and_failed_raw_…`, LT `settle_promotes_…`(순수 함수만) | 높음 |
| 3 | **유실 계수가 더 바뀌지 않는다는 증명** | 함수 하나 `prove_quiescent(core, &report, mailboxes, active_calls)` | 세 조건(성공한 종료, 작성자 모두 돌아옴, 진행 중 호출 0). 틀리면 파일이 「확정」이라고 거짓말한다 | 5 ~ 8 | 없음(종료 때 한 번) | 낮음 | `Direct`만: `tests/tc_017_loss.rs` 1168 ~ 1206(작성자가 남았을 때와 아닐 때). 합치기 전에 배분 경로로도 돌리는 것이 좋다 | 높음 |
| 4 | **명령 받기** | `Command::Configure`를 「기다리는 것 하나」 자리에 넣거나 `Busy`로 답하는 함수. 종료 요청 상태(`ShutdownState`/`Ordered`의 `reply` · `deadline` · `incomplete_sent`)도 한 타입으로 | 설정 변경은 하나만 기다린다, 종료 요청은 처음 것만 받는다 | 20 ~ 30 | 없음 | 낮음 | 일부: PT `a_stalled_disk_keeps_the_second_…`는 둘 다. 두 번째 요청의 `Busy`(LT 533)는 `Direct`만 | 높음 |
| 5 | **보조 스레드의 시작과 실패한 시작의 뒷정리** | `Deletions` 만들기 + `DeletionThread::spawn`을 묶은 함수, 실패하면 폴더를 지우는 공통 끝 | 언제 보조 스레드가 필요한가, 시작에 실패하면 무엇을 지우는가 | 25 ~ 35 | 없음 | 낮음(스레드 범위의 수명 표기가 까다롭다) | `Direct`만: LT `a_failed_io_start_…`(2586) | 중간 |
| 6 | **상태 표본과 벽시계 주기** | `Sampler`(1초), `WallCheck`(100 ms)처럼 「때가 됐으면 한다」 타입 둘. 합계를 읽는 부분만 클로저로 받는다 | 표본 간격, 잠금이 깨졌을 때 옛 값을 남기는 것, 벽시계 확인 간격 | 20 ~ 25 | **주의**: 벽시계 확인은 두 경로 모두 바퀴마다 비교 한 번을 한다. 비교는 인라인으로 남겨야 한다 | 낮음 | `Direct`만: LT 2699 · 2739 | 중간 |

**권고:** S3에서 1 → 2 → 3 → 4 순으로 하나씩 한다. 5 · 6은 1 ~ 4를 해 보고 정한다. 5는 줄 수에 비해 수명 표기가 복잡해질 수 있고, 6은 얻는 규칙이 작다.

## 2. 책임별 표

### 2.1 시작 · 메모리 · 묶음

| 책임 | 배분 경로 | 바로 쓰는 경로 | 같은가 | 다른 것과 까닭 | 합칠 수 있는 모양 / 위험 | 지키는 시험 |
|---|---|---|---|---|---|---|
| 파일 열기 | H 543–547 → `open_logs` | D 1130–1139 → `open_logs` | 같음(공용) | 예산을 만드는 방법만 다르다. 배분기가 없으므로 `WriterBudget::unrouted`(TASK-065 「떼어 낼 곳」 표) | 이미 합침 | PT 전체 |
| 보조 스레드 띄우기 | H 538–542, 583–595 | D 1125–1129, 1177–1189 | **같은 코드** | — | 후보 5 | 두 경로 각각. 나란히는 없음 |
| 파일 스레드 띄우기 | H 596–628(여럿) | D 1190–1203(하나) | 비슷 | 수와 넘기는 일감이 다르다. 안쪽 `file_thread`는 공용 | 그대로 | LT `Direct` · `start_two` |
| 준비 알림 · 실패한 시작의 정리 | H 629–631, 880–884 | D 1204–1206, 1245–1249 | **같은 코드** | — | 후보 5 | LT 2586(`Direct`만) |
| 경로 고르기 | B 787–792 | (같은 곳) | 한 곳 | ADR-020 결정 1 | S4에서 설명만 | PT `several_file_threads_keep_…`, golden 304 |
| 메모리 계산 | B `facade_bytes` 581–604 | B 568–580 → D `heap_bytes` 57 · `raw_bytes` 91 | 다름 | 들고 있는 것이 다르다(출력마다 `Delivery` 묶음 대 작성자 × 채널 × 파일 표) | 그대로 | PT `the_exact_budget_…`, D `the_budget_covers_…` |
| 묶음을 언제 쓰는가 | H 1403–1428 | D `due` 514–540 | 비슷 | 배분 경로는 묶음에 **꺼내 든 것**, 바로 쓰는 경로는 **링에서 기다리는 것**을 센다. 바로 쓰는 쪽에만 링의 절반 조건이 있다(TASK-065 「한 바퀴」 3) | 그대로. 뜨거운 경로다 | PT `half_of_the_raw_slots_…`, facade `write_batches_never_hold_…` |
| 묶음의 크기 | H 1403 (건수, raw 몫) | D 585–657 (건수, raw 몫, 1 MiB, 출력마다 256) | 비슷 | 1 MiB 상한은 칸을 일찍 돌려주려는 것(D 26–28, TASK-065 S5) | 그대로 | D `a_batch_ends_with_…`(한쪽만) |
| 큰 기록의 몫 | H `raw_holds(…, 출력 수)` 567 | D `raw_seen` → `raw_holds(…, 1)` 981 | 한 함수 | 배분 경로는 출력마다 묶음을 들고 있어 나눈다(B 253–257) | 이미 합침 | 위와 같음 |

### 2.2 쓰기 · 동기화 · 파일 교체 · 이벤트

| 책임 | 배분 경로 | 바로 쓰는 경로 | 같은가 | 다른 것과 까닭 | 합칠 수 있는 모양 / 위험 | 지키는 시험 |
|---|---|---|---|---|---|---|
| 기록을 파일에 넣기 | R `write_batch` 1314 | D `Output::append` 295 | 안쪽 `append_next`는 공용 | 바로 쓰는 쪽은 한 기록을 읽어 여러 출력에 차례로 쓴다 | 그대로. 뜨거운 경로다 | D `both_write_paths_make_the_same_files`(바이트 비교) |
| 일부만 된 묶음 | R 1335–1354 + H `settle` 1674–1716 | D `flush` 323–338 + `reject` 715 | **판정은 같고 뒤처리가 다름** | 판정: 파일 오류가 아니면 앞부분을 내보내고, 그 `flush`가 파일 오류면 `Io`로 올린다. 뒤처리: 장부에 보고 대 계수기 | 후보 2(판정만). `written`은 배분 쪽이 `flush` 앞에서, 바로 쓰는 쪽이 뒤에서 읽는다. `flush`는 파일을 발행하지 않으므로 값이 같다 [추론] | PT 두 경로 |
| 출력을 실패로 표시 | `io_failed` + `status.fail()` 두 줄을 **8번** 되풀이(H 1450, 1468, 1474, 1485, 1510, 1559, 1574, 1709) | D `Output::fail` 341, 부르는 곳 8 | **같은 일** | — | 후보 1 | PT 두 경로 |
| 체크포인트 | H 1448–1453 | D 784–788 | **같은 규칙** | 허용하는 오류 둘(`Capacity` · `EventQuota`)이 두 곳에 적혀 있다 | 후보 1 | 허용 오류를 두 경로에서 직접 보는 시험을 못 찾음 |
| 주기적 동기화의 시작 | H `ordinary_sync` 1218 | D 473–482, `begin_sync` 780 | 다름 | 배분 경로는 명령 · 토큰 · 기한이 있다(배분기가 다 비웠는지 알아야 함). 바로 쓰는 쪽은 링의 한계를 재고 거기까지 쓴다(TASK-065 「한 바퀴」 1) | 그대로. 동시성에 닿는다 | PT `a_later_failed_sync_…` |
| 동기화의 실행 · 재시도 | H 1430–1481 + R `sync_work` 1168 | D `poll_sync` 800 + R `synchronize` 1248 | 비슷 | 실제 동기화는 `synchronize_through`로 이미 공용. 바로 쓰는 쪽은 모든 출력이 끝나야 번호를 올린다 | 그대로 | PT 두 경로 |
| 파일 교체 · 넘긴 파일의 결과 | H 1484(한 바퀴에 한 번) | D `published` 347(실패가 남지 않을 때까지) + `Unsynced::decide` | 비슷 | 배분 경로는 다음 바퀴에 나머지를 본다. 유실 세기는 바로 쓰는 쪽에만 있다 | 표시 부분만 후보 1 | LT 2473(`Direct`만), D `a_failed_publication_…` |
| 이벤트 만료 | H 1391–1397, `expire_events` 1553 | D `expire_events` 544 | **같은 규칙** | 바로 쓰는 쪽은 `write` 안에서도 본다. 한 바퀴에 묶음을 여럿 쓰기 때문 | 후보 1. 「때가 됐는가」는 각자 | 같은 이름의 시험이 양쪽에 하나씩(H 1998, D 1753) |
| 이벤트 응답 | H `serve_events` 1567 | D `serve_events` 566 | **같은 규칙** | D의 `broken` 변수는 빌림 때문 [추론] | 후보 1 | PT `events_protect_…`, `an_unanswered_event_…` |
| 마지막 파일 닫기 | H 1495–1519 | D `end` 859–887 | 비슷 | `stop`을 `finish`보다 먼저 읽는 규칙이 두 곳에 주석과 함께 있다(H 1490, D 860) | `finish` + 시험용 실패는 후보 1. 기다리는 모양은 각자 | PT `a_last_file_that_…`, LT 1218 |

### 2.3 유실 · 실패 · panic · 종료 · 상태

| 책임 | 배분 경로 | 바로 쓰는 경로 | 같은가 | 다른 것과 까닭 | 합칠 수 있는 모양 / 위험 | 지키는 시험 |
|---|---|---|---|---|---|---|
| 유실 세기 `Io` · `Adapter` | H 1712 → 완료 장부가 셈(`completion/mod.rs` `count_loss`) | D `reject` 715 + `count_rejected` 739 | 결과 같음, 방법 다름 | 장부가 없어 쓰기 스레드가 직접 채운다(TASK-065 「실패했을 때」 끝) | 그대로 | PT 두 경로 |
| 유실 세기 `Sync` | `control/mod.rs` `poll` | D `Unsynced` 101–180 | **결과도 다름** | 배분 경로는 장부에 남은 것만 센다(계약 §26, PT 588) | 그대로(문서화된 차이) | PT `a_failed_sync_counts_…` |
| 파일 스레드의 panic | H `io_main` 1359–1367, `drain_failed` 1719 | D `abandon` 903 | **다름** | 결함 1 참조 | 그대로. `marks = None` + `abandon_deletion`만 후보 1에 넣을 수 있다 | D · PT(`Direct`만), H 1954 · 1982 |
| 관리 스레드의 panic | `StopOnExit` → H 1422–1426 | `StopOnExit` → D 462 | **다름** | 까닭을 못 찾음. 결함 5 | — | LT 110(`Direct`만, 파일 내용은 안 봄) |
| 접수 닫기 · 진행 중 호출 0 | `control.begin_shutdown` H 735 | D 1306–1313, 1386 | 비슷 | 배분 경로는 공개 저수준 API가 순서를 갖고 있다 | 그대로 | PT 두 경로 |
| 시한의 보고 | H 805–823 | D 1326–1347 | 비슷 | 네트워크 몫이 있고 없고. 보고 만들기는 공용 `facade_report` | 그대로. 시험용 `hold_report`가 두 곳 | PT 두 경로 |
| 종료 보고의 수 | `ControlOwner::drive_shutdown` | D `Books` 1003–1087 | 다름 | 장부를 훑기 대 번호 읽기(TASK-065 「번호와 수」) | 그대로 | PT `counts` · `copies` |
| 확인되지 않은 범위 | H `unconfirmed` 1262 | D `Books::unconfirmed` 1038 | **뜻이 다름** | 배분 경로는 세션 전체, 바로 쓰는 쪽은 마지막 동기화 뒤(계약 §26) | 그대로 | PT `unconfirmed(direct, …)` |
| 유실 계수의 확정 | H 846–853 | D 1212–1219 | **같은 코드** | 진행 중 호출을 읽는 곳만 다르다 | 후보 3 | `tc_017_loss.rs` 1202(`Direct`만) |
| 파일 발행과 `Closed` | `publish_files` 972 | 같은 함수 | 한 곳 | — | 이미 합침 | LT 851–1291 |
| 상태 게시 | `OutputStatus`(`synced` · `records_failed` · `fail`) | 같은 타입 | 한 곳 | — | 이미 합침 | PT · LT |
| 상태 표본(1초) | H 662–675 | D 1279–1293 | **같은 코드**, 합계 읽기만 다름 | — | 후보 6 | facade f10(`Direct`만) |
| 명령 받기 | H 709–748 | D 1354–1395 | **같은 규칙** | 배분 경로는 바퀴마다 엿보고, 바로 쓰는 쪽은 통로에서 잔다(TASK-065 「관리 스레드」) | 후보 4 | PT 388, LT 533(`Direct`만) |
| 벽시계 확인 | H 658–661 | D 465–468 | **같은 코드** | 확인하는 스레드는 하나(TASK-065 「시각」) | 후보 6 | LT 2699 · 2739(`Direct`만) |
| 잠들기 | H 834–841, 1524–1531 | D `idle` 498 | 비슷 | 계산은 공용 `idle_sleep`. 바로 쓰는 쪽은 `park_timeout`(관리 스레드가 깨움) | 그대로 | LT 159(순수 함수) |
| 시험용 멈춤 지점 | `hold_io_*` · `inject` · `fail_finish` | 같은 것 + `pause` 1 ~ 5 | 대부분 공용 | `pause`는 `Direct`에만 뜻이 있다 | 그대로 | — |

### 2.4 한쪽에만 있는 것

- 배분 경로에만: 네트워크 출력과 전송 스위치, `remote()` 복사(`Tap`), 여러 파일 스레드, 완료 장부 보고와 `Busy` 재시도(`retry_busy`), 동기화 명령의 만료(`sync_overdue`).
- 바로 쓰는 경로에만: 채널 × 출력 표(`Routes`), 파일마다의 동기화 안 된 수(`Unsynced`), 시작 링을 돌리는 공평함(`first`), 1 MiB 상한, 두 스레드의 쪽지(`Handoff`).

## 3. 그대로 둘 것과 까닭

| 무엇 | 까닭 |
|---|---|
| 유실 세기와 종료 보고의 수 | 바탕이 다르다: 기록마다의 장부 대 작성자마다의 번호 셋(ADR-020 결정 3). 공통 타입을 씌우면 한쪽에 없는 단계를 흉내 내게 된다 |
| 묶음 시점(`due` 대 `io_loop`) | 세는 대상이 다르고, 기록 · 바퀴마다 돈다. 여기에 갈래를 넣으면 TASK-065에서 줄인 CPU가 되돌아올 수 있다 |
| 동기화 장벽 | 배분 경로는 공개 저수준 API(`ControlOwner` · `SyncWork`)의 계약이다. 실제 동기화는 이미 `synchronize_through` 하나다 |
| panic 처리 | `abandon`은 「끝나지 않은 것을 한 번만」 세는 순서(RV-582 · RV-588)로 짜여 있고, `drain_failed`는 배분기가 멈추지 않게 계속 비운다. 목적이 다르다 |
| 관리 루프 전체(`run` 대 `manage`) | 도는 방식이 다르다: 계속 도는 배분 대 명령까지 잠듦. 같은 조각만 꺼낸다(후보 3 · 4 · 6) |
| `H` `Command::Woken => None` | 배분 경로에서는 오지 않지만 한 열거형을 쓰므로 필요하다 |
| 핸들이 사라졌을 때(`Disconnected`)의 종료 | 도달하는 길을 못 찾았으나 안전 쪽 처리다(`code-cleanup` §4). 지우지 않는다 |

## 4. 잠재 결함

모두 코드를 읽어 찾았고 **실행해 재현하지 않았다.** 고치기 전에 실패하는 시험부터 쓰는 것이 좋다.

### 결함 1 — 파일 스레드가 panic하면 두 경로가 원인과 상태를 다르게 센다 (배분 경로, 시험 없음)
- 입력: 파일 스레드가 묶음 10건을 들고 있고 큐에 20건이 남은 때 panic.
- 배분 경로 [코드 H 1734–1739, 추론으로 합산]: 들고 있던 10건은 `Unconfirmed`, 남은 20건은 **`Adapter` 실패**. `Health::outputs[].failed_records` = 20, 보고의 `failed` = 20 · `unknown` = 10.
- 바로 쓰는 경로 [코드 D 920–945]: 30건 모두 `Unconfirmed`. `failed_records` = 0, `failed` = 0 · `unknown` = 30.
- 계약 §26은 「손실 원인은 두 경로에서 같다」고 하면서 panic 행에는 바로 쓰는 쪽의 동작만 적는다. `Adapter`로 세는 까닭은 못 찾았다(주석은 「종료가 끝까지 가게」라고만 한다, H 1360–1362).
- 권고: 배분 경로도 `Unconfirmed`로 맞출지 사람에게 묻는다. 동작이 바뀌는 일이라 합치기와 따로 한다.

### 결함 2 — 시한을 넘긴 종료에서, 무사히 저장된 기록을 배분 경로만 유실로 센다 (흔한 상황에서 일어날 수 있음)
- 입력: 40건을 쓰는 동안 디스크가 멈춰 종료 시한이 지나고, 그 뒤 디스크가 돌아와 파일이 동기화 · 발행까지 끝남.
- 배분 경로 [코드 `control/mod.rs` 560–668 · `completion/mod.rs` `report_at`]: 마지막 동기화 명령이 만료돼 40건을 `Unknown`으로 끝낸다 → 손실 계수기에 `Unconfirmed` 40(장부에 남은 것까지만), `sync_failed` = 참. 이어서 닫는 파일의 마지막 손실 보고에도 실린다 [추론: `SegmentWriter::finish`가 계수기를 읽는다].
- 바로 쓰는 경로: 유실 0, `sync_failed` = 거짓.
- `sync_failed`의 차이는 시험이 알고 있다(PT 336–340). **손실 계수의 차이는 시험도 계약 §26도 말하지 않는다.** 저수준 API의 동작 자체는 계약에 있다(RV-003 수정, 계약 415).
- 권고: 적어도 §26 표에 한 행을 더한다. 배분 경로를 고칠지는 사람이 정한다.

### 결함 3 — 쓰기 스레드가 panic하고 앱이 raw 칸을 빌려 간 채 시한이 오면, 바로 쓰는 경로의 `Incomplete`가 계약과 다르다
- 입력: raw 칸 하나를 빌린 상태, 쓰기 스레드 panic, 끝나지 않은 기록 N건, 시한 도달.
- 결과 [코드 D 1326–1346 → `books.report(false, …)` → 1027]: `pending` = N, `unknown` = 0. 계약 §26 panic 행은 「종료 보고에서는 `totals.unknown`에 있다(`pending`은 0)」이다. 칸을 돌려준 뒤의 `Closed`는 맞다.
- 같은 뿌리: panic 뒤 종료 전의 상태 표본(D 1282, `read(false, …)`)도 `pending`으로 보인다.
- 고칠 곳은 작다: `drained`가 적혔는지를 `over`로 넘긴다. 바로 쓰는 경로만의 결함이다.

### 결함 4 — `io_threads`의 배정이 문서와 다르다 (배분 경로)
- 문서: round-robin(B 241, 계약 845, ADR-012). 코드: 이어진 덩어리로 나눈다(H 573–574, 599).
- 입력: 파일 넷, `io_threads(3)` → 덩어리 크기 2 → **스레드 둘만 뜬다**(1 · 2번 파일이 한 스레드, 3 · 4번이 한 스레드). 메모리는 셋 몫을 잡는다(B 817–845).
- 디스크마다 스레드를 나누려고 값을 준 사용자에게는 뜻한 만큼 나뉘지 않는다. 두 경로의 겹침과는 무관하다.

### 결함 5 — 관리 스레드가 panic하면 바로 쓰는 경로는 기다리던 기록을 쓰지 않고 끝난다 (확신 낮음)
- 배분 경로 [코드 H 1403–1428]: 멈추라는 표시를 보면 큐에서 한 묶음까지 꺼내 쓰고 끝난다. 바로 쓰는 경로 [코드 D 462–464]: 바퀴의 맨 앞에서 바로 끝나, 링에 있던 기록(보통 10 ms 몫)을 쓰지 않는다. 둘 다 세지도 않고 마지막 파일은 `.active`로 남는다.
- 어느 쪽이 맞는지 적은 문서를 못 찾았다. 지켜야 할 약속이 없으면 결함이 아니라 차이다.

### 결함 6 — 핸들이 `Shutdown` 없이 사라졌을 때 (도달하는 길을 못 찾음)
- 배분 경로는 통로가 끊긴 것을 보고 `drop_deadline`으로 종료한다(H 729). 바로 쓰는 경로는 쓰기 스레드가 통로의 한쪽을 쥐고 있어(D 367) 그 스레드가 살아 있는 동안 끊기지 않는다. 주석이 이 조건을 적고 있다(D 1377).
- `Logger::drop`은 늘 `Shutdown`을 보내고, `mem::forget`은 통로도 남긴다. 그래서 지금은 일어나지 않는다고 본다 [추론].

## 5. 이름과 하는 일이 어긋난 것 (S4의 재료)

| 위치 | 지금 | 실제로 하는 일 |
|---|---|---|
| `deleter.rs`, `DeletionThread`, `Deletions`, 스레드 `dot-logger-del` | 삭제 | 삭제한 파일 닫기 + 미리 동기화 + 다 쓴 파일의 발행 |
| H 972 `publish_files` | 파일 발행 | 파일 발행을 기다리고, 네트워크 출력과 수신 서버도 끝내고, 종료 보고 둘을 보낸다 |
| H 1262 `unconfirmed` | 확인 안 된 범위 | 종료 때 고정한 **세션 전체** 범위 |
| H 492 `run` | 실행 | 배분 경로만의 관리 루프. 공용 파일 `host.rs`에 섞여 있다. `host/dispatched.rs`로 옮기면 공용과 한쪽 것이 갈린다 |
| `published` | — | 다섯 뜻: 셀에 넣을 값 만들기(H 1121), 셀이 다 찼는지(`Files`), 넘긴 파일 결과 보기(D 347 · 762), 저장소의 결과 하나(`OutputStore`) |
| `settle` | — | 세 뜻: 일부 실패한 묶음(H 1674), 넘긴 파일 결과(R 561), 번호 올리기(`progress.rs` 133) |
| `Progress` · `Ending` · `Held` | — | 같은 이름의 타입이 둘씩. `Progress`는 종료 진행(H 61)과 번호(`progress.rs` 85)이고 D는 뒤엣것을 `Numbers`로 바꿔 부른다 |
| H 1360 주석 | 「들고 있던 것은 unwinding이 놓았다」 | `batch`는 빌려 온 `IoTarget` 안에 있어 남고, `drain_failed`의 `batch.clear()`가 놓는다 |
| R 360–365 문서 주석 | 「로그 하나가 쥐는 최대 바이트」 | `log_required`(381)의 설명이 상수 `MESSAGE_HEADER_BYTES` 위에 붙어 있다 |

## 6. 공용 모듈에 있지만 한쪽만 쓰는 코드

분류는 모두 **남김**이다. 소비처가 있고, 한쪽만 쓴다는 것이 지울 까닭은 아니다.

| 위치 | 쓰는 쪽 | 덧붙임 |
|---|---|---|
| `progress.rs`의 `Progress` · `Counts` · `Ended` | `Direct` | `Follow`만 공용 |
| R `Fate` · `fate` · `Barrier` · `synchronize` · `is_synchronized` · `appended_through` · `wait_published`, `unpublished` | `Direct` | 파일마다의 결과를 아는 곳이 로그뿐이라 자리가 맞다 |
| R `sync_work`와 `barrier` 필드, `write_batch`, `append_with_budget` | 배분, 공개 저수준 API | 공개 API라 지울 수 없다 |
| `health.rs`의 `pause` · `paused` · `pause_at` | `Direct`(시험) | — |
| B `HOST_EVENTS`, `sync_overdue`의 명령 기한 | 배분 | `sync_overdue`의 상태 판정(`mod.rs` 1717)은 두 경로 모두 |
| H `retry_busy` · `REPORT_PATIENCE` · `Host` · `Switching` | 배분 | `dispatched.rs`로 옮길 후보 |

## 7. 한쪽만 지키는 시험

`Direct`가 기본이 된 뒤로, 경로를 고르지 않는 시험은 모두 `Direct`만 돈다. 예전에 배분 경로를 지키던 시험이 그쪽에서 빠졌다.

| 규칙 | 지금 도는 쪽 | 시험(LT의 줄) |
|---|---|---|
| 파일 스레드 panic 뒤 접수 닫힘 · 보고 | `Direct` | 78, 952. 배분은 PT `an_unanswered_…`가 `worker_failed`만 본다 |
| 파일 스레드 panic의 유실 수 | `Direct` | PT 841 · 1194 · 1819, D 1914. **배분은 못 찾음(결함 1)** |
| 관리 스레드 panic | `Direct` | 110, 461 |
| 시작 실패의 뒷정리 | `Direct` | 2586 |
| 정리 중 panic | `Direct` | 1291 |
| 벽시계 확인 | `Direct` | 2699 · 2739. H 658–661을 지워도 실패할 시험을 못 찾음 |
| 조용할 때 발행 실패가 보임 · 삭제 스레드 멈춤 | `Direct` | 2473 · 2528 · 2556 · 2618 |
| 기다리는 설정 변경은 하나 | `Direct` | 533 |
| 유실 계수의 확정(`Quiescent`) | `Direct` | `tests/tc_017_loss.rs` 1202 |
| 시한과 셀 판정(스레드 하나) | `Direct` | 851 · 874 · 892 · 915 |
| 두 파일 스레드의 셀 판정 | 배분 | 1181 · 1200 · 1266 |
| 만료된 일반 동기화가 자리를 돌려줌 | 배분(그쪽에만 있는 일) | H 1868 |

**권고:** 합치기 전에 위에서 배분 경로가 빠진 것 가운데 후보 3 ~ 6이 건드리는 넷(시작 실패, 벽시계, 설정 변경 하나, 유실 계수 확정)을 두 경로에서 돌리게 한다. `src/` 안의 시험은 `write_directly(false)` 하나로 되고, `tests/`의 통합 시험은 그 함수를 못 부르므로 파일 둘 + `io_threads(2)`로 배분 경로를 타야 한다.

## 8. 확인하지 못한 것

- 결함 1 ~ 6의 재현. 빌드와 시험을 돌리지 않았다.
- 합친 뒤의 CPU. 후보는 기록마다 도는 코드를 피해 골랐지만, S6에서 컴파일 배치만으로 7 ~ 12%가 움직인 적이 있다(TASK-065 S6). S2의 검사로 봐야 한다.
- 줄 수. 손으로 어림했다.
- `tests/` 아래 통합 시험이 어느 경로로 도는지는 일부만 봤다(`tc_013_facade` · `tc_013_preset` · `tc_015_*`). 7절의 「못 찾음」은 `src/logger/`의 시험과 이 파일들의 이름 · 본문 검색 기준이다.
- 네트워크 쪽 코드(`remote.rs` · `switch.rs` · `network.rs`)와 `routing/`의 안쪽은 접점만 읽었다.
- 소비처는 텍스트 검색으로만 셌다. 지울 것을 제안하지 않으므로 컴파일로 확인하지 않았다.
