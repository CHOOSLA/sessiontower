# Data Model: Rich Session Handoff (`002-relay-handoff`)

Core types live in `crates/sessiontower-core/src/handoff.rs` (zero terminal code, outside
`parser` and `brief` fingerprint closures per research R7). All user-facing text leaving for a
target agent, clipboard, or exported file passes through `mask::Masker` before writing.

## Entities and Validation Rules

### `HandoffSlice`
Selects which conversational turns (`Role::User | Role::Assistant`, numbered `1..=M`) populate
the primary section of `BRIEF.md` and exported Markdown documents. Track `requested_slice`
separately from the final rendered `included_turns` range after budget fitting (`Full` is
lossless in `TRANSCRIPT.md` and File export; `BRIEF.md` caps at `24,000` chars and Clipboard
export caps at `config.relay.clipboard_max_chars`).

| Variant | CLI Flag | TUI Preset Label | Behavior |
|---------|----------|------------------|----------|
| `Smart` (default) | *(default)* | `Smart brief` | Latest `config.relay.brief_turns` (default `8`) conversational turns; opening user prompt shown in `## Opening goal` unless the first `Role::User` turn (`Turn #<U1>`) remains present untruncated in the rendered turns after budget fitting |
| `Last(usize)` | `--last <N>` | `Last 5`, `Last 15`, `Last 30` | Latest `N` conversational turns (`N >= 1`; `0` rejected with exit 2) |
| `FromTurn(usize)` | `--from-turn <N>` | `From Preview top` | Conversational turns `N..=M` (1-based; `N == 0` rejected with exit 2; when `N > M` on a non-empty session, clamps to `M..=M` with exact header `slice: from_turn <N> (clamped to Turn #<M> of <M>)`; empty session yields 0 turns) |
| `Full` | `--full` | `Full` | All conversational turns `1..=M` (lossless in `TRANSCRIPT.md` and File export; subject to `24,000`-char cap in `BRIEF.md` and `clipboard_max_chars` in Clipboard export) |

Validation: `--last`, `--from-turn`, and `--full` are mutually exclusive in CLI parsing.

### `TargetFolderMode`
Determines the target agent's `launch_cwd` separately from bundle `StagingMode`.

| Variant | CLI Flag | `launch_cwd` Behavior | Bundle `StagingMode` Interaction |
|---------|----------|-----------------------|----------------------------------|
| `Session` (default) | `--cwd session` | Recorded `session.cwd` if it exists and is a directory; otherwise falls back to `$HOME` with localized `resume-home` notice | Uses `Workspace` only when `session.cwd` exists and is writable; when `session.cwd` is missing/absent and `launch_cwd` falls back to `$HOME`, staging uses `UserTemp` (never polluting `$HOME/.sessiontower/`) |
| `Current` | `--cwd here` | Current working directory where `sessiontower` was launched | Uses `Workspace` unless refused/read-only (falls back to `UserTemp`) |
| `Path(PathBuf)` | `--cwd <PATH>` | Explicit existing directory (missing path fails with exit 1 `folder_missing`) | Uses `Workspace` unless refused/read-only (falls back to `UserTemp`) |

### `SteeringNote`
Optional user instruction attached to the handoff.
- The TUI note editor caps raw input at `4,096` chars: typing past `4,096` is refused with a
  localized notice, and any paste exceeding `4,096` chars is rejected atomically (leaving the
  draft buffer unchanged rather than pre-cutting a potential secret token). CLI `--note` masks
  the full unclipped argument before cutting.
- Raw input is sanitized with `text::one_line` / control-char stripping (preserving spaces and
  Unicode) and secret-masked via `Masker` **before** cutting on a grapheme boundary.
- Inline opening message limit: `<= 300` chars (longer notes stay in `BRIEF.md` under
  `## Steering instruction` and the opening message points to the top of `BRIEF.md`).
- Hard length cap in `BRIEF.md` and exports: `1,000` chars (cut on grapheme boundary with `…`).
- In bundle-less `--no-bundle` / `CommandFallback` mode, notes longer than `300` chars are
  masked and cut cleanly at `300` chars with ellipsis (`…`), plus a 1-line `stderr` truncation
  warning.

