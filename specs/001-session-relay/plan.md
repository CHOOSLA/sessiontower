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

**Language/Version**: Rust stable (MSRV 1.89, edition 2024; rusqlite 0.43 and `File::try_lock` need 1.89, ratatui 0.30 already needs 1.88)

**Primary Dependencies**: clap, crossterm, ratatui, nucleo (fuzzy), serde + serde_json, postcard
(index cache), rusqlite with bundled SQLite (read-only copy of the Antigravity summary DB,
R5), toml, directories, fluent-bundle + sys-locale (i18n), unicode-width +
unicode-segmentation (wide text), regex (secret masking), insta (tests), dist (release)

**Storage**: Cache dir — index incl. user-message search text, brief cache, title cache
(derived from agent stores only). State dir — terminal theme and last-launch stats. Optional
TOML config. No database of our own and no full-text index; the cache holds a copy of the
Antigravity summary DB that is only read (data-model persistence table).

**Testing**: `cargo test` — unit, fixture snapshot (insta) per adapter, CLI contract tests
(assert_cmd), perf check on generated 1,000-session corpus; integration snippet smoke tests.

**Target Platform**: Windows x86_64; macOS aarch64/x86_64; Linux x86_64/aarch64 (musl static).

**Project Type**: CLI + TUI with a reusable core library.

**Performance Goals**: first frame ≤ 50 ms (warm), repeat preview ≤ 30 ms, first preview of
25 MB ≤ 300 ms, animation frame ≤ 5 ms, background refresh of 1,000 sessions ≤ 300 ms.
Stage 2 preview window is bounded (300 turns, 192 KiB total, 8,000 chars and 20 KiB per turn)
so idle RSS stays ≤ 30 MB even with a large session expanded.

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
| II. Agent Data Is Read-Only | PASS | Relay writes nothing to the target agent (R6). Two writes into agent areas: the Claude relocation copy, which is the byte-identical copy Principle II's MAY clause permits, when the recorded folder is gone (only adds to an older prefix copy, never writes over a diverged one, announced; R5) and the optional `skill install` (absent folder, or marker-verified unedited upgrade only; R9). Both are guarded as described in R5 and R9. The Antigravity summary DB is never opened in place; a copy in the cache dir is read (R5) |
| III. Adapters Isolated & Fixture-Tested | PASS | `sessiontower-core/src/adapters/{claude,codex,agy}.rs`; fixtures are miniature store trees incl. side files (R12); insta snapshots; unknown records counted |
| IV. Instant by Budget | PASS | Index-first render + background refresh (R3); cached previews drawn without debounce (R4); theme read from state for the first frame, re-checked after it and redrawn in place (R17); `LaunchStats` records first frame, cached preview and animation frame maxima for the CI budget check |
| V. Local Only | PASS | No network crate dependencies; CI denies `reqwest`/`hyper` via cargo-deny. Cache dir holds only data derived from agent stores. Theme and launch stats are not caches and live in the state dir (data-model). Text leaving for another agent is secret-masked (R15) |
| VI. One Core, Many Front-Ends | PASS | TUI, screen-reader front-end, CLI, relay transcript and skill all over `sessiontower-core`; skill has no parsing |
| VII. No Borrowed Brands | PASS | Card art = extruded built-in wordmark (`CLAUDE`, `CODEX`, `AGY`), custom glyph override, or user-supplied art; no third-party outlines in repo |

Post-design re-check (after data-model and contracts, revised 2026-12-09 after an independent
review):

- II: every persisted write is listed in data-model's persistence table; the two agent-area
  writes are designed with their guards in research R5 and R9.
- IV: R4 no longer debounces cached previews (the earlier ~30 ms debounce alone would have
  consumed the 30 ms budget); R17 keeps the background query off the warm first frame.
- V: the earlier plan kept the terminal theme in the cache dir; moved to the state dir.
- VI, VII, I, III: unchanged by the revisions.
- Second and third reviews (2026-12-09): II re-read against its text — the relocation copy is
  its MAY clause and the skill folder is not an agent file, so II passes; the
  Antigravity location override was removed (none exists) in favour of the `agents.agy.root`
  key; the remembered theme is re-checked every launch so FR-021 holds after a theme change.
