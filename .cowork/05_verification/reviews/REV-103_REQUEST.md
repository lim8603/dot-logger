# REV-103 리뷰 요청 — TASK-053 S0 상태 그림·S1 측정 하네스

| 항목 | 내용 |
|---|---|
| 요청 일자 / 요청자 | 2026-12-19 / lim8603(프로젝트 오너), 작성 AI 개발 세션(`orca_session_id:07699dc0-2b07-4592-93fb-c939c52bb756`) |
| 받는 쪽 | 독립 리뷰 전용 세션(`orca_session_id:cd632386-7572-4d6a-b43c-5b9812161aa7`) — 제품 코드·시험·스크립트·CI 수정 금지(지적만) |
| 대상 | [TASK-053](../../04_implementation/tasks/TASK-053.md) 착수 결정·「S1 결과」·판단 결과. S0: [MS-013](../../04_implementation/milestones/MS-013.md) §5.11 상태 그림 5개와 §5.6·§5.9 링크(불일치 6건 기록). S1: `tests/throughput`(하네스), `scripts/throughput-sweep.py`, 제품 코드 `crates/dot-logger/src/profiling.rs`·`routing/observer.rs`(feature `profiling` 안 `Section::ObserveCopy` 구간), 워크스페이스 멤버 추가(`Cargo.toml`·`Cargo.lock`) |
| 기준 | **작업 트리 브랜치가 `task-053`으로 바뀝니다.** 코드: `git diff 5c84dc4..task-053 -- crates tests scripts Cargo.toml Cargo.lock`(`5c84dc4` = main, TASK-057 반영 — `task-053`은 `1611c59`에서 main을 합침). 문서: `git diff 5c84dc4..task-053 -- .cowork/04_implementation/milestones/MS-013.md .cowork/04_implementation/tasks/TASK-053.md` |
| 결과물 | 이 폴더에 `REV-103_TASK053_S0_S1_REVIEW.md`(초기 상태 `Open`), 지적 번호는 `RV-411`부터. 형식은 [REV-102](REV-102_TASK057_TAP_LOSS_REVIEW.md)와 같게. Pass를 막는 지적(P1·P2·P3)과 막지 않는 「후속 의견」을 나눈다 |
| 상태 동기화 | 리뷰 세션이 [project_state.md](../../06_evolution/project_state.md)의 코드리뷰 현황에 REV-103을 등록한다. **커밋은 리뷰 문서와 project_state.md만 add 하고, push하지 않는다** |
| 회신 | Orca 메시지로 개발 세션에 종합 판정·P1/P2/P3 수·문서 경로·커밋을 보낸다. **개발 세션은 회신 전에 마감할 수 있다** — 그때는 리뷰 문서·project_state로 확인한다 |

## 1. 무엇을 보나

측정 계획은 MS-013 §8.2(NFR-009·H6). 원칙: 생성·수락·수신을 독립 집계(REV-084 RV-273·274), 관측을 종료 배출 전에 닫지 않음, 무손실 판정 자동화.

1. **S0 그림:** 상태·전이가 코드·MS-013 본문과 맞는가, 기록한 불일치 6건이 맞는가·빠진 불일치는 없는가, 측정 관측점 대응이 맞는가.
2. **관측 정확성:** 생성·수락·client 고유 수신(seq 비트셋, 빈 범위)·배출 시간·파일 완료율이 서로 섞이지 않는가, 자식 프로세스 구독자와 `profiling` 합계 분리, 관측이 종료 보고·구독 끝까지 열려 있는가.
3. **판정:** 무손실 판정 조건(누락·중복 0, 손실 계수 7개 0, 큐 기울기, `is_success`)이 §8.2와 맞는가. 기울기 3σ 허용(Human 승인)과 엄격 판정 병기, tap은 Gap 비율(`FacadeReport::tap`) 판정.
4. **쓰기 안전:** 출력 경로가 tmpfs·`/data/db`만 허용되는가(같은 프로세스에서 확인, `/` T500·`/data/build` 거부), 여유 공간 확인, 실패해도 정리, sweep 스크립트의 시간·쓰기량 사전 출력과 1 h·200 GB 넘는 계획 거절.
5. **제품 코드:** `ObserveCopy` 구간이 feature 없이는 아무것도 바꾸지 않는가, 구간 경계(복사 1건, 거절 제외)가 맞는가.
6. **시험 시간 가정:** 하네스 단위 시험에 TASK-056 원칙 위반이 없는가.

## 2. 범위 밖

- S2 실행(아직 안 함, Human 승인 대기)과 수치. 바이트 기준 수신 창(기능 논의 안건).
- tap 손실 계수 자체(TASK-057, REV-102 Closed).

## 3. 참고 명령

```sh
git diff 5c84dc4..task-053 --stat
cargo +1.96.0 test -p dot-logger-throughput --locked
cargo +1.96.0 build --release -p dot-logger-throughput --locked
mkdir -p /dev/shm/rev103 && /data/build/target/release/dot-logger-throughput --mode file-net --profile h6 --k 1 --seconds 3 --dir /dev/shm/rev103; rm -rf /dev/shm/rev103
python3 scripts/throughput-sweep.py --help
```