### `FootprintEntry`
Deterministic summary entry extracted strictly from `Role::Tool` records (no LLM calls),
matching the `<tool>: <target>` line format emitted by `adapters/`.
- Fields: `{ kind: FootprintKind, label: String }` where `FootprintKind` classifies
  invocations strictly by an explicit allowlist of tool names requiring a non-empty `<target>`:
  - `Command`: case-insensitive `bash`, `shell`, `exec`, `exec_command`, `run_command`,
    `terminal`, `powershell`, `pwsh`, `cmd`.
  - `File`: case-insensitive `read`, `write`, `edit`, `patch`, `apply_patch`, `multi_edit`,
    `replace`, `view_file`, `grep`, `glob`, `ls`, `list_dir` (note: search tools such as
    `grep`/`glob`/`ls` record the invocation label, not guaranteed file-system paths).
  - `ask_question`, name-only tools, and unrecognized tool lines are skipped from
    `FootprintEntry` (preserved as secret-masked `<= 200`-char tool bullets in `TRANSCRIPT.md`).
- Deduplicated preserving most-recent order, secret-masked **before** cutting to `160` chars.
- Capped at `30` unique entries in `BRIEF.md` (with `omitted_footprint_count` when more exist).

### `HandoffOptions`
Shared input struct passed identically by TUI, plain/screen-reader mode, and CLI:
- `slice: HandoffSlice`
- `note: Option<String>` (unmasked user input; masked during build)
- `folder_mode: TargetFolderMode`
- `stage_bundle: bool` (defaults to `config.relay.stage_bundle && !no_bundle`)

### `HandoffBrief`
Tier-1 Markdown payload (`BRIEF.md`), guaranteed `text.chars().count() <= 24_000`.
- Fields:
  - `text: String`
  - `chars: usize`
  - `included_turns: RangeInclusive<usize>` (empty when session has 0 conversational turns;
    tracks the final rendered range distinct from `requested_slice`)
  - `omitted_older_turns: usize`
  - `truncated_turns: Vec<usize>` (`Turn #N` IDs trimmed due to budget)
  - `footprint_count: usize`
  - `omitted_footprint_count: usize`
  - `masked_secrets: u32` (total `[secret masked]` replacements emitted across `BRIEF.md`'s
    metadata, steering note, opening goal, footprint entries, and included turns, counted per
    replacement occurrence in the rendered output)
- **Shared proportional section budget algorithm** (one helper parameterized by `cap`:
  `24_000` for `BRIEF.md`, `config.relay.clipboard_max_chars` in `4_000..=200_000` for
  Clipboard export):
  1. Reserve metadata header (`# sessiontower handoff brief v1` or export header) + footer
     pointer + omission banners: `<= 650` chars. Title uses the shared `resolve_masked_title`
     provenance helper (when readable, recovering the unclipped first `Role::User` prompt
     only when `one_line(raw).chars().count() > 200` and `take(200).trim() == session.title`,
     preserving custom 200-char user titles; when unreadable, falling back to `<short-id>` if
     `session.title >= 190` chars). If metadata + banners + `## How to continue` exceed `650`
     chars, apply the deterministic reduction ladder after masking: `title` cut `80 -> 32`;
     `folder` `cut_middle` `96 -> 40 -> "-"`; `session` `cut_middle` `64`.
  2. Emit `## Steering instruction` (masked, cut after masking): `<= min(1_000, cap / 5)`.
  3. Emit `## Opening goal` (first `Role::User` message, `Turn #<U1>`, masked):
     `<= min(1_200, cap / 5)`. Emitted only when the session has at least one user turn AND
     `Turn #<U1>` is NOT already present untruncated in the final rendered turns.
  4. Emit `## Touched files and commands` (up to `30` unique `FootprintEntry` items):
     `<= min(3_200, cap / 4)`.
  5. Fill conversation turns from **newest to oldest** inside the remaining budget (`>= 750`
     chars even at `cap = 4_000`), then reverse back into chronological order:
     - Each selected turn tries to fit whole; if the single newest turn exceeds remaining
       budget, truncate its body cleanly on a line/grapheme boundary with
       `[truncated; read full text in TRANSCRIPT.md under Turn #N]` (or `[truncated]` in
       Clipboard export) and record `N` in `truncated_turns`.
     - If an older selected turn does not fit after reserving space for newer turns, stop adding
       older turns and increment `omitted_older_turns` (reported in the header as
       `omitted earlier turns: <count>` alongside `slice: ... (Turn #<start>..Turn #<end>)`,
       matching `contracts/bundle.md`).
     - If budget fitting drops or truncates `Turn #<U1>` on a session that has a user turn,
       **reinstate `## Opening goal`** (within `min(1_200, cap / 5)`) and re-fit older turns.
     - Hard final invariant: `text.chars().count() <= cap` (measuring headers, banners, and
       newlines).

