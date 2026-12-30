# 한국어. 키는 en.ftl 과 같고, 빠진 키는 하나씩 영어로 대신 나옵니다.
# 명령어·설정 키·파일 이름은 번역하지 않습니다.

untitled = (제목 없음)
diverged-marker = 갈라진 사본
masking-failed = 설정한 비밀값 가리기 규칙을 불러오지 못했습니다.
search-no-match = 맞는 세션이 없습니다.
resume-not-found = { $reference } 에 맞는 세션이 없습니다.
resume-ambiguous = { $reference } 에 맞는 세션이 여러 개입니다. 에이전트 이름을 붙인 더 긴 참조를 쓰세요.
resume-diverged = 이 세션의 사본들이 서로 갈라져 있어 이어 가기를 멈췄습니다.
resume-unavailable = { $agent } 을(를) 쓸 수 없습니다. 설정된 명령이 설치되어 있는지 확인하세요.
resume-io = 세션을 이어 가지 못했습니다. { $detail }
resume-home = 원래 폴더가 없어서 { $folder } 에서 이어 갑니다.
resume-copied = Claude 대화 기록의 사본을 { $path } 에 두었습니다.
resume-updated = { $path } 에 있던 예전 Claude 대화 기록 사본을 새로 고쳤습니다.

doctor-installed = 설치됨
doctor-unavailable = 쓸 수 없음
doctor-agent = { $agent } ({ $installed }) · 세션 { $sessions }개 · 경고 { $warnings }개 · { $root }
doctor-warning = 설정 경고 · { $detail }
config-unreadable = { $path } 을(를) 읽을 수 없습니다({ $detail })
config-invalid-toml = 설정이 올바른 TOML 이 아니어서 기본값을 씁니다: { $detail }
config-not-table = { $path }: 테이블이어야 합니다
config-unknown-agent = { $path }: 모르는 에이전트입니다
config-unknown-section = { $path }: 모르는 섹션입니다
config-unknown-key = { $path }: 모르는 키이거나 값이 잘못되어 무시합니다
config-untranslated = ui.language: `{ $lang }` 번역이 없어 영어로 표시합니다
config-typed-key = { $path }: `{ $key }` 은(는) 입력되는 글자라 필터에 들어가므로 기본값 `{ $default }` 을(를) 그대로 씁니다
config-fixed-key = { $path }: `{ $key }` 은(는) 종료나 이동에 예약된 키라 기본값 `{ $default }` 을(를) 그대로 씁니다
config-duplicate-key = { $path }: `{ $key }` 은(는) 이미 { $other } 에 지정되어 있어 기본값 `{ $default }` 을(를) 그대로 씁니다
config-bad-regex = relay.extra_secret_patterns: `{ $pattern }` 은(는) 올바른 정규식이 아니어서 건너뜁니다
config-relay-range = { $path }: { $value } 값이 범위 ({ $min }..{ $max }) 를 벗어나 기본값 { $default } 을(를) 사용합니다
error-session-id = 세션 ID 에 에이전트 세션 ID 에는 없는 문자가 들어 있습니다.
error-copy-changed = 복사하는 동안 Claude Code 대화 기록이 바뀌었습니다. 다시 해 보세요.
error-copy-destination = { $path } 이(가) 일반 파일이 아니어서 복사할 수 없습니다.
error-command = 명령 `{ $command }` 이(가) 비어 있거나 따옴표가 닫히지 않았습니다.
error-program-missing = PATH 에서 { $program } 을(를) 찾지 못했습니다.
error-batch-file = { $program } 은(는) 배치 파일이라 이 인수를 그대로 받을 수 없습니다. [launch] 에서 use_shell = true 로 두거나, 명령을 에이전트의 .exe 로 바꾸세요.
doctor-color = 색 경고 · { $agent } 의 색 { $color } 은(는) 배경 { $background } 대비 { $ratio }:1 이라(4.5:1 필요) 기본 색으로 표시합니다
doctor-paths = 캐시 { $cache } · 상태 { $state }
doctor-launch = 지난 실행 · 첫 화면 { $first } ms · 새로 고침 { $refresh } ms · 대기 메모리 { $rss } MB
doctor-preview = 지난 미리보기 · 처음 { $first } ms · 대화 기록 { $bytes } 바이트 · 캐시 { $cached } ms
doctor-picker = 지난 카드 화면 · 가장 느린 그림 프레임 { $frame } ms

