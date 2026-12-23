# 윈도우 측정 요청 — 네트워크 출력 유실 (TASK-060)

받는 쪽은 메인 PC(Windows)에서 여는 Claude 세션이다. 작성: 리눅스 개발 세션 `413dc19e`, 2026-12-23. 사용자 지시: 「로거 메인인 클로드는 윈도우에서 한번 테스팅 진행해볼래?」

## 알고 싶은 것
4 KiB 73,500건/s 네트워크 전용에서
1. client 읽기 양보 수정(`28647dec`)이 윈도우에서도 유실을 줄이는가.
2. 수신 창 128건과 256건의 차이가 윈도우에서도 나는가.
3. 시작 뒤 첫 1초의 유실이 윈도우에서도 나는가.

리눅스 결과는 [TASK-060](../../../04_implementation/tasks/TASK-060.md) 「S2b」에 있다. 윈도우에서 다르게 나와도 그대로 적는다.

## 준비
- 브랜치 `feature/task-060-harness-windows`. Rust 1.96.0(`rust-toolchain.toml`)과 Visual Studio C++ 빌드 도구(MSVC, Windows SDK)가 필요하다.
- 하네스의 윈도우 지원은 리눅스에서 **타입 검사만** 했고 윈도우에서 실행한 적이 없다. 먼저 `cargo test --locked -p dot-logger-throughput` 와 5초 실행 한 번으로 도는지 본다. 안 돌면 고치되 바꾼 것을 보고한다.
- 윈도우에서는 `--mode net` 만 된다. 스레드별 CPU 시간은 나오지 않는다.

## 측정
1. 수정 뒤: `cargo build --release --locked -p dot-logger-throughput` → 실행 파일을 `new.exe` 로 복사.
2. 수정 전: `git show 8b5b5b5d:crates/dot-logger-client/src/transport.rs` 의 내용으로 그 파일만 바꿔 다시 빌드 → `old.exe` 로 복사 → 파일을 원래대로 되돌린다. PowerShell 5.1의 `>` 는 UTF-16으로 저장하니 `git checkout 8b5b5b5d -- <파일>` 을 쓴다. 빌드가 실패하면 예전 실행 파일로 재지 않는다.
3. 아래 넷을 번갈아 5바퀴, 한 번에 하나씩:

       old.exe --mode net --profile size:4096 --rate 73500 --seconds 20 --ack-window 128 --window-mib 1
       new.exe (같은 인자)
       old.exe ... --ack-window 256 --window-mib 2
       new.exe (같은 인자)

   모두 약 8분, 디스크 쓰기는 결과 JSON뿐이다. 재는 동안 그 PC에서 빌드 · 게임 등 무거운 일을 하지 않는다.
4. 결과에서 볼 것: `clients[0].gap_events` · `gap_records`, `rt.refused`, `rt.by_class[0].late_max_ms`, `clients[0].seq[0].hole_ranges`(앞 16개 구간. 번호 / 73,500 = 대략의 시각). `queues.samples` 의 `gap` 은 1초 간격 누적값이라 첫 1초와 그 뒤를 가를 때 쓴다.
5. 조건도 적는다: CPU, 윈도우 버전, 전원 관리 옵션(`powercfg /getactivescheme`). 전원 설정은 바꾸지 않는다.

## 보고
이 폴더에 `runs.jsonl`(실행별 한 줄: 바퀴 · old/new · 창 · 첫 1초 유실 · 그 뒤 유실 · 횟수 · 거절 · 생성 지연)과 `report.md`(결론, 표, 조건, 확인 못 한 것)를 만들어 이 브랜치에 커밋 · 푸시한다. PC 이름 · 사용자 이름은 넣지 않는다. 회차마다 흔들림이 크니 5회 값을 모두 적는다. 제품 코드는 고치지 않는다.
