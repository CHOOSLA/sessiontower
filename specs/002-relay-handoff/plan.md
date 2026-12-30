# Implementation Plan: Rich Session Handoff

**Branch**: `002-relay-handoff` (local `main`; Spec Kit git extension not installed) | **Date**: 2026-12-30 | **Spec**: [spec.md](spec.md)

**Input**: Feature specification from `/specs/002-relay-handoff/spec.md` (handoff from `.specify/assessments/relay-handoff-v2/decision.md`, Verdict: `go`; Constitution `v1.1.0`)

## Summary

Upgrade `sessiontower`'s relay/handoff workflow for the three verified local agents (Claude Code,
Codex CLI, Antigravity CLI) while adding zero new external crate packages or versions (local
`sessiontower-core` dependency edges in `Cargo.lock` are updated in `T002` for existing
`sha2 0.10.9` and `windows-sys 0.61.2` so `--locked` CI passes; a self-imposed design
constraint, not a Constitution Principle I requirement) and keeping source agent stores strictly
read-only. By default, `relay` stages a secret-masked two-tier handoff bundle (`BRIEF.md` <=
24,000 chars with proportional section caps and `<= 650`-char metadata reduction ladder +
`TRANSCRIPT.md` full numbered history + `bundle.json`) inside
`<target_cwd>/.sessiontower/handoff/<bundle_id>/` with creation-time owner-only permissions
(`0700`/`0600` on Unix; Windows creation-time `SECURITY_ATTRIBUTES` `D:P` ACL via
`CreateDirectoryW`/`CreateFileW` on app-owned handoff dirs and files in **both** `Workspace`
and `UserTemp` — never altering `%TEMP%`'s own root ACL — falling back to
`paths.state/handoff-temp` with `D:P` and then `CommandFallback`), separated protected roots
(`Config::protected_paths()` covering enabled and disabled `AgentId::ALL` stores/skill dirs
plus `paths.cache`) checked against every candidate write target (including `state_dir`),
idempotent unanchored local Git exclusion (`info/exclude` with 4-case ownership verification
and `.gitignore` `!` negation scan, falling back to `UserTemp` if unsafe or uncertain), and
lock-serialized, `meta_sha256` -> `brief_sha256`/`transcript_sha256` + OS object-identity
verified non-recursive cleanup via `state_dir/handoff-registry.json` and
`state_dir/handoff-registry.lock` (mandatory `.corrupt-<timestamp>.json` backup +
salvage/root scan on corruption, transient-vs-corrupt separation, rollback to `CommandFallback`
on post-staging write failure, `bundle.json` retained on partial unlink failure, 60-second
launch grace window on automatic sweeps without child-PID tracking, immediate removal on
`relay --clean`). Bundle-less mode (`--no-bundle` / `CommandFallback`) preserves turn slicing
(with shared `format_cli_ref` across `load_command` and every pagination footer) and inline
masked notes (`<= 300` chars) via `show <ref> --transcript [--last <N> | --from-turn <N>]`. The `Tab` Relay Picker becomes the single unified TUI hub (preserving
`Tab -> 1..3` at 2 keypresses while adding optional `n`/`s`/`d`/`c`/`e` controls and clickable
pills), matched 1:1 by the unified `sessiontower relay` CLI (`--to` / `--copy` / `--output [PATH]`
/ `--clean`, plus `--note`, `--last` / `--from-turn` / `--full`, `--cwd`, `--no-bundle`,
`--print`, `--json`).

## Technical Context

**Language/Version**: Rust stable (MSRV 1.89, edition 2024)

**Primary Dependencies**: Zero new external crate packages or versions added (self-imposed
design constraint, not a Constitution Principle I requirement; local `sessiontower-core`
dependency edges in `Cargo.lock` are updated in `T002` so `--locked` CI passes). Reuses
existing workspace dependencies (`serde`, `serde_json`, `regex`, `unicode-segmentation`,
`fluent-bundle`, `clap`, `crossterm`, `ratatui`, `tempfile`, `insta`, `assert_cmd`,
`portable-pty`, `vt100`). On Windows, enables:
- in `crates/sessiontower-core/Cargo.toml`: `sha2.workspace = true` (already in `Cargo.lock`)
  plus **5** `windows-sys = "0.61"` features (`Win32_Foundation`, `Win32_Security`,
  `Win32_Security_Authorization`, `Win32_Storage_FileSystem`, `Win32_System_Threading`) for
  creation-time `SECURITY_ATTRIBUTES` `D:P` NTFS DACLs, `GetFileInformationByHandle` +
  `SetFileInformationByHandle(FileDispositionInfo)` handle-anchored deletion, and SHA-256
  verification;
