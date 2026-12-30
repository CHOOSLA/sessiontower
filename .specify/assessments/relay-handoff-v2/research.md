# Idea Research: Session Relay & Handoff v2

- **Slug**: relay-handoff-v2
- **Created**: 2026-12-30
- **Evidence confidence (overall)**: high

## Users & Demand

- `sessiontower v0.1.0`의 현재 릴레이는 타깃 에이전트에게 `sessiontower show <ref> --transcript`를 실행해 20,000자 단위 **모든 페이지**를 처음부터 끝까지 순서대로 읽으라고 지시한다. 긴 세션(수십만 자)에서는 타깃 에이전트가 첫 응답 전 수차례 셸 호출과 대량 토큰 소비를 겪는다. — [source: `crates/sessiontower-core/src/relay.rs`, `crates/sessiontower-core/src/transcript.rs`, `crates/sessiontower-core/locales/en.ftl`] (confidence: high)
- 타깃 에이전트가 제한된 샌드박스에서 실행될 때(예: Codex CLI의 워크스페이스 쓰기 샌드박스, Antigravity CLI의 표준 샌드박스), `sessiontower show`가 `~/.claude`, `~/.codex`, `~/.gemini/antigravity-cli` 등 워크스페이스 외부 경로를 읽어야 하므로 `Access is denied` 오류나 반복적인 권한 승인 프롬프트가 발생할 수 있다. — [source: `specs/001-session-relay/research.md` R6 및 로컬 실행 환경 관측] (confidence: high)
- 프로젝트 소유자가 실제 사용 중인 `ai-conversations` 스킬은 `--brief`(머리 정보, 첫 질문, 마지막 8개 메시지)로 핵심 맥락을 즉시 복원하고, 필요할 때만 `--last N` 또는 마크다운 파일로 본문을 더 읽는 2단계 방식의 효율성을 이미 검증했다. — [source: `~/.gemini/config/skills/ai-conversations/SKILL.md`] (confidence: high)
- 실제 멀티 에이전트 전환 계기는 사용량 한도 도달(Claude 5h/7d 쿼터), 교차 리뷰(second opinion), 계획 모델에서 실행 모델로 인계, 웹 AI나 IDE/원격 SSH 창으로 맥락 복사 등 다양하다. — [source: `Nextcloud/Dotfiles/.wezterm.lua`, 사용자 요구 확인] (confidence: medium)
- 현재 `relay` 명령과 피커는 추가 지시어 입력, 구간 발췌, 목적지 작업 폴더 변경, 클립보드/마크다운 내보내기를 지원하지 않으며, 지원 에이전트도 Claude Code, Codex CLI, Antigravity CLI 3종으로 고정되어 있다. — [source: `crates/sessiontower/src/cmd/relay.rs`, `crates/sessiontower-core/src/model.rs`] (confidence: high)

## Prior Art

- **내부 선행 (`sessiontower v0.1.0` R6)**: 단축 오프닝 메시지(최대 1,200자) + `<bin> show <agent>:<id> --transcript` 페이징(최대 20,000자) 구조를 채택했다. 파일 경로와 결정 사항 복원율은 높았지만 샌드박스 외부 경로 읽기 및 긴 세션 전 페이지 낭독 한계가 남았다. — [source: `specs/001-session-relay/research.md`] (confidence: high)
- **내부 선행 (`ai-conversations` 스킬 및 아카이브된 WezTerm 레거시)**: `resume_tui.py` + `handoff-rs`에서 3카드 인계 모달을 운영하다가 `sessiontower`로 통합 완료했다. `convo.py`의 `--brief` / `--last N` / `--stdout` 패턴은 비-LLM 환경에서도 높은 맥락 밀도를 제공한다. — [source: `~/.gemini/config/skills/ai-conversations/SKILL.md`, `C:/Users/cnckd/Dev/Archive/wezterm-resume-legacy-20261230/`] (confidence: high)
- **외부 참고 (`sessiontower`, `agent-deck`, `fast-resume`)**: 세션 탐색 및 관리 UX는 확립되었으나, 샌드박스 친화 인계 번들과 결정론적 맥락 슬라이싱은 여전히 차별화 포인트다. — [source: `https://github.com/CHOOSLA/sessiontower`, `https://github.com/asheshgoplani/agent-deck`, `https://github.com/angristan/fast-resume`] (confidence: medium)
- **외부 CLI 인계 생태계 (Gemini CLI, OpenCode, Aider)**:
  - **Gemini CLI**: 위치 인자 프롬프트로 대화형 시작, `-p`/`--prompt` 비대화형 시작, `--resume` 재개를 지원한다. — [source: `https://github.com/google-gemini/gemini-cli`] (confidence: high)
  - **OpenCode**: `opencode run`, `--file <path>` 파일 첨부, `--session` / `--continue` 세션 재개를 지원한다. — [source: `https://github.com/sst/opencode`] (confidence: medium)
  - **Aider**: `--message` 시작 프롬프트 및 `--file` 파일 첨부를 지원하지만, 자체 세션 스토어 대신 Git 커밋 및 `.aider.chat.history.md` 로그에 의존한다. — [source: `https://github.com/Aider-AI/aider`] (confidence: medium)
