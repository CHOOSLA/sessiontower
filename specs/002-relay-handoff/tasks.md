---
description: "Task list for Rich Session Handoff (002-relay-handoff)"
---

# Tasks: Rich Session Handoff

**Input**: Design documents from `/specs/002-relay-handoff/`

**Prerequisites**: `plan.md` (required), `spec.md` (required for user stories), `research.md`, `data-model.md`, `contracts/` (`cli.md`, `keys.md`, `config.md`, `bundle.md`), `quickstart.md`

**Tests**: Test tasks strictly precede implementation files in each phase per repository workflow (`plan.md` Testing section) and Constitution Principle III. Tests must be written to fail before implementing production code.

**Organization**: Tasks are grouped 1-to-1 with `plan.md` Delivery Phases and user stories (`US1` through `US4`). Once Foundational (and noted wiring prerequisites) complete, each story's scoped checkpoint can be validated independently.

## Format: `[ID] [P?] [Story] Description`

- **[P]**: Can run in parallel (strictly disjoint files, no dependencies on incomplete tasks)
- **[Story]**: Which user story this task belongs to (`US1`, `US2`, `US3`, `US4`); omitted for Setup, Foundational, and Polish phases
- Every task includes exact repository file paths and explicit `FR-###` (and `SC-###` where applicable) traceability tags

## Path Conventions

- Core library: `crates/sessiontower-core/src/`, `crates/sessiontower-core/locales/`, `crates/sessiontower-core/tests/`
- Binary crate: `crates/sessiontower/src/`, `crates/sessiontower/skills/`, `crates/sessiontower/tests/`
- Repository tasks: `xtask/src/`

---

## Phase 1: Setup (Shared Infrastructure)

**Purpose**: Wire module boundaries, Windows security and clipboard feature flags (design constraint: zero new external crate packages/versions; local `Cargo.lock` dependency edges updated for `--locked` CI), and locale opening-template length checks before foundational code begins.

- [ ] T001 [P] Register `#[cfg(not(outside_closure = "handoff"))] pub mod handoff;` in `crates/sessiontower-core/src/lib.rs` and create stub `crates/sessiontower-core/src/handoff.rs`, keeping exact `build.rs` closure modules (`parser = {adapters, config, i18n, index, model, state, text}` and `brief = {adapters, brief, config, i18n, index, mask, model, state, text}`) free of any `handoff::` token (`window.rs` is outside both closures and kept clean as an extra precaution) (FR-018, `research.md` R7)
- [ ] T002 [P] Add `sha2.workspace = true` (already in `Cargo.lock`) and **5** Windows `windows-sys = "0.61"` features (`Win32_Foundation`, `Win32_Security`, `Win32_Security_Authorization`, `Win32_Storage_FileSystem`, `Win32_System_Threading`) in `crates/sessiontower-core/Cargo.toml`, add 5 Windows `windows-sys = "0.61"` clipboard features (`Win32_Foundation`, `Win32_System_DataExchange`, `Win32_System_Memory`, `Win32_System_Ole`, `Win32_UI_WindowsAndMessaging`) in `crates/sessiontower/Cargo.toml`, update only the local `sessiontower-core` dependency edges in `Cargo.lock` (zero new external crate packages/versions so `--locked` CI stays green), and register stub `crates/sessiontower/src/clipboard.rs` in `crates/sessiontower/src/main.rs` (FR-002, FR-007, FR-011, FR-013, `research.md` R1, R3, R6)
- [ ] T003 [P] Extend `xtask/src/ftl.rs` so `cargo xtask ftl-check` checks `OPENING_MAX` (`500` chars) on `relay-opening` and all `relay-opening-*` keys across shipped locales per `contracts/cli.md` and `quickstart.md` Q13 (FR-016)

---

## Phase 2: Foundational (Blocking Prerequisites)

**Purpose**: Shared `[relay]` configuration, handoff option/guard types, and lock-serialized non-recursive verified-deletion registry infrastructure that MUST be complete before any user story phase.

**CRITICAL**: No user story work begins until this phase is complete.

