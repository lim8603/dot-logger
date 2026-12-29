# REV-128 — TASK-062 S6 성능 공개 문서(`docs/performance.md`, `README.md`, `EV-196`) 독립 리뷰

| 항목 | 내용 |
|---|---|
| 일자 / 리뷰어 | 2026-12-26 / Gemini Neon (High) (독립 리뷰 전용 세션 `21e2bf2a`, `orca_session_id:21e2bf2a-1a78-4bfc-9e56-7d74aa6dcc29`) |
| 요청 | 개발 세션 `88b616f2`의 REV-128 성능 공개 문서 리뷰 요청(지적 번호 `RV-547`부터) |
| 대상 | 작업 트리 `/data/build/wt-s6`, 브랜치 `feature/task-062-s6`, `git diff 938479f7..024c9dad` ([docs/performance.md](../../../docs/performance.md), [README.md](../../../README.md), [CHANGELOG.md](../../../CHANGELOG.md), [verification_evidence.md](../verification_evidence.md#ev-196), [TASK-062.md](../../04_implementation/tasks/TASK-062.md), `perf_runs/task062-s6-2026-12-26/{out/,plan.md,s6.py,resume.py,sum.py}`) |
| 종합 판정 | **Pass** (1차 재확인 완료, `40016883` — 기존 `RV-547`~`RV-549` 3건 모두 해결, 신규 지적 0건) |
| 상태 | **Resolved** |

## 1. 요약정리

**측정 원자료(`out/`)의 무결성과 공정성, 외부 부하 검증(`load.jsonl`), `resume.py` 규칙 일치는 모두 통과이며 다시 잴 단계는 없다. 다만 공개 문서에서 원자료와 직접 어긋나는 숫자 2건(`RV-547`)과 `plan.md` 싣는 규칙 3·7 누락(`RV-548`)을 고친 뒤 공개해야 한다(P1 0, P2 2, P3 1).**

- **독립 재집계 및 측정 품질(통과):** `sum.py`를 쓰지 않고 `out/` 원자료 전체(`cmp-ssd.jsonl` 80행, `cmp-mem.jsonl` 40행, `net-most.jsonl` 12행, `file-most.jsonl` 3행, `query.txt` 126행, `lossless.jsonl` 82행, `lossless-result.jsonl` 14행, `load.jsonl` 830행)를 독립 Python 스크립트로 전수 재집계한 결과, 아래 `RV-547` 2곳을 제외한 모든 표 수치·비율(`72 %`, `59 %`)·십진 `MB/s`·지연·유실 건수(`next rate that lost records` 12건 전체)가 원자료와 일치한다.
- **재측정 필요 단계 없음(`load.jsonl` 전수 확인):** `A others`에서 `outside_cores > 0.5`인 7개 표본은 모두 Docker `rosbag2` 실행 구간(`cmp-ssd` 4개 + `cmp-mem` 3개)과 타임스탬프가 일치한다. `C`·`D`·`B resumed`는 `> 0.5`가 0개이며, `B lossless`의 2개(`05:50:45` 0.72, `06:11:51` 0.66)는 모두 단일 5초 표본(앞뒤 0.14~0.24)이고 해당 60 s 확인도 무손실 통과했다.
- **다른 로거 서술의 공정성(우수):** 첫 줄부터 "dot-logger is not the fastest logger"와 6/8위·높은 CPU·256 B 기본 창 `none held`를 솔직하게 밝히고, 옆 프로세스 `fdatasync` 비대칭·`tracing` 무버퍼 이유·`rosbag2` 저장부 단독/버퍼 0·단기/단일 생산자 한계를 균형 있게 적었다.
- **수정 필요 사항(P2 2건, P3 1건):**
  1. **`RV-547` (P2):** `1 KiB` 기본 창 실제 통과 속도는 원자료(`lossless.jsonl`·`lossless-result.jsonl`)상 **`57,499 rec/s`**인데 `docs/performance.md:107`에 `57,500 rec/s`로 적혔다. 또한 `docs/performance.md:201`은 각 단계 외부 CPU 중앙값이 `at most 0.1 cores`라고 적었으나 `load.jsonl`의 `B resumed` 단계(12표본) 중앙값은 **`0.20 cores`**다.
  2. **`RV-548` (P2):** `plan.md` 규칙 3(중앙값과 최소~최대 병기)과 달리 `docs/performance.md` `With more than it can send` 표의 네트워크 4행에 최소~최대 범위가 빠졌다. `plan.md` 규칙 7(README에 비교 표 1·무손실 표 1·조회 한 줄·링크)과 달리 `README.md`에 **조회 한 줄**과 무손실 표의 **60 s 3회 연속 통과** 조건이 빠졌고, `docs/performance.md:205`에는 `plan.md`의 SSD 상한 상향(`35·60 → 42·75 GB`)이 빠졌다.
  3. **`RV-549` (P3):** `docs/performance.md:15`의 `"three minutes"`(실제는 `three 60 s runs in a row`), `179`줄의 `"3 to 4 ms"`(`p32` SSD-cold는 `4.3 ms`, 최대 `4.9 ms`), 이진 크기(`MiB`) 옆 십진 속도(`MB/s`) 단위 기준 미표기, `README.md:330` `rosbag2` 최대 호출 `"about 0.7 ms"`(5회 최대 `1.2 ms`)를 다듬는다.

### 검증 경계 (확인한 것 vs 확인하지 않은 것)

- **직접 실행 확인:**
  - `out/` 원자료 전체(`cmp-ssd.jsonl`, `cmp-mem.jsonl`, `net-most.jsonl`, `file-most.jsonl`, `query.txt`, `lossless.jsonl`, `lossless-result.jsonl`, `load.jsonl`) 독립 Python 재집계 및 타임스탬프 교차 대조.
  - `python3 /data/build/wt-s6/scripts/check-integration-surface.py --no-run` — Pass (`facade named items: 53/60`, `README recipe blocks: 1`, `NFR-008 integration guard: Pass`).
  - `git diff 938479f7..024c9dad` 전체(`docs/performance.md`, `README.md`, `CHANGELOG.md`, `EV-196`, `TASK-062.md`, `plan.md`, `s6.py`, `resume.py`, `sum.py`, `out/env.txt`, `out/sha.txt`, `out/progress.txt`) 정적 대조.
- **확인하지 않은 것(미실행):**
  - 성능 재측정(요청 제약에 따라 미실행) 및 `cargo test` 전체 실행(문서·원자료만 변경, 제품 코드 변경 없음).

## 2. 파일 변경표

| 구분 | 파일 | 내용 |
|---|---|---|
| 생성 | 이 리뷰 문서 | REV-128 판정과 근거 (`project_state.md`는 리뷰 문서 단일 커밋 요청에 따라 미수정) |
| 검토(생성) | [docs/performance.md](../../../docs/performance.md) | 영문 성능 공개 문서 |
| 검토(수정) | [README.md](../../../README.md), [CHANGELOG.md](../../../CHANGELOG.md), [verification_evidence.md](../verification_evidence.md#ev-196), [TASK-062.md](../../04_implementation/tasks/TASK-062.md), [plan.md](../perf_runs/task062-s6-2026-12-26/plan.md), [s6.py](../perf_runs/task062-s6-2026-12-26/s6.py) | 요약·문서화 항목·EV-196·SSD 상한 상향 |
| 검토(생성) | `perf_runs/task062-s6-2026-12-26/{resume.py,sum.py,out/*}` | 이어 재기 스크립트, 집계 스크립트, 본 측정 원자료 12개 파일 |

## 3. 클래스(타입) 변경표

문서·스크립트·원자료 변경 범위로 제품 코드 타입 변경은 없다.

## 4. 리뷰 포인트

| ID | 중요도 | 위치·계약 | 문제 요약 | 처리 제안 | 처리담당 판정 | 상태 |
|---|---|---|---|---|---|---|
| RV-547 | P2 | [docs/performance.md:107, 201](../../../docs/performance.md#L107) | 원자료와 직접 어긋나는 수치 2건: ① `1 KiB` 기본 창 실제 통과 속도는 `lossless.jsonl`·`lossless-result.jsonl` 모두 `57,499 rec/s`인데 `57,500 rec/s`로 기재됨. ② `load.jsonl`의 `B resumed` 단계(12표본) `outside_cores` 중앙값은 `0.20 cores`인데 *"at most 0.1 cores at the median of each stage"*로 기재됨 | `57,500` → `57,499`로 정정하고, `201`줄을 본 실행 단계(최대 `0.1 cores`)와 `B resumed`(`0.2 cores`)를 구분해 원자료와 일치시킨다 | 수용 | Resolved |
| RV-548 | P2 | [docs/performance.md:145-153, 205](../../../docs/performance.md#L145-L153), [README.md:315-356](../../../README.md#L315-L356), [plan.md:60, 64](../perf_runs/task062-s6-2026-12-26/plan.md#L60) | ① `plan.md` 규칙 3과 달리 `docs/performance.md` `With more than it can send` 표의 네트워크 4행에 3회 최소~최대 범위가 빠졌다. ② `plan.md` 규칙 7과 달리 `README.md`에 조회 한 줄이 빠졌고, 무손실 표에 60 s 3회 연속 통과 기준도 빠졌다. ③ `docs/performance.md:205`에 SSD 상한 상향(`35·60 → 42·75 GB`) 변경이 빠졌다 | `With more than it can send` 표에 3회 범위를 추가하고, `docs/performance.md:205`에 SSD 상한 상향을 덧붙인다. `README.md`에 60 s 3회 연속 기준과 조회 요약 한 줄을 추가한다 | 수용 | Resolved |
| RV-549 | P3 | [docs/performance.md:15, 107-112, 179](../../../docs/performance.md#L15), [README.md:330](../../../README.md#L330), [CHANGELOG.md:41-47](../../../CHANGELOG.md#L41-L47) | ① `performance.md:15` `"for three minutes"`(실제는 `three 60 s runs in a row`). ② `179`줄 `"3 to 4 ms"`(`p32` SSD-cold는 `4.3 ms`, 최대 `4.9 ms`). ③ `1 MiB` 행 `640 rec/s (671 MB/s)` 등 이진 크기와 십진 `MB/s` 혼용 설명 부재. ④ `README.md:330` `rosbag2` 최대 호출 `"about 0.7 ms"`(5회 최대 `1.2 ms`). ⑤ `CHANGELOG.md` `Documentation`에 `profiling` off 전환 메모 보강 권장 | `three 60 s runs in a row`, `3 to 5 ms`(또는 `3 to 4.3 ms`), `MB/s = 10^6 B/s` 한 줄 주석, `0.7 ms median (up to 1.2 ms)`로 다듬고 `CHANGELOG.md`에 `profiling` off 변경을 짧게 보탠다 | 수용 | Resolved |

## 5. 상세 내역

### RV-547 (P2) — `docs/performance.md` 원자료 수치 불일치 2건

**[리뷰어]**

1. **`1 KiB` 기본 창 속도 (`docs/performance.md:107`):**
   - `out/lossless.jsonl` 및 `out/lossless-result.jsonl`: `{"mode": "net", "profile": "size:1024", "window": 128, "passes": 1, "rate": 57499, "state": "ok"}`. `50000 * 1.15`의 부동소수 절사로 하네스에 실제 전달해 60 s 통과한 값은 **`57,499 rec/s`**다(`progress.txt`의 요약 줄 `57500.0`만 반올림 표시됨). `docs/performance.md:107`의 `57,500 rec/s`를 **`57,499 rec/s`**로 정정해야 원자료와 맞는다(`57499 × 1024 / 10^6 = 58.88 → 58.9 MB/s`는 동일).
2. **`load.jsonl` 단계별 외부 CPU 중앙값 (`docs/performance.md:201`):**
   - `out/load.jsonl` 830행의 단계별 `outside_cores` 중앙값: `A others` `0.04` (120행), `C most` `0.10` (9행), `D read back` `0.06` (4행), `B lossless` `0.08` (685행), **`B resumed` `0.20` (12행, 최대 `0.21`)**.
   - `docs/performance.md:201`은 *"at most 0.1 cores at the median of each stage"*라고 적어 `B resumed`의 `0.20 cores`와 어긋난다. *"at most 0.1 cores at the median of each main stage (0.2 cores during the resumed cell)"*처럼 원자료와 정확히 맞춘다.

**[처리담당]** 수용. 57,499로 고치고, 밖의 CPU는 이어 잰 칸의 0.2코어를 따로 적었다.

**[리뷰어 1차 재확인 (`40016883`)]** `docs/performance.md:97` (`57,499 rec/s`)와 `196-198`줄 (`at most 0.1 cores at the median of each stage (0.2 while the stopped cell below was finished)`) 모두 `out/` 원자료와 일치함을 확인했다. **Resolved.**

### RV-548 (P2) — `plan.md` 싣는 규칙 3·7 및 계획 변경 고지 누락

**[리뷰어]**

1. **규칙 3 (최소~최대 범위, `docs/performance.md:145-153`):** `With more than it can send` 아래 `file alone`에는 `(1.68–1.74)` 범위가 있으나 표의 4행에는 중앙값만 있다. 3회 원자료 범위는 `256 B / 512`: `417,381–437,753`, `1 KiB / 512`: `460,678–470,900`, `4 KiB / 128`: `169,816–175,304`, `4 KiB / 512`: `246,323–254,246` rec/s다. 표에 함께 싣는 것이 규칙 3과 일치한다.
2. **규칙 7 (`README.md:315-356`):** `plan.md` 규칙 7은 *"README에는 비교 표 하나, 무손실 표 하나, 조회 한 줄과 링크만 둔다"*고 정했다. 현재 `README.md`에는 조회 수치 한 줄이 없고, 무손실 표에도 `docs/performance.md`의 핵심 조건인 **"three 60 s runs in a row"**(이전 0.2.0 README의 1회 통과 표와 수치가 달라진 이유)가 적혀 있지 않다.
3. **계획 대비 변경 고지 (`docs/performance.md:203-206`):** `plan.md:23`과 `EV-196`에는 SSD 상한을 `35·60 GB → 42·75 GB`로 늘린 변경이 기록됐지만 `docs/performance.md:205`에는 `file-net 64 KiB` 이어 재기만 적혀 있다. 한 문장으로 함께 밝혀 두면 계획 대비 변경이 빠짐없이 투명해진다.

**[처리담당]** 수용. 최대 수신 표에 3회의 최소 ~ 최대를 넣었다. README에 조회 한 줄과 「60 s 실행 3번 연달아」 기준을 넣었다. SSD 상한을 시작 전에 늘린 것을 문서에 밝혔다.

**[리뷰어 1차 재확인 (`40016883`)]** ① `docs/performance.md:140-143` 4행의 최소~최대 범위가 `out/net-most.jsonl` 원자료와 1자리까지 일치한다. ② `README.md:340-341`의 `in three 60 s runs in a row`와 `352-353`줄의 조회 요약(`0.3 to 0.7 µs` 페이지, `0.3 to 0.4 µs` 열기)이 `out/query.txt`의 256 B SSD-cold 중앙값(`284–683 ns`, `349–419 ns`)과 정확히 일치한다. ③ `docs/performance.md:201-204`에 SSD 상한 상향(`35·60 → 42·75 GB`)이 명시됐다. **Resolved.**

### RV-549 (P3) — 독자 오해 소지 표현 및 단위·범위 정밀화

**[리뷰어]**

1. **`docs/performance.md:15`:** *"of 256 B, no rate tried held for three minutes"* → 연속 3분(180 s)이 아니라 `three 60 s runs in a row`다(`103`줄과 일치하게 수정).
2. **`docs/performance.md:179`:** *"A range of 1 ms in an open snapshot of about 400,000 records then takes 3 to 4 ms."* → `out/query.txt`에서 `p32` SSD-cold(384,000건)는 중앙값 `4.3 ms`(최대 `4.9 ms`)이므로 `3 to 5 ms`(또는 `3 to 4.3 ms`)가 정확하다.
3. **단위 구분 (`docs/performance.md:107-112`):** `1 MiB` 행의 `640 rec/s (671 MB/s)`처럼 이진 단위(`KiB`, `MiB`)와 십진 `MB/s`(`10^6 B/s`)가 함께 쓰이므로 표 아래에 `MB/s uses 10^6 bytes` 한 줄을 두면 독자가 계산 오류로 오해하지 않는다.
4. **`README.md:330` 각주 2:** `rosbag2`의 *"longest calls took about 0.7 ms"*는 5회 중앙값(0.71 ms)이며 최대는 `1.2 ms`(`696–1,213 µs`)다. *"0.7 ms median, up to 1.2 ms"*로 적으면 `docs/performance.md`와 완전히 맞는다.
5. **`CHANGELOG.md:43-47`:** 새 측정이 `profiling` off 기준이라는 한 마디를 덧붙이면 이전 README 표와의 비교 시 오해를 줄인다.

**[처리담당]** 수용. 다섯 가지 모두 고쳤다. CHANGELOG에는 옛 표와 새 표가 확인 횟수와 계측 유무가 달라 줄끼리 비교할 수 없다고 적었다.

**[리뷰어 1차 재확인 (`40016883`)]** `docs/performance.md`(`18`줄 `three 60 s runs in a row`, `91`줄 `MB/s` 기준, `168`줄 `of 256 B then takes 3 to 5 ms`), `README.md:333-334`(`0.7 ms at the median and up to 1.2 ms`), `CHANGELOG.md:46-48`(확인 횟수 및 `profiling` 계측 유무 차이 명시) 5개 항목 모두 반영 및 원자료 일치 확인. **Resolved.**

## 6. 요청 5개 항목별 검증 요약

1. **원자료 독립 재집계:** `RV-547` 2건(`57,500` vs `57,499`, `B resumed` `0.20` vs `0.1`)을 제외한 모든 표·본문 수치, 비율(`71.85% → 72%`, `58.88% → 59%`), `next rate that lost records` 12건, `query.txt` 8행(`Open and page`는 표의 `Open + Page` 합으로 일관, 실행별 합 중앙값과 ±1~4 ns 이내), `file-most`·`net-most`가 모두 원자료와 일치함을 확인.
2. **`plan.md` 규칙 및 `resume.py` 일치:** `resume.py`는 `s6.py`에서 중단된 바로 다음 스텝(`1935 × 1.15² × 0.95 = 2,431`)부터 남은 5회를 동일한 `hoff`·`rest()`·`cgroup`·`flock`·`watch()`·`lossless` 판정으로 이어 쟀으며 규칙 위반이 없다. 다만 규칙 3(C 표 범위)·규칙 7(README 조회 한 줄)·상한 변경 명시는 `RV-548`로 보완 필요.
3. **`load.jsonl` 재측정 필요 여부:** **재측정 필요 단계 없음.** `A others`의 `> 0.5` 7개는 모두 Docker `rosbag2` 실행 구간(`cmp-ssd` 4개 + `cmp-mem` 3개)으로 타임스탬프가 확인됐고, `C`·`D`·`B resumed`는 0개, `B lossless`의 2개는 단일 5초 표본(연속 15초 미만)이며 해당 60 s 실행도 통과했다.
4. **타 로거 공정성:** `dot-logger`에 불리한 사실(6/8위, CPU 2번째 높음, 256 B 기본 창 `none held`)과 타 로거에 유리한 비대칭(옆 프로세스 `fdatasync` CPU 미산입·비차단), `tracing` 무버퍼 이유, `rosbag2` 조건, 단기·단일 생산자 한계가 모두 정직하게 기술됐다.
5. **옛 `README.md` 삭제 내용 대조:** 옛 README의 긴 네트워크 설명 중 핵심 결론("CPU가 아니라 128건 창이 결정", "과포화 최대치", "옛 200,400건/s·바쁜 PC 15~25% 유실", "파일 단독 SSD 속도")은 모두 `docs/performance.md`로 누락 없이 이관됐다. `README.md` 요약에 조회 한 줄과 60 s 3회 연속 조건만 보강하면(`RV-548`) 상세 문서와 완벽히 정렬된다.

## 7. 1차 재확인 결과 (2026-12-26, `git diff b712196c..40016883`)

- **종합 판정:** **Pass (`Resolved`)** — 기존 지적 3건(`RV-547`, `RV-548`, `RV-549`) 모두 해결, 신규 지적 0건(다음 지적 번호 `RV-550` 유지).
- **직접 실행 검증:**
  - `git diff b712196c..40016883` 전수 대조(`REV-128`, `CHANGELOG.md`, `README.md`, `docs/performance.md` 4개 문서만 변경, 제품 코드·시험·원자료 변경 없음).
  - 새로 추가된 `README.md:352-353` 조회 수치(`0.3 to 0.7 µs`, `0.3 to 0.4 µs`)와 `docs/performance.md:140-143` 4행 범위를 `out/query.txt`·`out/net-most.jsonl` 원자료와 대조 확인.
  - `docs/performance.md` 헤딩 앵커(`#compared-with-other-loggers`, `#network-output-without-a-loss`) 일치 확인.
  - `python3 /data/build/wt-s6/scripts/check-integration-surface.py --no-run` 재실행 — **Pass** (`facade named items: 53/60`, `README recipe blocks: 1`, `NFR-008 integration guard: Pass`).
- **미실행:** 성능 재측정 및 `cargo test` 전체 실행(문서만 변경, 제품 코드 변경 없음).

## 8. 다음 액션

- `REV-128` 통과(`Resolved`) 완료. 사용자 확인 후 공개(`develop` 머지 및 푸시) 절차로 진행한다. (다음 신규 리뷰 번호 `REV-129`, 다음 지적 번호 `RV-550`.)
