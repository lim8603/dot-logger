# TASK-057 — legacy tap 손실을 세고 드러내기

| 항목 | 값 |
|---|---|
| Intent / Milestone | INT-001 / MS-013(정리) |
| Story | US-001·003 |
| 요구사항 | FR-019a(손실 회계) 취지 · 원칙 「RT는 빠르게, 버릴 땐 버리고 보고를 정확히」(2026-12-08 Human) |
| 설계 | `logger/mod.rs` 모드별 보장표(MS-013 §5.8), [TASK-053](TASK-053.md) 「S1 결과」 tap 손실 조사 |
| ADR | 없음(보고 필드 추가 — 0.2 alpha, `FacadeReport`는 `#[non_exhaustive]`) |
| 담당 | AI |
| 상태 | Done(2026-12-19) |
| 마지막 갱신일 | 2026-12-19 |
| 다음 액션 | 없음 — 완료. TASK-053 재개 |
| 의존 | TASK-052 |
| 예상 소요 | 0.5~1 인일 |

## 배경

2026-12-19 TASK-053 하네스에서 legacy tap(`LoggerBuilder::remote`)이 기록을 잃는 것을 보고 조사했다(Human 「tap 손실 원인부터 조사해」 → 「B 지금 확인해」 → 「권고대로, 세고 드러내는 쪽으로」). 경로 두 개:

- **A 실행 중 구독 창 넘침:** 구독자에게 Gap으로 보인다(문서화된 동작). 로거는 세지 않는다.
- **B 종료 때 꼬리 잘림:** tap 구성은 네트워크 스레드가 없어 core `Closed` 직후 hub를 닫고(`host.rs` `network.done()` → `remote.request_stop()` → `hub.try_close()`), 아직 보내지 못한 복사본은 `cut`, 보낸 뒤 ACK 전인 것은 `unacked`로 끝난다. 표시 없는 평문 구독은 End·Gap 없이 `Gone`(정상 끝과 같음). hub 단위 확인: 256 KiB 8건 offer 직후 닫기 → 받은 1~3건, Gap 0, offer 핸들 8건 모두 `Unknown`. tap은 핸들을 버리고(`logger/remote.rs` `Tap::offer`의 `let _ = self.hub.offer`) 보고서 `network`는 `None` → **로거·종료 보고·구독자 어디에도 안 보인다.**

**결정(Human 「권고대로」):** 세고 드러낸다. 종료 때 tap 배출을 기다리게 하지는 않는다(배달 대기·회계는 새 네트워크 출력의 몫).

## 작업 단계

