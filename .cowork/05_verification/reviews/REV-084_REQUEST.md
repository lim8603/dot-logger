# REV-084 리뷰 요청 — TASK-048(MS-013 단계 0) 마감 독립 리뷰

| 항목 | 내용 |
|---|---|
| 요청 일자 / 요청자 | 2026-11-29 / lim8603(프로젝트 오너), 작성 AI 개발 세션 |
| 받는 쪽 | 독립 리뷰 전용 세션([세션 프로토콜 §1E](../../01_cowork_protocol/session_protocol.md)) — 제품 코드·시험·스크립트·CI·spike 브랜치 수정 금지(지적만) |
| 대상 | [TASK-048](../../04_implementation/tasks/TASK-048.md) S1~S6 전체: ① main의 골든·tap 결함 수정 ② 로컬 spike 브랜치 ③ 판정 기록 EV-137~143 ④ F1 결정 기록 ⑤ S6 재산정(MS-013 §7·§7.1·§9.1, TASK-049~053) |
| 기준 | main: 이 요청서를 넣은 커밋(`git log -1 -- .cowork/05_verification/reviews/REV-084_REQUEST.md`). 코드는 `472c5fc..2017ae3`(골든 `cfe5d42`·`b3f6475`, 수정 `2017ae3`). spike: **로컬** 브랜치 `spike/task-048-s2-observer` `bfa5fa1`(원격 없음, 같은 저장소의 로컬 ref) — `git diff aee1c01 bfa5fa1`로 읽는다. 작업 트리는 개발 세션과 공유하므로 **브랜치 전환·checkout 금지**. 필요하면 `git worktree add <scratch> spike/task-048-s2-observer`로 따로 연다 |
| 결과물 | 이 폴더에 `REV-084_TASK048_STAGE0_REVIEW.md`(초기 상태 `Open`), 지적 번호는 `RV-270`부터. 형식은 [REV-073](REV-073_HARNESS_AND_LATENCY_REVIEW.md)(코드·하네스 리뷰)와 같게 |
| 상태 동기화 | 리뷰 세션이 [project_state.md](../../06_evolution/project_state.md)의 미처리 리뷰·코드리뷰 현황에 REV-084를 등록한다 |
| 회신 | 리뷰를 마치면 Orca 메시지로 개발 세션(`orca_session_id:7b8a885a-6fb1-440e-907e-582cd7aada70`)에 종합 판정·지적 수·문서 경로를 회신한다(2026-11-29 Human 「리뷰 세션에게 직접 연락… 결과도 직접 받아서 처리」) |

## 1. 무엇을 보나

1. **골든의 보호력(EV-137):** `tc_015_golden.rs`·`tc_015_golden_tap.rs`가 MS-013 §7 단계 0 골든 항목(`Plan` 산식, 출력 ID·sync/barrier 순서, 부분 쓰기 tap prefix, 시작 실패 정리, 파일 내구성)을 실제로 고정하는가. 단계 1·2 리팩토링이 동작을 바꿔도 통과해 버리는 빈틈이 있는가.
2. **tap 결함 수정(`2017ae3`, EV-138):** `settle`의 `done` 반환·`tap.offer(&refs[..done])`이 맞는가. f13 시험이 결함을 재현·고정하는가. 다른 실패 경로(sync 실패·`finish` 실패·panic)에서 tap prefix가 파일과 어긋나지 않는가.
3. **spike 판정의 타당성(EV-139~141):**
   - S2 observer 원형(`routing/observer.rs`·`routing/mod.rs`·`completion/mod.rs` 변경, `spike_048_observer.rs`)이 §5.1 경우표 ①~⑤·보유 턴 0·복사 예산·K12를 근거 있게 판정하는가. 시험이 판정 문장을 실제로 단언하는가.
   - S3·S4는 **독립 모델**(`spike_048_switch.rs`·`spike_048_shutdown.rs`)이다. 모델이 §5.6 명령 결과표·§5.9 판정표를 충실히 옮겼는가. 모델이 설계와 다르게 단순화해 판정을 쉽게 통과시킨 곳이 있는가. 돌연변이 검출 주장이 맞는가.
   - EV 문장이 시험·측정 결과보다 강하게 말한 곳이 있는가(과장·누락된 한계).