- [ ] T004 [P] Write failing `[relay]` config parsing and out-of-range fallback warning tests in `crates/sessiontower-core/tests/config.rs` per `contracts/config.md` (FR-005, FR-007, FR-012, FR-015, FR-016)
- [ ] T005 Implement `pub relay: RelayConfig` on `Config` and `Config::protected_paths()` (forbidden roots ONLY: ALL `AgentId::ALL` enabled AND disabled stores/skill dirs plus `paths.cache` / `cache_dir`; does NOT include `state_dir`) in `crates/sessiontower-core/src/config.rs` (replacing top-level `Config.extra_secret_patterns` and updating callers in `crates/sessiontower/src/cmd/list.rs`, `crates/sessiontower/src/cmd/relay.rs`, and `crates/sessiontower/src/cmd/show.rs`) and add config range-warning Fluent keys in `crates/sessiontower-core/locales/{en,ko,ja,zh,es}.ftl` per `contracts/config.md` (citing `data-model.md` `RelayConfig.extra_secret_patterns`, `data-model.md` `RelayConfig.stage_bundle`, `data-model.md` `RelayConfig.bundle_ttl_hours`, `data-model.md` `RelayConfig.max_bundles`, `data-model.md` `RelayConfig.brief_turns`, `data-model.md` `RelayConfig.clipboard_max_chars`) (FR-002, FR-005, FR-007, FR-012, FR-015, FR-016)
- [ ] T006 [P] Write failing registry concurrency, `bundle_id` regex, symlink/reparse refusal, replaced `bundle.json` + body (`meta_sha256` mismatch), modified/SHA-256-mismatch & unknown-file preservation (`skipped_unverified`), transient-vs-corrupt separation, mandatory `.corrupt-<timestamp>.json` backup (preserving original on backup failure), salvage/root-scan recovery, post-staging registry-write rollback (plus partial rollback `stderr` warning), partial-unlink retention (`bundle.json` & entry kept on `BRIEF.md`/`TRANSCRIPT.md` failure), swapped dir/file after check, tampered registry, temp-root change, 60s grace window, and `ensure_safe_write_target` tests (checking disabled agents, `cache_dir`, and `state_dir` registry/lock candidate writes) in `crates/sessiontower-core/tests/handoff.rs` (FR-002, FR-007, FR-018, `research.md` R1, R3)
- [ ] T007 Implement shared types (`HandoffSlice`, `TargetFolderMode`, `SteeringNote`, `HandoffOptions`), `safe_id_slug`, and `ensure_safe_write_target` (checking candidate write targets — workspace, temp handoff subdir, Git `info/exclude`, exports, and `state_dir` holding registry/lock files — against `Config::protected_paths()` plus symlink/reparse targets; runs after `T005` and `T006`) in `crates/sessiontower-core/src/handoff.rs` (citing `data-model.md` `HandoffSlice`, `data-model.md` `TargetFolderMode`, `data-model.md` `SteeringNote`, `data-model.md` `HandoffOptions.slice`, `data-model.md` `HandoffOptions.note`, `data-model.md` `HandoffOptions.folder_mode`, `data-model.md` `HandoffOptions.stage_bundle`) (FR-002, FR-004, FR-009, FR-014, FR-018)
- [ ] T008 Implement locked (`state_dir/handoff-registry.lock`), OS object-identity-anchored non-recursive verified-deletion `HandoffRegistry` and `HandoffRegistryEntry` (`meta_sha256` -> `<= 64 KiB` `bundle.json` -> `brief_sha256`/`transcript_sha256` chain; pre-delete `ensure_safe_write_target`; Unix `(st_dev, st_ino)` + `O_NOFOLLOW` / Windows open handles + `GetFileInformationByHandle` + `SetFileInformationByHandle(FileDispositionInfo)`; deleting `BRIEF.md`/`TRANSCRIPT.md` first and `bundle.json` last, retaining `bundle.json` and registry entry on partial failure; `remove_dir` only; `skipped_unverified` & `corrupt_backups`; 60s launch grace window without child-PID tracking; transient-vs-corrupt separation with mandatory `.corrupt-<timestamp>.json` backup preserving original on failure + salvage/root scan; post-staging rollback to `CommandFallback` with explicit `stderr` warning if partial) in `crates/sessiontower-core/src/handoff.rs` (citing `data-model.md` `HandoffRegistry.version`, `data-model.md` `HandoffRegistry.bundles`, `data-model.md` `HandoffRegistryEntry.bundle_dir`, `data-model.md` `HandoffRegistryEntry.root_dir`, `data-model.md` `HandoffRegistryEntry.created_at_ms`, `data-model.md` `HandoffRegistryEntry.meta_sha256`) (FR-007, FR-018, `research.md` R3)

**Checkpoint**: Foundation ready. User story phases can now proceed in priority order.

---

## Phase 3: User Story 1 - Relay any session without sandbox blocks or full-history reading delays (Priority: P1) MVP

**Goal**: Stage a secret-masked two-tier handoff bundle (`BRIEF.md` + `TRANSCRIPT.md` + `bundle.json`) inside `<target_cwd>/.sessiontower/handoff/<bundle_id>/` with creation-time owner-only permissions, pure-Rust local Git `info/exclude`, fallback chain (`Workspace -> UserTemp -> CommandFallback` with `3-B` bundle-less slicing/notes), cross-folder registry sweep, manual `relay --clean`, and concise opening message v2.

**Independent Test**: On a 220+ turn / 6+ page session inside a clean Git repository (standard repo, nested `packages/web/`, and worktree), relay with default options. Verify Q1-Q6 and migrated `cli_relay.rs` pass independently: `BRIEF.md`, `TRANSCRIPT.md`, and `bundle.json` exist with masked secrets, `git check-ignore -q .sessiontower/` exits `0`, `git status --porcelain` is empty, `.gitignore` is unchanged, `relay --clean --json` removes all verified bundles (`remaining_bundles == 0`, preserving foreign files as `skipped_unverified`), and `--print` performs zero bundle/registry/Git mutations.

### Tests for User Story 1

> **NOTE: Write these tests FIRST and verify they FAIL before implementation.**

