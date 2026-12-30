# TASK-026 — dot-probe 실제 첫 적용과 화면 연동

| 항목 | 값 |
|---|---|
| Intent / Milestone | INT-001 / MS-007 (2026-11-13 MS-006에서 이동) |
| Story | US-001·002·003·004 |
| 요구사항 | FR-001 FR-002 FR-004 FR-005 FR-006 FR-010 FR-017 CON-003 |
| 설계 | [도메인](../../03_design_artifacts/domain_model.md) · [인터페이스](../../03_design_artifacts/interface_contract.md) · [데이터](../../03_design_artifacts/data_model.md) |
| ADR | ADR-003~009 Accepted |
| 담당 | AI |
| 상태 | In Progress(2026-12-30 Pulse가 `v0.3.0`으로 붙이기 시작) |
| 마지막 갱신일 | 2026-12-30 |
| 다음 액션 | 로봇 id로 로거를 고르는 예제(`feature/task-026-robot-layer`, REV-154 Pass)의 푸시와 머지를 Human에게 물음. Pulse의 물음에 답함. 판은 `v0.3.0` |
| 의존 | TASK-020·TASK-021, 라이브러리 기능 MS(MS-002~006·008·009) 완료 |
| 예상 소요 | 2~4 인일, 장비/리뷰 대기 제외 |

## 착수 시점 변경 (2026-12-19 Human)

2026-11-13 결정(「프로젝트 마지막 단계·일정 판단 밖」)을 바꿨다. 순서는 TASK-056 S3 → TASK-053 → **TASK-026 착수** → TASK-054(DB 출력 설계 게이트)·MS-010 2단계 전 기능 논의(실사용과 함께). 근거(2026-12-19 AI 권고, Human 수락): ① Probe는 착수할 때의 최신판으로 붙인다(Human — v0.1.1 고정 아님) — 기다릴수록 alpha API 변경 위험이 준다 ② 로봇의 ring·한도 크기를 정할 무손실 처리량(TASK-053)이 Probe에 가장 필요한 선행 조건 ③ TASK-054·기능 논의는 실사용 결과가 있어야 근거를 갖는다.

## 역할 분담 (dot-probe TASK-259와 한 일의 두 쪽)

- **dot-probe 쪽(Probe Pulse 세션, TASK-259):** 반입 계획(S0 Done — 로봇에만, 관제 제외, 이동로봇 sync 250 ms, 운영 로봇 MCAP 블랙박스 최소선, InfluxDB·네트워크는 모델 설정의 추가 출력)과 붙이기(S1~). 착수 신호는 이 Task의 상태 칸(Probe Forge가 브리핑 때 `project_state.md`를 읽음).
- **dot-logger 쪽(이 저장소):** 라이브러리·릴리즈, Probe 요청 대응, 첫 실패 조건 판정 지원. dot-probe 저장소는 이 세션에서 고치지 않는다(요청·결과는 Orca 메시지).

## 착수 준비 (TASK-053 동안)

