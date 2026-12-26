# REV-130 — TASK-064 S5 원인 판정 및 시제품 측정(`verdict.md`, `notes.md`, `prototypes.diff`) 독립 리뷰

| 항목 | 내용 |
|---|---|
| 일자 / 리뷰어 | 2026-12-26 / Gemini Neon (High) (독립 리뷰 전용 세션 `21e2bf2a`, `orca_session_id:21e2bf2a-1a78-4bfc-9e56-7d74aa6dcc29`) |
| 요청 | 개발 세션 `cba2d9c1`의 REV-130 S5 원인 판정 및 시제품 측정 리뷰 요청(지적 번호 `RV-559`부터) |
| 대상 | 작업 트리 `/data/build/wt-064`, 브랜치 `feature/task-064-cpu-cost`, `git diff 9748ff7c..00d38c9d` (`verdict.md`, `notes.md`, `plan.md`, `cost.py`, `table.py`, `group.py`, `ratio.py`, `prototypes.diff`, `sha-proto.txt`, `base`/`s4-*`/`e10-*` `.jsonl`), 시제품 작업 트리 `/data/build/wt-064p`, 바이너리 `/data/build/t064/bin/*` |
| 종합 판정 | **Pass** (1차 재확인 완료, `91d28e0b` — 기존 `RV-559`~`RV-563` 5건 모두 해결, 신규 `stall`·`slots` 검증 통과, 신규 지적 0건) |
| 상태 | **Resolved** |

## 1. 요약정리

**원자료(`base`·`s4-*`·`e10-*` `.jsonl`)의 독립 재집계와 `/dev/shm` 독립 재현 결과, "기록당 CPU가 두 배인 핵심 원인은 복사 넘기기·완료 장부·메모리 버리기·겹치는 시계 읽기 네 가지이며, `E10` 시제품은 `rosbag2-crc`의 1.26~1.30배(10만)·1.22배(50만) 수준까지 내려온다"는 중심 결론은 타당하다(P1 0).** 시제품이 파일 쓰기나 기록 카운트를 빼먹어 만든 가짜 성능은 아니며, `E10`의 제품 이식 필수 항목(+50~120 cyc/rec 추정)을 더해도 10만 건/s SSD 기준 **약 1.30~1.35배**(50만 건/s **약 1.24~1.28배**)로 여전히 `1.1~1.4배` Human 판단 구간 안에 놓인다.

다만 이 문서로 Human이 **존속 여부와 한 스레드 핵심 경로 재설계(`TASK-065`)**를 결정하므로, 결정 전에 아래 P2 4건을 `verdict.md`에 분명히 보완해야 한다:

1. **`RV-559` (P2) — `verdict.md` 「시제품이 하지 않는 것」 누락 5건 및 `E10` 내부 계약 결함:** `E10`이 실제로 생략한 ① 수신 측 무결성·라우트 검증, ② 다중 생산자 공정 스케줄링(기아 위험), ③ 동기화 배리어 시 `force` 강제 플러시 누락(최대 10 ms 지연), ④ `E7a` 고정 벽시계 상수(`1_798_000_000_000_000_000`), ⑤ `flush()` 완료 뒤 링 자리 반환(포화 시 `retries` 증가 + 부분 실패 계약)과 `control`/`completion`의 실패·만료·인덱싱 결함을 명시하고, 제품화 시 예상 증가폭(+50~120 cyc/rec)을 함께 적어야 한다.
2. **`RV-560` (P2) — 한 스레드 구조에서 디스크 멈춤 시 나빠지는 점 보강:** 2단 완충(입력 링 + 출력 큐)이 입력 링 단독(`small_slots - 256`, 16,384슬롯 기준 10만 건/s ~163 ms · 50만 건/s ~32 ms)으로 줄어드는 점, 그리고 **호스트 루프 전체가 `write()`/`fsync()`에서 블로킹되어 `shutdown(deadline)`의 `Progress::Incomplete` 시한 계약(`MS-013 §5.9`)과 설정 변경·이벤트 마크가 멈추는 점**, 다중 출력/네트워크 공존으로 핵심 경로가 이원화되는 비용을 Human 판단 근거에 명시해야 한다.
3. **`RV-561` (P2) — `cycles`(1.26~1.30x) vs `ns`(1.47~1.52x) 격차의 구조적 원인 및 측정 규칙 이탈 설명:** `e10-ssd.jsonl`에서 10만 건/s `rosbag2-crc`의 실효 클럭은 `2.17~2.31 GHz`, `dot-logger E10`은 `1.86~1.98 GHz`(약 15% 낮음)다. 사이클은 1.26~1.30배라도 실제 CPU 코어 시간(`ns`)은 스레드 분산·500 µs 깨어남·앞선 동기화 때문에 1.47~1.52배로 체감됨을 밝혀야 한다. 또한 `plan.md` 대비 SSD 회차 축소(3회 → 2회)와 `e10-ssd.jsonl`의 `outside_cores > 0.5` 4행(특히 `a` 500k `e10b` 2회 전부 초과, `b` 100k `e10` 1회 +90 cyc 영향)을 정밀히 밝히고 `TASK-066`에서는 규칙을 엄수함을 못 박는다.
4. **`RV-562` (P2) — 분류 표의 혼재 정정:** `record -> MCAP`(580~629) + `kernel: write`(605~639) 전체를 `보장의 비용(형식)`으로 묶었으나, 이 안에는 `dot-logger` 고유의 구현 비용(메타 메시지 별도 `prost` 인코딩, 256건 단위 `write` vs `rosbag2` 768 KiB 청크)이 섞여 있어 `notes.md:75`와 충돌한다. `E7a`의 조건부 전제와 `깨어나기 약 230`의 성격(사이클↓ vs ns↑·지연↑ 맞바꿈)도 정확히 분류한다.
5. **`RV-563` (P3) — 수치·표기 정정 3건:** `e10-thr.jsonl` RAM 최대 처리량 `346 ~ 358만` → `n / file_s` 기준 `346 ~ 357만`, 10만 SSD 지금 p99 `60 · 62` → `a · b` 순 `62 · 60`, `E10`의 `rate=0` 대기 CPU 개선(독립 확인 `56.5M → 26.8M cycles/s`) 한 줄 보강.