- [ ] T009 [P] [US1] Write failing US1 bundle, brief, transcript, Git-exclude (`git check-ignore`, `git rev-parse --git-path info/exclude` parity, nested `packages/web/`, linked worktree `<wt_gitdir>/gitdir` back-link, real submodule `.git/modules/` / `core.worktree`, external `commondir` on `.git/`, unrelated Git dir, broad parent `.gitignore` negation `!*`/`!.*`, broken/symlink `.git` superproject stop, hardlink `info/exclude`, `/.sessiontower/` non-equivalence), Unix `0700`/`0600` permission, Windows creation-time `CreateDirectoryW`/`CreateFileW` `SECURITY_ATTRIBUTES` `D:P` ACL on app-owned dirs/files in both `Workspace` and `UserTemp` (never altering `%TEMP%` root; pre-existing shared dir `SE_DACL_PROTECTED`/`EqualSid` fallback), `Turn #<U1>` opening goal, unified `resolve_masked_title` (preserving distinct custom 200-char user titles, whitespace-normalized clipped prompt recovery, `<short-id>` fallback when unreadable), `<= 650`-char metadata reduction ladder, `M02` tool fixtures (`grep`/`glob`/`ls`, `ask_question`, name-only, unrecognized, `TRANSCRIPT.md` 200-char bullet), per-artifact `masked_secrets` (`TRANSCRIPT.md` excludes `BRIEF.md`-only note), custom `extra_secret_patterns` regex, pre-truncation secret masking across every handoff cut boundary, and 220-turn 6-page fixture tests in `crates/sessiontower-core/tests/handoff.rs` (FR-001..FR-005, FR-007, FR-015, SC-001, SC-002, SC-005, SC-006)
- [ ] T010 [P] [US1] Write failing `opening_message_bundle` (no `relay-opening-pwsh`, complete Windows UTF-16 `<= 7,500` code units across `use_shell=true`, direct `render_args`, `.cmd`/`.bat` refusal, custom `agents.<id>.start`, PowerShell quote round-trip, shared `format_cli_ref` parity and exit `10` on control chars, steering-note masking, `resolve_masked_title` parity) and `3-B` bundle-less `--note`/`--last`/`--from-turn` tests (incl. **2-page sliced `show --transcript --last 5` fixture verifying every pagination footer preserves `--last`/`--from-turn` and `format_cli_ref`**, plus unsliced backward compat) in `crates/sessiontower-core/tests/relay.rs` and `crates/sessiontower-core/tests/transcript.rs` per `contracts/cli.md` (FR-004, FR-006, FR-015, SC-006)
- [ ] T011 [P] [US1] Write failing US1 CLI migration, clean, and doctor tests in `crates/sessiontower/tests/cli_relay.rs` and `crates/sessiontower/tests/cli_doctor.rs`: migrate `v0.1.0` command-mode `--print` and `<bin>` exit-`10` assertions to `--no-bundle --print`, verify zero bundle/registry/workspace/temp/Git mutations on `--print` (normal `cache_dir` refresh matches `v0.1.0`), verify `relay --clean [--json]` (`remaining_bundles == 0`, `skipped_unverified`), and verify `doctor --json` `handoff_bundles` (incl. `corrupt_backups`) (FR-007, FR-017)

### Implementation for User Story 1

