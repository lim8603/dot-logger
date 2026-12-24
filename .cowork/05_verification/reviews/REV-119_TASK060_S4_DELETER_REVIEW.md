# REV-119 — TASK-060 S4 제거자 모듈과 근거 측정 독립 리뷰

| 항목 | 내용 |
|---|---|
| 일자 / 리뷰어 | 2026-12-24 / Antigravity (독립 리뷰 전용 세션 `98cdd0cb`, `orca_session_id:98cdd0cb-a5ef-42f0-aefe-4472b8b43958`) |
| 대상 | [요청서](REV-119_REQUEST.md), 브랜치 `feature/task-060-s4-delete-off-writer`, 기준 `git diff 12471453..d170d195` (최초 `32ea56fe`, 1차 `a2036b9f..6e1a7780`, 2차 `edc67954..d170d195`, 제품·시험 `5dec6c3f`·`a89d2663`·`b860798d`), [deleter.rs](../../../crates/dot-logger/src/logger/deleter.rs), [host.rs](../../../crates/dot-logger/src/logger/host.rs), [budget.rs](../../../crates/dot-logger/src/logger/budget.rs), [retention.rs](../../../crates/dot-logger/src/storage/retention.rs), [catalog.rs](../../../crates/dot-logger/src/storage/catalog.rs), [TASK-060.md](../../04_implementation/tasks/TASK-060.md), [EV-185](../verification_evidence.md#ev-185)~[187](../verification_evidence.md#ev-187), 보고서 3건, API §18.4·§18.5, ADR-012 §4, [README.md](../../../README.md), [CHANGELOG.md](../../../CHANGELOG.md), [release_note.md](../../07_delivery/release_note.md) |
| 종합 판정 | 최초 Conditional (P1 1건, P2 7건, P3 4건) → 1차 재확인 Conditional (신규 P2 2건) → **2차 재확인 Pass** (신규·잔여 0건) |
| 상태 | **Closed** (2026-12-24) — 2차 재확인 Pass(지적 14건 해소), 브랜치 CI `51578010868` 19/19(재실행 포함)로 위임 수락 |

## 1. 요약정리

**Linux·단일 IO 스레드 환경에서의 제거자 모듈 구조(`Unnamed { _file, _mark }` drop 순서, `DeletionThread`의 `thread::scope` 전 탈출 경로 종료, `SegmentLog::room` 디렉터리 동기화 1회 묶기, RT 경로 격리, `unsafe` 0건, 256 KiB 예산 및 골든 14줄 산식, Linux 워크스페이스 시험 1,115 Pass)는 탄탄하다.**

다만 **Windows에서 Rust `std::fs::remove_file`이 `DeleteFileW`를 먼저 호출해 `FILE_SHARE_DELETE`로 열린 일반 파일에는 `FILE_DISPOSITION_FLAG_POSIX_SEMANTICS` 폴백을 타지 않는 문제(`RV-475`, P1)**가 확인되었다. 핸들이 닫히기 전까지 디렉터리 엔트리가 `delete-pending` 상태로 남아 `deleter.rs` 단위 시험 3건이 Windows CI에서 실패할 위험이 높고, "이름이 즉시 디렉터리에서 사라진다"는 계약과도 어긋난다. 여기에 **다중 IO 스레드(`io_threads >= 2`)에서의 로컬 닫기 여유 공간 경합(`RV-476`, P2)**, 시험 7번 네트워크 전용 스레드 부재 검증 누락·고정 sleep 경주(`RV-477`·`RV-478`), `WriterQuota` rustdoc 누락(`RV-479`), `sum.py`의 `.json.gz` 실행 실패(`RV-480`), EV-185 `completion_capacity: 1` 누락 및 `fsync_file` 비교 기준 불일치(`RV-481`), README·R23 조건 축약(`RV-482`) 등 **P2 7건**과 **P3 4건**을 지적한다.

| 확인 항목(요청서 §1) | 독립 결과 |
|---|---|
| §1.1 설계 일치·시험 8개 | **설계 표 16행·골든 14줄 일치, 시험 7번·`WriterQuota` 누락(RV-477, RV-479).** `budget.rs` `+262,144 B` 및 `tc_015_golden.rs` 14줄(Apple 계산값·`profiling` 포함) 전수 오차 0 B. 단 시험 7번의 네트워크 전용 실행 중 `dot-logger-del` 부재 검증과 `TASK-060.md:251`이 약속한 `WriterQuota` rustdoc이 빠졌음. |
| §1.2 동시성·수명 | **단일 IO·`thread::scope` 전 경로 안전, 다중 IO 경합 1건(RV-476).** `Unnamed` 필드 선언 순서로 모든 경로에서 OS `close` 뒤 `Mark::drop` 실행, `DeletionThread::drop`·`StopOnExit`으로 시작 실패·host panic·종료 기한 포함 영구 대기 없음. 단 `io_threads >= 2`에서 로컬 닫기(`drop(own)` / 동기 폴백 `remove_file`) 동안 `Deletions::open == 0`이어서 다른 IO 스레드 `available_bytes()`가 기다리지 않음. |
| §1.3 데이터 유실·보관 계약 | **`SegmentLog::room` 동기화 묶기 안전, Windows `delete-pending` 확인(RV-475).** `unsynced` + `free < free_needed()` 선행 동기화 및 `remove`/동기화 실패 시 목록 제거·`poisoned`·선행 오류 보존 계약 일치. 단 Windows에서는 `DeleteFileW`가 `delete-pending`으로 남아 즉시 이름 제거 계약·단위 시험 3건과 충돌. |
| §1.4 시험의 힘·CI 안정성 | **Windows 실패(RV-475)·sleep 경주(RV-477, RV-478)·Linux 한정(RV-483).** `deleter.rs` 3개 단위 시험 Windows 실패 위험, `tc_013_affinity.rs` 50 ms sleep, `deleter.rs` 20 ms sleep(false green), `logger/tests.rs` `n < 40` 경주·자식 프로세스 kill 가드 부재 확인. |
| §1.5 숫자와 문구 | **핵심 결과 일치, 스크립트·비교 기준·조건 보완(RV-480~482, RV-484~486).** EV-185~187 원자료 핵심 수치(거절 `280·268 → 0·0`, `required_bytes +262,144 B`, `CLOSE 39.2~44.5 ms`) 일치, 위생(개인정보·홈 경로) 0건. 단 `sum.py` `.json.gz` 미지원, `EV-185` 2회차 `completion_capacity: 1` 누락, `s4 report.md` `fsync_file` 단독 vs `finish_write+fsync_file` 비교 오류, README·R23·CHANGELOG·K15 조건 축약 보완 필요. |

## 2. 파일 변경표

| 구분 | 파일 | 내용 |
|---|---|---|
| 생성 | 이 리뷰 문서 | REV-119 독립 리뷰 판정 및 동시성·크로스 플랫폼·시험·원자료 감사 근거 |
| 수정 | [project_state.md](../../06_evolution/project_state.md) | 미처리 리뷰 및 코드리뷰 현황에 REV-119 Open 등록(세션 `98cdd0cb`) |
| 검토 | [deleter.rs](../../../crates/dot-logger/src/logger/deleter.rs), [host.rs](../../../crates/dot-logger/src/logger/host.rs), [budget.rs](../../../crates/dot-logger/src/logger/budget.rs), [health.rs](../../../crates/dot-logger/src/logger/health.rs), [mod.rs](../../../crates/dot-logger/src/logger/mod.rs), [catalog.rs](../../../crates/dot-logger/src/storage/catalog.rs), [retention.rs](../../../crates/dot-logger/src/storage/retention.rs) | `5dec6c3f` 제거자 모듈·예산·보관 동기화 묶기 및 단위·통합 시험 |
| 검토 | [logger/tests.rs](../../../crates/dot-logger/src/logger/tests.rs), [tc_005_retention.rs](../../../crates/dot-logger/tests/tc_005_retention.rs), [tc_013_affinity.rs](../../../crates/dot-logger/tests/tc_013_affinity.rs), [tc_015_golden.rs](../../../crates/dot-logger/tests/tc_015_golden.rs), [tc_015_network_output.rs](../../../crates/dot-logger/tests/tc_015_network_output.rs) | S4 시험 1~8번, 골든 14줄 산식, 크로스 플랫폼 안정성 |
| 검토 | [task060-rotation-2026-12-24/](../perf_runs/task060-rotation-2026-12-24/), [task060-s4-design-2026-12-24/](../perf_runs/task060-s4-design-2026-12-24/), [task060-s4-2026-12-24/](../perf_runs/task060-s4-2026-12-24/), [README.md](../../../README.md), [CHANGELOG.md](../../../CHANGELOG.md), [release_note.md](../../07_delivery/release_note.md), [TASK-060.md](../../04_implementation/tasks/TASK-060.md), [interface_contract.md](../../03_design_artifacts/interface_contract.md), [ADR-012](../../03_design_artifacts/adrs/ADR-012_facade_owned_writer_handles.md), [verification_evidence.md](../verification_evidence.md) | EV-185~187 원자료 전수 대조, `sum.py` 실행, 공개·설계 문서 정확성 |

## 3. 클래스(타입) 변경표

공개 API 시그니처 변경 없음(신규 타입은 모두 `pub(crate)` 이하).

| 소속 파일 | 타입·함수 | 변경 내용 |
|---|---|---|
| [deleter.rs](../../../crates/dot-logger/src/logger/deleter.rs) | `Deletions`, `Work`, `Unnamed`, `Mark`, `Deleter`, `OutputStore<F>`, `DeletionThread<'scope>`, `TestHooks` (신규) | `ring` 출력의 파일 이름 제거(호출 스레드)와 핸들 닫기(`dot-logger-del`) 분리, 출력당 최대 1개 대기, 여유 부족 시 대기 후 재조회, `thread::scope` 정지 가드 |
| [host.rs](../../../crates/dot-logger/src/logger/host.rs) | `Log` 별칭, `open_logs`, `run`, `FAIL_IO_START`(test) | `SegmentLog<OutputStore<Probe>>` 연결, `ring` 출력 시 `DeletionThread::spawn` 및 IO 종료 후 `poll_stopped` 대기 |
| [budget.rs](../../../crates/dot-logger/src/logger/budget.rs) | `DELETION_STACK_BYTES`, `derive`, `Budget::sync_every`·`worker_cpus`·`Retention::ring` doc | `ring` 출력 존재 시 worker·required 예산에 `256 KiB` 1회 가산(`threads` 수 미포함) |
| [health.rs](../../../crates/dot-logger/src/logger/health.rs) | `Shared::deletion`(test), `inject == 4`(test) | 삭제 닫기 대기·IO 시작 실패 주입 테스트 훅 추가 |
| [catalog.rs](../../../crates/dot-logger/src/storage/catalog.rs) | `RetentionConfig::deletes`, `RetentionConfig::free_needed` | 삭제 가능 모드 및 다음 세그먼트 필요 여유 공간 헬퍼 추가 |
| [retention.rs](../../../crates/dot-logger/src/storage/retention.rs) | `FileStore::closed_path`·`at`(test), `SegmentLog::room`·`make_room` | 다중 삭제 시 디렉터리 동기화 1회 묶기, 여유 부족 시 선행 동기화 후 재조회 |

## 4. 리뷰 포인트

| ID | 중요도 | 위치·계약 | 문제 | 처리 제안 | 처리담당 판정 | 상태 |
|---|---|---|---|---|---|---|
| RV-475 | **P1** | [deleter.rs:93-111, 355, 359, 386, 407](../../../crates/dot-logger/src/logger/deleter.rs#L93-L111), [budget.rs:403-405](../../../crates/dot-logger/src/logger/budget.rs#L403-L405) | Rust `std::sys::fs::windows::unlink`는 `DeleteFileW`를 먼저 호출하고 `ERROR_ACCESS_DENIED` 때만 `FILE_DISPOSITION_FLAG_POSIX_SEMANTICS`로 폴백한다. `File::open`은 `FILE_SHARE_DELETE`를 허용하므로 `DeleteFileW`가 성공해 파일이 `delete-pending` 상태로 남아, 핸들이 닫히기 전까지 디렉터리 엔트리가 보이고 재열기/재삭제 시 `PermissionDenied`가 난다. 이로 인해 Windows CI에서 단위 시험 3건(`:355, :359, :386, :407`)이 실패할 위험이 높고 "이름이 즉시 사라진다" 계약과 어긋난다 | Windows에서 ① NTFS POSIX delete disposition을 직접 쓰거나, ② `unsafe`/WinAPI 없이 간다면 Windows에서의 delete-pending(또는 동기 삭제 폴백) 동작을 계약·rustdoc·CHANGELOG에 명시하고 단위 시험 단언을 `#[cfg(windows)]`로 분기한 뒤 브랜치 Windows CI로 확인한다 | 부분 수용 — 조치 | Resolved (Windows CI 전제) |
| RV-476 | P2 | [deleter.rs:30, 93-128, 173-189](../../../crates/dot-logger/src/logger/deleter.rs#L173-L189) | `Budget::io_threads(2)` 이상 다중 IO 스레드 환경에서 출력 A가 ① `available_bytes()`의 `own.map(drop)`(~40 ms), ② `closing == true`·`File::open` 실패 동기 폴백 `remove_file`(~40 ms), ③ 여러 파일 삭제 시 작은 핸들 덮어쓰기 닫기 중일 때 `Deletions::open == 0`이다. 같은 디스크의 다른 IO 스레드 출력 B가 `available_bytes()`를 부르면 기다리지 않고 부족한 값을 받아 과잉 삭제 또는 조기 `Capacity`를 낸다 | `unnamed` 보유·로컬 닫기·동기 폴백 삭제 구간에도 `Deletions::open` 카운트 가드를 붙여 다른 IO 스레드가 기다리게 한다(`available_bytes()`에서 자기 `own`을 `wait_closed()` 전에 먼저 drop하므로 순환 대기 없음) | 수용 — 조치 | Resolved |
| RV-477 | P2 | [tc_013_affinity.rs:106-112](../../../crates/dot-logger/tests/tc_013_affinity.rs#L106-L112), [tc_015_network_output.rs:533](../../../crates/dot-logger/tests/tc_015_network_output.rs#L533) | ① `TASK-060.md:237` 시험 7번 중 **네트워크 전용 로거의 실행 중 `dot-logger-del` 스레드 부재** 검증이 누락(예산만 확인). ② `tc_013_affinity.rs:106`의 `continuous` 스레드 확인이 고정 `sleep(50ms)`에 의존해 느린 CI에서 이름 설정 전 조회 시 false green 또는 `dot-logger-io` 미등장으로 흔들릴 수 있다 | `dot-logger-host`·`dot-logger-io` 등장까지 폴링한 뒤 `dot-logger-del` 부재를 단언하고, 네트워크 전용 로거 기동 후 `dot-logger-del` 부재 시험을 추가한다 | 수용 — 조치 | Resolved |
| RV-478 | P2 | [deleter.rs:418-441, 683-704](../../../crates/dot-logger/src/logger/deleter.rs#L418-L441), [logger/tests.rs:2408, 2438, 2507, 2520-2544](../../../crates/dot-logger/src/logger/tests.rs#L2408) | ① `deleter.rs:436, 697`의 고정 `sleep(20ms)` 해제 예약은 느린 CI에서 진입 전 20 ms 경과 시 대기 경로 없이 통과(false green)하며 `:418`은 재조회 `probes == 3`을 미단언. ② `logger/tests.rs:2408, 2438, 2507`은 `dot-logger-del`이 `held`를 켜기 전까지 `log_frames`가 1 MiB씩 계속 써 `n < 40`에 먼저 닿아 가짜 실패 가능. ③ `:2520-2544` 자식 프로세스 시험에 부모 패닉 시 kill Drop 가드가 없음 | ① `probe` 첫 부족 반환 신호(`AtomicBool`/채널)로 해제를 동기화하고 `probes == 3` 단언 추가, ② 3번째 세그먼트 기록 뒤 `held`를 `BOUND` 안에서 폴링 대기, ③ 자식 kill Drop 가드 추가 | 수용 — 조치 | Resolved |
| RV-479 | P2 | [budget.rs:50-52](../../../crates/dot-logger/src/logger/budget.rs#L50-L52), [TASK-060.md:251](../../04_implementation/tasks/TASK-060.md#L251) | `TASK-060.md:251`이 약속한 `WriterQuota` rustdoc의 긴 `sync_every`·슬롯 산정 안내가 누락되었다(`Budget::sync_every`만 갱신되어 링크 도착점에 설명 없음) | `WriterQuota` rustdoc에 `sync_every`가 길수록 파일 동기화 멈춤이 길어져 슬롯이 더 필요함을 적고 `[Budget::sync_every]`로 연결한다 | 수용 — 조치 | Resolved |
| RV-480 | P2 | [task060-s4-2026-12-24/sum.py:1, 3, 22](../perf_runs/task060-s4-2026-12-24/sum.py#L1-L22), [report.md:30](../perf_runs/task060-s4-2026-12-24/report.md#L30) | 저장된 원자료는 `run*.json.gz`뿐인데 `sum.py:3`이 `open()`만 사용해 그대로 실행하면 `UnicodeDecodeError`로 실패(직접 재현 확인). `:22`의 `[:260]`/`[:300]` 문자열 절단도 거절 사유가 늘면 끝을 자른다 | `.gz` 입력 시 `gzip.open(..., "rt")`를 지원하고 `[:260]`/`[:300]` 절단을 제거하며 `report.md:30`에 실행 예를 적는다 | 수용 — 조치 | Resolved |
| RV-481 | P2 | [task060-rotation-2026-12-24/report.md:15](../perf_runs/task060-rotation-2026-12-24/report.md#L15), [task060-s4-2026-12-24/report.md:22](../perf_runs/task060-s4-2026-12-24/report.md#L22), [TASK-060.md:240](../../04_implementation/tasks/TASK-060.md#L240) | ① `rotation report.md:15`는 2회차 외떨어진 1건(`30.3 s`)을 「원인은 모른다」고만 적었으나 `run2.json.gz`는 `{"capacity": 267, "completion_capacity": 1, "total": 268}`로 분류돼 있고 교체 7묶음 합이 `267`건이다. ② `s4 report.md:22`는 고친 뒤 `fsync_file` 단독(최대 `8.10 ms`)을 고치기 전 `finish_write + fsync_file` 합산(최대 `3.34 ms`)과 비교했다(동일 항목 비교: `fsync_file` `2.70 → 8.10 ms`, 삭제 없음 `8.19 ms`; 합산 `3.34 → 9.07 ms`, 삭제 없음 `9.02 ms`) | ① 2회차 `capacity` 267건과 외떨어진 `completion_capacity: 1`(발생 원인 미확인)을 구분 기재, ② `s4 report.md:22`를 동일 지표끼리 비교하도록 정정한다 | 수용 — 조치 | Resolved |
| RV-482 | P2 | [README.md:318, 325, 334-338](../../../README.md#L318-L338), [release_note.md:72](../../07_delivery/release_note.md#L72) (R23) | ① `release_note.md:72` R23이 조건(Linux/ext4, 64 KiB 100 MB/s, `sync_every` 100 ms, 38 s×2)과 긴 `sync_every` 잔존 거절(K15)을 생략해 넓게 읽힌다. ② `README.md:318`은 `except 64 KiB with a file output`을 60 s에만 걸고 `started on an idle CPU`에는 예외를 두지 않았으나 S4 시작 부하는 `13.4`였고, 각주 3에도 Linux/ext4 및 여유 공간 처리 수정 전 바이너리 단서가 빠졌다 | R23에 측정 조건과 K15 참조를 보강하고, `README.md` 각주 3에 Linux/ext4, 시작 부하(`load 13.4`), 여유 공간 처리 수정 전 측정을 짧게 명시한다 | 수용 — 조치 | Resolved |
| RV-483 | P3 | [deleter.rs:440, 530-541, 550, 646, 658](../../../crates/dot-logger/src/logger/deleter.rs#L550), [retention.rs:487-493](../../../crates/dot-logger/src/storage/retention.rs#L487-L493) | ① 통합 디스크 가득 참 시험 2건(`with_full_disk`)이 `/proc/self/fd` 의존으로 Linux 한정. ② `deleter.rs:440` early return 회귀 시 hang(타임아웃 없음), `:530-541` `continuous` 시험은 `wait_closed()` sleep 경로 미통과, `retention.rs:487-493` `remove` 실패 + `sync_directory` 연쇄 실패 시 선행 오류 보존 분기 미시험 | `retention.rs:487-493` 연쇄 실패 단위 시험 1건 보강 및 비-Linux 통합 시험 경계 기록을 권장한다 | 수용 — 조치 | Resolved |
| RV-484 | P3 | [CHANGELOG.md:332-334, 412-414](../../../CHANGELOG.md#L332-L334), [release_note.md:102](../../07_delivery/release_note.md#L102), [s4-design/report.md:5, 15](../perf_runs/task060-s4-design-2026-12-24/report.md#L5), [budget.rs:202](../../../crates/dot-logger/src/logger/budget.rs#L202) | ① `CHANGELOG.md:333` `3 to 10 ms`(실측 `2.99~10.14 ms` 상단 축소) 및 `sync_every` 100 ms·`syncprobe` `9 s·삭제 없음` 조건 생략(K15도 동일). ② `s4-design report.md:5` 이름 지우기 `0.02 ~ 0.04 ms`(thread 2회차 실측 `0.01 ms`, 단독 기준 미명시)·`:15` `dirsync` 생략. ③ `budget.rs:202` `65 to 85 ms`(실측 p50 `64.1~67.4`, max `77.1~85.3`, 보고서는 `64 ~ 85 ms`) | 상단 반올림(`3 to 10.1 ms`), 구간(`64 to 85 ms`, `0.01 ~ 0.04 ms` 또는 단독 기준), 짧은 조건(`sync_every 100 ms`, `9 s·삭제 없음`)을 원자료에 맞춘다 | 수용 — 조치 | Resolved |
| RV-485 | P3 | [task060-s4-2026-12-24/report.md:9, 25](../perf_runs/task060-s4-2026-12-24/report.md#L9) | EV-185와 달리 S4 재측정의 계측 패치·기준 커밋/바이너리 해시가 없고, 본문 시작 1분 부하 평균 `13.4`도 원자료에 저장돼 있지 않다 | 보고서 「미확인」에 계측 패치·바이너리 해시 미보관 및 부하 평균 `13.4` 수기 기록 경계를 한 줄 명시한다 | 수용 — 조치 | Resolved |
| RV-486 | P3 | [TASK-060.md:10, 36](../../04_implementation/tasks/TASK-060.md#L10) | 상단 `다음 액션`(`:10` 「S4 재측정·독립 리뷰」)과 `작업 단계` S4 행(`:36` 「설계 승인, 구현·시험」)이 이미 완료된 구현·재측정(`:256`, EV-187)과 어긋난다 | 상단 요약 행을 `REV-119 리뷰 중(구현·재측정 완료, EV-187)`으로 동기화한다 | 수용 — 조치 | Resolved |
| RV-487 | P2 | [host.rs:1245-1256, 1632-1642](../../../crates/dot-logger/src/logger/host.rs#L1632-L1642), [deleter.rs:91-97, 134](../../../crates/dot-logger/src/logger/deleter.rs#L134) | **1차 재확인 신규:** `RV-476` 수정으로 `Deleter.unnamed`가 `Open` 가드를 보관한다. `make_room` 중 `remove` 뒤 `sync_directory` 전에 패닉(unwind)이 나면 `io_main`의 `catch_unwind`가 감싼 `&mut Log`(scope 바깥 소유) 안에 `Deleter.unnamed`가 남아 `drain_failed`도 비우지 않으므로 `Deletions::open >= 1`이 영구 고정된다. `io_threads >= 2`에서 다른 IO 스레드가 `wait_closed()`에 진입하면 종료 플래그 없이 무한 대기해 `thread::scope`·`host`까지 영구 데드락된다 | 공개 `SegmentStore`를 건드리지 않고 `OutputStore::drop_unnamed(&mut self)`와 `SegmentLog::store_mut(&mut self)`(`pub(crate)`)를 추가해 `host.rs:1639`(`drain_failed` 시작부 `target.marks = None` 옆)에서 호출한다 | 수용 — 조치 | Resolved |
| RV-488 | P2 | [deleter.rs:449-452, 464, 470, 487-501](../../../crates/dot-logger/src/logger/deleter.rs#L449-L452) | **1차 재확인 신규:** 두 대기 단위 시험의 `probe` 클로저가 `free.load(Acquire)` **전에** `probes.fetch_add(1)`을 실행한다. 바쁜 CI에서 그 사이에 선점되면 보조 스레드가 `free.store(NEEDED)`와 `drop`을 먼저 마쳐 첫 조회가 `NEEDED`를 반환하므로 `:470`(`probes == 3`)이 `2 != 3`으로 간헐 실패하고, `:487` 시험은 `probes == 2` 단언도 빠져 `wait_closed()` 없이 false green으로 통과한다 | 두 `probe` 클로저를 `let value = free.load(Ordering::Acquire); probes.fetch_add(1, Ordering::AcqRel); Ok(value)` 순서로 고치고 `a_file_not_yet_handed_over_is_waited_for` 끝에 `assert_eq!(probes.load(Ordering::Acquire), 2, "read again");`을 추가한다 | 수용 — 조치 | Resolved |

### RV-475 — Windows `DeleteFileW` delete-pending에 따른 단위 시험 3건 실패 및 계약 불일치

**[리뷰어]**
- [deleter.rs:93-111](../../../crates/dot-logger/src/logger/deleter.rs#L93-L111)의 `Deleter::remove`는 `File::open(path)`(Rust 기본 공유 모드 `FILE_SHARE_READ | FILE_SHARE_WRITE | FILE_SHARE_DELETE`)로 핸들을 쥔 채 `std::fs::remove_file(path)`를 호출한다.
- Rust 표준 라이브러리 `library/std/src/sys/fs/windows.rs`의 `pub fn unlink`는 먼저 `DeleteFileW(path)`를 호출하고, **`DeleteFileW`가 `ERROR_ACCESS_DENIED`로 실패할 때만**(예: read-only 파일) `SetFileInformationByHandle` + `FILE_DISPOSITION_FLAG_POSIX_SEMANTICS`로 폴백한다.
- `FILE_SHARE_DELETE`가 허용된 일반 파일에서는 `DeleteFileW`가 성공해 classic Windows `delete-pending` 상태가 되므로, `self.unnamed` 또는 `Unnamed._file`이 닫히기 전까지 디렉터리 엔트리가 `read_dir`에 남고 같은 경로 재열기·재삭제 시 `ERROR_ACCESS_DENIED`(`io::ErrorKind::PermissionDenied`)가 반환된다.
- 따라서 Windows CI(`windows-2025`, `#[cfg(all(test, any(unix, windows)))]`)에서 아래 3건이 실패할 위험이 높고, [budget.rs:403](../../../crates/dot-logger/src/logger/budget.rs#L403)의 `"A deleted file leaves the directory at once"` 서술과도 어긋난다:
  1. `the_name_goes_at_once_and_the_contents_after_the_sync` (`:355` `names(&temp) == 0`, `:359` `ErrorKind::NotFound`)
  2. `one_file_per_output_waits_and_outputs_are_independent` (`:386` `names(&a) == 1`)
  3. `the_largest_of_several_files_is_handed_over` (`:407` `names(&temp) == 0`)
- 참고: 본 리뷰는 Linux PC의 정적 근거 및 Rust stdlib 구현 대조이며 Windows 실측은 미실행.

**[처리담당]** 부분 수용. std가 `DeleteFileW`를 먼저 부르는 것은 확인했다. 그 결과 이름이 남는지는 윈도우 버전에 달려 있다 — 공개 자료는 윈도우 10 1909(빌드 18363)부터 NTFS에서 `DeleteFileW`가 바로 이름을 없앤다고 적고, 1803까지는 남는다고 적는다(Stack Overflow 60512798, 1809는 미확인). CI의 `windows-2025`는 그보다 새 버전이라 시험 3건은 통과할 것으로 본다. 그래서 시험은 분기하지 않고 엄격하게 두어 브랜치 CI가 판정하게 하고, 실패하면 그때 분기한다. 이름이 남는 환경(1909 전, NTFS 아님)은 모듈 문서·`Retention::ring` rustdoc·「S4 설계」 표에 적었다. 코드는 두 경우 모두 맞다(번호를 다시 쓰지 않는다). 크기는 이름을 지우기 전에 읽게 바꿨다. **윈도우 실측(브랜치 CI `51578010868`, `windows-2025`): 시험 3건을 포함해 제거자 시험이 6개 작업 모두 통과 — 이름이 바로 사라진다.** 1909 전의 윈도우는 시험하지 않았다.

### RV-476 — 다중 IO 스레드(`io_threads >= 2`) 로컬 닫기 구간의 `Deletions::open` 누락 경합

**[리뷰어]**
- `Budget::io_threads(2)` 이상으로 출력 A(`ring`)와 출력 B(같은 디스크의 `continuous` 또는 `ring`)가 서로 다른 IO 스레드에서 돌고 여유 공간이 `free_needed` 아래일 때:
  1. 출력 A가 `make_room` 중 `Deleter::remove` → 다음 반복 `OutputStore::available_bytes()`(`deleter.rs:180-181`)에서 `own.map(drop)`으로 256 MiB 파일을 로컬 닫기(~40 ms)하는 동안 아직 `hand_over()` 전이므로 `deletions.open == 0`이다.
  2. 출력 A가 `closing == true` 또는 `File::open` 실패로 동기 폴백 `remove_file`(~40 ms)하거나, 여러 파일 삭제 중 더 작은 열린 핸들을 덮어써 닫는 동안에도 `deletions.open == 0`이다.
- 이 구간에 IO 스레드 2의 출력 B가 `available_bytes()`를 부르면 `any_open() == false`, `wait_closed() == false`로 기다리지 않고 부족한 `free`를 받아 안 지워도 될 파일을 더 지우거나 `Capacity`를 낸다. 기본 `io_threads = 1`에서는 순차 실행이라 발생하지 않는다.
- 제안: `unnamed` 보관·로컬 닫기·동기 폴백 삭제 구간에도 `Deletions::open` 카운트 가드를 붙여 두되 `available_bytes()`에서 자기 `own`을 `wait_closed()` 전에 먼저 drop하면 순환 대기 없이 해결된다.

**[처리담당]** 수용. 실패 시험 `a_file_not_yet_handed_over_is_waited_for`로 재현한 뒤 고쳤다. 삭제 하나를 이름을 지우기 전부터 닫을 때까지 센다(`Open`). 넘기기 전, 그 자리에서 닫기, 그 자리에서 삭제가 모두 들어간다. 자기 파일은 기다리기 전에 닫으므로 서로 기다리지 않는다(순서를 바꾸면 시험이 멈춘다).

### RV-477 — 시험 7번 네트워크 전용 스레드 부재 검증 누락 및 `tc_013_affinity.rs` 고정 sleep

**[리뷰어]**
- `TASK-060.md:237` 시험 7번은 `continuous`·네트워크 전용 모두 스레드와 예산이 그대로임을 요구하나, 네트워크 전용은 [tc_015_network_output.rs:533](../../../crates/dot-logger/tests/tc_015_network_output.rs#L533)에서 예산만 검증하고 실행 중 `dot-logger-del` 부재는 확인하지 않는다.
- [tc_013_affinity.rs:106-112](../../../crates/dot-logger/tests/tc_013_affinity.rs#L106-L112)는 위 `ring` 블록(`:78-89`)과 달리 `continuous`에서 고정 `sleep(50ms)`만 써서 느린 CI에서 이름 설정 전 조회 시 false green 또는 `dot-logger-io` 미등장으로 실패할 수 있다.

**[처리담당]** 수용. ① 네트워크 전용 로거의 스레드 목록 확인을 `tc_013_affinity`에 추가했다. ② 고정 sleep을 없애고 스레드 이름 목록이 정확히 일치할 때까지 기다린다. 이름을 아직 안 바꾼 스레드는 부모 이름(`dot-logger-host`)으로 보여 목록이 어긋나므로 잘못 통과하지 않는다.

### RV-478 — `deleter.rs` 20 ms sleep race 및 `logger/tests.rs` `n < 40`·자식 kill 가드

**[리뷰어]**
- [deleter.rs:436, 697](../../../crates/dot-logger/src/logger/deleter.rs#L436)은 20 ms sleep 뒤 `drop(open)` / `hold = false`를 실행해 느린 CI에서 `available_bytes()`/`append()` 진입 전 해제되면 대기 경로 없이 통과할 수 있고 `:418`은 `probes == 3` 단언이 없다.
- [logger/tests.rs:2408, 2438, 2507](../../../crates/dot-logger/src/logger/tests.rs#L2408)은 `dot-logger-del`이 스케줄링되어 `held`를 켜기 전까지 `log_frames`가 1 MiB씩 계속 써 `n == 40` 도달로 가짜 실패할 수 있다.
- [logger/tests.rs:2520-2544](../../../crates/dot-logger/src/logger/tests.rs#L2520-L2544)은 부모가 중간에 패닉할 때 자식을 즉시 죽이는 Drop 가드가 없어 `BOUND`(30 s) 동안 고아 프로세스가 남을 수 있다.

**[처리담당]** 수용. ① 20 ms sleep 두 곳을 「부족하다는 답이 나간 뒤 해제」로 바꾸고 다시 읽은 횟수(3)를 단언한다. ② 24건을 쓴 뒤 `held`를 `BOUND` 안에서 기다린다. ③ 자식 프로세스에 kill Drop 가드를 뒀다.

### RV-479 — `WriterQuota` rustdoc 누락

**[리뷰어]** [TASK-060.md:251](../../04_implementation/tasks/TASK-060.md#L251)이 `Budget::sync_every`·`WriterQuota` 문서와 K15에 긴 동기화 간격과 슬롯 관계를 적기로 했으나 [budget.rs:50-52](../../../crates/dot-logger/src/logger/budget.rs#L50-L52)의 `WriterQuota` rustdoc은 갱신되지 않았다.

**[처리담당]** 수용. `WriterQuota` rustdoc에 슬롯이 가장 긴 멈춤을 버텨야 하고 `sync_every`가 길수록 더 필요하다고 적고 연결했다.

### RV-480 — `sum.py`의 `.json.gz` 미지원 및 문자열 절단

**[리뷰어]** `python3 .cowork/05_verification/perf_runs/task060-s4-2026-12-24/sum.py .../run1.json.gz .../run1-steps.txt` 직접 실행 시 `sum.py:3`에서 `UnicodeDecodeError`로 실패(exit 1)함을 재현했다. `:22`의 `[:260]`/`[:300]` 절단도 거절 사유가 여럿일 때 출력을 자른다.

**[처리담당]** 수용. `sum.py`가 `.gz`를 읽고 출력을 자르지 않는다. 보고서에 실행 예를 적었다.

### RV-481 — `EV-185` `completion_capacity: 1` 누락 및 `s4 report.md` `fsync_file` 비교 기준 불일치

**[리뷰어]** 원자료 직접 대조 결과:
1. `task060-rotation-2026-12-24/run2.json.gz` `rt.by_class[0].refused`는 `{"capacity": 267, "completion_capacity": 1, "total": 268}`이며 교체 7묶음 합이 `41+39+42+31+42+31+41 = 267`건이다.
2. `steps.txt` 전수 파싱 결과:
   - EV-185 삭제 있음(14회): `fsync_file` 최대 `2.702 ms`, `finish_write + fsync_file` 최대 `3.341 ms`.
   - S4 삭제 있음(14회): `fsync_file` 최대 `8.103 ms`, `finish_write + fsync_file` 최대 `9.065 ms`.
   - S4 삭제 없음(14회): `fsync_file` 최대 `8.190 ms`, `finish_write + fsync_file` 최대 `9.021 ms`.
   - [s4 report.md:22](../perf_runs/task060-s4-2026-12-24/report.md#L22)가 `8.1 ms`(`fsync_file`)와 `3.3 ms`(`finish_write + fsync_file`)를 섞어 비교했다.

**[처리담당]** 수용. ① `capacity` 267건과 `completion_capacity` 1건을 구분해 적었다(원인은 미확인). ② 같은 항목(`fsync_file`)끼리 비교해 2.7 → 8.1 ms로 고쳤다.

### RV-482 — `README.md`·`release_note.md` R23의 조건 축약 및 도입문 예외 불일치

**[리뷰어]**
- [release_note.md:72](../../07_delivery/release_note.md#L72)(R23)에 Linux/ext4, 64 KiB 100 MB/s, `sync_every` 100 ms, 38 s×2 및 긴 `sync_every` 잔존 거절(K15) 참조가 없다.
- [README.md:318](../../../README.md#L318) 도입문은 `started on an idle CPU`에 64 KiB 파일 예외가 없으나 S4 시작 부하는 `13.4`였고, 각주 3(`:334-338`)에도 Linux/ext4 및 여유 공간 처리 수정 전 바이너리 단서가 빠졌다.

**[처리담당]** 수용. R23에 조건과 K15 참조를, README 각주 3에 ext4와 시작할 때 PC가 쉬지 않던 것을 적고 도입문 예외를 각주로 연결했다. 여유 공간 처리 수정 전의 실행 파일이라는 점은 보고서 「미확인」에 두었다 — 최종 코드로 60 s를 다시 재면(Human 확인 대기) README 값을 바꾼다.

### RV-483 — 비-Linux 통합 시험 경계 및 보조 분기 미시험

**[리뷰어]** `with_full_disk` 통합 시험 2건(`deleter.rs:550`)의 Linux 한정, `:440` early return 타임아웃 부재, `:530-541` `continuous`의 실제 `wait_closed()` 경로 미통과, [retention.rs:487-493](../../../crates/dot-logger/src/storage/retention.rs#L487-L493) `remove`+`sync_directory` 연쇄 실패 시 선행 오류 보존 분기 미시험을 기록한다.

**[처리담당]** 수용. 삭제 실패와 동기화 실패가 이어질 때의 시험을 추가했다(`a_failed_deletion_keeps_its_error_over_the_failed_sync`). 닫힌 뒤에 끝을 알리는 순서의 시험(`the_count_drops_only_after_the_close`, unix)도 더했다. 이 시험은 다른 시험이 열린 파일을 잠깐 붙잡으면 실패했다 — 자식 프로세스가 프로그램을 시작하기 전의 사본과, `/proc/self/fd`를 읽는 시험(처음에는 놓쳤고 1차 재확인 뒤 찾았다). 제품의 순서는 맞다. 세 시험을 잠금 하나로 떼어 놓았고, 실패하던 조합 300번과 전체 묶음 32번(4개씩 겹쳐)이 모두 통과했다. 디스크가 찬 통합 시험 2건이 Linux 한정(`/proc/self/fd`)인 것은 그대로다. 다른 OS는 같은 규칙의 단위 시험이 돈다.

### RV-484 — `CHANGELOG.md`·K15·`s4-design/report.md`·`budget.rs` 세부 범위/반올림 오차

**[리뷰어]** `CHANGELOG.md:333` `3 to 10 ms`(실측 `2.99~10.14 ms`), `sync_every 100 ms`·`syncprobe` `9 s·삭제 없음` 생략(K15 동일), `s4-design report.md:5` `0.02 ~ 0.04 ms`(thread 2회차 `0.01 ms`), `budget.rs:202` `65 to 85 ms`(실측 p50 `64.1~67.4`, max `77.1~85.3`, 보고서 `64 ~ 85 ms`)를 원자료에 맞게 정정한다.

**[처리담당]** 수용. CHANGELOG `3.0 to 10.1 ms`·조건(100 ms, 9 s, 삭제 없음), K15 조건, 설계 보고서 `0.01 ~ 0.04 ms`, `budget.rs` `64 to 85 ms`로 고쳤다.

### RV-485 — S4 재측정 바이너리 출처·부하 `13.4` 원자료 미수록

**[리뷰어]** [task060-s4-2026-12-24/report.md:9, 25](../perf_runs/task060-s4-2026-12-24/report.md#L9)에 계측 패치·기준 커밋/바이너리 해시가 없고 시작 부하 평균 `13.4`도 원자료에 없으므로 「미확인」에 경계를 명시한다.

**[처리담당]** 수용. 측정한 소스와 `5dec6c3f`의 차이 `measured-vs-5dec6c3f.patch`와 실행 파일 해시를 남기고, 부하 13.4가 원자료에 없음을 적었다.

### RV-486 — `TASK-060.md` 상단 요약 행 미동기화

**[리뷰어]** [TASK-060.md:10, 36](../../04_implementation/tasks/TASK-060.md#L10)을 구현·재측정 완료(`EV-187`)·`REV-119` 리뷰 중 상태로 맞춘다.

**[처리담당]** 수용. 상단 두 행을 고쳤다.

### RV-487 — `io_main` 패닉 복구(`catch_unwind`) 시 `Deleter.unnamed` 잔류로 인한 다중 IO 스레드 영구 데드락

**[리뷰어]** (`a89d2663` 1차 재확인 신규)
- `RV-476` 수정으로 `Deleter::remove`는 이름 제거 전부터 `Open`(`Deletions::open` +1)을 획득해 `Deleter.unnamed: Option<Unnamed>`에 보관한다([deleter.rs:114, 134](../../../crates/dot-logger/src/logger/deleter.rs#L114)).
- `io_threads >= 2` 환경에서 IO 스레드 1이 `SegmentLog::make_room` 도중 `remove()` 후 `sync_directory()`(`hand_over()`) 전에 패닉(unwind)하면, [host.rs:1245-1256](../../../crates/dot-logger/src/logger/host.rs#L1245-L1256)의 `io_main`이 `catch_unwind`로 패닉을 잡고 `drain_failed`([host.rs:1632-1642](../../../crates/dot-logger/src/logger/host.rs#L1632-L1642))로 전환한다.
- 이때 `IoTarget.log`는 `thread::scope` 바깥(`host.rs:483`)에 소유된 `logs`의 `&mut Log` 참조이므로 drop되지 않으며, `drain_failed`는 `target.marks = None`만 정리하고 `Deleter.unnamed`를 비우지 않는다. 그 결과 `Deletions::open >= 1`이 영구 고정되어, 같은 로거의 IO 스레드 2가 `available_bytes()` → `wait_closed()`([deleter.rs:91-97](../../../crates/dot-logger/src/logger/deleter.rs#L91-L97))에 진입하면 종료 플래그 없이 무한 대기하고 `thread::scope`와 `dot-logger-host`까지 영구 데드락되어 `host.rs:1249-1251` 패닉 격리 계약이 깨진다.
- 제안: `OutputStore::drop_unnamed(&mut self)`와 `SegmentLog::store_mut(&mut self)`(`pub(crate)`)를 추가해 `host.rs:1639`(`drain_failed` 시작부 `target.marks = None` 옆)에서 호출한다.

**[처리담당]** 수용. 실패 시험 `panic_drain_closes_the_file_of_an_interrupted_deletion`으로 재현한 뒤 고쳤다. `drain_failed`가 시작할 때 `OutputStore::abandon_deletion`으로 중단된 삭제의 파일을 닫는다(`SegmentLog::store_mut`, 둘 다 `pub(crate)`).

### RV-488 — `deleter.rs` 대기 단위 시험 2건의 `probes.fetch_add` 선행 경주 및 재조회 횟수 미단언

**[리뷰어]** (`a89d2663` 1차 재확인 신규)
- [deleter.rs:449-452](../../../crates/dot-logger/src/logger/deleter.rs#L449-L452)(`a_full_disk_waits_for_the_files_of_every_output`)와 [deleter.rs:487-490](../../../crates/dot-logger/src/logger/deleter.rs#L487-L490)(`a_file_not_yet_handed_over_is_waited_for`)의 `probe` 클로저가 `free.load(Ordering::Acquire)` **보다 먼저** `probes.fetch_add(1, Ordering::AcqRel)`을 실행한다(같은 파일 `:713-715`와 반대).
- 바쁜 CI에서 `fetch_add` 직후·`free.load` 직전에 메인 스레드가 선점되면 보조 스레드가 즉시 `free.store(NEEDED)`와 `drop`을 실행해 첫 조회에서 이미 `NEEDED`를 반환하므로, `:470`의 `assert_eq!(probes, 3)`이 `2 != 3`으로 간헐 실패(flaky)하고, `:487` 시험은 `probes == 2` 단언도 빠져 `wait_closed()`를 거치지 않고 false green으로 통과한다.
- 제안: 두 클로저 모두 `free.load`를 먼저 읽은 뒤 `probes.fetch_add(1)`을 호출하고, `a_file_not_yet_handed_over_is_waited_for` 말미에 `assert_eq!(probes.load(Ordering::Acquire), 2, "read again");`을 추가한다.

**[처리담당]** 수용. 두 probe가 값을 먼저 읽고 센다. `a_file_not_yet_handed_over_is_waited_for`에 다시 읽은 횟수(2) 단언을 더했다.

## 5. 독립 검증 근거 및 미실행 경계

- **실행·통과한 검증 (`32ea56fe`, Linux `7.0.0-44-realtime`, 2026-12-24 19:58~20:15 KST):**
  - `flock /tmp/dot-logger-measure.lock` 안에서 `cargo fmt --check` — exit 0.
  - `cargo clippy --all-targets --all-features -- -D warnings` — exit 0.
  - `cargo test --workspace --all-features` — **1,115 passed, 0 failed, 5 ignored** (1분 42초, doc-tests 포함).
  - 정적·원자료 전수 대조: `deleter.rs`·`host.rs`·`budget.rs`·`retention.rs`·`catalog.rs` 동시성·수명·보관 계약 감사, `tc_015_golden.rs` 14줄 Python 산술 검산(오차 0 B), Rust `library/std/src/sys/fs/windows.rs` `pub fn unlink` 구현 대조(`DeleteFileW` 선행 호출 확인), `EV-185~187` 원자료(`run*.json.gz`, `*-steps.txt`, `rmcost-run1.txt`, `syncprobe-run1.txt`) Python 전수 대조, `sum.py` 실행 실패 재현, 위생 검사(개인정보·홈 경로 0건).
- **미실행(미확인) 검증:** Windows(`windows-2025`)·macOS(`macos-15`) 실제 빌드·시험(Apple 골든 실측, Windows `DeleteFileW` 및 강제 종료 시험 실측), Miri 실행, 64 KiB 성능 재측정(`/data/db` 미접근, 제품 코드 미수정).

## 6. 1차 재확인 (2026-12-24)

- **검토 범위:** `git diff a2036b9f..6e1a7780` (16개 파일 905줄 추가·141줄 삭제, 제품·시험 코드 `a89d2663`).
- **기존 지적 12건 확인:**
  - **RV-475 (부분 수용 — Windows CI 전제 Resolved):** Windows 10 1909+ NTFS에서 `DeleteFileW`가 내부적으로 POSIX delete를 사용한다는 공개 근거를 확인했고, 1909 전·비-NTFS 동작을 `deleter.rs` 모듈 문서·`Retention::ring` rustdoc·`TASK-060.md` 표에 명시했으며 파일 크기를 `remove_file` 전에 읽도록 변경함. 시험 3건은 분기 없이 두어 브랜치 `windows-2025` CI가 실측 판정(실패 시 수정 후 재요청).
  - **RV-476 (Resolved — 단 패닉 경로 신규 RV-487 분리):** `Open`/`Closing` 가드 분리로 이름 제거 전부터 닫힘까지 `Deletions::open`에 계수됨을 확인. 패닉이 없는 모든 정상·`Result` 오류 경로에서 `store.remove()`가 `retention.rs:568` 한 곳뿐이고 `available_bytes()`가 `wait_closed()` 전에 자기 `unnamed`를 먼저 drop하므로 다중 IO 스레드 순환 대기 없음과 `unnamed` 누수 없음을 전수 확인.
  - **RV-477~486 (10건 모두 Resolved):** `tc_013_affinity.rs` 네트워크 전용 스레드 목록 검증·정확 일치 폴링, `logger/tests.rs` `n == 24` 후 `held` 폴링·`Kill` Drop 가드, `WriterQuota` rustdoc, `sum.py` `.json.gz` 직접 실행(`run1`·`run2` 통과 확인)·절단 제거, `EV-185` `completion_capacity: 1` 구분 및 `s4 report.md` `fsync_file` 동일 기준 비교(`2.7 → 8.1 ms`), `README` 각주 3·R23·`CHANGELOG`·K15·`s4-design`·`budget.rs` 조건·수치 정정, `measured-vs-5dec6c3f.patch` 및 바이너리 해시(`2400a3694bd72f79`)·부하 `13.4` 수기 경계, `tc_005_retention` 연쇄 실패 시험·`the_count_drops_only_after_the_close`·`STARTING_A_PROCESS` 직렬화, `TASK-060.md` 상단 상태 동기화 모두 확인.
- **신규 지적 2건 (P2 2건):** `RV-487`(`io_main` `catch_unwind` → `drain_failed`에서 `Deleter.unnamed` 미정리 데드락), `RV-488`(`deleter.rs` 대기 단위 시험 2건 `probes.fetch_add` 선행 경주 및 `probes == 2` 미단언).
- **실행한 검증 (`6e1a7780`, 2026-12-24 20:25~20:36 KST):**
  - `flock /tmp/dot-logger-measure.lock` 안에서 `cargo fmt --check`, `cargo clippy --all-targets --all-features -- -D warnings`, `cargo test --workspace --all-features` — **1,118 passed, 0 failed, 5 ignored** (1분 28초).
  - `python3 .cowork/05_verification/perf_runs/task060-s4-2026-12-24/sum.py` `run1.json.gz`·`run2.json.gz` 직접 실행 통과.
- **미실행 검증:** Windows(`windows-2025`)·macOS(`macos-15`) 실측, Miri, 64 KiB 성능 재측정(`/data/db` 미접근).
- **1차 재확인 판정:** **Conditional** (잔여 0건, 신규 P1 0건 · P2 2건 · P3 0건 — `RV-487`, `RV-488`). 상태 `Open` 유지.

## 7. 2차 재확인 (2026-12-24)

- **검토 범위:** `git diff edc67954..d170d195` (제품·시험 코드 `b860798d`, 리뷰 문서 정정 `d170d195`).
- **항목별 확인:**
  - **RV-487 (`b860798d`):** [deleter.rs:184-188](../../../crates/dot-logger/src/logger/deleter.rs#L184-L188) `OutputStore::abandon_deletion(&mut self)` 및 [retention.rs:612-614](../../../crates/dot-logger/src/storage/retention.rs#L612-L614) `SegmentLog::store_mut(&mut self)`(`pub(crate)`) 추가, [host.rs:1635](../../../crates/dot-logger/src/logger/host.rs#L1635) `drain_failed` 시작 루프에서 `target.log.store_mut().abandon_deletion()` 호출로 중단된 삭제의 `unnamed`·`Open` 가드 즉시 해제 확인. 회귀 시험 `host::tests::panic_drain_closes_the_file_of_an_interrupted_deletion`(`host.rs:1882-1893`) 통과 확인 — **Resolved**.
  - **RV-488 (`b860798d`):** [deleter.rs:467-470, 506-510, 522](../../../crates/dot-logger/src/logger/deleter.rs#L467-L470) 두 대기 단위 시험의 `probe` 클로저가 `free.load(Acquire)` 뒤 `probes.fetch_add(1, AcqRel)` 순서로 실행되고 `a_file_not_yet_handed_over_is_waited_for` 말미에 `probes == 2` 단언이 추가됨을 확인 — **Resolved**.
  - **덧붙임 (`OPEN_FILES` 잠금):** [tests.rs:18](../../../crates/dot-logger/src/logger/tests.rs#L18) `OPEN_FILES`로 `the_count_drops_only_after_the_close`·`with_full_disk`(`/proc/self/fd` 읽기)·`a_process_killed_during_a_deletion_leaves_nothing_open` 세 시험을 단일 뮤텍스로 직렬화(중첩 잠금·poison 연쇄·Windows/macOS 미사용 경고 없음) 및 리뷰 문서 `RV-483` 처리담당 설명 정정 확인.
- **실행한 검증 (`d170d195`, 2026-12-24 20:41~20:44 KST):**
  - `flock /tmp/dot-logger-measure.lock` 안에서 `cargo fmt --check`, `cargo clippy --all-targets --all-features -- -D warnings`, `cargo test --workspace --all-features` — **1,119 passed, 0 failed, 5 ignored** (1분 21초).
- **미실행 검증:** Windows(`windows-2025`, `RV-475` 시험 3건 실측 포함)·macOS(`macos-15`, Apple 골든 실측 포함) CI, Miri, 64 KiB 성능 재측정(`/data/db` 미접근).
- **2차 재확인 판정:** **Pass** (신규·잔여 P1 0건, P2 0건, P3 0건). 상태를 `Resolved`로 전환.
