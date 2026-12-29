# Changelog

Notable changes to sessiontower. The format follows
[Keep a Changelog](https://keepachangelog.com/en/1.1.0/) and versions follow
[Semantic Versioning](https://semver.org/). The release workflow copies the section named after
the tagged version into the GitHub release, so each section is written in the shape of
[.github/release-notes-template.md](.github/release-notes-template.md).

## [Unreleased]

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