- [ ] T012 [US1] Implement `3-B` optional mutually exclusive `Last(N)` / `FromTurn(N)` conversational slicing in `crates/sessiontower-core/src/transcript.rs` (**preserving `--last <N>` / `--from-turn <N>` and shared `format_cli_ref` in both `reserve` and every pagination footer inside `20,000` chars**, plus shared `resolve_masked_title` header), wire `--last`/`--from-turn` on `Command::Show` across `crates/sessiontower/src/main.rs`, `crates/sessiontower/src/cmd/mod.rs`, and `crates/sessiontower/src/cmd/show.rs`, update `cli-arg-last` wording, and add `cli-show-from-turn` help keys across `crates/sessiontower-core/locales/{en,ko,ja,zh,es}.ftl` so `help::tests::every_command_and_option_has_help_text` stays green per `contracts/cli.md` (FR-004, FR-015, FR-016, FR-017)
- [ ] T013 [US1] Implement 1-based conversational collector, strict allowlist `FootprintEntry` classifier (invocations requiring non-empty `<target>`, skipping `ask_question`, name-only, and unrecognized tools), shared `resolve_masked_title` provenance helper (preserving custom 200-char user titles, `<short-id>` fallback when unreadable), shared proportional `HandoffBrief` builder (`cap = 24,000`, `<= 650`-char metadata reduction ladder `title 80->32`, `folder 96->40->"-"`, `session 64`, `Turn #<U1>` `## Opening goal` reinstatement, clamped `FromTurn` header, per-artifact `masked_secrets`), and `TRANSCRIPT.md` renderer (`TRANSCRIPT.md` header excludes `BRIEF.md`-only note; tool bullets masked `<= 200` chars) in `crates/sessiontower-core/src/handoff.rs` per `contracts/bundle.md` (citing `data-model.md` `FootprintEntry.kind`, `data-model.md` `FootprintEntry.label`, `data-model.md` `HandoffBrief.text`, `data-model.md` `HandoffBrief.chars`, `data-model.md` `HandoffBrief.included_turns`, `data-model.md` `HandoffBrief.omitted_older_turns`, `data-model.md` `HandoffBrief.truncated_turns`, `data-model.md` `HandoffBrief.footprint_count`, `data-model.md` `HandoffBrief.omitted_footprint_count`, `data-model.md` `HandoffBrief.masked_secrets`) (FR-001, FR-005, FR-015)
- [ ] T014 [US1] Implement pure-Rust Git `info/exclude` resolver (stop at first `.git`, 4-case ownership verification: standard `.git/`, linked worktree `<wt_gitdir>/gitdir`, submodule `.git/modules/` or `core.worktree`, external `commondir` fallback; `HEAD`/`config` validation; worktree-root-to-cwd `.gitignore` `!` negation scan incl. `!*`/`!.*`; no `/.sessiontower/` shortcut; hardlink/reparse refusal; file lock; `UserTemp` fallback) and `HandoffBundle` plus `HandoffBundleMeta` staging (Unix `0700`/`0600` and numeric `euid`; Windows creation-time `CreateDirectoryW`/`CreateFileW` `SECURITY_ATTRIBUTES` `D:P` on app-owned dirs/files in both `Workspace` and `UserTemp`, never modifying `%TEMP%` root, verifying pre-existing dirs via `SE_DACL_PROTECTED`/`EqualSid`, falling back to `paths.state/handoff-temp` and `CommandFallback`; SHA-256 digests; `launch_cwd` decoupled from `StagingMode`) in `crates/sessiontower-core/src/handoff.rs` (citing `data-model.md` `HandoffBundle.bundle_id`, `data-model.md` `HandoffBundle.staging`, `data-model.md` `HandoffBundle.bundle_dir`, `data-model.md` `HandoffBundle.brief_path`, `data-model.md` `HandoffBundle.transcript_path`, `data-model.md` `HandoffBundle.git_exclude_updated`, `data-model.md` `HandoffBundle.git_exclude_warning`, `data-model.md` `HandoffBundle.fallback_reason`, `data-model.md` `HandoffBundle.masked_secrets`, `data-model.md` `HandoffBundle.created_at_ms`, `data-model.md` `HandoffBundleMeta.version`, `data-model.md` `HandoffBundleMeta.bundle_id`, `data-model.md` `HandoffBundleMeta.session_ref`, `data-model.md` `HandoffBundleMeta.agent`, `data-model.md` `HandoffBundleMeta.created_at_ms`, `data-model.md` `HandoffBundleMeta.staging`, `data-model.md` `HandoffBundleMeta.slice`, `data-model.md` `HandoffBundleMeta.total_turns`, `data-model.md` `HandoffBundleMeta.brief_chars`, `data-model.md` `HandoffBundleMeta.omitted_older_turns`, `data-model.md` `HandoffBundleMeta.truncated_turns`, `data-model.md` `HandoffBundleMeta.masked_secrets`, `data-model.md` `HandoffBundleMeta.brief_sha256`, `data-model.md` `HandoffBundleMeta.transcript_sha256`) (FR-002, FR-003, FR-004, FR-007)
- [ ] T015 [US1] Implement `opening_message_bundle(...)`, shared `resolve_masked_title` (for `masked_title`/`session_name`) and `format_cli_ref` (matching `T012`), complete rendered Windows UTF-16 `<= 7,500` code-unit check across every backend (`use_shell=true`, direct `render_args`, `.cmd`/`.bat` refusal, custom `agents.<id>.start`) in `crates/sessiontower-core/src/launch.rs` and `crates/sessiontower-core/src/relay.rs`, `3-B` command-mode `--last`/`--from-turn`/inline `--note` (`<= 300` chars with ellipsis plus 1-line `stderr` truncation warning), and add localized `relay-opening-bundle*`, staging-fallback, `cli-relay-no-bundle`, and `cli-relay-clean` keys across `crates/sessiontower-core/locales/{en,ko,ja,zh,es}.ftl` (runs after `T012` to serialize `locales/*.ftl`) per `contracts/cli.md` (FR-004, FR-006, FR-015, FR-016)
- [ ] T016 [US1] Wire default bundle staging, `HandoffRegistry` recording (with rollback on write failure and explicit `stderr` warning if partial) and 60s-grace sweep, aligned `--print` contract (zero bundle/registry/workspace/temp/Git edits; normal `cache_dir` refresh matches `v0.1.0`), `relay --no-bundle`, `relay --clean [--json]`, and `doctor [--json]` `handoff_bundles` (including `skipped_unverified` and `corrupt_backups`) across `crates/sessiontower/src/main.rs`, `crates/sessiontower/src/cmd/mod.rs`, `crates/sessiontower/src/cmd/relay.rs`, and `crates/sessiontower/src/cmd/doctor.rs` without running any sweep before the 50 ms first TUI frame (runs after `T011`, `T012`, `T014`, and `T015`) (FR-001..FR-008, FR-017, FR-018)

**Checkpoint**: User Story 1 (MVP) is independently functional; Q1-Q6 and migrated `cli_relay.rs` pass independently at US1.

---

## Phase 4: User Story 2 - Steer a handoff with optional instruction, turn slice, and folder override (Priority: P2)

**Goal**: Add optional pre-relay controls (`n` steering note, `s` turn-slice cycle including conversational `From Preview top`, `d` target folder toggle) inside the unified `Tab` Relay Picker modal and `--screen-reader` flow while preserving the 2-keypress `Tab -> 1..3` default and taking zero keys from the main Search list.

**Independent Test**: Open the Relay Picker (`Tab`), enter a steering note via `n`, cycle slice presets via `s` (including `From Preview top`), toggle folder via `d`, launch with `1`, and confirm target launches in the toggled folder with the steering note and selected turns in `BRIEF.md`; confirm untouched `Tab -> 1` remains 2 keypresses and full Picker frames stay `<= 5 ms` (`quickstart.md` Q7-Q8).

