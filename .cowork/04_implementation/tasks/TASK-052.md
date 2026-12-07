# TASK-052 — MS-013 단계 4: 전송 스위치·표시·heartbeat·End frame

| 항목 | 값 |
|---|---|
| Intent / Milestone | INT-001 / [MS-013](../milestones/MS-013.md) 단계 4 |
| Story | US-003·004 |
| 요구사항 | FR-023 — [TC-015](../../05_verification/test_case.md#tc-015--출력-구성네트워크-전용전송-스위치) 4단계 |
| 설계 | MS-013 §5.6·§6 wire·client 행·§8.1 FR-023 행 |
| ADR | [ADR-019](../../03_design_artifacts/adrs/ADR-019_transmission_switch_wire.md) |
| 담당 | AI |
| 상태 | **In Progress**(2026-12-07 착수) |
| 마지막 갱신일 | 2026-12-08 |
| 다음 액션 | REV-092 3차 재확인(다음 세션, 새 리뷰 세션 지정) → Pass면 S1 Done → S2 |
| 의존 | TASK-050(필수)·TASK-051(순서) |
| 예상 소요 | 4.5~5.5 인일(TASK-048 S6 재산정 2026-11-29: host CAS 틈 결정적 훅 4곳·receipt 게시 순서·취소 셀 정리 — EV-140) |

## 작업 단계

| 단계 | 목표 | 종료 상태 | 상태 |
|---|---|---|---|
| S1 | 스위치 API·명령 셀 | API §25.4. `set_output_enabled`·`output_state`·`switch_status`, `SwitchReceipt`·`SwitchError`·`CommandId`·`SwitchStatus`, 명령 셀 CAS·명령 자리 5·이력 8, epoch 마지막 게시, `host_exited` 종결. 명령 결과표 경로별 시험 Green. spike에서 넘긴 것(EV-140, REV-084): host 쪽 결정적 훅 4곳(판정 뒤 자기 CAS 직전·커밋 직후·epoch 게시 직전·직후)의 경합 시험, receipt는 상태 CAS·epoch 게시 전에 Release 기록, 취소된 셀 큐 정리, **처리 자리 → 이력 이관 중 `switch_status`에 공백 없음**(이력 먼저 — RV-272) | **구현 Done, REV-092 3차 재확인 대기**(2026-12-08, 최초·1·2차 Conditional 조치 — RV-336~348 13건, main push) — `logger/switch.rs`(명령 셀·큐 4 + 처리 중 1·이력 8·호출자 대기), host 턴 사이 처리·`host_exited`(`host_main`), dispatcher `taken + 1` 경계, control 예산, 옵션 파일 `enabled` 키, [API §25.4](../../03_design_artifacts/interface_contract.md#254-전송-스위치-task-052-단계-4) 초안. 시험: `switch_tests.rs` 15개(결과표 경로별·결정적 훅 5곳·경합 3,000회 × 2) + facade 5개 + 옵션 파일 1개, 돌연변이 7종 모두 검출, 표면 52/60, 두 Rust 각 935 Pass, [EV-159](../../05_verification/verification_evidence.md#ev-159). ③ 제어 영역 자리 수는 S2에서(지금은 판정 자리 + 시험 훅). [REV-092](../../05_verification/reviews/REV-092_REQUEST.md) 요청 |
| S2 | 링 제어 영역·hub fence | 제어 영역 K = 4·일련번호 공유, 표시 fence(Gap 먼저 닫기·멀티 chunk 사이 없음), 구독 가입 fence·초기 표시, 구독 큐 제어 자리·`MarkerOverflow`, 유휴 heartbeat(H3) | Planned |
| S3 | wire | 구독 요청 `epoch_markers`·응답 지원 표시, 새 frame 3종, End 수치, End·ACK·EOF 순서, 최악 표시 인코딩 길이 시작 검증. `check-remote-protocol.py` 갱신 | Planned |
| S4 | client | `epoch_markers(..)`, `RemoteEvent::Epoch`·`End`, `EndReason`, Q7 `#[non_exhaustive]`(`RemoteEvent`·`ClientError`·`EndReason`, 저장소 안 `_` 팔 6곳 — API §25.2, 2026-11-29 Human 승인), ACK 실패 원인 보관, 구독 상태 `Open`/`AckGone`/`Ended`/`Failed`(`next`·`handoff`·`flush`·`acknowledged`), `ack_unknown` 확정 경계, `AckGone` 기한·호출 기한. §5.6 wire 시험 목록 Green | Planned |
| S5 | 호환·마감 | wire 호환 행렬(옛·새 client × 옛·새 서버 × Off/Preferred/Required), 외부 소비자 검증, 공개 표면 gate, CHANGELOG, 두 Rust 회귀·Clippy·feature·Miri·CI, EV, 독립 리뷰 | Planned |

## Human 확인 필요 사항

- 이 Task가 끝나면 0.2.0-alpha(「DB 조합 미포함」)를 낼지 MS-010과 함께 결정한다(H).

## 완료 기준

- [ ] FR-023 수락 시험·wire 호환 행렬 Pass.
- [ ] 표면 gate·외부 소비자·CI Pass, 독립 리뷰 Pass, EV.
