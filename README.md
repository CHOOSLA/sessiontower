<div align="center">

<img src="docs/logo.svg" width="168" alt="sessiontower logo">

<h1>sessiontower</h1>

Search, resume, and hand off local AI coding sessions across Claude Code, Codex, and Antigravity from one terminal UI.

[![CI](https://github.com/CHOOSLA/sessiontower/actions/workflows/ci.yml/badge.svg?style=flat-square)](https://github.com/CHOOSLA/sessiontower/actions/workflows/ci.yml)
![MSRV 1.89+](https://img.shields.io/badge/MSRV-1.89%2B-e0af68?style=flat-square)
![Platform](https://img.shields.io/badge/Windows%20%7C%20macOS%20%7C%20Linux-7aa2f7?style=flat-square)
![License MIT OR Apache-2.0](https://img.shields.io/badge/license-MIT%20%2F%20Apache--2.0-9ece6a?style=flat-square)

**English** | [한국어](docs/README.ko.md) | [日本語](docs/README.ja.md) | [简体中文](docs/README.zh-CN.md) | [Español](docs/README.es.md)

</div>

Coding agent sessions end up scattered across separate folders for Claude Code, Codex, and Antigravity. `sessiontower` gathers every local session into one fast terminal UI so you can search past conversations, press `Enter` to jump back in, or press `Tab` to hand the context straight to another agent without copying and pasting.

<p align="center">
  <img src="docs/relay-hero.png" width="900" alt="sessiontower relay picker">
</p>

## Highlights

- **Resume or hand off in two keys.** Press `Enter` to resume in the original agent and folder, or `Tab` then `1`..`3` to move the conversation into another agent with API keys and tokens masked.
- **Search across all agents at once.** Filter by title, folder, agent, or words from your past prompts (`dir:<text>`, `agent:<prefix>`).
- **Read latest turns first.** Rendered Markdown preview with tables, checklists, code blocks, and mouse or keyboard scrolling.
- **Open from anywhere with one shortcut.** Built-in snippets for 17 terminals, multiplexers, and shells (`Alt+Shift+N` on Windows and Linux, `Cmd+Shift+N` on macOS).
- **Single local binary.** Works on Windows, macOS, and Linux with no Python, Node, daemon, or network requests, and never edits your original session files.
- **5 languages built in.** Switch live between English, Korean, Japanese, Simplified Chinese, and Spanish with `Ctrl+L`.

<p align="center">
  <img src="docs/demo.gif" width="900" alt="sessiontower TUI walkthrough">
</p>

## Supported agents

Claude Code (`claude`), Codex CLI (`codex`), and Antigravity CLI (`agy`). See [how relay works](docs/how-relay-works.md) for the relay flow diagram, bundle layout, and secret masking.

## Install

macOS / Linux (Homebrew):

```sh
brew install CHOOSLA/tap/sessiontower
```

macOS / Linux (shell installer):

```sh
curl --proto '=https' --tlsv1.2 -LsSf https://github.com/CHOOSLA/sessiontower/releases/latest/download/sessiontower-installer.sh | sh
```

Windows (PowerShell installer or Scoop):

```powershell
powershell -ExecutionPolicy Bypass -c "irm https://github.com/CHOOSLA/sessiontower/releases/latest/download/sessiontower-installer.ps1 | iex"
# or
scoop bucket add choosla https://github.com/CHOOSLA/scoop-bucket
scoop install sessiontower
```

Cargo (all platforms):

```sh
cargo install --locked sessiontower
```

Prebuilt archives and `.sha256` checksums are on the [releases page](https://github.com/CHOOSLA/sessiontower/releases). Run `sessiontower doctor` after installing to check detected agents and session counts.

## Quick start

```sh
sessiontower                               # open the TUI
sessiontower search "dir:api login bug"    # search from the CLI
sessiontower resume claude:1f3a            # resume a session directly
sessiontower relay claude:1f3a --to codex  # hand off a session to Codex
sessiontower relay claude:1f3a --copy      # copy masked Markdown to clipboard
sessiontower new codex                     # start a new session here
```

## TUI shortcuts

| Key | Action |
|-----|--------|
| Type / `Ctrl+U` | Filter sessions (`dir:`, `agent:`) / clear filter |
| `↑` / `↓` | Move selection |
| `Enter` | Resume in the original agent and folder |
| `Tab` | Open relay picker (`1`..`3` launch, `n` note, `s` slice, `c` copy, `e` export) |
| `Ctrl+O` | Start a new session in the current folder |
| `Ctrl+D` | Toggle all folders / current folder only |
| `Ctrl+A` | Cycle agent filter (All, Claude, Codex, Antigravity) |
| `Ctrl+R` | Focus / scroll the Markdown preview (or use mouse wheel) |
| `Ctrl+L` | Switch language live (`en`, `ko`, `ja`, `zh`, `es`) |
| `Esc` | Close picker or quit |

See [Usage](docs/usage.md#tui-keys-and-mouse) for mouse controls and custom `[keys]` bindings.

## Terminal and shell hotkeys

Run `sessiontower integrate <target>` to print a ready-to-paste snippet that opens `sessiontower` in your current folder:

```sh
sessiontower integrate zsh >> ~/.zshrc
sessiontower integrate pwsh >> $PROFILE
sessiontower integrate ghostty >> ~/.config/ghostty/config
```

| Target | Where to paste | Default key |
|--------|----------------|-------------|
| `wezterm` | `wezterm.lua` (after `config`) | Alt+Shift+N (Win/Linux) / Cmd+Shift+N (macOS) |
| `ghostty` | `~/.config/ghostty/config` | Alt+Shift+N / Cmd+Shift+N |
| `kitty` | `~/.config/kitty/kitty.conf` | Alt+Shift+N (Linux) / Cmd+Shift+N (macOS) |
| `alacritty` | `~/.config/alacritty/alacritty.toml` | Alt+Shift+N / Cmd+Shift+N |
| `rio` | `~/.config/rio/config.toml` | Alt+Shift+N / Cmd+Shift+N |
| `foot` | `~/.config/foot/foot.ini` | Alt+Shift+N |
| `wt` (`windows-terminal`) | Windows Terminal `settings.json` | Alt+Shift+N |
| `tmux` | `~/.tmux.conf` (tmux 3.2+) | Alt+Shift+N or prefix, R |
| `zellij` | `~/.config/zellij/config.kdl` | Alt+Shift+N |
| `zsh` | `~/.zshrc` | Alt+Shift+N or Ctrl+X, R |
| `bash` | `~/.bashrc` | Alt+Shift+N or Ctrl+X, R |
| `fish` | `~/.config/fish/config.fish` | Alt+Shift+N or Ctrl+X, R |
| `pwsh` (`powershell`) | `$PROFILE` | Alt+Shift+N |
| `nushell` (`nu`) | `~/.config/nushell/config.nu` | Alt+Shift+N or Ctrl+O |
| `elvish` | `~/.config/elvish/rc.elv` | Alt+Shift+N or Ctrl+O |
| `xonsh` | `~/.xonshrc` | Alt+Shift+N or Ctrl+X, R |
| `clink` (`cmd`) | Clink scripts dir (`clink info`) | Alt+Shift+N or Ctrl+X, R |

Details on Ghostty AppleScript / D-Bus IPC and desktop terminal `PATH` behavior are in [Usage](docs/usage.md#terminal-and-shell-hotkeys).

## Documentation

- [Usage](docs/usage.md) - CLI commands, TUI keys and mouse, 17 terminal/shell hotkeys, and uninstall
- [How relay works](docs/how-relay-works.md) - handoff bundles, secret masking, safe folder relocation, and agent paths
- [Configuration](docs/configuration.md) - `config.toml`, themes, accessibility, custom card art, and optional agent skill
- [Development](docs/development.md) - tests, locale checks, performance budget, and regenerating demo visuals

## License

MIT or Apache-2.0.
