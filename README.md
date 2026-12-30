<div align="center">

<img src="docs/logo.svg" width="168" alt="sessiontower logo">

<h1>sessiontower</h1>

**Find any local AI coding session, jump back in, or hand the conversation straight to another agent.**

[![CI](https://github.com/CHOOSLA/sessiontower/actions/workflows/ci.yml/badge.svg?style=flat-square)](https://github.com/CHOOSLA/sessiontower/actions/workflows/ci.yml)
![MSRV 1.89+](https://img.shields.io/badge/MSRV-1.89%2B-e0af68?style=flat-square)
![Platform](https://img.shields.io/badge/Windows%20%7C%20macOS%20%7C%20Linux-7aa2f7?style=flat-square)
![License MIT OR Apache-2.0](https://img.shields.io/badge/license-MIT%20%2F%20Apache--2.0-9ece6a?style=flat-square)

**English** | [한국어](docs/README.ko.md) | [日本語](docs/README.ja.md) | [简体中文](docs/README.zh-CN.md) | [Español](docs/README.es.md)

[What it does](#what-it-does) | [Install](#install) | [Quick start](#quick-start) | [How relay works](#how-relay-works) | [Keys](#tui-keys-and-mouse) | [Hotkeys](#terminal-and-shell-hotkeys) | [Config](#configuration-and-accessibility)

</div>

<p align="center">
  <img src="docs/relay-hero.png" width="900" alt="sessiontower Relay Picker: press Tab on any local session to hand the conversation directly to Codex, Antigravity, or Claude Code in two keypresses with known secrets masked">
</p>

<p align="center">
  <em>Press <code>Tab</code>, then <code>1</code>..<code>3</code> to hand any local session straight to Codex, Antigravity, or Claude Code with known secrets masked.</em>
</p>

AI coding conversations end up scattered across separate folders for Claude Code, Codex and Antigravity. When you hit a rate limit, want a second model to review the same problem, or forget which folder a conversation lived in, finding the thread and moving its context takes tedious copying and pasting.

**sessiontower** puts every local session into one fast terminal UI. Press `Enter` to resume a session in its original agent and folder, or press `Tab` to hand the conversation off to a different agent with the cleaned transcript attached. It is a single native binary for Windows, macOS and Linux with no Python, Node, tmux, fzf or background daemon required. It runs 100% locally with no network requests or telemetry, and never edits or deletes your existing session files.

<p align="center">
  <img src="docs/demo.gif" width="900" alt="Interactive walkthrough with live keycap overlay: Down/Up browse sessions across agents, Ctrl+R and PgUp/PgDn scroll rendered Markdown tables and code blocks, typing filters and Ctrl+U clears, Tab and Left/Right navigate the relay picker, and Ctrl+L switches 5 languages live">
</p>

<p align="center">
  <em>On-screen keys show every action live: <code>↓</code>/<code>↑</code> browse | <code>Ctrl+R</code> + <code>PgUp</code>/<code>PgDn</code> scroll Markdown | <code>auth</code> + <code>Ctrl+U</code> search | <code>Tab</code> + <code>→</code>/<code>←</code> relay | <code>Ctrl+L</code> 5 languages.</em>
</p>

## What it does

- **Hand a session from one agent to another (`Tab`).** Move a closed or active Claude Code, Codex or Antigravity conversation into another agent (or into a fresh session of the same agent) in two keypresses: `Tab`, then a card number (`1`..`3`). The original session stays untouched. No MCP server, hooks or plugins need to be installed first.
- **Search titles, folders and your past prompts instantly.** Type directly in the list to fuzzy-match titles, folder names and agent names, or match words across the messages you wrote. Narrow further with `dir:<text>` and `agent:<prefix>`.
- **Read rendered Markdown transcripts, latest message first.** Conversations open anchored to the newest turn with headings, checklists, aligned box-grid tables and properly fenced code blocks. Hover the preview and scroll with the mouse wheel, or press `Ctrl+R` to scroll with the keyboard.
- **Resume safely even after moving folders (`Enter`).** If a Claude Code project folder was moved or renamed, sessiontower writes a byte-identical copy only when the target path is empty (or extends an older prefix copy), and refuses to overwrite diverged histories.
- **Launch from one shortcut in your terminal or shell.** `sessiontower integrate <target>` prints a ready-to-paste snippet for WezTerm, Ghostty, kitty, Alacritty, Rio, foot, Windows Terminal, tmux, Zellij, zsh, bash, fish, PowerShell, Nushell, Elvish, xonsh or Clink.
- **Use it in 5 languages (`Ctrl+L`).** Ships with English, Korean, Japanese, Simplified Chinese and Spanish across the TUI, CLI help and relay opening message. Switch languages live during any run without editing `config.toml`.

## Install

| OS / Channel | Command |
|--------------|---------|
| macOS, Linux | `curl --proto '=https' --tlsv1.2 -LsSf https://github.com/CHOOSLA/sessiontower/releases/latest/download/sessiontower-installer.sh \| sh` |
| Windows (PowerShell) | `powershell -ExecutionPolicy Bypass -c "irm https://github.com/CHOOSLA/sessiontower/releases/latest/download/sessiontower-installer.ps1 \| iex"` |
| Homebrew | `brew install CHOOSLA/tap/sessiontower` |
| Scoop | `scoop bucket add choosla https://github.com/CHOOSLA/scoop-bucket` then `scoop install sessiontower` |
| winget | `winget install CHOOSLA.sessiontower` |
| Cargo | `cargo install --locked sessiontower` (or `--git https://github.com/CHOOSLA/sessiontower`) |

Release archives for Windows x86_64, macOS (Apple silicon and Intel) and Linux x86_64 and aarch64 (static musl) are published on the [releases page](https://github.com/CHOOSLA/sessiontower/releases), each with a `.sha256` checksum.

Verify your setup afterwards:

```sh
sessiontower doctor
```

It reports detected agents, root folders, readable session counts, skipped records, cache and state paths, config/contrast/skill warnings, and startup and frame timings from your last TUI launch.

## Quick start

```sh
sessiontower                               # open the full-screen TUI
sessiontower list --json                   # sessions newest first (JSON schema v1)
sessiontower search "dir:api login bug"    # same matching as the TUI filter
sessiontower show claude:1f3a --brief      # latest turns preview
sessiontower show claude:1f3a --transcript # paged cleaned transcript used by fallback relay
sessiontower show claude:1f3a --transcript --last 5 # slice latest 5 turns (or --from-turn N)
sessiontower show claude:1f3a --json       # full cleaned transcript as JSON
sessiontower resume claude:1f3a            # resume in original agent and folder
sessiontower relay claude:1f3a --to codex  # stage 2-tier bundle and hand off to Codex
sessiontower relay claude:1f3a --copy      # copy masked Markdown handoff (OS clipboard or OSC 52)
sessiontower relay claude:1f3a --output    # export masked Markdown handoff file (non-overwriting)
sessiontower relay claude:1f3a --to codex --note "Keep API stable" --last 5 --cwd here
sessiontower relay claude:1f3a --to codex --no-bundle --print  # legacy command-mode dry-run
sessiontower relay --clean                 # remove tracked handoff bundles and prune registry
sessiontower new codex                     # start a new session in the current folder
```

Global options work on any command: `--lang <tag>` (such as `en`, `ko`, `ja`, `zh`, `es`; overrides `ui.language` for one run), `--after-exit <shell|close>` (overrides `launch.after_exit`), and `--screen-reader` (replaces the full-screen TUI with plain numbered prompts).

References (`<ref>`) accept `<agent>:<id-or-unique-prefix>` (such as `codex:019b2c4e`) or a bare id prefix unique across agents. Add `--print` to `resume`, `relay` or `new` to inspect the rendered command without launching an agent.

## How relay works

```text
  1. Pick any session          2. Press Tab (optional n/s/d/c/e)    3. Target reads BRIEF.md once
 +--------------------+       +----------------------------------+       +---------------------------+
 | Claude / Codex /   |  -->  | 1..3 launch target (2-key fast   |  -->  | .sessiontower/handoff/    |
 | Antigravity (local)|       | path), or c copy / e export      |       | <id>/BRIEF.md +           |
 +--------------------+       +----------------------------------+       | TRANSCRIPT.md (masked)    |
                                                                         +---------------------------+
```

When you relay a session, sessiontower stages a sandbox-friendly two-tier handoff bundle inside the target workspace at `.sessiontower/handoff/<bundle-id>/` containing `BRIEF.md` (capped at 24,000 characters, read once), `TRANSCRIPT.md` (full masked history for on-demand lookup), and `bundle.json` (integrity hashes). It hides `.sessiontower/` via `.git/info/exclude` without ever touching tracked `.gitignore` files, sets owner-only permissions (`0700`/`0600` on Unix; verified-private ACL inheritance preserving Windows sandbox capability SIDs on Windows, with strict `D:P` fallback on non-private roots), tracks bundles in a locked registry for automatic 24-hour expiry cleanup (plus immediate `sessiontower relay --clean`), and falls back cleanly to a user temp directory or the legacy `show <ref> --transcript` command mode (`--no-bundle`) when a workspace is read-only or unavailable.

- **Optional Relay Picker controls (2-keypress default kept).** Press `Tab` then `1`..`3` to launch immediately with the smart brief and session folder, or refine before launching: `n` adds a steering note, `s` cycles turn slices (`Smart`, `Last 5`, `Last 15`, `Last 30`, `From top`, `Full`), `d` toggles between the session folder and current folder, `c` copies a masked Markdown handoff (native clipboard, bounded OSC 52 on interactive SSH TTYs, or saved file fallback), and `e` exports a non-overwriting Markdown file without closing the picker.
- **No fragile format conversion.** It never writes undocumented session files into another agent's store; the receiving agent reads a clean, masked brief and transcript directly.
- **Paged fallback for long conversations.** With `--no-bundle` (or when staging fails), output is split into pages of at most 20,000 characters, each ending with the exact command (preserving `--last` or `--from-turn`) for the next page.
- **Best-effort secret masking before every truncation.** Known credential formats (API keys, access tokens, private keys, `password=` assignments) are replaced with `[secret masked]` before cutting titles, footprints, notes, briefs, transcripts, clipboard copies, or file exports. Masking reduces accidental exposure but cannot catch unrecognised formats. Run `sessiontower relay <ref> --to <agent> --print` and `sessiontower show <ref> --transcript` to review sensitive conversations before relaying, and add custom regexes with `relay.extra_secret_patterns`. The TUI's own screen is not masked.

## Supported agents

| Agent | ID | Default store | Override order | Resume (`Enter`) | Relay (`Tab`) | Optional skill path |
|-------|----|---------------|----------------|------------------|---------------|---------------------|
| Claude Code | `claude` | `~/.claude` | `agents.claude.root`, `CLAUDE_CONFIG_DIR`, default | yes (incl. safe folder relocation) | source and target | `<agent root>/skills/sessiontower/` |
| Codex CLI | `codex` | `~/.codex` | `agents.codex.root`, `CODEX_HOME`, default | yes | source and target | `<agent root>/skills/sessiontower/` |
| Antigravity CLI | `agy` | `~/.gemini/antigravity-cli` | `agents.agy.root`, default | yes | source and target | `~/.gemini/config/skills/sessiontower/` |

Disable any agent with `enabled = false` under `[agents.<id>]`, or override its `resume`, `start`, `new`, `color`, `glyph`, `art` or `skills` keys in `config.toml` (see [Configuration](#configuration-and-accessibility) and [Companion agent skill](#companion-agent-skill)).

## TUI keys and mouse

| Input | Action |
|-------|--------|
| `↑` / `↓`, `PgUp` / `PgDn`, `Home` / `End` | Move session selection (or scroll transcript while in Preview focus) |
| Type / `Backspace` / `Ctrl+W` | Edit filter (`dir:<text>` and `agent:<prefix>` supported) |
| `Ctrl+U` | Clear the search filter |
| `Enter` | Resume the selected session in its own agent and folder |
| `Tab` | Open the relay picker to hand the session to another agent |
| `Ctrl+O` | Open the picker to start a new session in the current folder |
| `Ctrl+R`, `Alt+→` | Enter / leave Preview scroll focus (`Alt+↑↓` scrolls without leaving List) |
| `Ctrl+A` | Cycle agent filter tabs (All, Claude, Codex, Antigravity) |
| `Ctrl+D` | Toggle between all folders and the current folder |
| `Ctrl+L` | Cycle interface language live (`en`, `ko`, `ja`, `zh`, `es`) for this run |
| `Ctrl+T`, `Ctrl+/` | Show / hide the preview pane |
| `Esc` | Leave Preview focus, close picker, or quit (ignored during first 400 ms to avoid accidental startup exit) |
| Mouse wheel over preview | Scroll transcript up / down 3 lines without clicking or changing focus |
| Mouse wheel over list / picker | Move session selection / cycle highlighted picker card |
| Left click | Select session, toggle agent tab, folder pill or language badge, focus preview, or pick a card |

All six primary actions (`resume`, `relay`, `new_session`, `folder_toggle`, `preview_toggle`, `clear_filter`) can be rebound under `[keys]` in `config.toml`. Rebound keys take precedence over secondary shortcuts (`Ctrl+R`, `Ctrl+L`, `Ctrl+A`, `Ctrl+N/P/J/K/W`, `Ctrl+/`, `Alt+←/→`). Full rules are in [keys.md](specs/001-session-relay/contracts/keys.md).

## Terminal and shell hotkeys

`sessiontower integrate <target>` prints a snippet that opens the list on a key press in the current folder:

| Target | Where the snippet goes | Default key |
|--------|------------------------|-------------|
| `wezterm` | `wezterm.lua`, after `config` is created (uses `phys:N` for IME safety) | Alt+Shift+N (Windows/Linux) / Cmd+Shift+N (macOS) |
| `ghostty` | `~/.config/ghostty/config` (sends `\x1bN` to shell widget; comments include Linux `+new-window -e` and macOS 1.3+ AppleScript) | Alt+Shift+N / Cmd+Shift+N |
| `kitty` | `~/.config/kitty/kitty.conf` | Alt+Shift+N (Linux) / Cmd+Shift+N (macOS) |
| `alacritty` | `~/.config/alacritty/alacritty.toml` | Alt+Shift+N / Cmd+Shift+N |
| `rio` | `~/.config/rio/config.toml` (sends `\x1bN` to active shell widget) | Alt+Shift+N / Cmd+Shift+N |
| `foot` | `~/.config/foot/foot.ini` (sends `\x1bN` to active shell widget) | Alt+Shift+N |
| `wt` (`windows-terminal`) | Windows Terminal `settings.json` (`actions` + `keybindings`) | Alt+Shift+N |
| `tmux` | `~/.tmux.conf` (tmux 3.2 or later) | Alt+Shift+N or prefix, then R |
| `zellij` | `~/.config/zellij/config.kdl` | Alt+Shift+N |
| `zsh` | `~/.zshrc` (`emacs` and `viins`) | Alt+Shift+N or Ctrl+X, then R |
| `bash` | `~/.bashrc` (`emacs` and `vi-insert`) | Alt+Shift+N or Ctrl+X, then R |
| `fish` | `~/.config/fish/config.fish` (Fish 3.x and 4.x, `default` and `insert`) | Alt+Shift+N or Ctrl+X, then R |
| `pwsh` (`powershell`) | `$PROFILE` (PSReadLine; keeps `Ctrl+X` Cut intact) | Alt+Shift+N |
| `nushell` (`nu`) | `~/.config/nushell/config.nu` | Alt+Shift+N or Ctrl+O |
| `elvish` | `~/.config/elvish/rc.elv` | Alt+Shift+N or Ctrl+O |
| `xonsh` | `~/.xonshrc` | Alt+Shift+N or Ctrl+X, then R |
| `clink` (`cmd`) | Clink scripts directory (`clink info`) | Alt+Shift+N or Ctrl+X, then R |

For example: `sessiontower integrate zsh >> ~/.zshrc`.

Desktop terminals (WezTerm, Ghostty IPC example, kitty, Alacritty, Windows Terminal) often do not see the PATH set by your shell, so their snippets embed the absolute path to `sessiontower` at the time you ran `integrate`. Ghostty, Rio and foot send `Alt+Shift+N` (`\x1bN`) so the active shell widget inherits the current prompt folder; for Ghostty you can also use the included macOS 1.3+ AppleScript or Linux `ghostty +new-window -e` command to open a new tab or window even while an agent is running. Popups (tmux, Zellij) and shell widgets pass `--after-exit close` so they close when the agent finishes; tabs keep a shell open unless you set `launch.after_exit = "close"`. Windows Terminal opens the new tab in the profile's starting folder because key actions cannot read the active shell's working directory.

## Companion agent skill

`sessiontower skill install` installs an optional `sessiontower` skill into each detected agent's skill folder so you can ask an agent to find and read a past session ("the Codex session about login") through the same `--json` CLI. Relaying works without it.

The installer writes only into an absent folder, or updates a folder containing its marker file when all installed files are unchanged since this tool wrote them (if any file was edited, it exits with code 6 without overwriting). Use `--dry-run` to preview target folders and `--agent <id>` (repeatable) to limit installation to specific agents.

## Configuration and accessibility

Everything works with zero configuration. To customise settings, create `config.toml` at:

- Linux / macOS: `$XDG_CONFIG_HOME/sessiontower/config.toml` (defaults to `~/.config/sessiontower/config.toml`; macOS also accepts `~/Library/Application Support/sessiontower/config.toml`)
- Windows: `%APPDATA%\sessiontower\config.toml`

Set `SESSIONTOWER_CONFIG` to use another path. Base keys are documented in [config.md](specs/001-session-relay/contracts/config.md), and rich handoff contracts (`[relay]`, unified CLI, picker keys, and bundle format) live under [specs/002-relay-handoff/contracts/](specs/002-relay-handoff/contracts/).

- **`[relay]` options:** `stage_bundle` (`true`), `brief_turns` (`8`), `clipboard_max_chars` (`32000`), `bundle_ttl_hours` (`24`), `max_bundles` (`50`), and `extra_secret_patterns` (`[]`).

- **Languages:** `ui.language = "auto"` follows your OS language, falling back to English when untranslated. Shipped languages are `en`, `ko`, `ja`, `zh` and `es`.
- **Themes and contrast:** `ui.theme = "auto"` auto-detects light or dark terminals once per launch (via OSC 11); set `"dark"` or `"light"` if needed. Every colour is checked against a 4.5:1 WCAG contrast ratio, and `NO_COLOR` turns colour output off.
- **Screen reader and motion:** Pass `--screen-reader` (or set `ui.screen_reader = true`, which implies `reduce_motion`) for plain numbered prompts without alternate-screen cursor movement. Set `ui.reduce_motion = true` for static card art.
- **Card art:** Animated 3D wordmarks (`CLAUDE`, `CODEX`, `AGY`) are generated from the built-in pixel font. Override any agent locally with `agents.<id>.glyph` or point `agents.<id>.art` at a plain-text `.frames` file (frames separated by `---`) or an `.svg` path outline.

## Uninstall

Remove the `sessiontower` binary via the package manager you used (for example `brew uninstall sessiontower`, `scoop uninstall sessiontower`, `winget uninstall CHOOSLA.sessiontower`, or `cargo uninstall sessiontower`), then optionally delete the config/cache/state folders reported by `sessiontower doctor` and any `sessiontower/` folders created by `sessiontower skill install`.

## Verification and demo

```sh
cargo test --workspace --locked          # unit, snapshot (insta) and PTY E2E tests
cargo xtask ftl-check                    # verify all 5 Fluent locales (en, ko, ja, zh, es)
cargo xtask budget                       # release performance and 60fps frame-drop check
cargo xtask budget --live                # watch the 1,000-session / 25 MiB benchmark live
```

To regenerate [docs/relay-hero.png](docs/relay-hero.png) and [docs/demo.gif](docs/demo.gif) from isolated synthetic sessions with [VHS](https://github.com/charmbracelet/vhs):

```sh
cargo build --release --locked -p sessiontower
cargo run -p xtask --locked -- demo
vhs docs/demo/hero.tape
vhs docs/demo/demo.tape
python docs/demo/overlay_keys.py
```

## License

MIT or Apache-2.0, at your option. Third-party product names are referenced solely to identify compatible local CLIs.
