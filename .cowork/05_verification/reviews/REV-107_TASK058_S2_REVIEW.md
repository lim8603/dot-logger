# REV-107 — TASK-058 S2 기본 구성 확인 측정 독립 리뷰

| 항목 | 내용 |
|---|---|
| 일자 / 리뷰어 | 2026-12-20 / Antigravity (독립 리뷰 전용 세션 `abfe6932`, `orca_session_id:abfe6932-9c4d-46bb-9999-dc759c530188`) |
| 대상 | [요청서](REV-107_REQUEST.md), 브랜치 `task-058`의 `4564cce..00826fb` (`00826fbf`), [TASK-058](../../04_implementation/tasks/TASK-058.md) 「S2 결과」, 원자료 [task058-s2-2026-12-20](../perf_runs/task058-s2-2026-12-20/) (`net-10.5.json`·`net-11.json`·`file-net-7.json`·`file-net-7.5.json`) |
| 종합 판정 | 최초 **Pass** (P1 0건, P2 0건, P3 0건, 후속 의견 2건) |
| 상태 | **Closed** (2026-12-20) — 최초 Pass(신규·잔여 0건, 후속 의견 2건 `f8f6de7` 반영), 브랜치 CI `50564859169`(`d03ac85`) 19/19로 위임 수락 |

## 1. 요약정리

`TASK-058` S2 확인 측정 기록과 원자료 4건을 전수 대조한 결과, **조건·수치·보존식·원자료 위생·`/dev/shm` 정리 모두 요청서 기준을 충족**한다. 제품 코드·시험·스크립트·CI 변경은 없으며(`git diff 4564cce..00826fb` 문서 3개·JSON 4개, `+51 / -4`), Pass를 막는 지적(P1~P3)은 **0건**이다.

4개 JSON 모두 `server_limits.window_mib = null`·`server_limits.source = "derived from the writer quotas (default; values from the harness copy)"`·`ack_window_records = 128`·`subscription_records = 16452`·`subscription_bytes = 8388608`·`network_ring = { bytes: 8388608, records: 16452, source: "NetworkOutput default: one subscription window" }`로 기록되어 플래그 없는 새 기본값 실행이 확인된다. `net` 경계(10.5 무손실 / 11 손실 40건·Gap 26회)와 `file-net` 무손실 확인(k=7·7.5) 수치 및 보존식 3종도 4개 파일 전수 일치하며, "tmpfs·짧은 실행으로 기본 구성이 ②′와 같은 수준인지 확인하고 정밀 60 s 표는 TASK-053 S3로 미룸"이라는 판정 범위도 타당하다.

