# TASK-070 — `continuous` 출력에도 미리 동기화를 켜는 옵션 (이월 B3)

| 항목 | 값 |
|---|---|
| Intent / Milestone | INT-001 / MS-011 |
| 요구사항 | 유실 방지, 채택 편의 |
| 담당 | AI |
| 상태 | In Progress(S2) |
| 마지막 갱신일 | 2026-12-29 |
| 다음 액션 | S2 |
| 의존 | TASK-068. TASK-069 S2가 이 옵션을 기다린다 |
| 시한 | 다음 버전을 내기 전 |

2026-12-29 Human: 「응, 기본 꺼진 옵션으로 추가하는 걸로 전해줘」. 정해진 것은 다섯 가지다: 기본은 꺼짐(끄면 지금과 같다), `ring`은 그대로 항상 켜짐, Linux가 아닌 곳에서 켜면 조용히 무시하지 않고 알림, 설명서에 안내하고 옛 안내도 고침, 이름은 후보를 보고 Human이 정함.

2026-12-29 Human: 「응, sync_ahead로 해줘」 → 이름은 `sync_ahead`.

## 푸는 문제

`continuous`만 쓰는 로거는 `sync_every`가 길고 기록이 크면 한 번의 동기화가 오래 걸려 그사이 칸이 바닥나고, 기록이 `Capacity`로 거절된다. `ring` 출력이 있는 로거는 디스크 스레드가 1 MiB마다 미리 동기화해서 이 거절이 없다. 같은 스레드를 `continuous`에서도 켤 수 있게 한다.

[측정](../../05_verification/perf_runs/b3-2026-12-29/notes.md)(시제품, 64 KiB 100 MB/s, `sync_every` 1초, 칸 64개, SSD, Linux): 거절 약 2% → 0, 프로세스 CPU는 코어 하나의 19% → 26%, 메모리 +256 KiB, 스레드 하나.

## 설계안

### 두는 곳: `Budget`

디스크 스레드는 **로거마다 하나**이고 그 로거의 모든 파일 출력을 돕는다. 출력마다 켜는 옵션(`Retention::continuous(..)` 뒤에 붙이기)으로 만들면 하나만 켰는데 다른 출력까지 켜져 설정이 사실과 달라진다. 이 거절을 만드는 `sync_every`와 스레드 · CPU를 정하는 `io_threads` · `worker_cpus`도 `Budget`에 있다.

코드는 `Budget::new().sync_every(..).sync_ahead(true)`, 설정 파일은 `[budget]`의 `sync_ahead = true`. `bool`을 받는 것은 뒤에 합친 설정이 앞의 `true`를 `false`로 되돌릴 수 있어야 하기 때문이다.

### 이름

| 후보 | 읽히는 뜻 | 장점 | 걸리는 점 |
|---|---|---|---|
| **`sync_ahead`**(채택) | 정해진 동기화보다 앞서 동기화한다 | `sync_every`와 나란히 읽힌다. 코드 안의 이름(`SyncAhead`)과 같다 | 처음 보면 무엇에 앞서는지 설명을 한 줄 읽어야 한다 |
| `write_ahead` | 미리 내보낸다 | 낱말이 익숙하다 | 데이터베이스의 write-ahead log(WAL)로 오해하기 쉽다. 그런 보장은 없다 |
| `disk_thread` | 디스크 스레드를 둔다 | 드는 것(스레드 하나)이 이름에 보인다. 스레드 이름 `dot-logger-disk`와 같다 | 왜 켜는지 보이지 않는다. `ring`에는 늘 있어 `false`가 사실과 어긋나 보인다 |

### 동작

| 구성 | 켰을 때 |
|---|---|
| Linux, `continuous`만 | 디스크 스레드 하나. 1 MiB마다 미리 동기화하고, 다 쓴 파일의 동기화와 이름 바꾸기도 맡는다(`ring` 로거와 같은 일) |
| Linux, `ring`이 하나라도 있음 | 지금과 같다. 이미 켜져 있어 더 드는 것이 없다. `false`를 주어도 끄지 않는다(rustdoc에 적음) |
| Windows · macOS | 할 일이 없으므로 스레드도 메모리도 더하지 않는다. 시작은 되고 `PlanWarning::NoSyncAhead`와 `Health::sync_ahead = Some(false)`로 알린다 |
| 파일 출력 없음(네트워크 전용) | 위와 같다 |

- **알리는 곳이 둘인 까닭:** 계획의 경고는 `plan()`을 부른 사람만 본다. `Health::affinity`(요청하지 않음 `None`, 적용됨 `Some(true)`, 적용 못 함 `Some(false)`)와 같은 모양을 쓴다. 시작을 거절하지 않는 것은 한 설정을 여러 OS에서 쓸 수 있게 하기 위해서다.
- 스레드를 만들지 못하면 지금의 `ring`처럼 `start()` 오류다.
- 켜면 `ring` 로거와 같은 성질도 따라온다: 강제 종료 뒤 `.active`가 출력마다 다섯 개까지 남을 수 있고(전에는 하나), 디스크가 밀리면 동기화 확인이 늦어질 수 있다. rustdoc에 적는다.
- 두 쓰기 경로와 예산 계산이 스레드의 있고 없음을 따로 판단하고 있다(세 곳). 판단을 함수 하나로 모은다.

## 작업 단계

| 단계 | 할 일 | 종료 상태 | 상태 |
|---|---|---|---|
| S1 | 설계안과 이름 | Human이 이름을 정함 | Done(2026-12-29) |
| S2 | 구현(실패 시험 먼저) | 아래 시험이 통과. 끈 구성의 `Plan` 골든과 속도 검사(`check-slowdown.py`)가 그대로. 로컬 전체 검사 | In Progress |
| S3 | 제품 코드로 다시 재고 문서 | 위 조건의 거절 0을 두 묶음에서 확인. 작은 기록에서 켤 때의 CPU와 처리량도 잰다. 계약 §18.4 · ADR-012 §4 · CHANGELOG · 설정 안내 · 맞지 않는 옛 안내(`Budget::sync_every` rustdoc, CHANGELOG 0.2.0의 Known issues, 릴리즈 노트 K15 · R23)를 고침 | Planned |
| S4 | 독립 리뷰, Linux와 Windows CI, develop 머지 | Pass, Human 승인 | Planned |

S2의 시험: `continuous`만 있는 로거에서 켜면 두 쓰기 경로 모두 미리 동기화가 일어남(Linux) / 끄면 스레드가 없음 / 메모리가 켤 때만 256 KiB 늚 / `ring`과 함께면 더 늘지 않음 / Linux가 아니거나 파일이 없으면 경고와 `Some(false)`, 메모리 그대로 / 뒤 설정의 `false`가 앞의 `true`를 덮음 / 설정 파일의 키와 `explain()`의 출처.

## 하지 않는 것

- 기본값을 켜거나 프리셋이 대신 켜지 않는다(Human 결정).
- Windows · macOS에 미리 동기화를 새로 만들지 않는다.
- 1 MiB 간격을 설정으로 열지 않는다. 바꿀 근거가 될 측정이 없다.
