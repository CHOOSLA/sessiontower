# Idea Intake: Session Relay & Handoff v2

- **Slug**: relay-handoff-v2
- **Created**: 2026-12-30
- **Source**: pasted text + repository codebase (`crates/sessiontower-core/src/relay.rs`, `crates/sessiontower-core/src/transcript.rs`, `specs/001-session-relay/`)
- **Type**: improvement

## Idea (as captured)

> "이제 다시 spec-kit을 작성해서 ai 세션을 다른 곳으로 넘기는 곳에 대해서 한번 더 자세히 작업해보자"

후속 범위 확인에서 선택된 4개 축:
1. "전달 맥락 고도화 및 샌드박스 장벽 해소: 전체 페이지 낭독 대신 핵심 요약/최근 턴 우선 전달 및 타깃 에이전트 샌드박스 권한 막힘 없이 읽히는 핸드오프 번들 방식"
2. "넘길 때 지시사항 및 구간 지정: 피커나 미리보기에서 한 줄 지시어(예: 이 계획대로 구현해줘) 추가, 최근 N턴 또는 특정 턴부터 골라 넘기기"
3. "클립보드 및 마크다운 내보내기: 로컬 CLI뿐 아니라 웹 AI(ChatGPT, Claude Web, Gemini)나 IDE, 원격 창에 바로 붙여넣을 수 있는 인계 문서 복사/저장"
4. "타깃 에이전트 및 폴더 확장: Gemini CLI, OpenCode, Aider 등 지원 에이전트 추가 또는 넘길 작업 폴더 변경 지원"
5. 우선순위 응답: "3개다 전부 일단 작성부터하자" (탐색 트랙 `speckit-assess`부터 순차 진행)

## Restated

현재 `sessiontower v0.1.0`의 단순 명령 전달형 릴레이(`sessiontower show <ref> --transcript` 전 페이지 순차 열람)를 개선하여, 샌드박스 환경에서도 권한 차단 없이 핵심 맥락이 즉시 전달되고 넘기기 직전 지시사항/구간/작업 폴더를 선택하며 웹 AI 및 추가 에이전트로도 확장할 수 있는 차세대 인계(handoff) 경험으로 발전시키자는 제안이다.

## Origin & Context

- **Raised by**: 프로젝트 소유자 (`CHOOSLA`)
- **Trigger**: `sessiontower v0.1.0` 정식 배포(GitHub Releases, Homebrew, Scoop, crates.io, winget PR 등록) 및 WezTerm `Alt+Shift+N` 기본 런처 교체 완료 직후, 핵심 차별 기능인 "AI 세션을 다른 곳으로 넘기기" 영역을 Spec Kit으로 정밀 재설계하려는 요청.

## First-Glance Unknowns

- [NEEDS CLARIFICATION: 샌드박스 친화 핸드오프 번들을 파일로 떨어뜨릴 때 프로젝트 워크스페이스 내부(git 미추적/제외 경로)에 둘지, OS 임시 폴더와 인라인 프롬프트를 조합할지, 그리고 민감 정보가 남는 파일의 수명/정리 기준을 어떻게 정할지?]
- [NEEDS CLARIFICATION: 헌법 원칙 V(외부 네트워크 및 LLM 호출 금지) 하에서 "핵심 요약"을 어디까지 결정론적 구조 추출(목표 질문, 작업 파일 흔적, 최근 N턴 원문)로 정의할지?]
- [NEEDS CLARIFICATION: 추가 에이전트(Gemini CLI, OpenCode, Aider 등)를 모두 세션 탐색/재개/인계가 되는 정식 어댑터로 넣을지, 아니면 일부는 인계 목적지 전용 사용자 정의 타깃으로 분리할지?]
- [NEEDS CLARIFICATION: 지시사항 입력, 구간 지정, 폴더 변경 같은 사전 제어 기능을 추가하면서 기존 `Tab -> 번호` 2키 즉시 인계 흐름의 속도를 어떻게 해치지 않을지?]
- [NEEDS CLARIFICATION: 클립보드 복사 및 마크다운 내보내기가 웹 AI(ChatGPT, Claude Web, Gemini), IDE, 원격 SSH 환경 각각의 붙여넣기 크기 제한 및 서식 요구에 어떻게 맞을지?]