| 확인 항목(요청서 §1) | 독립 결과 |
|---|---|
| ① 조건 (플래그 없는 새 기본값) | 4개 JSON 공통: `profile = "h6"`, `seconds = 10`, `seed = 1`, `kernel = "7.0.0-44-realtime"`, `cpus = 16`, `ack_window_records = 128`, `server_limits.window_mib = null`, `subscription_records = 16452`, `subscription_bytes = 8388608` (8 MiB), `network_ring` 8 MiB / 16,452칸(기본값). 시각 `2026-12-20T00:35:32Z`~`00:36:03Z`(+10 s = 09:35:32~09:36:13 KST)도 [TASK-058](../../04_implementation/tasks/TASK-058.md#L51)과 일치. `file-net` 2건 `dir.kind = "tmpfs"`(`/dev/shm/task058-s2/...`). (하네스 단독 `.json` 출력이므로 sweep 래퍼용 `cmd` 키는 없으나 `window_mib = null`과 `source`·`ack_window_records`로 기본값 실행이 입증됨.) 이상 없음. |
| ② 수치·판정 적정성 | `net-10.5`: `lossless: true` (`gen = acc = unique = 526,050`, `ref = 0`, `losses = {}`). `net-11`: `lossless: false` (`gen = acc = 551,100`, `unique = 551,060`, `miss = 40`, `gap_events = 26`, `losses = {"gap": 40}`, `cut = 0`). `file-net-7`: `lossless: true` (`gen = acc = unique = complete = 350,700`, `file.is_success = true`, `files_late = false`). `file-net-7.5`: `lossless: true` (`gen = acc = unique = complete = 375,750`, `file.is_success = true`, `files_late = false`). 4건 모두 `finalized = reclaimed = true`, 보존식 3종 `true`. [TASK-058](../../04_implementation/tasks/TASK-058.md#L55-L62) 표·판정과 100% 일치. 이상 없음(해석 보강 메모 1건은 후속 의견). |
| ③ 원자료 위생 및 `/dev/shm` 정리 | 4개 파일 총 41,166 B (40.2 KiB: 9,087 / 9,479 / 11,364 / 11,236 B). 사용자명(`lim8603`)·홈 경로(`/home/`)·`/tmp/`·비밀/토큰·내부 IP 패턴 전수 스캔 0건. `ls -la /dev/shm`에서 `task058`/`dot-logger`/`rev` 잔존 디렉터리 0건 확인. 이상 없음. |

## 2. 파일 변경표

| 구분 | 파일 | 내용 |
|---|---|---|
| 생성 | 이 리뷰 문서 | REV-107 독립 판정 및 검증 근거 |
| 수정 | [project_state.md](../../06_evolution/project_state.md) | 미처리 리뷰 및 코드리뷰 현황에 REV-107 Resolved 등록(세션 `abfe6932`) |
| 검토 | [TASK-058.md](../../04_implementation/tasks/TASK-058.md) | 「S2 결과」 조건·비교표·판정 검토 |
| 검토 | [net-10.5.json](../perf_runs/task058-s2-2026-12-20/net-10.5.json), [net-11.json](../perf_runs/task058-s2-2026-12-20/net-11.json), [file-net-7.json](../perf_runs/task058-s2-2026-12-20/file-net-7.json), [file-net-7.5.json](../perf_runs/task058-s2-2026-12-20/file-net-7.5.json) | 4개 원자료 `conditions`·판정·계수·보존식·크기·위생 전수 대조 |
| 검토 | [REV-107_REQUEST.md](REV-107_REQUEST.md), [project_state.md](../../06_evolution/project_state.md) | 범위(`4564cce..00826fb`) 외 제품 코드·시험·스크립트·CI 변경 없음 확인 |

## 3. 클래스(타입) 변경표

제품 코드·공개 표면·타입 변경 없음 (`4564cce..00826fb`는 문서 3개와 측정 원자료 JSON 4개만 포함).

## 4. 리뷰 포인트

| ID | 중요도 | 위치·계약 | 문제 | 처리 제안 | 처리담당 판정 | 상태 |
|---|---|---|---|---|---|---|
| — | — | — | Pass를 막는 지적(P1~P3) 없음 | — | — | — |

### 후속 의견 (Pass를 막지 않음)

1. **`file-net k=7.5` 차이의 두 번째 요인([TASK-058.md:62](../../04_implementation/tasks/TASK-058.md#L62)):** 본문은 `file-net 7.5`가 ②′(60 s, `/data/db` SSD)와 달리 무손실 통과한 이유를 「10 s 창이 60 s보다 관대한 데서 오는 경계 ±1단계 잡음」으로만 설명한다. 이번 S2 `file-net`은 **`/data/db` SSD가 아니라 `tmpfs`(`/dev/shm`)**에서 실행되어 디스크 쓰기·sync 지연이 빠진 영향도 함께 작용한다. 다만 본 확인의 목적은 기본 구성 동작 검증이고 정밀 경계는 TASK-053 S3의 60 s `/data/db` 재측정에서 확정하므로 판정은 타당하며, 추후 문서를 손볼 때 `10 s·tmpfs` 두 요인을 함께 적어 두면 오해를 줄일 수 있다.
2. **파일 형식 표기 오기([TASK-058.md:53](../../04_implementation/tasks/TASK-058.md#L53)):** `JSONL conditions`로 적혀 있으나 실제 원자료 4개는 하네스 단독 출력 `.json` 파일이다(`JSON conditions`가 정확).

### 독립 실행 및 검증 경계

- **정적·스크립트·환경 확인(실행함):**
  - `git log --oneline 4564cce..task-058` → `00826fbf` 1건, `git diff --stat 4564cce..task-058` → 문서 3·JSON 4 (`+51 / -4`), 제품 코드·시험·스크립트·CI 변경 0.
  - `git diff --check 4564cce..task-058` → 경고 0 통과.
  - Python 전수 대조 스크립트 → 4개 JSON의 크기(총 41,166 B), `conditions`·`server_limits`·`network_ring`·`ack_window_records`·`dir`·`start_utc`, 판정(`lossless`·`state`·`strict`·`file.is_success`·`files_late`), 계수(`gen`/`acc`/`ref`/`unique`/`complete`/`miss`/`gap_events`/`losses`/`cut`), 보존식 3종, 개인정보·로컬 경로·비밀 문자열 패턴(0건) 전수 확인.
  - `ls -la /dev/shm` → 측정 잔존 디렉터리 0건 확인.
- **미실행 검증:**
  - `dot-logger-throughput` 하네스 재실행(tmpfs 3 s 이하 포함), `/data/db` 실행, 60 s 정밀 재측정(TASK-053 S3 범위), Rust 빌드·시험·브랜치 CI(코드 변경 없음).
