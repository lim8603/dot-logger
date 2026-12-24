# REV-117 — TASK-060 S3 처리량 재측정과 README 표 독립 리뷰

| 항목 | 내용 |
|---|---|
| 일자 / 리뷰어 | 2026-12-23 / Antigravity (독립 리뷰 전용 세션 `98cdd0cb`, `orca_session_id:98cdd0cb-a5ef-42f0-aefe-4472b8b43958`) |
| 대상 | [요청서](REV-117_REQUEST.md), 브랜치 `feature/task-060-s3-remeasure`, 기준 `git diff d0a6a142..1512e3dc`, [README.md](../../../README.md), [crates/dot-logger-client/README.md](../../../crates/dot-logger-client/README.md), [CHANGELOG.md](../../../CHANGELOG.md), [release_note.md](../../07_delivery/release_note.md), [TASK-060.md](../../04_implementation/tasks/TASK-060.md), [EV-183](../verification_evidence.md#ev-183), [project_state.md](../../06_evolution/project_state.md), [perf_runs/task060-s3/](../perf_runs/task060-s3/report.md), [perf_runs/task060-windows-2026-12-23/](../perf_runs/task060-windows-2026-12-23/report.md) |
| 종합 판정 | 최초 **Conditional** (P1 0건, P2 3건, P3 3건). 1차 재확인 **Pass** — 신규·잔여 P1 0건, P2 0건, P3 0건 (§6) |
| 상태 | **Closed** (2026-12-24) — RV-464~469·후속 의견 1 조치 확인(1차 재확인 Pass, `b4c8415e`), 브랜치 CI `51375258055` 19/19로 위임 수락 |

## 1. 요약정리

**제품 코드 변경은 0건(`crates/dot-logger-client/README.md` 문서 1건만 변경)이며, P1 결함은 없다.** README 표의 모든 무손실 속도·단위 환산(MB/s)·배수·목표 속도(`target.jsonl`)·H6(`h6.jsonl`)·디스크 쓰기량(`100.16 GB`)·실제 네트워크 LAN 수치(`lan-*.jsonl`)는 원자료와 정확히 일치한다. 이어 재기(1차 중단 vs 2차 systemd 서비스)도 메타데이터와 4 KiB CPU 비용이 동일해 섞어 쓰는 데 무리가 없으며, **64 KiB + 파일 거절이 보관 한도 도달 후 `room(now, true)`(오래된 파일 삭제 경로) 진입 시점과 겹친다는 설명도 코드(`retention.rs`·`codec.rs`) 및 실패 8개 실행 60개 삭제 경계 전수와 정확히 일치해 성립한다**(대안 원인 배제).

다만 **① `CHANGELOG.md`·`README.md`의 64 KiB 거절 인과 단정 및 `0.4 %` 과일반화·표 전제 문구 충돌**, **② `task060-s3/report.md`의 64 KiB 거절 시작 시각·간격이 실측이 아닌 단순 페이로드 나눗셈 값인 점과 `retention.rs` 호출 순서 부정확**, **③ `README.md`의 `at most 0.43 cores` 및 `1.3 to 3.3 ms` 적용 범위 불일치** 총 **P2 3건**과, 릴리즈 노트 범위 누락·0바이트 빈 파일 12개 커밋·세부 서술 정밀화 **P3 3건**을 지적한다. (진행 중인 4시간 시험 보호를 위해 빌드·시험·측정 없이 문서·원자료·코드 정적 대조만 수행함.)

| 확인 항목(요청서 §1) | 독립 결과 |
|---|---|
| §1.1 숫자 전수 대조 | **대부분 일치, 일부 보완(RV-464, RV-465, RV-466, RV-469).** README 표 속도·MB/s·`target.jsonl`·`h6.jsonl`·`device-writes.txt`(100.16 GB)·`lan-*.jsonl` 전원 일치. 단 `CHANGELOG.md` `(0.4 %)` 범위(`1,525/s`는 `0.619%`), `README.md` `0.43 cores`(표 무손실 최대 `0.38`)·`1.3~3.3 ms`(`file-net 4 KiB`는 `3.56 ms`), `report.md` 64 KiB 거절 시각·간격(`21.5·22.6·23.8 s` vs 실측 `20.7·21.8·23.0 s`) 수정 필요. |
| §1.2 값 고르기 | **대체로 정직, 1곳 보완(RV-464, RV-469).** 표의 통과 값은 모두 60 s `lossless=True`이고 4 KiB 두 탐색 중 공통 무손실 `39,056`을 보수적으로 선택했으며 64 KiB file+net 60 s 미통과를 각주 3에 명시. 단 `README.md:316` 본문 문장(`Every rate in the table held for one 60 s run`)과 표의 `below 1,375 rec/s` 칸이 문자상 충돌하고, 각주 1에서 2차 첫 손실(`51,261`)이 생략됨. |
| §1.3 이어 재기 | **혼합 가능(RV-468 보완).** 1차(`T131922Z`)·2차(`T135424Z`)의 `conditions`·커널·바이너리·4 KiB `dot-logger-remo` CPU 비용(예: `39,056` `21,960 vs 22,100 ms`, `48,820` `25,470 vs 25,640 ms`)이 동일하며 4 KiB 갈림은 1회성 멈춤 노이즈. 단 `report.md:15`의 `ulimit -n`·`oom_score_adj` 일치 근거가 원자료에 미기록. |
| §1.4 64 KiB 거절 설명 | **시점 겹침 성립(대안 원인 배제), 표현·수치 보완(RV-464, RV-465).** `codec.rs`+`retention.rs`의 상한 보정(`RECORD_BOUND_OVERHEAD = 2,560 B` → 64 KiB당 `68,096 B` → 세그먼트 `3,942`건 = `246.38 MiB`, 첫 삭제 `31,536`건 = `1,971.0 MiB`)이 실패 8개 실행 60개 경계(페이로드 `1.95 GiB < 2 GiB`인 `1,601.25/s` 포함)와 100% 일치. 0회 삭제(`sw L6`, 7회 회전)의 `BatchWrite max = 10.62 ms` → 삭제 진입 시 `48.16~61.39 ms`(4.5~5.8배), `(64+ref/삭제)/rate` 역산 멈춤 길이가 `1,220~2,440/s` 전 구간에서 `62.5~67.2 ms`로 일정(`ObserveCopy`·`sync_every_ms=100`·`publish`/`open`·단순 속도 한계 배제). 단 삭제 vs 디렉터리 `sync_all` vs 파일시스템 효과는 미확인이므로 `CHANGELOG.md`·`README.md`의 단정 표현 및 `report.md:40-41` 수치·호출 순서 수정 필요. |
| §1.5 남은 옛 문구·위생 | **옛 처리량 수치 잔존 0, 2곳 보완(RV-467, RV-468).** TASK-053 옛 수치(`53,125`·`29,292`·`3,050`·`575`·`38,828` 등) 잔존 없음, 개인정보·IP·호스트명·토큰 0건. 단 `release_note.md:47, 53`에 `TASK-060` 누락, `task060-s3/`에 0바이트 빈 `stage-*.txt` 12개 커밋됨. |

## 2. 파일 변경표

| 구분 | 파일 | 내용 |
|---|---|---|
| 생성 | 이 리뷰 문서 | REV-117 독립 판정 및 정적 대조 근거 |
| 수정 | [project_state.md](../../06_evolution/project_state.md) | 미처리 리뷰 및 코드리뷰 현황에 REV-117 Open 등록(세션 `98cdd0cb`) |
| 검토 | [README.md](../../../README.md), [crates/dot-logger-client/README.md](../../../crates/dot-logger-client/README.md), [CHANGELOG.md](../../../CHANGELOG.md), [release_note.md](../../07_delivery/release_note.md) | S3 처리량 표·각주·본문, 실제 네트워크(LAN) 창 안내, Known issues, K12·K15 대조 |
| 검토 | [TASK-060.md](../../04_implementation/tasks/TASK-060.md), [verification_evidence.md](../verification_evidence.md), [perf_runs/task060-s3/](../perf_runs/task060-s3/), [perf_runs/task060-windows-2026-12-23/](../perf_runs/task060-windows-2026-12-23/) | S3 결과·EV-183·JSONL 12종·스크립트·`retention.rs`/`codec.rs`/`budget.rs` 정적 대조 및 위생 검사 |

## 3. 클래스(타입) 변경표

제품 코드(`crates/`·`tests/`)의 타입·함수 변경 없음(`d0a6a142..1512e3dc` 기준 `crates/` 변경 파일은 `crates/dot-logger-client/README.md` 1건뿐).

## 4. 리뷰 포인트

| ID | 중요도 | 위치·계약 | 문제 | 처리 제안 | 처리담당 판정 | 상태 |
|---|---|---|---|---|---|---|
| RV-464 | P2 | [CHANGELOG.md:395-397](../../../CHANGELOG.md#L395-L397), [README.md:316, 332-335](../../../README.md#L316) | ① `CHANGELOG.md:395-397` `"whenever the retention limit makes the logger delete its oldest file"`와 `README.md:334` `"when the oldest file is deleted"`가 `report.md:42`·K15에서 **미확인**으로 둔 원인 경계(삭제 `unlink` vs 디렉터리 `sync_directory` vs 새 파일 열기/파일시스템 효과)를 생략해 삭제 자체를 원인으로 단정함. ② `CHANGELOG.md:395-396` `"at about 90 MB/s and more are refused in real time (0.4 %)"`는 `1,375/s`(90.1 MB/s, `0.438%`)·`1,448/s`(94.9 MB/s, `0.439%`) 값만 반영해 `1,525/s`(99.9 MB/s, **`0.619%`**)와 불일치. ③ `README.md:316` `"Every rate in the table held for one 60 s run started on an idle CPU."`는 아래 표의 `64 KiB \| File and network` 칸(`below 1,375 rec/s`, 각주 3 `No rate passed the 60 s check`)과 문자상 충돌 | ① `CHANGELOG.md`·`README.md`에서 삭제 구간 진입과 시점이 겹친다는 관찰 사실을 원인(미확인)과 구분해 서술, ② `CHANGELOG.md`의 `(0.4 %)`를 속도와 일치시킴(`0.4 % at 90 MB/s, 0.6 % at 100 MB/s` 또는 `0.4–0.6 % at 90–100 MB/s`), ③ `README.md:316`에 `except 64 KiB with a file output` 예외 구절 보강 | 수용 — 조치 확인 (§6, `b4c8415e`) | Resolved |
| RV-465 | P2 | [.cowork/05_verification/perf_runs/task060-s3/report.md:40-41](../perf_runs/task060-s3/report.md#L40-L41) | ① `:40`의 거절 시작 시각 `21.5·22.6·23.8 s`와 간격 `2.7·2.8·3.0 s`는 `RECORD_BOUND_OVERHEAD`(2,560 B)를 뺀 단순 페이로드 나눗셈(`2048 MiB / rate`, `256 MiB / rate`) 값이며, [confirm.jsonl](../perf_runs/task060-s3/confirm.jsonl)(L2~L4)의 실제 `hole_ranges` 첫 거절 시각은 **`20.7·21.8·23.0 s`**, 간격은 **`2.6·2.7·2.9 s`**(코드 상한 보정 경계 `31,536`건=`1,971.0 MiB`·`3,942`건=`246.38 MiB`의 `20.68·21.78·22.94 s`·`2.58·2.72·2.87 s`와 일치; 총 페이로드 `1.95 GiB`인 `1,601.25/s` 20 s 거절도 이 경계로만 설명됨). ② `:41`은 「새 파일을 열기 전에 삭제」라고 적었으나 실제 [retention.rs:808-811](../../../crates/dot-logger/src/storage/retention.rs#L808-L811)의 `rotate_to`는 기존 파일 `publish()` **전에** `room(now, true)`를 먼저 호출하고 `open()`에서 `room(now, false)`를 다시 호출함 | `report.md:40-41`의 거절 시작 시각(`20.7·21.8·23.0 s`)·간격(`2.6·2.7·2.9 s`), 상한 보정 경계(31,536건·3,942건, 2026-12-20 `1,220/s`는 `25.9 s / 3.2 s`), `rotate_to`→`room`→`publish`→`open` 순서를 원자료·코드에 맞춘다 | 수용 — 조치 확인 (§6, `b4c8415e`) | Resolved |
| RV-466 | P2 | [README.md:339-341](../../../README.md#L339-L341) | ① `:339-340` `"used at most 0.43 cores"`는 표의 `<= 4 KiB`·`h6` 무손실 행 최대(`64 B 100,000 rec/s` **`0.38 cores`**, `0.3765`)와 4 KiB 2차 첫 손실(`51,261 rec/s` **`0.44 cores`**, `0.4415`) 어느 쪽과도 기준이 맞지 않음(`0.4273`은 각주 1에만 나온 4 KiB 2차 무손실 `48,820 rec/s` 값). ② `:341` `"1.3 to 3.3 ms"`는 `Network only` 열(`1.28~3.28 ms`) 기준이며 `File and network` 열의 `4 KiB 35,943 rec/s`는 **`3.56 ms`**(`3.6 ms`)임 | 표의 무손실 행 기준(`0.38 cores`, `1.3 to 3.6 ms`)으로 맞추거나 `Network only` / `48,820 rec/s` 적용 기준을 명시한다 | 수용 — 조치 확인 (§6, `b4c8415e`) | Resolved |
| RV-467 | P3 | [.cowork/07_delivery/release_note.md:47, 53](../../07_delivery/release_note.md#L47) | 같은 문서 K12·K15(`:100-101`)는 TASK-060 S3 수치를 반영했으나, `:47`은 README 표 출처를 `(NFR-009, TASK-053)`으로만 적고 `:53` 릴리즈 범위 포함 작업 목록에도 `TASK-060`이 빠져 있음 | `:47`과 `:53`에 `TASK-060`(및 완료된 리뷰 범위)을 추가한다 | 수용 — 조치 확인 (§6, `b4c8415e`) | Resolved |
| RV-468 | P3 | [.cowork/05_verification/perf_runs/task060-s3/](../perf_runs/task060-s3/), [report.md:15](../perf_runs/task060-s3/report.md#L15) | ① `one()`이 stdout을 JSONL로 직접 리다이렉션해 비어 있는 0바이트 `stage-*.txt` 파일 **12개**(`stage-B-*` 4, `stage-C-*-60s-*` 7, `stage-T-target.txt` 1)가 커밋됨. ② `report.md:15`의 2차 systemd 재개 조건("열린 파일 한도와 OOM 점수를 1차와 같게 맞췄다")의 구체적 값·바이너리 동일성 근거가 `progress.txt`·`run-s3.sh`·JSONL에 미기록 | 0바이트 빈 `stage-*.txt` 12개를 정리하고, `report.md:15`에 맞춘 구체적 한도 값(또는 미기록 사실)을 짧게 남긴다 | 수용 — 조치 확인 (§6, `b4c8415e`) | Resolved |
| RV-469 | P3 | [README.md:322, 326, 328-329](../../../README.md#L322), [crates/dot-logger-client/README.md:97-100](../../../crates/dot-logger-client/README.md#L97-L100), [report.md:25, 27, 30](../perf_runs/task060-s3/report.md#L25) | ① `256 B net`(`48,437.5`), `h6 net`(`43,837.5`), `4 KiB file-net 탐색`(`37,835.5`)을 정수 버림(`48,437`·`43,837`·`37,835`)했으나 내림 표기 기준이 미명시. ② `README.md:328-329` 각주 1이 1차 첫 손실(`41,497` 8건)만 적고 2차 첫 손실(`51,261` 78건)을 생략. ③ `crates/dot-logger-client/README.md:97-100`의 `957 records` 유실 회차(`lan-logger60.jsonl[1]`)가 윈도우 전체 부하 평균 5.59코어(타 3회 2.79~3.29)였던 단서([task060-windows-2026-12-23/report.md:187](../perf_runs/task060-windows-2026-12-23/report.md#L187))가 누락됨 | 소수 버림 기준 명시(또는 반올림), 각주 1에 2차 첫 손실(`51,261`) 보강, client README의 `957 records`에 윈도우 호스트 부하 단서를 한 구절 보강한다 | 수용 — 조치 확인 (§6, `b4c8415e`) | Resolved |

### RV-464 — `CHANGELOG.md`·`README.md`의 64 KiB file+net 거절 인과 단정·`0.4 %` 범위·표 전제 불일치

**[리뷰어]**
- [CHANGELOG.md:395-397](../../../CHANGELOG.md#L395-L397): `With a file output on an SSD, 64 KiB records at about 90 MB/s and more are refused in real time (0.4 %) whenever the retention limit makes the logger delete its oldest file.`
- [README.md:316, 332-335](../../../README.md#L316): `Every rate in the table held for one 60 s run started on an idle CPU.` / `...come back with every 256 MiB file after that, when the oldest file is deleted.`
- 원자료([confirm.jsonl](../perf_runs/task060-s3/confirm.jsonl) L2~L4): `1,375 rec/s`(90.11 MB/s) `361 / 82,500 = 0.438%`, `1,448 rec/s`(94.90 MB/s) `381 / 86,880 = 0.439%`, `1,525 rec/s`(99.94 MB/s) `566 / 91,500 = 0.619%`.
- `report.md:42`와 `release_note.md:101`(K15)은 삭제·디렉터리 동기화·새 파일 열기 중 무엇이 오래 걸리는지 미확인이라고 경계를 분명히 적고 있으나, `CHANGELOG.md`·`README.md`에는 그 경계가 빠져 삭제가 직접 원인처럼 읽히며 `(0.4 %)`도 100 MB/s(`0.6%`)와 맞지 않는다. `README.md:316`도 64 KiB file+net(`below 1,375 rec/s`, 60 s 통과 없음) 예외를 함께 밝혀야 앞뒤가 맞는다.

**[처리담당]** 수용. README 각주 3과 CHANGELOG를 「보관 한도에 닿은 뒤 새 파일로 바꿀 때마다 거절이 나고, 같은 때 오래된 파일도 지운다. 어느 동작이 오래 걸리는지는 재지 않았다」로 바꿨다. 비율은 90 MB/s 0.4%, 100 MB/s 0.6%로 나눠 적고, 표 전제에 64 KiB + 파일 예외를 넣었다. K15도 같은 내용으로 맞췄다.

### RV-465 — `task060-s3/report.md` 64 KiB 거절 시각·간격 계산 및 `retention.rs` 호출 순서

**[리뷰어]**
- [report.md:40](../perf_runs/task060-s3/report.md#L40)은 거절 시작을 `21.5·22.6·23.8 s`, 간격을 `2.7·2.8·3.0 s`로 적었으나 이는 단순 페이로드 나눗셈(`2048 MiB / rate`, `256 MiB / rate`) 값이다.
- 실제 [confirm.jsonl](../perf_runs/task060-s3/confirm.jsonl) L2~L4의 `hole_ranges` 첫 거절 시각과 간격은 다음과 같다:
  - `1,525/s`: 첫 구멍 `20.70 s`, 간격 `2.60~2.61 s` (이론 `31,536 / rate = 20.68 s`, `3,942 / rate = 2.58 s`)
  - `1,448/s`: 첫 구멍 `21.80 s`, 간격 `2.73~2.75 s` (이론 `21.78 s`, `2.72 s`)
  - `1,375/s`: 첫 구멍 `22.96 s`, 간격 `2.87~2.91 s` (이론 `22.94 s`, `2.87 s`)
- 코드([codec.rs:8](../../../crates/dot-logger/src/storage/codec.rs#L8), [retention.rs:298, 451, 808-811](../../../crates/dot-logger/src/storage/retention.rs#L808-L811))에서 레코드당 상한 보정 `2,560 B`(`68,096 B/rec`) 때문에 세그먼트 한도 `256 MiB`는 `3,942`건(`246.38 MiB`), 첫 삭제 경계는 `31,536`건(`1,971.0 MiB`)이며, `rotate_to`는 기존 파일 `publish()` **전에** `room(now, true)`를 호출하고 `open()`에서 `room(now, false)`를 다시 부른다. 이 경계로 보면 총 페이로드 `1.95 GiB < 2 GiB`인 20 s `1,601.25/s`(`acc = 31,989 > 31,536`)에서 36건 거절이 난 사실까지 정확히 일치한다.

**[처리담당]** 수용. 적었던 시각은 실측이 아니라 계산값이었다. `hole_ranges`로 다시 구한 20.7·21.8·23.0 s, 2.6·2.7·2.9 s(2026-12-20 1,220건/s는 25.9 s, 3.2 s)로 고치고, 코드의 경계(3,942건·31,536건)와 `room` → `publish` → `open` 순서를 적었다.

### RV-466 — `README.md`의 `at most 0.43 cores` 및 `1.3 to 3.3 ms` 적용 범위

**[리뷰어]** [README.md:339-341](../../../README.md#L339-L341)에서 `dot-logger-remo` 스레드 CPU 점유율(`cpu_ms / 60,000`)은 표의 `<= 4 KiB`·`h6` 무손실 행 최대가 `64 B 100,000 rec/s`의 `0.3765`(`0.38 cores`)이고, 각주 1의 4 KiB 2차 무손실 `48,820 rec/s`가 `0.4273`(`0.43 cores`), 2차 첫 손실 `51,261 rec/s`가 `0.4415`(`0.44 cores`)다. 또한 `128 / rate`는 `Network only` 열이 `1.28~3.28 ms`(`1.3 to 3.3 ms`)이고 `File and network` 열의 `4 KiB 35,943 rec/s`는 `3.56 ms`(`3.6 ms`)다. 표 기준과 맞추거나 적용 열·속도를 명시할 필요가 있다.

**[처리담당]** 수용. 표의 속도 기준인 0.38코어, 1.3~3.6 ms로 고치고 기준을 밝혔다.

### RV-467 — `release_note.md` 릴리즈 범위·표 출처에 `TASK-060` 누락

**[리뷰어]** [.cowork/07_delivery/release_note.md:47, 53](../../07_delivery/release_note.md#L47)이 README 처리량 표 출처를 `TASK-053`으로만 적고 릴리즈 범위 포함 작업에도 `TASK-060`이 누락되어 있어, 같은 문서 K12·K15(`:100-101`)의 TASK-060 S3 반영 내용과 맞지 않는다.

**[처리담당]** 수용. 표 출처와 포함 작업에 TASK-060을 넣었다.

### RV-468 — `perf_runs/task060-s3/` 0바이트 빈 `stage-*.txt` 12개 및 2차 재개 조건 근거

**[리뷰어]** `.cowork/05_verification/perf_runs/task060-s3/`에 0바이트 빈 파일 12개(`stage-B-*` 4, `stage-C-*-60s-*` 7, `stage-T-target.txt` 1)가 커밋되었고, [report.md:15](../perf_runs/task060-s3/report.md#L15)의 2차 재개 시 맞춘 `ulimit -n`·`oom_score_adj` 값과 바이너리 동일성 근거가 `progress.txt`·`run-s3.sh`·JSONL에 남아 있지 않다.

**[처리담당]** 수용. 빈 파일 12개를 지웠다. 맞춘 한도 값과 실행 파일 해시를 report.md에 적고, 실행 때 원자료에 남기지 않았다는 것도 밝혔다.

### RV-469 — `README.md`·`client/README.md`·`report.md` 세부 서술 정밀화

**[리뷰어]**
1. `256 B net`(`48,437.5`), `h6 net`(`43,837.5`), `4 KiB file-net 탐색`(`37,835.5`)을 버림 표기(`48,437`·`43,837`·`37,835`)했으나 반올림 규칙이 적혀 있지 않다.
2. [README.md:328-329](../../../README.md#L328-L329) 각주 1은 1차 첫 손실(`41,497` 8건)만 적고 2차 첫 손실(`51,261` 78건)을 생략했다.
3. [crates/dot-logger-client/README.md:97-100](../../../crates/dot-logger-client/README.md#L97-L100)에서 `957 records` 유실 회차(`lan-logger60.jsonl[1]`)가 윈도우 전체 부하 평균 5.59코어(타 3회 2.79~3.29)였던 단서([task060-windows-2026-12-23/report.md:187](../perf_runs/task060-windows-2026-12-23/report.md#L187))가 빠져 있다.

**[처리담당]** 수용. 버림 표기를 README와 report.md에 밝히고, 각주 1에 51,261건/s의 78건을, client README에 957건 회차의 부하 단서를 넣었다.

### 후속 의견 (지적 외 참고)

1. [README.md:351-353](../../../README.md#L351-L353)의 기존 2026-12-20 문구 `0.8–1.8 %`는 `EV-175` 원기록의 건/s 감소(`1.1~1.8%`)와 B/s 감소(`0.8~1.2%`)를 합친 범위가 그대로 남아 있다.
2. [run-s3.sh:34-44](../perf_runs/task060-s3/run-s3.sh#L34-L44)와 [run-soak.sh:12-18](../perf_runs/task060-soak-2026-12-23/run-soak.sh#L12-L18)에 `INT`/`TERM` 정리 트랩이 없어 외부 중단 시 자식 프로세스나 `/data/db` 잔여물이 남을 수 있다(추후 재실행 시 참고).
3. [report.md:39](../perf_runs/task060-s3/report.md#L39)의 `AcquireRefusedPool == refused`는 정확하나, 슬롯 상태별 사유에는 `AcquireRefusedInUse`(99.4%+) 외에 소량의 `AcquireRefusedReturnPending`(0.28~0.60%)이 함께 계수된다.

**[처리담당]** 1번은 README에서 건/s와 B/s 범위를 나눠 적었다. 2번은 두 스크립트를 다시 쓸 때 넣는다(`run-soak.sh`는 지금 실행 중이라 고치지 않는다). 3번은 그대로 둔다.

## 5. 독립 검증 근거 및 미실행 경계

- **실행·통과한 정적 검증 (`1512e3dc`, 2026-12-23 23:52~23:59 KST, 읽기 전용):**
  - `git diff d0a6a142..1512e3dc -- crates/ tests/ src/ vendor/`로 제품 코드 변경 0건 확인(`crates/dot-logger-client/README.md` 1건만 변경).
  - `README.md`, `crates/dot-logger-client/README.md`, `CHANGELOG.md`, `release_note.md`, `TASK-060.md`, `EV-183`, `task060-s3/report.md`, `task060-windows-2026-12-23/report.md`의 모든 수치를 `throughput-sweep-*.jsonl` 5종·`confirm.jsonl`·`target.jsonl`·`h6.jsonl`·`device-writes.txt`·`lan-*.jsonl` 4종과 Python으로 전수 대조.
  - 64 KiB file+net 거절 설명 검증: `crates/dot-logger/src/storage/{codec,retention}.rs`·`logger/budget.rs` 코드 대조 및 실패 8개 실행 60개 삭제 경계 + `2026-12-20` 대조 + `BatchWrite`/`RawInUse`/`ObserveCopy` 비교.
  - 옛 수치 잔존 grep 및 위생 검사(개인정보·IP·호스트명·토큰 0건, 0바이트 빈 파일 12건 RV-468 지적).
- **미실행 검증:** **모든 빌드·단위/통합 시험·Clippy·rustdoc·성능 재측정 미실행** (같은 PC에서 2026-12-24 03:50 KST까지 진행 중인 4시간 시험 보호를 위한 요청서 제한 준수). `/data/db` 미접근, 진행 중인 `task060-soak-2026-12-23/` untracked 파일 미접근.

## 6. 1차 재확인 (2026-12-24)

- **검토 범위:** `git diff 607ca57d..b4c8415e` (문서·빈 로그 정리만, 제품 코드 변경 0건).
- **항목별 확인:**
  - **RV-464 (`b4c8415e`):** [CHANGELOG.md:395-398](../../../CHANGELOG.md#L395-L398)·[README.md:316-317, 334-339](../../../README.md#L316)·[release_note.md:101](../../07_delivery/release_note.md#L101)(K15) 모두 삭제 시점 겹침과 미확인 원인 경계(`which step takes the time has not been measured`), `90 MB/s 0.4% · 100 MB/s 0.6%`, 표 전제 예외(`except 64 KiB with a file output`) 반영 확인 — **Resolved**.
  - **RV-465 (`b4c8415e`):** [report.md:43-46](../perf_runs/task060-s3/report.md#L43-L46)에 실측 첫 거절 시각(`20.7·21.8·23.0 s`)·간격(`2.6·2.7·2.9 s`, 2026-12-20 `25.9 s / 3.2 s`), 상한 보정 경계(`2,560 B` 여유 → `3,942`건·`31,536`건), `rotate_to`의 `room` → `publish` → `open` 순서, [EV-183](../verification_evidence.md#ev-183) `쓰던 파일 마감` 미확인 항목 반영 확인 — **Resolved**.
  - **RV-466 (`b4c8415e`):** [README.md:343-346](../../../README.md#L343-L346)에 표 속도 기준 `0.38 cores` 및 `1.3 to 3.6 ms` 반영 확인 — **Resolved**.
  - **RV-467 (`b4c8415e`):** [release_note.md:47, 54](../../07_delivery/release_note.md#L47)에 `TASK-060` 표 출처 및 포함 작업(`REV-110~112·114~117`) 반영 확인 — **Resolved**.
  - **RV-468 (`b4c8415e`):** 0바이트 빈 `stage-*.txt` 12개 전부 삭제(`find ... -size 0` 0건), [report.md:13](../perf_runs/task060-s3/report.md#L13)에 `LimitNOFILE=524288`·`OOMScoreAdjust=200`·실행 파일 SHA-256 앞 16자리(`0c297213440d4f77`) 및 사후 기재 사실 명시 확인 — **Resolved**.
  - **RV-469 (`b4c8415e`):** [README.md:317, 329-331](../../../README.md#L317) 내림 표기(`rounded down`)·각주 1의 `51,261`에서 `78 records of 3.1 million`, [report.md:18](../perf_runs/task060-s3/report.md#L18) 버림 기준, [crates/dot-logger-client/README.md:100-101](../../../crates/dot-logger-client/README.md#L100-L101) `957 records` 윈도우 부하 단서 반영 확인 — **Resolved**.
  - **후속 의견 1 (`b4c8415e`):** [README.md:355-356](../../../README.md#L355-L356) `1.1–1.8 % in records and 0.8–1.2 % in bytes` 분리 반영 확인.
- **검증 경계:** 4시간 시험 보호(03:50 KST까지)로 정적 대조만 수행, 모든 빌드·시험·측정 미실행(제품 코드 변경 없음).
- **1차 재확인 판정:** **Pass** (신규·잔여 P1 0건, P2 0건, P3 0건). 상태를 `Resolved`로 전환.
