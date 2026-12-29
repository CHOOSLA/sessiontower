---

description: "Task list for Session Relay (find, resume and relay coding-agent sessions)"
---

# Tasks: Session Relay

**Input**: Design documents from `specs/001-session-relay/` (plan.md, spec.md, research.md,
data-model.md, contracts/, quickstart.md) and `.specify/memory/constitution.md`.

**Prerequisites**: design approved 2026-12-09 (review-plan gate).

**Tests**: Included. plan.md (Technical Context → Testing) requires unit tests, insta fixture
snapshots per adapter, CLI contract tests (assert_cmd) and a perf check on the generated
corpus; Constitution III requires fixture tests per adapter; the Quality Gates require CI on
all tier-1 targets with a Principle IV budget check; SC-007 and SC-009 require automated
checks. Each test task is written before the implementation it covers and must fail first.

**Organization**: Phases follow plan.md "Delivery Phases". Phase 1–2 hold what every story
needs; Phases 3–7 are User Stories 1–5 in spec priority order and run in that order; each ends
with the quickstart scenarios that plan.md lists as that phase's exit.

## Format: `[ID] [P?] [Story] Description`

- **[P]**: can run in parallel (different files, no dependency on an incomplete task)
- **[Story]**: US1–US5 from spec.md
- Paths follow plan.md "Source Code": `crates/sessiontower-core/src/`, `crates/sessiontower/src/`,
  integration tests in `crates/<crate>/tests/`

---

## Phase 1: Setup (Shared Infrastructure)

**Purpose**: Workspace, crates and CI skeleton

- [X] T001 Create the Cargo workspace in `Cargo.toml` with members `crates/sessiontower-core`, `crates/sessiontower`, `xtask`; Rust edition 2024, MSRV 1.89 (plan.md Technical Context; raised from 1.85 in Phase 2, see the note under the Phase 2 checkpoint)
- [X] T002 Create `crates/sessiontower-core/Cargo.toml` and `crates/sessiontower-core/src/lib.rs` declaring the modules of plan.md Source Code (adapters, index, search, brief, transcript, mask, relay, launch, config, i18n, text, state, model) as empty files; dependencies serde, serde_json, postcard, toml, directories, nucleo, regex, fluent-bundle, sys-locale, unicode-width, unicode-segmentation
- [X] T003 Create `crates/sessiontower/Cargo.toml`, `crates/sessiontower/src/main.rs` with a clap command tree matching every command and global option in `contracts/cli.md`, and `crates/sessiontower/src/cmd/mod.rs` with one stub file per command (list, search, show, resume, relay, new, integrate, skill, doctor) returning "not implemented"; dependencies sessiontower-core, clap, crossterm, ratatui
- [X] T004 [P] Create `xtask/Cargo.toml` and `xtask/src/main.rs` with stub subcommands `anonymize`, `corpus`, `budget` and `ftl-check` (implemented in T011, T022, T047, T073)
- [X] T005 [P] Add `deny.toml` that bans network crates (`reqwest`, `hyper`, `ureq`, networking features of `tokio`) for Constitution V and FR-011
- [X] T006 [P] Add `.github/workflows/ci.yml` running `cargo fmt --check`, `cargo clippy -D warnings`, `cargo test --workspace` and `cargo deny check` on every tier-1 target (plan.md Target Platform): Windows x86_64, macOS aarch64, macOS x86_64, Linux x86_64, Linux aarch64 (Constitution Quality Gates)
- [X] T007 [P] Create `locales/en.ftl` (header comment: source language) and `locales/ko.ftl` (empty), embedded at build time (research R16)

---

## Phase 2: Foundational (Blocking Prerequisites)

**Purpose**: Agent model, homes, config, anonymised fixtures, adapters, index, masking, i18n
and persistence. Every user story depends on these.

**⚠️ CRITICAL**: No user story work can begin until this phase is complete