- [x] 착수 판: `v0.3.0`(2026-12-30).
- [ ] Probe에 줄 것: TASK-053 처리량 수치와 로봇 크기 정하기 안내(ring·`message_bytes`·구독 한도, `Health::network` 감시, **수신 창은 작은 기록 위주에 큰 기록이 섞이면 128 이상** — 창 64는 h6 k=1에서도 가끔 Gap, TASK-053 「S1 결과」), 0.1 → 0.2 깨지는 변경 요약(CHANGELOG `[0.2.0-alpha.1]` Changed).
- [x] **Probe 반입 요청 4건의 분류**(2026-12-30 Human 「실제 일할 pulse하고 논의해서, 결정하고 진행해」, Forge 동의 `msg_67fb3cd50346`, Pulse 동의 `msg_869232dc699a`):
  - 붙이며 함께: `tracing` Layer는 `TracingSink`를 감싸는 예제 `examples/tracing_layer.rs`(예제 파일은 v0.3.0 태그 뒤에 더했고, 공개된 v0.3.0의 API만 쓴다). 여러 로거 가운데 하나를 span의 필드 `robot`(숫자)으로 고르는 것은 `examples/tracing_layer_robots.rs`(REV-154 Pass. span의 필드는 기록에 넣지 않고, 갈 로거가 없는 이벤트는 센다). 빈 채로 붙였다가 나중에 `TracingSink`를 채우는 것도 v0.3.0에서 됨(확인함). 작업 스레드의 우선순위는 상속 규칙을 `start()`와 설정 안내에 적었고, 낮추는 설정은 필요 없다고 한다.
  - 나중: 이전 세션까지의 총량 관리는 다음 버전 후보다. Pulse가 바라는 모양: `start()` 때 같은 폴더의 이전 세션을 합쳐 한도를 넘으면 오래된 것부터 지움, 끌 수 있음, 열린 세션은 건드리지 않음, `mark_event`가 있던 세션은 나중에 지우되 한도는 넘지 못함. **열린 세션을 밖에서 가릴 방법이 지금 없으므로 잠금부터 만들어야 한다.** 그때까지는 Probe가 지운다(이름 규칙과 `Logger::directories()`를 알려 줌). 비상 flush는 만들지 않고 `shutdown(deadline)`으로 한다. Probe S5에서 3초 안에 못 끝나면 다시 본다.
- [ ] **후속(REV-153에서 나온 것, 제품 코드):** 손실 요약 파일의 스레드 `dot-logger-loss`는 `worker_cpus`를 적용하지 못해도 알리지 않는다(`logger/remote.rs`의 `let _ = pin_current(cpus)`. 다른 스레드는 `Required`면 `start()`가 실패하고 `Optional`이면 `Health::affinity`에 나온다). `NetworkOutput::loss_file`을 쓸 때만 해당하고 Probe의 첫 구성에는 없다. 다음 버전에서 다른 스레드와 같게 한다.
- [x] Probe의 첫 구성을 v0.3.0으로 재고([측정](../../05_verification/perf_runs/task026-2026-12-30/notes.md)) Forge의 물음 일곱에 답했다(2026-12-30, 물음 `msg_4dc888dfb93d`, 답 `msg_cf1a59974f91`과 정정 하나). 막는 것 없음.
- [x] **Probe가 정한 것(2026-12-30, `msg_5df11c745fd9`):** `v0.3.0` 고정, 링 12 GiB(하루 3.8 GB라 약 3.4일), 동기화 250 ms, 로그 작성자의 칸 2,048 B에 글의 상한 1,024 B, 사건 창 보호 1 GiB, `start()`는 RT 스레드를 만들기 전의 일반 스레드에서, 시뮬레이터 로거는 처음에 10개까지. 메모리를 잠근 프로세스 · 긴 실행 · 실제 전원 차단의 손실은 Probe의 S5에서 재서 보내 온다. **붙이는 세션은 Pulse**(메인 PC `orca_session_id:11d96705-117f-4f43-a435-811fb7c15672`)이고 지금 일을 끝낸 뒤 시작한다. 일정과 결정은 Forge(메인 PC `d17556c0-c9dd-45c6-9e02-9f5c413f85eb`)가 맡는다. 이 PC에서는 메인 PC의 세션에 답장만 할 수 있고, 먼저 알릴 것은 세션 관리자나 Human을 거친다. 미니PC에서 잴 때 시작과 끝을 알려 온다(그동안 빌드 · 시험을 멈춘다).

## 진입 조건