### Tests for User Story 2

> **NOTE: Write these tests FIRST and verify they FAIL before implementation.**

- [ ] T017 [P] [US2] Add Relay Picker pill, exhaustive layout (`Compact < 80x24`, `Modal >= 92x27`, `Standard` incl. `92x24` and `90x30`), and CJK border-clearing probes across 5 locales in `crates/sessiontower/src/tui/probe.rs` and PTY tests for 2-key `Tab -> 1` default, `n` inline note editing, `s` slice cycling, `d` folder toggle, and pill clicks in `crates/sessiontower/tests/tui_pty.rs` per `contracts/keys.md` (FR-008..FR-010, SC-003)
- [ ] T018 [P] [US2] Add `--screen-reader` plain prompt tests for immediate `1..3` relay and `n`/`s`/`d` option prompts in `crates/sessiontower/tests/plain.rs` per `contracts/keys.md` (FR-016)

### Implementation for User Story 2

- [ ] T019 [US2] Implement conversational-only `Preview::top_turns_from_end()` (mapping `Role::Tool` to owning conversational turn, handling `scroll_to_top()` sentinel `usize::MAX / 2`, returning `None` on 0-turn or tool-only views, storing `(content_key, anchor_turn_at, anchor_turn_role, anchor_prefix_hash, conv_turns_from_end)` with unique `count == 1` re-anchor match or warning + `Smart` fallback on `0` / `>= 2` matches) in `crates/sessiontower/src/tui/preview.rs` (FR-009, `research.md` R4)
- [ ] T020 [US2] Extend `Picker` (`Mode::Relay` only; `Mode::New` unchanged) with `n`/`s`/`d` controls, `4,096`-char raw draft note editor (refusing typing past `4,096` chars and rejecting oversized pastes atomically without pre-cutting), clickable pills, exhaustive layout grid (`Compact`, `Modal`, `Standard`), CJK border clearing, full `Picker::render` timing into `frame_max_ms`, and live `Ctrl+L` refresh in `crates/sessiontower/src/tui/picker.rs`, adding localized pill and prompt keys across `crates/sessiontower-core/locales/{en,ko,ja,zh,es}.ftl` per `contracts/keys.md` (FR-008..FR-010, FR-015, FR-016, SC-007)
- [ ] T021 [US2] Thread `Preview` anchor snapshot and `HandoffOptions` through `Outcome::Relay` in `crates/sessiontower/src/tui/app.rs`, `crates/sessiontower/src/tui/mod.rs`, and `crates/sessiontower/src/cmd/relay.rs`, add matching `n`/`s`/`d` prompts in `crates/sessiontower/src/plain/mod.rs`, and extend `crates/sessiontower/src/tui/bench.rs` and `xtask/src/budget.rs` to measure `n`/`s`/`d` full Picker frames `<= 5 ms` (FR-009, FR-010, FR-016, FR-018, SC-007)

**Checkpoint**: User Stories 1 and 2 work independently and together (`quickstart.md` Q7-Q8).

---

## Phase 5: User Story 3 - Copy or export a standalone handoff document for Web AI, IDEs, and SSH (Priority: P2)

**Goal**: Provide single-action clipboard copy (`c` / `[c Copy]`, capped at `clipboard_max_chars` with proportional section budgets, OS clipboard plus bounded OSC 52 and file fallback) and non-overwriting standalone Markdown file export (`e` / `[e Export]`, full selected slice) with zero new crates and non-terminating modal actions.

**Independent Test**: Copy a long session with injected secrets and verify the clipboard holds `# sessiontower handoff export v1` with `[secret masked]` within the configured cap and an explicit omission banner; export to file twice and verify two distinct non-overwriting `safe_id_slug` `.md` files; verify `SSH_TTY` OSC 52 cap/passthrough, zero-escape plain mode, and `< 250 ms` median-of-5 release file export latency (read/parse through sibling-temp + link/rename write) on `~8 MiB` synthetic transcript (`quickstart.md` Q9.1, Q9.2, Q10.1, Q11 core/TUI; CLI Q9.3/Q10.2-Q10.4/Q11 CLI live in US4).

### Tests for User Story 3

> **NOTE: Write these tests FIRST and verify they FAIL before implementation.**

- [ ] T022 [P] [US3] Write failing `HandoffExport` tests (proportional budget at `cap = 4,000` and `32,000`, `Turn #<U1>` `## Opening goal` reinstatement on `Full` slice clipped by cap, sibling-temp + link/rename non-clobbering `safe_id_slug` naming, `export_exists` / `unsafe_write_target` incl. disabled agents and `cache_dir`, export masking, and release-mode `< 250 ms` median-of-5 latency on `~8 MiB` synthetic transcript measured from read/parse through file write completion) in `crates/sessiontower-core/tests/handoff_export.rs` (FR-011, FR-012, FR-014, FR-015, SC-004, SC-006)
- [ ] T023 [US3] Write failing clipboard tests (`ClipboardBackend` trait unit tests covering remote-first SSH skip on **all OSes**, Win32 privacy-format failure abort before `SetClipboardData(CF_UNICODETEXT, ...)`, UTF-16, CRLF, NUL, RAII, `pbcopy`, `wl-copy`/`xclip`/`xsel`, OSC 52 `74,994`-byte cap, `$TMUX` double-ESC including trailing ST, and `--json`/plain zero-OSC invariant) in `crates/sessiontower/src/clipboard.rs` plus PTY `SSH_TTY` OSC 52 and `c`/`e` tests in `crates/sessiontower/tests/tui_pty.rs` and zero-escape plain tests in `crates/sessiontower/tests/plain.rs` (run after `T017`/`T018` to avoid shared test-file conflicts) per `contracts/keys.md` (FR-011, FR-013, FR-014, FR-016)

