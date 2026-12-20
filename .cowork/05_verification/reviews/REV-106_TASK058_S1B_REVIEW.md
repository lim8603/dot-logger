# REV-106 — TASK-058 S1b 창만 덮어쓰는 설정(`NetworkOutput::window`) 독립 리뷰

| 항목 | 내용 |
|---|---|
| 일자 / 리뷰어 | 2026-12-20 / Antigravity (독립 리뷰 전용 세션 `abfe6932`, `orca_session_id:abfe6932-9c4d-46bb-9999-dc759c530188`) |
| 대상 | [요청서](REV-106_REQUEST.md), 브랜치 `task-058`의 `3fe0f16..1da9572` (`6b71a1f`·`1da9572`), [TASK-058](../../04_implementation/tasks/TASK-058.md) S1b, 제품 [output.rs](../../../crates/dot-logger/src/logger/output.rs)·[mod.rs](../../../crates/dot-logger/src/logger/mod.rs)·[config_file.rs](../../../crates/dot-logger/src/logger/config_file.rs), 시험 [tc_015_network_output.rs](../../../crates/dot-logger/tests/tc_015_network_output.rs)·[tc_015_config_file.rs](../../../crates/dot-logger/tests/tc_015_config_file.rs)·[tc_015_network.rs](../../../crates/dot-logger-client/tests/tc_015_network.rs), 공개 표면 [logger.txt](../../../tests/api-surface/logger.txt), 문서(API §25.2·옵션 파일 키 표·CHANGELOG·README·client README) |
| 종합 판정 | 최초 **Conditional** (P1 0건, P2 0건, P3 2건). 1차 재확인 **Pass** — 신규·잔여 P1 0건, P2 0건, P3 0건 (§5) |
| 상태 | **Closed** (2026-12-20) — RV-427~428 조치 확인(1차 재확인 Pass, `8fe0059`·`cad8d85`), 브랜치 CI `50564859169`(`d03ac85`) 19/19로 위임 수락 |

## 1. 요약정리