- in `crates/sessiontower/Cargo.toml`: 5 `windows-sys = "0.61"` features (`Win32_Foundation`,
  `Win32_System_DataExchange`, `Win32_System_Memory`, `Win32_System_Ole`, and
  `Win32_UI_WindowsAndMessaging`) for Win32 clipboard I/O.

**Storage**:
- `<target_cwd>/.sessiontower/handoff/<bundle_id>/{BRIEF.md,TRANSCRIPT.md,bundle.json}`
  (creation-time Unix `0700`/`0600`; Windows protected non-inheriting owner-only `D:P` DACL;
  strict `bundle_id` regex and `Config::protected_paths()` guard rejecting enabled/disabled
  `AgentId::ALL` stores/skill dirs, `paths.cache`, and symlink/reparse targets).
- `UserTemp` fallback: Unix `<os_temp>/sessiontower-handoff-<euid>/<bundle_id>/...` (numeric
  `libc::geteuid()`, verified `uid == geteuid()` and `mode & 0o077 == 0`); Windows
  user-profile-checked `<user_temp>/sessiontower-handoff/<bundle_id>/...` with creation-time
  `D:P` ACL (never altering `%TEMP%` root) or `paths.state/handoff-temp/<bundle_id>/...`
  with `D:P` ACL (rejecting reparse points). Missing or absent `session.cwd` in `Session` mode
  sets `launch_cwd = $HOME` (`resume-home` notice) while staging uses `UserTemp` (never
  `$HOME/.sessiontower/`).
- `<git_dir>/info/exclude` (or `commondir/info/exclude`): single idempotent unanchored
  `.sessiontower/` line (worktree `<gitdir>/gitdir` canonical back-link verified; never
  root-anchored `/.sessiontower/`, never tracked `.gitignore`; falls back to `UserTemp` with
  warning if unsafe or negated).
- `state_dir/handoff-registry.json`: `{ "version": 1, "bundles": [{ "bundle_dir", "root_dir", "created_at_ms", "meta_sha256" }] }`
  only (zero transcript text, titles, or steering notes; `meta_sha256` binds the registry entry
  to `bundle.json`, which binds `BRIEF.md`/`TRANSCRIPT.md` via `brief_sha256` and
  `transcript_sha256`). Transient I/O/lock errors preserve the registry untouched; parse/schema
  corruption writes a mandatory non-overwriting `.corrupt-<timestamp>.json` backup (preserving
  original if backup fails) before salvage and deterministic root scan, reporting
  `corrupt_backups` in `doctor`.
- `state_dir/handoff-registry.lock`: advisory lock file (`std::fs::File::lock()` /
  `try_lock()`) serializing all registry read-sweep-record-write cycles (zero payload data).
- Explicit/default export files: non-clobbering sibling-temp + link/rename writes (avoiding
  partial files) to user-chosen path or `sessiontower-handoff-<agent>-<safe_id_slug>[-N].md`
  (refusing `.git/`, `Config::protected_paths()`, symlink/reparse targets, and existing
  explicit paths with exit `1` `export_exists`).

**Testing**: `cargo test --workspace --locked` (unit tests in
`crates/sessiontower-core/tests/{config,relay,transcript,handoff,handoff_export}.rs`,
injectable `ClipboardBackend` trait unit tests in `crates/sessiontower/src/clipboard.rs`,
CLI contract tests in `crates/sessiontower/tests/{cli_doctor,cli_relay}.rs` including non-TTY
`SSH_CONNECTION` exit `12` dual-stream fallback, plain-mode tests in
`crates/sessiontower/tests/plain.rs`, PTY E2E tests in `crates/sessiontower/tests/tui_pty.rs`
including interactive `SSH_TTY` and `$TMUX` OSC 52 capture, invariant probes in
`crates/sessiontower/src/tui/probe.rs`), `cargo xtask ftl-check`,
`SESSIONTOWER_CORE_CLOSURE={parser,brief}`, and `cargo xtask budget` (including full
`Picker::render` timing across `n`/`s`/`d` and post-`c`/`e` status transitions).