### Implementation for User Story 3

- [ ] T024 [US3] Implement `HandoffExport` builder (runs after `T014` and `T022` to serialize `handoff.rs`; reusing the proportional budget helper from `T013`, `Turn #<U1>` reinstatement, `safe_id_slug` default filename, non-clobbering sibling-temp + link/rename file writes refusing `.git/` and `Config::protected_paths()` incl. disabled agents and `cache_dir`) in `crates/sessiontower-core/src/handoff.rs` per `contracts/bundle.md` (citing `data-model.md` `HandoffExport.target`, `data-model.md` `HandoffExport.text`, `data-model.md` `HandoffExport.chars`, `data-model.md` `HandoffExport.omitted_older_turns`, `data-model.md` `HandoffExport.masked_secrets`) (FR-011, FR-012, FR-014, FR-015)
- [ ] T025 [US3] Implement zero-new-crate `clipboard.rs` (`ClipboardBackend` trait; remote-first `SSH_TTY`/`SSH_CONNECTION` skip on **all OSes**; Win32 5 features plus `HWND_MESSAGE`, 3 `DWORD(0)` privacy formats aborting before `SetClipboardData(CF_UNICODETEXT, ...)` on failure, 5x/10 ms retry, CRLF/NUL/RAII; macOS `pbcopy`; Linux `wl-copy`/`xclip`/`xsel`; OSC 52 `74,994`-byte cap plus `$TMUX` double-ESC; zero OSC on `--json`/plain; `delivery`: `confirmed`/`best_effort`/`saved_file`; `file_fallback`) in `crates/sessiontower/src/clipboard.rs` (FR-011, FR-013, FR-016, `research.md` R6)
- [ ] T026 [US3] Wire non-terminating `Picked::Copy` and `Picked::Export` (keeping modal open, off-loop/non-blocking I/O) and `confirmed`/`best_effort`/`saved_file` status notices (timed with longest localized string across 5 locales `<= 5 ms` in `tui/bench.rs` and `xtask/src/budget.rs`) in `crates/sessiontower/src/tui/picker.rs`, `crates/sessiontower/src/tui/app.rs`, `crates/sessiontower/src/tui/bench.rs`, `xtask/src/budget.rs`, and `crates/sessiontower/src/plain/mod.rs`, adding localized status keys across `crates/sessiontower-core/locales/{en,ko,ja,zh,es}.ftl` per `contracts/keys.md` (FR-011..FR-014, FR-016, SC-004, SC-007)

**Checkpoint**: User Stories 1, 2, and 3 core/TUI/plain flows work independently (`quickstart.md` Q9.1, Q9.2, Q10.1, Q11 core/TUI).

---

## Phase 6: User Story 4 - Script and skill parity via unified `relay` CLI and `--json` (Priority: P3)

**Goal**: Complete the unified `sessiontower relay` CLI (`--to`, `--copy`, `--output [PATH]`, `--note`, `--last`/`--from-turn`/`--full`, `--cwd`, `--no-bundle`, `--print`, `--clean`, `--json`) with full flag-combination validation and additive JSON schema v1 payloads, including headless exit `12` dual-stream output on `--copy --json`.

**Independent Test**: Run `sessiontower relay` across the full `clap` truth table against fixture sessions; verify exit `2` rules, `export_exists` / `unsafe_write_target` exit `1`, headless `SSH_CONNECTION` `--copy --json` exit `12` dual-stream contract on any OS, aligned `--print` contract (normal `cache_dir` refresh allowed; zero bundle/registry/workspace/temp/Git writes), and `v0.1.0` compatibility (`quickstart.md` Q6, Q9.3, Q10.2-Q10.4, Q11 CLI, Q12).

### Tests for User Story 4

> **NOTE: Write these tests FIRST and verify they FAIL before implementation.**

- [ ] T027 [US4] Write failing unified CLI contract tests in `crates/sessiontower/tests/cli_relay.rs` covering the full flag truth table (`--output`, `--output --json`, `--output result.md`, `--output=result.md <ref>`, `--output <ref>` exit `2`, `--to codex --json` exit `2`, `--copy --print` exit `2`, `--last 0` exit `2`, `--no-bundle --last 5 --note`), `export_exists` / `unsafe_write_target` (incl. disabled agents and `cache_dir`) exit `1`, aligned `--print` contract, and headless `SSH_CONNECTION` `--copy --json` exit `12` dual-stream contract (stdout `mode: "copy"` JSON plus stderr `{"error":{"code":"clipboard_unavailable",...}}`) per `contracts/cli.md` (FR-009, FR-013, FR-014, FR-017)

### Implementation for User Story 4

