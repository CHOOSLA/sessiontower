# Usage

Full reference for `sessiontower` CLI commands, TUI keyboard and mouse controls, and terminal/shell hotkeys.

## CLI commands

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
sessiontower doctor                        # inspect agents, paths, counts and timings
```

Global options work on any command:
- `--lang <tag>`: override `ui.language` for one run (`en`, `ko`, `ja`, `zh`, `es`)
- `--after-exit <shell|close>`: override `launch.after_exit`
- `--screen-reader`: replace the full-screen TUI with plain numbered prompts

References (`<ref>`) accept `<agent>:<id-or-unique-prefix>` (such as `codex:019b2c4e`) or a bare ID prefix unique across agents. Add `--print` to `resume`, `relay`, or `new` to inspect the rendered command without launching an agent.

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

### Relay picker controls

Press `Tab` then `1`..`3` to launch immediately with the smart brief and session folder, or refine before launching:
- `n`: add a steering note
- `s`: cycle turn slices (`Smart`, `Last 5`, `Last 15`, `Last 30`, `From top`, `Full`)
- `d`: toggle between the session folder and current folder
- `c`: copy a masked Markdown handoff (native clipboard, bounded OSC 52 on SSH TTYs, or saved file fallback)
- `e`: export a non-overwriting Markdown file without closing the picker

All six primary actions (`resume`, `relay`, `new_session`, `folder_toggle`, `preview_toggle`, `clear_filter`) can be rebound under `[keys]` in `config.toml`. Full rules are in [keys.md](../specs/001-session-relay/contracts/keys.md).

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

Notes:
- Desktop terminals (WezTerm, Ghostty IPC example, kitty, Alacritty, Windows Terminal) often do not inherit your shell `PATH`, so their snippets embed the absolute path to `sessiontower` at the time you ran `integrate`.
- Ghostty, Rio, and foot send `Alt+Shift+N` (`\x1bN`) so the active shell widget inherits the current prompt folder. Ghostty also includes macOS 1.3+ AppleScript and Linux `ghostty +new-window -e` examples in comments for opening a new tab or window even while an agent is running.
- Popups (tmux, Zellij) and shell widgets pass `--after-exit close` so they close when the agent finishes; tabs keep a shell open unless you set `launch.after_exit = "close"`.
- Windows Terminal opens the new tab in the profile's starting folder because key actions cannot read the active shell's working directory.

## Uninstall

Remove the `sessiontower` binary via your package manager (`brew uninstall sessiontower`, `scoop uninstall sessiontower`, `winget uninstall CHOOSLA.sessiontower`, or `cargo uninstall sessiontower`), then optionally delete the config, cache, and state folders reported by `sessiontower doctor` and any `sessiontower/` folders created by `sessiontower skill install`.