**Target Platform**: Windows x86_64, macOS aarch64/x86_64, Linux x86_64/aarch64 (musl static).

**Project Type**: CLI + TUI with reusable core library (`sessiontower-core` + `sessiontower`).

**Performance Goals**: Constitution IV budgets unchanged (first frame <= 50 ms, cached preview
<= 30 ms, animation frames and full `Picker::render` <= 5 ms on 1,000 warm sessions). Handoff
export completes in < 250 ms release-mode median-of-5 runs on an `~8 MiB` (`< 10 MiB`)
synthetic transcript. Registry sweep never runs before the first TUI frame. Upgrading from
`v0.1.0` to `v0.2.0` incurs one honest cache rebuild because `lib.rs` and `config.rs` are
hashed by `build.rs` into both `parser` and `brief` closures; subsequent `handoff.rs`-only
edits preserve warm caches.

**Constraints**: Zero network/LLM calls; source agent stores strictly read-only; tracked
`.gitignore` never modified; `BRIEF.md` <= 24,000 chars with proportional section caps shared
with clipboard export (`clipboard_max_chars`, default 32,000, valid 4,000..=200,000); OSC 52
raw UTF-8 byte cap <= 74,994 bytes (never emitted under `--json` or `--screen-reader`);
opening message <= 1,200 chars and Windows launch command <= 7,500 UTF-16 code units;
bundle-less mode preserves `--last`/`--from-turn` via `show <ref> --transcript` and inline
masked `--note <= 300` chars (ellipsis + 1-line stderr warning if truncated); Windows native
clipboard sets `ExcludeClipboardContentFromMonitorProcessing`, `CanIncludeInClipboardHistory`,
and `CanUploadToCloudClipboard` to `DWORD(0)`; delivery outcomes distinguish `confirmed`,
`best_effort`, and `saved_file` (headless `--copy --json` exits `12` with `mode: "copy"` JSON
on stdout and `clipboard_unavailable` error JSON on stderr); non-recursive verified deletion
only (never `remove_dir_all`); all 5 locales (`en`, `ko`, `ja`, `zh`, `es`) kept complete
within the phase introducing each key so `ftl-check` stays green continuously; `v0.1.0` CLI
flags and JSON schema v1 remain backward compatible.

**Scale/Scope**: 3 built-in agents (Claude Code, Codex CLI, Antigravity CLI); up to 20 retained
bundles per root and 24h TTL by default (60s auto-sweep grace window); 14 quickstart validation
scenarios (`Q1`-`Q14`).

## Constitution Check

*GATE: Must pass before Phase 0 research. Re-checked against Constitution `v1.1.0` after design.*

