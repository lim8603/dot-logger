# TASK-057 — legacy tap 손실을 세고 드러내기

| 항목 | 값 |
|---|---|
| Intent / Milestone | INT-001 / MS-013(정리) |
| Story | US-001·003 |
| 요구사항 | FR-019a(손실 회계) 취지 · 원칙 「RT는 빠르게, 버릴 땐 버리고 보고를 정확히」(2026-12-08 Human) |
| 설계 | `logger/mod.rs` 모드별 보장표(MS-013 §5.8), [TASK-053](TASK-053.md) 「S1 결과」 tap 손실 조사 |
| ADR | 없음(보고 필드 추가 — 0.2 alpha, `FacadeReport`는 `#[non_exhaustive]`) |
| 담당 | AI |
| 상태 | In Progress(2026-12-19 착수) |
| 마지막 갱신일 | 2026-12-19 |
| 다음 액션 | S1 구현 |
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
| S1 | 계수·보고 | 종료 보고에 tap 항목(`remote` feature): 구독 창 넘침(Gap)·종료 때 잘림(`cut`)·ACK 모름(`unacked`) 기록 수(필요하면 바이트)를 구독 전체 합으로. 실행 중 `Health`에도 낼지는 S1에서 판단해 보고. 실패 시험 먼저(구독자가 읽지 않는 동안 종료 → 잘린 수 > 0, 받은 + Gap + 잘림 = offer 수). `Tap::offer` 주석·`logger/mod.rs` 보장표·rustdoc·CHANGELOG Unreleased·API 문서 정정 | Planned |
| S2 | 리뷰·CI | 독립 리뷰, 브랜치 CI 19/19, main 반영 | Planned |

## 완료 기준

- [ ] tap 구성의 모든 손실 경로(넘침·종료 잘림·ACK 모름)가 종료 보고에 계수되고, 보장표·주석이 실제와 맞음.
- [ ] 실패 시험 먼저, 두 Rust 전체 시험·Clippy·feature 조합, 독립 리뷰, 브랜치 CI 초록.
