# Decision: Session Relay & Handoff v2

- **Slug**: relay-handoff-v2
- **Decided**: 2026-12-30
- **Verdict**: go
- **Artifacts reviewed**: intake.md | research.md | problem.md | concept.md

## Scorecard

| Criterion | Rating | Justification |
|-----------|--------|---------------|
| Problem validity | strong | `v0.1.0` 릴레이의 샌드박스 외부 경로 읽기 차단과 긴 대화 전 페이지 순차 열람 비효율이 실제 코드와 실행 환경에서 확인됨. |
| Evidence strength | strong | `relay.rs`, `transcript.rs`, `specs/001-session-relay/research.md`, 소유자의 `ai-conversations` 워크플로, 외부 핸드오프 선행 사례로 뒷받침됨 (`high`). |
| Value vs. inaction | strong | 인계 실패와 초기 컨텍스트 지연을 없애고 지시어, 구간, 폴더 제어 및 웹/IDE 내보내기까지 한 흐름으로 묶어 `sessiontower`의 핵심 가치를 크게 강화함. |
| Feasibility / appetite | strong | 기존 3종 검증 에이전트에 집중한 Option B(`medium`, 1~3주)는 단일 바이너리 안에서 단계적 MVP(US1~US4)로 구현 가능함. |
| Strategic fit | strong | 헌법 원칙 I~VII(단일 바이너리, 원본 읽기 전용, 로컬 전용, 단일 코어/계약, 성능 예산, 픽스처 기반 품질 게이트)을 모두 충족함. |
| Risk posture | strong | 미검증 신규 에이전트 어댑터를 범위 밖으로 분리하고 `.git/info/exclude` 자동 등록, TTL/개수 자동 정리, 읽기 전용 폴백, 기본 2키 유지 원칙으로 주요 위험을 통제함. |

## Verdict & Rationale

**Verdict: go**

평가표의 6개 기준 모두 `strong`으로 충족되었다. `v0.1.0`에서 확인된 샌드박스 차단과 긴 세션 낭독 문제를 근본적으로 해결하면서도, 사용자 결정에 따라 미검증 신규 에이전트(`OpenCode`, `Aider` 등)는 보류하고 기존 `Claude Code`, `Codex CLI`, `Antigravity CLI` 3종(이미 `Gemini` 워크플로 포함)에 집중함으로써 스코프와 유지보수 위험을 현실적으로 통제했다.

## If go - Handoff to `/speckit-specify`

- **Problem**: `sessiontower`에서 세션을 넘길 때 샌드박스 경로 차단과 전체 페이지 낭독으로 인계가 지연 또는 실패하며, 추가 지시어, 전달 구간, 작업 폴더 제어와 웹/IDE용 내보내기 수단이 없다.
- **Chosen approach**: Option B - 2키 즉시성을 유지한 샌드박스 친화 2계층 핸드오프 워크벤치 (`BRIEF.md` + `TRANSCRIPT.md` 번들, 선택형 프리릴레이 조작, 클립보드/마크다운 내보내기).
- **In scope / out of scope**:
  - In scope: 워크스페이스 내부 `.sessiontower/handoff/<bundle-id>/` 2계층 비밀값 마스킹 번들 생성, `.git/info/exclude` 로컬 제외 가드 및 자동/수동 정리, 비-Git/읽기 전용 폴더 폴백, 기본 2키(`Tab -> 1..3`) 유지 + 선택형 한 줄 지시어/구간 선택/실행 폴더 전환, 클립보드 복사(원격 SSH 폴백 포함) 및 마크다운 파일 내보내기, CLI 및 `--json` 계약 확장, 5개 언어(`en`, `ko`, `ja`, `zh`, `es`) 및 스크린리더 모드 동기화.
  - Out of scope: 외부/로컬 LLM API 호출 요약, IDE 비공개 저장소 파싱, 기기 간 클라우드 동기화, 기본 2키 경로의 필수 입력 단계화, 미검증 추가 에이전트(`OpenCode`, `Aider` 등) 어댑터 및 커스텀 타깃 템플릿.
- **Success metrics**: 타깃 에이전트 초기 문맥 로드 시 외부 홈 경로 권한 실패 `0건`, 초기 요약 응답까지 필수 읽기 `1파일`, 기본 인계 키 입력 `2회 이하`, 클립보드/파일 내보내기 `1회 동작`, Git 저장소 스테이징 후 `git status --porcelain` 무변경, 1,000세션 성능 예산(50ms / 30ms / 5ms) 유지.
- **Carried-forward open questions**: 세부 TUI 보조 단축키 배치, 번들 기본 보관 기간(TTL)/최대 개수, 클립보드 기본 크기 상한 및 기본 포함 구간.