- [X] T008 Antigravity store-layout spike on Windows (done 2026-12-09, agy 1.5.27): inspect `~/.gemini/antigravity-cli/brain/` and `conversations/` for agy ≥ 1.5.26; find where transcripts, titles, sub-agent conversations and the skill folder live; record layouts, version, the sub-agent marker and the skill folder path in `specs/001-session-relay/research.md` R5 and R9 (research R5 "phase 1 starts with a store-layout spike")
- [ ] T009 Antigravity store-layout spike on macOS and Linux: repeat T008's checks there and record them in `specs/001-session-relay/research.md` R5 and R9; if a layout differs, add it to T015 and T030; if the skill folder differs, change T013 and T026 before the Phase 2 checkpoint
- [X] T010 [P] Define `AgentId`, `AgentSpec`, `Session`, `Turn` and `ListScope` in `crates/sessiontower-core/src/model.rs` with the fields of data-model.md `AgentSpec.*`, `Session.*`, `Turn.*` and `ListScope`; validate `Session.id` (non-empty), `Session.title` (single line), `AgentSpec.glyph` (1 cell) and `Turn.role` on construction
- [X] T011 Implement `cargo xtask anonymize --in <agent store> --out fixtures/<agent>/<format-version>/` in `xtask/src/main.rs`: keeps every record type and file layout, replaces user and assistant text, paths, user names, ids and secrets with stable placeholders, and fails if any output file still contains the input's home path or user name; fixtures are only ever produced through it (research R12, Constitution III) ; for Antigravity it also writes a synthetic `<home>/conversation_summaries.db` (rows for the anonymised ids with placeholder folders, one parent/child pair, `conversation_parents`; no title or text from the input) and keeps its `-wal` (WAL mode with persistent WAL), adding rusqlite to `xtask/Cargo.toml` — so no real conversation enters the public repository
- [X] T012 Implement config loading in `crates/sessiontower-core/src/config.rs` per `contracts/config.md`: file location incl. `SESSIONTOWER_CONFIG`, every key optional, unknown keys collected as warnings (never a startup failure), per-agent `enabled`, `color`, `glyph`, `resume`, `start`, `new`, `art`, `root`, `skills`, `launch.ignore_esc_ms`, and a resolved key map from `[keys]` that ignores printable keys without Ctrl/Alt with a warning (`contracts/keys.md`)
- [X] T013 Implement agent home resolution in `crates/sessiontower-core/src/config.rs`: data-model.md `AgentSpec.home` (config `agents.<id>.root` → `CLAUDE_CONFIG_DIR` / `CODEX_HOME` → default), an agent with `enabled = false` left out of discovery, the list and the pickers; each `AgentSpec` built from the defaults merged with `agents.<id>.*` incl. `skills` (data-model.md `AgentSpec.skill_dir`, `AgentSpec.resume_cmd`, `AgentSpec.start_cmd`, `AgentSpec.new_cmd`, `AgentSpec.glyph`, `AgentSpec.color`); data-model.md `AgentSpec.installed` from PATH or the configured command; cache and state directory paths per the data-model.md persistence table (depends on T012)
- [X] T014 [P] Produce Claude fixture trees with T011 into `fixtures/claude/<format-version>/`: normal sessions, one with a compaction summary, duplicate records, tool calls, a sub-agent transcript (`agent-*.jsonl`, `<id>/subagents/`), a session whose recorded folder does not exist, a byte-prefix copy and a diverged copy of one id, a partial last line, plus the side files the adapter reads (research R12) (depends on T011)
- [X] T015 [P] Produce Codex and Antigravity fixture trees with T011 into `fixtures/codex/<format-version>/` (sessions, `archived_sessions/`, `session_index.jsonl`, compacted-history items) and `fixtures/agy/<format-version>/` per research R5 "Antigravity store-layout spike" and "Antigravity decision": `brain/<id>/.system_generated/logs/transcript.jsonl`, `annotations/<id>.pbtxt` with octal-escaped UTF-8 titles, `history.jsonl`, the synthetic `conversation_summaries.db` with `-wal` from T011, a sub-agent whose first record is a `SYSTEM_MESSAGE` with `sender=`, and a `.pb` conversation and a `.db` conversation without a transcript that must not be listed (depends on T008, T011)
- [X] T016 [P] Build the secret sample set: flat samples in `fixtures/secrets/samples/` (one or more per pattern of research R15), a secret-free sample conversation, and a Claude fixture home `fixtures/secrets/claude/` with one session per sample and one whose first message contains a sample key, so `list`, `search`, `show` and `relay --print` can run on it (SC-007, quickstart 13)
- [X] T017 Define the `Adapter` trait in `crates/sessiontower-core/src/adapters/mod.rs`: discover sessions under `AgentSpec.home`, parse a session into `Session` (filling data-model.md `Session.first_at / last_at`, `Session.user_turns`, `Session.user_texts`, `Session.is_subagent`, `Session.warnings`) and `Vec<Turn>`, ignore a partial last line, provide data-model.md `AgentSpec.resume_cmd`, `AgentSpec.start_cmd` and `AgentSpec.new_cmd` templates
- [X] T018 Implement Fluent loading in `crates/sessiontower-core/src/i18n.rs`: embedded `locales/*.ftl`, language from `ui.language` → OS setting via sys-locale → English, primary-tag matching, per-key English fallback, `--lang` override (research R16, FR-019) (depends on T012)
- [X] T019 [P] Implement display-width helpers in `crates/sessiontower-core/src/text.rs`: width via unicode-width, truncation on grapheme boundaries with `…` only when it fits, middle truncation for paths (research R16, FR-020)
- [X] T020 Implement state-dir records in `crates/sessiontower-core/src/state.rs`: data-model.md `LaunchStats` (all fields, overwritten at exit) and `TerminalTheme` (keyed by `TERM_PROGRAM`, `TERM`, `COLORFGBG`; read, update, remove), atomic writes (depends on T013)
- [X] T021 [P] Implement the masker in `crates/sessiontower-core/src/mask.rs`: built-in patterns of research R15 plus config `extra_secret_patterns`, returning masked text and the replacement count (FR-018)
- [X] T022 Implement `cargo xtask corpus --sessions N --large-mb M --out <dir>` in `xtask/src/main.rs`: one home per agent (`<dir>/claude`, `<dir>/codex`, `<dir>/agy`) in each agent's layout, generated from the anonymised fixtures, with an Antigravity summary DB built the same way as T011's, including one session of about M MB (quickstart Prerequisites) (depends on T014, T015)

### Tests for the foundation

- [X] T023 [P] Adapter fixture snapshot tests in `crates/sessiontower-core/tests/adapters.rs`: for each fixture tree, insta snapshot of parsed `Session` and `Turn` lists; sub-agent sessions flagged; partial last line ignored (Constitution III)
- [X] T024 [P] Drift test in `crates/sessiontower-core/tests/drift.rs`: a fixture with one corrupted record type makes the snapshot test fail naming adapter and record, while listing the same data succeeds with `warnings: 1` (quickstart 10)
- [X] T025 [P] Masking tests in `crates/sessiontower-core/tests/mask.rs`: every sample in `fixtures/secrets/samples/` becomes `[secret masked]`, the secret-free sample is unchanged byte for byte, user `extra_secret_patterns` are added (SC-007)
- [X] T026 [P] Home and config tests in `crates/sessiontower-core/tests/config.rs`: config root beats `CODEX_HOME`, `CLAUDE_CONFIG_DIR` beats default, Antigravity uses config or default only, `enabled = false` removes an agent and its sessions, data-model.md `AgentSpec.skill_dir` defaults per agent and follows `agents.<id>.skills`, a configured `resume`/`start`/`new`/`glyph` replaces the default, a printable key binding is ignored with a warning (data-model.md `AgentSpec.home`, `AgentSpec.installed`)
- [X] T027 [P] Antigravity summary-snapshot tests in `crates/sessiontower-core/tests/agy_snapshot.rs` (data-model.md "Antigravity summary snapshot"): after a scan the original DB, `-wal` and `-shm` keep their bytes and mtimes and no new file appears beside them; an unchanged source is not copied again; a source that changes during the copy, or a copy that fails `quick_check`, leaves the previous snapshot in place with `warnings` + 1; the snapshot is deleted when the source is gone (Constitution II, V)