`NetworkOutput::window(records, bytes)`와 옵션 파일 `window = { records, bytes }` 구현은 전반적으로 깔끔하고 정확하다. [logger/mod.rs:1325-1334](../../../crates/dot-logger/src/logger/mod.rs#L1325-L1334)가 파생 기본 또는 명시적 `limits` 확정 직후, 예약 계산(`reservation`·`marker_frames_fit`·`ledger_bytes`·`marker_bytes`) 및 복사 ring 기본(`logger/mod.rs:1376-1377`)보다 앞에서 `subscription_records`·`subscription_bytes` 두 필드만 덮어쓰므로 예약·hub 구독 판정·복사 ring 기본이 모두 일관되게 바뀐 창을 따른다. AI 설계 결정 3건(형제 메서드 `ring(records, bytes)` 모양 준수, legacy tap 미적용, `limits`와 병용 시 호출 순서 무관 `window` 우선 및 `StartError::InvalidBudget` 통일), 공개 표면(`logger.txt` `fn window` 1줄 추가, facade 이름 53/60 유지), API §25.2·옵션 파일 키 표·CHANGELOG·README·rustdoc 정렬도 모두 타당하다.

다만 Pass를 막는 **P3 2건**이 확인되었다:
- **RV-427 (P3):** [output.rs:342-352](../../../crates/dot-logger/src/logger/output.rs#L342-L352)의 수동 `fmt::Debug for NetworkOutput`(및 이를 그대로 출력하는 `LoggerConfig`의 `Debug`, [config.rs:101-125](../../../crates/dot-logger/src/logger/config.rs#L101-L125))이 비밀 없는 모든 설정 필드를 나열하면서 새로 추가된 `window` 필드만 누락했다.
- **RV-428 (P3):** [tc_015_network.rs:716-739](../../../crates/dot-logger-client/tests/tc_015_network.rs#L716-L739) `a_smaller_window_is_what_the_server_admits`가 `.window(16, 16 * RECORD)`에 `17 × RECORD`만 거절 검증해 칸 수(`17 > 16`)와 바이트(`17 × 64 KiB > 16 × 64 KiB`)가 동시에 초과된다. 구현이 `subscription_bytes` 덮어쓰기를 빠뜨렸더라도 시험이 통과하므로, 바이트 한도만 단독 초과하는 거절을 분리 검증할 필요가 있다.

| 확인 항목(요청서 §2) | 독립 결과 |
|---|---|
| ① 의미·예약·ring·hub 전파 | `logger/mod.rs:1325-1334`가 `reservation()`·`marker_frames_fit()`·`ledger_bytes()`·`marker_bytes()` 및 `RingSpec`(`1376-1377`)보다 앞서 두 필드만 덮어씀. hub 구독 검증(`hub.rs:759-766`)도 변경된 `limits`를 사용. 이상 없음. |
| ② 검증·상한·`ring` 보존 | `records == 0 \|\| bytes < limits.record_bytes` → `StartError::InvalidBudget`. 과대 값(`usize::MAX`)은 `limits.reservation()`의 `checked_mul`에서 `StartError::Remote(RemoteError::Limit)`으로 안전하게 거절(패닉·래핑 없음). 명시적 `ring`은 `budget.rs:786`에서 `max_payload` 이상 검증 유지. 이상 없음. |
| ③ 옵션 파일(`window`) | `NETWORK_KEYS` 순서(`limits` → `window` → `ring`), `Fields::read(..., &["records", "bytes"], false)`(누락 `MissingKey`·타입 `Type`·미지 키 `UnknownKey`·음수/범위 `InvalidValue`), `into_output` 적용 순서 정상. 단 `NetworkOutput` `Debug`에 `window` 필드 누락(**RV-427**). |
| ④ 시험 | 3개 신규 시험 모두 통과. 다만 `tc_015_network.rs` `a_smaller_window_is_what_the_server_admits`가 `subscription_bytes` 덮어쓰기를 독립 검증하지 못함(**RV-428**). |
| ⑤ 공개 표면·rustdoc | `tests/api-surface/logger.txt` `fn window` 1줄 추가 외 변화 0, facade 53/60 Pass, `RUSTDOCFLAGS="-D warnings"` 문서 빌드 통과, rustdoc 문구 정확. |
| ⑥ 문서(API·CHANGELOG·README) | API §25.2 S1 행·옵션 파일 키 표, CHANGELOG Added/Changed, README, client README 모두 코드와 일치. 이상 없음. |

## 2. 파일 변경표

| 구분 | 파일 | 내용 |
|---|---|---|
| 생성 | 이 리뷰 문서 | REV-106 독립 판정 및 검증 근거 |
| 수정 | [project_state.md](../../06_evolution/project_state.md) | 미처리 리뷰 및 코드리뷰 현황에 REV-106 Open 등록(세션 `abfe6932`) |
| 검토 | [output.rs](../../../crates/dot-logger/src/logger/output.rs), [mod.rs](../../../crates/dot-logger/src/logger/mod.rs), [config_file.rs](../../../crates/dot-logger/src/logger/config_file.rs) | `NetworkOutput::window(records, bytes)`, 한도 덮어쓰기 및 검증, TOML `window = { records, bytes }` 파싱 |
| 검토 | [tc_015_network_output.rs](../../../crates/dot-logger/tests/tc_015_network_output.rs), [tc_015_config_file.rs](../../../crates/dot-logger/tests/tc_015_config_file.rs), [tc_015_network.rs](../../../crates/dot-logger-client/tests/tc_015_network.rs) | 예약·호출 순서·`ring` 유지·검증·TOML 키·실제 구독 거절 시험 |
| 검토 | [logger.txt](../../../tests/api-surface/logger.txt), [interface_contract.md](../../03_design_artifacts/interface_contract.md), [TASK-058.md](../../04_implementation/tasks/TASK-058.md), [CHANGELOG.md](../../../CHANGELOG.md), [README.md](../../../README.md), [crates/dot-logger-client/README.md](../../../crates/dot-logger-client/README.md) | 공개 표면 스냅샷 및 계약·릴리즈 노트·안내 갱신 |

## 3. 클래스(타입) 변경표

| 타입 | 파일 | 역할 및 변경 내용 |
|---|---|---|
| `NetworkOutput` (`pub struct`) | [output.rs](../../../crates/dot-logger/src/logger/output.rs#L251-L295) | 비공개 필드 `window: Option<(usize, usize)>` 및 공개 빌더 메서드 `pub fn window(self, records: usize, bytes: usize) -> Self` 추가 (`tests/api-surface/logger.txt` 1줄 추가, facade 이름 수 53 유지) |
| `network::Spec` (내부) | [config_file.rs](../../../crates/dot-logger/src/logger/config_file.rs#L932-L1156) | `window: Option<(usize, usize)>` 필드 추가 및 `into_output()`에서 `NetworkOutput::window` 호출 |

## 4. 리뷰 포인트

| ID | 중요도 | 위치·계약 | 문제 | 처리 제안 | 처리담당 판정 | 상태 |
|---|---|---|---|---|---|---|
| RV-427 | P3 | [output.rs](../../../crates/dot-logger/src/logger/output.rs#L342-L352), [config.rs](../../../crates/dot-logger/src/logger/config.rs#L101-L125) | `fmt::Debug for NetworkOutput`이 비밀 없는 모든 설정 필드(`limits`, `ring`, `copy_bytes_per_turn`, `enabled`, `loss_file`)를 출력하면서 새 필드 `window`를 누락해 `NetworkOutput` 및 `LoggerConfig`의 `Debug` 출력에서 `window` 설정이 보이지 않음 | `output.rs:346`의 `limits`와 `ring` 사이에 `.field("window", &self.window)`를 추가한다 | 수용 — 조치 확인 (§5) | Resolved |
| RV-428 | P3 | [tc_015_network.rs](../../../crates/dot-logger-client/tests/tc_015_network.rs#L716-L739) | `a_smaller_window_is_what_the_server_admits`가 `.window(16, 16 * RECORD)`에 `17 × RECORD`만 거절 검증해 칸 수(`17 > 16`)와 바이트(`17 × RECORD > 16 × RECORD`)를 동시에 넘므로, 구현이 `subscription_bytes` 덮어쓰기를 빠뜨려도 시험이 그대로 통과함 | 칸 수 한도는 지키면서 바이트 한도만 초과하는 거절을 독립 검증한다(예: `.window(32, 16 * RECORD)`에서 `17 × RECORD`는 바이트 초과로 `InvalidInput`·`16 × RECORD`는 허용, 또는 작은 레코드로 `records > 16` 칸 수 거절을 별도 확인) | 수용 — 조치 확인 (§5) | Resolved |

### RV-427 — `fmt::Debug for NetworkOutput`의 `window` 필드 누락

**[리뷰어]** [output.rs:342-352](../../../crates/dot-logger/src/logger/output.rs#L342-L352)는 자격 증명을 담은 `server`만 제외하고 나머지 비공개 설정 필드를 모두 나열한다:
```rust
f.debug_struct("NetworkOutput")
    .field("limits", &self.limits)
    .field("ring", &self.ring)
    .field("copy_bytes_per_turn", &self.copy_bytes_per_turn)
    .field("enabled", &self.enabled)
    .field("loss_file", &self.loss_file)
    .finish_non_exhaustive()
```
`LoggerConfig`의 `Debug`([config.rs:101-125](../../../crates/dot-logger/src/logger/config.rs#L101-L125))도 이 구현에 위임하므로, `window`를 설정한 `NetworkOutput`·`LoggerConfig`를 진단 출력할 때 `window`가 아예 표시되지 않는다. `.field("window", &self.window)`를 `limits`와 `ring` 사이에 추가한다.

**[처리담당]** 수용(`8fe0059`). `NetworkOutput`의 `Debug`에 `window`를 넣었다(`LoggerConfig` `Debug`도 이를 통해 보인다). `a_window_replaces_only_the_subscription_window`에 `Debug` 출력 단언을 넣었고, 수정 전 그 단언이 실패하는 것을 확인했다(`NetworkOutput { limits: None, ring: None, .. }`).

### RV-428 — `tc_015_network.rs` `a_smaller_window_is_what_the_server_admits`의 바이트 한도 독립 검증 누락

**[리뷰어]** [tc_015_network.rs:716-739](../../../crates/dot-logger-client/tests/tc_015_network.rs#L716-L739)는 `.window(16, 16 * RECORD)` 서버에 `Subscriber::connect_mode(&logger, &budget, RECORD, 17, EpochMarkers::Off)`를 보내 `InvalidInput`을 확인하고 `16`으로 성공을 확인한다. 그러나 `17 × RECORD`는 `records > 16`과 `bytes > 16 * RECORD`를 **동시에** 초과하므로, 만약 `logger/mod.rs:1332`의 `limits.subscription_bytes = bytes;`가 빠져 기본 8 MiB가 그대로 남아 있었더라도 이 시험은 동일하게 통과한다.

칸 수와 바이트 한도를 분리해 검증한다 — 예컨대 `.window(16, 16 * RECORD)`에서 `records` 거절(`17 × 256 B`, 바이트는 `4,352 B ≤ 1 MiB`이지만 `17 > 16`)과 별도 바이트 거절(예: `.window(32, 16 * RECORD)`에서 `17 × RECORD`는 `17 ≤ 32`이지만 `17 × 64 KiB > 16 × 64 KiB`로 `InvalidInput`, `16 × RECORD`는 허용)을 함께 두면 두 필드 덮어쓰기가 모두 독립적으로 고정된다.

**[처리담당]** 수용(`8fe0059`). 시험을 `window(16, 8 × 64 KiB)`로 바꿔 ① 17칸 × 1 KiB(칸 수만 넘음) ② 16칸 × 64 KiB(바이트만 넘음)를 따로 거절 단언하고 8칸 × 64 KiB 구독을 확인한다. 돌연변이: `subscription_bytes` 덮어쓰기 줄을 빼면 ②가, `subscription_records` 줄을 빼면 ①이 실패(각각 확인).

### 후속 의견 (Pass를 막지 않음)

- **AI 설계 결정 3건(요청서 §1):** 형제 메서드 `ring(records, bytes)`와 맞춘 모양, legacy tap 미적용(`remote_with` 존재 및 `network_output`과 배타), `limits`와 병용 시 호출 순서 무관 `window` 우선 및 `StartError::InvalidBudget` 통일 — 모두 일관되고 합리적이다.
- **옵션 파일 시험([tc_015_config_file.rs](../../../crates/dot-logger/tests/tc_015_config_file.rs)):** `limits` 없이 기본 파생 위 `window` 단독 지정과 `window = { records = 32, bytes = 2048, extra = 1 }` (`Kind::UnknownKey`) 1줄씩 보태면 TOML 경로 커버리지가 더 촘촘해진다.
- **실행 시험 확장(요청서 §2.4):** `window` + 명시적 `ring` 조합 및 `EpochMarkers::Required` 구독 실행은 현재 예약(`tc_015_network_output.rs`)·정적 코드 경로(`logger/mod.rs:1336-1377`)로 확인되었으며, 필요 시 실행 시험을 보강할 수 있다.

**[처리담당] 후속 의견:** 옵션 파일 시험에 `limits` 없이 파생 기본 위 `window`(더 작은 예약)와 모르는 키(`UnknownKey`)를 넣었다. `window` + `ring`·marker 구독 실행 시험은 이번에 넣지 않았다 — 예약 시험과 코드 경로(덮어쓰기가 ring 기본·marker 예약보다 앞)로 덮인다고 본다. 검사(개발 세션): fmt, Clippy 3종, `cargo doc --workspace --all-features --no-deps`(`-D warnings`), 공개 표면 Pass, 워크스페이스 두 Rust 각 1074 Pass·5 ignored.

### 독립 실행 및 검증 경계

- **정적·빌드·시험 확인(실행함, Linux Rust 1.96.0 `--locked`):**
  - `git diff --check 3fe0f16..task-058` → 경고 0 통과.
  - `cargo +1.96.0 fmt --check` → 통과.
  - `cargo +1.96.0 clippy --workspace --all-targets --all-features --locked -- -D warnings` → 경고 0 통과.
  - `RUSTDOCFLAGS="-D warnings" cargo +1.96.0 doc --workspace --all-features --no-deps --locked` → 통과.
  - `python3 scripts/check-integration-surface.py` → `facade named items: 53 (limit 60)`, `NFR-008 integration guard: Pass`.
  - `cargo +1.96.0 test -p dot-logger --all-features --locked --test tc_015_network_output --test tc_015_config_file --test tc_015_config` → 75/75 Pass (15 + 30 + 30).
  - `cargo +1.96.0 test -p dot-logger-client --all-features --locked --test tc_015_network` → 16/16 Pass.
- **미실행 검증:**
  - `cargo test --workspace --all-features` 전체 실행, Rust 1.85.0(MSRV) 빌드·회귀, `/data/db` 실행, Windows·macOS 컴파일/브랜치 CI.

## 5. 1차 재확인 (2026-12-20, `1614fbe..cad8d854`)

- **판정:** **Pass** — 신규·잔여 P1 0건, P2 0건, P3 0건.
- **검토 대상:** 조치 커밋 `8fe0059`, 처리담당 답변 커밋 `cad8d854` (브랜치 `task-058`).

| ID | 조치 확인 | 판정 |
|---|---|---|
| RV-427 | [output.rs](../../../crates/dot-logger/src/logger/output.rs#L347) `fmt::Debug for NetworkOutput`에 `.field("window", &self.window)` 추가 및 [tc_015_network_output.rs](../../../crates/dot-logger/tests/tc_015_network_output.rs#L383-L388) `Debug` 출력 단언 추가 확인. | Resolved |
| RV-428 | [tc_015_network.rs](../../../crates/dot-logger-client/tests/tc_015_network.rs#L727-L750) `.window(16, 8 * RECORD)`로 변경해 ① `(1024, 17)`(칸 수만 초과) ② `(RECORD, 16)`(바이트만 초과) 각각 `InvalidInput` 분리 검증 및 `(RECORD, 8)` 허용 확인. | Resolved |
| 후속 의견 | [tc_015_config_file.rs](../../../crates/dot-logger/tests/tc_015_config_file.rs#L590-L610) `limits` 없는 파생 기본 위 `window` 예약 감소 및 알 수 없는 키 `Kind::UnknownKey` 검증 반영 확인. | 확인(Pass) |

- **1차 재확인 독립 실행(Linux Rust 1.96.0, `--locked`):**
  - `git diff --check 3fe0f16..task-058` → 경고 0 통과.
  - `cargo +1.96.0 fmt --check` → 통과.
  - `cargo +1.96.0 clippy --workspace --all-targets --all-features --locked -- -D warnings` → 경고 0 통과.
  - `RUSTDOCFLAGS="-D warnings" cargo +1.96.0 doc --workspace --all-features --no-deps --locked` → 통과.
  - `cargo +1.96.0 test -p dot-logger --all-features --locked --test tc_015_config --test tc_015_config_file --test tc_015_network_output` → 75/75 Pass (30 + 30 + 15).
  - `cargo +1.96.0 test -p dot-logger-client --all-features --locked --test tc_015_network` → 16/16 Pass.
- **미실행 검증:**
  - `cargo test --workspace --all-features` 전체 실행, Rust 1.85.0(MSRV) 빌드·회귀, `/data/db` 실행, Windows·macOS 컴파일/브랜치 CI.
