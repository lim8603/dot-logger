# TASK-050 — MS-013 단계 2: 네트워크 출력·파일 없는 시작·손실 회계·종료

| 항목 | 값 |
|---|---|
| Intent / Milestone | INT-001 / [MS-013](../milestones/MS-013.md) 단계 2 |
| Story | US-001·003·004 |
| 요구사항 | FR-019a·021·022, NFR-010 — [TC-015](../../05_verification/test_case.md#tc-015--출력-구성네트워크-전용전송-스위치) 2단계 |
| 설계 | MS-013 §5.2·§5.4·§5.8·§5.9·§5.10·§6·§8.1 |
| ADR | [ADR-017](../../03_design_artifacts/adrs/ADR-017_output_model_copy_observer.md) |
| 담당 | AI |
| 상태 | Done |
| 마지막 갱신일 | 2026-12-03 |
| 다음 액션 | 완료(2026-12-03) — CI run `46888975192`(`18f989f`) **19/19 Pass**(2026-12-03 — macOS 작업 2개는 러너 부족 취소 뒤 실패 작업만 재실행 Pass), REV-086 Closed(16건, EV-153). 다음은 [TASK-051](TASK-051.md) |
| 의존 | TASK-049 |
| 예상 소요 | 6~7 인일(TASK-048 S6 재산정 2026-11-29: host 루프 비차단화·결정적 훅(EV-141), 네트워크 스레드 이벤트 깨우기(K11, EV-143), 기록당 비용 계측 지점(K14)) |

## 목표

facade에서 네트워크 출력을 선언하고, 파일 없이 시작한다. 송신 쪽에서 네트워크 손실을 세고, 종료 시 구성된 자원만 기다리며 그 결과를 보고한다. 0.2의 facade breaking 대부분이 이 단계에 있다.

## 작업 단계

| 단계 | 목표 | 종료 상태 | 상태 |
|---|---|---|---|
| S0 | 계약·이관 비용 | API §25.2(facade 네트워크 출력·보고·종료). 기존 보고 타입 `#[non_exhaustive]` 이관 비용 확인과 결정 기록(Q7). 공개 표면 예상 항목 수 | **초안 Done**(2026-11-29) — [API §25.2](../../03_design_artifacts/interface_contract.md#252-facade-네트워크-출력보고종료-task-050-단계-2). Q7 실측: facade 보고·오류 15개 저장소 안 깨짐 0, `Shutdown` 1·`Logged` 7·`RemoteEvent`+`ClientError` 6. 권고안 **2026-11-29 Human 승인** — S1에서 facade 15개 + `ObserverCounts`에 붙인다. 표면 35 → 42(TASK-050) → 53~55(TASK-052 뒤) 예상 |
| S1 | 선언·구성 검증 | `network_output`·`NetworkOutput`, `Missing::Output`, `StartError::Conflict`(2개·`remote()` 동시), H5 기본 경로, `outputs_named`·`file_output_named`·혼용 거절, C5 tap 불변, Q7 `#[non_exhaustive]`(facade 보고·오류 15개 + core `ObserverCounts`, API §25.2). 조합 3종·출력 0개 시험 Green | **Done**(2026-11-29) — `tc_015_network_output` 9건(출력 0·`Conflict`·이름 규칙·선택 오류·이름/index 같은 plan·링 external 예약·링/복사 하한·네트워크 전용 plan·파일 + 네트워크 시작·종료) + 단위 `routes_follow_the_default_path_and_named_selection`(H5). 전체 783 Pass·5 ignored, Clippy 3 feature 조합, MSRV 1.85 check, 표면 35 → 36(`NetworkOutput`, diff 확인 뒤 bless). 링을 비우는 네트워크 스레드는 S2(그때까지 복사는 링이 차면 `ring_full`), 파일 없는 `start()`는 S3 |
| S2 | 네트워크 스레드·hub 회계 | 네트워크 출력 스레드, hub 기록 상태(`queued`→`partial`→`sent`→`acked`)·잠금 안 계수, L1~L3·`offer_pending`, 항목 시작·offer·항목 끝 정산, Health seqlock(3회·`stale`). §5.4 시험 목록 Green. **네트워크 스레드는 이벤트 깨우기**(턴에 게시가 있을 때만 1회 `unpark`, 시간 대기는 보조 — K11, EV-143)와 Windows·macOS CI에서 소형 처리량 확인, **기록당 비용 계측 지점**(서버 송신·hub 잠금·client — K14) | **Done**(2026-11-30) — hub `ledger` 잠금(순서 ledger → registry → 상태)에서 L2·L3 전이 계수, 칸 seqlock 게시(3회·`stale`), 항목 시작·offer·항목 끝·감독 봉인(`try_seal`, 멱등·늦은 worker/ACK 변경 0)·구독 종료 `cut`/`unacked`. `dot-logger-network` 스레드(K11 이벤트 깨우기 — 깨우기 제거 돌연변이에서 지연 700 ms로 실패), 실패 격리(`OutputLosing`·이후 `output_failed`·잡힌 항목 `abandoned`). 공개 `Health.network`·`Health.durability`·`NetworkHealth`·`RingCounts`·`SubscriptionCounts`·`SubscriptionReport`·`Durability`·`Degradation::OutputLosing`, 표면 36 → 41. 시험: hub 단위 11(`ledger_tests`), 단위 1(스레드 실패), client 6(`tc_015_network` — 수신·보존식·무구독·이탈·깨우기·소형 처리량 Linux 약 8,000건/s). K14는 2026-11-30 Human 결정(D안)으로 feature `profiling`(`dot_logger::profiling`, 구간 8·계수 10, [EV-148](../../05_verification/verification_evidence.md#ev-148)). CI `46385920050` 19/19 — 깨우기·소형 2,048건 시험이 3 OS × 2 Rust에서 Pass(OS별 수치는 TASK-053) |
| S3 | 네트워크 전용 모드 | 파일 IO 0, §5.10 예약 합계 검증, `Health.durability = None`, `Plan.sync_every = ZERO`·`PlanWarning::Unused`, `EventError::NotConfigured`, 예산 경계 ±1, 재연결 1,000회·최대 구독·포화 heap | **Done**(2026-11-30) — 파일 출력 없는 `start()`(IO 스레드 0·디렉터리 0·주기 sync 생략), `Plan.sync_every = ZERO`, `sync_every` 불필요·주면 `PlanWarning::Unused(SyncEvery)`(프리셋 채움은 보고 안 함), `Durability::None`, `EventError::NotConfigured`, 관측 전용 기록 `assigned 0`. 예산 경계 ±1(기본 한도·writer 16개·2 KiB 메시지에서 정확히 `required`로 시작, −1은 `Budget`). `tests/network-heap`(계수 allocator): 재연결 1,000회 뒤 heap 증가 0 B, 최대 구독 4 + 포화 1 s 피크 +0.6 MB(예약 64 MiB). **heap 시험이 S2 결함 발견**: 단일 seqlock이라 밀린 링 소진 중 `Health` 항상 `stale` → 묶음별 seqlock·바뀐 칸만 게시(K14 잠금 보유 3.2 → 2.0 µs). 표면 41(변형 `Unused` 추가). [EV-149](../../05_verification/verification_evidence.md#ev-149) |
| S4 | 종료·실패 격리 | 감독 정산(생산 닫기·봉인·위치 정산, 멱등), IO 스레드별 발행 셀(마지막 동작 CAS), `files_late`·`files_complete()`·`files_settled()`, `finalized`/`reclaimed`, 모드별 `Closed`, `finish` 대기 중 host 기한 감시. §5.9 두 판정표·모드 표 행별 시험 Green. spike에서 넘긴 시험(EV-141, REV-084): **회수 턴 봉인 잠금 실패 → 기한 전 다음 턴 정산**(RV-270), `is_lossless()`를 **정상 무손실과 손실 동반 확정 두 경우**로 검증·L1 고정 전 `finalized` 불가(RV-271), IO 스레드가 셀 CAS 없이 끝나는 조기 반환 주입 → host 보조 CAS `Failed`, 파일 0 구성의 주기 sync 생략·observer-only 기록의 보고 산식(`assigned` 0)·`sync_files: true` 즉시 성공을 직접 단언(RV-276), host·IO·네트워크 결정적 훅, 종료 시험마다 실행 시간 제한 | **Done**(2026-11-30, CI 2026-12-01 Pass `46659202182`, [EV-150](../../05_verification/verification_evidence.md#ev-150)) — host 종료 단계 비차단화(IO·네트워크·listener 매 턴 확인, 기한 보고 1회), IO 스레드별 발행 셀, `files_closed_at`·`files_late`·`files_complete()`·`files_settled()`·`network_loss()`·`is_lossless()`, `NetworkReport{finalized, reclaimed}`, 네트워크 스레드 ACK 대기·취소, 모드별 `Closed`. 시험(결정적 훅 `hold_io_finish`·`hold_io_cell`(스레드별)·`hold_io_exit`·`hold_host`·`hold_network_exit`·`fail_finish`): 셀 기록 전 정지(`None` → 성공), 셀 게시 뒤 회수 지연(기한 보고에서 성공 확정), `finish`가 기한 뒤(`Closed`여도 실패), host 턴 지연(판정 불변), host 무응답(기한 + 5 s `Unresponsive` → `Closed`), `finish` 전 IO panic, IO 스레드 둘 중 하나만 늦음(`None`), 한 출력만 발행 실패(실패 확정), 봉인 잠금 실패 기한 턴(`finalized` 거짓 → 재시도 → `Closed`), 스레드 회수 지연(`finalized` 참·`reclaimed` 거짓 → `Unresponsive` → `Closed`), 실행 중 네트워크 실패 뒤 종료, 조용한 구독자(기한 정산), 파일만·파일 + tap(listener 정지 지연 `Incomplete`)·네트워크만(무손실). 돌연변이(셀 `Pending`을 발행으로 봄) 검출. 표면 42 |
| S5 | `loss_file` 옵션 | 선택 로컬 손실 요약 파일(1초 버퍼·1,024 구간·4초 큐·`max_bytes` 회전, `Degraded(OutputLosing)`) | **Done**(2026-11-30, CI 2026-12-01 Pass `46659202182`, [EV-151](../../05_verification/verification_evidence.md#ev-151)) — Human 결정 A안(시간 구간, 「권고대로」). host 10 ms 표본 → 1초 버퍼(1,024 구간, 합침 `loss_file_coarsened`) → 고정 큐 4초분(넘치면 `loss_file_dropped`) → `dot-logger-loss` 스레드가 JSON Lines 기록·`max_bytes` 회전(`.1`). 쓰기 오류 `Degraded(OutputLosing)`. 시험: 단위 5(구간 열기·늘리기·닫기, 퇴역 구독 → 0, 1,024 초과 합침·건수 보존, 큐 부족 시 1초분 폐기, 회전·머리), facade 4(파일 구간 합 = 보고 손실, 쓰기 오류 → `OutputLosing`, 기록 스레드 막힘 → `finalized`·`reclaimed` 거짓 → `Closed`, 예산·검증). 돌연변이(회수에서 기록 스레드 제외) 검출. 표면 42(메서드만 추가) |
| S6 | 문서·마감 | README·rustdoc 모드별 보장표(NFR-010), L3 「네트워크 전용」 레시피, 공개 표면 gate(≤ 60, `--bless`는 diff 확인 뒤), 외부 소비자 검증, CHANGELOG, 두 Rust 회귀·Clippy·feature·Miri·CI, EV, 독립 리뷰 | **Done**(2026-12-03) — 보장표(README 「Outputs and what each guarantees」·`logger` rustdoc), 레시피 `l3_network.rs`(L1 + 6줄, 무구독 1,000건 손실 보고), 외부 소비자 `network_only_contract`(두 Rust), CHANGELOG `is_success()` 의미 변경 맨 앞·굵게, 표면 42/60 변화 없음. [EV-152](../../05_verification/verification_evidence.md#ev-152). 독립 리뷰 [REV-086](../../05_verification/reviews/REV-086_TASK050_STAGE2_REVIEW.md) Conditional(P1 2·P2 8·P3 1) → 11건 조치 → 재확인 5건 추가 → 3차 Pass·Closed(총 16건, [EV-153](../../05_verification/verification_evidence.md#ev-153)). CI run `46888975192`(`18f989f`) **19/19 Pass**(2026-12-03 — macOS 작업 2개는 러너 부족 취소 뒤 실패 작업만 재실행 Pass) |

## 완료 기준

- [x] FR-019a·021·022·NFR-010 수락 시험 Pass(2026-12-03 대조).
  - FR-019a: 조합 3종·출력 0개(`Missing::Output`)·`remote()` 동시 `Conflict`·H5 기본 경로·이름/index 혼용 거절 — S1 `tc_015_network_output`, 네트워크 전용 시작·종료 S3(EV-149).
  - FR-021: 로거 파일 0·디렉터리 0, 예산 경계 ±1(writer 16·`message_bytes` 2 KiB), 재연결 1,000회 heap +0 B·최대 구독 + 포화 +0.6 MB(관리 예약 64 MiB 안), RT 쪽은 링이 차면 `ring_full`로 버리고 기다리지 않음 — S3(EV-149). **runtime·TLS 여유의 측정 공개는 TASK-053 몫.**
  - FR-022: §5.4 중단점 6곳 봉인·정확히 1회 정산·`offer_pending` 포함 Health 등식·client Gap = 서버 `gap`·`is_lossless()` 구성 출력 기준 — S2(EV-147)·S4(EV-150)·REV-086 조치(EV-153).
  - NFR-010: README·rustdoc 보장표, `Health.durability`(`File`/`None`) — S6(EV-152)·S2·S3.
- [x] 표면 gate(42/60)·외부 소비자(두 Rust)·CI(run `46888975192`(`18f989f`) **19/19 Pass**(2026-12-03 — macOS 작업 2개는 러너 부족 취소 뒤 실패 작업만 재실행 Pass))·독립 리뷰 REV-086 Pass·EV-147~153.