### Implementation of the adapters and index

- [X] T028 [P] Implement the Claude adapter in `crates/sessiontower-core/src/adapters/claude.rs`: `<home>/projects/<slug>/<uuid>.jsonl`, data-model.md `Session.title` from summary or first cleaned prompt, `Session.first_at / last_at` from the first and last user or assistant message (not file mtime), `Session.user_turns` excluding commands and system injections, `Session.is_subagent` for `agent-*.jsonl` and `<id>/subagents/`, `Session.warnings` for skipped records (research R5) (depends on T017)
- [X] T029 [P] Implement the Codex adapter in `crates/sessiontower-core/src/adapters/codex.rs`: `<home>/sessions/**/rollout-*.jsonl` and `archived_sessions/`, `Session.title` from `session_index.jsonl` thread names or the first prompt, and `Session.first_at / last_at`, `Session.user_turns`, `Session.is_subagent`, `Session.warnings` by the same rules as T028 (research R5) (depends on T017)
- [X] T030 [P] Implement the Antigravity adapter in `crates/sessiontower-core/src/adapters/agy.rs` per research R5 "Antigravity decision": sessions only from `transcript.jsonl`; read-only snapshot of `<home>/conversation_summaries.db` and `-wal` in `cache_dir/agy-summaries/` following every rule of research R5 "Read-only access" (change check incl. change counter and WAL salts, copy only in the background refresh, recopy, `quick_check`, atomic rename, previous snapshot kept with a warning, deleted when the source is gone, never `immutable=1`), never opening the original with SQLite (data-model.md "Antigravity summary snapshot"; adds rusqlite with bundled SQLite to `crates/sessiontower-core/Cargo.toml`); data-model.md `Session.cwd` from the summary DB, else `history.jsonl`; pbtxt title decode into `Session.title`, falling back to the summary DB title; title cache `cache_dir/titles-agy.bin` (data-model.md "Agent-specific title cache"), and `Session.first_at / last_at`, `Session.user_turns`, `Session.warnings` by the same rules as T028, and `Session.is_subagent` by the Antigravity rule of research R5 (first record a `SYSTEM_MESSAGE` with `sender=`, or summary-DB `parent_conversation_id`, `nesting_depth` > 0, `agent_name`, `conversation_parents`) (depends on T015, T017)
- [X] T031 Implement the index in `crates/sessiontower-core/src/index.rs`: data-model.md `IndexEntry` (versioned, atomic write, incremental tail parse by offset, `Session.user_texts` stored with each message cut to 2,000 characters), directory scan per research R3, and de-duplication per research R5 setting `Session.transcript` and `Session.diverged` (depends on T028–T030)

**Checkpoint**: adapters, index, masking, config, i18n and state pass T023–T027.

Windows and Linux store checks found ISO 8601 timestamps. The slash-separated dates seen
on Windows came from PowerShell display formatting. The macOS portion of T009 is open.
The minimum Rust version is 1.89, not 1.85: rusqlite 0.43 needs 1.89 (an older bundled SQLite
that builds on 1.85 fails `cargo deny`, RUSTSEC-2026-0459), `File::try_lock` for the snapshot
lock needs 1.89, and ratatui 0.30 and time 0.3 already needed 1.88. CI checks 1.89 in its own
job.

---

## Phase 3: User Story 1 - Find and resume any past session from one list (Priority: P1) 🎯 MVP

**Goal**: One list of every session from all agents; filter, folder toggle, resume in the
right agent and folder; `doctor`.

**Independent Test**: quickstart 1–3, 5, 10, 11, 20, 21, and 24 without its skill line.

### Tests for User Story 1

- [X] T032 [P] [US1] Search tests in `crates/sessiontower-core/tests/search.rs`: `dir:` parsing, every word required, words matched in different messages, field-only matches ranked above message matches then by recency, `via_message` is the line with the most message-matched words (data-model.md `SearchMatch.score`, `SearchMatch.via_message`; FR-003)
- [X] T033 [P] [US1] Relocation guard tests in `crates/sessiontower-core/tests/relocation.rs`: no file → copy placed; same file → resume directly; older byte prefix → replaced; diverged → nothing written and refusal (research R5, quickstart 20, Constitution II)
- [X] T034 [P] [US1] CLI contract tests in `crates/sessiontower/tests/cli_list.rs` (assert_cmd): `list --json` and `search --json` shapes incl. `diverged` and `via_message`, masked titles on `fixtures/secrets/claude/`, `--limit`, `--agent`, `--cwd`, exit codes 0/1/2/3/4/5/8/9 per `contracts/cli.md`
- [X] T035 [P] [US1] `doctor --json` contract test in `crates/sessiontower/tests/cli_doctor.rs`: shape per `contracts/cli.md`, unknown config key warning, homes from variables (quickstart 24)

### Implementation for User Story 1

