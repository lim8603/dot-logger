# REV-138 — TASK-065 S6 회귀 확인 독립 리뷰

| 항목 | 내용 |
|---|---|
| 일자 / 리뷰어 | 2026-12-28 / Antigravity 독립 리뷰 세션 `61e5d617` |
| 요청 | 개발 세션 `a47dd0a5`, Orca 메시지 `msg_cedbeb9a173c` |
| 대상 | `/home/lim8603/src/dot-logger`, `feature/task-065-s6`, `3828830b..82c6c3f0` (제품 코드 무변경 — 측정·문서 38개 파일) |
| 기준 | [TASK-065](../../04_implementation/tasks/TASK-065.md) 「단계마다 지킬 것」 · S6 행, [S6 측정 기록](../perf_runs/task065-s6-2026-12-28/notes.md), [쓰기 경로 조사](../perf_runs/write-path-2026-12-28/notes.md) |
| 종합 판정 | **Conditional** · P1 0건, P2 3건(`RV-604`~`RV-606`), P3 3건(`RV-607`~`RV-609`) (다음 번호 `RV-610`) |
| 상태 | **Open** |

## 1. 요약정리

**제품 코드 변경은 없으며, CPU·최대 처리량·메모리·멈춘 디스크·네트워크 무손실(256 B 14만 건/s)의 핵심 개선과 회귀 없음은 원자료와 대체로 일치한다.** 그러나 요청한 네 축을 점검한 결과 P2 3건과 P3 3건을 확인했다.

1. **1시간 실행·강제 종료 판정 구멍(`RV-604`, `RV-605`, P2):** 1시간 실행의 `reader`는 3,500초까지만 돌았고 마지막 ~100초와 종료 파일을 검사하는 `soak inspect`는 손상이 있어도 항상 exit 0을 반환하는데, 정작 `inspect.json` 원자료가 저장소에 빠져 있다. 강제 종료(`kill.py`) 역시 `NativeReader` 기반 `soak inspect --active`만 써서 닫힌 `.mcap` 끝 구조(요약·footer·끝 매직)와 `.active` 중간 청크 손상을 걸러내지 못한다(REV-136 RV-593과 같은 사각지대).
2. **「컴파일 배치 차이」 결론의 근거 보존(`RV-606`, P2):** 결론 자체는 `bisect.jsonl`(미실행 `host/direct.rs`가 추가된 `s3`·`s4`에서 하락)과 `layout-b.txt`(LTO에서 +9.8% 역전)로 강하게 지지되지만, `bisect.jsonl`이 본문 근거에서 빠져 있고 `layout.py`의 두 묶음 중 첫 묶음 결과와 16회 개별 원자료(JSONL)가 저장소에 없다.
3. **S6 누락 항목·문서·형식(`RV-607`~`RV-609`, P3):** Human이 기준으로 정한 비유휴(`awake=1`) 호출 지연의 p99·최대가 「나빠지지 않은 것」 표에 없고 `raw4k`·`small5`는 비유휴 미측정이다. develop CI `52284414109`는 확인 시점 미완료(13/17)이며 상태 문서 문구 중복·불일치와 공백/반올림 2건이 있다.

## 2. 파일 변경표

| 변경 | 파일 | 검토 내용 |
|---|---|---|
| 추가 | [task065-s6-2026-12-28/notes.md](../perf_runs/task065-s6-2026-12-28/notes.md) 및 원자료·도구 26개 | S6 회귀 측정(`reg`, `stall`, `idle`, `net`, `lossless`, `bisect`, `layout`, `kill`, `soak`) |
| 추가 | [write-path-2026-12-28/notes.md](../perf_runs/write-path-2026-12-28/notes.md) 및 원자료·도구 9개 | S5 뒤 미채택 쓰기 경로 성능 조사(`ab`, `total`, `max2`, `prototype.diff`, `check.py`) |
| 수정 | [TASK-065.md](../../04_implementation/tasks/TASK-065.md), [project_state.md](../../06_evolution/project_state.md) | S6 진행 상태 및 다음 시작점 갱신 |

## 3. 타입 변경표

제품 코드 변경 없음(`3828830b..82c6c3f0`에서 `crates/`·`tests/` 변경 0줄 확인).

## 4. 리뷰 포인트

