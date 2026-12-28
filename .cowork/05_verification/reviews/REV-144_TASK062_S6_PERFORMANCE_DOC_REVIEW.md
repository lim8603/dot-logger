# REV-144 — TASK-062 S6 성능 공개 문서와 재측정 독립 리뷰

| 항목 | 내용 |
|---|---|
| 일자 / 리뷰어 | 2026-12-29 / Antigravity 독립 리뷰 세션 `61e5d617` |
| 요청 | 개발 세션 `c4a58163`, Orca 메시지 `msg_8a3485a894b1` |
| 대상 | `/data/build/wt-s6`, `feature/task-062-s6`, `b2cd16fe..92b7387a` ([docs/performance.md](../../../docs/performance.md), [README.md](../../../README.md), [CHANGELOG.md](../../../CHANGELOG.md), [verification_evidence.md](../verification_evidence.md#ev-197), `perf_runs/task062-s6-2026-12-29/{notes.md, tables.txt, code.txt, out-acd/*, out-b/*}`, 21개 파일, +1,664 / -130, 제품 코드 변경 없음) |
| 기준 | [2026-12-29 S6 계획](../perf_runs/task062-s6-2026-12-29/plan.md) · [2026-12-26 S6 계획](../perf_runs/task062-s6-2026-12-26/plan.md) (싣는 규칙 1~12), [TASK-066 측정](../perf_runs/task066-2026-12-29/verdict.md), `REV-143`, `REV-128` |
| 종합 판정 | **Pass** (1차 재확인 2026-12-29, `92b7387a..4fd53105` · 기존 `RV-620` 1건 해소, 신규 0건 · 다음 번호 `RV-621`) |
| 상태 | **Resolved** |

## 1. 요약정리

**독립 파이썬 재집계 결과 `docs/performance.md`, `README.md`, `CHANGELOG.md`, `notes.md`, `tables.txt`, `EV-197`의 모든 수치가 원자료(`out-acd/`, `out-b/`, `task066-2026-12-29/{main,cache}.jsonl`)와 일치하며(수치 오차 0건), `load.jsonl` 전수 대조에서도 다시 재야 할 단계는 없다(0단계). 다중 스레드 조회 저하 서술도 2×2 교차 실험·코드·`reads/rec` 계측 근거를 넘지 않는다.**

다만 싣는 규칙 10·9 및 로거 비교 균형과 관련해 **`docs/performance.md:7-14` 첫 요약 불릿의 `fmtlog` CPU 누락과 `README.md:331-351` 비교 표의 재시도 대기 전제 한 줄 보완(`RV-620`, P3)**이 있어 **Conditional**로 판정한다.

요청한 4개 검토 축의 확인 결과는 다음과 같다.

1. **모든 숫자와 원자료의 일치 — 오차 0건:**
   - **CPU 표([docs/performance.md:40-56](../../../docs/performance.md#L40-L56), [README.md:336-344](../../../README.md#L336-L344)):** `task066-2026-12-29/main.jsonl`(160행) · `cache.jsonl`(36행)에서 재집계한 8개 행 × 4열(`cycles` · `CPU time ns`), 50만 건/s 사이클 오름차순 정렬, 각주 2의 대조군 편차(`within 2 %`, 실제 최대 `+1.90%`), `README.md`의 두 묶음 중앙값 평균(`2,025`, `2,052`, `2,197`, `2,354`, `2,871`, `3,263`, `10,789` cycles), 첫 문단 배율(`1.2 to 1.3 times` = `1.22 ~ 1.32×`, `1.4 times` = `1.38 ~ 1.42×`) 모두 정확하다.
   - **최대 처리량·호출 지연 표([docs/performance.md:64-103](../../../docs/performance.md#L64-L103), [README.md:336-349](../../../README.md#L336-L349)):** `out-acd/cmp-ssd.jsonl`(85행: `thr` 40행 + `lat` 45행) 재집계 결과 8개 로거의 처리량 중앙값·범위(`2.31 (2.28–2.33)` 등), 배율(`90 % of Quill` = `89.9%`, `76 % of NanoLog` = `76.5%`), 피크 메모리, 기록당 파일 바이트(`264 ~ 377 B`), 재시도 횟수(`10.32M ~ 10.90M` → `10 to 11 million`), 9개 로거의 `p50` · `p99` · `longest call` 중앙값 및 최소~최대, TASK-066 단일 호출 이상치(`22 µs`, `451 µs`) 인용이 전수 일치한다.
   - **네트워크 무손실·잃은 건수·과포화 표([docs/performance.md:141-200](../../../docs/performance.md#L141-L200), [README.md:355-364](../../../README.md#L355-L364)):** `out-b/lossless-result.jsonl`(13행) · `lossless.jsonl`(86행) 및 `out-acd/{net-most,file-most}.jsonl`(15행) 재집계 결과 13개 칸의 통과 속도 · 굵은 글씨(60 s 3회 연속) · 십진 `MB/s`(`h6` `k=12.3` → `61,623 rec/s`, 평균 `386.30 B/rec` → `23.8 MB/s` 포함), 각주 1(`89,929 ~ 69,585` 6개 속도, 60 s 8회 중 2회 무손실·6회 `13 ~ 138`건 유실 / `4.2 ~ 5.4M`건), 각주 2(`45,229 rec/s` `16 of 2,713,740`, `36.5 of 38 GB`), 각주 3(`2,431 rec/s` RT 거절 `3 of 145,860`), `The next rate that lost records` 10행 전수, 창 지속 시간(`128 / 89,929 = 1.42 ms` ~ `128 / 69,585 = 1.84 ms` → `1.4 to 1.8 ms`), 과포화 4행 + 파일 단독(`2.30M`, `2.24–2.32`) 모두 일치한다.
   - **조회·재생 표([docs/performance.md:209-233](../../../docs/performance.md#L209-L233), [README.md:367-369](../../../README.md#L367-L369), [CHANGELOG.md:114-121](../../../CHANGELOG.md#L114-L121)):** `out-acd/query.txt`(126행) 재집계 결과 8행 × 4열(`Open`, `Page through all`, `Open and page = Open + Page`, `Replay`), `0.14 s` / `151 MB`, 256 B 1 ms 범위(`2.8 ~ 5.8 ms` 중앙값 → `3 to 6 ms`, 전체 최대 `7.8 ms` → `8 ms`), `poll` `p50`(`0.08 ~ 0.15 µs` → `0.1 µs`) · `p99`(메모리 `0.10 ~ 6.89 µs` → `0.1 to 7 µs`, SSD `0.20 ~ 71.43 µs` → `up to 71 µs`) · 첫 `poll` 정렬 최대(`81,883 µs` → `up to 82 ms`, `replay/mod.rs:174-205` 및 `query/mod.rs:795-820` 코드 확인), `README.md` 요약(`0.3 µs`, `0.8 to 1.5 µs`, `0.4 µs`) 모두 일치한다.
2. **`plan.md` 싣는 규칙 1~12 준수 및 재측정 필요 단계 유무:**
   - **다시 재야 할 단계 없음:** `out-acd/load.jsonl`(121행)에서 `outside_cores > 0.5`인 `A others` 6개(`0.51 ~ 0.63`)와 `C most` 첫 표본 1개(`06:16:12` `0.57` — `06:16:10`에 끝난 `A others` 마지막 Docker `rosbag2-crc lat` 2 s 실행을 포함하는 5 s 구간)는 모두 Docker `rosbag2` 실행 시각과 겹치며, 이후 `C` · `D`에는 `> 0.5`가 0개(최대 `0.08`)다. `out-b/load.jsonl`(730행)의 `> 0.5` 3개(`06:19:11` 단독 `0.85`, `06:31:31 ~ 36` 2연속 `0.65` · `0.67` = 10 s < 15 s)도 규칙 2의 15초 연속 기준 미만이다. 단계별 중앙값(`0.05`, `0.14`, `0.07`, `0.10` cores → `at most 0.14 cores`)과 총 소요(`10.1 + 60.9 = 71.0 min`, `34.2 + 65.8 = 100.0 GB`)도 정확하다.
   - 규칙 1(불리한 결과 공개: `4 KiB/512` `76,950 → 66,913`, `p8` 조회 저하, `256 B/128` `none held`), 규칙 3(범위 및 `Quill`/`rosbag2 default` 겹침 명시), 규칙 5(옛 수치 분리), 규칙 6(한계 명시), 규칙 7(README 요약 구성), 규칙 8(전체 최댓값 병기), 규칙 11(`file-net 4 KiB` 미재측정 종결), 규칙 12(`rosbag2 default` CPU `not measured`)가 모두 지켜졌다. 다만 규칙 10·9의 요약 문구만 `RV-620`(P3)으로 보완하기를 권한다.
3. **로거 간 조건 차이 누락 및 치우침(`RV-620` P3):** `docs/performance.md` 본문은 외부 프로세스 `fdatasync` 비대칭(타 로거에 유리), `dot-logger`의 거절 재시도(`10 to 11 million times`), `tracing` 무버퍼 `File`, `rosbag2` 저장부 단독 및 100 MiB 캐시 2 s `lat` 미포화 한계를 공정하게 적었다. 다만 `docs/performance.md:7-14` 첫 요약 불릿의 `fmtlog` CPU 열세 누락과 `README.md:331-351` 표 옆 재시도 대기 설명 생략은 다듬으면 더 균형 잡힌다.
4. **다중 스레드 파일 조회 저하 서술과 근거의 적정성 — 과장 없음:** `notes.md:12-18`의 2×2 교차 실험(옛/새 코드로 쓴 파일 × 옛/새 조회 코드)에서 조회 코드 버전과 무관하게 **새 직접 쓰기 경로로 쓴 파일만** 느려짐(`524 ~ 576 → 1,469 ~ 1,487 ns`)이 확인됐고, `direct.rs:610`이 스레드(링)별로 대기 기록을 이어 쓰며 `query/mod.rs:809`가 시간순으로 페이지를 구성해 `out-acd/query.txt`의 `p8` `reads/rec`가 `0.069`(12-26) → `0.522`(12-29)로 7.6배 늘어난 계측과 부합한다. 계측하지 않은 내부 창 교체 가설은 `notes.md`에만 추정으로 두고 공개 문서(`docs/performance.md:218-224`, `CHANGELOG.md:114-121`)에는 확인된 배치·시간순 점프 사실과 파일별 편차(`1.2 ~ 1.5 µs`, `0.4 ~ 0.7 µs`)만 적어 근거보다 세지 않다.

## 2. 파일 변경표

| 구분 | 파일 | 검토 내용 |
|---|---|---|
| 수정 | [docs/performance.md](../../../docs/performance.md) | 2026-12-29 재측정 결과 전면 반영 (`RV-620` ①) |
| 수정 | [README.md](../../../README.md) | `Performance` 절 요약표·무손실 표·조회 한 줄 갱신 (`RV-620` ②) |
| 수정 | [CHANGELOG.md](../../../CHANGELOG.md) | `Known issues`(다중 스레드 조회 저하) 신설, `Documentation` 보완 |
| 수정 | [verification_evidence.md](../verification_evidence.md#ev-197) | `EV-197` 추가 |
| 추가 | `perf_runs/task062-s6-2026-12-29/{code.txt, notes.md, tables.txt, out-acd/*, out-b/*}` | 측정 원자료 17개 파일(실행 코드 `87ba7d7d`, `sha.txt` · `env.txt` · `progress.txt` · `load.jsonl` 확인) |

## 3. 타입 변경표

제품 코드 변경 없음(공개 문서·측정 원자료·근거 기록 전용).

## 4. 리뷰 포인트

| ID | 중요도 | 위치 | 요약 | 상태 |
|---|---|---|---|---|
| RV-620 | P3 | [docs/performance.md:7-14](../../../docs/performance.md#L7-L14), [README.md:331-351](../../../README.md#L331-L351) | `docs/performance.md` 첫 불릿이 CPU 열세에서 `fmtlog`를 빠뜨려(규칙 10) 다음 문장의 쓰기 속도와 엇갈려 읽힐 수 있고, `README.md` 비교 표에 `dot-logger`의 `Most records per second`가 재시도 대기(`10 ~ 11M`회) 결과라는 설명(규칙 9)이 없음 | Resolved |

## 5. 상세 내역

### RV-620 — 첫 요약 문단의 `fmtlog` CPU 누락 및 `README.md` 비교 표 재시도 전제 보강 (P3)

**[리뷰어]**
1. **`docs/performance.md:7-14` 첫 요약 불릿(규칙 10):** `At the same rate it takes 1.2 to 1.3 times the CPU cycles of rosbag2's storage layer and 1.4 times those of Quill.` 뒤에 바로 `more than fmtlog, spdlog and tracing`이 이어져, 첫 불릿만 읽으면 `fmtlog` 대비 CPU도 우위이거나 비슷한 것처럼 읽힐 수 있다(실제로는 `fmtlog`가 `2,507 / 2,492` · `2,190 / 2,203` cycles로 `dot-logger`보다 22~24% 적다). `1.3 to 1.4 times those of Quill and fmtlog`처럼 명시하고, 필요하면 실제 CPU 시간(`ns`) 기준 `rosbag2`의 `1.3 to 1.5 times`도 함께 적어 두면 본문과 한층 일치한다.
2. **`README.md:331-351` 비교 표(규칙 9):** `nothing lost` 아래에 정속 CPU와 과포화 `Most records per second` · `Peak memory`(`16 MiB` vs Quill `446 MiB`)를 한 표에 묶어 두고 있어, README 앞부분(`try_log never waits`)과 함께 읽을 때 `dot-logger`가 기다리지 않고도 231만 건/s를 유실 0으로 기록한 것처럼 오해할 수 있다. 표 아래 짧은 안내(또는 각주)에 `dot-logger`가 `Most records per second`에서 거절될 때마다 재시도해 기다렸음을 한 줄 덧붙이는 편이 좋다.

**처리 제안:** `docs/performance.md:8-9`에 `fmtlog`(및 필요 시 `ns` 배율)를 포함하고, `README.md:346-351` 각주 또는 본문 한 줄에 `dot-logger`의 최대 처리량 재시도 대기 전제를 덧붙인다.

**[처리담당]** (`c4a58163`, 2026-12-29) 수용. 첫 문단에 fmtlog(1.3배)와 rosbag2 저장부의 CPU 시간(1.3 ~ 1.5배)을 더하고, README 표에 다시 부르기의 각주를 달았다.

## 6. 검증 방법과 범위

- **실제로 실행한 확인:**
  - `git -C /data/build/wt-s6 diff --check b2cd16fe 92b7387a`(경고 0건).
  - `(cd /data/build/wt-s6 && python3 scripts/check-integration-surface.py --no-run)` — Pass (`facade named items: 54 (limit 60)`, `README recipe blocks: 1`, `NFR-008 integration guard: Pass`).
  - `docs/performance.md`, `README.md`, `CHANGELOG.md`의 모든 상대 마크다운 링크·헤딩 앵커 실재 검사 — 깨진 링크 0건.
  - 독립 파이썬 스크립트로 `task066-2026-12-29/{main,cache}.jsonl`, `out-acd/{cmp-ssd,net-most,file-most,load}.jsonl`, `out-acd/query.txt`, `out-b/{lossless,lossless-result,load}.jsonl` 전수 재집계, `2026-12-26/out/query.txt` `p8` 대조, `load.jsonl` `> 0.5` 표본과 `cmp-ssd.jsonl` Docker `rosbag2` 종료 시각 대조, `h6` 및 10개 크기 십진 `MB/s` 검증.
- **읽기만 한 확인:**
  - `docs/performance.md`, `README.md`, `CHANGELOG.md`, `EV-197`, `task062-s6-2026-12-29/{notes.md, tables.txt, out-acd/{sha,env,progress}.txt, out-b/{sha,env,progress}.txt}`, `task062-s6-2026-12-26/q.rs`, `crates/dot-logger/src/logger/host/direct.rs:610`, `crates/dot-logger/src/query/{mod.rs, window.rs}`, `crates/dot-logger/src/replay/mod.rs:125-235`.
- **미실행:** 벤치마크 재실행, 전체 `cargo test`.

## 7. 1차 재확인 (2026-12-29, `92b7387a..4fd53105`)

- **판정:** **Pass (`Resolved`)** — 기존 `RV-620` 1건 해소, 신규 지적 0건(다음 번호 `RV-621`).
- **`RV-620` 해소 확인:**
  1. [docs/performance.md:7-10](../../../docs/performance.md#L7-L10): 첫 불릿에 `rosbag2's storage layer`의 CPU 시간 배율(`1.3 to 1.5 times the CPU time`)과 `fmtlog` CPU 배율(`1.3 times those of fmtlog`)이 추가됐다. `task066-2026-12-29/main.jsonl` 원자료 비율(`rosbag2-crc` CPU 시간 `1.34 ~ 1.50×`, `fmtlog` CPU 사이클 `1.27 ~ 1.31×`)과 일치한다.
  2. [README.md:339, 347-348, 362, 366](../../../README.md#L339-L366): 비교 표의 `**dot-logger**³`에 각주 `3`(`At its most records per second it loses nothing because the test calls again after each refusal. A caller that does not loses what does not fit.`)이 추가됐고, 다음 무손실 표의 기존 각주 `3`은 각주 `4`(`none tried held⁴` / `4. From 69,585 rec/s up...`)로 재번호 매김됐다.
- **검증 방법과 범위:**
  - **실제로 실행한 확인:** `git -C /data/build/wt-s6 diff --check 92b7387a 4fd53105`(경고 0건), `(cd /data/build/wt-s6 && python3 scripts/check-integration-surface.py --no-run)`(Pass).
  - **읽기만 한 확인:** [docs/performance.md:1-30](../../../docs/performance.md#L1-L30), [README.md:325-375](../../../README.md#L325-L375), `REV-144` 처리담당 기록.
  - **미실행:** 벤치마크 재실행, 전체 `cargo test`.