### `HandoffBundle`
Staged directory created for a relay launch.
- `bundle_id: String` - `<YYYYMMDD-HHMMSS>-<agent>-<safe_id_slug>-<seq4>` (UTC), matching
  strict regex `^[0-9]{8}-[0-9]{6}-(claude|codex|agy)-[a-z0-9-]{1,8}-[0-9a-f]{4}$` (where
  `safe_id_slug` lowercases ASCII alphanumerics and `-` from the first 8 chars of session ID,
  falling back to `"session"` if empty).
- Exclusive directory creation: on Unix `DirBuilder::mode(0o700)` and
  `OpenOptions::create_new(true).mode(0o600)`; on Windows, verify the parent directory DACL
  allows only the current user, `SYSTEM`, `Administrators`, `CREATOR OWNER`, `S-1-15-*`
  AppContainer/capability SIDs, mapped `CodexSandbox*` accounts, or unmapped non-machine-domain
  synthetic capability SIDs, and inherit from that verified-private parent so Windows sandbox
  ACEs propagate into `BRIEF.md` (**never** modifying `%TEMP%`'s own root ACL). When falling
  back to `paths.state/handoff-temp` on a non-private parent or exporting an explicit file into
  a shared directory, apply creation-time `SECURITY_ATTRIBUTES` with a protected `D:P` DACL
  (current user, `SYSTEM`, `Administrators`, plus read/execute to `CodexSandboxUsers` if
  present). Disallowed/shared workspace roots fall back immediately (`Workspace` -> `UserTemp`
  -> `paths.state/handoff-temp` -> `CommandFallback`). Retry up to 8 `<seq4>` suffixes on
  `AlreadyExists`.
- Forbidden protected roots (`Config::protected_paths()`) contain all `AgentId::ALL`
  (enabled and disabled) stores and skill dirs plus `paths.cache` (`cache_dir`), separate from
  candidate write targets (workspace, temp handoff subdir, Git `info/exclude`, exports, and
  `state_dir` holding registry/lock files). `ensure_safe_write_target` rejects any candidate
  inside `Config::protected_paths()` or through symlink/reparse targets.
- If persisting the new bundle to `HandoffRegistry` fails after staging, roll back the new
  bundle via verified non-recursive unlink and fall back to `CommandFallback` (warning
  explicitly on `stderr` if rollback partially fails).
- `staging: StagingMode`:
  - `Workspace`: `<target_cwd>/.sessiontower/handoff/<bundle_id>/` (skipped when `session.cwd`
    is missing/absent and `launch_cwd` fell back to `$HOME`, or when Windows creation-time /
    pre-existing `D:P` verification fails).
  - `UserTemp`:
    - Unix: `<os_temp>/sessiontower-handoff-<euid>/<bundle_id>/` (numeric `libc::geteuid()`),
      verifying owner `uid == geteuid()` and `mode & 0o077 == 0`.
    - Windows: verifies `std::env::temp_dir()` is inside the current user's profile (`env.home`
      or `LOCALAPPDATA`) and creates/verifies `<user_temp>/sessiontower-handoff` with
      protected owner-only `D:P` DACL (never altering `%TEMP%` root); otherwise uses
      `paths.state.join("handoff-temp")` with creation-time `D:P` ACL, rejecting any
      `FILE_ATTRIBUTE_REPARSE_POINT`.
  - `CommandFallback`: no directory written; legacy `v0.1.0` command-based opening prompt
    (notes > 300 chars cut cleanly at 300 chars with ellipsis + 1-line `stderr` warning).