### 검증 경계 (확인한 것 vs 확인하지 않은 것)

- **직접 실행·확인:**
  - `git diff 9748ff7c..00d38c9d` 전체 및 `/data/build/wt-064p` `git diff`와 `prototypes.diff` 대조(공백 1문자 외 코드 100% 일치).
  - `/data/build/t064/bin/*` 15개 바이너리 `sha256sum`과 `sha-proto.txt` 15/15 100% 일치 확인.
  - `base.jsonl`(144행), `s4-ram.jsonl`(132행), `s4-ssd.jsonl`(32행), `e10-ram.jsonl`(48행), `e10-ssd.jsonl`(32행), `e10-thr.jsonl`(10행) 독립 Python 전수 재집계(중앙값·범위·`cycles`/`ns` 비율·실효 클럭·`outside_cores` 분포·`retries` 대조).
  - `wt-064p`의 `capture/mod.rs`, `completion/mod.rs`, `control/mod.rs`, `routing/mod.rs`, `storage/retention.rs`, `logger/host.rs`, `logger/writer.rs`, `logger/deleter.rs` 원본 경로와 줄 단위 대조.
  - `/dev/shm` 짧은 독립 검증(`cost.py /data/build/t064 /dev/shm ... --rates 0,100000 --loggers dot-logger --vary BIN=rsbench-e10 --rounds 1`, `perf_event_paranoid = 1` 실측 `~` 없음, SSD 쓰기 0 B, 임시 파일 삭제 완료): `rate=0` `56,491 → 26,805 k cycles/s`, `rate=100,000` `4,753 → 2,311 cycles/rec` 재현.
- **미실행:**
  - SSD(`/data/db`) 재측정(요청 제약), `wt-064p`의 `cargo test` 전체 실행(시제품은 `e10` 전용으로 제품 시험 미실행이 전제됨), `strace` 기반 `fsync`/`fdatasync` 횟수(`103`/`82`) 직접 재계수(문서 보고치 기준 정적 검토).

## 2. 파일 변경표

| 구분 | 파일 | 내용 |
|---|---|---|
| 생성 | 이 리뷰 문서 | REV-130 판정과 근거 (`project_state.md`는 리뷰 문서 단독 커밋 요청에 따라 미수정) |
| 검토 | [verdict.md](../perf_runs/task064-2026-12-26/verdict.md), [notes.md](../perf_runs/task064-2026-12-26/notes.md), [plan.md](../perf_runs/task064-2026-12-26/plan.md), [TASK-064.md](../../04_implementation/tasks/TASK-064.md), [project_state.md](../../06_evolution/project_state.md) | S5 최종 판정, S2·S4 중간 기록, E8~E10 추가 |
| 검토 | [prototypes.diff](../perf_runs/task064-2026-12-26/prototypes.diff), [cost.py](../perf_runs/task064-2026-12-26/cost.py), [table.py](../perf_runs/task064-2026-12-26/table.py), [group.py](../perf_runs/task064-2026-12-26/group.py), [ratio.py](../perf_runs/task064-2026-12-26/ratio.py), [sha-proto.txt](../perf_runs/task064-2026-12-26/sha-proto.txt), `*.jsonl`, `*.txt` | 시제품 코드 diff, 집계·프로파일 스크립트, 측정 원자료 |