tui-no-agents = 에이전트도 세션도 찾지 못했습니다. sessiontower doctor 로 설정된 위치를 확인하세요.
tui-no-sessions = 보여 줄 세션이 없습니다.
tui-terminal-required = 세션 목록은 대화형 터미널에서만 열립니다. 일반 출력은 sessiontower list 를 쓰세요.
tui-error = 세션 목록을 열지 못했습니다. { $detail }
tui-refresh-failed = 백그라운드 새로 고침이 세션 목록을 돌려주기 전에 끝났습니다.
tui-search-title = 검색
tui-search-placeholder = 제목, 폴더(dir:), 에이전트(agent:), 내 메시지 검색…
tui-sessions-title = 세션 목록
tui-agent-all = 전체
tui-refreshing = 새로 고침 중…
tui-warnings-badge = ! 일부 기록 건너뜀 (doctor)
tui-scope-all = 모든 폴더
tui-scope-here = 현재 폴더: { $folder }
tui-action-resume = 이어 열기
tui-action-relay = 다른 AI로 넘기기
tui-action-new = 새 세션
tui-action-agent = 에이전트
tui-action-folder = 현재 폴더
tui-action-preview = 미리보기
tui-action-focus = 채팅 스크롤
tui-action-lang = 언어
tui-action-scroll = 스크롤
tui-action-page = 페이지
tui-lang-badge = 한글
tui-action-back = 목록으로
tui-action-quit = 닫기
tui-preview-focused = 미리보기 [스크롤]
tui-preview-loading-full = 이전 대화 불러오는 중…
tui-preview-latest = 최신
tui-preview-wheel = 휠
tui-preview-actions = { $resume }: { $agent } 이어 열기   { $relay }: 다른 AI로 넘기기
tui-preview-diverged = ! 갈라진 사본 - 이어 열기 불가, { $relay } 넘기기 가능
tui-preview-turns = { $count }턴
tui-preview-clipped = … 위 내용 생략 (마우스 휠 / Alt+↑ 이전 대화)
tui-preview-capped = … 이전 대화 생략됨 - 전체 보기: sessiontower show { $ref } --transcript
tui-time-now = 방금
tui-time-minutes = { $count }분 전
tui-time-hours = { $count }시간 전
tui-time-days = { $count }일 전
bench-missing-open = 벤치마크 스크립트는 open 으로 시작해야 합니다.
bench-invalid = 잘못된 벤치마크 단계 · { $step }
bench-with-command = 벤치마크 스크립트는 하위 명령 없이 써야 합니다.
bench-refresh-timeout = 벤치마크가 세션 새로 고침을 기다리다 시간을 넘겼습니다.
bench-cached-count = 새로 고침 전 캐시 세션 { $expected }개를 기대했는데 { $actual }개였습니다.
brief-header =
    { $agent } · { $title } · { $id }
    { $cwd }
    { $first } → { $last } · 사용자 턴 { $turns }개
brief-unknown = —
brief-user = 사용자
brief-assistant = 에이전트
brief-tool = 도구
brief-io = 세션 미리보기를 읽지 못했습니다. { $detail }
brief-title = 미리보기
brief-loading = 최근 턴을 불러오는 중…
brief-empty = 미리 볼 턴이 없습니다.
brief-unavailable = 세션 미리보기를 쓸 수 없습니다.
bench-preview-failed = 선택한 미리보기가 그려지지 않았습니다.
bench-preview-timeout = 벤치마크가 미리보기를 기다리다 시간을 넘겼습니다.

# 받는 에이전트는 이 메시지의 언어로 답합니다. 500자 이하로 유지합니다.
relay-opening =
    { "[" }sessiontower] { $agent } 에서 하던 대화 { $identity } 를 이어서 해 줘.
    먼저 이 명령으로 대화를 불러와: { $load }
    대화가 페이지로 나뉘어 나오니 모든 페이지를 읽어 줘(각 페이지 끝에 다음 페이지 명령이 있어).
    그다음 무엇이 정해졌고 다음에 할 일이 무엇인지 몇 줄로 말해 주고, 거기서부터 이어 가 줘.
    명령을 실행할 수 없으면 짐작하지 말고 그렇다고 말해 줘.
relay-identity = "{ $title }"({ $id }, 폴더: { $folder })
relay-identity-no-folder = "{ $title }"({ $id })
relay-identity-id-only = { $id }
relay-opening-pwsh = PowerShell 에서는 따옴표로 감싼 경로 앞에 & 를 붙여.
relay-opening-bundle =
    { "[" }sessiontower] 내 { $agent } 대화 { $identity } 를 이어서 해 줘.
    먼저 이 인계 요약 파일을 한 번만 읽어 줘(알려진 비밀값은 마스킹됨): { $brief }
    이전 맥락이나 잘린 턴의 전체 내용이 필요할 때만 다음 파일을 검색하거나 읽어 줘: { $transcript }