- `bundle_dir: Option<PathBuf>`
- `brief_path: Option<PathBuf>`
- `transcript_path: Option<PathBuf>`
- `git_exclude_updated: bool`
- `git_exclude_warning: Option<String>`
- `fallback_reason: Option<String>`
- `masked_secrets: u32` (total `[secret masked]` replacements across `TRANSCRIPT.md`, which
  contains the full masked session, plus any steering note in `BRIEF.md`; turns duplicated in
  both files are NOT double-counted)
- `created_at_ms: i64`

### `HandoffBundleMeta` (persisted `bundle.json`, schema v1)
Read limit during verification: `<= 64 KiB` regular file (non-symlink, non-reparse).
- `version: u32` (always `1`)
- `bundle_id: String` (matches `bundle_id` regex)
- `session_ref: String` (`<agent>:<id>`)
- `agent: String` (`claude` | `codex` | `agy`)
- `created_at_ms: i64`
- `staging: String` (`workspace` | `user_temp`)
- `slice: serde_json::Value` (canonical JSON object representing `requested_slice`):
  - `Smart`: `{ "kind": "smart", "turns": <brief_turns> }`
  - `Last(n)`: `{ "kind": "last", "turns": <n> }`
  - `FromTurn(n)`: `{ "kind": "from_turn", "from_turn": <n> }`
  - `Full`: `{ "kind": "full" }`
- `total_turns: usize`
- `brief_chars: usize`
- `omitted_older_turns: usize`
- `truncated_turns: Vec<usize>`
- `masked_secrets: u32` (same non-double-counted semantics as `HandoffBundle.masked_secrets`:
  `TRANSCRIPT.md` replacements plus any steering note in `BRIEF.md`; `TRANSCRIPT.md`'s own
  header counts `TRANSCRIPT.md` replacements only)
- `brief_sha256: String` (64 lowercase hex chars: SHA-256 of written `BRIEF.md` bytes)
- `transcript_sha256: String` (64 lowercase hex chars: SHA-256 of written `TRANSCRIPT.md` bytes)

### `HandoffRegistryEntry`
One tracked staged bundle inside `HandoffRegistry.bundles`:
- `bundle_dir: PathBuf` (absolute path to `<root_dir>/<bundle_id>`)
- `root_dir: PathBuf` (absolute path to `.sessiontower/handoff`, Unix
  `<os_temp>/sessiontower-handoff-<euid>`, or Windows `<user_temp>/sessiontower-handoff` /
  `paths.state/handoff-temp`)
- `created_at_ms: i64` (UTC epoch milliseconds)
- `meta_sha256: String` (64 lowercase hex chars: SHA-256 of written `bundle.json` bytes,
  binding the registry entry to `bundle.json` and transitively to `brief_sha256` and
  `transcript_sha256`)

### `HandoffRegistry` (persisted in `state_dir`)
File: `state_dir/handoff-registry.json` (written via `state::write_atomic`).
Lock file: `state_dir/handoff-registry.lock` (advisory locking via `std::fs::File::lock()` /
`try_lock()`).
- `version: u32` (always `1`)
- `bundles: Vec<HandoffRegistryEntry>`
- Schema v1:
  ```json
  {
    "version": 1,
    "bundles": [
      {
        "bundle_dir": "/path/to/repo/.sessiontower/handoff/20261230-041201-claude-1f3a9c2b-a7f1",
        "root_dir": "/path/to/repo/.sessiontower/handoff",
        "created_at_ms": 1798603921000,
        "meta_sha256": "<64 lowercase hex chars>"
      }
    ]
  }
  ```
- Contains zero transcript content, zero titles, and zero steering notes (Constitution v1.1.0 V).
- Transient I/O or lock errors leave the existing registry untouched (rolling back any new
  bundle to `CommandFallback`). Parse or schema corruption requires a **mandatory**
  non-overwriting backup (`handoff-registry.corrupt-<timestamp>.json`; preserve original
  untouched if backup fails), followed by verified salvage and deterministic root scan,
  reporting `corrupt_backups` in `doctor`.