- [ ] T028 [US4] Complete `Command::Relay` CLI flags in `crates/sessiontower/src/main.rs` (`output: Option<Option<PathBuf>>` with `num_args = 0..=1`, no `allow_hyphen_values`, no `require_equals`) and add `cli-relay-copy`, `cli-relay-output`, `cli-relay-note`, `cli-relay-last`, `cli-relay-from-turn`, `cli-relay-full`, `cli-relay-cwd`, and `cli-relay-json` help keys across `crates/sessiontower-core/locales/{en,ko,ja,zh,es}.ftl` so `crates/sessiontower/src/help.rs` tests pass (runs after `T026` and `T027` to serialize `locales/*.ftl`) per `contracts/cli.md` (FR-009, FR-016, FR-017)
- [ ] T029 [US4] Complete unified `relay` `--copy`, `--output`, `--note`, `--last`/`--from-turn`/`--full`, and `--cwd` handlers and additive JSON schema v1 payloads (`relay_plan`, `copy` with `method`/`delivery`/`fallback_path` and exit `12` dual stream, `export`) in `crates/sessiontower/src/cmd/relay.rs` and `crates/sessiontower/src/cmd/mod.rs` (runs after `T021` and `T028` to serialize `cmd/relay.rs`) per `contracts/cli.md` (FR-009, FR-011..FR-014, FR-017)

**Checkpoint**: All four user stories are complete and independently testable via both TUI and CLI (`quickstart.md` Q9.3, Q10.2-Q10.4, Q11 CLI, Q12).

---

## Phase 7: Polish & Cross-Cutting Concerns

**Purpose**: Companion skill note, multilingual documentation, closure builds, locale completeness, performance budget gates, release export latency benchmark, automated quickstart scenarios, and manual 3-agent sandbox verification.

- [ ] T030 [P] Add optional additive `relay --copy` / `--output` note to `crates/sessiontower/skills/sessiontower/SKILL.md` keeping `crates/sessiontower/tests/cli_skill.rs` green (zero forbidden store-path substrings) (FR-017, `contracts/cli.md`)
- [ ] T031 [P] Update `README.md`, `docs/README.ko.md`, `docs/README.ja.md`, `docs/README.zh-CN.md`, and `docs/README.es.md` with two-tier workspace bundles, `Tab` Relay Picker controls (`n`, `s`, `d`, `c`, `e`), and unified `sessiontower relay` CLI usage (FR-016, FR-017)
- [ ] T032 Run full CI (`cargo fmt --all --check`, `cargo clippy --workspace --all-targets -- -D warnings`, `cargo test --workspace --locked`), `build.rs` closure-exclusion and fingerprint-invariance verification (`SESSIONTOWER_CORE_CLOSURE=parser` and `SESSIONTOWER_CORE_CLOSURE=brief` exclude `handoff`, and a `handoff.rs`-only edit leaves both fingerprints unchanged; note the honest one-time `v0.1.0 -> v0.2.0` cache rebuild caused by `lib.rs` and `config.rs`), `cargo xtask ftl-check`, `cargo xtask budget` (including `n`/`s`/`d` and post-`c`/`e` full Picker frames `<= 5 ms`), release-mode `< 250 ms` (`~8 MiB`) file export latency benchmark (read/parse through file write completion), automated `specs/002-relay-handoff/quickstart.md` scenarios, and manual 3-agent sandbox Q2 matrix (Claude Code, Codex CLI, Antigravity CLI) (FR-016, FR-018, SC-001..SC-007)

---

## Dependencies & Execution Order

### Phase Dependencies

- **Setup (Phase 1)**: No dependencies; start immediately (`T001`..`T003`).
- **Foundational (Phase 2)**: Depends on Setup completion; blocks all user story phases (`T004`..`T008`).
- **User Story 1 (Phase 3, P1 MVP)**: Depends on Foundational (`T009`..`T016`). Q1-Q6 and migrated `cli_relay.rs` pass independently here.
- **User Story 2 (Phase 4, P2)**: Depends on Foundational and US1 wiring (`T016`) because `Outcome::Relay` threads `HandoffOptions` into `cmd/relay.rs` (`T017`..`T021`).
- **User Story 3 (Phase 5, P2)**: `T022` starts after Foundational; `T023` runs after `T017` and `T018` (avoiding shared `tui_pty.rs` and `plain.rs` edits); `T024` explicitly depends on `T014` and `T022` (serializing `handoff.rs`); `T025` depends on `T023`; `T026` integrates with US2's `picker.rs`, `tui/bench.rs`, and `plain/mod.rs` (`T020`, `T021`).
- **User Story 4 (Phase 6, P3)**: Depends on US1 (`T014`..`T016`), US2 (`T021`), and US3 (`T024`..`T026`): `T028` runs after `T026` and `T027` (serializing `locales/*.ftl`); `T029` runs after `T021` and `T028` (serializing `cmd/relay.rs`).
- **Polish (Phase 7)**: Depends on completion of US1-US4 (`T030`..`T032`).

### Within Each User Story

- Tests marked `[P]` come first and must fail before implementation.
- Core library types and builders (`sessiontower-core`) precede command/TUI integration (`sessiontower`).
- All new Fluent keys are added across all 5 locales (`en`, `ko`, `ja`, `zh`, `es`) in the task that introduces the key so `cargo xtask ftl-check` stays green continuously.

### Parallel Opportunities