- **외부 핸드오프 도구 패턴**: `context-handoff`, `thepushkarp/handoff`, `context-auto-handoff` 등 대다수 도구가 전체 원본을 첫 프롬프트에 밀어 넣는 대신 구조화된 핸드오프 마크다운(`HANDOFF.md` 류)과 온디맨드 조회를 결합한다. — [source: `https://github.com/JustALearner101/context-handoff`, `https://github.com/thepushkarp/handoff`, `https://github.com/Ethualo/context-auto-handoff`] (confidence: medium)

## Market & Context

- 개발자들은 단일 AI 도구 대신 Claude Code, Codex CLI, Antigravity CLI, Gemini CLI, OpenCode, Aider 및 웹 AI를 작업 성격과 쿼터 상황에 따라 오간다.
- 현재 대안(수동 복사/붙여넣기, 에이전트별 별도 `/compact` 플러그인/MCP 설치)은 사전 설정 비용이 크고, 종료된 과거 세션을 다른 벤더 도구로 바로 넘기기 어렵다. — [ASSUMPTION] (confidence: medium)

## Data & Constraints

- **헌법 원칙 I (One Binary, Any Terminal)**: Python/Node/외부 런타임 없이 단일 바이너리로 동작해야 한다. — [source: `.specify/memory/constitution.md`] (confidence: high)
- **헌법 원칙 II (Agent Data Is Read-Only)**: 에이전트의 원본 세션 저장소는 수정, 재작성, 삭제할 수 없다. — [source: `.specify/memory/constitution.md`] (confidence: high)
- **헌법 원칙 III (Adapters Are Isolated and Fixture-Tested)**: 새 정식 어댑터는 익명화된 실제 포맷 픽스처와 테스트를 동반해야 하며, 미지의 레코드 유형은 무시하고 집계해야 한다. — [source: `.specify/memory/constitution.md`] (confidence: high)
- **헌법 원칙 IV (Instant by Budget)**: 1,000세션 웜 캐시 기준 첫 프레임 50ms 이하, 캐시된 미리보기 30ms 이하, 애니메이션 프레임 5ms 이하. — [source: `.specify/memory/constitution.md`] (confidence: high)
- **헌법 원칙 V (Local Only)**: 네트워크 요청, 텔레메트리, 외부 LLM API 호출 금지. 요약 및 번들링은 100% 로컬에서 결정론적으로 수행되어야 한다. — [source: `.specify/memory/constitution.md`] (confidence: high)
- **헌법 원칙 VI (One Core, Many Front-Ends)**: 모든 탐색, 마스킹, 번들링, 인계 로직은 `sessiontower-core`와 버전 관리되는 `--json` 계약에 집중한다. — [source: `.specify/memory/constitution.md`] (confidence: high)
- **헌법 원칙 VII (No Borrowed Brands)**: 제3자 로고나 마스코트를 번들링하지 않는다. — [source: `.specify/memory/constitution.md`] (confidence: high)
- **OS 명령줄 길이 제한**: Windows `cmd.exe` 8,191자, `CreateProcess` 32,767자 제약을 지켜야 하므로 인라인 오프닝 메시지는 짧게 유지해야 한다. — [source: `specs/001-session-relay/research.md` R6] (confidence: high)
- **비밀값 마스킹 경계**: 기존 정규식 기반 마스킹은 알려진 패턴을 가릴 뿐 미지의 비밀값을 100% 잡지 못하므로, 파일 내보내기나 클립보드 복사 시 사용자 안내와 정리(cleanup) 경로가 필수다. — [source: `crates/sessiontower-core/src/mask.rs`, `README.md`] (confidence: high)

