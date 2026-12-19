# REV-103 — TASK-053 S0 상태 그림·S1 측정 하네스 독립 리뷰

| 항목 | 내용 |
|---|---|
| 일자 / 리뷰어 | 2026-12-19 / Antigravity (독립 리뷰 전용 세션 `cd632386`) |
| 대상 | [요청서](REV-103_REQUEST.md), 브랜치 `task-053`의 `5c84dc4..00d6cd5`, [TASK-053](../../04_implementation/tasks/TASK-053.md), [MS-013](../../04_implementation/milestones/MS-013.md) §5.11 상태 그림 5개, 제품 코드(`crates/dot-logger/src/{profiling.rs,routing/observer.rs}`), 하네스(`tests/throughput`), 드라이버(`scripts/throughput-sweep.py`), `Cargo.toml`·`Cargo.lock` |
| 종합 판정 | 최초 **Conditional** (P1 1건, P2 4건, P3 2건). 1차 재확인 **Pass** — 신규·잔여 P1 0건, P2 0건, P3 0건 (§5) |
| 상태 | **Closed** (2026-12-19) — RV-411~417 및 후속 의견 4건 조치 확인(1차 재확인 Pass, `c3c4892`·`2c92173`·`429879d`·`3315e44`), 브랜치 CI `50479143935`(`17e8f9b`) 19/19로 위임 수락 |

## 1. 요약정리

제품 코드의 `Section::ObserveCopy`(`profiling.rs`·`routing/observer.rs`)는 `profiling` feature 비활성 시 zero-sized no-op으로 경로 변화가 0이며, 거절 경로(`output_failed`·`switched_off`·`copy_budget_dropped`·`ring_full`)를 제외하고 복사 1건만 정확히 잰다. 쓰기 안전(`safety.rs`)의 `tmpfs`/`/data/db` 검증(루트 dev 차단 포함)·4 GiB 여유·`RunDir::drop` 정리, 생성·수락·자식 프로세스 구독자 고유 수신 비트셋(`Seen`/`Tally`) 분리, `profiling` 프로세스 격리, 단위 시험 18건의 결정성(시간 가정 0)도 탄탄하다.

다만 **P1 1건**(① `verdict.rs:147`이 `unchecked.is_empty()`를 판정에 넣지 않아 기울기 표본 부족 등 평가 불가 조건이 있어도 `lossless: true`로 조용히 통과), **P2 4건**(② `client.rs:211`의 `config.timeout = 200 ms`가 ACK RPC·`flush()`·연결 핸드셰이크를 모두 지배해 고부하/다중 구독자 측정에서 거짓 실패 유발 ③ `scripts/throughput-sweep.py`의 `--shutdown-s` 미전달, `estimate()`의 음수 `bisect`·인자 미검증·step-down 누락·`harness_args` 가드 우회, `tap` 요약의 `cut`/`finalized`/`offered == 0` 은폐 ④ `run.rs`의 writer 패닉 시 무한 대기, `network == None`·`Mode::Net`의 `is_success()` 누락, `profiling.not_covered` 거짓 문구 ⑤ `MS-013.md` §5.11 근거 줄번호 대규모 어긋남 및 S1 `ObserveCopy` 미반영), **P3 2건**(⑥ `client.rs:261` `AckGone` 중 `handoff` 에러 조기 break로 `End` 누락 및 `run.rs:531` `ack_unknown` 이중 집계 ⑦ `MS-013.md` §5.11 그림 1·4a·4b 누락 전이)을 지적한다.

