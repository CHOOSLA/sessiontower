# Phase 0 Research: Session Relay

Sources of evidence: the owner's working prototype (WezTerm + Python `resume_tui.py` +
`convo.py` + Rust `handoff-modal`, measured on Windows 11, 845 sessions, 2026-12-08), and a
survey of comparable open-source projects (see end).

## R1. Implementation language and packaging

- **Decision**: Rust, one binary per target, no runtime dependencies.
- **Rationale**: Prototype measurements — the same animated card picker took 47 ms/frame
  (median) in Python vs 0.85 ms in Rust at 150×40; Python interpreter start alone is ~45 ms,
  i.e. the whole first-frame budget (Constitution IV). A single binary is also what makes
  fzf/zoxide/atuin installable everywhere (Constitution I).
- **Alternatives considered**: Python via `uvx` (fast-resume does this; easy to ship but cannot
  meet the 50 ms budget and needs uv/Python); Go + Bubble Tea (agent-deck; equally viable, but
  the existing renderer is Rust); Electron/Tauri app (contradicts the project's reason to
  exist: heavy desktop apps).

## R2. TUI stack and fuzzy matching

- **Decision**: ratatui on crossterm for layout and input; `nucleo` (the matcher used by the
  Helix editor) for fuzzy filtering; the existing braille z-buffer renderer from
  `handoff-rs` ported as a ratatui widget for the card animation.
- **Rationale**: crossterm already proved correct on Windows ConPTY in the prototype (key
  release events must be filtered). nucleo handles 100k+ items incrementally and supports
  Unicode. An embedded matcher removes the fzf dependency and the per-move process spawn.
- **Alternatives considered**: shelling out to fzf (prototype path; needs fzf installed, and
  preview spawns a process per cursor move: measured 90–250 ms); `skim` as a library (heavier,
  owns the whole screen, harder to host the card picker).

## R3. Fast listing: index cache and refresh strategy

- **Decision**: Keep a versioned on-disk index in the user cache dir keyed by transcript path
  with (size, mtime). On launch: render immediately from the index, then rescan in a background
  thread and swap rows in place, keeping the selection by (agent, session id).
- **Rationale**: Prototype profiling found listing cost dominated by filesystem calls, not
  parsing: a double directory walk, a separate `stat` per file, and re-reading 1,383 Antigravity
  title files every launch. Fixing those took listing from 0.6–0.8 s to 0.15 s; showing the
  cached list first and reloading in place (fzf `reload-sync` + `--id-nth`) removed it from the
  perceived path entirely. The Rust design keeps both ideas.