- [X] T036 [US1] Implement the query engine in `crates/sessiontower-core/src/search.rs`: query parse (`dir:` taken out first), nucleo fuzzy over title/folder/agent name, case-insensitive substring over `Session.user_texts`, ranking and match line per data-model.md `SearchMatch.score` and `SearchMatch.via_message`, folder comparison per research R14 (depends on T031)
- [X] T037 [US1] Implement the relocation guard and resume command in `crates/sessiontower-core/src/adapters/claude.rs`: the four cases of research R5 using `Session.transcript` and `Session.diverged`, notice text from Fluent (depends on T031)
- [X] T038 [US1] Implement launching in `crates/sessiontower-core/src/launch.rs`: chdir to the session folder (else home with a notice; data-model.md `Session.cwd`, `Relay.cwd`), run through the login shell when `use_shell = true`, `after_exit = shell | close`, Windows shell spawn (research R7)
- [X] T039 [P] [US1] Implement `list` and `search` in `crates/sessiontower/src/cmd/list.rs` and `crates/sessiontower/src/cmd/search.rs`: human and `--json` output per `contracts/cli.md`, all output through the masker (depends on T036)
- [X] T040 [US1] Implement `resume <ref> [--print]` in `crates/sessiontower/src/cmd/resume.rs`: ref resolution (exit 3/4), agent not installed (exit 5), diverged (exit 8), relocation (T037), launch (T038)
- [X] T041 [P] [US1] Implement `doctor [--json]` in `crates/sessiontower/src/cmd/doctor.rs`: agents, installed, homes, session counts, warnings, unknown config keys, cache and state paths, `last_launch` from data-model.md `LaunchStats`
- [X] T042 [US1] Implement the TUI state machine in `crates/sessiontower/src/tui/app.rs`: render from the index first and refresh in a background thread swapping rows in place (research R3), selection kept by `(agent, id)`, data-model.md `ListScope` toggle shown in the header, keys from the resolved key map (T012), Esc ignored for `launch.ignore_esc_ms` after launch, exit 9 when no agents are found (`contracts/keys.md`, FR-017)
- [X] T043 [US1] Implement the list widget in `crates/sessiontower/src/tui/list.rs`: columns agent, title, folder, relative time via `text.rs` widths, agent shown as text (FR-021), filter line, matched-message line under message matches, a "diverged copies" mark on rows with `Session.diverged`, and a one-line notice suggesting an update when any session has `Session.warnings` > 0 (spec Edge Cases); List keys of `contracts/keys.md` except Tab, Ctrl+O and Ctrl+T (depends on T042)
- [X] T044 [US1] Record `LaunchStats.first_frame_ms`, `LaunchStats.refresh_ms` and `LaunchStats.rss_idle_mb` (after 5 s without input) in `crates/sessiontower/src/tui/app.rs` and write them at exit via `state.rs` (data-model.md `LaunchStats`)
- [X] T045 [US1] Add a hidden bench mode in `crates/sessiontower/src/tui/bench.rs`: `sessiontower --bench <script>` runs the TUI on ratatui's TestBackend with scripted keys (open, filter, move, wait idle, quit) and writes `LaunchStats` as a real run would; later stories add script steps for preview and picker (depends on T042, T044)
- [X] T046 [US1] Add every user-facing string of T037–T045 to `locales/en.ftl` and read them through `i18n.rs` (no hard-coded text)
- [X] T047 [US1] Implement `cargo xtask budget` in `xtask/src/main.rs`: builds the 1,000-session corpus, runs `--bench` twice and fails if `first_frame_ms` > 50 or `rss_idle_mb` ≥ 30; wire into `.github/workflows/ci.yml` on every tier-1 target (SC-001, SC-005, Constitution Quality Gates) (depends on T022, T045)

**Checkpoint**: quickstart 1–3, 5, 10, 11, 20, 21 and 24 (without the skill line) pass

---

## Phase 4: User Story 2 - Preview a session before opening it (Priority: P1)

**Goal**: A preview pane with the session brief; instant on repeat; `show --brief`.

**Independent Test**: quickstart 4.

### Tests for User Story 2

- [X] T048 [P] [US2] Brief tests in `crates/sessiontower-core/tests/brief.rs`: header, last N turns and per-turn cut from each fixture, backward tail read on the large corpus session (data-model.md `Brief.header`, `Brief.tail`, `Brief.text`)
- [X] T049 [P] [US2] `show --brief [--json]` contract test in `crates/sessiontower/tests/cli_show_brief.rs`: shape per `contracts/cli.md`, masked output on `fixtures/secrets/claude/`

### Implementation for User Story 2

- [X] T050 [US2] Implement `Brief` and `BriefCache` in `crates/sessiontower-core/src/brief.rs`: data-model.md `Brief.header`, `Brief.tail` (last N turns, default 8) and `Brief.text` (≤ 1,200 characters per turn), backward tail read, cache files per data-model.md `BriefCache` LRU-pruned to 50 MB (depends on T031)
- [X] T051 [US2] Implement the preview worker in `crates/sessiontower/src/tui/preview.rs`: cached briefs drawn immediately, ~30 ms debounce only on cache misses (research R4), Ctrl+T toggle and `ui.preview = right | bottom | hidden` without losing the selection
- [X] T052 [US2] Implement `show <ref> --brief [--last N] [--json]` in `crates/sessiontower/src/cmd/show.rs` through the masker (FR-010, FR-018) (depends on T050)
- [X] T053 [US2] Record `LaunchStats.preview_cached_max_ms`, `LaunchStats.preview_first_max_ms` and `LaunchStats.preview_first_bytes` in `crates/sessiontower/src/tui/preview.rs`; add a preview step to the bench script in `crates/sessiontower/src/tui/bench.rs` (T045) and extend `cargo xtask budget` in `xtask/src/main.rs` with ≤ 30 ms repeat and ≤ 300 ms first preview of the 25 MB session (SC-002)
- [X] T054 [US2] Add preview strings to `locales/en.ftl`

**Checkpoint**: quickstart 4 passes; US1 still passes

---

## Phase 5: User Story 3 - Relay a session to a different agent (Priority: P2)

**Goal**: Tab → numbered card → target agent starts with the opening message and loads the
paged, masked transcript; Ctrl+O new session through the same picker.

**Independent Test**: quickstart 6, 7, 13, 17, 18, 19; SC-003, SC-007.

### Tests for User Story 3

