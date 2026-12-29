# sessiontower

[![CI](https://github.com/CHOOSLA/sessiontower/actions/workflows/ci.yml/badge.svg)](https://github.com/CHOOSLA/sessiontower/actions/workflows/ci.yml)
![MSRV 1.89+](https://img.shields.io/badge/MSRV-1.89%2B-orange)
![License MIT OR Apache-2.0](https://img.shields.io/badge/license-MIT%20%2F%20Apache--2.0-blue)

Hand off AI coding-agent conversations across Claude Code, Codex and Antigravity from one
terminal. Press `Tab` to relay a session into another agent with its cleaned transcript attached,
type to filter every local session, or press `Enter` to resume in the original agent and folder.

sessiontower is a single binary. It needs none of Python, Node, fzf, tmux or a particular
terminal. It reads the agents' session files and never changes them.

![sessiontower TUI demo](docs/demo.gif)

*`Tab` opens the 3D wordmark relay picker over your live session list and Markdown preview; `Ctrl+R` or mouse wheel scrolls latest-first transcripts; `Ctrl+L` switches English and Korean live; `Enter` resumes.*

## Highlights

- **Cross-agent relay**: Hand a session to Claude Code, Codex or Antigravity via the 3D `Tab` picker with best-effort secret masking applied to the attached transcript.
- **Latest-first Markdown preview**: Scroll full conversations with mouse wheel hover or `Ctrl+R`, starting from the newest message with headings, checklists, aligned box-grid tables and closed code blocks rendered cleanly.
- **Fast local index**: Warm first frame under 50 ms and idle memory under 30 MB across 1,000 sessions.
- **Bilingual and accessible**: Live English and Korean switching with `Ctrl+L`, OSC 11 background detection with WCAG 4.5:1 contrast checks, `NO_COLOR`, and plain line-by-line `--screen-reader` mode.
- **One-key launch**: Print ready-to-paste snippets for WezTerm, tmux, Zellij, kitty, Windows Terminal, zsh, bash, fish and PowerShell.

## Install

| OS | Command |
|----|---------|
| macOS, Linux | `curl --proto '=https' --tlsv1.2 -LsSf https://github.com/CHOOSLA/sessiontower/releases/latest/download/sessiontower-installer.sh \| sh` |
| Windows | `powershell -ExecutionPolicy Bypass -c "irm https://github.com/CHOOSLA/sessiontower/releases/latest/download/sessiontower-installer.ps1 \| iex"` |
| Homebrew | `brew install CHOOSLA/tap/sessiontower` |
| Scoop | `scoop bucket add choosla https://github.com/CHOOSLA/scoop-bucket` then `scoop install sessiontower` |
| winget | `winget install CHOOSLA.sessiontower` |
| Cargo | `cargo install --locked --git https://github.com/CHOOSLA/sessiontower sessiontower` |

Release archives for Windows x86_64, macOS (Apple silicon and Intel) and Linux x86_64 and
aarch64 (static musl) are on the [releases page](https://github.com/CHOOSLA/sessiontower/releases),
each with a `.sha256` checksum.

Run `sessiontower doctor` afterwards. It shows which agents it found, where their sessions are
and how many it could read.

## Use

```sh
sessiontower                    # the list
sessiontower list --json        # sessions newest first, for scripts and other agents
sessiontower search login bug   # same matching as the list filter
sessiontower show claude:1f3a --brief   # preview; --transcript for the whole conversation
sessiontower resume claude:1f3a
sessiontower relay claude:1f3a --to codex
```

### TUI shortcuts

| Key / Mouse | Action |
|-------------|--------|
| `Enter` | Resume the selected session in its own agent and folder |
| `Tab` | Open the agent picker to relay the session to another agent |
| `Wheel` / `Ctrl+R` | Scroll the Markdown chat preview starting from the latest message |
| `Ctrl+O` | Start a new session in the current folder |
| `Ctrl+A` | Cycle agent filter tabs (All, Claude, Codex, Antigravity) |
| `Ctrl+D` | Toggle between all folders and the current folder |
| `Ctrl+L` | Switch interface language live (English / Korean) |
| `Ctrl+U` | Clear the search filter |
| `Ctrl+/` | Toggle the preview pane |
| `Esc` | Leave preview scroll, close picker, or quit |

Use `dir:<text>` or `agent:<prefix>` inside the filter to narrow by folder or agent. All keys
and mouse actions are specified in [keys.md](specs/001-session-relay/contracts/keys.md).

## Key bindings

`sessiontower integrate <target>` prints a snippet that opens the list on a key press in the
current folder. Paste it into the file named below.

| Target | Where the snippet goes | Key |
|--------|------------------------|-----|
| `wezterm` | `wezterm.lua`, after `config` is created | Leader, then Shift+N |
| `tmux` | `~/.tmux.conf` (tmux 3.2 or later) | prefix, then R |
| `zellij` | `~/.config/zellij/config.kdl` | Alt+R |
| `kitty` | `~/.config/kitty/kitty.conf` | Ctrl+Shift+R |
| `wt` | Windows Terminal `settings.json`, merged into `actions` | Ctrl+Shift+R |
| `zsh` | `~/.zshrc` | Ctrl+X, then R |
| `bash` | `~/.bashrc` | Ctrl+X, then R |
| `fish` | `~/.config/fish/config.fish` | Ctrl+X, then R |
| `pwsh` | `$PROFILE` | Ctrl+X, then R |

For example, `sessiontower integrate zsh >> ~/.zshrc`.

Terminals you start from the desktop (WezTerm, kitty, Windows Terminal) often do not see the
PATH your shell sets, such as Homebrew's folder on macOS. Their snippets therefore call
sessiontower by the absolute path it had when you ran `integrate`. If you move the binary, run
`integrate` again. The other snippets call `sessiontower`, which must be on your shell's PATH.

Popups (tmux, Zellij) and shell widgets close when the agent exits. Tabs keep a shell open in the
session folder afterwards; set `launch.after_exit = "close"` to close them instead. Windows
Terminal opens the tab in the profile's starting folder, because a key action cannot see the
shell's current folder.

## Relaying a session

When you relay a session, the target agent starts with a short opening message. That message
tells it to run `sessiontower show <ref> --transcript` and read the conversation from there. The
printed transcript masks common secret formats, such as API keys, access tokens, private keys
and `password=` assignments, as `[secret masked]`. Masking is a best effort that reduces
accidental exposure. A secret in a format it does not recognise is passed on unchanged, so look
at a conversation before you relay it if it held credentials. You can add your own patterns
with `relay.extra_secret_patterns`. The agents' own files are never changed.

## Agent skill

`sessiontower skill install` adds an optional `sessiontower` skill to Claude Code, Codex and
Antigravity, so you can ask an agent for "the Codex session about login" and it finds and reads
it through the same commands. Relaying works without it. The command writes only into a folder
that does not exist yet, or updates one it wrote itself that you have not changed; anything
else is left alone and reported. `--dry-run` shows the folders first, and `--agent codex` limits
it to one agent. `doctor` warns when an installed skill is older than the binary.

## Language and accessibility

The interface and the relay opening message follow your OS language. English and Korean are
included. Choose one with `--lang ko` for a single run, or with `ui.language` in the config.

`--screen-reader`, or `ui.screen_reader = true`, replaces the full-screen list with numbered lines
and plain prompts. It uses no cursor movement and no alternate screen, so screen readers read it
line by line. `ui.reduce_motion = true` keeps the card art still.

The colour theme follows the terminal's background when the terminal reports it. Set
`ui.theme = "dark"` or `"light"` if it does not. Every colour is checked for a 4.5:1 contrast
ratio against the background. If a colour falls short, the default text colour is used, and
`doctor` warns about colours you set yourself. `NO_COLOR` turns all colours off.

## Configuration

Everything works without a config file. To change something, create `config.toml` in
`~/.config/sessiontower/` (macOS also accepts `~/Library/Application Support/sessiontower/`,
Windows uses `%APPDATA%\sessiontower\`), or point `SESSIONTOWER_CONFIG` at a file. Every key is
listed in [config.md](specs/001-session-relay/contracts/config.md).

## Verification and demo

```sh
cargo test --workspace --locked          # unit, snapshot (insta) and PTY E2E tests
cargo xtask budget                       # release performance and 60fps frame-drop check
cargo xtask budget --live                # watch the 1,000-session / 25 MiB benchmark live
```

To regenerate [docs/demo.gif](docs/demo.gif) from synthetic sessions with
[VHS](https://github.com/charmbracelet/vhs):

```sh
cargo build --release --locked -p sessiontower
cargo run -p xtask --locked -- demo
vhs docs/demo/demo.tape
```

## License

MIT or Apache-2.0, at your option.