- **Directory scanning**: use directory iteration that returns metadata with the entry
  (Windows `FindFirstFile` data via `std::fs::read_dir` + `DirEntry::metadata` is cheap on
  Windows; on Unix use `metadata` only for candidates matching the adapter's file pattern).
  Parse only files whose (size, mtime) changed, and for append-only JSONL parse only the new tail.
- **Alternatives considered**: full-text search index (tantivy, as fast-resume does) — deferred
  to a follow-up feature; filesystem watchers — unnecessary for a launcher that lives seconds.

## R4. Preview

- **Decision**: In-process preview rendered on a worker thread, debounced ~30 ms after the
  selection settles, with a brief cache keyed by (path, size, mtime).
- **Rationale**: Prototype: first preview of a 23 MB transcript took ~130 ms to parse; a cached
  brief brought repeat previews to the process-spawn floor (~90 ms). In-process removes the
  spawn, so repeats drop to ≪ 30 ms (SC-002). For first views, read the file **backwards** for
  the last N turns rather than parsing from the start.

## R5. Agent adapters (what we know about each store)

Observed on the owner's machines (Windows/macOS/Linux) and encoded in `convo.py`; none of these
formats is officially documented, hence fixtures (Constitution III).

| Agent | Location (override) | Session file | Title source | Resume | Start with message |
|-------|---------------------|--------------|--------------|--------|--------------------|
| Claude Code | `~/.claude/projects/<slug>/` (`CLAUDE_CONFIG_DIR`) | `<uuid>.jsonl`; `agent-*.jsonl` and `<id>/subagents/` are sub-agents | summary / first user prompt | `claude --resume <id>` | `claude -n <name> <prompt>` |
| Codex CLI | `~/.codex/sessions/**/rollout-*.jsonl`, `archived_sessions/` (`CODEX_HOME`) | `rollout-<ts>-<uuid>.jsonl` | `session_index.jsonl` thread name / first prompt | `codex resume <id>` | `codex <prompt>` |
| Antigravity CLI | `~/.gemini/antigravity-cli/brain/<id>/.system_generated/logs/transcript.jsonl` (`AGY_HOME`) | per-conversation dir | `annotations/<id>.pbtxt` `title:` (octal-escaped UTF-8) | `agy --conversation <id>` | `agy -i <prompt>` |

- **Claude Code resume quirk**: `claude --resume` only searches the project folder derived from
  the *current* directory (slug = every non-alphanumeric char → `-`). A session recorded under
  another path (or another machine's path) fails with "Failed to resume session". Decision:
  before resuming, place a byte-identical copy at the expected slug; never overwrite a copy that
  is longer or not a prefix of the source (prototype `prepare_claude`, Constitution II).
- **Duplicates**: the same id can exist twice (synced folders); keep the largest file.
- **Sub-agents**: Claude `agent-*`, Antigravity sub-agent conversations (first SYSTEM_MESSAGE
  matches a sender pattern) are hidden.
- **Next adapters**: Gemini CLI, OpenCode (both appear in comparable tools); out of v1.

## R6. Relay (handoff) mechanism

- **Decision**: Start the target agent's CLI with an opening message composed of: a header
  naming source agent, short id and title; an inline brief bounded to 3,000 characters; and, if
  the companion skill is installed for that target, an instruction to load the full transcript
  via `agent-relay show <ref> --full`.
- **Rationale**: Works with zero setup (brief inline) and scales to full context when the skill
  exists — the prototype used the skill-pull form successfully across all three agents. The
  3,000-char bound keeps the argument well under the Windows 32,767-char command-line limit
  after quoting.
- **Alternatives considered**: writing the native transcript format of the target agent
  (session-porter, claude-codex-bridge do this) — rejected: two undocumented formats to
  write, breaks silently on updates, and risks agent data (Constitution II). Passing a file path
  for the agent to read — rejected as the default because agents may prompt for permission to
  read outside the workspace; kept as an option.

## R7. Launching the agent from the launcher

- **Decision**: Unix: `chdir` to the session folder and `exec` the agent through the user's
  login shell (`$SHELL -l -i -c '<cmd>; exec $SHELL -l -i'`) so aliases/PATH from shell
  profiles apply and the tab stays usable after the agent exits. Windows: spawn the user's
  shell (`pwsh` if present, else `powershell`) with `-NoExit -Command <cmd>`. Configurable
  `after_exit = "shell" | "close"` and `use_shell = true | false`.
- **Rationale**: Prototype lessons — terminals spawn launchers with a minimal GUI PATH (macOS),
  and users wrap agents in shell functions; running through a login shell finds them.

## R8. Terminal integration surface

- **Decision**: Ship `agent-relay integrate <target>` that prints a snippet, plus docs. Targets:
  WezTerm (`SpawnCommandInNewTab` from a key binding), tmux (`display-popup -E`, 3.2+), Zellij
  (`zellij run --floating`), kitty (`launch --type=tab`), Windows Terminal (`wt -w 0 nt`),
  shell widgets (zsh `bindkey` widget, bash `bind -x`, fish `bind`, PowerShell
  `Set-PSReadLineKeyHandler`).
- **Rationale**: The key belongs to the user's environment; the binary stays terminal-agnostic.
- **Startup keystroke leak**: the prototype saw Esc arriving in the first ~0.4 s of a new tab
  and closing the picker; ignore Esc for the first 400 ms.

## R9. Companion skill and optional MCP

- **Decision**: One `SKILL.md` (Agent Skills format) that calls the CLI's `--json` commands.
  `agent-relay skill install` copies it into each detected agent's user skill folder —
  observed: `~/.claude/skills/`, `~/.codex/skills/`, `~/.gemini/config/skills/` — creating a
  new folder only, never editing existing ones. MCP server (`agent-relay mcp`, stdio) is a P3
  follow-up exposing the same commands.
- **Rationale**: Constitution VI — agents and the TUI must see the same parser output. The
  owner's current setup keeps a separate Python parser for the skill; this design removes it.

## R10. Card art

- **Decision**: Original art only (Constitution VII). Two built-in styles: (a) "glyph" — an
  extruded, slowly rotating 3D rendering of the agent's configured glyph/letter through the
  braille z-buffer renderer; (b) "still" — a static coloured monogram for reduce-motion.
  Users may supply their own frames file (plain text frames) or an SVG path to extrude.
- **Rationale**: The prototype's renderer (SDF bevel extrusion, 30 fps, ~1 ms/frame) is
  reusable with any outline; only the third-party outlines/mascots must go.

## R11. Distribution

- **Decision**: `dist` (axodotdev, formerly cargo-dist) in GitHub Actions to build all tier-1
  targets, publish GitHub Releases with checksums, a shell/PowerShell installer and a Homebrew
  tap; Scoop bucket and winget manifest updated from the release; `cargo install agent-relay`.
- **Rationale**: Constitution "built by CI, never by hand"; one tool covers most channels.

## R12. Fixture and drift testing

- **Decision**: `fixtures/<agent>/<format-version>/` holds anonymised real transcripts produced
  by an `xtask anonymize` command (replaces text with same-length lorem, keeps structure,
  ids and timestamps). Snapshot the parsed `Session`/`Turn` output with `insta`. A scheduled CI
  job installs the latest agent CLIs and runs a smoke conversation where possible, to catch
  format changes early (SC-006).

## Comparable projects surveyed

- Browse/resume across agents: angristan/fast-resume (Python/Textual, tantivy index),
  materkey/ccfullsearch, jinguo998/agent-sessions, tradchenko/claude-sessions,
  fortytwode/claude-browse (fzf).
- Move sessions between agents: jjlien06/cli-handoff, liwala/session-porter,
  AndrewAvery7/claude-codex-bridge, beverlynngroup/session-handoff, openonion/handoff.
- Run many agents: asheshgoplani/agent-deck (Go, tmux).
- Gap this project fills: one keystroke flow from finding to relaying; Antigravity support;
  terminal-agnostic single binary.