- [X] T055 [P] [US3] Transcript tests in `crates/sessiontower-core/tests/transcript.rs`: on fixtures with compaction summaries, duplicates, tool calls and a sub-agent — excluded records absent, tool calls one line, pages ≤ 20,000 characters split at turn boundaries, footer and end marker exact, page markers identical in every interface language, masked count in the page-1 header, same input → same pages (quickstart 7)
- [X] T056 [P] [US3] Opening-message tests in `crates/sessiontower-core/tests/relay.rs`: ≤ 1,200 characters with long titles and folders in en and ko, title 100 and folder 200 cuts, folder then title dropped, exit 10 when the load command alone cannot fit, `<bin>` bare vs absolute, quoting a path with a space, refusal for `"`, `$`, `` ` ``, `%`, `!`, masked title, `{name}` masked and cut (`contracts/cli.md` Rules)
- [X] T057 [P] [US3] CLI contract tests in `crates/sessiontower/tests/cli_relay.rs`: `show --transcript [--page N]` (exit 7), `show --json`, `relay --to --print` (exit 5, 10), `new --print`, all masked on `fixtures/secrets/claude/` (quickstart 13)

### Implementation for User Story 3

- [X] T058 [US3] Implement the cleaned transcript and paging in `crates/sessiontower-core/src/transcript.rs`: data-model.md `Transcript.turns` (exclusions, one-line tool calls), `Transcript.masked` (count from the masker), `Transcript.pages` (≤ 20,000 characters, footer and end marker, deterministic) with the versioned, untranslated page format of `contracts/cli.md` (depends on T031, T021)
- [X] T059 [US3] Implement `show <ref> --transcript [--page N]` and `show <ref> --json` in `crates/sessiontower/src/cmd/show.rs` (depends on T058, T052)
- [X] T060 [US3] Implement relay composition in `crates/sessiontower-core/src/relay.rs`: data-model.md `Relay.opening_message` (Fluent `relay-opening`, ≤ 1,200 characters, masked title, length rules and exit 10), `Relay.load_command` (`<bin>` resolved by asking the login shell once when `use_shell = true`, quoting and refused characters), `Relay.command` (shell-quoted rendering of `AgentSpec.start_cmd` with `{name}` masked and cut to 100 characters per data-model.md `AgentSpec.start_cmd`), and `AgentSpec.new_cmd` rendering (depends on T058)
- [X] T061 [US3] Implement `relay <ref> --to <agent> [--print]` and `new <agent> [--cwd PATH] [--print]` in `crates/sessiontower/src/cmd/relay.rs` and `crates/sessiontower/src/cmd/new.rs` (exit 5, 10) (depends on T060, T038)
- [X] T062 [US3] Implement the card picker in `crates/sessiontower/src/tui/picker.rs`: card order and disabled cards per `contracts/keys.md`, number keys, arrows/Tab/Shift+Tab, Enter, Esc back with filter and selection kept, keys from the resolved key map, notice footer line (FR-018), compact one-line-per-agent picker below 80×24, used by Tab (relay) and Ctrl+O (new session) (depends on T042)
- [X] T063 [US3] Port the braille z-buffer renderer into `crates/sessiontower/src/tui/art/` as a ratatui widget: art generated from `AgentSpec.glyph`, user-supplied `art` frames, still monograms when `ui.reduce_motion = true` or in screen-reader mode, record `LaunchStats.animation_frame_max_ms` (FR-014, Constitution VII, research R10)
- [X] T064 [US3] Add a picker step to the bench script in `crates/sessiontower/src/tui/bench.rs` (T045) and extend `cargo xtask budget` in `xtask/src/main.rs` to fail when `animation_frame_max_ms` > 5 (Constitution IV, Quality Gates)
- [X] T065 [US3] Add a CI step in `.github/workflows/ci.yml` checking that `crates/sessiontower/src/tui/art/` contains only the renderer and generated or user-supplied art (no third-party outlines; Constitution VII)
- [X] T066 [US3] Wire Tab and Ctrl+O into `crates/sessiontower/src/tui/app.rs` (List ↔ Picker) and launch the chosen relay or new session through T061's code path
- [X] T067 [US3] Add relay, picker and notice strings incl. `relay-opening` (≤ 500 characters) to `locales/en.ftl`
- [ ] T068 [US3] Manual relay check (quickstart 6): Claude → Codex, Codex → Claude, Claude → Antigravity with nothing installed in the target; once with the binary in a folder whose path has a space and not on PATH; record results in `specs/001-session-relay/research.md` R6

**Checkpoint**: quickstart 6, 7, 13, 17, 18, 19 pass; SC-003 and SC-007 met; US1 and US2 still pass

---

## Phase 6: User Story 4 - Install once, use in any terminal (Priority: P2)

**Goal**: Snippets for nine targets, Korean UI, themes and NO_COLOR, screen-reader mode,
release channels and install docs.

**Independent Test**: quickstart 8, 9, 14–16, 22, 23; SC-004, SC-008, SC-009.

### Tests for User Story 4

- [X] T069 [P] [US4] Palette contrast unit tests as a `#[cfg(test)]` module in `crates/sessiontower/src/tui/theme.rs`: every light colour ≥ 4.5:1 against white, every dark colour against black, tinted-background replacement, a configured agent colour below 4.5:1 replaced (WCAG formula; SC-009, FR-021)
- [X] T070 [P] [US4] Screen-reader snapshot test in `crates/sessiontower/tests/plain.rs`: the full find → choose → resume and relay flow emits only plain lines and newlines, at 40×10 too (FR-022)
- [X] T071 [P] [US4] Snippet smoke test in `crates/sessiontower/tests/integrate.rs`: each `integrate <target>` output parses where a linter exists and runs exactly `sessiontower` or its absolute path plus cwd and, for popups and shell widgets, `--after-exit close` (`contracts/integrations.md`)

### Implementation for User Story 4