- TASK-001의 Gate 3 및 해당 ADR·상세 계약 승인, 위 의존 작업 완료.
- **Probe 구성(2026-12-20 Pulse 답, 근거 Probe TASK-259 S0 §2·§5·§6):** 첫 적용은 로봇 서버 한 프로세스에 로거 하나, **파일 출력(MCAP 링)만**, 네트워크 출력·원격 gRPC는 끔(구독자 0). 기록은 모두 작은 기록 — control/tick 128 B·50 건/s, safety/tick 64 B·100 건/s, robot/power 64 B·1 건/s, 사건 64~256 B 드묾, robot/log(tracing WARN 이상) 가변 — 로봇 한 대 약 150 건/s·약 20 KB/s. writer는 RT 스레드마다(Safety·Control, 나중에 DeviceIo·Bus) + 일반 스레드, RT는 `try_log`만. sync 250 ms 권고. 시뮬레이터는 가상 로봇마다 로거 하나(대수 미정). 큰 기록 계획 없음. 네트워크 출력 내용은 「화면 연동」 때 정함. 메모리 예산은 ADR-078 메모리 잠금에 `required_bytes`를 넣음 — 네트워크를 켤 때 `NetworkOutput::window`로 창을 정한다고 함.
- **판(2026-12-20 Pulse 질문 → 답):** v0.1.1 고정이 아니라 착수 때 최신판(2026-12-19 Human). v0.2.0-alpha.1에는 TASK-057·058이 없다. TASK-053 끝날 때 새 태그 여부(Human)와 고정할 태그·커밋을 이 칸과 Pulse 메시지로 알린다 — 그 전까지 v0.1.1로 고정하지 말라고 권함.
- **RT PC 사용:** Pulse 쪽 예약 창·재부팅 계획 없음(2026-12-20). 다음은 Probe TASK-259 S5(TASK-026 시작 뒤, 창을 미리 맞춤). dot-logger 측정 시작·끝에 Pulse에 한 줄씩 알리고, 쓰기량은 장치별 `/sys/block/<장치>/stat` 차이로 적는다(Probe 장비 관리 규칙).
- 실장비가 필요한 판정은 TASK-022의 승인 프로필과 유효 환경을 사용한다. 대역 검증과 구분한다.

## 변경 대상과 첫 검증

계획 경로: `/home/lim8603/src/dot-probe의 recording/runtime/composition 및 기존 화면 adapter`. 아직 생성된 코드 경로가 아니다.

첫 실패/리뷰 조건: **실제 앱에서 logger off/on 동일 제어 시나리오·record→query→replay→관측 조절**.

- [ ] 요구·설계와 연결한 실패 테스트(문서 작업은 리뷰)에서 의도한 실패를 확인한다.
- [ ] 최소 구현 후 관련 `TC-007`와 해당 케이스의 필요한 하위 시나리오를 통과시킨다.
- [ ] 리팩토링 후 영향 경로 회귀와 문서/예제의 일치를 확인한다.

## 완료 기준

- [ ] 해당 저장소 지침 확인 후 실제 adapter 배선·설정·기존 화면 연동·회귀, 첫 적용 완료 기록과 T1 트리거 검토.
- [ ] 대상 revision·환경·명령·결과/미실행을 기록하고 요구사항 추적표의 해당 MS 칸만 갱신한다.
- [ ] 실패/포화·취소/종료·예산 경계를 해당 범위에서 검증한다.
- [ ] Human 리뷰 완료. 새 H/J 결정이 필요하면 근거와 대안을 기록한다.

테스트 정의: [TC-007](../../05_verification/test_case.md#tc-007). 제품 코드·테스트 실행 결과: 없음. TC 전체가 다른 Task까지 포함하면 이 Task의 하위 검증만 완료로 표시한다.

## 위치 변경 — 2026-11-13

[완료 기준 변경](../../05_verification/quality_gate.md#2026-11-13-taskms-완료-기준-변경--human-결정)에 따라 이 Task는 라이브러리 완료나 일정 판단의 조건이 아니다. dot-logger는 범용 라이브러리이고 dot-probe는 첫 사용처다. 실사용처 적용은 프로젝트 마지막 단계에서 진행하며, 결과는 사용 사례 확인과 회귀 발견에 쓴다. 다른 Task가 실사용처 미적용을 이유로 열려 있지 않도록 MS-006에서 MS-007로 옮겼다. 다른 Task에서 넘어온 실사용처 잔여(TASK-004·012~017·019~021·023·027·028)도 이 Task가 소유한다.