- Grace window: live child processes are not PID-tracked; automatic sweeps (`relay`, `doctor`)
  skip bundles with `now_ms - created_at_ms < 60_000`. Manual `relay --clean` removes all
  verified tracked bundles immediately under the registry lock (explicit user action).
- Cleanup/doctor return structs include additive `skipped_unverified` and `corrupt_backups`
  counts.
- **Object-identity-anchored non-recursive verified deletion** (never calls `remove_dir_all`):
  1. Validate `bundle_id` against the strict regex, verify
     `entry.bundle_dir == entry.root_dir.join(&bundle_id)`, and re-check
     `ensure_safe_write_target` against current `Config::protected_paths()`.
  2. Check non-symlink / non-reparse (`FILE_ATTRIBUTE_REPARSE_POINT == 0`) on
     `.sessiontower`, `root_dir`, `bundle_dir`, and files (missing -> prune stale entry),
     capturing OS object identity (Unix `(st_dev, st_ino)` with `O_NOFOLLOW`; Windows open
     handles with `DELETE | GENERIC_READ | FILE_FLAG_OPEN_REPARSE_POINT` and
     `GetFileInformationByHandle` volume serial + file index).
  3. Verify workspace ancestry (`.sessiontower/handoff`) or private temp ancestry
     (`sessiontower-handoff-<euid>` on Unix; `<user_temp>/sessiontower-handoff` or
     `paths.state/handoff-temp` on Windows).
  4. Read `bundle.json` (`<= 64 KiB` regular file) verifying SHA-256 matches
     `entry.meta_sha256`, `version == 1`, `bundle_id`, `created_at_ms == entry.created_at_ms`,
     matching `staging` (`"workspace"` vs `"user_temp"`), and matching SHA-256 digests
     (`brief_sha256`, `transcript_sha256`) against on-disk `BRIEF.md` and `TRANSCRIPT.md`.
  5. Check `read_dir(&bundle_dir)` contains ONLY entries in
     `{"BRIEF.md", "TRANSCRIPT.md", "bundle.json"}` and re-check parent/bundle OS object
     identity plus `ensure_safe_write_target`; if ANY extra, unknown, user-modified, or
     replaced entry exists, abort deletion (`skipped_unverified`) and keep all files intact.
  6. Delete `BRIEF.md` and `TRANSCRIPT.md` first and `bundle.json` last (Windows:
     handle-based `SetFileInformationByHandle(FileDispositionInfo)`; Unix: `fs::remove_file`
     after identity re-check). If deleting `BRIEF.md` or `TRANSCRIPT.md` fails, stop and keep
     `bundle.json` plus the registry entry intact for retry. After all 3 succeed, remove
     `bundle_dir`, `root_dir`, and `.sessiontower` non-recursively.

### `HandoffExport`
Standalone single-file Markdown rendering for Clipboard copy or file save.
- `target: ExportTarget` (`Clipboard` | `File(PathBuf)`)
- `text: String` (header `# sessiontower handoff export v1`, metadata, optional steering note,
  opening goal, footprint trail, selected turns numbered `Turn #N` with inline tool bullets)
- `chars: usize`
- `omitted_older_turns: usize`
- `masked_secrets: u32` (total `[secret masked]` replacements emitted across `HandoffExport.text`)
- Write safety: non-clobbering sibling-temp + link/rename writes (avoiding partial files on
  failure; never `state::write_atomic` overwrite). Explicit `--output <PATH>` fails with exit 1
  `export_exists` if the destination already exists, and rejects `.git/` and
  `Config::protected_paths()` (all `AgentId::ALL` enabled + disabled homes/skills and
  `paths.cache`).
- Size rules:
  - `Clipboard`: uses the shared proportional section budget helper parameterized by
    `cap = config.relay.clipboard_max_chars` (default `32,000` chars, valid `4_000..=200_000`).
    Drops oldest turns while preserving header, steering note, footprint trail, and newest turns
    (reinstating `## Opening goal` if `Turn #<U1>` is dropped or truncated), using `[truncated]`
    on an oversized newest turn. OSC 52 enforces an additional raw UTF-8 byte cap of `74,994`
    bytes (`<= 99,992` Base64 bytes), skipping OSC 52 and routing to `file_fallback` when
    exceeded.
  - `File`: full selected slice (lossless, no arbitrary cap). Default non-overwriting filename
    inside `<target_cwd>` (or `$HOME` if target folder is read-only):
    `sessiontower-handoff-<agent>-<safe_id_slug>.md`, appending `-2`, `-3`, ... if present.

