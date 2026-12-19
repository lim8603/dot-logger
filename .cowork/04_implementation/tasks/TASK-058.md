# TASK-058 — 기본 수신 창 128칸(구독 바이트 창 8 MiB)

| 항목 | 값 |
|---|---|
| Intent / Milestone | INT-001 / MS-013(정리) |
| Story | US-001·004 |
| 요구사항 | NFR-009(처리량) · 원칙 「RT는 빠르게, 버릴 땐 버리고 보고를 정확히」 |
| 설계 | 기본 한도 파생(API §18.11, `logger/remote.rs` `default_limits`), [TASK-053](TASK-053.md) 「S2 결과」 |
| ADR | 없음 예상(기본값 변경 — 0.2 alpha, CHANGELOG). 착수 때 승격 기준 확인 |
| 담당 | AI |
| 상태 | Planned(2026-12-19 등록) |
| 마지막 갱신일 | 2026-12-19 |
| 다음 액션 | TASK-053 REV-104 처리 뒤 착수, TASK-026(Probe 반입) 전에 끝낸다 |
| 의존 | TASK-053 S2 |
| 예상 소요 | 0.5~1 인일 |

## 배경

TASK-053 S2(2026-12-19): 수신 창 64칸에서 h6 무손실 상한은 net k=4·file-net k=3.75, 창 128칸(서버 구독 바이트 8 MiB, ring도 8 MiB)에서 net k=10.5·file-net k=7. 작은 기록 상한은 CPU가 아니라 ACK 순환에 묶인 창이다. 지금 기본 파생 한도는 구독 바이트를 4 MiB로 자르므로(`subscription_bytes: bytes.min(4 MiB)`) 64 KiB 기록이 있는 구성에서 client가 128칸을 요청하면 서버가 구독을 거절한다.

**결정(Human 2026-12-19 「성능과 비용의 선택지라면, 램용량을 늘려 성능을 잡는 쪽을 택하겠어」):** 기본을 128칸으로 올린다. 비용(구독당 서버 4 → 8 MiB, 기본 구독 4개면 최대 +16 MiB 예약, 네트워크 복사 ring 기본 4 → 8 MiB, client 128칸 × 기록 크기)은 받아들인다. 같은 날 앞선 결정 「기본값은 올리지 않고 Probe 안내만 128+」(TASK-053 「S1 결과」 수신 창 크기)을 이 결정이 대신한다.

## 작업 단계

| 단계 | 목표 | 종료 상태 | 상태 |
|---|---|---|---|
| S1 | 기본값 변경 | 서버 기본 파생 상한 4 → 8 MiB(빌더 `default_limits`, legacy tap `remote()`도 같은 파생인지 확인), client 쪽 기본·예제·viewer가 64칸을 쓰는 곳을 128로(제품 기본이 없는 곳은 안내·예제), 메모리 예산 영향(`plan().required_bytes` 증가분)을 시험으로 고정. 실패 시험 먼저. rustdoc·API §18.11·보장표·CHANGELOG `[Unreleased]`·README 안내. 하네스 `tests/throughput`의 `WINDOW_BYTES` 등 4 MiB 가정 정리 | Planned |
| S2 | 확인 측정 | tmpfs·짧은 실행으로 기본 구성(플래그 없이)이 창 128 결과(TASK-053 ②′)와 같은 수준인지 확인 — 시간·쓰기량 먼저 알림 | Planned |

## 범위 밖

- ACK RPC 겹쳐 보내기(작은 기록 상한의 원인 — 별도 기능 논의 안건), 바이트 기준 수신 창.
