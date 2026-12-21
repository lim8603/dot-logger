# TASK-060 — 네트워크 출력 처리량 개선: 로거 RT 거절과 client ACK 순환

| 항목 | 값 |
|---|---|
| Intent / Milestone | INT-001 / MS-013 |
| 요구사항 | NFR-009(내부 목표 「루프백 4 KiB 이상 ≥ 300 MB/s」) · NFR-001 · FR-020~022 |
| 담당 | AI |
| 상태 | In Progress |
| 마지막 갱신일 | 2026-12-21 |
| 다음 액션 | S0 원인 확정 |
| 의존 | TASK-053(측정·하네스) · TASK-058 |
| 브랜치 | `feature/task-060-s0-…`부터 단계마다(develop에서) |

## 배경

TASK-053 S3에서 4 KiB 이상 ≥ 300 MB/s 내부 목표에 못 미쳤다. 크기별 첫 손실(원자료 `perf_runs/task053-s3-2026-12-20/` sweep JSONL):

| 크기 | 무손실 최고(net) | 첫 손실 | 구간 |
|---|---|---|---|
| 64 B·256 B·4 KiB·h6·1 MiB | 53,125·50,000·29,292 건/s·k 7.75·575 건/s | 구독자 Gap(수신 창 참) | client ACK 순환 + host 묶음 주기 |
| 64 KiB | 3,050 건/s(file-net 953) | RT `Capacity` 거절 | 로거 — 슬롯 보유 약 21 ms(file-net 약 67 ms) 역산 |

2026-12-21 Human: 「클라이언트랑 로거 둘다 고치는 계획으로 가자」, 「최소한 고치려 시도는 해보고 출시」 — v0.2.0 릴리즈(TASK-059)·Probe 착수(TASK-026)는 이 Task 뒤.

## 작업 단계

| 단계 | 목표 | 종료 상태 | 상태 |
|---|---|---|---|
| S0 | 원인 확정 | 로거: 64 KiB 거절이 어느 풀(`try_acquire` 슬롯 / `try_record_raw` 큐)인지, 슬롯 보유 시간 구간별(수집 → host → 파일 → 네트워크 복사 → 반납) — `profiling` feature 안 계측. client: ACK 순환 구간별(수신 → ACK 송신 → RPC 완료 → 회수), host `idle_wait` 몫. 후보를 하나씩 바꾼 짧은 net 실행(SSD 쓰기 0)으로 원인 판정. 독립 리뷰 | In Progress |
| S1 | 로거 수정 | S0 원인 제거, 64 KiB RT 거절 한계 상승 — 시험(실패 먼저)·독립 리뷰 | Planned |
| S2 | client 수정 | ACK 회수·묶음 단위(·host 주기는 S0 결과에 따라), 4 KiB 이상 Gap 한계 상승 — 시험·독립 리뷰 | Planned |
| S3 | 재측정·공개 | S3 표·H6 재측정(약 1.5 h, `/data/db` 약 100 GB — 시작 전 Human 확인), README 갱신, NFR-009 내부 목표 대조 | Planned |

## 완료 기준

- [ ] 두 원인을 계측으로 확정하고 각각 고친 뒤 재측정. 목표에 못 미치면 원인과 숫자를 그대로 기록.