- [X] T072 [P] [US4] Write the nine snippets in `integrations/` (wezterm.lua, tmux.conf, zellij.kdl, kitty.conf, wt.json, zsh.zsh, bash.sh, fish.fish, pwsh.ps1) per `contracts/integrations.md`
- [X] T073 [P] [US4] Implement `cargo xtask ftl-check` in `xtask/src/main.rs`: every key of `locales/en.ftl` present in each shipped `.ftl`, failing CI for shipped languages and listing gaps for others (SC-008)
- [X] T074 [US4] Implement `integrate <target>` in `crates/sessiontower/src/cmd/integrate.rs`: prints the snippet, filling the absolute binary path for GUI-started terminals (`contracts/integrations.md`) (depends on T072)
- [X] T075 [US4] Implement themes in `crates/sessiontower/src/tui/theme.rs`: light and dark palettes, `ui.theme`, OSC 11 query after the first frame, waiting up to 500 ms for the Device Attributes answer (research R17), `COLORFGBG`, remembered background from data-model.md `TerminalTheme` for the first frame, redraw in place on a different answer, remove the record and redraw without palette colours on no answer, `NO_COLOR` wins, configured colours checked (data-model.md `AgentSpec.color`; research R17; FR-021)
- [X] T076 [US4] Report configured agent colours below 4.5:1 against the remembered background as warnings in `crates/sessiontower/src/cmd/doctor.rs` (`contracts/config.md`, quickstart 22) (depends on T075)
- [X] T077 [US4] Implement the screen-reader front-end in `crates/sessiontower/src/plain/`: numbered lines, stdin prompts, no alternate screen or cursor movement, enabled by `--screen-reader` or `ui.screen_reader` (research R17, FR-022)
- [X] T078 [US4] Add theme, integrate, screen-reader and doctor contrast-warning strings to `locales/en.ftl`
- [X] T079 [US4] Translate every key of `locales/en.ftl` into `locales/ko.ftl`, keeping `relay-opening` ≤ 500 characters, and turn on `ftl-check` in `.github/workflows/ci.yml` (FR-019, SC-008) (depends on T073, T078)
- [X] T080 [P] [US4] Add `.github/workflows/release.yml` using dist for the five tier-1 targets with every channel of the constitution: GitHub Releases with checksums, Homebrew tap, Scoop bucket, winget, `cargo install`, and a one-line install script (Constitution Platform & Distribution)
- [X] T081 [P] [US4] Add `.github/workflows/drift.yml`: scheduled job that installs the latest agent CLIs and runs a smoke conversation where possible (research R12, SC-006)
- [X] T082 [US4] Write `README.md` install and key-binding sections for each OS and target, the PATH requirement for GUI terminals, masking as best effort, the language and accessibility options (SC-004)
- [ ] T083 [US4] Manual reach check: quickstart 8 in every target, quickstart 16 with NVDA on Windows and VoiceOver on macOS, and quickstart 23 timed on a clean VM of each tier-1 OS; record results in `specs/001-session-relay/quickstart-results.md` (SC-004, SC-009)

**Checkpoint**: quickstart 8, 9, 14–16, 22, 23 pass; SC-004, SC-008 and SC-009 met

---

## Phase 7: User Story 5 - Agents can use the same history (Priority: P3)

**Goal**: Optional companion skill installed safely into each agent.

**Independent Test**: quickstart 12 and the skill line of quickstart 24.

### Tests for User Story 5

- [X] T084 [P] [US5] `skill install` tests in `crates/sessiontower/tests/cli_skill.rs`: absent folder → written with marker; unchanged marker → upgraded; edited file or foreign folder → exit 6 and nothing written; `--dry-run` names each agent's skill folder (data-model.md `SkillMarker`, `AgentSpec.skill_dir`)

### Implementation for User Story 5

- [X] T085 [P] [US5] Write `skills/sessiontower/SKILL.md` per `contracts/skill.md`: triggers, only `list --json`, `search --json`, `show --transcript [--page N]`, no parsing or store paths
- [X] T086 [US5] Implement `skill install [--agent A]... [--dry-run]` in `crates/sessiontower/src/cmd/skill.rs`: skill folders from data-model.md `AgentSpec.skill_dir`, marker with sha256 list (data-model.md `SkillMarker`), exit 6 cases (research R9) (depends on T085)
- [X] T087 [US5] Report data-model.md `AgentSpec.skill_installed` and an outdated-skill warning in `crates/sessiontower/src/cmd/doctor.rs`
- [X] T088 [US5] Add skill-install and outdated-skill strings to `locales/en.ftl` and their translations to `locales/ko.ftl` so `ftl-check` stays green (SC-008)

**Checkpoint**: quickstart 12 and 24 (skill line) pass

---

## Phase 8: Polish & Cross-Cutting Concerns

- [X] T089 [P] Add `CHANGELOG.md` and `.github/release-notes-template.md`, which lists missing translation keys (SC-008)
- [ ] T090 Run every quickstart scenario 1–24 on all five tier-1 targets and record results in `specs/001-session-relay/quickstart-results.md`
- [X] T091 Run `/speckit-converge` to compare the code with spec, plan and tasks and append any unbuilt work to `specs/001-session-relay/tasks.md`

---

## Dependencies & Execution Order

### Phase Dependencies

- **Setup (Phase 1)**: none
- **Foundational (Phase 2)**: after Setup; blocks all stories. T008 and T011 come first: fixtures from real stores (T014, T015) need the anonymiser, and the Antigravity fixtures, adapter and skill folder (T015, T030, T086) need the spike's findings.
- **US1 (Phase 3)** → **US2 (Phase 4)** → **US3 (Phase 5)** → **US4 (Phase 6)** → **US5 (Phase 7)**, in this order: US2 and US3 both extend `cmd/show.rs`, `tui/app.rs`, the bench script, `xtask/src/main.rs` and `locales/en.ftl`, and US4 translates and themes the screens of US1–US3
- **Polish (Phase 8)**: after all stories

### Within Each Story

- Test tasks before implementation; they must fail first
- sessiontower-core modules before the commands and TUI that use them
- Strings added to `en.ftl` in the same story that introduces them; from US4 on, `ko.ftl` is kept complete in the same task

### Parallel Opportunities

- Setup: T004–T007
- Foundational: T010, T019, T021 alongside T011–T013; T014–T016 together after T011; T023–T027 together; adapters T028–T030 together
- US1: tests T032–T035 together; T039 and T041 alongside T040
- US2: T048, T049 together; T052 alongside T051
- US3: T055–T057 together
- US4: T069–T073 together; T080, T081 alongside the rest
- US5: T084, T085 together

---

## Parallel Example: User Story 1

