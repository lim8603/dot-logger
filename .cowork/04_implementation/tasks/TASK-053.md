# TASK-053 — MS-013 단계 5: 무손실 최대 처리량 측정·공개, H6 확정

| 항목 | 값 |
|---|---|
| Intent / Milestone | INT-001 / [MS-013](../milestones/MS-013.md) 단계 5 |
| Story | US-001·004 |
| 요구사항 | NFR-009, H6 — [TC-015](../../05_verification/test_case.md#tc-015--출력-구성네트워크-전용전송-스위치) 5단계 |
| 설계 | MS-013 §8.2 |
| ADR | [ADR-017](../../03_design_artifacts/adrs/ADR-017_output_model_copy_observer.md) |
| 담당 | AI |
| 상태 | In Progress(2026-12-19 착수) |
| 마지막 갱신일 | 2026-12-19 |
| 다음 액션 | S2 Done — REV-104 Closed(2026-12-20, 1차 재확인 Pass, 브랜치 CI `50546171058` 19/19, EV-173) → main 반영 판단 → TASK-058(기본 수신 창 128) → S3(H6 확정 방법 Human 결정 포함) |
| 의존 | TASK-052 |
| 예상 소요 | 3~4 인일 + 실행 1~2시간(TASK-048 S6 재산정 2026-11-29: K14 네트워크 기록당 비용 분해, legacy tap 기준선은 EV-143에 있음) |

## 작업 단계

| 단계 | 목표 | 종료 상태 | 상태 |
|---|---|---|---|
| S0 | MS-013 상태기계 그림 | core·발행 셀·네트워크·tap의 `Closed` AND, 명령 셀, hub 기록 상태, 구독 상태를 Mermaid 상태 그림으로 그려 MS-013 §5.6·§5.9 기존 표에 연결(새 표 아님). 측정 구간(S1 관측점)을 이 그림의 전이에 맞춘다 — 2026-12-18 「TASK-052 뒤 정리 후보」 ② 판단(Human 「권고대로」) | **Done**(2026-12-19 `2ec7d32` — MS-013 §5.11 그림 5개, 문서·코드 불일치 6건 기록; REV-103 Closed, [EV-172](../../05_verification/verification_evidence.md#ev-172)) |
| S1 | 측정 하네스 | 공통 관측점 4개(legacy tap·새 경로), 새 경로 관측점(L1 `observed`·L3 `offered`·링·구독 큐 길이), 무손실 판정 자동화(손실 계수 0·큐 60 s 기울기 ≤ 0), 기록당 비용 분리. 짧은 시험 실행으로 하네스 검증. REV-084 반영: **생성·수락·완료(파일)·수신을 독립 집계**하고 logger 종료 뒤 배출까지 관측을 닫지 않음(spike `tap_baseline`은 수락 = 생성으로 합치고 종료 전에 닫았음 — RV-274), 채널을 합친 입력 순서를 한 생성기가 정함·포화에서 크기 비율 기록, 60 s 동안의 파일 완료율을 직접 측정하고 `Shutdown::is_success()`로 판정(RV-273). legacy tap 구독자는 수신 창·`handoff` 방식을 조건으로 기록 | **Done**(2026-12-19 `0083061` — `tests/throughput`·`scripts/throughput-sweep.py`; REV-103 Closed, [EV-172](../../05_verification/verification_evidence.md#ev-172)) |
| S2 | 실행 | 기록 크기 64 B·256 B·4 KiB·64 KiB·1 MiB, 루프백(1 GbE는 장비가 있을 때), H6 확정 판정(0.8P·포화 감소 ≤ 10%) — P는 후보 부하의 지속·반복 시험으로 확정(EV-142의 k 58은 1차 표본, RV-273). SSD 쓰기 0(tmpfs), **1~2시간 — 시작 전 시간·쓰기량 알림** | 실행 Done(2026-12-19 20:11~22:17, 「S2 결과」 — H6 예비 통과, 파일 `/data/db` 172.9 GB) — REV-104 Closed(브랜치 CI `50546171058` 19/19, [EV-173](../../05_verification/verification_evidence.md#ev-173)) |
| S3 | 공개·마감 | README 처리량 표와 조건(구독 수·ACK 창·payload·링크·TLS·CPU·affinity·커널·EV-130 잡음), EV, NFR-009 수락 | Planned |

## 착수 결정 (2026-12-19)

- Human 「TASK-053 진행해, SSD는 별도로 추가된 SSD를 쓰도록해」 → 파일 출력은 §8.2의 tmpfs 대신 별도 HP SSD **`/data/db`**(nvme0n1, 비어 있음)에 쓴다(`/data/build`는 빌드 출력이라 제외). 처리량 상한이 SSD 속도에 묶여 tmpfs 값과 달라지며, 로봇 실사용에 가까운 수치다. 하네스는 tmpfs 또는 `/data/db` 마운트만 허용한다(같은 프로세스에서 확인).

## S1 결과 (2026-12-19, 서브 에이전트 Sonnet, 상세 보고는 팀장 스크래치)

- 하네스 `tests/throughput`(실행 1회 = JSON 1줄, 모드 file·file-net·net·tap, 프로필 h6·`size:`, 구독자는 자식 프로세스 — `profiling` 합계가 섞이지 않게), `scripts/throughput-sweep.py`(속도 올림 → 이분, 시작 전 시간·쓰기량 출력, 1 h·200 GB 넘으면 `--yes` 없이는 거절). 제품 crate 변경 0.
- 자체 확인(tmpfs 3 s): h6 k=1 file·file-net·net `lossless:true`, k=100 과부하 `lossless:false`·실패 조건 표시, `/home`·`/data/build` 경로 거절, 시작 실패 뒤 정리. 1.85.0 빌드·단위 시험 16. **미확인:** `/data/db` 실행, 60 s 실행, Windows·macOS 컴파일, sweep 스크립트의 실제 하네스 실행.
- **판단 대기 3건:** ① 큐 기울기 판정 — §8.2 「60 s 기울기 ≤ 0」을 문자 그대로 쓰면 작은 큐의 잡음(+0.03 records/s)으로도 실패한다. 하네스 기본은 「≤ 허용치 + 3 × 표준오차」(엄격 규칙은 `--slope-sigma 0`) — 공개 판정 정의라 Human 확인 ② L1 복사 비용 직접 측정은 `profiling` 구간 추가(제품 코드, feature 안)가 필요 — 지금은 스레드별 CPU·쓰기 호출 비용으로 대신 ③ **legacy tap이 k=1 3 s 실행 7번 중 4번 1~2건 잃음** — 하네스가 아니라 tap 동작으로 보이나 원인 미확인. 손실이 계수에 잡히는지(「버릴 땐 버리고 보고를 정확히」)부터 본다.
  - **정적 조사(2026-12-19, Human 「tap 손실 원인부터 조사해」, 코드만 — RT PC 측정 창이라 실행 없음):** 경로 두 개. **A 실행 중 구독 창(미ACK 64) 넘침** — tap이 파일 배치를 한꺼번에 offer(`host.rs:1448-1456`), ACK가 조금 밀리면 넘쳐 구독자에게 Gap(문서화된 동작 `logger/mod.rs:46` 「Tap copies: only the subscriber, as gaps (not counted)」, 하네스도 실패로 잡음). **B 종료 때 꼬리 잘림** — tap 구성은 네트워크 스레드가 없어 `network.done()`이 바로 참 → core Closed 직후 원격 정지(`host.rs:872-874`) → hub 닫힘이 보내지 못한 복사본을 버림(`hub.rs:332-343`) → 표시 없는 평문 구독은 End·Gap 없이 `Gone`(`hub.rs:457-461`, 정상 끝과 같음). **B는 로거·종료 보고·구독자 어디에도 안 보이는 손실** — 문서가 약속한 「구독자에게 Gap」도 어긋남. 하네스 결함은 못 찾음. 추정 A 65%·B 35%(미확정).
  - **확인 실행(2026-12-19, Human 「먼저 logger 작업을 마무리」로 RT PC 측정 창 연기 뒤, tmpfs, 커널 `7.0.0-48-generic`):** 하네스에 클래스별 최고 seq·빈 범위 출력 추가(`2429893`). h6 k=1 3 s × 10: 손실 5회(1~2건), **모두 A** — 빈 번호가 중간(예: 6049~6050, 65), 빈 수 = 구독자 Gap 기록 수, 최고 seq는 매번 끝(14999·29). 꼬리 잘림(B) 0. client가 뒤처지는 부하(64 KiB 3,000·6,000/s, 256 KiB 1,500/s, 3 s)에서도 꼬리 잘림 0 — 빈 번호는 RT 거절이거나 Gap과 같고, 종료 때는 마지막 ACK가 잘려 client가 `AcknowledgementUnknown`으로 끝남(기록은 받음, client에게 보임). **결론:** 관측된 tap 손실은 구독 창 넘침 Gap(문서화된 동작, 구독자에게 보임, 로거 미계수 — 문서대로). B는 코드상 남아 있으나(구독자가 읽기에서 뒤처진 채 종료되면 대기 복사본이 `Gone` 뒤로 사라짐) 이 실행들에서 재현되지 않음 — hub 단위 결정적 시험으로 확인할 수 있다.
  - **B 결정적 확인(2026-12-19, Human 「B 지금 확인해」):** 임시 hub 단위 시험(`dot-logger-client/tests/transport.rs`에 붙였다 지움, 커밋 없음) — 평문 구독(창 8)에 256 KiB 복사 8건을 offer하고 client가 읽기 전에 `hub.close()` → 5회 모두 **받은 기록 1~3건, Gap 0, 끝 `Remote(Gone)`**(평문 구독의 정상 끝과 같음). offer 쪽 완료 핸들은 8건 모두 `Unknown`이라 hub는 알지만, tap은 핸들을 버리고(`logger/remote.rs:277` `let _ = self.hub.offer`) 보고서의 `network`는 `None`이라 **로거·종료 보고·구독자 어디에도 안 보인다.** 0.5 s 기다린 뒤 닫으면 8건 모두 전송 버퍼로 넘어가 잘림 없음 — 종료 때 구독자가 뒤처져 큐에 복사본이 남을 때만 생긴다. `Tap::offer` 주석(「a closed stream … observes Gap or Disconnect」)과 `logger/mod.rs:46` 표(「only the subscriber, as gaps」)가 이 경우에 틀리다. 처리 방향은 Human 결정 대기.
  - **수신 창 크기(2026-12-19, Human 「64개 모아서 보내는건 문제안되? 버퍼 개수를 늘리면?」):** client ACK는 64개를 모으지 않는다(파이프라인이 비면 바로, 진행 중이면 5 ms 안 — `ACK_BATCH`는 요청당 최대). 문제는 수신 창: client가 칸마다 최대 기록 크기(64 KiB)를 잡고 서버 구독 바이트 한도가 기본 4 MiB라 창이 64칸에 묶이고, 256 B 기록도 64건까지만. 실험(임시 하네스 변경, 되돌림 — tap h6 k=1 3 s × 6): 창 32 → 매번 약 6,460건(43%) Gap, 64 → 6회 중 2회 1건, 128·256 → 0. 늘리는 비용은 구독당 client·서버 각 4 → 8 MiB(창 128). **결정(Human 「권고대로」):** S2는 창 64(기본)와 128 두 조건으로 잰다(조건 표에 창 크기), Probe 안내에 「작은 기록 위주에 큰 기록이 섞이면 창 128 이상」, 기본값은 올리지 않고 바이트 기준 수신 창·tap 배치 몰아 넣기는 기능 논의 안건. **→ 기본값 부분은 S2 결과를 보고 Human이 바꿈(2026-12-19 「램용량을 늘려 성능을 잡는 쪽」) — [TASK-058](TASK-058.md) 기본 128칸.**
  - **이전 계획(측정 창 뒤 확인):** 하네스 결과에 빠진 seq 범위 추가 → `--mode tap --seconds 3` 7~10회, Gap 수 = 빠진 수·중간 seq면 A, Gap 0·꼬리 seq면 B. hub 단위 시험으로 둘 다 결정적 재현 가능. B 확인 시 처리 방향(종료 때 tap 배출을 기한까지 기다림 / 잘린 수를 종료 보고에 계수 — 평문 구독 End 프레임은 v0.1.1 wire 호환을 깨서 제외)은 Human 결정. 분석 원문은 팀장 스크래치 `tap-loss-analysis.md`.
- **판단 결과(2026-12-19 Human 「권고대로 둘 다 하고 TASK-053 진행해」):** ① 큐 기울기 판정은 「≤ 허용치 + 3 × 표준오차」(하네스 기본) 승인 — 엄격 판정(`--slope-sigma 0`) 결과도 함께 기록한다 ② L1 복사 비용 직접 측정용 `profiling` 구간 추가(제품 코드이나 feature `profiling` 안, SemVer 대상 아님 — K14 결정 범위의 확장) ③ tap 기준선은 Gap 비율(반복 실행, 하네스 tap 모드는 `FacadeReport::tap` 계수를 함께 기록 — TASK-057).
- **보완(2026-12-19, `0f1462c`):** JSON에 엄격 판정(`lossless_strict`·`failed_strict`·`slope_rule`) 병기, `profiling` `Section::ObserveCopy`(L1 복사 1건 — 링 payload 쓰기부터 항목 게시까지, 거절 제외, feature 밖 변화 0, 실패 시험 먼저) — tmpfs 3 s h6 k=1에서 기록당 file-net 483 ns·net 439 ns, tap 모드 JSON에 `FacadeReport::tap`(gap 비율·판정 문구), sweep 스크립트 tap = 고정 부하 N회 반복 gap 비율(평균·최소·최대). 검증: fmt·Clippy 3종(feature `profiling` 포함) 0, 워크스페이스 두 Rust 각 1062 Pass·0 실패·5 ignored, 모드별 3 s 자체 점검. **미확인:** 60 s 실행, `/data/db`, sweep 스크립트의 실제 하네스 실행.
- **S2 규모(하네스 추정):** 18칸(file·file-net·net × h6·크기 5종) 보통 약 3 h·최악 4.5 h, 파일 모드는 칸당 100~170 GB까지 — 「1 h·수백 GB 넘으면 먼저 묻기」에 걸리므로 net(쓰기 0) → file·file-net × h6 → tap × h6 순으로 나누고 `--max-rate` 상한을 둔다. 계획은 S2 전에 Human 승인.
- **커널(2026-12-19 확인):** RT PC는 2026-12-16부터 `7.0.0-48-generic`으로 부팅 중이다(apt 업그레이드, 위 project_state 정정). S2는 로봇 실사용 대상인 realtime 커널에서 재는 것을 기본으로 하고(하네스 JSON에 `uname -r` 기록), 부팅 상태는 실행 직전에 확인한다 — S2 계획 승인 때 함께 묻는다.

## S2 계획안 (2026-12-19 20:0x — ①②②′ 승인 20:05, ③ 승인 ~21:55, 실행 완료 22:17)

S0·S1은 REV-103 Closed 대기(1차 재확인 Pass `17e8f9b`, 브랜치 CI `50479143935` 20:00 시작). sweep `--dry-run` 최악값(실제는 낮은 속도 실행이 많아 더 적음). 전체를 한 번에 하면 최악 약 3.5 h·`/data/db` 약 650 GB라 단계로 나눈다.

| 단계 | 내용 | 최악 시간 | `/data/db` 쓰기 |
|---|---|---|---|
| ① 네트워크 전용 | 크기 5종(64 B~1 MiB) + h6, 창 기본(64) | 1.6 h | 0 |
| ② H6 판정 | h6 file / file-net — P와 0.8P 판정 | 33 min | ≤ 275 GB |
| ②′ 창 128 | h6 file-net·net 창 128(서버 구독 바이트 8 MiB 필요 → 하네스 `--window-mib` 추가·교차 검토, 제품 코드 변경 없음) | ~35 min | ≤ 140 GB |
| ③ 파일 모드 크기표 | file-net × 256 B·4 KiB·64 KiB | 35 min | ≤ 366 GB |
| ④ tap 기준선 | h6 k=1 × 10회 Gap 비율 | 12 min | ~1 GB |

**AI 권고:** ①②(②′)를 먼저 승인받아 진행(TASK-053 핵심 산출물 — NFR-009 네트워크 처리량·H6 판정, 최악 약 2 h·275 GB+), ③은 ①②의 실제 SSD 속도를 본 뒤 크기·`--max-rate`를 줄여 다시 산정. 조건: 커널 `7.0.0-44-realtime`(2026-12-19 18:22 부팅 — 실행 직전 확인), 측정 중 이 PC 다른 빌드·시험 금지, 60 s 창, 끝나면 쓴 파일 삭제, 시작 때 종료 예상 시각 알림.

## S2 실행 기록 (2026-12-19)

- **승인(Human, 2026-12-19 20:05 「①②②′ 진행」 — AI 권고안):** ① 네트워크 전용 → ② H6 판정 → ②′ 창 128, ④ tap 기준선은 ②′ 뒤. ③ 파일 모드 크기표는 ①②의 실제 SSD 속도를 본 뒤 재산정해 따로 승인받는다.
- **하네스 `--window-mib`(`08569d1`):** 서버 구독 바이트 창(1~64 MiB)을 바꾼다. 파생 한도에서 `subscription_bytes`만 바꿔 `NetworkOutput::limits`·`remote_with`로 넘기고, 플래그가 없으면 변화 0. **결정:** 네트워크 복사 ring은 사용자가 `limits`만 바꿨을 때의 제품 기본(창을 따름, 창 128에서 8 MiB)대로 두고 JSON `server_limits.network_ring`에 숫자로 남긴다 — Probe 안내 조건과 같게 재기 위해서다. 창 64 대비 차이에는 ring 크기 차이도 섞인다. crate 내부 파생식을 복사했으므로 `plan().required_bytes` 비교 시험(프로필 5종, 변이 3건 확인)으로 어긋남을 잡는다(`max_age`·`request_timeout`은 예산에 안 들어가 시험 밖). 교차 검토(서브 에이전트 Sonnet): 지적 6건(중간 2·낮음 4) 처리, 재확인 통과. 확인: fmt·Clippy(1.96.0·1.85.0) 0, 하네스 단위 시험 23, 3 s 실행(net 기본·net/file-net/tap 창 128 무손실, 창 128을 `--window-mib` 없이 주면 거절).
- **H6 반복(2b, ② 뒤):** P = ②의 file 최고 무손실 k. file-net 0.8P × 3 seed, file P × 2 seed, 포화 쌍 file·file-net 1.5P — ②의 `/data/db` 누적 쓰기가 승인 상한 275 GB를 넘을 실행은 건너뛰고 기록한다.
- **실행 조건:** 커널 `7.0.0-44-realtime`, CPU 16, 60 s 창, `/data/db`(nvme2n1, 실행마다 run 디렉터리 삭제), 장치 쓰기는 `/sys/block/nvme2n1/stat`으로 단계별 기록. 원자료 `.cowork/05_verification/perf_runs/task053-s2-2026-12-19/`.

## S2 결과 (2026-12-19 20:11~, 60 s 창·loopback·TLS 없음·CPU 16·`7.0.0-44-realtime`)

원자료 `.cowork/05_verification/perf_runs/task053-s2-2026-12-19/`(sweep JSONL 7개·`h6-repeats.jsonl`·단계별 출력·`device-writes.txt`). 판정은 하네스 기본(기울기 3σ), 엄격 판정은 JSONL에 병기. 각 칸은 60 s 단일 실행의 이분 탐색이라 경계 ±1단계는 잡음이다(1건이 판정을 뒤집음).

**① 네트워크 전용(쓰기 0, 20:11~21:01)** — 수신 창 64칸, 서버 구독 바이트 4 MiB(빌더 파생값). 예외: 1 MiB는 창 4칸(4 MiB ÷ 1 MiB), 64 B는 파생 구독 바이트·네트워크 링이 1 MiB(JSONL `conditions`).

| 기록 | 무손실 최고 | 처리량 | 첫 손실 |
|---|---|---|---|
| 64 B | 25,781 건/s | 1.6 MB/s | 구독자 Gap(26,560) |
| 256 B | 25,000 건/s | 6.4 MB/s | 구독자 Gap(25,780) |
| 4 KiB | 14,036 건/s | 57.5 MB/s | 구독자 Gap(14,650) |
| 64 KiB | 2,974 건/s | 194.9 MB/s | RT 거절 1건(3,050) |
| 1 MiB | 412.5 건/s | 432.5 MB/s | 1건 누락(425) |
| h6 | k=4 (20,040 건/s) | 7.7 MB/s | 22건 누락·Gap 7회(k=4.125) |

**② H6(창 64, 21:01~21:27, `/data/db` 112 GB 포함 2b):** P(file 전용 60 s 무손실) = **k=52**(260,520 건/s·100.6 MB/s), k=54 RT 거절 1건. file-net 무손실 최고 k=3.75 — 네트워크(구독자 Gap)가 먼저 막힌다. **2b 반복:** file-net 0.8P(k=41.6) × seed 3: RT 거절 0·파일 실패 0·파일 완료율 208,416 건/s(= 생성) — 네트워크 복사는 Gap 1,053만~1,054만 건(10,534,003·10,535,070·10,543,130, 계수·구독자에게 보임). L1 복사는 3회 모두 100% 발생(observed = copied = offered 12,504,960, `ring_full`·`copy_budget_dropped` 0)이라 H6의 파일 격리 조건(MS-013 §2.3·RV-244)은 충족한다. 다만 구독자가 받은 것은 15.7~15.8%이고 84.3%가 Gap이므로, **전량 payload를 보내는 원격 스레드의 CPU 경합까지 포함한 조건은 아니다**. file P × seed 2: 1회 무손실, 1회 RT 거절 1건(1,563만 건 중) → P는 48~52 경계. 포화 쌍 k=78(seed 5, 1쌍) file → file-net: 건/s 327,556 → 306,323(**−6.5%**), B/s 133.55 → 127.03 MB/s(**−4.9%**), 기울기 324,311 → 300,636 건/s(**−7.3%**) — 세 지표 모두 ≤ 10%(MS-013 §2.3·§8.2는 건/s·B/s 양쪽). **H6 판정(예비): 통과** — 0.8P 거절 0·파일 실패 0(3/3), 포화 감소 ≤ 10%. P를 48로 낮춰도 0.8P = 38.4 < 41.6이라 결론 불변. **확정 판정(S3) 조건:** 표본이 얇다 — P 경계는 k=52 3회 중 1회 거절·k=48 1회, 포화는 1쌍(한계 10%까지 여유 2.7~5.1%p). 확정하려면 ⓐ P 반복(k=48 또는 50 × seed 3개)과 ⓑ 포화 쌍 추가(1.5P × seed 3개, file/file-net 순서 교차)를 돌리거나, 예비 표본으로 확정할지 Human이 정한다(REV-104 RV-421).

**②′ 창 128(`--window-mib 8 --ack-window 128`, ring 8 MiB, 21:27~21:44, 6 GB):** h6 net **k=10.5**(52,605 건/s·20.3 MB/s, 창 64의 2.6배), file-net **k=7**(35,070 건/s, 1.9배).

**④ tap 기준선(h6 k=1 × 10, 창 64, 21:44~21:54, 1 GB):** 10회 모두 Gap — 비율 평균 2.67×10⁻⁴(최소 1.5×10⁻⁴·최대 3.9×10⁻⁴), cut 0, unacked 합 145(최대 39), 모두 finalized·valid.

**③ file-net 크기표(창 64, Human 승인 ~21:55 「file-net 진행」, 크기별 `--max-rate`(256 B 60,000·4 KiB 25,000·64 KiB 5,000) — 세 칸 모두 상한 아래에서 첫 손실을 찾음, 21:56~22:17, 52.7 GB):**

| 기록 | 무손실 최고 | 처리량 | 첫 손실 |
|---|---|---|---|
| 256 B | 18,750 건/s | 4.8 MB/s | 구독자 Gap(19,530) |
| 4 KiB | 15,256 건/s | 62.5 MB/s | 구독자 Gap(15,870) — ①의 net 전용 14,036보다 높음: 경계 단일 실행 잡음 |
| 64 KiB | 953 건/s | 62.5 MB/s | **RT 거절**(991, 1건) — net 전용(2,974)의 1/3. 창과 무관, 하네스 raw 슬롯 64개(`RAW_SLOTS`)가 파일 출력(`/data/db` 쓰기·sync)의 반납을 기다리는 동안 모자라는 것으로 추정(미확인) — 네트워크 복사 observer는 분배 안에서 링에 복사만 하고 원본 guard를 쥐지 않는다(ADR-017, MS-013 §5.1) |

**S2 전체:** 20:11~22:17, `/data/db` 172.9 GB(② 55.6·2b 56.2·②′ 6.7·④ 1.7·③ 52.7, `device-writes.txt`), run 디렉터리 모두 삭제. **조용한 손실 0:** 구독자가 붙은 실행 109회(sweep 105 + `h6-repeats` file-net 4) 모두 「구독자 누락 = 로거 손실 계수 = 구독자 Gap 기록 수」, cut 0.

**작은 기록 상한의 원인(분석: 서브 에이전트 Sonnet이 JSONL에서 역산, REV-104 RV-420에서 기전 보완, 지휘자가 코드·계수 대조 — 변경 실험은 하지 않았으므로 추정):** CPU가 아니라 **host 분배 주기에 묶인 수신 창**이다. ① host는 할 일이 없으면 `idle_wait` 1 ms를 잔다(`logger/host.rs:796`, 기본값 `budget.rs:181`) — 그래서 기록이 약 1.08 ms마다 묶음으로 나간다. 계수: `NetworkParks` 924~928회/s ≈ `AckRequests` 927~981회/s(1 MiB는 둘 다 412.5회/s), 서버 ACK 처리는 3~13 µs라 ACK 왕복이 1 ms 주기의 원인이 아니다. ② client는 묶음의 첫 기록 때 ACK RPC가 없으면 바로 보내고(`dot-logger-client/src/transport.rs:1301`), 나머지는 모은다. 모은 ACK가 있어 대기 시한(`ACK_DELAY` 5 ms)이 잡히면 `next_inner`의 `(Some(deadline), _)` 분기가 진행 중인 ACK RPC를 기다리지 않는다(`transport.rs:1149-1153`) — RPC가 일찍 끝나도 다음 묶음의 frame이 올 때까지 거둬들이지도, 다음 ACK를 보내지도 않아 **약 2묶음(≈ 2.16 ms) 분량이 창을 차지한다**. ③ 겹쳐 보내는 분기(`acks.len() >= batch`)도 있으나 `batch = ACK_BATCH(64).min(창)`(`transport.rs:542`)라 창 64에서는 batch = 창이 되어 창이 먼저 찬다. 상한 ≈ 0.86 × 창 ÷ 2.1 ms: 64 B·256 B·h6에 맞는다. 창 128 실측은 h6뿐이다 — net k=4 → 10.5(2.6배), file-net k=3.75 → 7(1.9배); 64 B 창 128은 재지 않았다. 최고 스레드 0.14 코어, `NetworkItem` 평균 2.8 µs. **미확인:** 구독자 프로세스 CPU, 4 KiB·64 KiB 꼬리(64 KiB는 RT `Capacity` 거절로 끊김 — 어느 풀인지 미확인). **상한을 올릴 후보(제품 변경, S3 기능 논의 안건):** 대기 시한이 있어도 진행 중 ACK RPC를 함께 기다리기(②), 창보다 작은 batch(③), host 분배 주기(①)와의 관계.

## 완료 기준

- [ ] 크기별 무손실 최고 속도와 조건 표를 README에 공개, EV.
- [ ] H6 확정 판정을 기록(탈락하면 Human 보고).