| Principle | Pre-Design | Post-Design | Evidence |
|-----------|------------|-------------|----------|
| I. One Binary, Any Terminal | PASS | PASS | Self-contained executable per platform with pure Rust Git-exclude resolution, inline Base64 + OSC 52, Win32 clipboard API (5 `windows-sys` features), and optional OS clipboard utilities. Zero new crates in `Cargo.lock` is a self-imposed design constraint, not a Principle I mandate. |
| II. Agent Data Is Read-Only | PASS | PASS | Source agent stores are never modified; `Config::protected_paths()` holds forbidden roots (enabled and disabled `AgentId::ALL` stores/skill dirs plus `paths.cache`) separate from candidate write targets (including `state_dir`), and `ensure_safe_write_target` protects bundles, `info/exclude`, exports, and registry/lock writes plus pre-delete checks. Git exclusion writes only local `info/exclude` after 4-case ownership verification and `.gitignore` negation scan (falling back to `UserTemp` whenever uncertain). Cleanup uses `meta_sha256` -> `brief_sha256`/`transcript_sha256` + OS object-identity-anchored non-recursive deletion (Windows handle-based `SetFileInformationByHandle`, Unix `(st_dev, st_ino)` + `O_NOFOLLOW`; `BRIEF.md`/`TRANSCRIPT.md` removed before `bundle.json`, retaining `bundle.json` and registry entry on partial failure), preserving modified/replaced/foreign entries as `skipped_unverified`. |
| III. Adapters Isolated & Fixture-Tested | PASS | PASS | No new unverified adapters added; `handoff.rs` and `3-B` `show --transcript` slicing reuse existing `adapter(id).visit_turns(...)` identically across Claude Code, Codex CLI, and Antigravity CLI, and shared `resolve_masked_title` runs outside adapter scan modules. |
| IV. Instant by Budget | PASS | PASS | Exact `build.rs` closures (`parser`, `brief`) exclude `handoff` (`window.rs` is outside both) so post-upgrade `handoff.rs`-only edits leave fingerprints and caches warm (verified in `T032`). Honest trade-off: `v0.1.0 -> v0.2.0` triggers a one-time cache rebuild because `lib.rs` and `config.rs` are hashed by `build.rs` into both closures. Bundle staging and registry sweep never run on list scan or before the first TUI frame; full `Picker::render` (cards, pill bar, note editor, post-`c`/`e` status line across 5 locales, border clearing) is timed against `<= 5 ms` via `tui/bench.rs` and `xtask/src/budget.rs`; release-mode file export stays `< 250 ms` median-of-5 on an `~8 MiB` (`< 10 MiB`) synthetic transcript. |
| V. Local Only (`v1.1.0`) | PASS | PASS | Compliant with Constitution `v1.1.0` Principle V amendment: zero network/LLM/background sync; persistent `cache_dir` remains strictly agent-store-only and refused by `Config::protected_paths()`; user-initiated local operations apply `mask::Masker` before every truncation (unified `resolve_masked_title` preserving custom 200-char titles, atomic TUI `> 4,096`-char typing/paste rejection, unclipped CLI `--note`) and cover (a) non-clobbering sibling-temp + link/rename local Markdown exports, (b) local OS clipboard writes (skipped whenever `SSH_TTY`/`SSH_CONNECTION` is set on **any OS**; Windows aborts before `SetClipboardData(CF_UNICODETEXT, ...)` if any `DWORD(0)` privacy format fails), (c) interactive TTY OSC 52 (`<= 74,994` raw UTF-8 bytes; never emitted under `--json` or `--screen-reader`), and (d) creation-time owner-only (`0700`/`0600` Unix, Windows `CreateDirectoryW`/`CreateFileW` `SECURITY_ATTRIBUTES` `D:P` ACL on app-owned handoff dirs/files in **both** `Workspace` and `UserTemp`, never altering `%TEMP%` root) auto-expiring masked bundles. `handoff-registry.json` stores only paths, roots, timestamps, and `meta_sha256` (mandatory `.corrupt-<timestamp>.json` backup + salvage/root scan on corruption; rollback on write failure); `handoff-registry.lock` stores zero payload data. Production binaries contain zero test clipboard env-var backdoors. |
| VI. One Core, Many Front-Ends | PASS | PASS | Bundle builder, conversational slicing (`3-B`), Git exclusion, locked registry, safe non-recursive cleanup, and Markdown export all live in `sessiontower-core::{handoff,transcript}`, shared identically by TUI, screen-reader mode, and unified `relay` / `show` CLI. |
| VII. No Borrowed Brands | PASS | PASS | No third-party logos, mascots, or icons introduced. |

## Project Structure

### Documentation (this feature)

```text
specs/002-relay-handoff/
├── plan.md
├── research.md
├── data-model.md
├── quickstart.md
├── contracts/
│   ├── cli.md
│   ├── keys.md
│   ├── config.md
│   └── bundle.md
└── checklists/
    └── requirements.md
```

### Source Code (repository root - new and modified files)