## 3. 클래스(타입) 변경표

제품 브랜치(`wt-064`)의 `crates/dot-logger` 변경은 없다. 외부 시제품 작업 트리 `/data/build/wt-064p`(`prototypes.diff`)에서 실험용으로 수정된 주요 타입은 `ProducerState`(`written`/`synced` 필드 추가), `CaptureConsumer::drain_direct`, `Dispatcher::direct`, `SegmentLog::direct`, `host::Step`이다.

## 4. 리뷰 포인트

| ID | 중요도 | 위치·계약 | 문제 요약 | 처리 제안 | 처리담당 판정 | 상태 |
|---|---|---|---|---|---|---|
| RV-559 | P2 | [verdict.md:45-51](../perf_runs/task064-2026-12-26/verdict.md#L45), [prototypes.diff](../perf_runs/task064-2026-12-26/prototypes.diff) (`routing/mod.rs:994,1278`, `host.rs:848,882`, `capture/mod.rs:1261-1293`, `control/mod.rs:558-566`, `completion/mod.rs:677-688`, `writer.rs:333`) | `verdict.md` 「시제품이 하지 않는 것」에 ① 수신 레코드·라우트 검증 생략, ② 다중 생산자 공정 스케줄링 생략(기아), ③ 동기화 배리어 `force` 강제 플러시 누락(최대 10 ms 지연), ④ `E7a` 고정 벽시계 상수, ⑤ `flush()` 완료 뒤 링 자리 반환(포화 `retries` 증가·부분 실패 계약)이 빠졌다. `control`/`completion`의 실패·만료·`target_id`·인덱싱 결함도 제품 이식 시 수정 필요 | 「하지 않는 것」에 5개 항목과 제품화 시 예상 비용 증가(+50~120 cyc/rec → SSD 10만 `~1.30~1.35배`)를 명시하고, `E10`의 `control`/`completion`/`host` 결함은 `TASK-065` 설계 제약으로 기록한다 | 수용 | Resolved |
| RV-560 | P2 | [verdict.md:37,50](../perf_runs/task064-2026-12-26/verdict.md#L37), `host.rs:790-889`, `capture/mod.rs:1280` | 한 스레드 구조에서 디스크가 멈출 때 지금 구조보다 나빠지는 핵심 3가지가 빠짐: ① 2단 완충 → 입력 링 단독(`small_slots - 256`: 16,384슬롯 기준 10만 ~163 ms, 50만 ~32 ms), ② 호스트 루프 블로킹으로 **`shutdown(deadline)`의 `Progress::Incomplete` 시한 계약(`MS-013 §5.9`)**·설정 변경·이벤트 마크가 멈춤, ③ 다중 출력·네트워크 공존으로 핵심 경로 이원화 유지보수 비용 | `verdict.md`에 「한 스레드에서 디스크가 멈출 때 나빠지는 점」 절(또는 불릿)을 구체 수치와 계약 영향(`shutdown(deadline)` 포함)과 함께 추가해 Human이 맞바꿈의 대가를 정확히 보고 정하게 한다 | 수용 | Resolved |
| RV-561 | P2 | [verdict.md:8,17,53](../perf_runs/task064-2026-12-26/verdict.md#L8), [e10-ssd.jsonl](../perf_runs/task064-2026-12-26/e10-ssd.jsonl), [plan.md:80](../perf_runs/task064-2026-12-26/plan.md#L80) | ① `cycles` `1.26~1.30x` vs `ns` `1.47~1.52x` 격차의 원인(10만 SSD 실효 클럭 `rosbag2` `2.17~2.31 GHz` vs `E10` `1.86~1.98 GHz`, 앞선 동기화 끄면 `2.05~2.11 GHz`·`ns` `1.35~1.37x`) 미설명. ② `plan.md` "3회씩 두 묶음" 대비 SSD 측정 2회 축소 사유 미기재 및 `e10-ssd.jsonl` `outside_cores > 0.5` 4행(특히 `a` 500k `e10b` 2회 전부 초과, `b` 100k `e10` 1회 +90 cyc 영향) 상세 미기재 | `ns` 비율이 더 큰 이유(실효 클럭 차이)를 한 문장으로 밝히고, SSD 2회 축소와 `outside_cores > 0.5` 행들의 영향(`set=b` 500k clean과 1% 이내 일치, `b` 100k `e10`은 +45 cyc 불리한 방향)을 명시. `TASK-066`에서는 계획 회차·재측정 규칙을 엄수함을 기록한다 | 수용 | Resolved |
| RV-562 | P2 | [verdict.md:33-41](../perf_runs/task064-2026-12-26/verdict.md#L33), [notes.md:57,75](../perf_runs/task064-2026-12-26/notes.md#L57), [e10-remaining.txt](../perf_runs/task064-2026-12-26/e10-remaining.txt) | ① `record -> MCAP`(580~629) + `kernel: write`(605~639) 전체를 `보장의 비용(형식)`으로 분류했으나, 메타 메시지 별도 `prost` 인코딩과 256건(~96 KiB) 단위 `write`(`rosbag2`는 768 KiB 청크) 같은 구현 비용이 혼재되어 `notes.md:75`와 상충. ② `E7a`는 벽시계 보정 규칙 전제의 조건부 낭비, `깨어나기 약 230`은 `모름`보다 사이클↓ vs ns↑·지연↑ 맞바꿈에 해당 | `보장의 비용(형식)` 행에 "형식 바닥 비용 + 현재 구현 비용(메타 인코딩·쓰기 단위)이 섞여 있음"을 명시하고, `E7a`·`깨어나기` 설명을 정밀화한다 | 수용 | Resolved |
| RV-563 | P3 | [verdict.md:28-29](../perf_runs/task064-2026-12-26/verdict.md#L28), [e10-thr.jsonl](../perf_runs/task064-2026-12-26/e10-thr.jsonl) | ① RAM 최대 처리량 `346 ~ 358만`은 워밍업 포함 `records / file_s`(`357.82만`)이며, 실제 측정 건수 `n / file_s`(`2,000,000 / 0.5595`)는 **`346 ~ 357만`**. ② 10만 SSD 지금 p99 `60 · 62 µs`는 `a=62, b=60`이라 다른 표(`a · b`)와 순서 반대. ③ S2에서 강조한 `rate=0` 대기 CPU의 `E10` 결과(독립 확인 `56.5M → 26.8M cycles/s`) 누락 | `346 ~ 357만`, `62 · 60 µs`로 맞추고 `E10`의 `rate=0` 대기 CPU 감소를 한 줄 보강한다 | 수용 | Resolved |

## 5. 상세 내역

### RV-559 (P2) — `verdict.md` 「시제품이 하지 않는 것」 누락 항목 및 `E10` 계약 결함

**[리뷰어]**

정상 경로(단일 파일 출력, 단일 생산자, 작은 기록, 오류 없음)에서 `E10`의 핵심 순서(`drain_direct` → `append_inner` → `flush()` → `bytes/records.commit_all()` → `written.store(last)` → `drain_ready` 확인 → `sync_work` → `synced.fetch_max(range.last)` → `shutdown` `complete == accepted == n`)는 **실제로 파일에 쓰고 동기화한 뒤 세고 있으며, 거짓 수치로 부풀린 부분은 없다.**

그러나 `prototypes.diff`와 원본 코드를 줄 단위로 대조한 결과, `verdict.md:45-51` 「시제품이 하지 않는 것」에 빠진 생략 작업 5건과 `E10` 내부 결함 3건이 확인됐다:

1. **수신 레코드 무결성 및 라우팅 검증 생략 (`routing/mod.rs:1278`):** `if cfg!(e10) { return self.finish(...); }`로 `turn()` 본문을 우회하고 `direct()`는 `session_id`·`producer_id`·`channel_id` 라우트 존재·`payload_len <= max_payload`·`delivery.belongs_to(&self.budget)`(`storage/retention.rs:1221`) 검사를 전부 건너뛴다.
2. **다중 생산자 공정 스케줄링 생략 (`routing/mod.rs:994-1009`):** `direct()`가 생산자 0의 입력 링이 빌 때까지 `loop`로 무한 소진하므로, 생산자가 2개 이상이면 뒤쪽 생산자가 기아(starvation) 상태에 빠진다.
3. **동기화 배리어 시 강제 플러시 누락 (`logger/host.rs:848-854`):** `dispatcher.direct()`의 `force`가 `shutdown.is_some()`뿐이다. 100 ms `sync_every` 배리어가 걸렸을 때 입력 링에 `waiting < 256`건이 있으면 `batch_wait`(10 ms)가 지날 때까지 쓰지 않아 동기화가 최대 10 ms 지연된다(`batch_wait >= sync_every`면 배리어 만료 가능).
4. **`E7a` 하드코딩 벽시계 상수 (`logger/writer.rs:333`):** `1_798_000_000_000_000_000 + mono as i64` 고정 상수를 사용한다. 제품화 시에는 시작 기준점(`AtomicI64`)과 NTP/시스템 시계 보정 규칙이 필요하다.
5. **링 자리 반환 시점 변경과 부분 실패 계약 (`capture/mod.rs:1280-1285`):** 기존은 복사 직후 입력 링 자리를 돌려주나 `E10`은 `flush()`(커널 `write`)가 끝난 뒤에 `bytes/records.commit_all()`로 돌려준다. 그 영향으로 `e10-thr.jsonl`에서 포화 시 `retries`가 지금(`4.09~4.50M` RAM, `8.09~8.43M` SSD)보다 시제품(`4.92~5.23M` RAM, `8.33~9.22M` SSD)이 더 많으며, 제품화 시 `append_inner`/`flush` 부분 실패에서 "앞쪽 성공분은 `written` 반영, 뒤쪽 실패분은 유실 보고 + 링 반환"을 안전하게 분리해야 한다.
6. **`E10` 내부 정확성 결함(제품 이식 금지 코드):**
   - `control/mod.rs:558-566`: `ACK_FAILED`/`ACK_UNKNOWN`/`APPLY_EXPIRED`를 무시하고 `slot.ranges`를 `range.producer_id` 대신 인덱스 `p`로 인덱싱.
   - `completion/mod.rs:677-688`: `required_only`·`target_id`를 무시하고 `failed`/`dropped`/`unknown`/`expired_records`를 항상 0으로 반환.
   - `logger/host.rs:882`: 종료 루프에서 `io_turn`이 `Step::Idle`일 때 `sleep` 없이 busy-spin.

**(참고: `E10`이 빼먹지 않고 유지한 것)** `storage/retention.rs:1267`의 `self.room_left = None`(배치당 1회 `statvfs` 여유 공간 확인), `capture/mod.rs:878`의 중요 기록 `normal_limit` 예약, `storage/retention.rs:1271`의 `revision` 체크는 `E10`에서도 실제로 실행되고 있다.

**제품 이식 시 예상 비용 증가:** 위 1~6을 정상 제품 코드로 복원하면 정상 경로 기준 약 **+50~120 cyc/rec**(검증·공정 상한 +30~80, `AtomicI64` 시계 오프셋 +10~20, 에러 분기 +5~20)가 더해져 SSD 10만 건/s는 **약 `3,250~3,350 cyc/rec`(`1.30~1.35배`)**, 50만 건/s는 **약 `2,950~3,050 cyc/rec`(`1.24~1.28배`)**로 어림된다(`E7b`·메타 인코딩 절감은 별도). 이 어림을 `verdict.md`에 함께 적어야 Human이 1.4배 경계와의 여유(약 0.05~0.10배)를 현실적으로 판단할 수 있다.

**[처리담당]** 수용. 「시제품이 하지 않는 것」을 다시 써서 모두 넣고, 시제품 코드를 옮기지 않고 새로 쓴다고 적었다. 예상 증가와 그때의 배수도 어림이라고 밝혀 넣었다.

**[리뷰어 1차 재확인 (`91d28e0b`)]** `verdict.md:19,65-73`에 빠진 생략 항목 5건, 제품화 예상 증가(+50~120 cyc/rec → 1.30~1.35배 / 1.24~1.28배), 시제품 코드 미이식·새로 작성 원칙 모두 반영 확인. **Resolved.**

### RV-560 (P2) — 한 스레드 구조에서 디스크가 멈출 때 지금 구조보다 나빠지는 점

**[리뷰어]**

`verdict.md:50`은 "디스크가 멈췄을 때 얼마나 버티는지 재지 않았다. 버리는 기록이 늘 수 있다"고만 적었으나, 지금 구조(호스트 1 + IO 1 + 삭제 1)와 비교해 한 스레드 구조(`E10`)에서 구조적으로 나빠지는 세 가지가 Human의 「맞바꿈」 판단에 핵심이다:

1. **버퍼 완충 축소(2단 → 1단):** 지금 구조는 입력 링(`16,384` 슬롯) + 출력 큐(`Delivery` 힙 큐) 2단으로 버티지만, 한 스레드 구조는 호스트가 `write()`/`fsync()` 안에서 멈추므로 오직 입력 링(`small_slots - 256`)만 버틴다. 현재 하네스 기준 10만 건/s **~163 ms**, 50만 건/s **~32 ms**만 지나면 즉시 `CaptureError::Capacity` 거절이 시작된다(RT 제어 스레드의 무대기·유실 계수 계약 자체는 유지됨).
2. **`shutdown(deadline)` 시한 계약(`MS-013 §5.9`) 및 제어 응답 정지:** 지금 구조에서는 디스크 IO 스레드가 수 초 멈춰도 호스트 스레드가 살아 있어 `shutdown(deadline)` 시한에 맞춰 `Progress::Incomplete`를 반환하고 설정 변경·상태 감시를 처리한다(`host.rs:752-835`). 한 스레드 구조에서는 호스트 스레드 자체가 커널 `write()`/`fsync()`에서 잠들므로 디스크가 멈춘 시간만큼 **`shutdown(deadline)`의 `Incomplete` 시한 반환, 설정 변경, 이벤트 마크, 만료 처리가 모두 멈춘다.**
3. **핵심 경로 이원화 유지보수 비용:** 네트워크 출력·다중 파일 출력·`raw` 큰 기록·이벤트 보관에는 기존 다중 스레드 경로를 그대로 유지해야 하므로(`verdict.md:47`), 두 경로의 테스트·계약·장애 처리 매트릭스가 이원화된다.

**[처리담당]** 수용하고 직접 쟀다(`stall.c`, `stall.py`, 56회). 10만 건/s에서 지금은 약 330 ms, 시제품은 약 160 ms를 버틴다. 링을 32,768칸으로 하면 같은 메모리로 지금과 같아지고 사이클은 늘지 않는다. 종료 시한 · 설정 · 이벤트가 멈추는 점과 경로가 둘이 되는 점은 링으로 풀리지 않는다고 따로 적었다.

**[리뷰어 1차 재확인 (`91d28e0b`)]** `stall.c`/`stall.py` 로직(`dot-logger-del` 제외, `STALL_AT_MS=1000` 이후 1회 `nanosleep`, `done + retries == records` 전수 검증)과 `stall.jsonl`(56행, 최대 `burst_max_us = 397.3 µs`)·`slots.jsonl`(12행, 32,768칸 `2,315` vs `2,317`, `2,005` vs `2,014`, `25~26 MiB`)의 독립 재집계가 `verdict.md:34-50` 표·본문과 모두 일치함을 확인. 종료 시한·설정·이벤트 정지(링으로 풀리지 않는 점)와 경로 이원화도 명시됐다. **Resolved.**

### RV-561 (P2) — `cycles` vs `ns` 격차 원인 및 SSD 측정 규칙 이탈 상세

**[리뷰어]**

1. **`cycles` `1.26~1.30x` vs `ns` `1.47~1.52x`의 원인 (`e10-ssd.jsonl` 실측 분석):**
   - 10만 건/s SSD 실효 클럭(`tot_cycles / tot_ns`): `rosbag2-crc` **`2.17 ~ 2.31 GHz`** vs `dot-logger E10` **`1.86 ~ 1.98 GHz`**(약 15% 낮음). `E10b`(앞선 동기화 끔)에서는 `dot-logger-del`이 줄며 실효 클럭이 **`2.05 ~ 2.11 GHz`**로 오르고 `ns` 배수도 `1.47~1.52x` → **`1.35~1.37x`**로 내려간다.
   - 50만 건/s SSD도 동일(`rosbag2-crc` `2.58~2.70 GHz` vs `E10` `2.36~2.38 GHz` vs `E10b` `2.45~2.57 GHz`).
   - 즉, `cycles`를 사전 판정 지표로 정한 것은 유효하지만, 실제 로봇 제어기에서 체감하는 CPU 코어 시간(`ns`)은 스레드 분산·500 µs 깨어남·앞선 동기화로 인한 저클럭 때문에 `1.47~1.52배`로 더 크게 나온다는 인과를 Human에게 명확히 설명해야 한다.
2. **측정 규칙 이탈 상세 (`plan.md:80`, `e10-ssd.jsonl`):**
   - `plan.md:80`은 "3회씩 두 묶음"이나 `s4-ssd.jsonl`과 `e10-ssd.jsonl`은 **2회씩 두 묶음(`n=2`)**이다(SSD 쓰기량·시간 제약 사유를 `verdict.md`에 명시 필요).
   - `e10-ssd.jsonl`(32행) 중 non-rosbag2 실행 4행이 `outside_cores > 0.5`였다: `a` 500k `e10` (`0.72`, `cyc 2,911`), `a` 500k `e10b` (`1.08`, `2,831` 및 `0.71`, `2,757` — 2회 전부 초과), `b` 100k `e10` (`0.57`, `3,236` — `call`이 다른 3회 `572~578`보다 +90 cyc 튐).
   - 다행히 깨끗한 `set=b` 500k(`-0.06~0.32`)와 `set=a` 500k의 사이클이 1% 이내로 일치하고, `b` 100k `e10`의 +90 cyc 튐은 `dot-logger`에 불리한 방향(`1.30x`)이므로 **S5 판정을 위해 재측정할 필요는 없다.** 다만 `verdict.md:53`에 이 영향 범위를 구체적으로 적고, 최종 존속 판정(`TASK-066`)에서는 규칙(5회 × 2묶음, 0.5코어 초과 시 묶음 재측정)을 엄수한다고 못 박아야 한다.

**[처리담당]** 수용. 클럭의 차이와 SSD 2회, 규칙을 어긴 실행 넷의 자리와 영향을 적었다. TASK-066에는 예외 없이 다시 잰다고 넣었다.

**[리뷰어 1차 재확인 (`91d28e0b`)]** `verdict.md:17,77-79` 및 `TASK-066.md:18` 반영 확인. **Resolved.**

### RV-562 (P2) — 분류 표의 혼재 정정 (`보장의 비용`, `E7a`, `깨어나기`)

**[리뷰어]**

1. **`보장의 비용(형식)` 과대 묶음 (`verdict.md:40` vs `notes.md:57,75`):** `e10-remaining.txt`의 `record -> MCAP`(580~629) + `kernel: write`(605~639) = 1,219~1,234 cyc/rec를 전부 "rosbag2도 같은 일을 하는 형식의 보장 비용"으로 묶었다. 그러나 `dot-logger`는 기록마다 **데이터 + 메타(`prost` 인코딩) 두 메시지**를 쓰고 256건(~96 KiB)마다 `write()`하는 반면 `rosbag2`는 768 KiB 청크 단위로 쓴다. 실제로 `notes.md:75`도 "메타 기록을 직접 인코딩한 효과"를 미확인으로 적었으므로, 이 행은 **"형식 바닥 비용 + 현재 구현 비용(메타 인코딩·쓰기 단위)이 섞여 있음"**으로 정확히 구분해야 한다.
2. **`E7a` (`verdict.md:36`) 및 `깨어나기` (`verdict.md:41`):** `E7a`는 벽시계 보정 정책(호스트 주기 오프셋 갱신)을 전제로 한 조건부 낭비이며, `깨어나기 약 230`은 원인이 `e10-remaining.txt`에서 이미 확인되었고 간격을 늘리면 사이클은 줄고 `ns`·지연이 느는 **맞바꿈** 성격이므로 `모름`과 구분해 적는 편이 정확하다.

**[처리담당]** 수용. 형식과 구현 비용이 섞였다고 고치고, E7a는 조건이 붙은 낭비, 깨어나기는 맞바꿈으로 옮겼다.

**[리뷰어 1차 재확인 (`91d28e0b`)]** `verdict.md:53-62` 반영 확인. **Resolved.**

### RV-563 (P3) — 수치·표기 정정 및 `rate=0` 결과 보강

**[리뷰어]**

1. **`verdict.md:29` 최대 처리량:** `e10-thr.jsonl` RAM 시제품 3회의 `n / file_s` (`2,000,000 / file_s`)는 `345.90`, `350.32`, `357.46만` → **`346 ~ 357만 건/s`**다(`358만`은 `file_s` 측정 전 넣은 워밍업 2,000건을 포함한 `records / file_s = 357.82만` 기준).
2. **`verdict.md:28` p99 순서:** 10만 건/s SSD 지금 p99는 `a=62, b=60 µs`이므로 다른 표와 같은 `a · b` 순 **`62 · 60 µs`**로 맞춘다.
3. **`rate=0` 대기 CPU 보강:** S2에서 강조한 "켜 두기만 해도 드는 CPU"의 `E10` 결과(독립 `/dev/shm` 확인: `56.5M → 26.8M cycles/s`, 절반 이하 감소)를 한 줄 보태면 Human 판단 자료가 더 완전해진다.

**[처리담당]** 수용. 세 곳을 고치고 넣었다.

**[리뷰어 1차 재확인 (`91d28e0b`)]** `verdict.md:28-32`(`62 · 60 µs`, `346 ~ 357만 건/s`, `56.5 → 26.8`) 및 `RV-559` 반영(`verdict.md:19,65-73`, 시제품 코드 미이식·새로 작성 원칙 포함) 모두 확인. **Resolved.**

## 6. 요청 4개 질문별 진단 요약

1. **시제품이 빼먹어서 빨라진 부분 및 「하지 않는 것」 누락:** 파일 쓰기·동기화·기록 수 일치 자체는 진짜이며 조작/누락은 없다. 다만 `verdict.md`에 빠진 생략 항목 5건(무결성·라우트 검증, 다중 생산자 공정 스케줄링, 배리어 `force` 플러시, `E7a` 고정 상수, `flush()` 뒤 링 반환 및 부분 실패 계약)과 `control`/`completion`/`host` 내부 결함이 확인됐으며(`RV-559`), 이를 제품화해도 증가폭은 약 +50~120 cyc/rec(10만 SSD `~1.30~1.35배`)로 추정된다.
2. **원자료 숫자·비율 일치 및 조건 편향:** `verdict.md`·`notes.md`의 모든 표 수치와 비율은 원자료와 일치한다(단, `357만` vs `358만`, `62 · 60` 순서 소정정 `RV-563`). 조건 측면에서는 `cycles`(1.26~1.30x) 대비 `ns`(1.47~1.52x) 격차의 원인(실효 클럭 15% 차이)과 SSD 2회 축소·`outside_cores > 0.5` 4행의 영향을 `verdict.md`에 투명하게 보강해야 한다(`RV-561`).
3. **분류 타당성 및 제품 이식 시 비용 증가:** 큰 틀의 분류(낭비 vs 맞바꿈 vs 형식)는 타당하나, `record -> MCAP` + `kernel: write` 안에 섞인 구현 비용(메타 `prost` 인코딩, 256건 쓰기 단위)을 순수 형식 바닥 비용과 구분해야 한다(`RV-562`). 제품화 시 예상 비용 증가는 위 #1과 같이 +50~120 cyc/rec 수준이다.
4. **한 스레드 구조에서 디스크 멈춤 시 나빠지는 점:** ① 2단 완충 → 입력 링 단독(`16,384 - 256` 슬롯: 10만 ~163 ms, 50만 ~32 ms) 축소, ② 호스트 루프 블로킹으로 **`shutdown(deadline)`의 `Progress::Incomplete` 시한 계약(`MS-013 §5.9`)**과 설정 변경·이벤트 마크 정지, ③ 다중 출력·네트워크 공존으로 핵심 경로 이원화 유지보수 비용(`RV-560`).

## 7. 1차 재확인 결과 (2026-12-26, `git diff fa2a752e..91d28e0b`)

- **종합 판정:** **Pass (`Resolved`)** — 기존 지적 5건(`RV-559`~`RV-563`) 모두 해결, 신규 `stall`·`slots` 측정 및 해시 검증 통과, 신규 지적 0건(다음 지적 번호 `RV-564` 유지).
- **1차 재확인 검증 경계:**
  - **직접 실행·확인:** `git diff fa2a752e..91d28e0b` 9개 파일 전수 확인, `sha-proto.txt` 18개 바이너리 `sha256sum` 100% 일치(`SHA_ALL_MATCH: True`), `wt-064p` `git diff`와 `prototypes.diff` 일치(제품 쪽 시제품 코드 변동 없음, 벤치 `SLOTS`/`DROP`만 추가), `stall.c`·`stall.py` 검토 및 `stall.jsonl`(56행)·`slots.jsonl`(12행) 독립 Python 재집계로 `verdict.md` 신규 수치 전수 대조 완료.
  - **미실행:** `stall.py`·`slots.jsonl` 재실행 및 SSD 재측정(요청 제약 및 원자료 독립 검증으로 충분).

## 8. 다음 액션

- `REV-130` 통과(`Resolved`) 완료. `verdict.md`를 근거로 Human에게 dot-logger 존속 여부 및 `TASK-065`(한 스레드 직접 경로 및 관리 스레드 설계안) 착수 여부를 확인받는다. (다음 신규 리뷰 `REV-131`, 다음 지적 `RV-564`.)
