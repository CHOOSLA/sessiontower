# Implementation Plan: Session Relay

**Branch**: `main` | **Date**: 2026-12-09 | **Spec**: [spec.md](spec.md)

**Input**: Feature specification from `/specs/001-session-relay/spec.md`

## Summary

One terminal-agnostic Rust binary that indexes Claude Code, Codex CLI and Antigravity CLI
sessions, shows them in one instant list (all folders, newest first, current-folder toggle)
filtered over titles, folders and the user's own messages, previews a session, resumes it in
its own agent and folder, and relays it to another agent through an animated card picker.
A relay starts the target CLI with a short opening message that names the source session and
gives the command that prints its cleaned transcript page by page; the receiving agent reads
and summarises it itself, so nothing has to be installed in the agent (research R6).
Terminals and shells connect through thin snippets; the companion skill is optional. Design is
ported from the owner's working WezTerm + Python + Rust prototype, keeping its measured
speedups (research R3, R4) and dropping its runtime dependencies (Python, fzf, WezTerm).

## Technical Context

**Language/Version**: Rust stable (MSRV 1.85, edition 2024)

**Primary Dependencies**: clap, crossterm, ratatui, nucleo (fuzzy), serde + serde_json, postcard
(index cache), toml, directories, fluent-bundle + sys-locale (i18n), unicode-width +
unicode-segmentation (wide text), regex (secret masking), insta (tests), dist (release)

**Storage**: Cache dir — index incl. user-message search text, brief cache, title cache
(derived from agent stores only). State dir — terminal theme and last-launch stats. Optional
TOML config. No database, no full-text index (data-model persistence table).

**Testing**: `cargo test` — unit, fixture snapshot (insta) per adapter, CLI contract tests
(assert_cmd), perf check on generated 1,000-session corpus; integration snippet smoke tests.

**Target Platform**: Windows x86_64; macOS aarch64/x86_64; Linux x86_64/aarch64 (musl static).

**Project Type**: CLI + TUI with a reusable core library.

**Performance Goals**: first frame ≤ 50 ms (warm), repeat preview ≤ 30 ms, first preview of
25 MB ≤ 300 ms, animation frame ≤ 5 ms, background refresh of 1,000 sessions ≤ 300 ms.

**Constraints**: no network; never write to agent stores except the guarded Claude relocation
copy (only when the recorded folder is gone) and the optional, marker-guarded skill folder; relay needs nothing installed in the target
agent; transcript pages fit agents' tool-output limits; idle RSS ≤ 30 MB; works with any
subset of agents installed; sessions on this machine only (no sync assumptions).

**Scale/Scope**: up to ~10,000 sessions per user; 3 adapters in v1 (Claude Code, Codex CLI,
Antigravity CLI); 9 integration targets.

## Constitution Check

*GATE: Must pass before Phase 0 research. Re-check after Phase 1 design.*

| Principle | Status | Evidence |
|-----------|--------|----------|
| I. One Binary, Any Terminal | PASS | Single binary; fzf/Python/WezTerm removed; integrations are snippets ([integrations](contracts/integrations.md)) |
| II. Agent Data Is Read-Only | Deviation, justified (Complexity Tracking) | Relay writes nothing to the target agent (R6). Two writes into agent areas, both in Complexity Tracking: the Claude relocation copy when the recorded folder is gone (only adds to an older prefix copy, never writes over a diverged one, announced; R5) and the optional `skill install` (absent folder, or marker-verified unedited upgrade only; R9). Neither modifies an agent's own files |
| III. Adapters Isolated & Fixture-Tested | PASS | `relay-core/src/adapters/{claude,codex,agy}.rs`; fixtures are miniature store trees incl. side files (R12); insta snapshots; unknown records counted |
| IV. Instant by Budget | PASS | Index-first render + background refresh (R3); cached previews drawn without debounce (R4); theme read from state for the first frame, re-checked after it and redrawn in place (R17); `LaunchStats` records first frame, cached preview and animation frame maxima for the CI budget check |
| V. Local Only | PASS | No network crate dependencies; CI denies `reqwest`/`hyper` via cargo-deny. Cache dir holds only data derived from agent stores. Theme and launch stats are not caches and live in the state dir (data-model); listed in Complexity Tracking for transparency. Text leaving for another agent is secret-masked (R15) |
| VI. One Core, Many Front-Ends | PASS | TUI, screen-reader front-end, CLI, relay transcript and skill all over `relay-core`; skill has no parsing |
| VII. No Borrowed Brands | PASS | Card art = extruded configured glyph or user-supplied art; no third-party outlines in repo |

Post-design re-check (after data-model and contracts, revised 2026-12-09 after an independent
review):

- II: every persisted write is listed in data-model's persistence table; the two agent-area
  writes appear in Complexity Tracking with their guards.
- IV: R4 no longer debounces cached previews (the earlier ~30 ms debounce alone would have
  consumed the 30 ms budget); R17 keeps the background query off the warm first frame.
- V: the earlier plan kept the terminal theme in the cache dir; moved to the state dir.
- VI, VII, I, III: unchanged by the revisions.
- Second review (2026-12-09): II is labelled a justified deviation rather than "PASS"; the
  Antigravity location override was removed (none exists) in favour of the `agents.agy.root`
  key; the remembered theme is re-checked every launch so FR-021 holds after a theme change.

No unjustified violations remain.

## Project Structure

### Documentation (this feature)