### `RelayConfig` (`[relay]` in `config.toml`)
Mounted on `Config` as `pub relay: RelayConfig`, replacing top-level
`Config.extra_secret_patterns` with `Config.relay.extra_secret_patterns` across workspace
callers (`cmd/list.rs`, `cmd/relay.rs`, `cmd/show.rs`).
- `extra_secret_patterns: Vec<String>` (existing)
- `stage_bundle: bool` (default `true`)
- `bundle_ttl_hours: u64` (default `24`, valid `1..=720`)
- `max_bundles: usize` (default `20`, valid `1..=200`)
- `brief_turns: usize` (default `8`, valid `1..=100`)
- `clipboard_max_chars: usize` (default `32_000`, valid `4_000..=200_000`)

## State Transitions (Handoff Bundle Lifecycle)

```text
  [Not created]
       |
       | relay (stage_bundle = true, not --print)
       v
  [Staged: Workspace] --(missing session.cwd / read-only / symlink or reparse refused)--> [Staged: UserTemp] --(write fail)--> [CommandFallback (3-B: note <= 300 chars + stderr warning)]
       |                                                                                         |
       | locked via handoff-registry.lock; recorded in handoff-registry.json                     | locked via handoff-registry.lock; recorded in handoff-registry.json
       v                                                                                         v
  [Tracked on Disk] --(auto sweep >= 60s grace: age > ttl OR count > max; OR manual `relay --clean`)--> [Verify 3 files + metadata] --(extra entry)--> [skipped_unverified (kept)]
                                                                                                         |
                                                                                                    (verified)
                                                                                                         v
                                                                                                [Unlink 3 files + non-recursive rmdir]
```

## Persistence and Disk-Write Audit Table

| Location | Contents | Sensitive Transcript Data? | Constitution v1.1.0 Compliance |
|----------|----------|----------------------------|--------------------------------|
| `<target_cwd>/.sessiontower/handoff/<bundle_id>/{BRIEF.md,TRANSCRIPT.md,bundle.json}` | Masked handoff brief, masked full transcript, metadata | Yes (masked, Unix `0700`/`0600`) | II (never touches agent stores), V (local only, never created under `$HOME` via `session.cwd` fallback, non-recursive verified sweep via TTL/cap + `relay --clean`) |
| Unix `<os_temp>/sessiontower-handoff-<euid>/<bundle_id>/...` | Fallback when workspace is missing/read-only/refused (owner `uid == geteuid()`, `mode & 0o077 == 0`) | Yes (masked, Unix `0700`/`0600`) | II, V (local only, tracked in registry, non-recursive verified sweep) |
| Windows `<user_temp>/sessiontower-handoff/<bundle_id>/...` or `paths.state/handoff-temp/<bundle_id>/...` | Windows fallback when temp dir is outside user profile or workspace is unavailable (never alters `%TEMP%` root ACL; rejects reparse points; creation-time protected `D:P` owner-only ACL) | Yes (masked, owner-only `D:P` ACL) | II, V (local only, tracked in registry, non-recursive verified sweep) |
| `<git_dir>/info/exclude` (or `commondir/info/exclude`) | Single line `.sessiontower/` (idempotent) | No | II (never edits tracked `.gitignore` or agent files) |
| `state_dir/handoff-registry.json` | Bundle paths, root dirs, creation timestamps, `meta_sha256` digests | No | V (zero transcript text/titles/notes) |
| `state_dir/handoff-registry.lock` | Advisory lock file (`File::lock()` / `try_lock()`) serializing registry updates and sweeps | No | V (zero payload data) |
| User-chosen or default `sessiontower-handoff-*.md` | Explicitly requested `--output` / `e` export (or headless `--copy` / OSC 52 cap fallback); sibling-temp + link/rename rejecting `.git/` and `Config::protected_paths()` | Yes (masked, user-owned file) | II, V (explicit user action, non-clobbering, zero network) |
