# REV-126 — TASK-062 S4(조회·재생 묶어 읽기 및 네트워크 HTTP/2 프레임 정렬) 독립 리뷰

| 항목 | 내용 |
|---|---|
| 일자 / 리뷰어 | 2026-12-25 / Gemini Neon (High) (독립 리뷰 전용 세션 `21e2bf2a`, `orca_session_id:21e2bf2a-1a78-4bfc-9e56-7d74aa6dcc29`) |
| 요청 | 개발 세션 `88b616f2`의 REV-126 요청(지적 번호 `RV-536`부터) |
| 대상 | 작업 트리 `/data/build/s3`, 브랜치 `feature/task-062-s4`, 최초 `git diff 361dbbe5..f985a7ed` 및 1차 재확인 `git diff c8a1914a..a8e551b9` (`3477ea66` 제품·시험 수정, `4eb0a5bc` `logger/tests.rs` `log_frames`, `a8e551b9` 문서·재측정 원자료) |
| 종합 판정 | 최초 Conditional (P1 0, P2 3, P3 2) → **1차 재확인 Pass** (`c8a1914a..a8e551b9`, 잔여 0 · 신규 0) |
| 상태 | **Closed** (2026-12-25, 1차 재확인 Pass. 브랜치 CI·Human 머지 승인 시 Closed). 브랜치 CI 19/19, 2026-12-26 Human 머지 확인 |

## 1. 요약정리

**핵심 구현의 안전성·형식 불변성·예약 메모리 상한은 잘 지켰으나, 조회 읽기 한도(`read_bytes`/`ReadPermit`) 계약 일관성·`Blob` 선읽기 누락·공개 문구 수치 혼입의 3건(P2)을 고쳐야 머지할 수 있다(P1 0, P2 3, P3 2).**

- **불변식·안전성 확인(통과):** RT 경로 변경 없음, `unsafe` 없음, 파일 형식·프로토콜·저장 보장 불변, `QueryConfig::reservation`·`RemoteLimits::reservation`·`send_share` 계산식 불변. `CopyData`는 `std::mem::take(&mut self.data)`로 인코더 블록 참조를 마지막 조각 복사 직후 확실히 해제해 `3M + 4J + 15 + 1024 <= 5M - 1009 < 5M + 20` 상한 안에 머물며, 백로그가 없을 때 기다리지 않고 즉시 송신하고 모든 DATA 뒤에 `trailers`/오류/`None` 순서를 지킨다. MSRV `1.85.0`·`1.96.0` `clippy`/`fmt`/`rustdoc` 및 관련 단위·통합 시험이 모두 통과했다.
- **수정이 필요한 핵심 문제(P2 3건):**
  1. **`RV-536` (`read_bytes`/`ReadPermit` 읽기 한도 계약):** `page_limit`은 현재 레코드 1건의 `payload_len`만 차감하지만, `window.rs`는 `order[at + 1..]`의 미반환 미래 레코드와 그 사이 바이트까지 최대 64 KiB를 선읽기한다. `read_bytes`나 `ReadPermit`이 소량만 남았거나 1건/1페이지만 읽고 중단·만료·취소해도 실제 `reader`에서 예산을 크게 넘어 읽으며(`tc_006_replay.rs:479`의 `+3 B` 케이스, S4 `p12c12` `1ms` 8배), 새로 추가된 `QueryConfig::read_bytes` 주석(*"not what lies between them"*)도 미반환 선읽기 실태와 어긋난다.
  2. **`RV-537` (`Blob` 레코드 선읽기 결함):** `window.rs::choose`가 `self.order`에서 `Payload::Blob` 대상(`payload_len > inline_bytes`)을 거르지 않아, `windows.read`가 절대 서빙하지 않을 Blob 바이트까지 창에 포함해 읽고 `expected`를 부풀려 `self.ahead`를 불필요하게 축소한다.
  3. **`RV-538` (공개 문구 수치 혼입 및 유리한 조건 누락):** `CHANGELOG.md [Unreleased]`의 `"10 to 16%"` 중 `16%`는 `send_share`를 어겨 폐기한 S3 시제품(`frame-cut.patch`) 값이며 S4 제품 실측(`4k-w128-full`)은 `+9.7%`(약 10%)뿐이다. 또한 `"full scan of 256 B records takes 2 to 9 times less time"`은 `open` 제외(포함 시 1.4~3.4배)·메모리 디스크 기준(SSD cold cache S3 시제품 1.7~3.7배, S4 미재측정)·1 ms 좁은 조회(1.13배) 조건이 빠져 효과를 과장해 읽힐 수 있다.
- **추가 질문 3건 요약(§6 상세):**
  1. **측정 공정성:** 조작·불공정 비교는 없으나(전후 번갈아 실행, `SUM=1` 본문 해시 일치), S4 조회 9배는 **메모리 디스크 + 이미 열린 스냅샷 + 단일 파일 순차**라는 시스템 호출 절감 극대화 조건에서 나왔고 S4에서 SSD cold cache와 16파일(`p32o16`)을 재측정하지 않았다.
  2. **`256 B 80,000건/s` 각 12회 유실(`net-gap.jsonl`):** 발생 빈도는 전 5/12회 vs 후 4/12회(앞 3회 합산 6/15 vs 6/15)로 차이가 없고 서버 CPU는 -14.3% 줄었다. 후의 170건은 단일 실행의 ~3.7 ms 멈춤 이상치로, 원래부터 기본 창 128건(1.6 ms)이 80k/s에 빡빡한 경계선이다. 다만 `CopyData::fill`의 단건 16 KiB `reserve_exact` 과할당(`RV-540`)은 저부하 allocator churn 요인이 될 수 있어 점검 가치가 있다.
  3. **S3 후보 ②(묶음마다 `write` 1회) 폐기 근거:** `one-write.patch`는 의도대로 `write` 3,291 → 854/s, `lseek` 1,714 → 46/s로 줄였고, 이론 절감(기록당 0.0195회 × ~400 ns ≈ 8 ns, 파일 스레드 451 ns 대비 ~1.8%)이 실측(+1.3~2.0%)과 일치한다. 출력당 +64 KiB 예약 증가와 `Sink` 복잡도 대비 실익이 작아 폐기 판단이 타당하다.