relay-opening-bundle-note = 사용자 지시사항: { $note }
relay-opening-bundle-note-pointer = BRIEF.md 상단의 "Steering instruction" 아래에 있는 사용자 지시사항을 읽어 줘.
relay-opening-bundle-closing = 그다음 결정된 내용과 다음 할 일을 몇 줄로 요약하고 이어서 진행해 줘.
relay-note-truncated = 참고: 지시사항이 300자를 넘어 인라인에서 잘렸습니다.
relay-staging-fallback = 안내: 번들 스테이징이 대체 경로로 전환되었습니다({ $reason }).
relay-rollback-partial = 경고: { $path } 의 번들을 완전히 정리하지 못했습니다. 직접 삭제하거나 sessiontower relay --clean 을 실행하세요.
relay-clean-summary = 번들 { $removed }개 삭제, 없는 항목 { $pruned }개 정리, 남은 항목 { $remaining }개, 미검증 건너뜀 { $skipped }개.
doctor-handoff-bundles = 인계 번들: 활성 { $active }개, 만료 삭제 { $expired }개, 루트 { $roots }개, 미검증 건너뜀 { $skipped }개, 손상 백업 { $backups }개
relay-session-name = relay: { $title }
relay-unsafe-path = 이 프로그램의 경로에 모든 셸에서 안전하게 감쌀 수 없는 문자가 있습니다. sessiontower 를 PATH 에 넣고 다시 시도하세요.
relay-too-long = 넘기는 메시지가 1,200자를 넘습니다. sessiontower 를 더 짧은 경로에 설치하거나 PATH 에 넣으세요.
relay-io = 에이전트를 시작하지 못했습니다. { $detail }
new-folder-missing = { $folder } 폴더가 없습니다.
show-usage = --brief, --transcript, --json 중 하나를 고르세요.
transcript-io = 세션 대화 기록을 읽지 못했습니다. { $detail }
transcript-page-range = { $page } 페이지는 없습니다. 이 대화 기록은 { $total } 페이지입니다.
picker-relay-title = 넘기기 · { $title }
picker-new-title = 새 세션 · { $folder }
picker-relay-notice = { $target } 이(가) 이 대화를 읽습니다(알려진 형식의 비밀값은 가려집니다)
picker-new-notice = { $agent } 이(가) { $folder } 에서 새 세션을 시작합니다
picker-disabled = { $agent } 은(는) 설치되어 있지 않아 고를 수 없습니다.
picker-none = 켜진 에이전트가 없습니다.
picker-checking = 설치된 에이전트를 확인하는 중…
picker-checking-card = 확인 중…
picker-not-installed = 설치 안 됨
picker-same-agent = 새 세션
picker-card-relay = 이 AI로 넘기기
picker-card-new = 새 대화 시작
picker-help = 1–{ $last } 고르기 · ←/→ 이동 · Enter 고르기 · Esc 돌아가기
plain-intro = sessiontower 화면 낭독기 모드입니다. 세션은 최근 것부터 나옵니다.
plain-matches = 세션 { $count }개:
plain-no-matches = 맞는 세션이 없습니다.
plain-more = { $count }개가 더 있습니다. 단어를 입력해 범위를 좁히세요.
plain-choose = 세션 번호, 검색할 단어, 새 세션은 n, 끝내려면 q 를 입력하세요:
plain-actions = 이어 가기 r, 다른 에이전트로 넘기기 t, 미리보기 p, 돌아가기 b, 끝내기 q 를 입력하세요:
plain-via-message = 메시지에서 찾음: { $line }
plain-relay-to = 넘길 곳:
plain-relay-notice = 고른 에이전트가 이 대화를 읽습니다(알려진 형식의 비밀값은 가려집니다).
plain-new-with = 새 세션을 열 에이전트:
plain-agent-choose = 에이전트 번호를 입력하거나 돌아가려면 b 를 입력하세요:
plain-invalid = 고를 수 있는 항목이 아닙니다.
skill-none = 스킬을 설치할 에이전트가 없습니다. 고른 에이전트 중 이 기기에 설치됐거나 홈 폴더가 있는 것이 없습니다.
skill-dry-run = 시험 실행입니다. 아무것도 쓰지 않습니다.
skill-would-write = { $agent }: { $folder }에 스킬을 쓸 예정입니다
skill-would-upgrade = { $agent }: { $folder }의 스킬을 새 버전으로 바꿀 예정입니다
skill-written = { $agent }: { $folder }에 스킬을 썼습니다
skill-upgraded = { $agent }: { $folder }의 스킬을 새 버전으로 바꿨습니다
skill-current = { $agent }: { $folder }의 스킬이 최신입니다
skill-foreign = { $agent }: { $folder } 폴더는 sessiontower가 만든 것이 아니라서 아무것도 쓰지 않았습니다
skill-edited = { $agent }: { $folder }의 { $file } 파일이 sessiontower가 쓴 뒤 바뀌었거나 지워져서 아무것도 쓰지 않았습니다
skill-io = { $agent }: { $folder }에 스킬을 쓰지 못했습니다. { $detail }
doctor-skill-outdated = 스킬 경고 · { $folder }의 { $agent } 스킬이 지금 sessiontower보다 오래됐습니다. sessiontower skill install을 실행하세요
skill-newer = { $agent }: { $folder }의 스킬은 더 새 sessiontower가 쓴 것이라 그대로 두었습니다
skill-disabled = { $agent }는 설정에서 꺼져 있어서(agents.{ $id }.enabled = false) 아무것도 쓰지 않았습니다

