# Phase 0 Research: Rich Session Handoff (`002-relay-handoff`)

All technical unknowns identified during specification and planning are resolved below. Zero
new external crate packages or versions are added to `Cargo.lock` (local `sessiontower-core`
dependency edges for existing `sha2 0.10.9` and `windows-sys 0.61.2` are updated in `T002` so
`--locked` builds succeed; see R6).

## R1. Two-Tier Handoff Bundle Layout, Permissions, Write Protection, and Fallback Chain

- **Decision**: Stage bundles at `<target_cwd>/.sessiontower/handoff/<bundle_id>/`, where
  `<bundle_id>` matches `^[0-9]{8}-[0-9]{6}-(claude|codex|agy)-[a-z0-9-]{1,8}-[0-9a-f]{4}$`
  (UTC timestamp, agent ID, `safe_id_slug` derived from the session ID rather than raw
  unvalidated characters, and 4 hex sequence/random chars). Each bundle directory holds
  `BRIEF.md` (`<= 24,000` chars), `TRANSCRIPT.md` (unpaged full cleaned transcript with
  1-based `### Turn #<N> - <role>` headings), and `bundle.json` (metadata schema v1).
  - **Creation modes, Windows sandbox-aware private ACLs, and exclusivity**: On Unix, create
    directories with `DirBuilder::new().mode(0o700)` and files with
    `OpenOptions::create_new(true).mode(0o600)`. On Windows, obtain the current user SID via
    `GetTokenInformation(TokenUser)` and verify/preserve private DACLs compatible with Windows
    agent sandboxes (requiring `Win32_Storage_FileSystem` alongside `Win32_Foundation`,
    `Win32_Security`, `Win32_Security_Authorization`, and `Win32_System_Threading` in
    `sessiontower-core/Cargo.toml`):
    - Verified-private directories (`Workspace` `.sessiontower/handoff`, `<bundle_id>`, and
      `<user_temp>/sessiontower-handoff` / `<bundle_id>`, **never** modifying `%TEMP%`'s own
      root ACL): verify the parent DACL allows only the current user, `SYSTEM`,
      `BUILTIN\Administrators`, `CREATOR OWNER`, `S-1-15-*` AppContainer/capability SIDs,
      mapped `CodexSandbox*` accounts, or unmapped non-machine-domain synthetic capability
      SIDs (rejecting `Everyone`, `Authenticated Users`, `BUILTIN\Users`, other local
      accounts including deleted accounts on the machine domain prefix, and any mapped domain
      user/group). Create directories and files inheriting from the verified-private parent so
      both existing and post-staging Windows sandbox capability SIDs propagate cleanly.
    - Non-private fallbacks (`paths.state/handoff-temp` on a non-private parent, or explicit
      `--output` files written into a shared directory): pass creation-time
      `SECURITY_ATTRIBUTES` with a protected `D:P` DACL granting full control to the current
      user, `SYSTEM`, and `BUILTIN\Administrators`, plus read/execute to `CodexSandboxUsers`
      when present on the machine.
    - Pre-existing app-owned handoff directories (`.sessiontower/handoff` or
      `<user_temp>/sessiontower-handoff`): verify via `GetNamedSecurityInfoW` and
      `GetAclInformation` / `GetAce` / `EqualSid` that every allow ACE matches the private
      sandbox-aware policy above; if any disallowed SID is found, refuse immediately and fall
      back (`Workspace` -> `UserTemp` -> `paths.state/handoff-temp` with strict `D:P` ->
      `CommandFallback`).
    - On `ERROR_ALREADY_EXISTS` / `AlreadyExists` for `<bundle_id>`, retry up to 8 `<seq4>`
      suffixes.
  - **Protected roots vs candidate write targets (`Config::protected_paths` +
    `ensure_safe_write_target`)**:
    - `Config::protected_paths()` returns the **forbidden roots** only: every `AgentId::ALL`
      (enabled AND disabled) home/store and skill directory (honoring `CLAUDE_CONFIG_DIR`,
      `CODEX_HOME`, and `agents.<id>.root`), plus `paths.cache` (`cache_dir`, per Constitution
      `v1.1.0` Principle V). It does **not** include `state_dir`.
    - Candidate write targets checked via `ensure_safe_write_target` against
      `Config::protected_paths()` include workspace bundle dirs, temp handoff subdirs, Git
      `info/exclude`, standalone exports, **and** `state_dir` (registry and lock files). Before
      creating, writing, or deleting any candidate path, canonicalize the deepest existing
      ancestor, reject symlink and reparse-point components, and refuse any target inside
      `Config::protected_paths()`.
  - **Fallback chain**: If staging inside `<target_cwd>` fails (read-only, missing, unsafe
    target, symlink/reparse refusal, Windows `D:P` creation/verification failure, or Git exclude
    failure per R2), fall back in order to:
    1. `UserTemp`:
       - **Unix**: `<os_temp>/sessiontower-handoff-<euid>/<bundle_id>/` using numeric
         `libc::geteuid()` (not a username string). If the parent directory already exists,
         verify `uid == geteuid()` and `mode & 0o077 == 0`; otherwise refuse `UserTemp` and
         fall back to `CommandFallback`.
       - **Windows**: Verify `std::env::temp_dir()` resides inside the current user's profile
         (`env.home` or `LOCALAPPDATA`), never alter `%TEMP%`'s own ACL, and create or verify
         the dedicated `<user_temp>/sessiontower-handoff` subdir with protected owner-only
         `D:P` DACL. If `%TEMP%` is outside the user profile or verification fails, stage
         under `paths.state.join("handoff-temp")` with creation-time `D:P` ACL instead. Reject
         any `FILE_ATTRIBUTE_REPARSE_POINT` component on the path.
    2. `CommandFallback`: bundle-less opening message with `<bin> show <ref> --transcript`
       (plus slicing/note rules from R9).
    Emit a concise localized one-line notice whenever falling back.
  - **Decoupling `launch_cwd` from `StagingMode`**: When `TargetFolderMode::Session` resolves
    a session whose `session.cwd` is missing or absent on disk, `launch_cwd` falls back to
    `$HOME` (with the existing `resume-home` notice) while bundle staging uses `UserTemp` so
    `$HOME/.sessiontower/` is never polluted.
  - **Non-clobbering, no-partial exports**: Write standalone Markdown exports to a unique
    owner-only sibling temp file in the destination directory, flush/sync, then publish without
    overwriting (`hard_link` + unlink temp on Unix/Windows, cleaning up the temp file on any
    error; never clobbering via `state::write_atomic`). An explicit `--output <PATH>` fails
    with exit code `1` (`export_exists`) if the file already exists, and passes
    `ensure_safe_write_target` while also rejecting paths inside `.git/` or
    `Config::protected_paths()` (including disabled agents and `cache_dir`).