```bash
# Tests first, together:
Task: "Search tests in crates/sessiontower-core/tests/search.rs"
Task: "Relocation guard tests in crates/sessiontower-core/tests/relocation.rs"
Task: "CLI contract tests in crates/sessiontower/tests/cli_list.rs"
Task: "doctor --json contract test in crates/sessiontower/tests/cli_doctor.rs"

# After T036 lands, commands in parallel:
Task: "Implement list and search in crates/sessiontower/src/cmd/list.rs and search.rs"
Task: "Implement doctor in crates/sessiontower/src/cmd/doctor.rs"
```

## Parallel Example: User Story 3

```bash
Task: "Transcript tests in crates/sessiontower-core/tests/transcript.rs"
Task: "Opening-message tests in crates/sessiontower-core/tests/relay.rs"
Task: "CLI contract tests in crates/sessiontower/tests/cli_relay.rs"
```

---

## Implementation Strategy

### MVP First (User Story 1)

1. Phase 1 Setup
2. Phase 2 Foundational, starting with the Antigravity spike (T008) and the anonymiser (T011)
3. Phase 3 US1
4. **STOP and VALIDATE**: quickstart 1–3, 5, 10, 11, 20, 21, 24 (without skill line)

### Incremental Delivery

1. Setup + Foundational → adapters and index proven on anonymised fixtures
2. US1 → one list, resume (MVP)
3. US2 → preview
4. US3 → relay, the differentiator
5. US4 → reach: terminals, Korean, accessibility, release
6. US5 → optional skill

---

## Notes

- [P] = different files, no dependency on an incomplete task
- Commit after each task or logical group; commit messages follow the repository's existing
  Conventional Commits style
- Stop at any checkpoint to validate the story independently
- Never write to an agent store outside T037 (relocation copy) and T086 (skill folder)
  (Constitution II)
- Fixtures derived from real conversations are committed only after passing through T011; synthetic fixtures such as T016 need not

## Phase 9: Convergence

- [X] T092 [US1] Select the first-ranked match whenever the filter text changes in `crates/sessiontower/src/tui/app.rs` (the typed-character branch of `key` sets an anchor on the session selected before typing and `filter_rows` keeps it, so a newer session that matches weakly stays selected over a title match); keep the anchored session only across background refreshes, Ctrl+D and returning from the picker, and add a test where the newest session matches only through a message while another matches by title, per US1/AC2 (contradicts)
- [X] T093 [US1] Set `CLAUDE_CONFIG_DIR` / `CODEX_HOME` for the launched agent in `crates/sessiontower-core/src/launch.rs` `apply_agent_home` only when the home comes from `agents.<id>.root`, and leave the environment untouched for default and variable-given homes: exporting `CLAUDE_CONFIG_DIR=~/.claude` when the user never set it makes Claude Code read `~/.claude/.claude.json` instead of `~/.claude.json`, so a resumed or relayed session starts with another global config (trust, MCP servers, onboarding), per US1/AC3 and research R7 (contradicts)
- [X] T094 [US3] Print the `picker-relay-notice` line in screen-reader mode before the agent choice prompt, not after a target has been chosen, in `crates/sessiontower/src/plain/mod.rs` `choose_agent`, per FR-018 and contracts/cli.md "one footer line before a choice is made" (partial)
- [X] T095 Make adding a language need only the new `locales/<lang>.ftl`: embed every file in `locales/` without editing the `SHIPPED` list in `crates/sessiontower-core/src/i18n.rs`, and have `cargo xtask ftl-check` take the shipped set from the same source instead of its own `SHIPPED` constant in `xtask/src/ftl.rs` (today a language embedded in i18n.rs but missing from xtask is reported as "not in the binary yet" and its gaps do not fail CI), per FR-019 (partial). Decided: the languages promised complete (`COMPLETE` in `xtask/src/ftl.rs`, now en and ko) fail CI on any gap; any other file ships with per-key English fallback, and `ftl-check --notes` lists its gaps for the release notes, as SC-008 allows
- [X] T096 Run the Linux test and budget jobs of `.github/workflows/ci.yml` on the shipped `x86_64-unknown-linux-musl` and `aarch64-unknown-linux-musl` targets instead of `-gnu`, building the benchmark binary of `xtask/src/budget.rs` for that target, so the Principle IV budgets are measured on the binary users install, per Constitution Development Workflow & Quality Gates and plan Target Platform (partial)
- [X] T097 Make `sessiontower-core` and `sessiontower` packageable for crates.io by moving or copying the embedded `locales/`, `integrations/` and `skills/sessiontower/` files into the crates (`cargo package -p sessiontower-core` failed because `include_str!` paths left the crate), check `cargo package --workspace` in CI, and add the crates.io publish step to the release workflow so `cargo install sessiontower` works, per research R11 and T080 (partial). Packaging, the CI check, and the idempotent `.github/workflows/publish-crates.yml` workflow wired into `release.yml` and `Cargo.toml` are done. The crates were renamed from the working names `agent-relay` and `relay-core`, which are taken on crates.io, to `sessiontower` and `sessiontower-core`, which were free on 2026-12-21
- [X] T098 Translate the user-facing text that is still English under `--lang ko`: clap command and option help in `crates/sessiontower/src/main.rs`, config warnings in `crates/sessiontower-core/src/config.rs` (shown by `doctor` after a translated prefix) and error details raised in sessiontower-core, per FR-019 (partial)
- [X] T099 [US2] Show absolute times in the preview pane and `show --brief` as local `YYYY-MM-DD HH:MM` instead of UTC ISO 8601 with `Z` (`crates/sessiontower-core/src/brief.rs` via `text::timestamp`), keeping ISO UTC in JSON and transcript pages, per research R16 (partial)
- [X] T100 [US1] Show the matching message line under a session that matched only through the user's messages in screen-reader mode, in `crates/sessiontower/src/plain/mod.rs` `list`, per FR-003 (partial)
- [X] T101 Reconcile the exit codes with contracts/cli.md: the TUI started without a terminal exits 2, which the contract reserves for usage errors (`crates/sessiontower/src/tui/mod.rs`), and `skill install` exits 1 when no agent is in use, a named agent is disabled or a write fails, which its row does not list (`crates/sessiontower/src/cmd/skill.rs`); change the codes or document them, per contracts/cli.md (contradicts)

