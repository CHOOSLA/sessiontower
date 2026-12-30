<div align="center">

<img src="logo.svg" width="168" alt="sessiontower 로고">

<h1>sessiontower</h1>

Claude Code, Codex, Antigravity의 로컬 대화 기록을 한 화면에서 찾고, 바로 이어서 작업하거나 다른 에이전트로 넘기는 터미널 UI 도구입니다.

[![CI](https://github.com/CHOOSLA/sessiontower/actions/workflows/ci.yml/badge.svg?style=flat-square)](https://github.com/CHOOSLA/sessiontower/actions/workflows/ci.yml)
![MSRV 1.89+](https://img.shields.io/badge/MSRV-1.89%2B-e0af68?style=flat-square)
![Platform](https://img.shields.io/badge/Windows%20%7C%20macOS%20%7C%20Linux-7aa2f7?style=flat-square)
![License MIT OR Apache-2.0](https://img.shields.io/badge/license-MIT%20%2F%20Apache--2.0-9ece6a?style=flat-square)

[English](../README.md) | **한국어** | [日本語](README.ja.md) | [简体中文](README.zh-CN.md) | [Español](README.es.md)

</div>

AI 코딩 도구를 여러 개 쓰다 보면 대화 기록이 에이전트별 폴더에 따로 흩어집니다. 사용량 제한에 걸려 다른 모델로 갈아타거나 예전 작업 폴더를 다시 찾으려 할 때마다 기록을 뒤지고 복붙하는 일이 번거롭습니다.

`sessiontower`는 로컬 세션 전체를 하나의 터미널 화면에 모아 줍니다. `Enter`를 누르면 원래 에이전트와 폴더에서 바로 이어서 열고, `Tab`을 누르면 정리된 대화 맥락을 다른 에이전트에 그대로 넘깁니다.

<p align="center">
  <img src="relay-hero.png" width="900" alt="sessiontower 릴레이 피커 화면">
</p>

## 핵심 기능

- **키 두 번으로 이어하기 및 인계.** `Enter`로 원래 세션에 바로 돌아가고, `Tab` 다음 `1`..`3`을 누르면 API 키와 토큰을 가린 채 다른 에이전트로 대화를 넘깁니다.
- **에이전트 통합 검색.** 제목, 폴더 이름, 내가 보낸 메시지를 한 번에 검색합니다(`dir:<폴더>`, `agent:<이름>` 필터 지원).
- **최신 메시지부터 마크다운 미리보기.** 표, 체크리스트, 코드 블록을 깔끔하게 보여 주며 마우스 휠이나 키보드로 스크롤할 수 있습니다.
- **터미널과 셸 단축키 연동.** 17개 터미널/멀티플렉서/셸에서 단축키 한 번(`Alt+Shift+N` 또는 macOS `Cmd+Shift+N`)으로 바로 엽니다.
- **가볍고 안전한 로컬 단일 바이너리.** Python, Node, 백그라운드 데몬 없이 Windows, macOS, Linux에서 동작하며, 네트워크 통신 없이 기존 세션 파일을 건드리지 않습니다.
- **5개 언어 지원.** 실행 중에 `Ctrl+L`로 한국어, 영어, 일본어, 중국어, 스페인어를 바로 바꿀 수 있습니다.

<p align="center">
  <img src="demo.gif" width="900" alt="sessiontower TUI 데모">
</p>

## 지원 에이전트

Claude Code(`claude`), Codex CLI(`codex`), Antigravity CLI(`agy`). 기본 저장 경로와 폴더 이동 안전 복사, 비밀값 마스킹 동작은 [인계 동작 원리](how-relay-works.md)를 참고하세요.

## 설치

macOS / Linux (Homebrew):

```sh
brew install CHOOSLA/tap/sessiontower
```

macOS / Linux (설치 스크립트):

```sh
curl --proto '=https' --tlsv1.2 -LsSf https://github.com/CHOOSLA/sessiontower/releases/latest/download/sessiontower-installer.sh | sh
```

Windows (PowerShell 스크립트 또는 Scoop):

```powershell
powershell -ExecutionPolicy Bypass -c "irm https://github.com/CHOOSLA/sessiontower/releases/latest/download/sessiontower-installer.ps1 | iex"
# 또는
scoop bucket add choosla https://github.com/CHOOSLA/scoop-bucket
scoop install sessiontower
```

Cargo (모든 OS):

```sh
cargo install --locked sessiontower
```

플랫폼별 바이너리와 `.sha256` 체크섬은 [릴리스 페이지](https://github.com/CHOOSLA/sessiontower/releases)에서 받을 수 있습니다. 설치 후 `sessiontower doctor`를 실행하면 인식된 에이전트와 세션 개수를 바로 확인할 수 있습니다.

## 빠른 시작

```sh
sessiontower                               # TUI 열기
sessiontower search "dir:api login bug"    # CLI에서 바로 검색
sessiontower resume claude:1f3a            # 세션 바로 이어 열기
sessiontower relay claude:1f3a --to codex  # Codex로 대화 넘기기
sessiontower relay claude:1f3a --copy      # 마스킹된 마크다운 클립보드 복사
sessiontower new codex                     # 현재 폴더에서 새 세션 시작
```

TUI 안에서는 바로 글자를 입력해 검색하고, `Enter`로 이어 열기, `Tab`으로 다른 에이전트에 넘기기, `Ctrl+O`로 새 세션 열기, `Ctrl+D`로 현재 폴더만 보기, `Ctrl+R`로 미리보기 스크롤, `Ctrl+L`로 언어 전환을 할 수 있습니다.

## 터미널과 셸 단축키 연결

현재 폴더에서 `Alt+Shift+N`(Windows/Linux) 또는 `Cmd+Shift+N`(macOS)으로 `sessiontower`를 바로 열 수 있습니다.

```sh
sessiontower integrate zsh >> ~/.zshrc
sessiontower integrate pwsh >> $PROFILE
sessiontower integrate ghostty >> ~/.config/ghostty/config
```

WezTerm, Ghostty, kitty, Alacritty, Rio, foot, Windows Terminal, tmux, Zellij, zsh, bash, fish, PowerShell, Nushell, Elvish, xonsh, Clink 등 17개 환경을 지원합니다. 전체 목록과 상세 설정은 [사용법 문서](usage.md#terminal-and-shell-hotkeys)에서 볼 수 있습니다.

## 상세 문서

- [사용법 (Usage)](usage.md) - 전체 CLI 명령, TUI 키보드/마우스 단축키, 17개 터미널/셸 연동, 제거 방법
- [인계 동작 원리 (How relay works)](how-relay-works.md) - 인계 번들 구조, 비밀값 마스킹, 폴더 이동 복구, 지원 에이전트 경로
- [설정과 접근성 (Configuration)](configuration.md) - `config.toml`, 테마/대비, 화면 낭독기, 커스텀 카드 아트, 선택 스킬 설치
- [개발과 검증 (Development)](development.md) - 테스트, 다국어 검사, 성능 예산, 데모 영상 재생성

## 라이선스

MIT 또는 Apache-2.0
