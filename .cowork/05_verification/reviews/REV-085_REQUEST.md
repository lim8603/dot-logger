# REV-085 리뷰 요청 — TASK-049(MS-013 단계 1) core 복사 observer 단독 리뷰

| 항목 | 내용 |
|---|---|
| 요청 일자 / 요청자 | 2026-11-29 / lim8603(프로젝트 오너), 작성 AI 개발 세션 |
| 받는 쪽 | 독립 리뷰 전용 세션([세션 프로토콜 §1E](../../01_cowork_protocol/session_protocol.md)) — 제품 코드·시험·스크립트·CI 수정 금지(지적만) |
| 대상 | [TASK-049](../../04_implementation/tasks/TASK-049.md) S1~S4: 코드 `65ba8a1`(S2 내부 출력 모델)·`8dbe850`(S3·S4 observer), 계약 [API §25.1](../../03_design_artifacts/interface_contract.md), 근거 [EV-144](../verification_evidence.md#ev-144), CHANGELOG Unreleased, MS-013 §6 core 행 |
| 기준 | `git diff 1091484..8dbe850 -- crates CHANGELOG.md`(제품·시험), 문서는 이 요청서를 넣은 main 커밋. MS-013 §7은 단계 1을 **단독 리뷰**로 정했다 |
| 결과물 | 이 폴더에 `REV-085_TASK049_STAGE1_REVIEW.md`(초기 상태 `Open`), 지적 번호는 `RV-280`부터. 형식은 [REV-084](REV-084_TASK048_STAGE0_REVIEW.md)와 같게 |
| 상태 동기화 | 리뷰 세션이 [project_state.md](../../06_evolution/project_state.md)의 미처리 리뷰·코드리뷰 현황에 REV-085를 등록한다 |
| 회신 | Orca 메시지로 개발 세션(`orca_session_id:7b8a885a-6fb1-440e-907e-582cd7aada70`)에 종합 판정·P1/P2/P3 수·문서 경로·커밋을 보낸다 |

## 1. 무엇을 보나

1. **링 정확성(`routing/observer.rs`):**
   - payload 먼저·항목 나중의 게시 순서와 reader의 읽기 순서가 두 SPSC 링 사이에서 happens-before를 보장하는가.
   - 제어 자리 5개 보존(`entries.slots() <= CONTROL_SLOTS`), payload 0 바이트 기록, `BufferTooSmall`의 비소비, `backlog()`의 의미가 맞는가.
   - `ring_full`·`copy_budget_dropped`·`switched_off`의 판정 순서와 L1 보존식(건수·바이트)이 모든 경로에서 성립하는가.
2. **분배·완료 일관성:**
   - dispatcher의 `observed`(revision bank 또는 초기 route)와 completion `Reservation::commit`의 observer-only 판정이 같은 기록에 대해 항상 같은가. 어긋나면 `NoRoute`를 빠뜨리거나 잘못 센다.
   - 이벤트 자리 예약(`needed`), `Unrouted` 생략, `take_shared` 뒤 복사 위치가 맞는가.
   - `selected_count == 0`이고 observer가 꺼진(`switched_off`) 기록도 ④로 종결되는 것이 MS-013 §5.1 경우표와 맞는가.
3. **시작 검증:**
   - Router·Registry·설정 갱신 `State`가 같은 `RoutingConfig` 규칙(observe ID, 파일 0 허용 조건, 링·예산 하한)을 쓰는가.
   - `Registry::matches`의 observe 대조, 설정 patch의 observe 검증·`changed_routes`·`information_loss`가 맞는가.
   - observer는 있는데 observe하는 route가 하나도 없는 구성의 의미를 확인한다(허용함).
4. **예산:**
   - `reservation_bytes`가 실제 할당을 빠짐없이 세는가(rtrb 내부 할당, `Box<Observer>`, `Arc<Stats>`).
   - external 장부 예약의 수명(Router drop에서 해제)과 실패 시 `available` 값이 맞는가.
   - `Resource::External` 추가의 영향(exhaustive match)을 확인한다.
5. **F1 골든 갱신(EV-144):** 2026-11-29 승인 조건(1회, 바이트 필드만, 고정값, 크기 차이 × 수량 근거, macOS arm64 포함 두 Rust)을 지켰는가. 크기 표와 6개 구성의 산식 설명이 맞는가.
6. **시험의 검출력:**
   - `tc_015_observer.rs` 10개와 `routing/observer_tests.rs`가 §25.1 계약 문장을 직접 단언하는가.
   - 격리 시험이 공허하지 않은가(링 쪽 차이 단언·RT `Capacity` 도달 단언).
   - 보유 턴 계측이 시험 빌드에만 있고 제품 크기·`Plan`에 영향이 없는가.
7. **S2:** `logger/output.rs`가 공개 변경 없이 기존 동작을 유지하는가. `Missing::FileOutput` 판정과 `outputs(&[usize])` index가 그대로인가.
8. **RT 경로 불변·breaking 범위:**
   - `Writer`·`Producer`·capture 경로 diff가 없는가.
   - CHANGELOG의 breaking 기술이 실제 변경(필드 2개·변형 1개, `QueryBudget: Clone`·`Debug` 추가)과 맞는가.

## 2. 읽을 것

- TASK-049, MS-013 §5.1·§5.4(L1)·§5.10·§6·§7 단계 1·§8.1, ADR-017, API §25.1, EV-144, REV-084(F1 조건·spike에서 넘긴 항목).
- 코드: `crates/dot-logger/src/routing/{observer.rs,mod.rs,types.rs,observer_tests.rs}`, `crates/dot-logger/src/completion/mod.rs`, `crates/dot-logger/src/control/config_update.rs`, `crates/dot-logger/src/query/mod.rs`, `crates/dot-logger/src/config.rs`, `crates/dot-logger/src/logger/{output.rs,mod.rs,budget.rs}`, `crates/dot-logger/tests/{tc_015_observer.rs,tc_015_golden.rs}`. 나머지 파일은 리터럴에 `observe: None`·`observer: None`만 넣은 기계적 변경이다.

## 3. 범위 밖

- 단계 2 이후(facade 네트워크 출력·hub·종료·스위치 API).
- MS-013 승인 결정의 재결정. 의견은 「승인 재검토 의견」으로 분리한다(지적 수에 넣지 않음).
- 장시간 측정.

## 4. 참고 명령

```sh
git diff 1091484..8dbe850 --stat -- crates CHANGELOG.md
git diff 1091484..8dbe850 -- crates/dot-logger/src/routing crates/dot-logger/src/completion crates/dot-logger/src/control crates/dot-logger/src/logger/output.rs
cargo test -p dot-logger --test tc_015_observer
cargo test -p dot-logger --lib observer_tests
cargo test -p dot-logger --all-features --test tc_015_golden
```

작업 트리는 개발 세션과 공유한다. **브랜치 전환·checkout 금지**다. 필요하면 `git worktree add <scratch> 8dbe850`로 따로 연다. 빌드는 `CARGO_TARGET_DIR=/data/build/target`(기본값).