- **Rationale**: Sandboxed agents (Codex CLI workspace-write sandbox, Antigravity CLI standard
  sandbox) can read files inside `<target_cwd>` directly without requesting read permissions on
  external agent home folders. Validating `bundle_id`, enforcing creation-time `0700`/`0600`
  modes, keying temp folders by numeric `euid` or user-profile confinement, and refusing
  reparse/symlink/agent-home writes eliminate symlink redirection, shared-temp hijacking, and
  accidental clobbering across platforms.
- **Alternatives considered**:
  - Staging only in OS temp dir: fails inside strict workspace-scoped sandboxes that deny
    reads outside `<target_cwd>`.
  - Keying Unix temp dir by `USER`/`USERNAME`: vulnerable to spoofed/colliding env strings and
    unreliable when env vars are stripped.
  - Writing directly to `<target_cwd>/HANDOFF.md`: clutters the root folder, collides across
    concurrent relays, and dirties `git status`.
  - Passing the whole transcript inline on the CLI: exceeds Windows `cmd.exe` (8,191) and
    `CreateProcess` (32,767) limits and wastes context tokens on old detours.

## R2. Local-Only Git Exclusion (Standard Repos, Worktrees, and Submodules)

- **Decision**: Walk upward from `<target_cwd>` looking for `.git`, stopping at the very first
  `.git` entry (never cross upward into a superproject past a broken or unreadable `.git`
  file).
  - **Metadata resolution and ownership verification (4 cases)**: Support `commondir` on both
    `.git/` directories and `gitdir:` files. Resolve a `gitdir: <path>` target relative to the
    directory containing `.git`, and if `<gitdir>/commondir` exists, resolve it relative to
    `<gitdir>` to locate `<common_git_dir>`. Verify `<common_git_dir>` is a real
    non-symlink/non-reparse directory outside `Config::protected_paths()` containing `HEAD` or
    `config`; never blindly create `info/` under a corrupt or foreign directory:
    1. **Standard `.git/` directory (no `commondir`)**: local metadata directly under the repo.
    2. **Linked worktree (`gitdir:` file)**: verify `<wt_gitdir>/gitdir` exists and
       canonicalizes back to the workspace's `.git` file, and `<wt_gitdir>` resides under
       `<common_git_dir>/worktrees/<name>`.
    3. **Submodule (`gitdir:` file)**: verify `<gitdir>` lies under an ancestor
       `.git/modules/` directory or its `config` contains `core.worktree` resolving back to
       the workspace directory.
    4. **External `commondir` on `.git/` directory or any unverified external target**: if
       ownership cannot be proven cleanly, fall back immediately to `UserTemp` with
       `git_exclude_warning`.
    If `<common_git_dir>/info/exclude` already exists, reject symlink, reparse-point, or
    hardlinked (`nlink > 1`) files.
  - **Rule matching, `.gitignore` negation scan, and edit hygiene**: Do not treat root-anchored
    `/.sessiontower/` as equivalent to unanchored `.sessiontower/` (it misses nested
    `packages/web/.sessiontower/` in monorepos). Under a file lock, require an active unanchored
    `.sessiontower/` or `.sessiontower` rule with no later `!` negation rule, trimming
    whitespace safely. Because tracked `.gitignore` rules override `info/exclude`, scan
    `.gitignore` files from the worktree root down to `<target_cwd>` at runtime; if any
    potentially matching `!` negation line exists (including broad `!*`, `!.*`, or
    `!.sessiontower*`), fall back to `UserTemp` with `git_exclude_warning`. (Tests also verify
    parity with `git check-ignore -q .sessiontower/` and `git rev-parse --git-path info/exclude`.)
    When appending `.sessiontower/`, preserve existing CRLF/LF line endings and ensure a
    trailing newline.
  - **Scope and fallback**: Never modify tracked `.gitignore`, never create `.git` in non-Git
    directories, and never touch Git exclude files during `--print` dry runs. Because pure
    filesystem resolution does not spawn the `git` CLI, overriding Git metadata environment
    variables (`GIT_DIR`, `GIT_COMMON_DIR`) is documented as out of scope for pure-Rust
    resolution, and integration tests verify parity against `git rev-parse --git-path info/exclude`.
    If `info/exclude` cannot be safely updated inside a detected Git repository (or a tracked
    `.gitignore` / negation rule prevents ignoring `.sessiontower/`), fall back to `UserTemp`
    with `git_exclude_warning` so `git status --porcelain` stays empty (`SC-005`).
