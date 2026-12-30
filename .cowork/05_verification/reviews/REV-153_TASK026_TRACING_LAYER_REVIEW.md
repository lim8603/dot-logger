# REV-153 — 로그 연결 예제와 스레드 상속 안내 독립 리뷰

| 항목 | 내용 |
|---|---|
| 일자 / 리뷰어 | 2026-12-30 / Antigravity 독립 리뷰 세션 `d4bfc3c8` |
| 요청 | 개발 세션 `e0b99c9d`, Orca 메시지 `msg_19690255aabe`. 재확인은 후임 `38a333a0`, `msg_8aebd8bd307d` · `msg_fb9d4067935a` |
| 대상 | `feature/task-026-probe-support`, `17dea6fc..c3cee00f`(기준 develop `17dea6fc`). 조치 `176f98fc` · `d821e527` |
| 배경 | [TASK-026](../../04_implementation/tasks/TASK-026.md) 지원. 예제, 시험, rustdoc, 문서, 시험용 의존성만 바뀌고 제품의 동작은 그대로다 |
| 종합 판정 | 최초 **Conditional**(P1 0 · P2 3 · P3 2) → 1차 재확인 **Pass**(5건 해소, 신규 0건) → 2차 재확인 **Pass**(CI 실패의 수정 `0d9653e2`, 신규 0건) |
| 상태 | **Closed**(브랜치 CI `52671953528`: Linux · Windows 15/15 통과, 2026-12-30 develop 머지). 다음 번호 REV-154 · RV-668 |

리뷰어가 메시지로 보낸 결과를 개발 세션이 옮겨 적었다.

## 지적과 조치

| ID | 심각도 | 지적 | 조치 |
|---|---|---|---|
| RV-663 | P2 | 다른 출력이 자기만의 필터를 쓰면, 예제의 Layer를 붙이는 순간 꺼져 있던 DEBUG · TRACE 자리가 모두 깨어난다 | 로거에만 걸리는 필터를 붙인 `logger_layer(sink)`. 필터 둘의 시험(`max_level_hint` 포함)과 전역 필터의 안내 |
| RV-664 | P2 | 중첩 이벤트의 시험이 범위 구독자라 `TracingSink`의 재진입 방어까지 가지 않는다 | 전역 구독자로 하는 시험을 `tc_013_tracing_layer_global.rs`로 나눔 |
| RV-665 | P2 | `worker_cpus`가 Linux 전용이라는 말이 없고, 물려받는 것이 파일 쓰기만인 것처럼 읽힌다 | 설정 안내, `start()`와 `Budget::worker_cpus`의 rustdoc을 고침 |
| RV-666 | P3 | `log` 크레이트의 기록에는 `tracing-log` 다리가 필요하다는 안내가 없다 | 예제 머리에 적음 |
| RV-667 | P3 | 측정 노트에 재현 조건, 스레드 수의 기준, 구성의 차이가 빠졌다 | 노트와 TASK-026의 표현을 고침 |

**RV-663은 제안과 다르게 고쳤다.** 제안한 `with_filter(LevelFilter)`로는 다른 출력이 `info!`를 포맷하는 도중 난 `error!`가 로거에 오지 않고 `tracing_dropped`에도 잡히지 않았다(새 시험에서 드러남). 답을 기억하지 않고 매번 묻는 `dynamic_filter_fn`에 `max_level_hint`를 주었고, 리뷰어가 `tracing-subscriber` 0.3.24의 소스로 확인했다.

## 브랜치 CI의 실패와 2차 재확인

첫 브랜치 CI `52664172905`는 15개 가운데 `raw-memory`(Miri) 하나가 실패했다. `threads_beyond_one_a_file_take_no_memory`가 임시 폴더를 만들다 `AlreadyExists`로 멈췄다. **이 브랜치의 변경과 무관한 시험 도우미의 결함이다.** Miri는 시드 8개를 한 프로세스에서 동시에 돌려 프로세스 번호와 순번이 같고, 이름을 가르는 것은 시각뿐이었다. 이름이 이미 있으면 다음 번호로 넘어가게 고쳤다(`0d9653e2`). 시각을 뺀 이름으로 같은 실패를 내 보고, 고친 뒤 CI와 같은 Miri 명령 전체를 통과했다.

리뷰어의 전수 조사: 지금 CI 명령에서 임시 폴더를 만드는 시험은 둘이고 둘 다 이 도우미를 쓴다. Miri를 `remote`나 `calibrate` 기능까지 넓힐 때는 `loss_file.rs`의 `TempDir`, `calibrate.rs`, `adapters/remote/tests.rs`의 이름도 같은 식으로 고쳐야 한다.

## 확인한 것과 경계

- 리뷰어가 실행: 형식, clippy, rustdoc, 새 시험(기능을 끈 것 포함)과 10회 반복, 예제 실행, Rust 1.85 검사, 의존성 트리(사용자에게 `tracing-subscriber`가 가지 않음), v0.3.0과의 소스 비교.
- 개발 세션이 실행: 로컬 전체 검사 16개, 새 시험 50회 반복, 고장을 내 시험이 실패하는지 확인(등급 확인 제거, 필터 제거, `LevelFilter`로 교체).
- 실행하지 않음: Windows · macOS(푸시 뒤 CI), `p026.rs` 재측정.
- 후속: `dot-logger-loss`의 CPU 지정 실패가 드러나지 않는 것(TASK-026에 적음). 참고 의견으로, 필터에서 span을 빼면 다른 출력이 ERROR만 켤 때 `warn_span!`의 비용을 줄일 수 있다. 로봇 id로 로거를 고르는 예제를 만들 때 함께 본다.