4. **측정의 타당성(EV-142·143):**
   - H6: `examples/h6.rs`와 env-gated facade observer(`logger/host.rs`·`budget.rs` spike 변경)가 §8.2 H6 프로필을 지켰는가. 무손실 판정식, P 탐색, 포화 3회 교대, 대용 수신(crc32)의 한계 기술이 충분한가. go 권고가 근거에 비해 강한가.
   - legacy tap 기준선(`tap_baseline.rs`): 구독자 루프·수신 창 64·Gap/중복 계수가 공통 관측점 ①~④를 맞게 재는가. 병목이 client 하네스에 있을 가능성의 기술이 충분한가(K14).
   - K11 깨우기(`spike_048_wake.rs`, run `46230900034`): 측정 방식과 「이벤트 깨우기 필요」 판정이 타당한가.
5. **F1 결정 기록:** TASK-048 Human 확인 사항·TASK-049·MS-013 §8.1의 예외 문구가 2026-11-29 승인 조건(GPT 세션 교차 검토 포함, EV-139)을 정확히 옮겼고, 회귀 보호를 약화하지 않는가.
6. **S6 재산정:** MS-013 §7·§7.1·§9.1(K11·K12·K14)과 TASK-049~053의 인일·근거가 EV-139~143 결과와 맞는가. 빠진 후속 작업(spike에서 넘긴 항목)이 있는가.
7. **G0 기록(EV-143):** Human 지시 「S6까지 진행하면…」을 G0 go로 기록한 것은 개발 세션의 해석이다. 기록 방식이 승인 범위를 넘지 않는지 확인한다(판단은 Human, 의견으로 적기).

## 2. 읽을 것

- TASK-048, MS-013 §5.1·§5.4·§5.6·§5.9·§7·§7.1·§8.2·§9.1, ADR-017·019.
- [verification_evidence.md](../verification_evidence.md) EV-137~143.
- main 코드: `crates/dot-logger/tests/tc_015_golden.rs`, `crates/dot-logger-client/tests/tc_015_golden_tap.rs`, `crates/dot-logger/src/logger/host.rs`(`settle`·`write_batch`), `crates/dot-logger-client/tests/facade_remote.rs`(f13).
- spike(`git diff aee1c01 bfa5fa1`): `crates/dot-logger/src/routing/{observer.rs,mod.rs,types.rs}`, `crates/dot-logger/src/completion/mod.rs`, `crates/dot-logger/src/logger/{host.rs,budget.rs}`, `crates/dot-logger/tests/spike_048_{observer,switch,shutdown,wake}.rs`, `crates/dot-logger/examples/h6.rs`, `crates/dot-logger-client/examples/tap_baseline.rs`. 나머지 파일은 `Route` 리터럴에 `observe: None`만 넣은 기계적 변경이다.

## 3. 범위 밖

- spike 코드의 제품 품질(병합하지 않음). 단, spike 결함이 **판정을 무효로 만들면** 지적한다.
- MS-013 승인 결정(§2.2~2.4·§9.2)의 재결정 — 의견은 「승인 재검토 의견」으로 분리(지적 수에 넣지 않음).
- 장시간 재측정. 시험 재실행은 짧게만 한다(아래).

## 4. 참고 명령

```sh
git log --oneline 472c5fc..main
git diff aee1c01 bfa5fa1 --stat
git diff aee1c01 bfa5fa1 -- crates/dot-logger/src/routing crates/dot-logger/src/completion crates/dot-logger/src/logger
# 재실행이 필요하면 별도 worktree에서, 각 1분 이내:
#   cargo test -p dot-logger --test spike_048_observer --test spike_048_switch --test spike_048_shutdown
#   cargo test -p dot-logger --features spike-probe --test spike_048_observer
```

빌드·시험은 `CARGO_TARGET_DIR=/data/build/target`(기본값)으로 한다. 측정 하네스(`h6`·`tap_baseline`)는 다시 돌리지 않아도 된다. 돌린다면 tmpfs(`/dev/shm`)에서 10 s 이하로만 한다.
