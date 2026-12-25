# REV-122 — 다 쓴 파일의 동기화를 파일 스레드 밖으로 독립 리뷰

| 항목 | 내용 |
|---|---|
| 일자 / 리뷰어 | 최초 · 1차 재확인: 2026-12-25 / Claude Opus 5.6 (독립 리뷰 전용 세션 `20fd2703`, Human 예외 허락 — 구현과 리뷰가 같은 계열). 2차 재확인: 2026-12-25 / Gemini Neon (High) (독립 리뷰 전용 세션 `7953b2f3`, `orca_session_id:7953b2f3-4ad9-4d88-a152-e04cefda4b85`) |
| 대상 | [요청서](REV-122_REQUEST.md), 브랜치 `feature/task-061-ssd-cause`, `git diff f9ce5a65..fd8754c3`(제품 코드 끝 `bd1e566a`). [retention.rs](../../../crates/dot-logger/src/storage/retention.rs), [deleter.rs](../../../crates/dot-logger/src/logger/deleter.rs), [host.rs](../../../crates/dot-logger/src/logger/host.rs), 시험, [EV-192](../verification_evidence.md#ev-192)·[EV-193](../verification_evidence.md#ev-193), 복구 문서, [SSD 보고서](../perf_runs/task061-ssd-2026-12-25/report.md). 2차 재확인 추가 범위: `3b587db7`(`dashboard_tests.rs` `closing_upstream`, 제품 코드 변경 없음) |
| 종합 판정 | 최초 Conditional (P1 0, P2 1, P3 6) → 1차 재확인 Pass (`ff759449..8cb6b948`) → **2차 재확인 Pass** (`3b587db7`, 신규·잔여 0건) |
| 상태 | **Resolved** (2026-12-25, 2차 재확인 Pass. 브랜치 CI와 Human 확인 대기) |

## 1. 요약정리

**저장 완료를 일찍 알리는 순서, 실패를 숨기는 순서, 서로 기다려 멈추는 순서는 찾지 못했다.** 코드를 따라간 결과와 장애 주입 결과가 같다. 머지 전에 고칠 것은 시험이다. 새 경로의 `fsync`를 지워도 `dot-logger`의 모든 시험이 통과한다(`RV-514`). 나머지 여섯은 드문 경우 하나와 문서다.

| 요청 항목 | 판정과 근거 |
|---|---|
| §1.1 내구성을 일찍 알리는 순서 | **이상 없음.** `sync_work`는 `check_sync`가 통과한 첫 호출에서만 그때 열린 파일 번호를 `last`로 잡으므로 장벽의 기록은 모두 `last` 이하 파일에 있다. `last` 이하가 모두 끝나야 `Synced`가 된다. `check_sync`가 `Busy`면 `last`를 남기지 않고 다음에 더 늦은 파일로 다시 잡는다(더 오래 기다리는 쪽). 한 출력에 동시에 나간 장벽은 `target_busy` 때문에 하나뿐이라 다른 토큰이 끼어들지 않으며, 끼어들어도 다시 잡는다. `finish` 뒤와 비상 동기화도 같은 경로다. |
| §1.2 실패를 숨기는가 | **제품 코드는 이상 없음, 시험은 보완 필요(`RV-514`).** 보조 스레드의 `fsync`를 `EIO`로 실패시키면 출력이 `failed`가 되고 종료 보고가 실패이며, 실패한 파일은 `.active`로 남는다. 새 기록도 동기화도 없는 때(`sync_every` 60 s)에도 `health()`에 바로 나타난다. 미리 하는 동기화는 따로 연 기술자라 오류를 먼저 가져가지 않는다. 스레드가 끝나거나 패닉하면 결과 채널이 끊겨 도로 가져오거나 실패로 센다. |
| §1.3 삭제·보관 계산 | **대체로 이상 없음, 드문 경우 하나(`RV-515`).** 넘긴 파일도 목록에 있어 개수·바이트·고정·이벤트 보호 계산이 전과 같고, 저장되지 않은 파일은 지우기 전에 기다린다. |
| §1.4 멈춤 | **이상 없음.** 보조 스레드는 디스크 말고는 아무것도 기다리지 않는다. 파일 스레드는 시작하지 않은 파일을 도로 가져오므로 다른 출력의 일을 기다리지 않는다. 꽉 찬 디스크의 `wait_closed`는 자기 파일을 먼저 닫고 기다려 순환이 없다. |
| §1.5 강제 종료 뒤 복구 | **복구는 맞음, 문서 보완(`RV-516`, `RV-517`).** EV-193이 만들지 못한 **`.active` 5개**를 만들어 CLI로 복구했다. 다섯 파일 모두 복구, 기록 7+7+7+7+6 = 34건으로 쓴 수와 같다. |
| §1.6 `SegmentStore`의 숨긴 메서드 둘 | **적절함.** 기본 구현이 있어 기존 구현이 깨지지 않고, `publish_later`만 구현한 저장소는 `None`을 받아 로그가 멈춘다(거짓 성공 없음). 통합 시험이 공개 trait을 쓰므로 비공개로 옮기기 어렵다. |
| §1.7 숫자와 문구 | **숫자는 모두 일치, 문구 보완(`RV-518`~`RV-520`).** `runs.jsonl` 35행으로 보고서 표와 CHANGELOG의 처리량을 다시 계산했다. |
| 시험만 바뀐 `f3a3b461` | **이상 없음.** 묶기만 하고 듣지 않는 소켓이라 연결이 거절되고, 잡고 있는 동안 다른 시험이 그 포트를 받지 못한다. |

### 검증 경계 (확인한 것 vs 확인하지 않은 것)

- **직접 실행 확인**(저장소 밖 복제본, `flock /tmp/dot-logger-measure.lock`, Linux x86-64 `7.0.0-44-realtime`, Rust 1.96.0): `cargo fmt --check`, `cargo clippy --workspace --all-targets --all-features -- -D warnings`, 기능 없는 `cargo clippy -p dot-logger --all-targets`, 워크스페이스 전체 시험 `--all-features` → **1,143 Pass, 0 failed, 5 ignored**.
- **변형 시험 20개:** 11개는 잡혔고(그중 2개는 시험이 멈춘다) **9개가 살아남았다**(`RV-514`).
- **장애 주입**(`LD_PRELOAD`, tmpfs): 보조 스레드의 `fsync` 실패, 지연 뒤 `SIGKILL`, 모든 동기화 지연의 전후 비교. 전후 비교는 실제 SSD(`/data/build`, 약 4 GB 씀)에서도 2회씩 했다. `/data/db`에는 쓰지 않았다.
- **확인하지 않은 것:** Rust 1.85, Miri, macOS·Windows, 실제 정전, 긴 실행, `/data/db`에서의 처리량 재측정(원자료 대조만). Rust 1.85와 Miri는 요청자의 로컬 검사 26항목 기록만 보았다.
- **보지 않은 것:** 범위 안의 `perf_runs/task061-compare-2026-12-25`(rosbag2 비교). 요청서의 대상이 아니고 TASK-061이 S4에서 리뷰한다고 적었다.

## 2. 파일 변경표

| 구분 | 파일 | 내용 |
|---|---|---|
| 생성 | 이 리뷰 문서 | REV-122 독립 리뷰 판정과 근거 |
| 수정 | [project_state.md](../../06_evolution/project_state.md) | 미처리 리뷰와 코드리뷰 현황에 REV-122 Open 등록 |
| 검토 | [retention.rs](../../../crates/dot-logger/src/storage/retention.rs), [mod.rs](../../../crates/dot-logger/src/storage/mod.rs) | 넘긴 파일 목록, 장벽의 기다림, 삭제 전 기다림 |
| 검토 | [deleter.rs](../../../crates/dot-logger/src/logger/deleter.rs), [host.rs](../../../crates/dot-logger/src/logger/host.rs) | 미리 하는 동기화, 보조 스레드의 마감, 조용한 때의 실패 확인 |
| 검토 | [tc_005_retention.rs](../../../crates/dot-logger/tests/tc_005_retention.rs), [dashboard_tests.rs](../../../crates/dot-logger-viewer/src/dashboard_tests.rs) | 새 시험 4개와 기존 시험의 경우 1개, viewer 시험의 포트 |
| 검토 | CHANGELOG, CLI README, 사용자 설명서, 운영서, 인터페이스 계약, EV-192·193, SSD 보고서와 원자료 | 문구와 숫자 |

## 3. 클래스(타입) 변경표

| 소속 파일 | 타입·함수 | 변경 내용 |
|---|---|---|
| retention.rs | `SegmentStore::publish_later` · `published` | 숨긴 기본 메서드 추가(공개 trait, `#[doc(hidden)]`) |
| retention.rs | `SegmentLog::{pending, barrier}`, `settle` · `poll_published` · `synced` | 넘긴 파일과 장벽의 상태, 결과 받기 |
| retention.rs | `publish_file` · `rename_new` | 동기화 → 이름 바꾸기 → 디렉터리 동기화(`pub(crate)`) |
| deleter.rs | `Ahead` · `AheadSync` · `OutputFile` | 1 MiB마다 미리 하는 동기화, 따로 연 기술자 |
| deleter.rs | `Finished` · `Publish` · `Slot` | 보조 스레드의 마감과 도로 가져오기 |

## 4. 리뷰 포인트

| ID | 중요도 | 위치·계약 | 문제 | 처리 제안 | 처리담당 판정 | 상태 |
|---|---|---|---|---|---|---|
| RV-514 | P2 | [retention.rs:93-98](../../../crates/dot-logger/src/storage/retention.rs#L93-L98), [deleter.rs:139-146](../../../crates/dot-logger/src/logger/deleter.rs#L139-L146), [host.rs:1369-1376](../../../crates/dot-logger/src/logger/host.rs#L1369-L1376) | 실제 파일이 지나는 마감 경로를 시험이 지키지 않는다. `publish_file`에서 `fsync`를 지우거나, 이름을 먼저 바꾸거나, 디렉터리 동기화를 지우거나, 보조 스레드가 실패를 늘 `Ok`로 알려도 `dot-logger`의 모든 시험이 통과한다. host의 `poll_published`를 지워도 같다 | 실패하는 기술자로 `publish_file`을 부르는 시험, 스레드를 거친 실패 전달 시험, 조용한 때의 실패가 `health()`에 나타나는 facade 시험을 더한다 | 수용 | Resolved |
| RV-515 | P3 | [deleter.rs:342-359](../../../crates/dot-logger/src/logger/deleter.rs#L342-L359), [deleter.rs:101-111](../../../crates/dot-logger/src/logger/deleter.rs#L101-L111) | 대기 중인 미리 하는 동기화가 지워진 파일을 열고 있어도 `available_bytes`가 기다리지 않는다. 꽉 찬 디스크에서 파일을 하나 더 지우거나 기록을 거절할 수 있다 | 공간이 모자랄 때 이 출력의 `syncing`도 풀릴 때까지 기다린다 | 수용 | Resolved |
| RV-516 | P3 | [CHANGELOG.md:243-249](../../../CHANGELOG.md#L243-L249), [CLI README:163-165](../../../crates/dot-logger-cli/README.md#L163-L165), [user_manual.md:273](../../07_delivery/user_manual.md#L273), [operation_guide.md:175](../../07_delivery/operation_guide.md#L175) | 모두 `ring` 출력만의 일로 적었지만, `ring`과 한 로거에 있는 `continuous` 출력에도 적용된다 | 「`ring` 출력이 있는 로거의 모든 파일 출력」으로 고친다 | 수용 | Resolved |
| RV-517 | P3 | [offline_session.json:23](../../../crates/dot-logger-cli/examples/offline_session.json#L23), [CLI README:163-165](../../../crates/dot-logger-cli/README.md#L163-L165) | README는 예제를 복사해 최대 5개를 적으라고 하지만 예제의 `max_segments`가 4라서 5개를 적으면 `invalid_input`(종료 코드 2)으로 끝나고 이유가 나오지 않는다 | 예제 값을 5 이상으로 올린다 | 수용 | Resolved |
| RV-518 | P3 | [CHANGELOG.md:245-246, 250-253](../../../CHANGELOG.md#L245-L253) | 「What a synchronization confirms, and when, is unchanged」에서 when이 맞지 않는다. 포화 때는 확인이 늦어진다. 같은 절에 같은 조건(SSD, 256 B)의 값이 1,114,000과 1,630,000 둘로 남아 있다 | 확인 조건은 그대로이고 포화 때 늦어질 수 있다고 적는다. 처리량은 마지막 값 하나로 합친다 | 수용 | Resolved |
| RV-519 | P3 | [interface_contract.md:847](../../03_design_artifacts/interface_contract.md#L847), [budget.rs:42-44](../../../crates/dot-logger/src/logger/budget.rs#L42-L44), [deleter.rs:508-514](../../../crates/dot-logger/src/logger/deleter.rs#L508-L514) 등 | 보조 스레드가 「닫는 일만 한다」는 설명이 여러 곳에 남아 새 동작과 어긋난다 | 아래 상세의 목록을 현재 동작으로 고친다 | 수용 | Resolved |
| RV-520 | P3 | [EV-193](../verification_evidence.md#ev-193) | 강제 종료 8회와 변형 9개의 절차·원자료가 저장소에 없고, 없다는 표시도 없다 | 남아 있으면 넣고, 없으면 「당시 관찰값(원자료 미보존)」으로 적는다. 변형은 이름만이라도 적는다 | 수용 | Resolved |

## 5. 상세

### RV-514 — 실제 마감 경로의 동기화·순서·실패 전달을 지키는 시험이 없다

**[리뷰어]** 전에는 `SegmentLog::publish`가 `sync_all` → `finalize` → `sync_directory`를 직접 불러, 가짜 저장소 시험이 그 순서(`sync:5`, `rename:5`, `dir`)를 확인했다. 이제 Linux의 facade 출력은 회전할 때 `publish_file`을 지나는데, `tc_005_retention`의 가짜 저장소는 `publish_later`를 스스로 흉내 내므로 이 함수를 부르지 않는다.

살아남은 변형 9개(`dot-logger`의 라이브러리 시험과 `tests/`의 시험 파일 45개 전부, 서로 가리지 않는 것끼리 묶어서 돌림):

| 변형 | 결과 |
|---|---|
| `publish_file`에서 `file.sync_all()` 삭제 | 통과 |
| `sync_all`의 오류 무시 | 통과 |
| 이름 바꾸기를 `fsync` 앞으로 | 통과 |
| `sync_dir` 삭제 | 통과 |
| 보조 스레드가 결과를 늘 `Ok(())`로 보냄 | 통과 |
| 결과 없이 끊긴 채널을 `Ok`로 셈 | 통과 |
| host의 `poll_published` 호출 삭제 | 통과 |
| host가 그 실패를 받고도 출력에 표시하지 않음 | 통과 |
| 64 MiB 상한 삭제 | 통과 |

`sync_all`의 오류를 무시하는 변형만은 라이브러리 시험과 `tc_005`에서만 돌렸다. 나머지 파일에서는 더 큰 변형인 `sync_all` 삭제가 통과했다.

지금 코드는 맞다. 그러나 `Synced`가 이 함수에 기대므로, 뒤에 누가 한 줄을 지워도 CI가 알려 주지 않는다. host의 확인도 실제로 필요하다. 지운 채 장애를 주입하면 실패한 뒤 0.5 s가 지나도 `health()`가 `failed: false`이고, 종료 보고에서야 드러났다.

제안: ① `UnixStream`을 `File`로 바꾸면 `fsync`가 실패하므로(`the_count_drops_only_after_the_close`가 쓰는 방법) `publish_file`이 오류를 내고 이름이 그대로인지 본다. 삭제·무시·순서 변형이 함께 잡힌다. ② 이미 있는 이름으로 보조 스레드의 `Publish::run`을 돌려 `published(false)`가 `Err`인지 본다(지금 시험은 `published(true)`로 도로 가져온 경우만 본다). ③ `sync_every`를 길게 두고 `<n>.mcap`을 미리 만들어 facade 출력이 다음 기록 없이 `failed`가 되는지 본다. ④ 디렉터리 동기화는 시험으로 잡기 어려우니, `publish`와 `publish_file`이 같은 순서를 한 곳에서 쓰게 하는 것도 방법이다.

**[처리담당]** 수용. 제안 ①~③대로 시험을 더했다. ④ 디렉터리 동기화는 읽기 권한이 없는 디렉터리로 실패를 만들어 시험으로 잡는다(root로 돌리면 확인하지 못한다). 끊긴 채널, 64 MiB 상한, host의 표시도 포함해 변형 9개를 모두 잡는다(`mutants.py`, `mutants.txt`).

### RV-515 — 미리 하는 동기화가 지워진 파일의 공간을 잡고 있다

**[리뷰어]** `Ahead`는 파일 기술자를 하나 들고 큐에서 기다린다. 보조 스레드가 다른 일을 하는 동안 파일 스레드가 그 파일을 도로 가져와 마감하고 곧바로 지우면, 이름과 `Close`가 사라져도 `Ahead`가 파일을 연 채로 남는다. 이 기술자는 `Deletions::open`에 들어가지 않으므로 `available_bytes`는 공간이 돌아오기 전에 답한다.

단위 시험으로 재현했다. 미리 하는 동기화를 큐에 둔 채 `publish_later` → `published(true)` → `remove` → `available_bytes`를 부르면 `open`은 0인데 지워졌지만 열린 파일이 1개였고, 큐를 버리자 0이 됐다. 이때 `make_room`은 모자란 값을 보고 다음 파일을 지우거나 `Capacity`를 낸다(코드로 따라간 결과이고, 추가 삭제까지 재현하지는 않았다).

조건이 좁아 P3로 둔다. 디스크가 꽉 찼고, 보관 파일이 적어 방금 쓴 파일을 지워야 하며, 그동안 보조 스레드가 다른 일에 묶여 있어야 한다. 출력마다 최대 한 파일이다.

**[처리담당]** 수용, 고쳤다. 대기 중인 `Ahead`는 `Weak`만 들어 파일을 열어 두지 않는다(다른 출력의 파일도 같다). 이미 도는 것은 `available_bytes`가 이 출력의 `syncing`이 풀릴 때까지 기다리고 다시 읽는다. 다른 출력의 이미 도는 동기화는 기다리지 않는다: 그 파일은 막 `fsync`가 끝난 뒤라 곧 닫히고, 다른 출력이 계속 쓰면 기다림이 끝나지 않을 수 있기 때문이다. 시험 2개, 변형 3개.

### RV-516 — `continuous` 출력도 `.active`가 여러 개 남는다

**[리뷰어]** `Deletions`는 로거에 `ring` 출력이 하나라도 있으면 만들어져 **모든** 출력에 넘어가고([host.rs:342-349](../../../crates/dot-logger/src/logger/host.rs#L342-L349)), `publish_later`와 미리 하는 동기화는 삭제 여부를 보지 않는다. `ring`과 `continuous`를 함께 두고 보조 스레드의 `fsync`를 늦춘 뒤 `SIGKILL`하면 `continuous` 디렉터리에 `.active`가 3개 남았다. 동작은 좋은 방향이니 코드가 아니라 문서를 고친다. EV-193과 `deleter.rs` 머리말의 「`ring` 출력」도 같다.

**[처리담당]** 수용. 네 곳과 EV-193, `deleter.rs` 머리말, 릴리즈 노트를 고쳤다.

### RV-517 — 예제 manifest로는 파일 다섯 개를 복구할 수 없다

**[리뷰어]** 남은 5개를 예제에 적어 `recover`를 돌리면 `{"exit_code":2,"outcome":"invalid_input"}`만 나온다. `max_segments`를 5로 올리면 다음은 `limit`이고(예제에 `max_loss_reports`가 없음), 16을 주면 다섯 파일이 모두 복구된다. 두 번째는 README가 설명하지만 첫 번째는 원인을 알기 어렵다. 예제에 `max_loss_reports`도 함께 넣으면 facade 파일이 바로 복구된다.

**[처리담당]** 수용. `max_segments` 8, `max_loss_reports` 1000, 그에 맞춰 `external_bytes` 256 MiB. 다섯 파일을 적은 manifest가 `config validate`를 통과한다.

### RV-518 — 포화 때는 동기화 확인이 늦어진다

**[리뷰어]** 확인 사이의 가장 긴 간격(`Health.since_sync`, `sync_every` 100 ms, 1 MiB 기록):

| 조건 | 전 `f9ce5a65` | 후 |
|---|---|---|
| SSD, 포화, 2회 | 112, 121 ms | 131, 257 ms |
| 동기화마다 50 ms 지연, 포화, 1회 | 319 ms | 670 ms |
| 20 ms 지연, 10 ms마다 기록, 1회 | 168 ms | 152 ms |
| 100 ms 지연, 30 ms마다 기록, 1회 | 435 ms | 234 ms |

포화일 때만 길어지고, 넘긴 파일 4개·64 MiB의 상한이 있어 계속 늘지는 않는다. 확인 전 기록이 그만큼 늘어 정전 때 잃을 수 있는 양도 는다. 받아들일 만한 교환이지만 「when is unchanged」는 사실과 다르다. 릴리즈 노트 R23도 이 스레드가 닫는 일만 한다고 적으므로 함께 고친다.

**[처리담당]** 수용. CHANGELOG에 포화 때 확인이 늦어질 수 있다고 적고 처리량을 385,000 → 1,630,000 하나로 합쳤다. R23과 인터페이스 계약도 고쳤다.

### RV-519 — 이전 동작을 적은 설명

**[리뷰어]**

- [interface_contract.md:847](../../03_design_artifacts/interface_contract.md#L847) 「마지막 핸들을 닫는 일만 한다」: 바로 위 846행과 어긋난다. [ADR-012:78](../../03_design_artifacts/adrs/ADR-012_facade_owned_writer_handles.md#L78)도 같다.
- [budget.rs:42-44](../../../crates/dot-logger/src/logger/budget.rs#L42-L44) 「It only receives and drops handles」: 스택 256 KiB의 근거인데 이제 동기화와 이름 바꾸기도 한다.
- [deleter.rs:437-439](../../../crates/dot-logger/src/logger/deleter.rs#L437-L439) 「closes deleted files and syncs ahead」: 마감이 빠졌다.
- [deleter.rs:508-514](../../../crates/dot-logger/src/logger/deleter.rs#L508-L514) 「before it closes a file」과 `log_until_a_deletion_is_held`: Linux에서는 첫 **마감**에서 멈춘다(세 시험 모두 출력으로 확인). 지운 파일의 닫기가 그 뒤에 밀려 있어 시험의 뜻은 유지되지만 설명과 다르다.
- [catalog.rs:82](../../../crates/dot-logger/src/storage/catalog.rs#L82), [retention.rs:712](../../../crates/dot-logger/src/storage/retention.rs#L712): 목록에는 이제 아직 마감되지 않은 파일도 들어간다. 공개 `FileStore`에서는 전과 같으므로, 넘겨받는 저장소의 경우만 덧붙이면 된다.
- [SSD 보고서:68](../perf_runs/task061-ssd-2026-12-25/report.md#L68) 「64 KiB 섞음은 재지 않았다」: 같은 문서의 h6 표와 어긋난다.

**[처리담당]** 수용. 적힌 곳을 모두 현재 동작으로 고쳤다.

### RV-520 — EV-193의 관찰을 다시 확인할 자료가 없다

**[리뷰어]** 처리량은 `runs.jsonl`과 `raw/`로 다시 계산할 수 있지만, `SIGKILL` 3회·5회의 결과와 명령, 손상 파일 시험, 변형 9개의 목록은 저장소에 없다. REV-121 `RV-505`와 같은 종류다. 결론 자체는 이 리뷰의 5개 복구 재현이 뒷받침한다. `.active`가 3 ~ 5개인 경우를 만들지 않았다는 줄은 이 재현으로 바꿀 수 있다.

**[처리담당]** 수용. 앞의 원자료는 남아 있지 않아, 다시 돌릴 수 있는 `crash/crash.py` · `mutants.py`를 만들어 새로 돌린 결과로 바꿨다.

## 6. 다음 액션

1. `RV-514`의 시험을 더한다. 제품 코드를 바꾸지 않아도 된다.
2. `RV-515`는 고치거나, 고치지 않는 이유를 적는다. 나머지는 문서만 고친다.
3. 재확인은 고친 커밋 범위만 본다. 푸시와 CI는 재확인 뒤, `develop` 머지는 Human 확인 뒤다.

## 7. 1차 재확인 (2026-12-25, `ff759449..8cb6b948`)

**Pass.** 지적 7개가 모두 해소됐고 새 지적은 없다. 제품 동작이 바뀐 곳은 `RV-515` 하나이고, `too_far_behind`는 같은 조건을 함수로 뺀 것이다.

| 지적 | 확인 |
|---|---|
| RV-514 | `mutants.py`를 복제본에서 다시 돌려 18개가 모두 잡히고 저장소의 `mutants.txt`와 같음을 확인했다. 최초 리뷰에서 살아남은 9개가 모두 들어 있고, 원래 코드는 51개 시험을 통과한다 |
| RV-515 | 대기 중인 `Ahead`는 `Weak`라 파일을 잡지 않는다. 도는 것은 `syncing`이 풀릴 때까지 기다리고 공간을 다시 읽는다. `syncing`은 이 파일 스레드만 세우므로 기다리는 동안 새로 서지 않고, 스레드가 끝나거나 패닉해도 `Ahead`가 버려지며 풀린다 |
| RV-516 · 518 · 519 | 네 문서와 릴리즈 노트, 인터페이스 계약, ADR-012, 주석이 현재 동작과 맞다. 「닫는 일만」이라는 설명은 남아 있지 않다 |
| RV-517 | 고친 예제의 한도를 그대로 쓰고 세션·채널·파일 다섯 개만 채운 manifest로 `.active` 5개를 모두 복구했다(기록 34건, 종료 코드 0) |
| RV-520 | `crash.py`와 결과 8행이 EV-193의 서술과 맞다. `/data/db`에 쓰므로 돌리지 않았다 |

**다른 출력의 이미 도는 동기화를 기다리지 않는 판단에 동의한다.** 보조 스레드는 하나이고 순서대로 일하므로, 지운 파일의 닫기가 큐에 있으면 `wait_closed`가 앞선 동기화까지 함께 기다린다. 빠지는 경우는 파일 스레드가 둘 이상이고 두 출력이 같은 때에 공간 부족을 만난 짧은 순간뿐이다. 반대로 다른 출력의 `syncing`을 기다리면 그 출력이 계속 쓰는 동안 끝나지 않을 수 있다.

**`InvalidRecord`로 끝나는 복구는 이 변경과 무관하다.** tmpfs에서 `SIGKILL`을 20회씩 해 보니 변경 전(`f9ce5a65`) 3회, 후(`bd1e566a`) 6회가 이렇게 끝났다. 표본이 작아 횟수 차이에는 뜻을 두지 않는다. 40회 모두 결과 파일은 끝까지 온전했다.

**검증 경계**

- **직접 실행:** Linux, Rust 1.96.0에서 `fmt`, `clippy`(워크스페이스 전체 기능, `dot-logger` 기본 기능), 워크스페이스 전체 시험 **1,150 Pass, 0 failed, 5 ignored**.
- **기록만 확인:** 요청자의 로컬 검사 26항목(`8cb6b948`, Rust 1.85·Miri 포함).
- **확인하지 않은 것:** 브랜치 CI, macOS·Windows, 실제 정전, 긴 실행. 이 수정 뒤의 처리량은 다시 재지 않았다(바뀐 기다림은 공간이 모자랄 때만 지난다).

**후속 의견(지적 아님, 고치지 않아도 된다)**

- `Ahead::file`의 주석 「which it synced then」은 넘긴 파일에는 맞지 않는다. 그 파일은 `Publish`가 동기화한다.
- CHANGELOG의 「Measured before and after all of this」에 든 네트워크 값(341 → 784 MB/s)은 이 변경 전에 잰 값이다(EV-189).

## 8. 2차 재확인 (2026-12-25, `3b587db7` — `dashboard_tests.rs` `closing_upstream`)

**Pass (Resolved 유지).** 브랜치 CI `51701337299`(`macos-15`)에서 시간 초과(`Elapsed(())`, `WAIT = 5 s`)로 실패한 viewer 시험 2개의 `refused()`를 `closing_upstream()`으로 바꾼 수정(`3b587db7`, 제품 코드 변경 없음)을 검토했다. 잔여 · 신규 지적은 0건이다.

| 검토 항목 | 확인 결과 |
|---|---|
| 두 시험의 검증 목적 유지 | **유지됨.** `http_serves_only_loopback_get_requests_with_a_restrictive_policy`(실패 시 0을 지어내지 않고 `poll.state == "failed"`, `last == null`, `reason` 보고 + 보안 헤더 · 거부 7종)와 `lookup_paths_reject_malformed_ids_before_asking_the_upstream`(잘못된 쿼리 8종 400 거부 + 정상 `/api/plan?id=7` 실패 시 `outcome == "failed"` · `reason` 문자열) 모두 동일한 계약을 그대로 검증한다. `RemoteClient::connect` · `dashboard::ask` 경로에서 수락 직후 닫힌 TCP 스트림은 HTTP/2 핸드셰이크/요청에서 즉시 전송 오류(`Transport`/`Disconnected`)로 귀결되며 `broken()` 판정으로 연결을 비운다 |
| 포트 경합 | **없음.** `TcpListener::bind("127.0.0.1:0")`로 커널 빈 포트를 잡아 `tokio::spawn` 태스크가 `#[tokio::test]` 런타임 종료 시까지 보유하므로, 시험 실행 중 다른 병렬 시험에 포트가 재할당되지 않는다 |
| 시간 의존성 · 종료 정리 | **개선됨.** 이전 `refused()`는 macOS에서 `listen()` 없는 소켓 연결이 대기하며 `RemoteConfig::timeout`(5 s)과 시험 `WAIT`(5 s)이 맞물려 시간 초과가 발생했다(CI `51701337299` 로그 `dashboard_tests.rs:168`, `129` `Elapsed(())` 확인). `closing_upstream()`은 수락 즉시 스트림을 drop해 닫으므로 OS의 연결 거절 여부에 기대지 않고 즉시 실패로 끝난다(Linux 두 시험 5회 연속 각 0.03 s 통과). `accept()` 루프는 순수 비동기 태스크라 `#[tokio::test]` 런타임 종료 시 즉시 취소 · 해제된다 |
| 같은 패턴 잔여 여부 | 워크스페이스 `crates/` 전체에 `TcpSocket`으로 묶기만 하고 듣지 않는 소켓은 더 이상 없다(0건) |

**검증 경계 (2차 재확인)**

- **직접 실행 확인:** Linux, Rust 1.96.0에서 `cargo fmt --check`, `cargo clippy -p dot-logger-viewer --all-targets --all-features -- -D warnings`, `cargo test -p dot-logger-viewer --all-features`(23 Pass, 0 failed), 대상 2개 시험 5회 연속 실행(각 0.03 s Pass). CI `51701337299` 실패 로그 확인.
- **확인하지 않은 것(미실행):** macOS · Windows 실측 실행(세 번째 브랜치 CI에서 확인 필요), Rust 1.85.

**참고(지적 아님):** `closing_upstream()`의 `tokio::spawn`은 현재 독립 `#[tokio::test]` 런타임 종료로 정리되므로 문제없다. 향후 한 런타임 안에서 여러 번 부르는 용도로 재사용할 때만 `AbortOnDrop` 반환을 고려하면 된다.