```text
crates/
├── sessiontower-core/
│   ├── Cargo.toml             # `sha2.workspace = true` + 5 Windows `windows-sys = "0.61"` features
│   │                          #      (Win32_Foundation, Win32_Security, Win32_Security_Authorization,
│   │                          #      Win32_Storage_FileSystem, Win32_System_Threading) for creation-time
│   │                          #      D:P ACLs, handle-anchored deletion, and SHA-256 verification
│   ├── src/
│   │   ├── lib.rs             # export `handoff` module (`#[cfg(not(outside_closure = "handoff"))]`)
│   │   ├── handoff.rs         # NEW: HandoffSlice, SteeringNote, FootprintEntry, HandoffBrief (<=24k,
│   │   │                      #      <=650 metadata ladder), shared proportional budget helper,
│   │   │                      #      ensure_safe_write_target vs Config::protected_paths(),
│   │   │                      #      HandoffBundle (0700/0600, Windows creation-time D:P ACL),
│   │   │                      #      Git info/exclude resolver (4-case ownership, negation scan),
│   │   │                      #      locked HandoffRegistry (meta_sha256, mandatory .corrupt backup,
│   │   │                      #      salvage/root scan, handle-anchored/inode deletion, rollback),
│   │   │                      #      HandoffExport (clipboard cap / sibling-temp non-clobber export)
│   │   ├── launch.rs          # complete rendered Windows launch command `<= 7,500` UTF-16 check
│   │   │                      #      across use_shell=true, render_args, .cmd/.bat, custom start templates
│   │   ├── transcript.rs      # 3-B optional conversational slice support (`--last` / `--from-turn`)
│   │   │                      #      + shared `format_cli_ref` in every footer + `resolve_masked_title`
│   │   ├── relay.rs           # `opening_message_bundle(...)`, `resolve_masked_title`, `format_cli_ref`,
│   │   │                      #      and 3-B CommandFallback slice flags & inline masked note (<=300 chars)
│   │   └── config.rs          # `Config.relay: RelayConfig` (replacing top-level extra_secret_patterns)
│   │                          #      + `Config::protected_paths()` (forbidden roots only; excludes state_dir)
│   ├── locales/
│   │   └── {en,ko,ja,zh,es}.ftl  # added incrementally in each phase that introduces the key
│   └── tests/
│       ├── config.rs          # [relay] defaults and out-of-range fallback warning tests
│       ├── relay.rs           # opening message v2, Windows UTF-16 budget, steering note masking, 5 locales
│       ├── transcript.rs      # 3-B sliced transcript paging tests (`--last`, `--from-turn`, clamp, mutual excl.)
│       ├── handoff.rs         # NEW: bundle cap, pre-truncation masking at every cut boundary,
│       │                      #      Turn #N numbering, monorepo/worktree/symlink `.git`/non-Git,
│       │                      #      common write-target guard, locked registry + 60s grace window +
│       │                      #      non-recursive verified deletion, 220-turn 6-page fixture
│       └── handoff_export.rs  # NEW: HandoffExport proportional caps, Opening goal reinstatement,
│                              #      sibling-temp non-clobber, export masking, < 250 ms median-of-5
│                              #      release latency test on ~8 MiB (< 10 MiB) synthetic transcript
└── sessiontower/
    ├── Cargo.toml             # 5 windows-sys = "0.61" features: Win32_Foundation,
    │                          #      Win32_System_DataExchange, Win32_System_Memory,
    │                          #      Win32_System_Ole, Win32_UI_WindowsAndMessaging
    ├── src/
    │   ├── main.rs            # extend `show --transcript` (`--last`, `--from-turn`) and unified `relay`
    │   │                      #      (`--to`, `--copy`, `--output` as `Option<Option<PathBuf>>`, `--note`,
    │   │                      #      `--last`, `--from-turn`, `--full`, `--cwd`, `--no-bundle`, `--print`,
    │   │                      #      `--clean`, `--json`)
    │   ├── clipboard.rs       # NEW: injectable `ClipboardBackend` trait, Win32 CF_UNICODETEXT
    │   │                      #      (HWND_MESSAGE fallback, 5x10ms retry, RAII guards, CRLF/NUL hygiene,
    │   │                      #      DWORD(0) history/cloud exclusion), pbcopy, wl-copy/xclip/xsel,
    │   │                      #      inline Base64 OSC 52 (74,994-byte cap, $TMUX double-ESC, never on
    │   │                      #      --json/--screen-reader), non-clobbering file fallback (exit 12)
    │   ├── cmd/
    │   │   ├── mod.rs         # dispatch extended Command::Show and Command::Relay variants
    │   │   ├── list.rs        # read ctx.config.relay.extra_secret_patterns
    │   │   ├── show.rs        # read ctx.config.relay.extra_secret_patterns + 3-B --last/--from-turn
    │   │   ├── relay.rs       # wire unified HandoffOptions, bundle staging, locked registry sweep,
    │   │   │                  #      copy/export/clean handlers, dual-stream exit 12, additive --json
    │   │   └── doctor.rs      # trigger grace-aware expiry sweep + additive `handoff_bundles` summary
    │   ├── plain/mod.rs       # screen-reader n/s/d/c/e prompts (zero OSC 52 / ANSI escapes)
    │   └── tui/
    │       ├── mod.rs         # thread HandoffOptions from Outcome::Relay to cmd::relay
    │       ├── app.rs         # snapshot preview top turn + content_key; dispatch Relay/Copy/Export
    │       ├── preview.rs     # expose `top_turns_from_end()` with anchor metadata (`content_key`, at, role, hash)
    │       ├── bench.rs       # extend benchmark frames for `n`/`s`/`d` and post-`c`/`e` status transitions
    │       ├── picker.rs      # unified Tab Relay Picker: n/s/d (US2) and c/e (US3) controls, 4,096-char
    │       │                  #      raw note draft buffer, clickable pills, exhaustive Compact/Standard/Modal
    │       │                  #      partition, non-terminating Picked::Copy/Export, full-frame timing,
    │       │                  #      CJK border clearing
    │       └── probe.rs       # verify Relay Picker modal invariants with pills across 5 locales/sizes
    ├── skills/sessiontower/
    │   └── SKILL.md           # optional note for `relay <ref> --copy` / `--output` (preserving cli_skill.rs)
    └── tests/
        ├── cli_doctor.rs      # additive `handoff_bundles` field assertions (incl. skipped_unverified)
        ├── cli_relay.rs       # --no-bundle --print migration, clap truth table, --copy non-TTY
        │                      #      SSH_CONNECTION exit 12 dual-stream test, --output non-clobber/exit 1,
        │                      #      --clean remaining_bundles==0, --note, --last/--from-turn/--full, --cwd
        ├── plain.rs           # screen-reader n/s/d/c/e prompts and zero-OSC-52 assertions
        └── tui_pty.rs         # PTY E2E coverage for Tab -> 1, Tab -> n/s/d/c/e -> 1, and interactive
                               #      SSH_TTY / $TMUX OSC 52 capture (incl. 74,994-byte cap fallback)