| 단계 | 목표 | 종료 상태 | 상태 |
|---|---|---|---|
| S1 | 계수·보고 | 종료 보고에 tap 항목(`remote` feature): 구독 창 넘침(Gap)·종료 때 잘림(`cut`)·ACK 모름(`unacked`) 기록 수(필요하면 바이트)를 구독 전체 합으로. 실행 중 `Health`에도 낼지는 S1에서 판단해 보고. 실패 시험 먼저(구독자가 읽지 않는 동안 종료 → 잘린 수 > 0, 받은 + Gap + 잘림 = offer 수). `Tap::offer` 주석·`logger/mod.rs` 보장표·rustdoc·CHANGELOG Unreleased·API 문서 정정 | **Done**(2026-12-19 — `dd2f2d0`·REV-102 조치 `2025a9e`) |
| S2 | 리뷰·CI | 독립 리뷰, 브랜치 CI 19/19, main 반영 | **Done**(2026-12-19 — [REV-102](../../05_verification/reviews/REV-102_TASK057_TAP_LOSS_REVIEW.md) Closed, 브랜치 CI `50452978161`(`666f17a`) 19/19, [EV-171](../../05_verification/verification_evidence.md#ev-171), main 반영) |

## S1 결과 (2026-12-19, 구현 서브 에이전트 Sonnet → 팀장 검수)

- **계수:** legacy(tap) hub가 구독 전체 합 `TapTally`(잠금 없는 원자 계수)를 둔다 — offered·acked·gap·cut·unacked, 기록 수와 payload 바이트. tap 경로의 `offer`가 결과대로 센다(대기열 → offered, 창 넘침 → gap, hub가 닫힌 뒤 → cut), 스트림 종료(`end`)가 대기 중 → cut·보낸 뒤 ACK 전 → unacked. 스스로 끝난 스트림(임대 만료·자체 한도)에 대한 offer는 세지 않는다(그 구독자는 통보받았거나 없다).
- **노출:** 공개 `TapReport`(`#[non_exhaustive]`, feature `remote`) — `FacadeReport::tap`(최종)·`Health::tap`(실행 중), tap이 없거나 네트워크 출력이 있으면 `None`. 끝나면 `offered = acked + gap + cut + unacked`, `finalized`. host는 원자 계수만 읽는다(ledger 잠금 없음). 종료는 tap을 기다리지 않는다(결정대로). **`is_success()`·`is_lossless()`에는 넣지 않았다** — 「구성 출력 기준」(MS-013 §2.4 승인 의미) 그대로이고 tap은 파일 내용의 최선 노력 사본이라는 점을 rustdoc에 적었다.
- **문서:** `Tap::offer` 주석, `logger/mod.rs` 보장표 tap 행(「로거가 gap·cut·unacked를 센다, 평문 구독자는 gap 말고는 통보받지 못한다」), rustdoc, CHANGELOG `[Unreleased]`, API 계약(interface_contract). 공개 표면 gate `tests/api-surface/logger.txt` +16줄(추가만).
- **시험(실패 먼저):** `facade_remote.rs` tap 시험(종료 잘림 — 읽지 않는 구독자에서 16건 중 cut 8·unacked 8, 창 넘침 gap, tap 없음 `None` 등), hub 단위 시험. 반복: 창 넘침 80회·종료 잘림 25회 흔들림 없음, `Cut` 계수 제거 돌연변이 → 실패.
- **검증(팀장 재실행):** fmt·Clippy(워크스페이스 all-features·`-p dot-logger` 기본) 0, 워크스페이스 `--all-features` 1.96.0·1.85.0 각 **1039 Pass**·0 실패·5 ignored, tap 시험 5회 통과. 에이전트: dot-logger feature 없음·`remote`·`remote,config-file` 통과, `cargo doc -D warnings` 0. **미확인:** feature 조합 28개 전체(브랜치 CI).
- **남은 것:** `unacked`에는 구독자가 실제로 받은 것도 섞일 수 있다(ACK가 늦었을 뿐) — 시험은 「받은 ≤ unacked」까지. 평문 구독자에게 종료 잘림을 알리는 수단은 없다(v0.1.1 wire 호환, 결정대로).

- **REV-102 조치(2026-12-19):** RV-407 `TapTally` seqlock(쓰기 하나·읽기 잠금 없음, 복사본의 offered와 결과를 한 번에 — 모든 스냅샷 `offered >= 결과 합`, 기록·바이트 짝 일치, `Health`는 직전 일관 값 `tap_last`), RV-408 스스로 끝난 스트림에 대한 hub 닫힘 뒤 offer 미계수, RV-409 시험 timeout 5 s, RV-410 `cut` 설명·경계 단위 시험. 검증 중 기존 시험 흔들림 발견·조치(`7352570`): 표시 구독 시험이 OFF 직후 ON → 느린 러너에서 `MarkerOverflow`(1 CPU + stress, 1.85 2/15 → 0/15), v0.1.1 client 행 스위치 기한 1 → 5 s — TASK-056 전수에서 빠진 시간 가정.

## 완료 기준

- [x] tap 구성의 모든 손실 경로(넘침·종료 잘림·ACK 모름)가 종료 보고에 계수되고, 보장표·주석이 실제와 맞음.
- [x] 실패 시험 먼저, 두 Rust 전체 시험·Clippy·feature 조합, 독립 리뷰, 브랜치 CI 초록.