| ID | 중요도 | 위치 | 요약 | 상태 |
|---|---|---|---|---|
| RV-604 | P2 | [soak.sh](../perf_runs/task065-s6-2026-12-28/soak.sh#L10), [soak.done](../perf_runs/task065-s6-2026-12-28/soak.done), [soak.rs](../../../crates/dot-logger/examples/soak.rs#L1049), [notes.md](../perf_runs/task065-s6-2026-12-28/notes.md#L23) | 1시간 실행 최종 `inspect.json` 누락, `inspect exit 0`은 무결성 무판정, `soak.jsonl` 축약으로 시작 RSS `29,036` 미보존 | Open |
| RV-605 | P2 | [kill.py](../perf_runs/task065-s6-2026-12-28/kill.py#L9), [sum-kill.py](../perf_runs/task065-s6-2026-12-28/sum-kill.py#L4), [soak.rs](../../../crates/dot-logger/examples/soak.rs#L943), [notes.md](../perf_runs/task065-s6-2026-12-28/notes.md#L22) | 강제 종료 판정이 닫힌 파일 끝 구조·`.active` 중간 손상·손실 원인을 걸러내지 못하며 `/dev/shm`·실제 시간 범위 미명시 | Open |
| RV-606 | P2 | [notes.md](../perf_runs/task065-s6-2026-12-28/notes.md#L45), [layout.py](../perf_runs/task065-s6-2026-12-28/layout.py), [layout-b.txt](../perf_runs/task065-s6-2026-12-28/layout-b.txt), [bisect.jsonl](../perf_runs/task065-s6-2026-12-28/bisect.jsonl) | `layout.py` 첫 묶음 및 16회 개별 원자료 누락, `bisect.jsonl` 핵심 근거 본문 미인용, 변경 범위 서술 축소 | Open |
| RV-607 | P3 | [notes.md](../perf_runs/task065-s6-2026-12-28/notes.md#L14), [idle.py](../perf_runs/task065-s6-2026-12-28/idle.py#L9), [net.jsonl](../perf_runs/task065-s6-2026-12-28/net.jsonl) | 비유휴(`awake=1`) 호출 지연 p99·최대가 「나빠지지 않은 것」 표에 없음, `raw4k`·`small5` 비유휴 미측정, `net.jsonl`의 `4k`/`64k`/`256-80k` 생략 | Open |
| RV-608 | P3 | [notes.md](../perf_runs/task065-s6-2026-12-28/notes.md#L20), [notes.md](../perf_runs/task065-s6-2026-12-28/notes.md#L56), [TASK-065.md](../../04_implementation/tasks/TASK-065.md#L208), [project_state.md](../../06_evolution/project_state.md#L159) | develop CI `52284414109` 미완료(13/17), `TASK-065` 상태 문구 불일치, `project_state.md` 중복 문장, `stall` 1건 예외 미표기 | Open |
| RV-609 | P3 | [sum-kill.py](../perf_runs/task065-s6-2026-12-28/sum-kill.py#L5), [write-path/notes.md](../perf_runs/write-path-2026-12-28/notes.md#L17) | `git diff --check` 끝 공백(`sum-kill.py:5`, `prototype.diff`) 및 `write-path/notes.md` 반올림 2칸 불일치(`0.9247`·`0.9249` → `0.93`) | Open |

## 5. 상세 내역

### RV-604 — 1시간 실행의 최종 `inspect.json`이 없고 `inspect exit 0`은 무결성 통과를 증명하지 못한다 (P2)

**[리뷰어]** `soak.sh:10`의 `reader`는 3,500초(58분 20초)까지만 실행되어(`soak-reader.json` 59회) 마지막 약 100초와 종료 발행 파일의 무결성은 14줄의 `soak-head inspect ... > inspect.json`에 의존한다. 그러나 `soak.rs:25,1049`의 `inspect`는 판정 없이 JSON만 출력하고 손상·구멍·손실 행이 있어도 항상 `Ok(())`(exit 0)를 반환한다(실패 시 exit 4를 내는 것은 `verify --ring`이다). 저장소에는 `inspect.json` 자체가 커밋되지 않았고 `soak.done`의 `inspect exit 0`만 남아 있어, 3,500초 이후 ~ 종료 파일의 실제 무결성을 원자료로 확인할 수 없다.

또한 `soak.sh:6`은 5초 간격 샘플이지만 커밋된 `soak.jsonl`은 60초 간격 60행으로 축약되어 있어, `notes.md:23`의 시작 RSS `29,036 KiB`가 저장소 원자료(`t_s = 60` 첫 샘플 `29,080 KiB`)에서 확인되지 않는다(종료 전 `3,600 s` `29,368 KiB`는 일치).

**처리 제안:** 1시간 실행의 `inspect.json`이 남아 있으면 저장소에 추가해 통과 항목(`corrupt_payloads`, `torn_files`, `holes`, `nonzero_loss_rows`, `files`)을 대조·기록하고, 없으면 `notes.md`에 마지막 ~100초 및 종료 파일의 오프라인 재검사 원자료 미보존을 명시한다. 향후 `soak.sh`는 `inspect` 대신 `verify --ring`을 쓰게 하고, `notes.md`의 RSS 시작값도 커밋된 `soak.jsonl`(`29,080 → 29,368 KiB`)과 맞추거나 축약 사실을 밝힌다.

### RV-605 — 강제 종료 판정이 닫힌 파일 끝 구조·`.active` 중간 손상·손실 원인을 걸러내지 못한다 (P2)

**[리뷰어]** `kill.py:13`은 `soak inspect --active` (`soak.rs:943`)로 64회를 검사한다.

1. **닫힌 `.mcap` 끝 구조 미검증:** `scan_files`는 `NativeReader`만 사용한다. REV-136 RV-593에서 이미 확인됐듯 `NativeReader`는 `DataEnd` 레코드에서 멈추므로 요약(Summary)·footer·끝 매직의 누락이나 손상을 검출하지 못한다.
2. **`.active` 중간 청크 손상 미구분:** `.active`에서 `NativeReader` 오류가 나면 중간 청크 CRC 손상과 파일 끝 프레임 잘림을 구분하지 않고 모두 `torn_active`로 세며, `sum-kill.py`는 `torn_active`를 실패 조건에 넣지 않는다(이번 64회 원자료에서는 `torn_active == 0`이었으나, 판정 로직 자체는 중간 손상을 놓칠 수 있다).
3. **손실 원인 미검사:** `sum-kill.py`는 `nonzero_loss_rows` 개수만 세고 원인을 검증하지 않는다. 이번 `kill.jsonl` 64회를 별도 전수 확인한 결과 실제로 34회 모두 `OutputFailed/Adapter` 678,746건뿐이고 `Io`/`Sync`/`Unconfirmed`는 0건이었지만, `sum-kill.py` 자체는 다른 손실 원인이 섞여도 걸러내지 못한다.
4. **실행 조건 표기:** `kill.py:9`는 SSD가 아닌 메모리 디스크(`/dev/shm`)에서 4개 병렬 실행했고 실제 `after_s`는 `7.5 ~ 20.778 s`이나 `notes.md:22`에는 `7.5 ~ 21.5 s`로 적혀 있고 `/dev/shm` 조건이 빠져 있다.

**처리 제안:** `notes.md`에 강제 종료 실행 환경(`/dev/shm`, `7.5 ~ 20.8 s`)과 `NativeReader` 기반 판정의 한계(닫힌 파일 끝 구조·`.active` 중간 손상 미구분 — 끝 구조 검사는 S4 `shape` 도구로 수행됨)를 명시하고, `sum-kill.py`에 손실 원인이 `OutputFailed/Adapter`뿐인지 확인하는 검사를 추가한다.

### RV-606 — 「컴파일 배치 차이」 결론의 `layout` 원자료 절반이 누락되었고 `bisect.jsonl` 근거가 본문에 빠졌다 (P2)

**[리뷰어]** 결론의 실체 자체는 타당하다. `bisect.jsonl`(각 18회, 총 108행)을 독립 집계하면 `base` 63,061(`1.000×`) → `s1` 60,658(`0.962×`) → `s2` 63,025(`0.999×`) → `s3` 58,944(`0.935×`) → `s4` 56,480(`0.896×`) → `head` 56,242(`0.892×`)다. `--mode net`은 `Dispatched` 경로만 실행하므로 `s3`·`s4`에서 추가된 `host/direct.rs`는 실행되지 않는데도 이 구간에서 수신량이 떨어졌고, `layout-b.txt`에서 `codegen-units=1, lto=fat`으로 빌드 조건을 고정하자 `head`(150,056)가 `base`(136,607)를 9.8% 앞섰다.

다만 근거 제시와 원자료 보존에 세 가지 공백이 있다:
1. `notes.md:47-52`가 `layout.py` **두 묶음**(`62.6 · 61.0`, `54.8 · 55.5`, `136.6 · 136.6`, `152.4 · 150.1`)을 보고하지만, 저장소에는 두 번째 묶음의 4줄 요약 `layout-b.txt`만 있고 **첫 번째 묶음 결과와 16회 개별 원자료(JSONL)가 전혀 없다**(`layout.py` 자체가 JSONL을 저장하지 않는다).
2. 가장 강력한 반증인 `bisect.jsonl`(`s2 0.999 → s3 0.935 → s4 0.896`)이 `notes.md` 본문에 언급되지 않았다.
3. `notes.md:54`의 "서버 쪽 코드는 앞과 같고(`telemetry`의 함수 나누기뿐)"는 `adapters/remote/`와 `logger/remote.rs`는 실제로 0줄 변경이나, `--mode net`이 함께 실행하는 `capture/mod.rs`·`capture/clock.rs`·`routing/mod.rs`·`logger/host.rs`가 바뀌었고 같은 크레이트에 `host/direct.rs`(+1,829줄)가 추가되어 CGU 분할이 달라진 점이 빠져 있다.

**처리 제안:** `notes.md` 본문에 `bisect.jsonl` 결과를 추가하고, `layout.py` 첫 묶음 출력이 남아 있으면 저장소에 추가(없으면 원자료는 `layout-b.txt` 1묶음 요약만 보존됨을 명시), "원격 서버·네트워크 모듈은 앞과 같고 같은 크레이트의 다른 모듈(`host/direct.rs` 등) 변경으로 코드 배치가 달라졌다"로 정확히 서술한다.

### RV-607 — S6 기준 항목 누락: 비유휴 호출 지연 p99·최대 표 누락, `raw4k`·`small5` 비유휴 미측정, 네트워크 `4k`/`64k`/`256-80k` 생략 (P3)

**[리뷰어]** `TASK-065.md` 「나빠지면 안 되는 것」은 호출 지연의 **p99와 최대**를 함께 요구하며 `notes.md:12`는 **코어가 잠들지 않는 상태(`awake=1`)**를 기준으로 정했다. 그러나 「나빠지지 않은 것」 표에 호출 지연 행이 없고, 「참고」 표에도 `first`의 `p50/p99`만 적혀 있어 **최댓값(`max`)과 `small`/`raw` 전체 p99·최대, `raw64k`의 `awake=1` 값**이 빠졌다. `idle.jsonl` (`awake=1`) 재집계 결과 `rt=1`(FIFO) 4구성 모두 p99와 최대가 `head <= base`이지만, `rt=0`에서는 `small first max 3.0 → 4.5 µs`, `events small max 6.9 → 10.8 µs`가 관측되므로 최댓값도 함께 보고해야 한다.

또한 `idle.py`는 4구성(`small`, `mixed`, `events`, `raw64k`)만 측정해 `raw4k`·`small5`의 `awake=1` 지연은 측정되지 않았고(「재지 않은 것」에도 미기재), `net.jsonl`의 `4k`(`214.5k → 228.8k`), `4k-w128`(5/6 → 5/6), `64k`(`14.3k → 14.3k`), `256-80k`(창 128, 무손실 3/6 → 1/6)도 `notes.md`에서 생략되었다.

**처리 제안:** `notes.md`에 `idle.jsonl` `awake=1` 4구성의 p99·최대(`rt=0`·`rt=1`)를 추가하고, `raw4k`·`small5`의 비유휴 지연 미측정을 「재지 않은 것」에 명시하며, `net.jsonl`의 `4k`·`64k`·창 128 요약도 함께 적는다.

### RV-608 — develop CI `52284414109` 미완료 및 상태 문서·`stall` 표현 불일치 (P3)

**[리뷰어]**
1. `gh run view 52284414109` 확인 시점 기준 13/17 성공(`contracts (macos-15, 1.96.0, 0)` 진행 중, `exchange-write (macos-15)`·`contracts (macos-15, 1.85.0, 0)` 취소, `exchange-read` skipped)으로 아직 세 OS CI가 초록 완료되지 않았다(프로젝트 규칙상 취소 포함 미완료).
2. `TASK-065.md:208` S6 행은 `"측정 끝, Human 결정 대기"`로 적혀 있으나 바로 뒤 문장에서 Human 결정 완료를 기록하고 있어 앞뒤가 어긋난다.
3. `project_state.md:159`에 `"남은 것은 S6 리뷰, 전체 검사, 푸시다. 그 뒤 리뷰 · 전체 검사 · 푸시."`로 중복 문장이 들어가 있다.
4. `stall.jsonl`의 `mixed 200 ms`에서 `base [37, 36]` 대 `head [37, 37]`(1건 차)이 있어 `notes.md:20` "거절 수가 같거나 적다"에 1건 경미한 예외가 있다.

**처리 제안:** `TASK-065.md`의 `"Human 결정 대기"`를 정리하고 `project_state.md:159` 중복 문장을 제거하며, `notes.md`의 CI 절은 19/19 초록 확인 뒤 갱신하고 `stall` 표현을 원자료에 맞춘다.

### RV-609 — `git diff --check` 끝 공백 및 `write-path/notes.md` 반올림 2칸 불일치 (P3)

**[리뷰어]**
1. `git diff --check 3828830b 82c6c3f0`에서 `task065-s6-2026-12-28/sum-kill.py:5` 및 `write-path-2026-12-28/prototype.diff:18,22,32,41`에 trailing whitespace 경고가 나온다.
2. `write-path-2026-12-28/ab.jsonl` 재집계 결과, `small5 sfr` a묶음은 `0.9247`(반올림 `0.92`, 표에는 `0.93`), `events buf+sfr` b묶음은 `0.9249`(반올림 `0.92`, 표에는 `0.93`)로 2칸이 반올림과 0.01 차이난다(나머지 46칸과 `total.jsonl`·`max2.txt`는 모두 일치).

**처리 제안:** `sum-kill.py:5` 끝 공백과 `write-path/notes.md`의 반올림 2칸을 정정한다(`prototype.diff`의 빈 문맥 줄은 unified diff 형식상 유지하거나 필요 시 정리).

## 6. 검증 방법과 범위

- **실제로 실행한 확인:**
  - `git diff --stat 3828830b 82c6c3f0`으로 제품 코드 무변경 확인, `git diff --check 3828830b 82c6c3f0` 실행(공백 경고 5건 확인).
  - `git diff 3c23ef63 3828830b -- crates/ tests/`로 `adapters/remote/`·`logger/remote.rs` 0줄 변경 및 `routing/mod.rs`·`telemetry/mod.rs`·`host/direct.rs` 등 실제 변경 범위 확인.
  - 파이썬으로 `task065-s6-2026-12-28` 원자료 전체(`reg.jsonl` 360행, `stall.jsonl` 192행, `idle.jsonl` 320행, `net.jsonl` 60행, `net2.jsonl` 28행, `lossless.jsonl` 64행, `lossless-low.jsonl` 80행, `bisect.jsonl` 108행, `kill.jsonl` 64행 손실 원인 전수 포함, `soak.jsonl` 107행, `soak-reader.json`, `soak.done`, `layout-b.txt`)와 `write-path-2026-12-28` 원자료 전체(`ab.jsonl` 216행, `total.jsonl` 48행, `max2.txt` 96행)를 독립 재집계해 `notes.md` 2종과 대조.
  - `gh run view 52284414109`로 develop CI 진행 상태 확인(13/17).
- **읽기만 한 확인:** `soak.rs`(1~1461줄 전체: `run`, `scan_files`, `inspect`, `read_pass`, `reader`, `verify`), `task065-s6-2026-12-28` 스크립트 14개와 `rawbench.rs`, `write-path-2026-12-28` 스크립트 4개, `TASK-065.md`, `project_state.md`.
- **미실행:** 제품 빌드·테스트(제품 코드 변경 없음), `soak`/`kill`/`reg`/`idle`/`layout`/`ab` 벤치마크 재실행, `write-path`의 `strace -T` 동기화 시간 표 재측정(원자료 파일 없음 — 1회 관측 기록).