```text
specs/001-session-relay/
├── plan.md
├── research.md
├── data-model.md
├── quickstart.md
├── contracts/
│   ├── cli.md
│   ├── keys.md
│   ├── config.md
│   ├── integrations.md
│   └── skill.md
└── tasks.md             # /speckit-tasks
```

### Source Code (repository root)

```text
Cargo.toml                      # workspace
crates/
├── relay-core/                 # library: no terminal code
│   └── src/
│       ├── adapters/           # one file per agent + mod.rs trait Adapter
│       │   ├── claude.rs       #   discovery, parse, resume/start cmds, relocation guard
│       │   ├── codex.rs
│       │   └── agy.rs          #   incl. pbtxt title decode + title cache
│       ├── index.rs            # IndexEntry cache, incremental tail parse, de-dup, search text
│       ├── search.rs           # query parse (dir:, words), fuzzy fields + message substring, match line
│       ├── brief.rs            # Brief + BriefCache, backward tail read (preview only)
│       ├── transcript.rs       # cleaned transcript (FR-016) + paging for relay/show
│       ├── mask.rs             # secret masking (FR-018, research R15)
│       ├── relay.rs            # opening message, load command, command rendering, shell quoting
│       ├── launch.rs           # chdir + exec (unix) / spawn shell (windows)
│       ├── config.rs
│       └── model.rs            # Session, Turn, AgentSpec
└── agent-relay/                # binary
    └── src/
        ├── main.rs             # clap CLI → commands in contracts/cli.md
        ├── cmd/                # list, search, show, resume, relay, new, integrate, skill, doctor
        ├── plain/              # screen-reader front-end: numbered lines, stdin prompts
        └── tui/
            ├── app.rs          # state machine: List ↔ Picker, selection by (agent,id), folder toggle
            ├── list.rs         # nucleo-backed list widget, matched-message line
            ├── preview.rs      # worker thread + debounce
            ├── picker.rs       # card picker modal, compact fallback, cross-vendor notice
            ├── theme.rs        # dark/light palettes, OSC 11 detection, NO_COLOR
            └── art/            # braille z-buffer renderer (ported from handoff-rs), glyph extrusion
locales/{en.ftl,ko.ftl}         # Fluent strings, embedded at build (research R16)
fixtures/{claude,codex,agy}/<format-version>/   # miniature store trees incl. side files (R12)
fixtures/secrets/               # published secret sample set + secret-free sample (SC-007)
integrations/{wezterm.lua,tmux.conf,zellij.kdl,kitty.conf,wt.json,zsh.zsh,bash.sh,fish.fish,pwsh.ps1}
skills/agent-relay/SKILL.md
xtask/                          # anonymize fixtures, generate perf corpus
.github/workflows/{ci.yml,release.yml,drift.yml}
```

**Structure Decision**: Two-crate workspace. `relay-core` is the single parser and the only
place agent formats are known (Constitution VI); `agent-relay` holds CLI + TUI. Integrations
and the skill are data files, not code.

## Delivery Phases (for /speckit-tasks)

1. **Core + list (Story 1)**: first a spike on the Antigravity store layout (`brain/` vs
   `conversations/`, per OS; research R5) recorded as fixtures; then adapters for 3 agents with fixtures, index with user-message
   search text, `list/search/resume` with the relocation guard, TUI list with filter, `dir:`,
   folder toggle and the key contract, `LaunchStats`. String extraction into `en.ftl` and
   width-aware layout start here, so no text is hard-coded.
   Exit: quickstart 1–3, 5, 10, 11, 20, 21.
2. **Preview (Story 2)**: brief, cache, preview pane. Exit: quickstart 4, SC-002.
3. **Relay (Story 3)**: cleaned, secret-masked, paged transcript (`show --transcript`),
   masker on all machine-readable output, opening message, picker with numbered cards, notice
   line and compact fallback, new-session picker, card art with reduce motion.
   Exit: quickstart 6, 7, 13, 17, 18, 19, 22; SC-003, SC-007.
4. **Reach (Story 4)**: integrations (popups pass `--after-exit close`), `doctor`, release
   pipeline, install docs; English and Korean locales with the `.ftl` CI check; themes,
   `NO_COLOR`, screen-reader front-end. Exit: quickstart 8, 9, 14–16, 23; SC-004, SC-008, SC-009.
5. **Skill (Story 5)**: optional skill + marker-guarded install. Exit: quickstart 12.
   The MCP server is a follow-up after v1.

## Complexity Tracking

| Violation | Why Needed | Simpler Alternative Rejected Because |
|-----------|------------|-------------------------------------|
| Writes a copy into Claude's project folder (II) | `claude --resume` only finds sessions under the cwd-derived folder; when the recorded folder no longer exists the session opens from home and cannot be resumed without it | Refusing to resume such sessions — leaves them reachable only by relay; the copy is guarded (it only replaces an older prefix of the session file; a diverged copy makes resume refuse instead), announced, and used only in that case |
| Writes the optional skill folder into agents' skill directories (II) | Agents load skills only from their own skill directories; the skill is how an agent finds past sessions by topic (Story 5) | Asking users to copy it by hand — error-prone and unversioned; `--force` overwrite — could destroy user edits, so upgrades require the marker hashes to match |
| Keeps terminal theme and launch timings in a state directory (V, transparency) | The first frame needs the last known background to stay within 50 ms; CI and `doctor` need the last launch's timings | Querying the terminal before the first frame — adds up to a round-trip to every launch; keeping them in the cache dir — Principle V reserves it for data derived from agent stores. Neither file holds transcript text |
