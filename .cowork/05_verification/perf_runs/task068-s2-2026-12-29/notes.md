# TASK-068 S2 — 속도 저하 검사가 잡는 것

`scripts/check-slowdown.py`의 출력(`.txt`)이나 회차마다의 값(`.jsonl`). `same`과 `revived`는 둘 다, `history`와 `60-instructions`는 값만, `v0.2.0`은 출력만 있다. 2026-12-29, 이 PC(RT 커널, `powersave`).

| 파일 | 기준 → 대상 | 결과 |
|---|---|---|
| `same` | `749a490d` → 같은 코드 | 느려진 것 없음 |
| `revived` | `749a490d` → 읽는 쪽(`query/`)만 `290d91f7`의 것 | 느려짐 |
| `history` | `593ce19a`(바로 쓰는 경로가 생기기 전) → `290d91f7`(TASK-067 전) | 느려짐: SSD의 스레드 여덟 |
| `60-instructions` | `749a490d` → 호출마다 `black_box` 60번을 더함 | 느려짐: 부른 스레드의 명령 수 |
| `v0.2.0` | v0.2.0 → `749a490d` | 4 KiB 재생 호출의 p99. 이 판은 읽은 바이트에 따로 한계(5%)를 두던 때의 것이라 `bytes`도 걸려 있다. 지금은 횟수와 합쳐 본다 |

`v0.2.0.txt`와 `60-instructions`는 `read_cost`를 넣기 전의 판으로 쟀다.