### 검증 경계 (확인한 것 vs 확인하지 않은 것)

- **직접 실행 확인 (`flock /tmp/dot-logger-measure.lock` + 별도 `CARGO_TARGET_DIR=/tmp/dot-logger-rev126-target`, 실행 후 임시 타겟 삭제):**
  - `cargo +1.96.0 fmt --check` — Pass
  - `cargo +1.96.0 clippy --workspace --all-targets --all-features -- -D warnings` — Pass
  - `cargo +1.96.0 clippy -p dot-logger --all-targets --no-default-features -- -D warnings` — Pass
  - `cargo +1.96.0 test -p dot-logger --all-features --lib` 대상 시험: `query::window` (5/5), `a_backlog_leaves_in_whole_http2_frames` (1/1), `a_body_with_a_backlog_yields_every_few_pieces` (1/1), `the_encoder_path_stays_within_each_subscriptions_send_share` (1/1), `adapters::remote::server::admission_tests` (4/4) — 모두 Pass
  - 통합 시험(`1.96.0 --all-features`): `tc_005_retention` (31/31), `tc_006_query` (13/13), `tc_006_replay` (16/16), `tc_007_remote` (3/3), `tc_015_network_output` (15/15), `tc_017_loss` (16/16) — 모두 Pass
  - `RUSTDOCFLAGS="-D warnings" cargo +1.96.0 doc -p dot-logger --all-features --no-deps` — Pass
  - MSRV `1.85.0`: `cargo +1.85.0 clippy -p dot-logger --all-targets --all-features -- -D warnings`, `query::window` (5/5), `a_backlog_leaves_in_whole_http2_frames` (1/1) — 모두 Pass
  - 정적 대조: `git diff 361dbbe5..f985a7ed`, `git diff 75acbc32..0e472530`(테스트·CHANGELOG만 변경, 제품 코드 동일), `read-window.patch`·`frame-cut.patch`·`one-write.patch` vs 제품 코드, `ReadPermit::authorize`(`storage/catalog.rs`), `storage/retention.rs`, `replay/mod.rs`, `interface_contract.md`, S0~S4 `perf_runs/` 원자료(`query.txt`, `net.jsonl`, `net.txt`, `net-gap.jsonl`, `net-gap.txt`, `net.py`, `q.rs`, `gen.rs`, `file.py`, `local-check.txt`) 전수 대조.
- **확인하지 않은 것(미실행):**
  - 전체 워크스페이스 테스트·기능 조합 매트릭스(`scripts/check-feature-matrix.py`)·`Miri`·외부 소비자(`tests/api-consumer`)·`net-heap` 실행
  - 성능 벤치(`q.rs`, `net.py`) 독립 재측정, SSD cold cache 재측정, 실제 네트워크·TLS·장시간 실행
  - Windows · macOS 빌드/시험 및 브랜치 CI

## 2. 파일 변경표