- After the Antigravity store spike (2026-12-09): II — the summary DB is read from a cache
  copy so no lock is taken on the agent's files; V — that copy is derived from an agent store,
  so it belongs in the cache dir. The new dependency (rusqlite, bundled) has no network code.
- Independent review re-check (2026-12-30): VI — Stage 2 preview scrolling moved out of
  `tui/preview.rs` into `sessiontower-core/src/window.rs` so the TUI never invokes an adapter
  directly. IV — keeping `window.rs` outside the `BRIEF` fingerprint closure preserves the
  50 MB on-disk Stage 1 `BriefCache` across Stage 2 tweaks; `build.rs` now emits per-file and
  per-subdirectory `cargo:rerun-if-changed` entries so in-place edits never leave stale
  `PARSER` or `BRIEF` fingerprints. Real-store warm idle RSS is 23.7 to 24.1 MB (under 6 MB of
  headroom below 30 MB), so `xtask budget` now measures idle RSS with Stage 2 and its rendered
  cache live on the 25 MiB session.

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
├── tasks.md             # /speckit-tasks
└── quickstart-results.md  # filled by the final validation run
```

### Source Code (repository root)

```text
Cargo.toml                      # workspace
crates/
├── sessiontower-core/          # library: no terminal code
│   └── src/
│       ├── adapters/           # one file per agent + mod.rs trait Adapter
│       │   ├── claude.rs       #   discovery, parse, resume/start cmds, relocation guard
│       │   ├── codex.rs
│       │   └── agy.rs          #   incl. pbtxt title decode + title cache, summary-DB snapshot (folder, sub-agents)
│       ├── index.rs            # IndexEntry cache, incremental tail parse, de-dup, search text
│       ├── search.rs           # query parse (dir:, agent:, words), fuzzy fields + message substring, match line, Query::terms
│       ├── brief.rs            # Brief + BriefCache, backward tail read (Stage 1 preview, truncated_older, OnceLock UUID replay scan)
│       ├── window.rs           # bounded backward Stage 2 preview window (300 turns / 192 KiB / 8,000 chars / 20 KiB bytes)
│       ├── transcript.rs       # cleaned transcript (FR-016) + paging for relay/show
│       ├── mask.rs             # secret masking (FR-018, research R15)
│       ├── relay.rs            # opening message, load command, command rendering, shell quoting
│       ├── launch.rs           # chdir + exec (unix) / spawn shell (windows)
│       ├── config.rs           # config file, agent homes, cache/state paths
│       ├── i18n.rs             # Fluent loading, language choice, per-key fallback (R16)
│       ├── text.rs             # display width, grapheme-safe truncation (R16)
│       ├── state.rs            # TerminalTheme, LaunchStats in the state dir
│       └── model.rs            # Session, Turn, AgentSpec, ListScope
│   └── tests/                  # fixture, search, relocation, mask, brief, transcript, relay tests
└── sessiontower/               # binary
    └── src/
        ├── main.rs             # clap CLI → commands in contracts/cli.md
        ├── cmd/                # list, search, show, resume, relay, new, integrate, skill, doctor
        ├── plain/              # screen-reader front-end: numbered lines, stdin prompts
        └── tui/
            ├── app.rs          # state machine: List / Preview focus / Picker, [keys] precedence, mouse
            ├── list.rs         # search box, agent tabs, sessions list, query highlighting, footer
            ├── markdown.rs     # zero-dependency Markdown and code-block renderer with cell-exact wrap
            ├── memory.rs       # idle RSS sampling for LaunchStats (SC-005)
            ├── mod.rs          # terminal setup, post-OSC-11 mouse capture lifecycle, outcome dispatch
            ├── osc.rs          # OSC 11 terminal background detection, VtInputGuard and LateReply filter (R17)
            ├── preview.rs      # two-stage worker preview (8-turn brief + on-demand full chat scroll)
            ├── picker.rs       # centered rounded modal dialog, CJK border clearing, compact fallback, cross-vendor notice
            ├── probe.rs        # invariant probe tests across 5 locales, 8 resolutions and 6 themes
            ├── theme.rs        # dark/light palettes, WCAG 4.5:1 checks on tinted bg, NO_COLOR
            ├── bench.rs        # hidden --bench mode: scripted keys on TestBackend, writes LaunchStats
            └── art/            # braille z-buffer renderer, extruded 3D wordmarks (CLAUDE, CODEX, AGY)
    ├── integrations/           # {wezterm.lua,tmux.conf,zellij.kdl,kitty.conf,wt.json,zsh.zsh,bash.sh,fish.fish,pwsh.ps1}
    ├── skills/sessiontower/SKILL.md
    └── tests/                  # CLI contract tests (assert_cmd), tui_pty.rs, screen-reader and snippet tests