xtask/
└── src/
    ├── ftl.rs                 # enforce 500-char OPENING_MAX across relay-opening and relay-opening-*
    └── budget.rs              # extend budget check to time full Picker::render across n/s/d and post-c/e frames <= 5 ms
README.md                      # document bundles, Tab picker controls, and unified relay/show CLI
docs/README.{ko,ja,zh-CN,es}.md # keep localized READMEs aligned with README.md
```

**Structure Decision**: Keeps the established two-crate workspace cleanly separated. Putting
bundle, slicing, export, locked registry, non-recursive cleanup, and Git-exclude logic inside
`sessiontower-core::{handoff,transcript}` ensures 1:1 parity across TUI, screen-reader mode,
and CLI while keeping `handoff` excluded from the `parser` and `brief` fingerprint closures in
`build.rs`. Platform clipboard I/O lives in `crates/sessiontower/src/clipboard.rs`, matching
existing OS-integration placement (`tui/osc.rs`, `tui/memory.rs`).

## Delivery Phases (1:1 Input for `/speckit-tasks`)

All new Fluent keys are added across all 5 locales (`en`, `ko`, `ja`, `zh`, `es`) inside the
exact phase that introduces each key so `cargo xtask ftl-check` stays green continuously.

1. **Phase 1: Setup**: Export `handoff` module stub in `crates/sessiontower-core/src/lib.rs`
   (`#[cfg(not(outside_closure = "handoff"))]`) and create `crates/sessiontower-core/src/handoff.rs`
   stub (noting exact `build.rs` closures exclude `handoff`, and `window.rs` is outside both);
   add `sha2.workspace = true` + **5** Windows `windows-sys = "0.61"` features
   (`Win32_Foundation`, `Win32_Security`, `Win32_Security_Authorization`,
   `Win32_Storage_FileSystem`, `Win32_System_Threading`) in `crates/sessiontower-core/Cargo.toml`,
   enable all 5 Windows clipboard `windows-sys = "0.61"` features in
   `crates/sessiontower/Cargo.toml`, update only local `sessiontower-core` dependency edges in
   `Cargo.lock` (zero new external crate packages/versions), and create
   `crates/sessiontower/src/clipboard.rs` stub; update `xtask/src/ftl.rs` for `relay-opening`
   and `relay-opening-*` template length checks.