- **Setup**: `T001`, `T002`, and `T003` run in parallel (disjoint files).
- **Foundational**: `T004` and `T006` run in parallel (disjoint files); `T005` follows `T004`; `T007` follows `T005` and `T006` (`Config::protected_paths()` interface), then `T008` follows `T007`.
- **US1**: `T009`, `T010`, and `T011` run in parallel (disjoint test files). After tests fail, `T012` (`transcript.rs`, `main.rs`, `cmd/show.rs`, `locales/*.ftl`) and `T013` -> `T014` (`handoff.rs`) run in parallel; `T015` follows `T012` (serializing `locales/*.ftl`), and `T016` follows `T011`, `T014`, and `T015`.
- **US2**: `T017` and `T018` run in parallel before `T019` -> `T020` -> `T021`.
- **US3**: `T022` runs after Foundational; `T023` runs after `T017`/`T018` (disjoint from `T022`, no conflict with US2); after `T014` and `T022`, `T024` (`handoff.rs`) and `T025` (`clipboard.rs`, after `T023`) touch separate files before converging in `T026`.
- **US4**: `T027` runs first; `T028` follows `T026` and `T027`; `T029` follows `T021` and `T028`.
- **Polish**: `T030` and `T031` run in parallel before `T032`.

---

## Parallel Example: User Story 1

```text
# Write failing tests together first (disjoint files):
T009: "Bundle, Git exclude, permissions, temp fallback, pre-truncation masking, 220-turn fixture tests in crates/sessiontower-core/tests/handoff.rs"
T010: "opening_message_bundle and 3-B slicing tests in crates/sessiontower-core/tests/{relay,transcript}.rs"
T011: "CLI migration, --print zero-write, --clean, doctor tests in crates/sessiontower/tests/{cli_relay,cli_doctor}.rs"

# Core implementation:
T012: "3-B Last/FromTurn slicing in transcript.rs, Command::Show, and cli-show-from-turn locales"
T013 -> T014: "Brief/transcript builder, Git exclude, HandoffBundle/Meta in crates/sessiontower-core/src/handoff.rs"
T015 (after T012): "opening_message_bundle and 3-B inline notes in crates/sessiontower-core/src/relay.rs and locales/*.ftl"
T016 after T011, T012, T014, T015: "Wire staging, registry sweep, --print, --no-bundle, --clean, doctor"
```

## Parallel Example: User Story 3

```text
# Tests first (disjoint files; T023 follows T017/T018):
T022: "HandoffExport proportional cap, Turn #<U1> reinstatement, sibling-temp non-clobber, ~8 MiB latency tests in crates/sessiontower-core/tests/handoff_export.rs"
T023 (after T017, T018): "ClipboardBackend unit tests in crates/sessiontower/src/clipboard.rs plus PTY/plain tests in tests/{tui_pty,plain}.rs"

# Separate implementation modules (T024 after T014 and T022; T025 after T023):
T024: "HandoffExport builder in crates/sessiontower-core/src/handoff.rs"
T025: "Cross-platform clipboard writer in crates/sessiontower/src/clipboard.rs"
T026 after T021, T024, T025: "Wire non-terminating Copy/Export in picker, app, plain, locales"
```

---

## Implementation Strategy

### MVP First (User Story 1 Only)

1. Complete Phase 1: Setup (`T001`..`T003`).
2. Complete Phase 2: Foundational (`T004`..`T008`).
3. Complete Phase 3: User Story 1 (`T009`..`T016`).
4. **STOP and VALIDATE**: Run `quickstart.md` Q1-Q6 and migrated `cli_relay.rs`; confirm clean `git status`, single-read `BRIEF.md`, owner-only permissions, fallback behavior, and verified cleanup sweep.

### Incremental Delivery

1. Setup + Foundational -> shared config, types, guards, and locked non-recursive registry ready.
2. Add US1 -> sandbox-friendly two-tier handoff bundle (MVP).
3. Add US2 -> optional `n`/`s`/`d` controls inside `Tab` Relay Picker and `--screen-reader`.
4. Add US3 -> `c`/`e` non-terminating clipboard copy and non-overwriting Markdown export.
5. Add US4 -> unified `sessiontower relay` CLI and additive `--json` parity.
6. Polish -> skill note, 5-language READMEs, closure builds, `ftl-check`, `budget`, release export latency, automated quickstart scenarios, and manual 3-agent sandbox Q2 matrix.

---

## Notes

- `[P]` tasks touch strictly disjoint files with no dependency on incomplete tasks.
- Every task includes exact file paths, `FR-###` traceability, and explicit `data-model.md` citations for all 58 constrained fields/types inside implementing tasks (55 `Entity.field` + 3 standalone types).
- Zero new external crate packages/versions is a **design constraint** for this feature (local `sessiontower-core` dependency edges in `Cargo.lock` are updated in `T002` for existing `sha2 0.10.9` and `windows-sys 0.61.2`).
- Production code and contracts contain no test-only clipboard environment overrides.
- Source agent stores and tracked `.gitignore` files are strictly never modified (Constitution Principle II).
- Upgrading from `v0.1.0` to `v0.2.0` triggers one honest cache rebuild because `lib.rs` and `config.rs` participate in `build.rs` fingerprints; subsequent edits isolated to `handoff.rs` preserve warm caches.
- Commit logically after each completed phase or verified user story increment.