| 구분 | 파일 | 내용 |
|---|---|---|
| 생성 | 이 리뷰 문서 | REV-126 판정과 근거 (`project_state.md`는 별도 워크트리 리뷰 단일 커밋 요청에 따라 미수정, 머지 시점 동기화) |
| 검토(생성) | [crates/dot-logger/src/query/window.rs](../../../crates/dot-logger/src/query/window.rs) | 8슬롯×최대 64 KiB 적응형 선읽기 창(`Windows`) 및 단위 시험 5건 |
| 검토(수정) | [crates/dot-logger/src/query/mod.rs](../../../crates/dot-logger/src/query/mod.rs) | 스캔 버퍼를 `Snapshot.windows`로 이관(`!loss_only`), `page_limit` 인라인 읽기를 `windows.read`로 전환, `QueryConfig` 문서 갱신 |
| 검토(수정) | [crates/dot-logger/src/adapters/remote/server.rs](../../../crates/dot-logger/src/adapters/remote/server.rs) | `CopyData`에 `frame_bytes(max)` 단위 분할·병합(`fill`, `piece`, `data`, `last`) 추가 |
| 검토(수정) | [crates/dot-logger/src/adapters/remote/types.rs](../../../crates/dot-logger/src/adapters/remote/types.rs) | `send_share` 산식 주석 갱신(계산식 자체는 불변) |
| 검토(수정) | [crates/dot-logger/src/adapters/remote/ledger_tests.rs](../../../crates/dot-logger/src/adapters/remote/ledger_tests.rs), [marker_wire_tests.rs](../../../crates/dot-logger/src/adapters/remote/marker_wire_tests.rs) | `a_backlog_leaves_in_whole_http2_frames` 추가, `encoder_peak`·`send_share` 상한 시험을 `frame_bytes(max)` 기준으로 갱신 |
| 검토(수정/생성) | [CHANGELOG.md](../../../CHANGELOG.md), [TASK-062.md](../../04_implementation/tasks/TASK-062.md), [verification_evidence.md](../verification_evidence.md#ev-195), [project_state.md](../../06_evolution/project_state.md), `perf_runs/task062-s0~s4-2026-12-25/` | S0~S4 조사·시제품·측정 기록 및 `EV-195`·`[Unreleased]` 공개 문구 |

## 3. 클래스(타입) 변경표

| 구분 | 타입/함수 | 소속 파일 | 역할 및 변경 내용 |
|---|---|---|---|
| 생성(`struct`) | `Windows`, `Window` | `crates/dot-logger/src/query/window.rs` | 스캔 버퍼(최대 512 KiB)를 8개 LRU 창(각 최대 64 KiB)으로 나누어 `order[at..]`의 가까운 인라인 본문을 묶어 읽고, 조기 교체 비율에 따라 탐색 폭(`ahead`)을 조절 |
| 수정(`struct`) | `Snapshot<R>` | `crates/dot-logger/src/query/mod.rs` | `windows: Windows` 필드 추가; `build` 종료 시 `!loss_only`일 때 스캔 버퍼 이관; `page_limit`에서 `windows.read` 호출 |
| 수정(`struct`/`fn`) | `CopyData<B>`, `frame_bytes` | `crates/dot-logger/src/adapters/remote/server.rs` | `frame_bytes(max) = min(16 KiB, join_limit(max) + max / 2)` 도입; `data`/`piece`/`last`로 인코더 조각을 HTTP/2 프레임 크기에 맞춰 복사·전달하고 마지막 바이트 복사 시 `std::mem::take(&mut self.data)`로 인코더 블록 즉시 해제; `size_hint` 위임 제거 |

## 4. 리뷰 포인트

| ID | 중요도 | 위치·계약 | 문제 요약 | 처리 제안 | 처리담당 판정 | 상태 |
|---|---|---|---|---|---|---|
| RV-536 | P2 | [query/mod.rs:73-78](../../../crates/dot-logger/src/query/mod.rs#L73-L78), [837-851](../../../crates/dot-logger/src/query/mod.rs#L837-L851), [query/window.rs:64-116](../../../crates/dot-logger/src/query/window.rs#L64-L116), [interface_contract.md:483](../../03_design_artifacts/interface_contract.md#L483) | `charge`는 현재 레코드 1건의 `payload_len`만 차감하지만 `windows.read`는 미반환 미래 레코드와 사이 바이트까지 최대 64 KiB를 선읽기한다. 남은 `read_bytes`/`ReadPermit` 한도를 넘거나 조기 중단/취소/만료 시에도 물리 읽기가 발생하며, 새로 추가된 `QueryConfig::read_bytes` 주석도 실제 동작과 어긋난다 | `choose`의 선읽기 범위를 남은 `read_bytes`/`ReadPermit` 잔량 안쪽으로 제한(계약 유지)하거나, 논리적 반환 바이트만 제한하는 새 계약으로 삼을 경우 `QueryConfig::read_bytes`·`ReadPermit`·`interface_contract.md`에 미반환 선읽기(최대 64 KiB/창) 한계를 정확히 명시한다 | 수용(`3477ea66`) | Resolved |
| RV-537 | P2 | [query/window.rs:101-116](../../../crates/dot-logger/src/query/window.rs#L101-L116), [query/mod.rs:826-857](../../../crates/dot-logger/src/query/mod.rs#L826-L857) | `choose`가 `self.order`의 `Blob` 레코드(`payload_len > inline_bytes` 또는 페이지 한도 초과)를 건너뛰지 않아 `windows.read`가 서빙하지 않는 Blob 바이트까지 창에 읽어 들이고 `expected`를 부풀려 `self.ahead`를 불필요하게 줄인다 | `Windows`에 인라인 상한(`inline_bytes.min(page_bytes - size_of::<QueryRecord>())`)을 전달해 `choose`에서 Blob 레코드를 제외하고 회귀 시험을 추가한다 | 수용(`3477ea66`) | Resolved |
| RV-538 | P2 | [CHANGELOG.md:8-21](../../../CHANGELOG.md#L8-L21), [verification_evidence.md:3148-3154](../verification_evidence.md#ev-195), [s4/report.md](../perf_runs/task062-s4-2026-12-25/report.md) | `CHANGELOG.md`의 네트워크 기본 창 `"10 to 16%"`에 폐기된 S3 시제품(`frame-cut.patch`) 값(`16%`)이 섞였다(S4 제품 실측은 `+9.7%`). 조회 `"full scan of 256 B records takes 2 to 9 times less time"`도 `open` 제외(포함 시 1.4~3.4배)·메모리 디스크 기준(SSD cold cache S3 1.7~3.7배, S4 미재측정)·1 ms 좁은 조회(1.13배)·`k4`(4 KiB 1.9배) 구분이 빠져 오해 소지가 크다 | `CHANGELOG.md` 기본 창 수치를 `about 10%`로 맞추고, `CHANGELOG.md`·`EV-195`에 `open` 제외·메모리 디스크 기준·좁은 조회/SSD 차이를 명시한다. `S4 report.md`에 `replay` p99 증가(`1.3 → 4.5 µs`, 4 KiB `1.7 → 8.6 µs`)도 함께 적는다 | 수용(`3477ea66`, `a8e551b9`) | Resolved |
| RV-539 | P3 | [query/window.rs:13, 57-58, 115](../../../crates/dot-logger/src/query/window.rs#L13) | `choose`의 `hi - lo <= (count - 1) * BYTES_PER_READ` 식이 원래 읽어야 할 페이로드 크기 합까지 복사 오버헤드로 계산해 4 KiB 2건 연속이나 `payload_len > 8 KiB` 인라인 레코드를 전혀 묶지 못한다. 또한 `Window::default()`(`length = 0`)는 `w.length > 0` 검사 없이 `(source = 0, offset = 0, len = 0)`에 히트한다 | 추가 바이트 `(hi - lo).saturating_sub(payload_sum) <= (count - 1) * BYTES_PER_READ`로 비교하고 `out.is_empty()` 조기 반환(또는 `w.length > 0`)을 둔다 | 수용(`3477ea66`) | Resolved |
| RV-540 | P3 | [remote/server.rs:488-555](../../../crates/dot-logger/src/adapters/remote/server.rs#L488-L555), [remote/types.rs:95-103](../../../crates/dot-logger/src/adapters/remote/types.rs#L95-L103), [ledger_tests.rs:1422](../../../crates/dot-logger/src/adapters/remote/ledger_tests.rs#L1422) | ① `CopyData`가 `piece` 배출 전 `body.poll_frame`의 `Poll::Ready(None)`을 받으면 다음 poll에서 종료된 `body`를 1회 더 호출한다(`done` 플래그 부재). ② `fill`이 단건/저부하 조각에도 `reserve_exact(frame)`(16 KiB)을 할당해 `Bytes::from(Vec<u8>)`로 넘긴다. ③ `types.rs:101` 주석 합계가 `3 M + 4 J + 5 B`(10 B 누락, 실제는 `+ 15 B`). ④ `ledger_tests.rs:1422` yield 상한 단언이 구식(`join_limit + max + 5`)이다 | `CopyData`에 `done: bool` 추가(및 빈 DATA 무시), `types.rs:101` 주석(`+ 15 B`) 및 `ledger_tests.rs:1422` 상한(`YIELD_BYTES + frame_bytes(max)`)을 정리한다. 단건 저부하의 16 KiB 할당은 장기 측정 시 allocator 영향을 확인해 필요 시 축소 경로를 검토한다 | 수용(`3477ea66`) | Resolved |

## 5. 상세 내역

### RV-536 (P2) — `window.rs` 선읽기와 `read_bytes` · `ReadPermit` 계약 불일치

**[리뷰어]**

1. **코드 사실:** `Snapshot::page_limit`([query/mod.rs:837-851](../../../crates/dot-logger/src/query/mod.rs#L837-L851))은 `self.charge(source, len as u64, now)?;`로 현재 반환할 레코드 1건의 `payload_len`만 `self.remaining`과 `ReadPermit::authorize`([storage/catalog.rs:422-431](../../../crates/dot-logger/src/storage/catalog.rs#L422-L431))에서 차감하고 곧바로 `self.windows.read`를 부른다. `window.rs::choose`는 `order[at + 1..]`의 최대 256건(다음 페이지·재생의 미래 레코드 포함)을 묶어 최대 64 KiB를 `reader.read_exact`로 한 번에 읽는다.
2. **기존 시험과 원자료에서 드러난 괴리:**
   - [tc_006_replay.rs:479](../../../crates/dot-logger/tests/tc_006_replay.rs#L479)는 `config.read_bytes = w.safe_offset() + 3`으로 스캔 뒤 정확히 3바이트(1건)만 허용한다. 그러나 첫 `poll`에서 `windows.read`는 레코드 1~3을 모두 묶어 수백 바이트를 `reader`에서 이미 읽는다(두 번째 `poll`은 `charge`에서 `Limit`을 반환하지만 물리 읽기는 이미 끝난 뒤다).
   - S4 `query.txt`에서도 `p12c12` `1ms` 조회(384건)의 실제 읽기가 `256 → 2,036 B/rec`(약 8배), `p8` 전체가 `256 → 995 B/rec`(약 3.9배)다. 호출자가 1건(256 B)만 읽고 스냅샷을 닫거나 `read_bytes`·`ReadPermit`이 256 B만 남았을 때도 최대 64 KiB(256배)를 읽는다.
3. **문서 모순:** 새로 추가된 [query/mod.rs:76-78](../../../crates/dot-logger/src/query/mod.rs#L76-L78)의 *"Only the payload of returned records counts, not what lies between them when several are read at once"*는 반환된 레코드들 사이의 헤더 바이트만 제외하는 것처럼 적지만, 실제로는 **아직 반환되지 않은 뒤쪽 레코드의 본문과 그 사이 바이트(취소·만료·예산 도달·조기 중단으로 영영 반환되지 않을 수 있는 범위 포함)**까지 선읽기해 차감하지 않는다. [interface_contract.md:483](../../03_design_artifacts/interface_contract.md#L483)에도 반영되지 않았다.
4. **처리 제안:**
   - **방안 1(권장, 기존 계약 유지):** `choose()`가 묶는 창 크기(`hi - lo`) 또는 창에 포함할 후속 레코드를 `self.remaining` 및 해당 `source`의 `ReadPermit` 잔여 바이트(필요 시 `ReadPermit::remaining()` 내부 헬퍼 노출) 안쪽으로 제한해, 허용되지 않은 바이트까지 물리적으로 선읽기하지 않도록 한다. (참고: `safe_offset` 바깥은 `scan` 불변식으로 이미 읽지 않으므로 안전하다.)
   - **방안 2(계약 명문화):** `read_bytes`와 `ReadPermit`을 "논리적 반환 페이로드 상한"으로 재정의한다면(Human 확인 필요 여부 판단 포함), `QueryConfig::read_bytes`·`ReadPermit`·`interface_contract.md`에 미반환 후속 레코드와 사이 바이트를 창당 최대 64 KiB 선읽기할 수 있음을 분명히 적는다.

**[처리담당]** 수용(방안 1). 한 번에 읽는 범위를 남은 `read_bytes`와 파일 고정(`ReadPermit`)의 남은 한도 안으로 제한했다(`3477ea66`). 고치기 전 코드에서 8바이트를 허락했는데 1,872바이트를 읽는 것을 시험으로 재현했다. `reading_ahead_stays_within_the_allowance_and_skips_blobs`, `reading_ahead_stays_within_the_pin_of_its_file`. 차감은 지금처럼 돌려준 본문만 하고, 돌려주지 않은 선읽기와 사이 바이트를 차감하지 않는다는 것을 `QueryConfig::read_bytes`와 `interface_contract.md`에 적었다.

### RV-537 (P2) — `window.rs::choose`가 `Blob` 레코드를 창 후보에 포함

**[리뷰어]**

- `Snapshot::page_limit`([query/mod.rs:826-857](../../../crates/dot-logger/src/query/mod.rs#L826-L857))은 `len <= inline_bytes && size_of::<QueryRecord>() + len <= page_bytes`인 레코드만 `self.windows.read`로 읽고, 나머지는 `Payload::Blob` 핸들만 만든다. `Snapshot::read_blob`([query/mod.rs:907-915](../../../crates/dot-logger/src/query/mod.rs#L907-L915))도 `self.windows`를 쓰지 않고 직접 `seek`+`read_exact`를 수행한다.
- 그러나 `window.rs::choose`([query/window.rs:101-116](../../../crates/dot-logger/src/query/window.rs#L101-L116))는 `self.order[at + 1..]`을 순회할 때 `row.record.payload_len`이 인라인 대상인지 확인하지 않는다. `inline_bytes`보다 크고 `self.size`(64 KiB)보다 작은 Blob 레코드(예: `inline_bytes = 256`, Blob 4 KiB)가 인라인 레코드 뒤에 오면 `choose`가 그 Blob까지 `count += 1`과 `[lo, hi]`에 포함해 읽지 않을 바이트를 디스크에서 가져오고, `served`는 절대 올라가지 않아 `old.served * 2 < old.expected`로 `self.ahead`만 깎는다.
- **처리 제안:** `Windows`에 `inline_limit = config.inline_bytes.min(config.page_bytes.saturating_sub(size_of::<QueryRecord>()))`를 전달해 `row.record.payload_len > self.inline_limit`인 행을 `choose`에서 건너뛰고, 인라인과 Blob이 섞인 회귀 시험을 추가한다.

**[처리담당]** 수용. blob으로 줄 본문은 창 후보에서 뺀다. 같은 시험이 blob 사이의 inline 8바이트만 읽는 것을 확인한다.

### RV-538 (P2) — `CHANGELOG.md`·`EV-195`·`S4 report.md`의 수치 혼입 및 측정 조건 누락

**[리뷰어]**

1. **네트워크 기본 창 `10 to 16%` 혼입:** [CHANGELOG.md:19-20](../../../CHANGELOG.md#L19-L20)은 *"10 to 16% with the default one"*이라고 적는다. 그러나 S4 제품 코드 원자료([net.jsonl](../perf_runs/task062-s4-2026-12-25/net.jsonl), `4k-w128-full`)는 `148,203 → 162,542 rx/s` (**`+9.7%`**)이며, `EV-195`와 `S4 report.md`도 `10%`만 적는다. `16%`는 `VecDeque`에 여러 프레임을 쌓아 `send_share` 시험을 실패해 폐기한 S3 시제품([frame-cut.patch](../perf_runs/task062-s3-2026-12-25/frame-cut.patch), `15.2만 → 17.6만`)의 값이다. 시제품 수치를 제품 변경 로그에 합쳐서는 안 된다.
2. **조회 `"full scan of 256 B records takes 2 to 9 times less time"`의 조건 누락:**
   - S4 [query.txt](../perf_runs/task062-s4-2026-12-25/query.txt)는 **메모리 디스크(RAM)** + **이미 열린 스냅샷(`open` 제외)** 측정이다. `"full scan"`은 초기 스캔(`Snapshot::new`)까지 포함해 9배 빨라졌다고 오해되기 쉬우나, `open` 시간은 그대로(`p1` `0.0875 s`)여서 `open + all` 총 시간은 `p1` **3.4배**(`0.433 → 0.126 s`), `p8` **2.2배**, `k4` **1.4배**다.
   - S4 `query.txt`에서 256 B 레코드의 전체 페이지 순회는 `3.1 ~ 9.1배`이며, `1.9배`(약 2배)는 `4 KiB`(`k4`) 또는 S4에서 재지 않은 S3 16파일(`p32o16`) 값이다.
   - 실제 **SSD cold cache**(S3 시제품 기준)에서는 `1.7 ~ 3.7배`, S4 **`1 ms` 좁은 조회**에서는 `1.13배`(`8,406 → 7,472 ns`, `order` 생성·정렬 비중 지배)다.
   - 또한 `query.txt`에서 `replay` p99 지연이 `1.26 → 4.54 µs`(`p8`/`p12`), `1.68 → 8.57 µs`(`k4`)로 늘어난 트레이드오프가 S3 보고서에만 있고 `S4 report.md`·`EV-195`에서 빠졌다.
3. **처리 제안:** `CHANGELOG.md`의 `"10 to 16%"`를 `"about 10%"`로 정정하고, `CHANGELOG.md`·`EV-195`에 `open` 제외(이미 열린 스냅샷의 전체 페이지 순회), 메모리 디스크 기준, 좁은 조회·SSD cold cache·2초 포화 루프백(유실 발생 중 수신율) 조건을 투명하게 적는다. `S4 report.md`에 `replay` p99 변화도 추가한다.

**[처리담당]** 수용. 최종 코드로 SSD(캐시 비움)와 파일 16개를 포함해 다시 재고, `CHANGELOG.md` · `EV-195` · S4 보고서에 이미 연 snapshot 기준, 여는 시간과 좁은 조회는 그대로임, 재생 p99 증가, 과포화 조건을 적었다. 기본 창은 제품 코드 두 판의 값 +10%와 +17%로 적었다.

### RV-539 (P3) — `window.rs::choose`의 `BYTES_PER_READ` 식과 빈 슬롯 히트 경계

**[리뷰어]**

- [query/window.rs:115](../../../crates/dot-logger/src/query/window.rs#L115): `hi - lo <= (count as u64 - 1) * BYTES_PER_READ` (`8 KiB`)는 주석(*"Bytes worth copying to save one read call"*)과 달리 어차피 읽어야 하는 페이로드 크기 합까지 복사 비용으로 센다. 그 결과 4 KiB 2건 연속(`8,313 B > 8,192 B`)은 묶이지 않고, `inline_bytes > 8 KiB`로 설정한 호출자에서는 8 KiB 초과 레코드가 아무리 붙어 있어도 창이 절대 켜지지 않는다.
- [query/window.rs:58](../../../crates/dot-logger/src/query/window.rs#L58): `Window::default()`는 `source = 0, start = 0, length = 0`이므로 `w.length > 0` 조건이 없으면 `(source = 0, offset = 0, out.len() = 0)` 조회 시 빈 슬롯이 히트된다(실제 MCAP은 `offset >= 8`이라 무해하나 `out.is_empty()` 조기 반환 또는 `w.length > 0`이 명확하다).
- **처리 제안:** `payload_sum`을 누적해 `(hi - lo).saturating_sub(payload_sum) <= (count as u64 - 1) * BYTES_PER_READ`로 비교하고, `out.is_empty()` 조기 반환(또는 `w.length > 0`) 및 `old.served.saturating_mul(2)`를 적용한다.

**[처리담당]** 수용. 재 보니 제안한 식이 12 KiB에서 약 30%, 24 KiB에서 4% 빨라 바꿨다. `large_neighbours_share_a_read_too` 추가, 빈 본문은 바로 돌아간다. `served * 2`는 한 창의 기록 수(최대 257)라 넘칠 수 없어 두었다.

### RV-540 (P3) — `CopyData` 종료 후 재호출, 저부하 16 KiB 할당, 주석·시험 상한 정리

**[리뷰어]**

1. **종료 후 내부 `Body` 재호출([server.rs:525-555](../../../crates/dot-logger/src/adapters/remote/server.rs#L525-L555)):** `self.piece`에 데이터가 있는 상태에서 `self.body.poll_frame(cx)`가 `Poll::Ready(None)`을 반환하면 `break` 후 `self.piece`를 내보낸다. 다음 `poll_frame` 호출 시 `self.piece`와 `self.last`가 모두 비어 있어 이미 `None`을 낸 `self.body.poll_frame(cx)`를 한 번 더 부른다. 현재 `EncodeBody`+`SubscriptionStream`은 fused라 안전하지만, `done: bool`을 두어 `None` 이후 재호출을 막고 `is_end_stream()`도 `done`을 반영하는 편이 `http_body::Body` 계약에 안전하다(아울러 `Ok(data)`에서 `data.is_empty()`는 무시해 빈 공유 `Bytes` 보류를 차단).
2. **저부하·단건 16 KiB 할당([server.rs:490-500](../../../crates/dot-logger/src/adapters/remote/server.rs#L490-L500)):** `fill`이 `self.piece.reserve_exact(self.frame)`(16 KiB)를 무조건 할당하고 `piece.into()`(`Bytes::from(Vec<u8>)`)로 그대로 내보내므로, 백로그가 없는 단건 256 B나 40 B heartbeat도 매번 16 KiB 힙 블록을 할당·해제한다. 단일 스트림 `send_share` 상한은 이미 `frame_bytes`로 계산해 통과하지만, 저부하에서 불필요한 allocator churn을 유발한다.
3. **주석 오타 및 구식 시험 상한:**
   - [types.rs:101](../../../crates/dot-logger/src/adapters/remote/types.rs#L101): `(2J + M + 10) + (M + 5) + 2(J + M/2) = 3M + 4J + 15 B`인데 `3 M + 4 J + 5 B + 1 KiB`로 10 B가 빠졌다([marker_wire_tests.rs:438](../../../crates/dot-logger/src/adapters/remote/marker_wire_tests.rs#L438)은 `+ 15`로 정확).
   - [ledger_tests.rs:1422](../../../crates/dot-logger/src/adapters/remote/ledger_tests.rs#L1422): `given < YIELD_BYTES + join_limit(max) + max + 5`는 구 구현 기준이므로 `YIELD_BYTES + frame_bytes(max)`로 조여 새 동작을 검증할 수 있다.

**[처리담당]** 수용. ① `done`을 두고 빈 DATA를 넘긴다 ② 한 건뿐인 작은 조각은 자기 크기만 잡는다(절반을 넘거나 이어지면 16 KiB) ③ 주석 `+ 15 B` ④ 시험 상한 `YIELD_BYTES + frame_bytes(max)`. 저부하 유실은 최종 코드로 11회씩 다시 쟀고 빈도가 같다(5/11, 6/11).

## 6. 요청 추가 질문 3건에 대한 독립 진단

### Q1. 측정이 유리하게 짜이지 않았는지 의심 검증

- **공정성(조작·편향 여부):** 측정 스크립트([q.rs](../perf_runs/task062-s3-2026-12-25/q.rs), [net.py](../perf_runs/task062-s4-2026-12-25/net.py), [run.sh](../perf_runs/task062-s3-2026-12-25/run.sh))를 전수 확인한 결과, 전후 동일 조건으로 순서를 번갈아(`base`/`new`/`base`/`new`, 짝수/홀수 회차 반전) 실행했고, 조회·재생은 `SUM=1`로 전후 순서·본문 해시 완전 일치를 검증했다. **의도적으로 유리하게 짠 함정이나 조작은 없다.**
- **그러나 효과가 극대화되어 보이는 조건이 존재한다(반드시 함께 밝혀야 할 것):**
  1. **조회 9배(`866 → 95 ns`):** **메모리 디스크(RAM)** + **이미 열린 스냅샷(`open` 제외)** + **단일 파일 순차(`p1`)** 조합이다. RAM에서는 256 B 복사(~수십 ns)보다 `lseek`+`read` 시스템 호출 2회(~800 ns)가 시간의 ~90%를 차지하므로, 호출을 167분의 1(`1.000 → 0.006 reads/rec`)로 줄이면 9배가 나온다. 실제 사용 시나리오인 `open + all` 총 시간은 **1.4~3.4배**, SSD cold cache(S3 시제품)는 **1.7~3.7배**, 1 ms 좁은 조회는 **1.13배**다.
  2. **S4 미재측정 항목:** S4에서는 SSD cold cache와 창 수(8)를 초과하는 16파일(`p32o16`) 케이스를 다시 재지 않고 S3 시제품 표만 인용했다(`read-window.patch`와 제품 `window.rs`의 읽기 알고리즘은 동일하나 32비트 오프셋 비교만 개선됨).
  3. **네트워크 +42% / +10%:** 2초 실행 3회 반복의 **과포화 루프백(유실 발생 중 수신율)** 측정이다. 다만 `4k` 창 512는 전후 범위가 완전히 분리(`[171k..195k]` vs `[243k..268k]`)되고 서버 CPU도 `-25%`(`4,199 → 3,150 ns/rec`), 무유실 부하(`4k-301MB`)에서도 서버 CPU `-10%`(`5,863 → 5,261 ns/rec`) 및 유실 `248, 0, 0 → 0, 0, 0`으로 **효과 자체는 실재한다.** 단 `4k-w128-full`의 `CHANGELOG.md` `"10 to 16%"`는 S3 시제품 수치 혼입(`RV-538`)이고, `4k-w128-full`에서 `network ns`가 `1,545 → 2,174 ns`(+41%)로 증가한 원인은 2초 단기 실행이라 확인되지 않았다.

### Q2. 256 B 80,000건/s 전후 각 12회 유실(`net-gap.jsonl`) 해석

- **원자료 집계(3초 × 12회 = 각 288만 건):**
  - 전(`base`): 유실 5/12회(41.7%), 분포 `[8, 14, 25, 25, 39]`, 합 111건(0.0039%), `server ns` 평균 3,535 ns.
  - 후(`cut`): 유실 4/12회(33.3%), 분포 `[18, 26, 30, 170]`, 합 244건(0.0085%), `server ns` 평균 3,031 ns (**-14.3%**).
  - 앞선 3회(`net.jsonl`) 포함 시 각 15회 중 전 6회(합 125건, 최대 39) vs 후 6회(합 283건, 최대 170).
- **읽는 법:**
  1. **유실 발생 빈도는 차이가 없고, 서버 CPU는 오히려 14% 줄었다.** 기본 창 128건은 80,000건/s에서 **1.6 ms** 분량에 불과해 변경 전에도 40% 확률로 유실이 나는 경계 부하다.
  2. 후의 170건은 단 1회 실행(#5)에서 발생한 **약 3.7 ms** 멈춤(`(128 + 170) / 80,000`) 이상치로, 12회 표본으로 `cut`이 꼬리 멈춤을 키웠다고 결론내릴 수 없다(`S4 report.md`의 해석은 통계적으로 정직하고 타당하다).
  3. **다만 코드상 확인된 잠재 변수 1가지:** `CopyData::fill`이 저부하 단건·소량 조각에도 매번 16 KiB를 `reserve_exact`로 할당·해제하므로(`RV-540`), 장시간 실행(S6 등 수 분 이상)에서 기본 창 128건 유실의 꼬리 분포를 한 번 더 관찰하는 것이 안전하다.

### Q3. S3 후보 ②(묶음마다 `write` 1회, `one-write.patch`)를 버린 판단의 근거

- **시제품 검증:** [one-write.patch](../perf_runs/task062-s3-2026-12-25/one-write.patch)는 `Sink`에 `cursor`·`base`·`at_end`를 두어 버퍼 안에서 chunk 머리를 직접 고쳤고, 실제 `write` 3,291 → 854/s(약 1/4), `lseek` 1,714 → 46/s(약 1/37)로 구현 결함 없이 의도대로 동작했다.
- **이론과 실측의 일치:** 256건 묶음에서 줄어든 시스템 호출은 5회(`write` 3 + `lseek` 2), 즉 **기록당 0.0195회**다. 순수 syscall 진입·복귀 비용을 ~400 ns로 보면 기록당 절감은 **~8 ns**이며, 파일 스레드 451 ns 대비 **+1.8%**가 이론 상한이다. 실측(+1.3~2.0%, 메모리 디스크 2세트·SSD 2세트)이 이 계산과 정확히 일치한다. 커널 쓰기 130 ns의 본체는 호출 횟수가 아니라 92 KiB 페이지 캐시 복사·할당 바이트 비용이었다.
- **판단 평가:** +1.3~2.0% 이득을 얻자고 출력당 예약 메모리 +64 KiB(기존 64 → 128 KiB)를 늘리고 저장 핵심 경로(`Sink`의 부분 쓰기·seek·에러 복구 상태)를 복잡하게 만드는 것은 비용 대비 효과가 크게 불리하다. **후보 ②를 버리고 `O_DIRECT` 등 쓰기 단위 전환 시점으로 이월한 판단은 타당하다.** (참고: `file.py`의 4 KiB/64 KiB 원시 출력은 남기지 않았으나, 큰 레코드일수록 묶음당 건수가 줄어 효과가 더 작으므로 결론은 바뀌지 않는다.)

## 7. 다음 액션

1. `RV-536` (`read_bytes`/`ReadPermit` 선읽기 한도 처리 방향 결정 및 코드/문서 일치), `RV-537` (`Blob` 레코드 제외 + 회귀 시험), `RV-538` (`CHANGELOG.md` `16%` 제거 및 `open` 제외·메모리 디스크 조건 명시, `EV-195`·`S4 report.md` 보완)을 반영한다.
2. 가능하면 `RV-539`·`RV-540`도 함께 정리한 뒤, 변경된 커밋 범위로 REV-126 1차 재확인을 요청한다.
3. 별도 워크트리 리뷰 단일 커밋 요청에 따라 `project_state.md`의 미처리 리뷰 등록은 개발 세션이 브랜치에 반영하거나 머지 시점에 동기화한다.

## 8. 1차 재확인 (2026-12-25, `c8a1914a..a8e551b9`)

**Pass (Resolved).** `RV-536` ~ `RV-540` 5건이 모두 코드·시험·문서·최종 원자료까지 일관되게 해소됐으며, 추가 범위에 포함된 `4eb0a5bc`(`logger/tests.rs` `log_frames`의 `CompletionCapacity` 재시도)도 제품 결함을 가리지 않는 정당한 시험 보완임을 코드로 확인했다. 잔여 · 신규 지적은 0건이다(다음 지적 번호 `RV-541` 유지).

| 항목 | 확인 결과 |
|---|---|
| RV-536 | `ReadPermit::remaining()` 추가([catalog.rs:423](../../../crates/dot-logger/src/storage/catalog.rs#L423)), `Snapshot::page_limit`이 `left.saturating_add(len as u64)`를 `Upcoming::allowance`로 전달하고 `window.rs::choose`가 `longest = next.allowance.min(self.size as u64)`로 한 번의 읽기를 남은 `read_bytes`·`ReadPermit` 한도 안으로 제한함을 확인. 회귀 시험 2건(`reading_ahead_stays_within_the_allowance_and_skips_blobs`, `reading_ahead_stays_within_the_pin_of_its_file`) 통과. `QueryConfig::read_bytes` · `interface_contract.md:483` · `EV-195` · `S4 report.md` · `CHANGELOG.md` 문구 모두 일치 |
| RV-537 | `inline_limit = (page_bytes - size_of::<QueryRecord>()).min(inline_bytes)`를 `Upcoming::inline_bytes`로 전달하고 `choose`에서 `row.record.payload_len > next.inline_bytes`를 건너뜀 확인. `reading_ahead_stays_within_the_allowance_and_skips_blobs`에서 Blob 사이의 인라인 8 B만 읽음 확인 |
| RV-538 | 최종 코드(`3477ea66`)로 메모리 디스크 6종(`p32` 16파일 포함, [query.txt](../perf_runs/task062-s4-2026-12-25/query.txt)), SSD cold cache 3종([query-ssd.txt](../perf_runs/task062-s4-2026-12-25/query-ssd.txt)), 네트워크 7종(각 4회, `256-80k` 11회, [net.txt](../perf_runs/task062-s4-2026-12-25/net.txt))을 모두 재측정해 원자료 보존. 표·`EV-195`·`CHANGELOG.md` 수치를 원자료와 전수 검산해 일치 확인(조회 `open` 제외·메모리 디스크/SSD 구분·좁은 조회·`replay` p99 증가·과포화 조건·기본 창 제품 코드 2판 `+10%`/`+17%` 투명 표기, 시제품 수치 제거) |
| RV-539 | `window.rs::read`의 `out.is_empty()` 조기 반환 및 `choose`의 `between = (hi - lo).saturating_sub(payloads) <= (count - 1) * BYTES_PER_READ` 반영, 새 단위 시험 `large_neighbours_share_a_read_too`(30,000 B × 40건 → 20회 읽기) 통과 확인 |
| RV-540 | `CopyData`에 `done: bool` 추가·빈 DATA 무시·`is_end_stream` 갱신, `fill()`의 단건 소량 조각 자기 크기 할당(`short = piece.is_empty() && count < frame / 2`), `types.rs:101` `+ 15 B` 정정, `ledger_tests.rs:1422` 상한 `YIELD_BYTES + frame_bytes(max)` 정정 확인. `send_share` 시험 통과 및 재측정 `256-80k` 유실 5/11(최대 20) vs 6/11(최대 27)로 분포 균일 확인 |
| 추가 범위 `4eb0a5bc` (`logger/tests.rs` `log_frames`) | **제품 결함을 가리지 않음(Pass).** 아래 근거 확인 |

### 추가 범위 `4eb0a5bc`(`log_frames` `CompletionCapacity` 재시도) 코드 근거

1. **계약상 발생 경로 확인:** `ring()`([logger/tests.rs:2350-2360](../../../crates/dot-logger/src/logger/tests.rs#L2350-L2360))은 `WriterQuota::small(8, 64).with_raw(4, MIB)`이므로 완료 창 크기가 `window = per_writer * 2 = 24`칸([logger/budget.rs:902](../../../crates/dot-logger/src/logger/budget.rs#L902))이고 `a_held_deletion_does_not_stop_the_file_thread`는 1 MiB raw 레코드를 48건(창 2바퀴) 기록한다. `completion::reserve`([completion/mod.rs:850](../../../crates/dot-logger/src/completion/mod.rs#L850))는 슬롯의 `phase`가 `EMPTY`/`TERMINAL`이 아니면 RT 무대기 계약에 따라 즉시 `CompletionError::Busy` → `CaptureError::CompletionCapacity`를 반환한다. 작은 24칸 창(`sweep_start` `lead = 1`)에서 ① `sync_every = 20 ms`로 host가 `Synced`를 찍어 슬롯을 `UPDATING`으로 잡은 찰나(`EV-190`), 또는 ② 파일 스레드가 raw 슬롯을 먼저 반환한 직후 host가 완료 피드백을 `TERMINAL`로 반영하기 직전에 바쁜 CI 러너에서 생산자가 24바퀴를 돌아 같은 슬롯에 도달하면 `CompletionCapacity`는 정상 발생할 수 있다.
2. **결함 은폐 여부 확인:** `log_frames`는 이미 위쪽 `try_acquire`에서 `CaptureError::Capacity`를 `BOUND` 안에서 재시도하고 있었고, 이번 변경도 **`assert_eq!(e.reason, CaptureError::CompletionCapacity)`**로 오직 `CompletionCapacity`만 허용하며 `begun.elapsed() < BOUND` 안에 수락되지 않으면 실패한다. 완료 슬롯 누수·교착·IO 정지 같은 제품 결함은 `BOUND` 초과 또는 `ShutdownReport::is_success()`(`files_complete()`, [logger/mod.rs:463-482](../../../crates/dot-logger/src/logger/mod.rs#L463-L482))에서 그대로 실패한다. (참고: CI에서 발생한 순간 자체의 재현 시험은 수행되지 않았다.)

### 검증 경계 (1차 재확인)

- **직접 실행 확인 (`flock /tmp/dot-logger-measure.lock`, 별도 `CARGO_TARGET_DIR=/tmp/dot-logger-rev126-recheck` 사용 후 정리):**
  - `cargo +1.96.0 fmt --check` — Pass
  - `cargo +1.96.0 clippy --workspace --all-targets --all-features -- -D warnings`, `cargo +1.96.0 clippy -p dot-logger --all-targets --no-default-features -- -D warnings` — Pass
  - `cargo +1.96.0 test -p dot-logger --all-features --lib`: `query::window` (6/6), `a_backlog_leaves_in_whole_http2_frames` (1/1), `a_body_with_a_backlog_yields_every_few_pieces` (1/1), `the_encoder_path_stays_within_each_subscriptions_send_share` (1/1), `logger::tests` (52/52) — 모두 Pass
  - `cargo +1.96.0 test -p dot-logger --all-features`: `tc_005_retention` (32/32), `tc_006_query` (14/14), `tc_006_replay` (16/16) — 모두 Pass
  - `RUSTDOCFLAGS="-D warnings" cargo +1.96.0 doc -p dot-logger --all-features --no-deps` — Pass
  - MSRV `1.85.0`: `cargo +1.85.0 clippy -p dot-logger --all-targets --all-features -- -D warnings`, `query::window` (6/6), `a_backlog_leaves_in_whole_http2_frames` (1/1) — 모두 Pass
  - 정적 대조: `git diff c8a1914a..a8e551b9` 전체, `completion/mod.rs` · `logger/budget.rs` · `logger/mod.rs` · `EV-190` · 재측정 원자료(`query.txt`, `query-ssd.txt`, `net.txt`) 전수 검산.
- **확인하지 않은 것(미실행):**
  - 전체 워크스페이스 테스트·기능 조합 매트릭스·`Miri`·외부 소비자·`net-heap` 실행(`3477ea66` 기준 개발 세션 `local-check.txt` 27/27 기록만 확인)
  - 성능 벤치(`q.rs`, `net.py`) 독립 재측정, CI에서 `CompletionCapacity`가 발생한 순간의 직접 재현
  - 실제 네트워크·TLS·장시간 실행, Windows·macOS 및 브랜치 CI
