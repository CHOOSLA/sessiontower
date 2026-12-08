# Implementation Plan: Session Relay

**Branch**: `001-session-relay` | **Date**: 2026-12-09 | **Spec**: [spec.md](spec.md)

**Input**: Feature specification from `/specs/001-session-relay/spec.md`

## Summary

One terminal-agnostic Rust binary that indexes Claude Code, Codex CLI and Antigravity CLI
sessions, shows them in one instant fuzzy list with preview, resumes a session in its own
agent and folder, and relays it to another agent through an animated card picker by starting
the target CLI with a bounded brief (plus a full-transcript pull when the companion skill is
installed). Terminals, shells and agents connect through thin snippets and a skill that only
call the binary's `--json` CLI. Design is ported from the owner's working WezTerm + Python +
Rust prototype, keeping its measured speedups (research R3, R4) and dropping its runtime
dependencies (Python, fzf, WezTerm).

## Technical Context

**Language/Version**: Rust stable (MSRV 1.85, edition 2024)

**Primary Dependencies**: clap, crossterm, ratatui, nucleo (fuzzy), serde + serde_json, postcard
(index cache), toml, directories, insta (tests), dist (release)

**Storage**: Cache files only (index, brief cache, title cache) in the OS cache dir; optional
TOML config. No database.

**Testing**: `cargo test` — unit, fixture snapshot (insta) per adapter, CLI contract tests
(assert_cmd), perf check on generated 1,000-session corpus; integration snippet smoke tests.

**Target Platform**: Windows x86_64; macOS aarch64/x86_64; Linux x86_64/aarch64 (musl static).

**Project Type**: CLI + TUI with a reusable core library.

**Performance Goals**: first frame ≤ 50 ms (warm), repeat preview ≤ 30 ms, first preview of
25 MB ≤ 300 ms, animation frame ≤ 5 ms, background refresh of 1,000 sessions ≤ 300 ms.

**Constraints**: no network; never write to agent stores except the guarded Claude relocation
copy; idle RSS ≤ 30 MB; works with any subset of agents installed.

**Scale/Scope**: up to ~10,000 sessions per user; 3 adapters in v1; 9 integration targets.

## Constitution Check

*GATE: Must pass before Phase 0 research. Re-check after Phase 1 design.*

| Principle | Status | Evidence |
|-----------|--------|----------|
| I. One Binary, Any Terminal | PASS | Single binary; fzf/Python/WezTerm removed; integrations are snippets ([integrations](contracts/integrations.md)) |
| II. Agent Data Is Read-Only | PASS with note | Only write to agent area: Claude relocation copy (guarded, announced, research R5) and `skill install` creating a *new* skill folder on explicit command — neither modifies existing agent files |
| III. Adapters Isolated & Fixture-Tested | PASS | `relay-core/src/adapters/{claude,codex,agy}.rs`, fixtures per format version, insta snapshots, unknown records counted |
| IV. Instant by Budget | PASS | Index-first render + background refresh, in-process preview with cache; perf test in CI |
| V. Local Only | PASS | No network crate dependencies; CI denies `reqwest`/`hyper` via cargo-deny |
| VI. One Core, Many Front-Ends | PASS | TUI, CLI, skill, MCP all over `relay-core`; skill has no parsing |
| VII. No Borrowed Brands | PASS | Card art = extruded configured glyph or user-supplied art; no third-party outlines in repo |

Post-design re-check (after data-model and contracts): no new violations.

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
│       ├── index.rs            # IndexEntry cache, incremental tail parse, de-dup
│       ├── brief.rs            # Brief + BriefCache, backward tail read
│       ├── relay.rs            # opening message, command rendering, shell quoting
│       ├── launch.rs           # chdir + exec (unix) / spawn shell (windows)
│       ├── config.rs
│       └── model.rs            # Session, Turn, AgentSpec
└── agent-relay/                # binary
    └── src/
        ├── main.rs             # clap CLI → commands in contracts/cli.md
        ├── cmd/                # list, search, show, resume, relay, new, integrate, skill, doctor
        └── tui/
            ├── app.rs          # state machine: List ↔ Picker, selection by (agent,id)
            ├── list.rs         # nucleo-backed list widget
            ├── preview.rs      # worker thread + debounce
            ├── picker.rs       # card picker modal, compact fallback
            └── art/            # braille z-buffer renderer (ported from handoff-rs), glyph extrusion
fixtures/{claude,codex,agy}/<format-version>/*.jsonl
integrations/{wezterm.lua,tmux.conf,zellij.kdl,kitty.conf,wt.json,zsh.zsh,bash.sh,fish.fish,pwsh.ps1}
skills/agent-relay/SKILL.md
xtask/                          # anonymize fixtures, generate perf corpus
.github/workflows/{ci.yml,release.yml,drift.yml}
```

**Structure Decision**: Two-crate workspace. `relay-core` is the single parser and the only
place agent formats are known (Constitution VI); `agent-relay` holds CLI + TUI. Integrations
and the skill are data files, not code.

## Delivery Phases (for /speckit-tasks)

1. **Core + list (Story 1)**: adapters for 3 agents with fixtures, index, `list/show/resume`,
   TUI list with filter. Exit: quickstart 1–3, 5.
2. **Preview (Story 2)**: brief, cache, preview pane. Exit: quickstart 4, SC-002.
3. **Relay (Story 3)**: relay message, picker with compact fallback, card art. Exit: quickstart 6.
4. **Reach (Story 4)**: integrations, `doctor`, release pipeline, install docs. Exit: quickstart 8, SC-004.
5. **Skill/MCP (Story 5)**: skill + install, then `mcp`. Exit: quickstart 7.
6. **Owner migration** (outside the public scope): point the owner's WezTerm binding and
   `ai-conversations` skill at the binary, compare its `list --json` with `convo.py` output on
   the same machine before switching.

## Complexity Tracking

| Violation | Why Needed | Simpler Alternative Rejected Because |
|-----------|------------|-------------------------------------|
| Writes a copy into Claude's project folder (II, noted) | `claude --resume` only finds sessions under the cwd-derived folder; without it resuming cross-folder/cross-machine sessions fails | Resuming from the original folder only — breaks when the folder is gone or on another machine; documented, guarded, announced |