2. **Phase 2: Foundational**: Config tests -> `Config.relay: RelayConfig` (updating
   `cmd/{list,show,relay}.rs` callers from top-level `extra_secret_patterns`) +
   `Config::protected_paths()` (forbidden roots only: enabled/disabled `AgentId::ALL` +
   `paths.cache`, excluding `state_dir`) + 5-locale config range-warning keys; failing
   registry/write-guard/`meta_sha256`/object-identity/partial-delete/backup/rollback tests ->
   shared core types (`HandoffSlice`, `TargetFolderMode`, `SteeringNote`, `HandoffOptions`) +
   `safe_id_slug` + `ensure_safe_write_target` (after `T005` & `T006`) -> lock-serialized
   (`handoff-registry.lock`), `meta_sha256` -> `brief_sha256`/`transcript_sha256` + OS
   object-identity-anchored non-recursive `HandoffRegistry` + `HandoffRegistryEntry`
   (transient-vs-corrupt separation, mandatory `.corrupt-<timestamp>.json` backup +
   salvage/root scan, rollback on post-staging write failure, `BRIEF.md`/`TRANSCRIPT.md`
   removed before `bundle.json` keeping `bundle.json`/entry on partial failure, 60s grace
   window, `skipped_unverified`, `corrupt_backups`).
3. **Phase 3: US1 MVP**: Bundle/Git-exclude (4-case ownership, external `commondir`, submodule,
   broad `!*` `.gitignore` negation, `git rev-parse` parity)/permissions (Unix `0700`/`0600` +
   Windows creation-time `SECURITY_ATTRIBUTES` `D:P` on app-owned dirs/files in both
   `Workspace` and `UserTemp`, never altering `%TEMP%` root)/masking (shared
   `resolve_masked_title`, custom 200-char title preservation, `<= 650`-char metadata ladder,
   `Turn #<U1>`, `M02` tool fixtures)/220-turn tests + `opening_message_bundle`/`3-B` (2-page
   sliced footer + shared `format_cli_ref`)/Windows UTF-16 backend tests + `cli_relay.rs`
   `--no-bundle --print` migration and `clean`/`doctor` tests -> `3-B` `transcript.rs` /
   `cmd/show.rs` / `cmd/mod.rs` slicing (`format_cli_ref` + `--last`/`--from-turn` in every
   pagination footer) + update `cli-arg-last` + add `cli-show-from-turn` in 5 locales ->
   `handoff.rs` brief/transcript/bundle (incl. `brief_sha256`, `transcript_sha256`) + pure-Rust
   Git `info/exclude` resolver -> `relay.rs` / `launch.rs` (after `T012` to serialize
   `locales/*.ftl`) + 5-locale `relay-opening-bundle*`, staging-fallback, `cli-relay-no-bundle`,
   and `cli-relay-clean` keys -> `cmd/{relay,doctor}.rs` (`relay --clean`, `doctor --json`
   `handoff_bundles` incl. `corrupt_backups`, aligned `--print` contract) -> verify `Q1`-`Q6`
   and migrated `cli_relay.rs` pass independently.