# 명령줄 도움말. 옵션 이름과 값(claude, shell 같은)은 입력하는 그대로 둡니다.
cli-usage = 사용법:
cli-commands = 명령
cli-arguments = 인수
cli-options = 옵션
cli-about = 코딩 에이전트 세션을 찾아 이어 가거나 다른 에이전트로 넘깁니다
cli-arg-screen-reader = 전체 화면 목록 대신 한 줄씩 읽는 화면
cli-arg-lang = 이번 실행의 화면 언어: en, ko, ja, zh, es 같은 태그(ui.language 보다 우선)
cli-arg-after-exit = 에이전트가 끝난 뒤 남길 것: shell 또는 close(launch.after_exit 보다 우선)
cli-arg-help = 도움말 보기
cli-arg-version = 버전 보기
cli-help = 이 도움말이나 주어진 명령의 도움말 보기
cli-help-subcommand = 도움말을 볼 명령
cli-list = 최근 세션부터 보기
cli-arg-agents = 이 에이전트의 세션만: claude, codex, agy 중 하나, 여러 번 쓸 수 있음
cli-arg-limit = 세션을 N개까지만
cli-arg-cwd = 이 폴더에서 시작한 세션만
cli-arg-json = 다른 프로그램이 읽을 JSON 으로 출력
cli-search = 목록 검색과 같은 방식으로 찾기
cli-arg-query = 제목, 폴더, 메시지에서 찾을 말(dir:, agent: 지원)
cli-show = 세션 보기: 미리보기 요약, 쪽으로 나눈 대화 기록, 또는 대화 기록 전체 JSON
cli-arg-reference = 세션: codex:019b2c4e 같은 에이전트:ID, 또는 모든 에이전트에서 하나로 정해지는 ID 앞부분
cli-arg-brief = 목록의 미리보기 창과 같은 요약
cli-arg-last = 포함할 최근 N개 턴(요약 기본 8, --transcript 와도 함께 사용 가능)
cli-show-from-turn = 1부터 시작하는 N번째 턴부터 대화 표시(--transcript 와 함께 사용)
cli-arg-transcript = 정리한 대화 기록을 한 쪽씩
cli-arg-page = 대화 기록의 쪽 번호(기본 1)
cli-resume = 세션을 원래 에이전트와 폴더에서 이어 가기
cli-arg-print = 실행하지 않고 명령만 출력
cli-relay = 이 세션을 다른 에이전트(또는 같은 에이전트의 새 세션)로 넘기기
cli-arg-to = 시작할 에이전트: claude, codex, agy
cli-relay-no-bundle = 번들 파일을 만들지 않고 명령 기반 시작 프롬프트 사용
cli-relay-clean = 추적 중인 모든 인계 번들을 삭제하고 없는 레지스트리 항목 정리 중 하나
cli-new = 에이전트의 새 세션 시작
cli-arg-agent = 에이전트: claude, codex, agy 중 하나
cli-new-cwd = 시작할 폴더(기본은 현재 폴더)
cli-integrate = 터미널이나 셸에 넣을 키 설정 출력
cli-arg-target = wezterm, tmux, zellij, kitty, wt, zsh, bash, fish, pwsh 중 하나
cli-skill = 함께 쓰는 선택 스킬
cli-skill-install = 에이전트 스킬 폴더에 sessiontower/ 만들기
cli-skill-install-agents = 이 에이전트에만: claude, codex, agy 중 하나, 여러 번 쓸 수 있음(기본은 쓰고 있는 모든 에이전트)
cli-arg-dry-run = 쓰지 않고 무엇을 쓸지만 보기
cli-doctor = 찾은 에이전트, 위치, 개수, 지난 실행 시간