| 확인 | 독립 결과 |
|---|---|
| ① S0 그림·불일치 6건·관측점 대응 | 기록된 불일치 6건과 그림 2는 실제 코드와 일치한다. 그러나 `TASK-057` 병합 및 `0f1462c`(`ObserveCopy`) 이후 그림 1·3·4 근거 줄번호와 S1 절("구간 8개", `ObserveCopy` 없음)이 어긋났고(RV-415), 그림 1·4a·4b에 일부 전이가 빠졌다(RV-417). |
| ② 관측 정확성 (생성·수락·수신·배출·`profiling` 격리) | 생성·수락·자식 프로세스 구독자 `Seen` 비트셋·`profiling` 프로세스 격리·`shutdown()` 이후 `Child::finish()` 순서는 정확하다. 단 `client.rs:211` 200 ms timeout(RV-412), writer 패닉 시 샘플링 루프 무한 대기 및 `profiling.not_covered` 모순(RV-414), `AckGone` 중 `handoff` 조기 break·`ack_unknown` 이중 집계(RV-416) 수정 필요. |
| ③ 판정 (`verdict.rs`, `run.rs`, `tap` Gap 비율) | 손실 계수 11개(§8.2 7개 + 4개) 전달 및 `lossless_strict`(`slope_sigma: 0.0`) 병기는 적절하다. 그러나 `verdict.rs:147`이 `unchecked`를 `lossless`에 반영하지 않아 평가 불가 시 거짓 통과한다(RV-411). 또한 `Mode::Net` `is_success()`/`network == None` 누락(RV-414), `tap` `offered == 0`/`cut`/`finalized` 은폐(RV-413)가 있다. |
| ④ 쓰기 안전 & sweep 드라이버 | `safety.rs`의 `tmpfs`/`/data/db` 판별(`/` dev 차단 포함)·4 GiB 여유·`RunDir::drop` 정리는 안전하다. 단 `scripts/throughput-sweep.py`에 `--shutdown-s` 미전달과 1 h·200 GB 추정식/가드 결함이 있다(RV-413). |
| ⑤ 제품 코드 (`ObserveCopy`) | `profiling` feature 비활성 시 zero-cost no-op이며, 복사 1건(payload 쓰기~entry push, 거절·실패 제외)만 정확히 계측한다. 이상 없음. |
| ⑥ 시험 시간 가정 (TASK-056 원칙) | 하네스 단위 시험 18건과 `observer.rs` 신규 시험 1건 모두 순수 결정적 테스트로 시간 가정 없음. 이상 없음. |

## 2. 파일 변경표

| 구분 | 파일 | 내용 |
|---|---|---|
| 생성 | 이 리뷰 문서 | REV-103 독립 판정 및 검증 근거 |
| 수정 | [project_state.md](../../06_evolution/project_state.md) | 코드리뷰 현황에 REV-103 Open 등록 |
| 검토 | [profiling.rs](../../../crates/dot-logger/src/profiling.rs), [observer.rs](../../../crates/dot-logger/src/routing/observer.rs) | `Section::ObserveCopy` 추가 및 L1 복사 1건 계측 (`feature = "profiling"`) |
| 검토 | [MS-013.md](../../04_implementation/milestones/MS-013.md), [TASK-053.md](../../04_implementation/tasks/TASK-053.md) | §5.11 상태 그림 5개·불일치 6건·S1 관측점, TASK-053 착수·S1 결과 |
| 검토 | [tests/throughput](../../../tests/throughput/Cargo.toml) (`args.rs`, `client.rs`, `load.rs`, `main.rs`, `observe.rs`, `run.rs`, `safety.rs`, `schedule.rs`, `verdict.rs`) | TASK-053 S1 처리량 측정 하네스 신설 |
| 검토 | [throughput-sweep.py](../../../scripts/throughput-sweep.py), [Cargo.toml](../../../Cargo.toml), [Cargo.lock](../../../Cargo.lock) | 처리량 탐색·tap 반복 드라이버 및 워크스페이스 멤버 등록 |

## 3. 클래스(타입) 변경표

제품 코드 공개 타입 변경은 `feature = "profiling"`(SemVer 비대상, K14 결정) 안의 enum 변형 1건뿐이며, 기본 빌드 공개 API 변경은 없다:

| 타입 | 파일 | 역할 및 변경 내용 |
|---|---|---|
| `Section` (pub, `cfg` 모듈) | [profiling.rs](../../../crates/dot-logger/src/profiling.rs#L47-L50) | `ObserveCopy` 변형 추가 (`Section::ALL` 길이 8 → 9) |
| `Config`, `Mode`, `Profile`, `Schedule`, `RunDir`, `DirFacts`, `Facts`, `Verdict`, `NetSample`, `TelSample`, `Hist`, `Child`, `Seen`, `Tally` | [tests/throughput/src/](../../../tests/throughput/src/main.rs) | 측정 하네스 전용 내부 타입 신설(제품 크레이트 밖) |

## 4. 리뷰 포인트

| ID | 중요도 | 위치·계약 | 문제 | 처리 제안 | 처리담당 판정 | 상태 |
|---|---|---|---|---|---|---|
| RV-411 | P1 | [verdict.rs](../../../tests/throughput/src/verdict.rs#L4-L5), [#L134-L149](../../../tests/throughput/src/verdict.rs#L134-L149) | 모듈 주석은 평가 불가 조건(`unchecked`)이 조용히 통과되지 않는다고 명시했으나, `lossless: failed.is_empty()`가 `unchecked.is_empty()`를 검사하지 않아 표본 < 3 등으로 기울기가 미평가(`None`)여도 `lossless: true`가 반환되고 sweep 드라이버가 무손실로 채택한다 | `lossless: failed.is_empty() && unchecked.is_empty()`로 수정하고, `unchecked`만 존재할 때 `lossless == false`임을 검증하는 단위 시험을 추가한다 | 수용 — 조치 확인 (§5) | Resolved |
| RV-412 | P2 | [client.rs](../../../tests/throughput/src/client.rs#L210-L211) | 구독자 자식 프로세스의 `config.timeout = 200 ms`가 `next()` 폴링뿐 아니라 `connect()`·`subscribe()`·ACK RPC·`Phase::AckGone` 기한·`stream.flush()` 모두에 적용되어, 1 MiB·다중 구독자 고부하/배출 중 200 ms 초과 시 실제 손실 없이 거짓 실패를 유발한다 | `config.timeout`을 넉넉하게(예: `Duration::from_secs(5)`) 올리고, stdin `"stop"`/EOF 스레드에서 `stop.store(true)`와 함께 `cancel.cancel()`을 호출해 강제 정지 시 즉시 깨어나게 한다 | 수용 — 조치 확인 (§5) | Resolved |
| RV-413 | P2 | [throughput-sweep.py](../../../scripts/throughput-sweep.py#L74-L110), [#L213](../../../scripts/throughput-sweep.py#L213), [#L258-L262](../../../scripts/throughput-sweep.py#L258-L262), [run.rs](../../../tests/throughput/src/run.rs#L335-L346) | ① `--shutdown-s`를 `cmd`에 전달하지 않아 하네스가 항상 기본 30 s로 실행됨 ② `estimate()`의 `bisect`가 `--resolution > factor - 1`에서 음수가 되고 `1 < factor < 2` 클램핑 오류·`--factor <= 1`/`--resolution <= 0`/`--profiles 0` 미검증·step-down 1회 누락·`harness_args`로 `--seconds` 등 덮어쓰기 우회 가능 ③ `tap` 요약이 `offered == 0`을 `gap_ratio = 0.0`("with no gap")으로 합산하고 `cut`/`unacked`/`!finalized`를 숨김 | ① `one_run()` `cmd`에 `["--shutdown-s", str(args.shutdown_s)]` 전달 ② `factor > 1.0`, `resolution > 0`, `int(profile) > 0` 검증, `bisect = min(args.max_bisect, max(0, math.ceil(math.log2(max(1.0, (args.factor - 1.0) / args.resolution)))))`, 최악 실행 횟수에 첫 실패 + step-down 반영 및 `harness_args` 충돌 플래그 거부 ③ `offered == 0` 또는 `!finalized`를 유효 표본에서 분리하고 `cut`/`unacked` 합계·최대도 함께 출력 | 수용 — 조치 확인 (§5) | Resolved |
| RV-414 | P2 | [run.rs](../../../tests/throughput/src/run.rs#L205-L221), [#L283-L327](../../../tests/throughput/src/run.rs#L283-L327), [#L629](../../../tests/throughput/src/run.rs#L629), [load.rs](../../../tests/throughput/src/load.rs#L185) | ① writer 스레드 패닉 시 `done.fetch_add(1)`이 실행되지 않아 `run.rs:205` 샘플링 루프가 무한 대기에 빠짐 ② `has_network_output()`인데 `report`/`network`가 `None`이면 누락 검사가 없고, `Mode::Net`에서는 `FacadeReport::is_success()`를 검증하지 않음 ③ `profiling_json()` 629줄 `"not_covered"`가 바로 아래 `"observe_copy"`와 모순되는 구버전 문구 유지 | ① `load.rs`에 Drop guard를 두어 패닉 시에도 `done` 증가 보장 ② `has_network_output()`인데 `network.is_none()`이면 실패 기록, `Mode::Net`에서도 `report.is_success()` 확인 ③ `profiling.not_covered`를 `Section::ObserveCopy` 반영 후 실제 미포함 항목으로 정정 | 수용 — 조치 확인 (§5) | Resolved |
| RV-415 | P2 | [MS-013.md](../../04_implementation/milestones/MS-013.md#L517-L740) | `MS-013.md:517`이 `task-053` 기준 줄번호라 명시했으나 `TASK-057` 병합 및 `0f1462c` 이후 그림 1·3·4 근거 줄번호 다수(`mod.rs`·`hub.rs`·`ledger.rs` 7곳·`observer.rs`)가 밀렸고, S1 절(`714`·`729`줄)도 여전히 「구간 8개」·「`observe`에 구간이 없다」로 남아 같은 브랜치의 `Section::ObserveCopy`와 어긋난다 | 현재 `task-053` 코드 기준으로 §5.11 근거 줄번호와 S1 `profiling` 절(`Section::ObserveCopy`, 구간 9개)을 동기화한다 | 수용 — 조치 확인 (§5) | Resolved |
| RV-416 | P3 | [client.rs](../../../tests/throughput/src/client.rs#L251-L263), [run.rs](../../../tests/throughput/src/run.rs#L531-L539) | ① 마커 구독 `Phase::AckGone`에서 `stream.handoff()`가 `Err(AcknowledgementUnknown)`을 반환할 때 `client.rs:262`가 즉시 `break`해 잔여 레코드와 `RemoteEvent::End` 관측을 잃는다 ② `run.rs:531-539`가 `end_event.ack_unknown`과 `flush != "ok"`를 단순 합산해 `ack_unknown > 0`일 때 실제보다 1 크게 이중 집계한다 | ① `Err(ClientError::AcknowledgementUnknown)`은 기록만 하고 루프를 이어 `End`까지 읽는다 ② `end_event.ack_unknown`이 이미 > 0이면 `flush` 실패를 중복 가산하지 않도록 정리한다 | 수용 — 조치 확인 (§5) | Resolved |
| RV-417 | P3 | [MS-013.md](../../04_implementation/milestones/MS-013.md#L522-L546), [#L666-L694](../../04_implementation/milestones/MS-013.md#L666-L694) | 그림 1에 `Finalizing --> Unresponsive`, 그림 4a에 `MarkerWait --> Ended (Shutdown · Limit · Lease)` 및 `MarkerWait --> GapOpen`, 그림 4b에 `Open --> Failed` (`flush` 타임아웃/취소·`unsettled` EOF/오류) 및 `AckGone --> Failed` (진행 중 ACK RPC 실패) 전이가 누락됐다 | 코드와 일치하도록 그림 1·4a·4b의 누락된 전이를 보완한다 | 수용 — 조치 확인 (§5) | Resolved |

### RV-411 — `verdict.rs:147` `unchecked` 조건 미반영으로 인한 무손실 거짓 통과

**[리뷰어]** [verdict.rs](../../../tests/throughput/src/verdict.rs#L4-L5)는 `"a condition that could not be evaluated is listed apart and never counts as passed silently"`를 계약으로 적었으나, [verdict.rs:147](../../../tests/throughput/src/verdict.rs#L147)은 `lossless: failed.is_empty()`만 판정해 `unchecked`가 비어 있지 않아도 `lossless: true`를 반환한다. 예를 들어 표본이 3개 미만인 실행에서 `slopes` 4건이 모두 `None`으로 `unchecked`에 들어가도 하네스가 `lossless: true`를 출력하고, [throughput-sweep.py:130](../../../scripts/throughput-sweep.py#L130)도 `result["lossless"]`만 보므로 미평가 실행을 무손실 처리량으로 채택하게 된다. `lossless: failed.is_empty() && unchecked.is_empty()`로 수정하고, `failed`는 비어 있고 `unchecked`만 있는 케이스의 단위 시험을 추가한다.

**[처리담당]** 수용(`429879d`). 기울기를 평가하지 못하면(표본 부족 등 `unchecked`) 기본·엄격 판정 모두 통과가 아니다 — JSON `verdict_state` = lossless / lossy / unevaluated, `lossless`는 lossless일 때만 참. 시험 `an_unevaluated_slope_is_not_a_pass_in_either_rule`(σ 3·0). 팀장 돌연변이 확인: 판정을 예전 `failed.is_empty()`로 되돌리면 그 시험이 `verdict.rs:213`에서 실패, 되돌림 뒤 21/21.

### RV-412 — `client.rs:211` `config.timeout = 200 ms`의 고부하 ACK/`flush`/연결 거짓 실패 위험

**[리뷰어]** [client.rs:210-211](../../../tests/throughput/src/client.rs#L210-L211)은 `stop` 플래그 폴링을 위해 `config.timeout = Duration::from_millis(200)`을 설정했다. 그러나 `RemoteConfig::timeout`은 `connect()`, `subscribe()`, 개별 ACK RPC, `Phase::AckGone` 기한, `stream.flush()` 모두에 동일하게 적용된다(`dot-logger-client/src/transport.rs:318, 503-529, 804, 883-907, 1027`). 1 MiB나 다중 구독자 부하 측정·종료 배출에서 ACK RPC나 `flush()`가 200 ms를 넘으면 실제 손실이 없는데도 `AcknowledgementUnknown`·`Phase::Failed`로 실패해 무손실 한계 측정이 왜곡된다. `client.rs:192-200`의 stdin 대기 스레드가 `"stop"`이나 EOF를 읽었을 때 `cancel.cancel()`도 함께 호출하도록 바꾸면(`next(&cancel)`가 즉시 깨어남) 200 ms 폴링이 불필요해지므로, `config.timeout`을 `Duration::from_secs(5)` 등 넉넉한 값으로 올린다.

**[처리담당]** 수용(`429879d`). 구독자 timeout 5 s, stop은 대기 중인 호출을 cancel로 깨운다.

### RV-413 — `scripts/throughput-sweep.py` `--shutdown-s` 미전달·추정식/가드 결함·`tap` 요약 은폐

**[리뷰어]** 1) [throughput-sweep.py:213](../../../scripts/throughput-sweep.py#L213)에서 `--shutdown-s`를 파싱하지만 [one_run](../../../scripts/throughput-sweep.py#L103-L110)의 `cmd`에는 넘기지 않아 하네스가 항상 기본 30 s로 실행된다.
2) [estimate](../../../scripts/throughput-sweep.py#L74-L96)의 `bisect = min(args.max_bisect, math.ceil(math.log2(max(1.0001, args.factor - 1) / args.resolution)))`는 `--resolution > factor - 1`이면 음수가 되어 `total_s`·`written` 추정치를 깎아 1 h·200 GB 거절 가드를 약화시킨다. 또한 `1.0 < factor < 2.0`일 때 `max(1.0001, ...)`가 `factor - 1`을 잘못 덮어쓰고, `--factor <= 1.0`·`--resolution <= 0`·`--profiles 0`을 거절하지 않아 `ZeroDivisionError`나 무의미한 반복이 나며, `sweep_cell` 첫 실행 실패 시의 step-down(+1회)이 빠져 있고, `harness_args`로 `--seconds`·`--mode`·`--dir`를 덮어써 가드를 우회할 수 있다.
3) [run.rs:335-346](../../../tests/throughput/src/run.rs#L335-L346)와 [throughput-sweep.py:258-262](../../../scripts/throughput-sweep.py#L258-L262)에서 `tap` 모드는 `offered == 0`일 때 `gap_ratio = 0.0`을 내고 `finalized == false`·`cut > 0`·`unacked > 0`을 구분하지 않아 요약 줄에 `"with no gap"`으로 합산된다. `offered == 0`·`!finalized`를 유효 표본에서 분리하고 `cut`/`unacked` 수치도 요약에 함께 드러낸다.

**[처리담당]** 수용(`429879d`). sweep이 `--shutdown-s`를 넘기고 입력 검증·드라이버 소유 플래그 덮어쓰기 거부, `estimate()`는 음수 없이 최악 실행 수(첫 실패·step-down 포함) — `--dry-run` 9칸 최악 2.5 h·972 GB, file 6칸 1.6 h·1090 GB는 `--yes` 없이 거절 확인. tap 요약은 `offered == 0`·미확정 실행을 유효 표본에서 빼고 cut·unacked 합계·최대를 함께 낸다.

### RV-414 — `run.rs` writer 패닉 무한 대기·`Mode::Net` 판정 누락·`profiling.not_covered` 모순

**[리뷰어]** 1) [run.rs:205-218](../../../tests/throughput/src/run.rs#L205-L218) 샘플링 루프는 `done.load(Ordering::Acquire) == joins.len()`일 때만 종료하는데, `done.fetch_add(1)`은 [load.rs:185](../../../tests/throughput/src/load.rs#L185) 정상 경로 끝에만 있어 writer 스레드가 패닉하면 루프가 영원히 멈춰 `221`줄 `"a writer thread panicked"`에 도달하지 못한다. Drop guard로 `done` 증가를 보장한다.
2) [run.rs:283-327](../../../tests/throughput/src/run.rs#L283-L327)에서 `has_network_output()`인데 `report == None` 또는 `report.network == None`이면 `losses`·`net_finalized`가 `None`으로 넘어가 `verdict.rs`가 이를 실패로 잡지 못한다. 또한 `Mode::Net`에서는 `file == None`이라 `FacadeReport::is_success()`(`core.is_success() && !worker_failed`)를 검사하지 않는다.
3) [run.rs:629](../../../tests/throughput/src/run.rs#L629) `"not_covered": "L1 copy cost (observe) and the ring write have no section; see threads_cpu and rt.admission_call"`는 바로 아래 `632-640`줄의 `"observe_copy"`(`Section::ObserveCopy`)와 정면 모순된다(이번 리뷰의 3초 tmpfs 실행 JSON에서도 `observe_copy.copies = 15030` 바로 위에 해당 구버전 문구가 함께 출력됨을 확인).

**[처리담당]** 수용(`429879d`). writer 패닉도 완료로 세어 표본 루프가 멈추지 않음, 네트워크 출력 모드에서 보고 없음은 실패, 네트워크 전용은 `is_success()` 확인(시험 `a_network_only_run_needs_its_report_and_a_successful_core`), `profiling.not_covered` 문구 정정.

### RV-415 — `MS-013.md` §5.11 근거 줄번호 어긋남 및 `Section::ObserveCopy` 미반영

**[리뷰어]** [MS-013.md:517](../../04_implementation/milestones/MS-013.md#L517)은 `"코드 줄 번호는 2026-12-19 task-053 기준이다."`라고 적었으나, `TASK-057` main 병합(`1611c59`)과 `0f1462c` 이후 갱신되지 않아 다수의 인용이 어긋났다:
- 그림 1(`554`·`564`줄): `mod.rs:633-651` → `PendingShutdown::wait`는 `685-696`, `hub.rs:1309` → `try_close()`는 `1325`.
- 그림 3(`641-648`줄): `ledger.rs` `begin` `418-455` → `564-600`, `abandon` `559-573` → `710-721`, `apply` `631-675` → `774-818`, `seal` `505-525` → `655-675`, `hub.rs:979-1030` → `994-1047`, `observer.rs:370-395` → `368-420`.
- 그림 4(`697-702`줄): `ledger.rs` `join` `345-350` → `470-496`, `end` `380-395` → `527-557`, `RECENT`·퇴역 `20, 396-410` → `27, 542-556`.
- S1 절(`714`·`729`줄): `"구간 8개"`, `"L1 복사 비용 — observe(observer.rs:364)에 구간이 없다"`가 같은 브랜치 `0f1462c`의 `Section::ObserveCopy`(구간 9개, `profiling.rs:81`, `observer.rs:392`)와 어긋난다. 현재 브랜치 기준으로 동기화한다.

**[처리담당]** 수용(`c3c4892`). §5.11 file:line 인용을 HEAD `0a38e12` 기준으로 모두 다시 맞춤(host·remote·logger/mod·hub·ledger·observer), 관측점 대응에 `Section::ObserveCopy`(`observer.rs:392-419`, Observed → Copied) 추가, 「L1 구간 없음」 문구 정정.

### RV-416 — `AckGone` 중 `handoff` 조기 break 및 `ack_unknown` 이중 집계

**[리뷰어]** 1) [client.rs:251-263](../../../tests/throughput/src/client.rs#L251-L263)에서 마커 구독이 `Phase::AckGone` 중 레코드를 받으면 `stream.handoff()`가 콜백을 실행한 뒤 `Err(ClientError::AcknowledgementUnknown)`을 반환하지만(`transport.rs:1248-1250`), `262`줄이 즉시 `break`해 뒤따르는 잔여 레코드와 `RemoteEvent::End` 관측을 중단한다. `AcknowledgementUnknown`은 루프를 계속 돌아 `End`까지 읽는다.
2) [run.rs:531-539](../../../tests/throughput/src/run.rs#L531-L539)에서 마커 구독의 `End.ack_unknown > 0`이면 `stream.flush()`도 항상 `Err(AcknowledgementUnknown)`을 돌려주므로(`transport.rs:1012-1017`), 두 값을 단순 합산하면 `ack_unknown`이 실제보다 1 크게 보고된다. `end_event.ack_unknown`이 이미 > 0이면 `flush` 실패를 중복 가산하지 않게 정리한다.

**[처리담당]** 수용(`429879d`). `AcknowledgementUnknown` handoff를 세고 End까지 계속 읽으며 `ack_unknown`은 한 번만 센다.

### RV-417 — `MS-013.md` §5.11 상태 그림 1·4a·4b의 누락 전이 보완

**[리뷰어]** 코드와 대조 시 다음 전이들이 그림에서 빠져 있다:
- **그림 1**([MS-013.md:522-546](../../04_implementation/milestones/MS-013.md#L522-L546)): `Finalizing --> Unresponsive`(core Closed 뒤 기한 + `REPORT_GRACE` 무응답 또는 `PendingShutdown::wait` timeout, `logger/mod.rs:688-695`).
- **그림 4a**([MS-013.md:666-683](../../04_implementation/milestones/MS-013.md#L666-L683)): `MarkerWait --> Ended`에 `MarkerOverflow` 외 `Shutdown · Limit · Lease`와 `MarkerWait --> GapOpen` 전이(`hub.rs:879-905`).
- **그림 4b**([MS-013.md:684-694](../../04_implementation/milestones/MS-013.md#L684-L694)): `Open --> Failed`의 `flush()` 타임아웃/취소·`unsettled()` EOF/스트림 오류(`transport.rs:1027-1036, 1115, 1184-1187`) 및 `AckGone --> Failed`의 진행 중 다른 ACK RPC 실패(`transport.rs:789-796`).

**[처리담당]** 수용(`c3c4892`·`2c92173`). 그림 1 `Finalizing → Unresponsive`, 4a `MarkerWait → GapOpen`·`MarkerWait → Ended`(Shutdown·Limit·Lease)·`GapOpen → MarkerWait`(`hub.rs:571-592` `place_marker` — 리뷰 목록 밖이지만 코드에 있어 추가), 4b `Open → Failed`·`AckGone → Failed`, 근거 인용. Mermaid parse 7블록 통과(렌더링 미확인). 후속 의견 4건(`signed_ms` i128, 표시 구독 `Required`, stale 표본 제외·끝 표본 중복 제거, CLI 편의)도 `429879d`에 반영.

### 후속 의견 (Pass를 막지 않음)

- **`signed_ms` 정밀도([run.rs:479-484](../../../tests/throughput/src/run.rs#L479-L484)):** 61비트 `u64` Unix ns를 뺄셈 전 `f64`(53비트 가수)로 변환해 ~256 ns 양자화가 생긴다. `(i128::from(later_ns) - i128::from(earlier_ns)) as f64 / 1e6`으로 빼면 정확하다.
- **`--markers on` 모드([client.rs:230](../../../tests/throughput/src/client.rs#L230)):** `EpochMarkers::Preferred`를 써서 `FileNet`/`Net`에서도 서버가 마커를 미지원하면 조용히 평문 구독으로 내려간다. `Required`를 쓰면 계약 위반을 즉시 잡는다.
- **stale 표본 필터·중복 끝 표본([run.rs:205-228](../../../tests/throughput/src/run.rs#L205-L228)):** `s.stale == true` 표본도 기울기 회귀에 들어가며 루프 탈출 직전과 `join` 직후 거의 같은 시각에 2회 표본이 들어간다(60 s 창에서는 영향 미미하나 참고).
- **CLI 편의([throughput-sweep.py:203](../../../scripts/throughput-sweep.py#L203)·[args.rs:151](../../../tests/throughput/src/args.rs#L151)):** `--modes net`만 실행할 때 `--dir`를 선택 인자로 완화하고, `--ack-window 0`·음수 `--slope-sigma`를 파싱 단계에서 바로 거부하면 사용성이 좋아진다.

### 독립 실행 및 검증 경계

- **정적·빌드 확인(실행함, Linux Rust 1.96.0 `--locked`):**
  - `cargo +1.96.0 fmt --all --check` → 통과.
  - `git diff --check 5c84dc4..task-053` → 0건 통과.
  - `cargo +1.96.0 clippy --workspace --all-targets --all-features --locked -- -D warnings` → 경고 0 통과.
  - `cargo +1.96.0 clippy --locked -p dot-logger --no-default-features --all-targets -- -D warnings` → 경고 0 통과.
  - `cargo +1.96.0 clippy --locked -p dot-logger --features "remote,profiling" --all-targets -- -D warnings` → 경고 0 통과.
  - `cargo +1.96.0 build --release -p dot-logger-throughput --locked` → 통과.
- **대상 시험·하네스 실행(실행함, Linux Rust 1.96.0 `--locked`):**
  - `cargo +1.96.0 test --locked -p dot-logger-throughput` → 18/18 Pass (0.00 s).
  - `cargo +1.96.0 test --locked -p dot-logger --features "remote,profiling" --lib routing::observer::tests::a_copied_record_runs_the_copy_section` → 1/1 Pass.
  - `cargo +1.96.0 test --locked -p dot-logger --features "profiling" --lib profiling::tests` → 1/1 Pass.
  - tmpfs 3 s 실행(`/dev/shm/rev103`, `--mode file-net --profile h6 --k 1 --seconds 3`, 실행 후 정리 완료) → `EXIT=0`, `lossless: true`, `lossless_strict: true`, `observe_copy.copies: 15030` (`506 ns/copy`, `not_covered` 문구 모순 RV-414 직접 확인).
  - `python3 scripts/throughput-sweep.py --dir /dev/shm --modes file,file-net,net,tap --profiles h6,256 --seconds 3 --dry-run` → 정상 출력 확인.
- **미실행 검증:**
  - `/data/db` 실행 및 60 s 장시간 실행(Human 승인 전 금지), `throughput-sweep.py` 실제 하네스 반복 실행, Rust 1.85.0(MSRV) 전체 회귀, Windows·macOS 컴파일/브랜치 CI.

## 5. 1차 재확인 (2026-12-19, `220c767..3315e44`)

- **판정:** **Pass** — 신규·잔여 P1 0건, P2 0건, P3 0건.
- **검토 대상:** 조치 커밋 `c3c4892`·`2c92173`(MS-013 §5.11), `429879d`(하네스·스크립트, 후속 의견 4건 포함), 처리담당 답 `3315e44`. 제품 코드 추가 변경 0.

| ID | 조치 확인 | 판정 |
|---|---|---|
| RV-411 | [verdict.rs](../../../tests/throughput/src/verdict.rs#L153-L163) `state` (`"lossless"`/`"lossy"`/`"unevaluated"`) 도입 및 `lossless: state == "lossless"` (`failed.is_empty() && unchecked.is_empty()`) 수정, 단위 시험 `an_unevaluated_slope_is_not_a_pass_in_either_rule` 추가 및 `--mode net --seconds 1` 실측 `lossless: false, verdict_state: "unevaluated", unchecked: 4` 확인. | Resolved |
| RV-412 | [client.rs](../../../tests/throughput/src/client.rs#L192-L220) stdin 종료 스레드에서 `cancel.cancel()` 호출 및 `config.timeout = Duration::from_secs(5)` 상향, `ClientError::Cancelled` 분기 처리 확인. | Resolved |
| RV-413 | [throughput-sweep.py](../../../scripts/throughput-sweep.py#L67-L110), [#L232-L295](../../../scripts/throughput-sweep.py#L232-L295), [run.rs](../../../tests/throughput/src/run.rs#L347-L361) `--shutdown-s` 전달, `bisect_steps` 비음수·`1 + max_up + bisect` 최악 추정, `--factor`/`--resolution`/`--profiles`/`owned` 충돌 플래그 거부 실측 확인, `tap` `valid`·`offered == 0`·`!finalized` 분리 및 `cut`/`unacked` 요약 출력 확인. | Resolved |
| RV-414 | [load.rs](../../../tests/throughput/src/load.rs#L157)·`DoneOnDrop` 및 `a_panicking_writer_still_counts_as_done` 시험, [run.rs](../../../tests/throughput/src/run.rs#L318-L333)·[verdict.rs](../../../tests/throughput/src/verdict.rs#L80-L87) `net_report_missing`·`Mode::Net` `core_success` 검사 및 시험, [run.rs:691](../../../tests/throughput/src/run.rs#L691) `profiling.not_covered` 문구 정정 확인. | Resolved |
| RV-415 | [MS-013.md](../../04_implementation/milestones/MS-013.md#L517-L745) `0a38e12` 기준 근거 줄번호 재동기화 및 S1 `profiling` 절 `Section::ObserveCopy`(구간 9개) 반영 확인. | Resolved |
| RV-416 | [client.rs](../../../tests/throughput/src/client.rs#L258-L265) `Err(ClientError::AcknowledgementUnknown)` 시 `handoff_ack_unknown` 계수 후 `End`까지 루프 지속, [run.rs](../../../tests/throughput/src/run.rs#L585-L592) `End` 이벤트 유무별 `ack_unknown` 단일 집계 확인. | Resolved |
| RV-417 | [MS-013.md](../../04_implementation/milestones/MS-013.md#L543), [#L672-L699](../../04_implementation/milestones/MS-013.md#L672-L699) 그림 1 `Finalizing --> Unresponsive`, 그림 4a `MarkerWait`/`GapOpen` 전이, 그림 4b `Open`/`AckGone --> Failed` 전이 보완 확인. | Resolved |
| 후속 의견 4건 | `signed_ms` `i128` 뺄셈, `EpochMarkers::Required`, stale 표본 제외·끝 표본 중복 제거, `--modes net` 시 `--dir` 선택화 및 `--ack-window 0`/음수 `--slope-sigma` 거절 모두 `429879d` 반영 확인. | 확인(Pass) |

- **1차 재확인 독립 실행(Linux Rust 1.96.0, `--locked`):**
  - `cargo +1.96.0 fmt --all --check`, `git diff --check 220c767..HEAD`, `cargo +1.96.0 clippy` 3종(`--all-features`, `--no-default-features`, `--features "remote,profiling"`) → 경고 0 통과.
  - `cargo +1.96.0 test --locked -p dot-logger-throughput` → 21/21 Pass (0.00 s, 신규 3건 포함).
  - `cargo +1.96.0 build --release -p dot-logger-throughput --locked` → 통과.
  - tmpfs(`/dev/shm/rev103-recheck`, 실행 후 삭제) 실측: `--mode file-net --seconds 3` (`lossless: true`, `not_covered` 정정 확인), `--mode tap --seconds 3` (`offered: 15030, gap: 2, cut: 0, finalized: true, valid: true`), `--mode net --seconds 1` (`lossless: false, verdict_state: "unevaluated", unchecked: 4`).
  - `scripts/throughput-sweep.py`: `--modes net --dry-run` 정상, `--factor 1.0`·`--resolution 0`·`--profiles 0`·`-- --seconds 300` 4건 모두 에러 거절 확인.
- **미실행 검증:** `/data/db`·60 s 장시간 실행(Human 승인 전 금지), `throughput-sweep.py` 실제 하네스 반복 실행, Rust 1.85.0(MSRV) 전체 회귀, Windows·macOS 컴파일/브랜치 CI.