- **Rationale**: `info/exclude` keeps `git status --porcelain` clean without altering tracked
  history or teammates' `.gitignore`. Stopping at the first `.git`, supporting `commondir`
  universally, rejecting hardlinks/reparse points, and verifying unanchored rules close edge
  cases in worktrees, submodules, and monorepos.
- **Alternatives considered**:
  - Editing `.gitignore`: dirties tracked files and breaks clean-tree workflows.
  - Writing a nested `.sessiontower/.gitignore` containing `*`: leaves `.sessiontower/` itself
    visible or requires extra ignore rules in some tooling.
  - Running `git rev-parse --git-path info/exclude` at runtime: spawns a subprocess and fails
    when `git` is absent from desktop PATH.

## R3. Locked `HandoffRegistry`, Non-Recursive Verified Deletion, and 60s Grace Window

- **Decision**: Maintain `state_dir/handoff-registry.json` containing only:
  `{ "version": 1, "bundles": [{ "bundle_dir", "root_dir", "created_at_ms", "meta_sha256" }] }`
  (matching `data-model.md`; `meta_sha256` binds the registry entry cryptographically to
  `bundle.json`, which in turn binds `BRIEF.md` and `TRANSCRIPT.md` via `brief_sha256` and
  `transcript_sha256`; `bundle_id` is the verified final path component of `bundle_dir`, and
  `staging` lives in `bundle.json` and is cross-checked against `root_dir`; zero transcript
  text, zero titles, zero steering notes, honoring Constitution v1.1.0 Principle V).
  Write atomically via `sessiontower_core::state::write_atomic`.
  - **Locking, transient vs corrupt errors, mandatory backup, salvage, and rollback**: Guard
    every read-sweep-record-write cycle with `state_dir/handoff-registry.lock` (whose parent
    directory is checked via `ensure_safe_write_target` against `Config::protected_paths()`)
    using `std::fs::File::lock()` / `try_lock()` (MSRV 1.89).
    - **Transient I/O or lock error**: leave the existing `handoff-registry.json` completely
      untouched, skip automatic sweep, and roll back any newly staged bundle to
      `CommandFallback` (emitting an explicit `stderr` warning if rollback unlink fails or
      leaves files behind).
    - **Parse or schema corruption**: create a **mandatory** non-overwriting backup
      `handoff-registry.corrupt-<timestamp>.json` before resetting — if backup creation fails,
      leave the original file untouched and do **not** reset (fall back to `CommandFallback`
      for new relays). After backup succeeds, salvage any syntactically valid verified entries
      from the corrupt bytes plus scan deterministic known roots (current workspace
      `.sessiontower/handoff`, Unix `<os_temp>/sessiontower-handoff-<euid>`, Windows
      `<user_temp>/sessiontower-handoff`, and `paths.state/handoff-temp`) for valid bundles
      so prior bundles stay tracked for expiry cleanup. Report `corrupt_backups` in `doctor`.
    - **Post-staging registry write failure**: roll back the newly staged bundle via the
      verified non-recursive unlink helper and fall back to `CommandFallback` (explicitly
      warning on `stderr` with the bundle path if rollback partially fails).
  - **Retention, grace window, and child-process boundary**: Live child agent processes are not
    PID-tracked. During `relay` (bundle staging) and `doctor`, sweep tracked entries older than
    `bundle_ttl_hours` (default `24`) and trim oldest entries beyond `max_bundles` (default
    `20`) per `root_dir`, skipping any bundle whose age satisfies
    `now_ms - created_at_ms < 60_000` (60-second launch grace window) so concurrent launches
    cannot delete a fresh bundle. Explicit user `relay --clean` removes all verified tracked
    bundles immediately regardless of age (preserving user-modified files as
    `skipped_unverified`) and prunes entries whose directories are already gone.
  - **First-frame budget**: Never run registry sweep before the TUI's first interactive frame
    (preserves the 50 ms Constitution Principle IV budget).
  - **Object-identity-anchored non-recursive deletion (SHA-256 chain + pre-delete guard)**:
    Never call `fs::remove_dir_all` on bundle directories. Note honestly that POSIX path-based
    `unlink` cannot eliminate every theoretical hostile concurrent-rename race from processes
    outside our lock without `openat`/`unlinkat` descriptor APIs; on Windows we anchor deletion
    directly to open file handles. Verify all 5 invariants immediately before deleting:
    1. `bundle_id` matches the R1 regex, `entry.bundle_dir == entry.root_dir.join(&bundle_id)`,
       and `ensure_safe_write_target` passes against the **current** `Config::protected_paths()`.
    2. Check non-symlink / non-reparse (`FILE_ATTRIBUTE_REPARSE_POINT == 0`) on
       `.sessiontower`, `root_dir`, `bundle_dir`, and files, capturing OS object identity:
       - **Unix**: `(st_dev, st_ino)` opened with `O_NOFOLLOW` and verified with `fstat`.
       - **Windows**: open handles with `DELETE | GENERIC_READ | FILE_FLAG_OPEN_REPARSE_POINT`
         and capture `(dwVolumeSerialNumber, nFileIndexHigh, nFileIndexLow)` via
         `GetFileInformationByHandle` (never relying on canonical path strings alone).
    3. Read `bundle.json` (`<= 64 KiB` regular file) from the verified handle/path, verifying
       SHA-256 equals `entry.meta_sha256`, `version == 1`, matching `bundle_id`, matching
       `created_at_ms == entry.created_at_ms`, expected `staging` (`"workspace"` or
       `"user_temp"`), and lowercase hex `brief_sha256` / `transcript_sha256` matching the
       on-disk `BRIEF.md` and `TRANSCRIPT.md` bytes (so replacing `bundle.json` alongside body
       files is rejected). Any mismatch is preserved as `skipped_unverified`.
    4. `read_dir(&bundle_dir)` yields only entries in
       `{"BRIEF.md", "TRANSCRIPT.md", "bundle.json"}`, and re-checking parent + bundle object
       identity matches step 2 (also re-confirming `ensure_safe_write_target`). If any extra,
       unknown, replaced, or swapped entry exists, abort deletion and record
       `skipped_unverified`.
    5. Delete `BRIEF.md` and `TRANSCRIPT.md` first and `bundle.json` last (Windows:
       handle-based `SetFileInformationByHandle(FileDispositionInfo)`; Unix: `fs::remove_file`
       after re-checking `(st_dev, st_ino)`). **If deleting `BRIEF.md` or `TRANSCRIPT.md`
       fails, stop immediately and keep `bundle.json` plus the registry entry intact for
       retry.** After all 3 files succeed, remove `bundle_dir`, `root_dir`, and `.sessiontower`
       with non-recursive `fs::remove_dir` / handle disposition so parent folders vanish only
       when completely empty.