## Phase 10: TUI Overhaul & Contract Convergence

- [X] T102 [US1] Add case-insensitive `agent:<prefix>` and `dir:<text>` query parsing in `crates/sessiontower-core/src/search.rs`, expose `Query::terms()` for match highlighting, and update `crates/sessiontower-core/tests/search.rs`, per FR-003, FR-017, contracts/cli.md, and data-model.md `SearchMatch.score` and `SearchMatch.via_message`
- [X] T103 [US2] Add zero-dependency Markdown and code-block renderer in `crates/sessiontower/src/tui/markdown.rs` with Unicode-safe inline styles, syntax coloring, search highlighting, and cell-exact wrapping, per FR-004, FR-020, and research R18
- [X] T104 [US2] Implement bottom-first two-stage preview scrolling in `crates/sessiontower/src/tui/preview.rs` (8-turn brief immediately, background `sessiontower_core::window::read_window` up to 300 turns / 192 KiB on scroll/focus, queued upward scroll preserved while loading, sticky speaker header, clipped/capped banner, bordered empty-state panel), per FR-004, data-model.md `Brief.truncated_older` and `PreviewWindow`, and research R18
- [X] T105 [US1] Redesign the TUI layout in `crates/sessiontower/src/tui/list.rs`, `picker.rs`, and `theme.rs` (search box with cursor and localized language badge, agent filter tabs, rounded sessions panel with 9-cell Korean age column and formatted keycap footer, centered rounded picker modal, WCAG 4.5:1 tinted-surface checks), per FR-002, FR-017, FR-020, FR-021, and SC-008
- [X] T106 [US4] Enforce `[keys]` rebinding precedence over secondary shortcuts in both `List` and `Preview` focus, add `Ctrl+L` live language cycling (`I18n::next_language` propagated to `ctx.lang`), fix mouse capture lifecycle (enable after OSC 11 query, disable before `disable_raw_mode`), ignore passive `Moved`/`Drag`/`Up` events for idle RSS sampling, add search-box click focus recovery and active agent-tab toggle-off, and add regression tests in `crates/sessiontower/src/tui/app.rs` and `mod.rs`, per FR-004, FR-017, FR-019, SC-005, data-model.md `LaunchStats.rss_idle_mb`, contracts/keys.md, and contracts/config.md
- [X] T107 [US4] Update `crates/sessiontower-core/locales/en.ftl` and `ko.ftl` with TUI overhaul, wheel scroll, and localized badge strings and prune 7 unused legacy keys (182 messages each, complete via `xtask ftl-check`), per FR-019 and SC-008
- [X] T108 Synchronize `specs/001-session-relay/` (`spec.md`, `plan.md`, `research.md`, `data-model.md`, `quickstart.md`, `contracts/keys.md`, `contracts/cli.md`, `contracts/config.md`), `crates/sessiontower/skills/sessiontower/SKILL.md`, and `README.md` with the implemented contracts and add full contract audit coverage
- [X] T109 Independent-review remediation: extract Stage 2 into `crates/sessiontower-core/src/window.rs` (`300 turns / 192 KiB / 8,000 chars / 20 KiB bytes`), emit per-file `cargo:rerun-if-changed` in `build.rs`, replace dynamic UUID replay regex in `brief.rs` with static `OnceLock<regex::bytes::Regex>` byte scan, enforce canonical `backtab` and fixed/duplicate `[keys]` rejection in `config.rs`, fix O(N^2) `markdown.rs`/`highlight_terms`, merge `code_spans`, switch wrapping/truncation to grapheme clusters, fix WCAG 4.5:1 surface contrast, add `LineKind` sticky guard and tracked preview worker lifecycle, expire `osc.rs` `LateReply`, and reorder `xtask/src/budget.rs` to keep Stage 2 live during idle RSS sampling
- [X] T110 Re-verify full CI (`fmt`, `clippy -D warnings`, `ftl-check`, `cargo test --workspace --locked`, closure builds, MSRV 1.89.0, art check, `xtask budget`, release build) and update `specs/001-session-relay/` and `README.md` docs to match

## Phase 11: Verification, 3D Wordmarks, 5-Language i18n and Release Convergence

- [X] T111 [US2] Fix Markdown table alignment (`render_table_block` box-grid tables with backtick/escape awareness, water-filling widths and in-cell wrapping), closed 4-sided code boxes, full-width rules and 4-cell tab stops in `crates/sessiontower/src/tui/markdown.rs`
- [X] T112 [US1] Add 3-layer verification gate (`crates/sessiontower/src/tui/probe.rs` invariant matrix, `crates/sessiontower/tests/tui_pty.rs` PTY integration suite with `osc.rs` RAII `VtInputGuard` ConPTY race fix, and 60fps scroll/list frame budget check in `xtask/src/budget.rs`)
- [X] T113 [US3] Upgrade picker card art to 3D extruded rotating wordmarks (`CLAUDE`, `CODEX`, `AGY`) in `crates/sessiontower/src/tui/art/` and `picker.rs` while preserving 1-cell badges and custom `glyph`/`art` overrides
- [X] T114 [US4] Ship 5 complete Fluent locales (`en`, `ko`, `ja`, `zh`, `es`, 184 messages each) enforced by `xtask ftl-check`, fix CJK wide-character modal border clearing in `picker.rs`, and publish flat-matte `docs/logo.svg`, studio-framed `docs/relay-hero.png` and keystroke-HUD `docs/demo.gif` across 5 standalone READMEs
- [X] T115 Complete `T097` idempotent `crates.io` publish workflow (`.github/workflows/publish-crates.yml`, `release.yml`, `Cargo.toml`), update `CHANGELOG.md` and `.github/release-notes-template.md`, and record Windows 11 quickstart sweep in `specs/001-session-relay/quickstart-results.md`