crates/sessiontower-core/locales/{en.ftl,ko.ftl,ja.ftl,zh.ftl,es.ftl}   # Fluent strings; build.rs embeds every file (research R16)
fixtures/{claude,codex,agy}/<format-version>/   # miniature store trees incl. side files (R12)
fixtures/secrets/               # published secret sample set + secret-free sample (SC-007)
xtask/                          # anonymize fixtures, perf corpus, budget check, ftl-check, demo seeder
deny.toml                       # bans network crates (Constitution V)
README.md, docs/README.{ko,ja,zh-CN,es}.md, docs/logo.svg, docs/relay-hero.png, docs/demo.gif, CHANGELOG.md
.github/workflows/{ci.yml,release.yml,publish-scoop.yml,publish-winget.yml,publish-crates.yml,drift.yml}
.github/release-notes-template.md
```

**Structure Decision**: Two-crate workspace. `sessiontower-core` is the single parser and the only
place agent formats are known (Constitution VI); `sessiontower` holds CLI + TUI. Integrations
and the skill are data files, not code.

## Delivery Phases (for /speckit-tasks)

Each phase lists what it builds and the quickstart scenarios that must pass at its end; every
scenario uses only what exists by then.

1. **Core + list (Story 1)**: first a spike on the Antigravity store layout (`brain/` vs
   `conversations/`, per OS; research R5) recorded as fixtures. Then agent home resolution
   (config → environment variable → default), adapters for 3 agents with fixtures, index with
   user-message search text and prefix-based de-duplication, `xtask corpus`, the masker
   (`mask.rs`) on all `list`/`search` output, `list/search/resume` with the relocation guard
   and exit codes, `doctor` (agents, roots, counts, warnings, unknown config keys,
   `last_launch`), TUI list with filter, `dir:`, folder toggle, the key contract and
   `LaunchStats`. String extraction into `en.ftl` and width-aware layout start here, so no
   text is hard-coded.
   Exit: quickstart 1–3, 5, 10, 11, 20, 21, and 24 without its skill line.
2. **Preview (Story 2)**: Stage 1 brief and cache, Stage 2 bounded window (`window.rs`),
   bottom-first Markdown preview pane, hover wheel scrolling, and toggle; `show --brief [--json]`.
   Exit: quickstart 4.
3. **Relay (Story 3)**: cleaned, secret-masked, paged transcript (`show --transcript`,
   `show --json`), opening message with its length rules, picker with numbered cards, notice
   line and compact fallback, new-session picker, card art with reduce motion.
   Exit: quickstart 6, 7, 13, 17, 18, 19; SC-003, SC-007.
4. **Reach (Story 4)**: integrations (popups and shell widgets pass `--after-exit close`),
   release pipeline (including `publish-crates.yml`), 5-language install docs; English, Korean,
   Japanese, Simplified Chinese and Spanish locales with live `Ctrl+L` language cycling and the
   `.ftl` CI check; themes with tinted-background WCAG 4.5:1 checks, `NO_COLOR`,
   screen-reader front-end.
   Exit: quickstart 8, 9, 14–16, 22, 23; SC-004, SC-008, SC-009.
5. **Skill (Story 5)**: optional skill + marker-guarded install into each agent's skill folder
   (`AgentSpec.skill_dir`). Exit: quickstart 12 and the skill line of 24.
   The MCP server is a follow-up after v1.

## Complexity Tracking

No constitution violations. The writes that come closest are justified where they are
designed: the Claude relocation copy is the case Principle II explicitly permits (research R5);
the skill folder is not an agent's transcript, index or settings file and is written only when
absent or unedited (research R9); the theme and launch-stats files are not caches and hold no
transcript text (data-model, research R17).