4. **Phase 4: US2 (`n`/`s`/`d` controls)**: Picker and plain `n`/`s`/`d` tests -> `preview.rs`
   conversational `top_turns_from_end()` (mapping `LineKind::Tool`, handling `scroll_to_top()`
   sentinel, storing `(content_key, anchor_turn_at, anchor_turn_role, anchor_prefix_hash,
   conv_turns_from_end)` with unique `count == 1` re-anchor or warning + `Smart` fallback) ->
   `picker.rs` `n`/`s`/`d` controls, atomic `4,096`-char raw draft note editor (rejecting
   typing/pasting past `4,096` chars), clickable pills, exhaustive Compact/Modal/Standard
   partition, CJK border clearing, full `Picker::render` timing into `frame_max_ms`, live
   `Ctrl+L` refresh + 5-locale pill/prompt keys -> `app.rs`/`tui/mod.rs`/`cmd/relay.rs`/
   `plain/mod.rs` wiring + `tui/bench.rs` and `xtask/src/budget.rs` (`n`/`s`/`d` full Picker
   frames `<= 5 ms`).
5. **Phase 5: US3 (`c`/`e` export & clipboard)**: Export, `< 250 ms` `~8 MiB` release latency
   (read/parse through sibling-temp + link/rename write), `ClipboardBackend` unit, PTY
   `SSH_TTY`/`$TMUX` OSC 52, and plain zero-escape tests (`T023` sequenced after `T017`/`T018`
   to avoid shared test-file conflicts) -> `HandoffExport` (after `T014` & `T022` to serialize
   `handoff.rs`; reusing shared proportional budget helper, `## Opening goal` `Turn #<U1>`
   reinstatement, `safe_id_slug` filename, sibling-temp + link/rename export) -> `clipboard.rs`
   (remote-first SSH skip on **all OSes**; Win32 5 features + `HWND_MESSAGE` + 3 `DWORD(0)`
   privacy formats aborting before `SetClipboardData(CF_UNICODETEXT, ...)` on failure +
   5x/10 ms retry + CRLF/NUL/RAII, `pbcopy`, `wl-copy`/`xclip`/`xsel`, OSC 52 `74,994`-byte cap
   + `$TMUX` double-ESC, zero OSC on `--json`/plain, `confirmed`/`best_effort`/`saved_file`) ->
   `picker.rs`/`app.rs`/`plain/mod.rs` non-terminating `Picked::Copy` / `Picked::Export` +
   post-`c`/`e` `<= 5 ms` status frames + 5-locale status keys -> verify **core/TUI/plain**
   checkpoint (`Q9.1`, `Q9.2`, `Q10.1`, `Q11` core/TUI) independently.
6. **Phase 6: US4 (Unified CLI & JSON parity)**: Unified CLI flag truth table tests + headless
   `SSH_CONNECTION` exit `12` dual-stream tests + aligned `--print` contract -> `main.rs`
   (after `T026` & `T027` to serialize `locales/*.ftl`; `Option<Option<PathBuf>>` `--output`,
   `num_args = 0..=1`, no `allow_hyphen_values`, no `require_equals`) + 5-locale
   `cli-relay-{copy,output,note,last,from-turn,full,cwd,json}` help keys -> `cmd/{relay,mod}.rs`
   (after `T021` & `T028` to serialize `cmd/relay.rs`) `--copy`/`--output`/JSON schema v1
   payloads -> verify CLI checkpoint (`Q9.3`, `Q10.2`-`Q10.4`, `Q11` CLI, `Q12`) independently.
7. **Phase 7: Polish**: Optional `SKILL.md` note (keeping `tests/cli_skill.rs` green),
   `README.md` and `docs/README.{ko,ja,zh-CN,es}.md` updates, full CI gate
   (`cargo fmt --all --check`, `cargo clippy --workspace --all-targets -- -D warnings`,
   `cargo test --workspace --locked`), `SESSIONTOWER_CORE_CLOSURE={parser,brief}` plus
   fingerprint-invariance verification, `cargo xtask ftl-check`, `cargo xtask budget` (incl.
   post-`c`/`e` status frames), release `< 250 ms` (`~8 MiB`) export latency benchmark,
   automated `Q1`-`Q14` verification, and manual 3-agent sandbox matrix (Claude Code, Codex CLI,
   Antigravity CLI) in `Q2`.

## Complexity Tracking

No Constitution `v1.1.0` violations require justification. Zero new external crate packages
or versions are added (local `sessiontower-core` dependency edges in `Cargo.lock` are updated
only for existing `sha2 0.10.9` and `windows-sys 0.61.2`).
