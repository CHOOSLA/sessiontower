<div align="center">

<img src="logo.svg" width="168" alt="sessiontower 로고">

<h1>sessiontower</h1>

**로컬 AI 코딩 세션을 한곳에서 찾아 바로 이어 열거나, 대화 맥락 그대로 다른 에이전트에 넘깁니다.**

[![CI](https://github.com/CHOOSLA/sessiontower/actions/workflows/ci.yml/badge.svg?style=flat-square)](https://github.com/CHOOSLA/sessiontower/actions/workflows/ci.yml)
![MSRV 1.89+](https://img.shields.io/badge/MSRV-1.89%2B-e0af68?style=flat-square)
![Platform](https://img.shields.io/badge/Windows%20%7C%20macOS%20%7C%20Linux-7aa2f7?style=flat-square)
![License MIT OR Apache-2.0](https://img.shields.io/badge/license-MIT%20%2F%20Apache--2.0-9ece6a?style=flat-square)

[English](../README.md) | **한국어** | [日本語](README.ja.md) | [简体中文](README.zh-CN.md) | [Español](README.es.md)

[주요 기능](#주요-기능) | [설치](#설치) | [빠른 시작](#빠른-시작) | [인계 동작 원리](#인계-동작-원리) | [단축키](#tui-키와-마우스) | [터미널 연동](#터미널과-셸-단축키) | [설정](#설정과-접근성)

</div>

<p align="center">
  <img src="relay-hero.png" width="900" alt="sessiontower 릴레이 피커: 어떤 로컬 세션에서든 Tab을 눌러 알려진 비밀값을 마스킹한 채 Codex, Antigravity, Claude Code로 대화 맥락을 바로 인계하는 화면">
</p>

<p align="center">
  <em><code>Tab</code> 다음 <code>1</code>..<code>3</code>만 누르면 알려진 비밀값을 마스킹한 채 대화를 Codex, Antigravity, Claude Code로 바로 넘깁니다.</em>
</p>

AI 코딩 대화 기록은 Claude Code, Codex, Antigravity마다 서로 다른 로컬 폴더에 흩어집니다. 사용량 제한에 걸렸을 때, 다른 모델의 검토를 받고 싶을 때, 예전 대화가 어느 폴더에 있었는지 잊었을 때마다 대화를 찾고 맥락을 복사해 옮기기는 번거롭습니다.

**sessiontower**는 모든 로컬 세션을 하나의 빠른 터미널 화면에 모읍니다. `Enter`를 누르면 원래 에이전트와 폴더에서 바로 이어 열고, `Tab`을 누르면 정리된 대화 기록을 붙여 다른 에이전트로 넘깁니다. Python, Node, tmux, fzf, 백그라운드 데몬 없이 Windows, macOS, Linux에서 단일 네이티브 바이너리로 동작합니다. 네트워크 요청이나 원격 수집 없이 100% 로컬에서만 실행되며, 기존 세션 파일을 수정하거나 삭제하지 않습니다.

<p align="center">
  <img src="demo.gif" width="900" alt="키 표시가 포함된 인터랙티브 데모: 아래/위 화살표로 세션 이동, Ctrl+R과 PgUp/PgDn으로 마크다운 표와 코드 블록 스크롤, auth 검색과 Ctrl+U 초기화, Tab과 좌우 이동으로 릴레이 피커 조작, Ctrl+L로 5개 언어 실시간 전환">
</p>

<p align="center">
  <em>화면에 눌린 키가 그대로 표시됩니다: <code>↓</code>/<code>↑</code> 이동 | <code>Ctrl+R</code> + <code>PgUp</code>/<code>PgDn</code> 마크다운 스크롤 | <code>auth</code> + <code>Ctrl+U</code> 검색 | <code>Tab</code> + <code>→</code>/<code>←</code> 인계 | <code>Ctrl+L</code> 5개 언어.</em>
</p>

## 주요 기능

- **다른 에이전트로 세션 인계 (`Tab`).** 닫혀 있거나 진행 중인 Claude Code, Codex, Antigravity 대화를 키 두 번(`Tab`, 이어서 카드 번호 `1`..`3`)으로 다른 에이전트나 같은 에이전트의 새 세션에 넘깁니다. 원래 세션은 그대로 유지되며 MCP 서버나 훅, 플러그인 사전 설치가 필요 없습니다.
- **제목, 폴더, 내 메시지 즉시 검색.** 목록에서 바로 입력해 제목, 폴더명, 에이전트명을 퍼지 매칭하거나 직접 작성한 메시지 내용을 찾습니다. `dir:<텍스트>`, `agent:<접두사>` 필터도 지원합니다.
- **최신순 마크다운 대화 미리보기.** 가장 최근 메시지부터 열리며 제목, 체크리스트, 열이 정렬된 표, 코드 블록을 깔끔하게 표시합니다. 미리보기 위에 마우스를 올리고 휠을 굴리거나 `Ctrl+R`을 눌러 키보드로 스크롤할 수 있습니다.
- **폴더 이동 후에도 안전한 이어 열기 (`Enter`).** Claude Code 프로젝트 폴더 이름이 바뀌었거나 옮겨졌을 때 대상 경로가 비어 있으면 바이트 단위로 동일한 사본을 두고(또는 이전 접두사 사본을 확장하고), 서로 갈라진 기록은 덮어쓰기를 거부합니다.
- **터미널/셸 단축키 한 번으로 실행.** `sessiontower integrate <target>`으로 WezTerm, Ghostty, kitty, Alacritty, Rio, foot, Windows Terminal, tmux, Zellij, zsh, bash, fish, PowerShell, Nushell, Elvish, xonsh, Clink 설정 스니펫을 출력합니다.
- **5개 언어 실시간 전환 (`Ctrl+L`).** 영어, 한국어, 일본어, 중국어 간체, 스페인어를 TUI, CLI 도움말, 릴레이 시작 메시지에 모두 지원합니다. `config.toml`을 건드리지 않고 실행 중에 바로 바꿀 수 있습니다.

## 설치

| 운영체제 / 채널 | 명령 |
|-----------------|------|
| macOS, Linux | `curl --proto '=https' --tlsv1.2 -LsSf https://github.com/CHOOSLA/sessiontower/releases/latest/download/sessiontower-installer.sh \| sh` |
| Windows (PowerShell) | `powershell -ExecutionPolicy Bypass -c "irm https://github.com/CHOOSLA/sessiontower/releases/latest/download/sessiontower-installer.ps1 \| iex"` |
| Homebrew | `brew install CHOOSLA/tap/sessiontower` |
| Scoop | `scoop bucket add choosla https://github.com/CHOOSLA/scoop-bucket` 후 `scoop install sessiontower` |
| winget | `winget install CHOOSLA.sessiontower` |
| Cargo | `cargo install --locked sessiontower` (또는 `--git https://github.com/CHOOSLA/sessiontower`) |

Windows x86_64, macOS(Apple Silicon 및 Intel), Linux x86_64 및 aarch64(static musl) 아카이브와 `.sha256` 체크섬은 [릴리스 페이지](https://github.com/CHOOSLA/sessiontower/releases)에 게시됩니다.

설치 후 환경을 점검할 수 있습니다.

```sh
sessiontower doctor
```

탐지된 에이전트, 루트 경로, 읽은 세션 수, 건너뛴 레코드, 캐시/상태 경로, 설정/대비/스킬 경고, 마지막 TUI 실행의 시작 및 프레임 시간을 보여 줍니다.

## 빠른 시작

```sh
sessiontower                               # 전체 화면 TUI 열기
sessiontower list --json                   # 최신순 세션 목록 (JSON 스키마 v1)
sessiontower search "dir:api login bug"    # TUI 필터와 동일한 검색
sessiontower show claude:1f3a --brief      # 최근 턴 미리보기 요약
sessiontower show claude:1f3a --transcript # 폴백 릴레이가 사용하는 페이지 분할 대화 기록
sessiontower show claude:1f3a --transcript --last 5 # 최근 5턴만 출력 (--from-turn N 지원)
sessiontower show claude:1f3a --json       # 정리된 전체 대화 기록 JSON
sessiontower resume claude:1f3a            # 원래 에이전트와 폴더에서 이어 열기
sessiontower relay claude:1f3a --to codex  # 2계층 번들 생성 후 Codex로 인계
sessiontower relay claude:1f3a --copy      # 마스킹된 마크다운 인계 문서 복사 (클립보드/OSC 52)
sessiontower relay claude:1f3a --output    # 마스킹된 마크다운 인계 문서 저장 (덮어쓰기 방지)
sessiontower relay claude:1f3a --to codex --note "API 유지" --last 5 --cwd here
sessiontower relay claude:1f3a --to codex --no-bundle --print  # 기존 명령 기반 드라이런
sessiontower relay --clean                 # 추적 중인 인계 번들 즉시 삭제 및 레지스트리 정리
sessiontower new codex                     # 현재 폴더에서 새 세션 시작
```

전역 옵션은 모든 명령에서 쓸 수 있습니다: `--lang <tag>` (`en`, `ko`, `ja`, `zh`, `es` 등; 이번 실행에서 `ui.language`보다 우선), `--after-exit <shell|close>` (`launch.after_exit`보다 우선), `--screen-reader` (전체 화면 TUI 대신 번호 목록 기반 텍스트 인터페이스).

참조(`<ref>`)는 `<agent>:<id-또는-고유-접두사>`(예: `codex:019b2c4e`) 또는 에이전트 전체에서 유일한 ID 접두사를 받습니다. `resume`, `relay`, `new`에 `--print`를 붙이면 에이전트를 실행하지 않고 생성된 명령만 확인할 수 있습니다.

## 인계 동작 원리

```text
  1. 세션 선택                  2. Tab (선택: n/s/d/c/e)           3. 대상 에이전트가 BRIEF.md 읽기
 +--------------------+       +----------------------------------+       +---------------------------+
 | Claude / Codex /   |  -->  | 1..3 즉시 실행(2키 기본) 또는    |  -->  | .sessiontower/handoff/    |
 | Antigravity (로컬) |       | c 복사 / e 파일 내보내기         |       | <id>/BRIEF.md +           |
 +--------------------+       +----------------------------------+       | TRANSCRIPT.md (마스킹)    |
                                                                         +---------------------------+
```

세션을 넘기면 대상 작업 공간에 샌드박스 친화적인 2계층 인계 번들(`.sessiontower/handoff/<bundle-id>/`)을 생성합니다. `BRIEF.md`(최대 24,000자, 1회 읽기), `TRANSCRIPT.md`(필요 시 조회하는 전체 마스킹 기록), `bundle.json`(무결성 해시)을 담고 추적 중인 `.gitignore`는 건드리지 않은 채 `.git/info/exclude`에만 `.sessiontower/`를 추가합니다. 소유자 전용 권한(Unix `0700`/`0600`, Windows는 검증된 개인 루트의 ACL 상속으로 샌드박스 권한 SID를 유지하며 비개인 루트에서만 `D:P` 적용)을 적용하고 24시간 뒤 자동 정리(또는 `sessiontower relay --clean`)하며, 읽기 전용 폴더에서는 사용자 임시 폴더 또는 기존 `show <ref> --transcript` 명령 모드(`--no-bundle`)로 자동 폴백합니다.

- **릴레이 피커 선택 제어 (2키 기본 유지).** `Tab` 후 `1`..`3`을 누르면 바로 인계되며, 실행 전에 `n`(안내 지시문), `s`(턴 슬라이스: `Smart`, `Last 5`, `Last 15`, `Last 30`, `From top`, `Full`), `d`(세션 폴더/현재 폴더 전환), `c`(클립보드 또는 SSH TTY OSC 52 복사), `e`(덮어쓰기 없는 마크다운 파일 저장)를 사용할 수 있습니다.
- **취약한 포맷 변환 없음.** 문서화되지 않은 세션 포맷으로 다른 에이전트 저장소에 직접 쓰지 않고, 마스킹된 요약과 기록 파일을 받는 에이전트가 직접 읽습니다.
- **긴 대화를 위한 페이지 분할 폴백.** `--no-bundle` 또는 스테이징 실패 시 최대 20,000자 단위 페이지로 나누며, 각 페이지 끝에 `--last`/`--from-turn`을 유지한 다음 페이지 명령을 붙입니다.
- **절단 이전 비밀값 마스킹.** 알려진 형식(API 키, 액세스 토큰, 개인 키, `password=` 할당)은 제목, 툴 발자국, 노트, 브리프, 대화 기록, 클립보드 복사, 파일 내보내기에서 길이 제한으로 자르기 전에 `[secret masked]`로 가려집니다. 알려지지 않은 형식은 그대로 전달되므로 민감한 대화는 인계 전에 `sessiontower relay <ref> --to <agent> --print`와 `sessiontower show <ref> --transcript`로 확인하고, 필요하면 `relay.extra_secret_patterns`에 정규식을 추가하세요. TUI 화면 자체에는 마스킹을 적용하지 않습니다.

## 지원 에이전트

| 에이전트 | ID | 기본 저장소 | 우선순위 오버라이드 | 이어 열기 (`Enter`) | 인계 (`Tab`) | 선택 스킬 경로 |
|----------|----|-------------|---------------------|---------------------|--------------|----------------|
| Claude Code | `claude` | `~/.claude` | `agents.claude.root`, `CLAUDE_CONFIG_DIR`, 기본값 | 예 (안전한 폴더 이동 복사 포함) | 출발 및 도착 | `<agent root>/skills/sessiontower/` |
| Codex CLI | `codex` | `~/.codex` | `agents.codex.root`, `CODEX_HOME`, 기본값 | 예 | 출발 및 도착 | `<agent root>/skills/sessiontower/` |
| Antigravity CLI | `agy` | `~/.gemini/antigravity-cli` | `agents.agy.root`, 기본값 | 예 | 출발 및 도착 | `~/.gemini/config/skills/sessiontower/` |

`config.toml`의 `[agents.<id>]`에서 `enabled = false`로 에이전트를 끄거나 `resume`, `start`, `new`, `color`, `glyph`, `art`, `skills`를 재정의할 수 있습니다.

## TUI 키와 마우스

| 입력 | 동작 |
|------|------|
| `↑` / `↓`, `PgUp` / `PgDn`, `Home` / `End` | 세션 선택 이동 (미리보기 포커스에서는 대화 스크롤) |
| 문자 입력 / `Backspace` / `Ctrl+W` | 필터 편집 (`dir:<텍스트>`, `agent:<접두사>` 지원) |
| `Ctrl+U` | 검색 필터 비우기 |
| `Enter` | 선택한 세션을 원래 에이전트와 폴더에서 이어 열기 |
| `Tab` | 다른 에이전트로 넘기는 릴레이 피커 열기 |
| `Ctrl+O` | 현재 폴더에서 새 세션을 여는 피커 열기 |
| `Ctrl+R`, `Alt+→` | 미리보기 스크롤 포커스 진입/해제 (`Alt+↑↓`는 목록 포커스 유지 스크롤) |
| `Ctrl+A` | 에이전트 필터 탭 순환 (전체, Claude, Codex, Antigravity) |
| `Ctrl+D` | 모든 폴더 / 현재 폴더 전환 |
| `Ctrl+L` | 이번 실행의 표시 언어 실시간 전환 (`en`, `ko`, `ja`, `zh`, `es`) |
| `Ctrl+T`, `Ctrl+/` | 미리보기 창 표시/숨김 |
| `Esc` | 미리보기 포커스 해제, 피커 닫기 또는 종료 (실행 직후 400 ms는 오작동 방지를 위해 무시) |
| 미리보기 위 마우스 휠 | 클릭이나 포커스 이동 없이 대화 위/아래 3줄 스크롤 |
| 목록 / 피커 위 마우스 휠 | 세션 선택 이동 / 피커 카드 강조 순환 |
| 마우스 왼쪽 클릭 | 세션 선택, 에이전트 탭/폴더/언어 배지 클릭, 미리보기 포커스, 카드 선택 |

6개 주요 동작(`resume`, `relay`, `new_session`, `folder_toggle`, `preview_toggle`, `clear_filter`)은 `config.toml`의 `[keys]`에서 바꿀 수 있으며, 재지정한 키는 보조 단축키보다 우선합니다. 상세 규칙은 [keys.md](../specs/001-session-relay/contracts/keys.md)에 있습니다.

## 터미널과 셸 단축키

`sessiontower integrate <target>`은 현재 폴더에서 키 한 번으로 목록을 여는 스니펫을 출력합니다.

| 대상 | 붙여 넣을 위치 | 기본 키 |
|------|----------------|---------|
| `wezterm` | `wezterm.lua` (`config` 생성 이후, 한글/CJK IME 대응 `phys:N`) | Alt+Shift+N (Windows/Linux) / Cmd+Shift+N (macOS) |
| `ghostty` | `~/.config/ghostty/config` (셸 위젯에 `\x1bN` 전송, Linux `+new-window -e` 및 macOS 1.3+ AppleScript 예시 주석 포함) | Alt+Shift+N / Cmd+Shift+N |
| `kitty` | `~/.config/kitty/kitty.conf` | Alt+Shift+N (Linux) / Cmd+Shift+N (macOS) |
| `alacritty` | `~/.config/alacritty/alacritty.toml` | Alt+Shift+N / Cmd+Shift+N |
| `rio` | `~/.config/rio/config.toml` (활성 셸 위젯에 `\x1bN` 전송) | Alt+Shift+N / Cmd+Shift+N |
| `foot` | `~/.config/foot/foot.ini` (활성 셸 위젯에 `\x1bN` 전송) | Alt+Shift+N |
| `wt` (`windows-terminal`) | Windows Terminal `settings.json` (`actions`와 `keybindings`) | Alt+Shift+N |
| `tmux` | `~/.tmux.conf` (tmux 3.2 이상) | Alt+Shift+N 또는 prefix, 그다음 R |
| `zellij` | `~/.config/zellij/config.kdl` | Alt+Shift+N |
| `zsh` | `~/.zshrc` (`emacs`, `viins`) | Alt+Shift+N 또는 Ctrl+X, 그다음 R |
| `bash` | `~/.bashrc` (`emacs`, `vi-insert`) | Alt+Shift+N 또는 Ctrl+X, 그다음 R |
| `fish` | `~/.config/fish/config.fish` (Fish 3.x/4.x, `default`, `insert`) | Alt+Shift+N 또는 Ctrl+X, 그다음 R |
| `pwsh` (`powershell`) | `$PROFILE` (PSReadLine, `Ctrl+X` 잘라내기 보존) | Alt+Shift+N |
| `nushell` (`nu`) | `~/.config/nushell/config.nu` | Alt+Shift+N 또는 Ctrl+O |
| `elvish` | `~/.config/elvish/rc.elv` | Alt+Shift+N 또는 Ctrl+O |
| `xonsh` | `~/.xonshrc` | Alt+Shift+N 또는 Ctrl+X, 그다음 R |
| `clink` (`cmd`) | Clink 스크립트 폴더 (`clink info`로 확인) | Alt+Shift+N 또는 Ctrl+X, 그다음 R |

예: `sessiontower integrate zsh >> ~/.zshrc`

데스크톱 터미널(WezTerm, Ghostty IPC 예시, kitty, Alacritty, Windows Terminal)은 셸의 PATH를 보지 못하는 경우가 많아 실행 시점의 절대 경로를 스니펫에 넣습니다. Ghostty, Rio, foot은 `Alt+Shift+N` (`\x1bN`)을 보내 현재 셸 위젯이 작업 폴더를 그대로 이어받으며, Ghostty는 에이전트 실행 중에도 새 탭/창을 열 수 있도록 macOS 1.3+ AppleScript와 Linux `ghostty +new-window -e` 예시를 주석에 포함합니다. 팝업(tmux, Zellij)과 셸 위젯은 `--after-exit close`를 전달해 에이전트 종료 시 닫히며, 탭은 `launch.after_exit = "close"`로 바꾸지 않는 한 셸을 열어 둡니다. Windows Terminal 키 액션은 현재 셸의 작업 폴더를 읽지 못하므로 프로필 시작 폴더에서 탭을 엽니다.

## 선택 스킬

`sessiontower skill install`은 탐지된 각 에이전트의 스킬 폴더에 선택 스킬 `sessiontower`를 설치해 에이전트에게 "로그인 관련 Codex 세션 찾아 줘"처럼 요청할 수 있게 합니다. 릴레이는 스킬 없이도 동작합니다.

폴더가 없을 때 새로 만들거나, 마커 파일이 있고 설치된 모든 파일이 수정되지 않았을 때만 업데이트합니다(수정된 파일이 있으면 덮어쓰지 않고 종료 코드 6 반환). `--dry-run`으로 미리 보고 `--agent <id>`(여러 번 지정 가능)로 대상을 제한할 수 있습니다.

## 설정과 접근성

설정 파일 없이도 바로 동작합니다. 동작을 바꾸려면 아래 경로에 `config.toml`을 만드세요.

- Linux / macOS: `$XDG_CONFIG_HOME/sessiontower/config.toml` (기본 `~/.config/sessiontower/config.toml`; macOS는 `~/Library/Application Support/sessiontower/config.toml`도 허용)
- Windows: `%APPDATA%\sessiontower\config.toml`

`SESSIONTOWER_CONFIG` 환경 변수로 다른 경로를 지정할 수 있습니다. 기본 키 설명은 [config.md](../specs/001-session-relay/contracts/config.md)에, 리치 인계 규격(`[relay]`, 통합 CLI, 피커 키, 번들 포맷)은 [specs/002-relay-handoff/contracts/](../specs/002-relay-handoff/contracts/)에 있습니다.

- **`[relay]` 옵션:** `stage_bundle`(`true`), `brief_turns`(`8`), `clipboard_max_chars`(`32000`), `bundle_ttl_hours`(`24`), `max_bundles`(`50`), `extra_secret_patterns`(`[]`).

- **언어:** `ui.language = "auto"`는 OS 언어를 따르며 미지원 언어는 영어로 표시합니다. 기본 제공 언어는 `en`, `ko`, `ja`, `zh`, `es`입니다.
- **테마와 대비:** `ui.theme = "auto"`는 실행 시 터미널 배경 밝기(OSC 11)를 감지합니다. 모든 색은 WCAG 4.5:1 대비를 검사하며 `NO_COLOR`는 색상을 끕니다.
- **화면 낭독기와 모션:** `--screen-reader`(또는 `ui.screen_reader = true`, 자동으로 `reduce_motion` 활성화)는 대체 화면 없이 번호 목록으로 출력합니다. `ui.reduce_motion = true`는 카드 아트를 정적 아트로 고정합니다.
- **카드 아트:** 회전 3D 워드마크(`CLAUDE`, `CODEX`, `AGY`)는 내장 픽셀 폰트로 생성됩니다. `agents.<id>.glyph`나 `agents.<id>.art`(`---`로 구분된 `.frames` 파일 또는 `.svg` 외곽선)로 로컬에서 교체할 수 있습니다.

## 제거 방법

설치한 패키지 매니저로 바이너리를 제거한 뒤(예: `brew uninstall sessiontower`, `scoop uninstall sessiontower`, `winget uninstall CHOOSLA.sessiontower`, `cargo uninstall sessiontower`), 필요에 따라 `sessiontower doctor`가 안내하는 설정/캐시/상태 폴더와 `sessiontower skill install`로 설치한 `sessiontower/` 폴더를 삭제하세요.

## 검증과 데모

```sh
cargo test --workspace --locked          # 단위, 스냅샷(insta), PTY E2E 테스트
cargo xtask ftl-check                    # 5개 Fluent 언어(en, ko, ja, zh, es) 완전성 검사
cargo xtask budget                       # 릴리스 성능 및 60fps 프레임 드랍 예산 검사
cargo xtask budget --live                # 1,000세션 / 25 MiB 벤치마크 실시간 확인
```

합성 세션으로 [relay-hero.png](relay-hero.png)와 [demo.gif](demo.gif)를 다시 만들려면 [VHS](https://github.com/charmbracelet/vhs)를 설치한 뒤 아래를 실행합니다.

```sh
cargo build --release --locked -p sessiontower
cargo run -p xtask --locked -- demo
vhs docs/demo/hero.tape
vhs docs/demo/demo.tape
python docs/demo/overlay_keys.py
```

## 라이선스

MIT 또는 Apache-2.0 중 원하는 라이선스를 선택할 수 있습니다. 서드파티 제품명은 호환되는 로컬 CLI 식별 목적으로만 기재합니다.