- **Rationale**: Binding `meta_sha256` from the registry through `bundle.json` to both
  Markdown files, verifying OS object identity (including handle-based deletion on Windows),
  requiring mandatory backup + salvage/root scan on corruption, and preserving `bundle.json`
  on partial deletion close the remaining deletion-race and orphaned-bundle gaps while keeping
  `state_dir` free of sensitive content.
- **Alternatives considered**:
  - Local-only cleanup on revisit: leaves old bundles indefinitely in forgotten repos.
  - Deleting bundles immediately on target-agent exit: breaks workflows where the user later
    restarts or resumes the agent expecting `TRANSCRIPT.md` to remain.
  - Calling `fs::remove_dir_all(&bundle_dir)`: risks deleting unexpected user files placed
    inside a bundle folder or traversing a swapped directory entry.

## R4. Conversational Turn Slicing and Preview Top-Turn Anchor

- **Decision**: Number only conversational messages (`Role::User` and `Role::Assistant`) with
  1-based IDs `Turn #1 .. Turn #M`. Attach intervening or preceding `Role::Tool` lines directly
  as compact `- <tool>: <target>` bullets under the owning conversational turn (or under a
  synthetic preamble only if tools precede `Turn #1`) so tool-heavy engineering turns never
  inflate or consume a `"Last 5/15/30 turns"` slice.
  - **Index mismatch in `tui/preview.rs`**: `RenderedCache.line_kind` indexes raw `Vec<Turn>`
    (which includes `Role::Tool` rows), not conversational-only turns. When `Tab` opens the
    Relay Picker, snapshot `preview_top_turns_from_end` with this exact mapping:
    1. Compute `top_row = lines.len().saturating_sub(viewport_h).saturating_sub(scroll)`,
       clamping the `scroll_to_top()` sentinel (`usize::MAX / 2`, matching
       `capture_bottom_anchor`'s `>= usize::MAX / 4` guard) to actual `max_scroll`.
    2. If `line_kind[top_row]` is `LineKind::Banner` or `LineKind::Spacer`, advance forward
       to the next content row (or walk backward to the previous content row if at the bottom).
    3. If the row is `LineKind::Tool(raw_idx)`, map `raw_idx` to its owning conversational
       turn.
    4. Count only `Role::User | Role::Assistant` turns from the end to obtain a 1-based
       conversational `turns_from_end`.
    5. Return `None` for 0-turn views, tool-only views, or a hidden preview pane.
    6. Record `(content_key, anchor_turn_at, anchor_turn_role, anchor_prefix_hash,
       conv_turns_from_end)` at Picker open time so transcript growth or replacement after
       opening is handled deterministically.
  - Resolve `SlicePreset::FromPreviewTop` against the full `M` conversational turns loaded at
    relay/export time:
    - If `content_key` matches, use `start_turn = M.saturating_sub(conv_turns_from_end) + 1`,
      clamped to `1..=M`.
    - If `content_key` changed (transcript grew or was rewritten), scan the full conversational
      turns for a matching `(anchor_turn_at, anchor_turn_role, anchor_prefix_hash)`: use the
      match **only when unique (`count == 1`)**; on `0` matches or ambiguous `>= 2` matches,
      emit a localized warning and fall back to `Smart` rather than silently slicing to the
      wrong turn.
    - When the snapshot is `None`, omit that preset from the TUI cycle cleanly.
- **Rationale**: Translating raw `RenderedCache` indices into conversational `turns_from_end`
  and recording `content_key` guarantees accurate anchoring even across Stage 1 (8-turn) or
  Stage 2 (300-turn) tail windows, `scroll_to_top()` sentinels, tool bursts, and live
  transcript growth.
- **Alternatives considered**:
  - Using `old_turns_len - raw_idx` directly: miscounts whenever `Role::Tool` rows exist.
  - Adding a separate turn-selection cursor mode in Preview: raises interaction cost and
    conflicts with line-by-line scrolling.

## R5. Unified `Tab` Relay Picker Modal UX, Async Actions, and Performance Budget

- **Decision**: Keep the `Tab` Relay Picker as the single TUI hub for all handoff controls
  (zero new global keybindings stolen from the main Search list).
  - Default path stays exactly 2 keypresses: `Tab` -> `1..3` (or `Enter`).
  - Inside Relay mode (not `New` mode), add single-key actions:
    - `n`: inline 1-line steering-note input (`Enter` saves, `Esc` cancels edit without
      closing modal, `Ctrl+U` clears).
    - `s`: cycle slice preset (`Smart` -> `Last 5` -> `Last 15` -> `Last 30` ->
      `From Preview top` [when available] -> `Full`).
    - `d`: toggle target folder (`Session folder` <-> `Current folder`).
    - `c`: copy standalone secret-masked Markdown handoff document to clipboard (shows inline
      status with character count, delivery mode, and masked count, or saved fallback path).
    - `e`: export standalone secret-masked Markdown handoff document to a non-overwriting file
      and show the saved path inline.
  - **Non-blocking modal actions**: `Picked::Copy` and `Picked::Export` keep the modal open
    (separate from terminating `Outcome` variants). Run clipboard and export I/O off the UI
    event loop (or surface progress/status without stalling redraws).
  - **Exhaustive terminal-size partition**:
    - **Compact**: `cols < 80 || rows < 24` (compact footer items).
    - **Modal**: `cols >= 92 && rows >= 27` (labeled option pills below the 3 agent cards).
    - **Standard**: all remaining `>= 80x24` sizes, explicitly including `92x24` and `90x30`
      (compact summary line with no layout gaps).
    Clicking a pill triggers the same action as its key.
  - **Frame timing budget**: Time the entire `Picker::render` (cards, pill bar, note editor,
    status line including post-`c`/`e` localized messages across all 5 locales, and border
    clearing) into `frame_max_ms` and extend `tui/bench.rs` and `xtask/src/budget.rs` with
    `n`/`s`/`d` and post-`c`/`e` picker frames (`<= 5 ms`).
  - In `--screen-reader` mode, print numbered prompts for optional steering note, slice choice,
    folder choice, and `Copy`/`Export` actions before starting the agent.
- **Rationale**: Keeps the main Search filter uncluttered, eliminates layout gaps between
  breakpoint checks, keeps the modal responsive during I/O, and verifies the full modal render
  path against the 5 ms frame budget.
- **Alternatives considered**:
  - Global `Ctrl+Shift+C` / `Ctrl+E` shortcuts in List view: steals scarce terminal chords and
    varies across terminals.
  - Multi-step wizard before agent selection: violates `SC-003` (2-keystroke default).

## R6. Zero-New-Crate Cross-Platform Clipboard and OSC 52 Policy

- **Decision**: Implement a self-contained clipboard module at
  `crates/sessiontower/src/clipboard.rs` with zero new external crate packages or versions
  (local `Cargo.lock` dependency edges updated only in `T002` for existing `sha2 0.10.9` and
  `windows-sys 0.61.2`) and no `SESSIONTOWER_TEST_CLIPBOARD` environment backdoor:
  1. **Testability without env backdoors**: Define an injectable `ClipboardBackend` trait for
     `clipboard.rs` unit tests. Verify real PTY OSC 52 capture (`SSH_TTY`) in
     `tests/tui_pty.rs` and real non-TTY `file_fallback` (`SSH_CONNECTION`) in
     `tests/cli_relay.rs`.
  2. **Remote-first SSH rule (ALL OSes)**: On **Windows, macOS, and Linux**, whenever
     `SSH_TTY` or `SSH_CONNECTION` is set, skip the local desktop clipboard (`CF_UNICODETEXT`,
     `pbcopy`, `wl-copy`/`xclip`/`xsel`) and route directly to interactive OSC 52 (when TTY and
     neither `--json` nor `--screen-reader`) or `file_fallback`.
  3. **Windows**: Extend the existing `windows-sys = "0.61"` dependency in
     `crates/sessiontower/Cargo.toml` with 5 features: `Win32_Foundation`,
     `Win32_System_DataExchange`, `Win32_System_Memory`, `Win32_System_Ole` (`CF_UNICODETEXT`),
     and `Win32_UI_WindowsAndMessaging` (`CreateWindowExW` `HWND_MESSAGE` fallback when
     `GetConsoleWindow()` returns `NULL`).
     - Set clipboard privacy/history exclusion formats
       `ExcludeClipboardContentFromMonitorProcessing`, `CanIncludeInClipboardHistory`, and
       `CanUploadToCloudClipboard` to `DWORD(0)` **before** calling
       `SetClipboardData(CF_UNICODETEXT, ...)`. If registering or setting ANY of the three
       privacy formats fails, abort the native clipboard write (never report `confirmed`) and
       fall back to OSC 52 or `file_fallback` (exit `12`).
     - Retry `OpenClipboard(hwnd)` 5 times with `10 ms` backoff.
     - Normalize `\n` to `\r\n` without doubling existing `\r\n`, and strip `U+0000`.
     - Allocate `(utf16_len + 1) * 2` bytes via `GlobalAlloc(GMEM_MOVEABLE, ...)`.
     - Use RAII guards so `GlobalFree` runs only until `SetClipboardData` takes ownership, and
       `CloseClipboard` always runs on exit.
  4. **macOS**: Spawn `/usr/bin/pbcopy` with UTF-8 stdin (only when not over SSH).
  5. **Linux**: When not over SSH, try `wl-copy` (when `WAYLAND_DISPLAY` is set), then
     `xclip -selection clipboard`, then `xsel --clipboard --input` (when `DISPLAY` is set).
  6. **OSC 52 fallback**: Constitution v1.1.0 permits user-initiated interactive OSC 52.
     - Never emit OSC 52 when `--json` or `--screen-reader` (plain) is active; fall straight
       to `file_fallback`.
     - Keep `clipboard_max_chars` separate from the **OSC 52 raw UTF-8 byte cap of `74,994`
       bytes** (`<= 99,992` Base64 bytes). If the payload exceeds `74,994` UTF-8 bytes, skip
       OSC 52 and save `file_fallback`.
     - Encode with a tiny inline standard Base64 encoder (no new crate). When `$TMUX` is
       non-empty, double every internal `ESC` (`\x1b`), including the trailing ST:
       `\x1bPtmux;\x1b\x1b]52;c;<base64>\x1b\x1b\\\x1b\\` (tmux `>= 3.3` requires
       `set -g allow-passthrough on`).
  7. **Delivery semantics and file fallback**: Distinguish `confirmed` (native OS clipboard),
     `best_effort` (OSC 52 emitted to interactive TTY), and `saved_file` (fallback). When
     neither native clipboard nor interactive OSC 52 can run (or payload exceeds the OSC 52
     byte cap), write a non-overwriting Markdown file (R1) and return exit code `12`
     (`clipboard_unavailable`) with the saved path in the message and JSON payload.
- **Rationale**: Zero supply-chain growth, no `arboard`/X11 C-library friction on static musl
  builds, safe Windows clipboard history exclusion and ownership handling, strict OSC 52 byte
  bounds for tmux/terminals, and no production env-var backdoor.
- **Alternatives considered**:
  - Adding `arboard`: complicates static musl CI builds and expands transitive dependencies.
  - Keeping `SESSIONTOWER_TEST_CLIPBOARD`: introduces a production file-write side channel
    driven by an environment variable.
  - Emitting OSC 52 unconditionally: corrupts `--json` and `--screen-reader` stdout and
    exceeds terminal DCS limits above 100 KB Base64.

## R7. `build.rs` Closure Reality and Cache Rebuild Behavior

- **Decision**: Place new core handoff logic in `crates/sessiontower-core/src/handoff.rs`,
  declared as `#[cfg(not(outside_closure = "handoff"))] pub mod handoff;` in `src/lib.rs`.
  - **One-time upgrade rebuild**: `crates/sessiontower-core/build.rs` hashes both `lib.rs` and
    `config.rs` into both fingerprints. Exact current closures are:
    - `parser = {adapters, config, i18n, index, model, state, text}`
    - `brief = {adapters, brief, config, i18n, index, mask, model, state, text}`
    Adding `pub mod handoff;` to `lib.rs` and extending `config.rs` therefore triggers a
    **one-time cache rebuild** on the `v0.1.0 -> v0.2.0` upgrade (it is not zero
    invalidation).
  - **Steady-state warm cache**: After that upgrade, keep all modules in both closures free of
    any `handoff::` text (including comments, because `build.rs`'s `mentions()` scans raw
    bytes for `<module>::` tokens). `window.rs` sits outside both closures and is kept clean
    as an extra precaution. Subsequent edits isolated to `handoff.rs` leave both `parser` and
    `brief` fingerprints unchanged.
  - Add an explicit closure-exclusion test confirming `SESSIONTOWER_CORE_CLOSURE=parser` and
    `SESSIONTOWER_CORE_CLOSURE=brief` exclude `handoff` and compile cleanly, and verify
    fingerprint invariance across a `handoff.rs`-only edit in `T032`.
- **Rationale**: Accurate accounting avoids misrepresenting the `v0.1.0 -> v0.2.0` upgrade
  cost while still protecting Principle IV warm-cache stability for future handoff changes.
- **Alternatives considered**:
  - Folding handoff logic into `brief.rs`: couples unrelated features and invalidates every
    user's `BriefCache` on every handoff edit.

## R8. Opening Message v2, 5-Locale Budget, and Windows Command Budget

- **Decision**: Add new Fluent keys (`relay-opening-bundle`, `relay-opening-bundle-note`,
  `relay-opening-bundle-temp`, etc.) across all 5 shipped locales (`en`, `ko`, `ja`, `zh`,
  `es`), keeping each template `<= 500` chars (`xtask ftl-check`) and the rendered opening
  message `<= 1,200` chars.
  - **Windows command length and quoting**: In addition to the `<= 1,200` char opening message
    limit, verify the **complete rendered launch command** is `<= 7,500` UTF-16 code units on
    Windows across every execution backend (`use_shell=true` PowerShell wrapping, direct
    `render_args`, `.cmd`/`.bat` direct-execution refusal, and custom `agents.<id>.start`
    templates). Keep round-trip quoting tests per backend covering CJK, emoji, quotes, `$`,
    `%`, and backticks.
  - **Unified title provenance (`resolve_masked_title`)**: Because `adapters/mod.rs`
    pre-truncates `first_prompt` to 200 chars before masking while `Session.title` does not
    store title origin, all title consumers (`handoff.rs`, `relay.rs` `masked_title` /
    `session_name`, and `transcript.rs` header) share one helper:
    1. When the transcript is readable, inspect the unclipped first `Role::User` prompt:
       replace `session.title` with the unclipped prompt **only when**
       `one_line(first_user_raw).chars().count() > 200` and
       `one_line(first_user_raw).chars().take(200).collect::<String>().trim() == session.title`
       (catching `< 190`-char whitespace-collapsed cuts while preserving distinct custom
       200-char user titles unchanged).
    2. Only when the transcript cannot be read, treat a `session.title` of `>= 190` chars as
       potentially clipped and emit `<short-id>` rather than leaking a potentially split
       partial secret token.
    3. Run `Masker` before cutting to `100` chars (or the `HandoffBrief` `<= 650`-char header
       reduction ladder).
  - **TUI note editor boundary**: The inline note editor caps raw input at `4,096` chars:
    typing at `4,096` refuses further characters with a localized notice, and any paste that
    would exceed `4,096` chars is rejected atomically (draft unchanged). CLI `--note` masks the
    full unclipped argument before cutting to `1,000` / `300` chars.
  - **No `relay-opening-pwsh` in bundle mode**: Never append `relay-opening-pwsh` when
    staging a bundle because `BRIEF.md` is read as a file rather than executed. Reserve
    `relay-opening-pwsh` exclusively for `CommandFallback` when `<bin>` is quoted.
  - **Paths and notes**: Use relative forward-slash `.sessiontower/handoff/<bundle_id>/BRIEF.md`
    for `StagingMode::Workspace` and an absolute forward-slash path (double-quoted if needed)
    for `StagingMode::UserTemp`. Embed the masked steering note inline when `<= 300` chars and
    budget permits; otherwise keep the full masked note (up to `1,000` chars) at the top of
    `BRIEF.md` and direct the target agent to read it there.
  - **Agent instructions**: Instruct the target agent to read `BRIEF.md` first (1 read), open
    `TRANSCRIPT.md` only if deeper context or untruncated `Turn #N` output is needed, summarize
    decisions and next steps briefly, and continue.
  - For `StagingMode::CommandFallback`, `--no-bundle`, or `stage_bundle = false`, see R9.
- **Rationale**: Keeps command lines safely below Windows limits across all locales, avoids
  confusing PowerShell invocation hints when no command is being run, and preserves round-trip
  shell safety for international paths and notes.
- **Alternatives considered**:
  - Inlining all of `BRIEF.md` inside the command-line prompt: breaks Windows `cmd.exe` limits
    and leaks context into shell history and process listings.

## R9. Bundle-less Mode (`3-B`: `--no-bundle` and `CommandFallback`)

- **Decision**: Support conversational slicing and steering notes even when no bundle is
  staged (`--no-bundle`, `stage_bundle = false`, or `CommandFallback`):
  - Extend `sessiontower show <ref> --transcript` with `--last <N>` and `--from-turn <N>`
    (`N >= 1`, mutually exclusive), applying the same conversational turn numbering defined in
    R4 (`Role::User | Role::Assistant` only). Preserve the active `--last <N>` or
    `--from-turn <N>` flag in **every pagination footer** (`next: ... --last <N> --page <p+1>`)
    and account for the extended footer length inside the `20,000`-char page budget.
  - When slice is default `Smart` and no `--note` is provided, keep the `v0.1.0`
    `opening_message` output completely unchanged.
  - When `Last(N)` or `FromTurn(N)` is explicitly requested, append `--last <N>` or
    `--from-turn <N>` to `load_command`. Both `load_command` and every `show --transcript`
    pagination footer (both `reserve` and rendered `footer`) share `format_cli_ref`: standard
    ASCII `<agent>:<id>` stays unquoted (`v0.1.0` compatibility), safe whitespace/punctuation
    is quoted consistently, and control/injection characters exit `10` (`relay_refused`).
  - When `--note` is supplied, embed the secret-masked note inline (`<= 300` chars). If the
    masked note exceeds `300` chars, cut cleanly at `300` chars ending with `…` and emit a
    one-line truncation warning on `stderr`.
- **Rationale**: Preserves backward compatibility for default `v0.1.0` callers while ensuring
  users on read-only workspaces, strict sandboxes, or `--no-bundle` workflows still get
  explicit turn slicing and steering notes without silently dropping user intent.
- **Alternatives considered**:
  - Silently dropping `--last`, `--from-turn`, and `--note` on fallback: violates user
    expectations with no recovery path.
  - Failing hard on read-only directories instead of falling back: removes the reliable
    command-based relay path from `v0.1.0`.
