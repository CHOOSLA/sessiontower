# Changelog

Notable changes to sessiontower. The format follows
[Keep a Changelog](https://keepachangelog.com/en/1.1.0/) and versions follow
[Semantic Versioning](https://semver.org/). The release workflow copies the section named after
the tagged version into the GitHub release, so each section is written in the shape of
[.github/release-notes-template.md](.github/release-notes-template.md).

## [Unreleased]

## [0.3.0] - 2026-12-31

Expands `sessiontower integrate` to 17 terminals, multiplexers and shells with conflict-free
unified shortcuts (`Alt+Shift+N` on Windows and Linux, `Cmd+Shift+N` on macOS) verified across
real Windows, Ubuntu Linux and macOS host binaries, and fixes the cold-cache first-launch empty
list flash.

### Added

- Eight new `sessiontower integrate` targets (`ghostty`, `alacritty`, `rio`, `foot`, `nushell`,
  `elvish`, `xonsh`, `clink`) plus four CLI aliases (`windows-terminal`, `powershell`, `nu`,
  `cmd`), bringing total integration coverage to 17 canonical targets.
- Universal `\x1bN` keybind bridge for Ghostty, Rio and foot so `Alt+Shift+N` / `Cmd+Shift+N`
  triggers the active shell widget, alongside Ghostty Linux D-Bus IPC (`ghostty +new-window -e`)
  and macOS Ghostty 1.3+ AppleScript (`new surface configuration`) snippets.
- Cross-OS `cargo xtask preflight` and an opt-in `pre-push` hook running format, clippy,
  workspace tests, FTL checks and packaging validation before pushing.
- Substantive integration verification tests covering real `wezterm show-keys --lua`,
  `ghostty +validate-config`, `kitty +runpy`, `foot --check-config`, `tmux list-keys`,
  `zellij setup --check`, `pwsh` PSReadLine 3-mode collision checks and live interactive PTY
  E2E runs across `bash`, `zsh`, `fish`, `pwsh`, `nushell` and `elvish`.

### Changed

- Unified integration shortcuts on conflict-free `Alt+Shift+N` (Windows and Linux) and
  `Cmd+Shift+N` (macOS), removing collisions with WezTerm `ReloadConfiguration`, kitty window
  resize (`Ctrl+Shift+R`), foot scrollback search (`Ctrl+Shift+R`) and PowerShell Windows-mode
  `Ctrl+X` Cut.
- WezTerm integration now binds `phys:N` with `ALT|SHIFT` (Windows and Linux) and `SUPER|SHIFT`
  (macOS) without requiring `config.leader`.
- PowerShell integration launches `sessiontower` via `Start-Process -NoNewWindow -Wait` inside
  PSReadLine's `Alt+N` handler so ConPTY attaches cleanly without triggering
  `tui-terminal-required`.

### Fixed

- Cold-cache first-launch UI: start the background session scan before drawing the first TUI
  frame and show a localized loading indicator (`tui-loading-sessions`) across all 5 languages
  instead of flashing "No sessions found" before the initial index finishes.
- macOS Zsh ZLE widget: prefer `<"$TTY"` (`/dev/ttysNNN`) over `</dev/tty` when fd 0 is
  redirected to `/dev/null`, preventing macOS `kqueue` input reader initialization failures.

### Upgrading

- If you previously added a `sessiontower integrate` snippet, re-run
  `sessiontower integrate <target>` to adopt the conflict-free `Alt+Shift+N` / `Cmd+Shift+N`
  bindings and the macOS Zsh `<"$TTY"` / PowerShell `Start-Process` fixes.
- No existing config keys were removed or changed.

### Translations

- `en`: complete
- `es`: complete
- `ja`: complete
- `ko`: complete
- `zh`: complete

## [0.2.0] - 2026-12-30

Adds sandbox-safe two-tier handoff bundles, interactive relay picker controls, standalone
Markdown export, native clipboard delivery with bounded OSC 52 fallback, and unified CLI flags
for handing conversations between Claude Code, Codex and Antigravity.

### Added

- Two-tier sandbox-safe handoff bundles (`Workspace` under `.sessiontower/handoff/<id>/` with
  automatic `info/exclude` management, falling back to `UserTemp` and `CommandFallback`) with
  `BRIEF.md`, `TRANSCRIPT.md`, SHA-256 chain verification and a locked cleanup registry
  (`sessiontower relay --clean`).
- Interactive relay picker controls (`n` steering note, `s` turn slice cycle, `d` target folder
  toggle, `c` copy and `e` export) in both the full-screen TUI and `--screen-reader` mode.
- Standalone secret-masked Markdown export (`--output`), native clipboard delivery (Win32
  privacy exclusion formats, `pbcopy`, `wl-copy`/`xclip`/`xsel`) with SSH-first bounded OSC 52
  (including `$TMUX` DCS passthrough) and non-overwriting file fallback (`--copy`).
- Unified CLI options on `relay` (`--note`, `--last`, `--from-turn`, `--full`, `--cwd`,
  `--no-bundle`, `--copy`, `--output`, `--clean`, `--json`) and `--from-turn` / `--last` on
  `show --transcript`, plus handoff root/registry status in `sessiontower doctor`.

### Changed

- `sessiontower relay` stages a two-tier bundle by default unless `--no-bundle` is passed.
  `--print` remains read-only and outputs a `relay_plan` JSON document when combined with
  `--json`.
- `sessiontower show --transcript` accepts `--last` and `--from-turn` filtering.

### Fixed

- Windows sandbox compatibility: verified-private workspace roots preserve ACL inheritance so
  `CodexSandboxUsers` and Restricted-Token capability SIDs can read `BRIEF.md` while shared
  directories (`Everyone`, `Authenticated Users`, `BUILTIN\Users`) fall back to `UserTemp`.
- Cross-platform protected-path canonicalization now resolves the deepest existing ancestor
  prefix so symlinked roots (such as macOS `/var -> /private/var`) and Windows 8.3 short paths
  are enforced even when protected subpaths do not yet exist.
- Resolved Unix-only `clippy` lints in `handoff.rs` and Unix PTY `ESC`-prefix byte coalescing
  in `tui_pty.rs`.

### Upgrading

- Run `sessiontower skill install` to refresh the embedded `sessiontower` skill for the new
  bundle and relay flags.
- No existing config keys were removed; new `[relay]` settings are optional with safe defaults.

### Translations

- `en`: complete
- `es`: complete
- `ja`: complete
- `ko`: complete
- `zh`: complete

## [0.1.0] - 2026-12-30

First release: one list of Claude Code, Codex and Antigravity sessions, from which a session
can be resumed in its own agent or handed to another agent.

### Added

- A full-screen list of all sessions of Claude Code, Codex and Antigravity, newest first. Typing
  filters it, `dir:<text>` matches folders, `agent:<prefix>` or `Ctrl+A` filters by agent, and
  Ctrl+D switches between all folders and the current one.
- Enter resumes a session in its own agent and folder. A session whose copies have diverged is
  marked in the list and is not resumed.
- A bottom-first preview pane rendering Markdown (headings, checklists, aligned box-grid tables
  and closed 4-sided code blocks) with the session's title, time span, turn count, folder and
  last exchanges, plus hover-wheel and `Ctrl+R` keyboard scrolling into earlier turns. Also
  printed by `sessiontower show <ref> --brief`.
- Relaying: Tab opens a centered agent picker with original 3D extruded wordmarks (`CLAUDE`,
  `CODEX`, `AGY`) and custom glyph/art overrides, and the chosen agent starts with a short
  opening message that tells it to read the conversation with
  `sessiontower show <ref> --transcript`. The transcript is cleaned, paged and has common secret
  formats masked.
- Ctrl+O and `sessiontower new <agent>` start a new session in the current folder.
- Commands for scripts and other agents: `list`, `search`, `show`, `resume`, `relay` and `new`,
  with `--json` where the output is data.
- `sessiontower doctor` shows which agents were found, where their sessions are, how many could
  be read and how long the last launch took.
- `sessiontower integrate <target>` prints a key-binding snippet for WezTerm, tmux, Zellij,
  kitty, Windows Terminal, zsh, bash, fish and PowerShell.
- `sessiontower skill install` adds an optional `sessiontower` skill to each agent in use. It
  writes only into a folder that does not exist yet, or one it wrote itself that has not been
  changed.
- Five complete shipped languages (`en`, `ko`, `ja`, `zh`, `es`), chosen from the OS language,
  `--lang` or `ui.language`, with live `Ctrl+L` switching during any TUI run without editing
  `config.toml`.
- Dark and light themes that follow the terminal background (with a Windows ConPTY OSC 11
  ordering guard and CJK wide-character modal border clearing), `NO_COLOR` support, and a
  `--screen-reader` front-end with numbered lines and plain prompts.
- Release archives for Windows x86_64, macOS (Apple silicon and Intel) and Linux x86_64 and
  aarch64, with shell and PowerShell installers, Homebrew, Scoop, winget and crates.io
  (`cargo install sessiontower`).

### Agent formats

- Claude Code transcripts as written by version 2.1, Codex rollouts including the 2025 header
  and Antigravity conversations. Record types the tool does not know are skipped and counted
  in `doctor`.

### Translations

- `en`: complete
- `es`: complete
- `ja`: complete
- `ko`: complete
- `zh`: complete