## Evidence Against the Idea

- **어댑터 유지비 폭증 위험**: 정식 탐색 어댑터를 무리하게 늘리면 비공식 로컬 저장소 포맷이 바뀔 때마다(Constitution III 및 주간 drift CI) 픽스처와 파서 유지보수 부담이 선형 이상으로 증가한다. — [source: `.specify/memory/constitution.md`, `.github/workflows/drift.yml`] (confidence: high)
- **2키 즉시성 훼손 위험**: 넘기기 직전 지시어, 구간, 폴더, 내보내기 옵션을 강제 모달 단계로 넣으면 기존 `Tab -> 1` 2키 인계의 핵심 장점이 사라지고 사용 빈도가 떨어진다. — [ASSUMPTION] (confidence: high)
- **워크스페이스 오염 및 비밀값 잔류 위험**: 샌드박스 통과를 위해 프로젝트 디렉터리 안에 핸드오프 파일을 쓰면 `git status`가 더러워지거나 실수로 커밋될 위험이 있고, 반대로 OS 임시 폴더에 쓰면 엄격한 샌드박스 에이전트가 못 읽는 딜레마가 생긴다. — [source: `crates/sessiontower-core/src/relay.rs`, 샌드박스 실행 모델 분석] (confidence: high)
- **비-LLM 요약의 의미적 한계**: 헌법 원칙 V에 따라 `sessiontower`가 직접 LLM을 호출해 문장을 요약할 수 없으므로, 구조적 추출(메타데이터, 첫 목표, 도구/파일 흔적, 최근 N턴 원문)은 제공하되 의미론적 의사결정 요약은 여전히 받는 쪽 에이전트가 수행해야 한다. — [source: `.specify/memory/constitution.md` Principle V] (confidence: high)
- **클립보드 이식성 차이**: Windows, macOS, Linux(Wayland/X11/헤드리스 SSH) 간 클립보드 연동은 단일 순수 로직이 아니라 플랫폼별 예외와 폴백이 필요하다. — [ASSUMPTION] (confidence: medium)

## Gaps & Open Questions

- [NEEDS CLARIFICATION: 워크스페이스 내부 임시 파일(예: `.git/info/exclude` 대상 또는 전용 임시 경로) 생성 시 Git 저장소가 아닌 폴더와 다중 에이전트 동시 실행을 어떻게 다룰지?]
- [NEEDS CLARIFICATION: `Gemini CLI`, `OpenCode`, `Aider` 실제 로컬 설치본 및 최신 저장소 포맷을 이 머신에서 직접 확보해 픽스처를 만들 수 있는지?]
- [NEEDS CLARIFICATION: 웹 AI 붙여넣기용 내보내기의 기본 크기 한도(예: 12k/24k/전체)와 파일 저장 기본 경로를 어떻게 둘지?]

## Sources

- https://github.com/CHOOSLA/sessiontower (host: github.com, policy: allowlisted)
- https://github.com/asheshgoplani/agent-deck (host: github.com, policy: allowlisted)
- https://github.com/angristan/fast-resume (host: github.com, policy: allowlisted)
- https://github.com/google-gemini/gemini-cli (host: github.com, policy: allowlisted)
- https://github.com/sst/opencode (host: github.com, policy: allowlisted)
- https://github.com/Aider-AI/aider (host: github.com, policy: allowlisted)
- https://github.com/JustALearner101/context-handoff (host: github.com, policy: allowlisted)
- https://github.com/thepushkarp/handoff (host: github.com, policy: allowlisted)
- https://github.com/Ethualo/context-auto-handoff (host: github.com, policy: allowlisted)
- 로컬 저장소: `.specify/memory/constitution.md`, `specs/001-session-relay/research.md`, `crates/sessiontower-core/src/relay.rs`, `crates/sessiontower-core/src/transcript.rs`, `~/.gemini/config/skills/ai-conversations/SKILL.md`
