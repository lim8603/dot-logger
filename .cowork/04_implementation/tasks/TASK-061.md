# TASK-061 — SSD에서 처리량이 절반으로 떨어지는 원인과 다른 로거 비교

| 항목 | 값 |
|---|---|
| Intent / Milestone | INT-001 / MS-013 |
| 요구사항 | NFR-001 · NFR-009 |
| 담당 | AI |
| 상태 | In Progress |
| 마지막 갱신일 | 2026-12-25 |
| 다음 액션 | S2 설계: 파일 동기화를 다른 스레드로(보장은 그대로) |
| 의존 | EV-189~191 |
| 브랜치 | develop에서 `feature/task-061-…` |

## 배경

- 256 B 포화가 tmpfs 217.8만 건/s, SSD(ext4) 111.4만 건/s다. h6 요청 100.2만 건/s는 tmpfs에서 전부, SSD에서 87.2만 건/s를 받는다([EV-189](../../05_verification/verification_evidence.md#ev-189), [EV-191](../../05_verification/verification_evidence.md#ev-191)). 원인은 재지 않았다.
- 2026-12-25 같은 PC에서 Quill · fmtlog · NanoLog · spdlog · tracing과 비교했다(tmpfs, 256 B, 생산자 1). rosbag2는 ROS 2가 필요해 빠졌고 공개 수치(2022-11, 100 B)만 있다.
- 2026-12-25 Human: 「rosbag2 도 설치해서 비교대상군으로 편입하고, SSD에서 절반으로 떨어지는 원인도 확인하도록 스캐쥴 해보자」.

## 작업 단계

| 단계 | 목표 | 종료 상태 | SSD 쓰기 상한 | 상태 |
|---|---|---|---|---|
| S1 | SSD 저하의 원인 확정 | 파일 스레드 시간을 쓰기 · 동기화 · 파일 교체 · 나머지로 나누고, 후보를 하나씩 바꿔 처리량이 따라 변하는지 본다(동기화 주기, 동기화 없음, 쓰기 단위, 파일 교체 없음). 같은 양을 그냥 쓰는 기준선과 비교한다. 줄일 수 있는 몫과 장치의 몫을 가른다 | 20 GB(약 13 GB 씀) | Done — [EV-192](../../05_verification/verification_evidence.md#ev-192) |
| S2 | 줄일 수 있으면 고침 | 실패 시험 먼저, 독립 리뷰, 재측정. 저장 보장(동기화 주기, 손실 계수)을 바꾸는 안은 Human 결정 | S1 뒤에 정함 | Planned |
| S3 | rosbag2를 비교 대상에 넣음 | Docker 공식 `ros:lyrical-ros-base`(시스템 설치·sudo 없음). 256 B, 생산자 1, tmpfs. ① 저장 부분만 ② 토픽 발행부터 파일까지를 나눠 재고, 기본 MCAP · CRC 포함 · 색인 없음 설정을 적는다. 파일의 기록 수와 rosbag2가 센 유실 수를 대조한다 | 이미지 약 2 GB | Planned |
| S4 | 비교를 SSD로 넓히고 정리 | 일곱 로거를 `/data/db`에서도 잰다. 동기화를 하지 않는 로거에는 끝에 `fsync`를 한 번 넣은 값도 함께 적는다. 벤치 코드 · 원자료를 저장소에 넣고 보고서를 쓴다 | 20 GB | Planned |
| S5 | 비교 결과 공개 | README에 같은 PC 비교표와 조건 · 한계를 넣는다(Human 2026-12-25 「공개기록은 아까 정리한 스캐쥴 뒤로 바로」). 하는 일과 저장 보장이 다르다는 것을 표 옆에 적고, 벤치를 누구나 다시 돌릴 수 있게 한다. 독립 리뷰 | 없음 | Planned |

순서는 S1 → S3 → S4 → S5이고, S2는 S1의 결과에 따른다.

## 조건

- 측정은 `/tmp/dot-logger-measure.lock`을 잡고, SSD 쓰기는 `/data/db`에만 장치 계수로 상한을 건다.
- **v0.2.0은 이 Task가 끝난 뒤에 낸다**(Human 2026-12-25 「끝나면 내자」). 성능 비교를 공개할지는 원인을 보고 Human이 정한다(「원인이 무엇이냐에 따라서 내가 성능공개 결정할께」).
- TASK-042 D2(「자체 숫자와 방법만 공개」)는 2026-12-25 Human 결정으로 바뀌었다. 문구와 표는 공개 전에 Human이 본다.

## 지금 있는 것

- 벤치: `/data/build/logcmp`(저장소 밖). `bench/run.py`, `out/runs.jsonl`(66회, 기록 수 모두 일치).
- SSD 전후 비교: [보고서](../../05_verification/perf_runs/record-cost-ssd-2026-12-25/report.md), `ssd.py`.
- 스레드 표본 도구: `perf_runs/record-cost-2026-12-24/prof.c` · `sym.py`.
