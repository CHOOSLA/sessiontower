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
doctor-color = 색 경고 · { $agent } 의 색 { $color } 은(는) 배경 { $background } 대비 { $ratio }:1 이라(4.5:1 필요) 기본 색으로 표시합니다
doctor-paths = 캐시 { $cache } · 상태 { $state }
doctor-launch = 지난 실행 · 첫 화면 { $first } ms · 새로 고침 { $refresh } ms · 대기 메모리 { $rss } MB
doctor-preview = 지난 미리보기 · 처음 { $first } ms · 대화 기록 { $bytes } 바이트 · 캐시 { $cached } ms
doctor-picker = 지난 카드 화면 · 가장 느린 그림 프레임 { $frame } ms

tui-no-agents = 에이전트도 세션도 찾지 못했습니다. agent-relay doctor 로 설정된 위치를 확인하세요.
tui-no-sessions = 보여 줄 세션이 없습니다.
tui-terminal-required = 세션 목록은 대화형 터미널에서만 열립니다. 일반 출력은 agent-relay list 를 쓰세요.
tui-error = 세션 목록을 열지 못했습니다. { $detail }
tui-refresh-failed = 백그라운드 새로 고침이 세션 목록을 돌려주기 전에 끝났습니다.
tui-all-folders = 모든 폴더
tui-current-folder = 현재 폴더 · { $folder }
tui-filter = 검색    { $query }
tui-help = ↑/↓ 이동 · { $resume } 이어 가기 · { $relay } 넘기기 · { $new } 새 세션 · { $folder } 폴더 · { $preview } 미리보기 · Esc 끝내기
tui-skipped-records = 읽지 못한 기록이 있습니다. agent-relay doctor 를 확인하고 agent-relay 를 업데이트하세요.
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
brief-scroll-title = 미리보기 · Alt+↑/↓ 턴 이동
brief-loading = 최근 턴을 불러오는 중…
brief-empty = 미리 볼 턴이 없습니다.
brief-unavailable = 세션 미리보기를 쓸 수 없습니다.
bench-preview-failed = 선택한 미리보기가 그려지지 않았습니다.
bench-preview-timeout = 벤치마크가 미리보기를 기다리다 시간을 넘겼습니다.

# 받는 에이전트는 이 메시지의 언어로 답합니다. 500자 이하로 유지합니다.
relay-opening =
    { "[" }agent-relay] { $agent } 에서 하던 대화 { $identity } 를 이어서 해 줘.
    먼저 이 명령으로 대화를 불러와: { $load }
    대화가 페이지로 나뉘어 나오니 모든 페이지를 읽어 줘(각 페이지 끝에 다음 페이지 명령이 있어).
    그다음 무엇이 정해졌고 다음에 할 일이 무엇인지 몇 줄로 말해 주고, 거기서부터 이어 가 줘.
    명령을 실행할 수 없으면 짐작하지 말고 그렇다고 말해 줘.
relay-identity = "{ $title }"({ $id }, 폴더: { $folder })
relay-identity-no-folder = "{ $title }"({ $id })
relay-identity-id-only = { $id }
relay-opening-pwsh = PowerShell 에서는 따옴표로 감싼 경로 앞에 & 를 붙여.
relay-session-name = relay: { $title }
relay-unsafe-path = 이 프로그램의 경로에 모든 셸에서 안전하게 감쌀 수 없는 문자가 있습니다. agent-relay 를 PATH 에 넣고 다시 시도하세요.
relay-too-long = 넘기는 메시지가 1,200자를 넘습니다. agent-relay 를 더 짧은 경로에 설치하거나 PATH 에 넣으세요.
relay-io = 에이전트를 시작하지 못했습니다. { $detail }
relay-batch-file = 에이전트를 시작하지 못했습니다: { $program } 은(는) 배치 파일이라 이 메시지를 받을 수 없습니다. [launch] 에서 use_shell = true 로 두거나, 명령을 에이전트의 .exe 로 바꾸세요.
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
picker-help = 1–{ $last } 고르기 · ←/→ 이동 · Enter 고르기 · Esc 돌아가기
plain-intro = agent-relay 화면 낭독기 모드입니다. 세션은 최근 것부터 나옵니다.
plain-matches = 세션 { $count }개:
plain-no-matches = 맞는 세션이 없습니다.
plain-more = { $count }개가 더 있습니다. 단어를 입력해 범위를 좁히세요.
plain-choose = 세션 번호, 검색할 단어, 새 세션은 n, 끝내려면 q 를 입력하세요:
plain-actions = 이어 가기 r, 다른 에이전트로 넘기기 t, 미리보기 p, 돌아가기 b, 끝내기 q 를 입력하세요:
plain-relay-to = 넘길 곳:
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
skill-foreign = { $agent }: { $folder } 폴더는 agent-relay가 만든 것이 아니라서 아무것도 쓰지 않았습니다
skill-edited = { $agent }: { $folder }의 { $file } 파일이 agent-relay가 쓴 뒤 바뀌었거나 지워져서 아무것도 쓰지 않았습니다
skill-io = { $agent }: { $folder }에 스킬을 쓰지 못했습니다. { $detail }
doctor-skill-outdated = 스킬 경고 · { $folder }의 { $agent } 스킬이 지금 agent-relay보다 오래됐습니다. agent-relay skill install을 실행하세요
skill-newer = { $agent }: { $folder }의 스킬은 더 새 agent-relay가 쓴 것이라 그대로 두었습니다
skill-disabled = { $agent }는 설정에서 꺼져 있어서(agents.{ $id }.enabled = false) 아무것도 쓰지 않았습니다
