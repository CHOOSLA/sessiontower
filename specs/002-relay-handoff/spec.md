# Feature Specification: Rich Session Handoff - sandbox-safe bundles, steering controls, and portable export

**Feature Branch**: `main` (no feature branch; Spec Kit git extension not installed)

**Created**: 2026-12-30

**Status**: Draft (Remediated - Pending Final Gate)

**Input**: Assessment handoff from `.specify/assessments/relay-handoff-v2/decision.md` (Verdict: `go`):
"Upgrade session relay and handoff for Claude Code, Codex CLI, and Antigravity CLI with (1) a
sandbox-friendly two-tier handoff bundle (`BRIEF.md` + `TRANSCRIPT.md`) staged inside the target
workspace with local-only Git exclusion and automatic cleanup, (2) optional pre-relay controls
(steering instruction, turn-slice selection, and target folder toggle) that preserve the
two-keypress instant default, (3) one-action clipboard copy and Markdown file export for Web AI,
IDEs, and remote terminals, and (4) non-interactive CLI and `--json` parity."

## Context

In `v0.1.0`, relaying a session starts the target agent with a short prompt instructing it to
execute `sessiontower show <agent>:<id> --transcript` and read every 20,000-character page from
start to finish. Two practical friction points occur in daily use:

1. **Sandbox permission barriers**: Target agents running inside workspace-scoped sandboxes
   cannot freely read the source agent's home directory (`~/.claude`, `~/.codex`,
   `~/.gemini/antigravity-cli`), causing access denials or repeated bypass approvals.
2. **Slow, noisy full-history loading**: Long conversations force many sequential page reads
   before the receiving agent can even summarize what was decided, filling context with old
   detours.

In addition, users often want to add a one-line continuation instruction, pass only the recent
portion or start from a specific turn, launch in the current folder instead of the session's
recorded folder, or copy a clean handoff document into Web AI tools (Claude Web, ChatGPT,
Gemini Web), editors, or remote SSH panes.

This specification keeps the existing verified agent set (Claude Code, Codex CLI, and
Antigravity CLI, which already covers Gemini workflows), leaves source agent stores strictly
read-only, performs zero LLM or network calls, and preserves the two-keypress default relay flow.

## Clarifications

### Session 2026-12-30

Summary pointers (normative requirements live in Functional Requirements below):

- Q: Where do pre-relay controls and export actions live in the TUI? -> A: Unified `Tab` Relay
  Picker modal; `1..3` launches immediately in 2 keypresses with zero keys taken from the main
  Search list (see `FR-008`, `FR-009`, `FR-010`).
- Q: How do users pick a turn slice inside the TUI and CLI? -> A: Single-key preset cycle in the
  picker (`Smart brief` -> `Last 5` -> `Last 15` -> `Last 30` -> `From Preview top` -> `Full`),
  plus exact CLI flags (see `FR-009`, `FR-017`).
- Q: How are staged bundles secured, excluded, and cleaned? -> A: Owner-only bundles under
  `.sessiontower/handoff/<bundle-id>/` (or ACL-safe `UserTemp`), local Git exclude, locked
  `HandoffRegistry`, safe non-recursive deletion, automatic sweeps with grace window, and manual
  `relay --clean` (see `FR-002`, `FR-003`, `FR-007`).
- Q: How are brief, clipboard, and OSC 52 size caps structured? -> A: Tier-1 `BRIEF.md` cap with
  proportional section scaling; separate `clipboard_max_chars` and OSC 52 byte cap; lossless
  `TRANSCRIPT.md` and file export (see `FR-005`, `FR-012`, `FR-013`, `FR-014`).
- Q: What CLI surface exposes all modes? -> A: Unified `sessiontower relay` command with
  additive JSON schema v1 fields and `show --transcript` slice flags for bundle-less parity
  (see `FR-004`, `FR-017`).

## User Scenarios & Testing *(mandatory)*

### User Story 1 - Relay any session without sandbox blocks or full-history reading delays (Priority: P1)

A developer selects any past session and hands it off with `Tab`, then `1..3` (or the `relay`
command). Before launching the target agent, the tool reads the source session with the user's
existing permissions, masks known secrets, and writes a two-tier handoff bundle inside the target
working folder under `.sessiontower/handoff/<bundle-id>/`:

- `BRIEF.md` (Tier 1): capped at `24,000` characters so agents read it in one step; contains
  session metadata, any optional steering note, the opening user goal, a deterministic summary of
  up to `30` unique touched file paths and key tool commands, and the full text of the most
  recent exchanges (or chosen slice), truncating oversized individual turns with an explicit
  pointer to their `Turn #N` entry in `TRANSCRIPT.md`.
- `TRANSCRIPT.md` (Tier 2): the full cleaned, secret-masked conversation history with numbered
  turns (`Turn #N`) for on-demand lookup when earlier details or code snippets are needed.

When the target folder is inside a Git repository, the tool keeps `git status` clean by ensuring
`.sessiontower/` is ignored in the repository's local-only exclude file without touching
the tracked `.gitignore` (if exclude cannot be safely updated, staging falls back to `UserTemp`
with a warning). Bundle directories and files are created with creation-time owner-only permissions (`0700`
directory and `0600` file on Unix; protected non-inheriting owner-only NTFS access controls
applied at creation time on app-owned handoff directories and files in both workspace and
fallback temp locations on Windows — never altering the root `%TEMP%` permissions — falling
back immediately if private access cannot be guaranteed) and tracked in a lock-serialized local
registry so expired verified bundles are swept non-recursively across previously visited
folders during `relay`, `doctor`, and `relay --clean` runs. The target agent opens with a short message
pointing straight to `BRIEF.md` first and noting that `TRANSCRIPT.md` is available in the same
folder only if deeper history is needed.

**Why this priority**: This directly removes the two biggest real-world failure modes of `v0.1.0`
relay (sandbox permission errors and multi-page context overload) while keeping the instant
two-keypress interaction unchanged.

**Independent Test**: On a multi-page session inside a Git repository, trigger a relay to a
target agent running in a workspace-scoped sandbox. Confirm the agent reads `BRIEF.md` in one
step with zero external-home permission prompts, answers what was decided and what comes next,
leaves `git status --porcelain` completely empty, and retains `TRANSCRIPT.md` alongside it.

**Acceptance Scenarios**:

1. **Given** a multi-page session and a writable target Git repository, **When** the user relays
   it with default options, **Then** `.sessiontower/handoff/<bundle-id>/BRIEF.md` and
   `TRANSCRIPT.md` are created, all known secret formats in both files are masked, and
   `git status --porcelain` shows no new untracked or modified entries.
2. **Given** a target agent started with the relayed opening message, **When** it loads the
   session context, **Then** it reads `BRIEF.md` directly inside its workspace without invoking
   commands that read external agent home folders, and only consults `TRANSCRIPT.md` on demand.
3. **Given** the target workspace is read-only, missing, inside a protected agent store, or a
   Git repository whose local exclude file cannot be safely updated, **When** the user relays a
   session, **Then** the tool falls back gracefully to a verified user-private temporary handoff
   directory (`UserTemp`), or to bundle-less command-based relay (`CommandFallback`) preserving
   any steering note and explicit turn slice when no writable location exists, and informs the
   user concisely.
4. **Given** expired bundles (> 24 hours) or excess bundles (> 20 per root) exist in the current
   workspace or in another previously visited folder recorded in the local handoff registry,
   **When** `relay` or `doctor` runs, **Then** expired or oldest excess verified bundles older
   than the 60-second launch grace window are removed non-recursively across tracked roots
   (note: live child agent processes are not PID-tracked; automatic sweeps protect bundles
   within the 60-second grace window and unexpired bundles within TTL and per-root cap) without
   deleting unknown files (`skipped_unverified`) or anything outside `.sessiontower/handoff/`,
   `<os_temp>/sessiontower-handoff-<euid>/` (Unix), or the verified Windows `UserTemp` root.
   **And When** `relay --clean` runs explicitly, **Then** all tracked verified handoff bundles
   across all roots are removed immediately regardless of age (`remaining_bundles == 0`), while
   any unverified or foreign entries are preserved and reported as `skipped_unverified`.
5. **Given** a repository where `.gitignore` is tracked and clean, **When** a bundle is staged,
   **Then** `.gitignore` is never modified; only the repository's local exclude rules are
   updated idempotently with `.sessiontower/` (never a root-anchored `/.sessiontower/` shortcut),
   or staging falls back to `UserTemp` with a warning if safe exclude update fails.

---

### User Story 2 - Steer a handoff with optional instruction, turn slice, and folder override (Priority: P2)

When the default instant handoff is not specific enough, the user can optionally adjust three
parameters inside the unified `Tab` Relay Picker modal before pressing `1..3` (zero extra keys
taken from the main Search list, and zero mandatory steps added to the default `Tab -> 1..3`
path):

1. **Steering note**: attach a short continuation instruction (for example, "implement this plan
   without asking further questions" or "review this diff for edge cases").
2. **Turn slice**: cycle presets in order with one key inside the picker:
   `Smart brief` (default) -> `Last 5 turns` -> `Last 15 turns` -> `Last 30 turns` ->
   `From Preview top turn onward` (snapping to the turn visible at the top of the Preview scroll
   viewport when `Tab` was opened) -> `Full`.
3. **Working folder override**: toggle between the session's recorded project folder (default)
   and the user's current folder where the list was opened.

All three options appear clearly in the handoff picker summary before launch and carry through
to the staged bundle, the target agent's opening message, clipboard/file exports, and
plain/screen-reader mode.

**Why this priority**: Real handoffs often change intent (planner to executor, debugging to code
review) or need to drop early irrelevant turns or start in a sibling repository folder. Keeping
these controls strictly optional preserves instant speed while unlocking precision when needed.

**Independent Test**: Open the relay picker, enter a steering note, switch slice mode to
`Last 5 turns`, toggle the launch folder to the current folder, and confirm the target agent
launches in the current folder and `BRIEF.md` includes the steering note and only the selected
5 recent turns in its primary section.

**Acceptance Scenarios**:

1. **Given** the user does not activate any optional control, **When** they press `Tab` then a
   target number (`1..3`), **Then** the relay launches immediately with the default smart brief,
   no steering note, and the session's recorded folder (still 2 keypresses total).
2. **Given** the user attaches a steering note containing a secret pattern, **When** the bundle
   and opening message are generated, **Then** the steering note is placed prominently in
   `BRIEF.md` and the opening message with known secrets masked.
3. **Given** the user selects `Last 5/15/30 turns` or `From Preview top turn onward` (or CLI
   `--last <N>` / `--from-turn <N>`), **When** the bundle is created, **Then** the primary
   conversation section of `BRIEF.md` contains the selected range up to the fixed `24,000`-char
   cap (dropping older turns within that request only when needed to fit, with an explicit
   omission notice noting how many earlier turns were skipped), and `TRANSCRIPT.md` preserves the
   full masked history with numbered turns (`Turn #N`) for optional reference.
4. **Given** the user toggles the target folder from the recorded folder to the current folder,
   **When** the relay launches, **Then** the bundle is staged inside the current folder and the
   target agent starts with the current folder as its working directory. (When the default
   `Session` mode encounters a missing or absent `session.cwd`, `launch_cwd` falls back to
   `$HOME` with a `resume-home` notice while staging uses `UserTemp`, never
   `$HOME/.sessiontower/`.)

---

### User Story 3 - Copy or export a standalone handoff document for Web AI, IDEs, and SSH (Priority: P2)

A developer wants to paste a local session into a browser-based AI (Claude Web, ChatGPT, Gemini
Web), an editor chat panel, or a remote SSH terminal where launching a local CLI agent is not
desired. From inside the unified `Tab` Relay Picker modal (or via `sessiontower relay <ref>
--copy` / `--output [path]`), one action copies a self-contained, secret-masked Markdown handoff
document to the clipboard (or saves it to a chosen/default file path).

**Why this priority**: Many workflows cross between terminal CLIs and web/IDE tools. A clean,
self-contained masked Markdown export removes manual copy-paste and accidental secret exposure.

**Independent Test**: Trigger clipboard copy on a long session with a secret token and confirm
the clipboard contains a single well-structured Markdown handoff document with `[secret masked]`,
respecting the paste-size cap with a clear truncation notice when older turns are omitted. Trigger
file export and confirm the file contains the full selected slice cleanly formatted.

**Acceptance Scenarios**:

1. **Given** a session is highlighted (or open in the relay picker), **When** the user triggers
   clipboard copy, **Then** a self-contained secret-masked Markdown handoff document (respecting
   any active steering note and slice selection) is placed on the clipboard (setting Windows OS
   clipboard history and cloud-sync exclusion metadata where applicable) and a brief
   confirmation notice displays the character count, delivery status, and masked-secret count.
2. **Given** a session exceeds the clipboard size limit, **When** the user copies it, **Then**
   the header, steering note, opening goal, deterministic file/tool trail, and newest turns are
   preserved intact within proportional section caps, older middle turns are omitted with an
   explicit count banner, and the output stays within `clipboard_max_chars`.
3. **Given** a headless or remote SSH environment where no desktop clipboard is available,
   **When** the user triggers clipboard copy in an interactive TTY (neither `--json` nor
   `--screen-reader`), **Then** the tool attempts OSC 52 only when the raw UTF-8 payload is
   `<= 74,994` bytes (`delivery: "best_effort"`) and otherwise falls back automatically to the
   default non-overwriting file path (`delivery: "saved_file"`). When `--json` or
   `--screen-reader` is active without a native clipboard, OSC 52 is never emitted and copy falls
   straight to `file_fallback` (headless CLI `--copy --json` exits `12` with structured
   `mode: "copy"` JSON on stdout and `clipboard_unavailable` error JSON on stderr).
4. **Given** the user triggers Markdown file export, **When** no custom path is provided (or an
   explicit `--output <PATH>` is provided), **Then** a self-contained secret-masked Markdown
   document containing the full selected slice is written cleanly without leaving partial files
   or overwriting any existing file: default exports pick a unique filename, explicit existing
   paths fail with `export_exists` (exit `1`), and destinations inside `.git/`, agent stores or
   skill folders, the sessiontower cache directory, or symlink / reparse targets are rejected.

---

### User Story 4 - Script and skill parity via unified `relay` CLI and `--json` (Priority: P3)

Automation scripts, editor plugins, and the companion agent skill can stage two-tier bundles,
pass steering notes and turn slices, override target folders, copy or export portable handoff
documents, and clean stale bundles through the single unified `sessiontower relay` command
surface (`--to <agent> | --copy | --output [path]`, shared `--note`, `--last <N>` /
`--from-turn <N>` / `--full`, `--cwd <session|here|PATH>`, and `relay --clean`) with additive
JSON schema v1 fields and without invoking the full-screen TUI.

**Why this priority**: Keeping one core and one symmetric command surface behind both the `Tab`
picker hub and the machine-readable CLI aligns with Constitution Principle VI and enables
headless testing and agent-to-agent automation.

**Independent Test**: Run `sessiontower relay` with `--to`, `--copy`, `--output`, `--print`,
`--no-bundle`, `--clean`, and `--json` against fixture sessions; verify the staged `BRIEF.md`
and `TRANSCRIPT.md` match TUI output byte-for-byte for the same options, verify `--clean`
removes all tracked verified bundles regardless of age (`remaining_bundles == 0`, preserving
any unverified entries as `skipped_unverified`), verify `show <ref> --transcript --last/--from-turn`
preserves bundle-less slices, and verify existing `v0.1.0` commands remain backward compatible.

**Acceptance Scenarios**:

1. **Given** an existing `v0.1.0` script calls `relay <ref> --to <agent>` or `show <ref> --transcript`,
   **When** run on the updated binary, **Then** it continues to succeed with compatible exit codes
   and JSON schema v1 compatibility (additive fields only).
2. **Given** a user invokes `relay <ref> --to <agent>` with optional `--note`, `--last <N>` /
   `--from-turn <N>` / `--full`, or `--cwd <session|here|PATH>` (including `--print`), **When**
   run, **Then** the tool composes the exact same bundle and command contract used by the TUI
   (`--print` performs no launch and reports the rendered command and bundle plan without
   mutating Git tracking).
3. **Given** a user invokes `relay <ref> --copy`, `relay <ref> --output [path]`, or
   `relay --clean` with `--json`, **When** run, **Then** output includes structured metadata
   (bundle directory, brief path, transcript path, masked secret count, omission counts,
   cleaned bundle count, or export path).

---

### Edge Cases

- **Read-only, missing, or protected target folder**: Staging refuses targets inside any
  configured, disabled, or discovered agent store or skill folder, inside sessiontower's cache
  directory, or through symlink/reparse targets. When session-folder mode has a missing or
  absent recorded folder, launch falls back to `$HOME` (`resume-home` notice) while staging
  uses `UserTemp` (never `$HOME/.sessiontower/`). If `UserTemp` also fails or cannot guarantee
  owner-only access, fall back to `CommandFallback` preserving `--note` (masked inline,
  `<= 300` chars) and explicit turn slice via `show <ref> --transcript` flags.
- **Git worktrees, submodules, and exclude failures**: When `.git` is a file containing
  `gitdir: <path>` or a `.git/` directory redirects via `commondir`, verify repository
  ownership conservatively without following symlink/reparse targets, crossing unrelated
  directories, or touching agent stores, skill folders, or cache directories. If ownership,
  exclude safety, or parent `.gitignore` negation priority is uncertain inside a detected Git
  repo, stage in `UserTemp` with a warning so `git status --porcelain` stays empty (`SC-005`).
- **Non-Git working folders**: Never create a `.git` folder; still stage under
  `.sessiontower/handoff/<bundle-id>/` and rely on automatic expiry cleanup.
- **Concurrent relays, corrupt registry, and sweeps**: Each bundle uses a unique identifier
  (`timestamp` + short random/sequence suffix) and registry mutations serialize on a local lock
  file. Transient I/O or lock errors leave the existing registry untouched and roll back any
  new bundle to `CommandFallback` (warning explicitly on `stderr` if rollback partially fails).
  Parse or schema corruption requires a mandatory non-overwriting backup before resetting
  (preserving the original file untouched if backup fails), followed by verified salvage and
  deterministic root recovery so existing bundles remain tracked for expiry cleanup, reporting
  `corrupt_backups` in `doctor`. Automatic sweeps skip bundles newer than `60` seconds.
- **Foreign or modified files in a bundle directory**: Safe non-recursive deletion never
  recursively removes directories; any entry failing metadata/hash verification or containing
  unexpected or user-modified files is preserved and reported as `skipped_unverified`.
- **Existing export path (`--output <PATH>`)**: Both default and explicit export paths use
  atomic non-overwriting file creation. An explicit existing path fails cleanly with
  `export_exists` (exit `1`) rather than overwriting user files.
- **Oversized single turn or multi-megabyte transcript**: `BRIEF.md` and Clipboard enforce
  proportional section caps so the newest exchange and opening goal remain readable even when
  one tool output or pasted log is hundreds of kilobytes; `TRANSCRIPT.md` and File export keep
  the complete cleaned, masked selected slice.
- **Sessions with zero assistant replies or empty titles**: Valid `BRIEF.md` and `TRANSCRIPT.md`
  are still produced with localized untitled labels and graceful omission of empty sections.
- **Secrets in titles, folder paths, tool lines, or steering notes**: Secret masking runs
  before every truncation performed by `relay` and `handoff` across every text field written
  to `BRIEF.md`, `TRANSCRIPT.md`, the opening message, the clipboard, and exported Markdown
  files so no cut boundary splits or leaks a partial secret token.
- **Interrupted or failed target launch**: The staged bundle stays subject to normal TTL/count
  cleanup (and can be removed explicitly via `relay --clean`), leaving no orphan files outside
  verified handoff roots.
- **Special characters / spaces / Unicode in paths**: Paths passed inside the opening message
  handle spaces, CJK characters, and Windows/POSIX path separators safely without shell-injection
  hazards or broken quotes.
- **Unmodified existing behavior**: Source agent stores are never modified; `resume` and
  default `show --transcript` stay untouched in safety guarantees.

## Requirements *(mandatory)*

### Functional Requirements

- **FR-001**: System MUST support generating a two-tier, secret-masked handoff bundle composed of
  `BRIEF.md` (Tier 1 primary context) and `TRANSCRIPT.md` (Tier 2 full cleaned history on demand)
  for any session belonging to Claude Code, Codex CLI, or Antigravity CLI.
- **FR-002**: By default, `relay` MUST stage the bundle inside the target working directory at
  `.sessiontower/handoff/<bundle-id>/` with creation-time owner-only permissions (`0700`
  directory and `0600` file on Unix; Unix `UserTemp` at `<os_temp>/sessiontower-handoff-<euid>`
  verified to be owned by the current numeric effective UID with no group/other access bits;
  Windows app-owned handoff directories and files in both `Workspace` and `UserTemp` created
  with protected non-inheriting owner-only access controls at creation time — never altering
  the root `%TEMP%` permissions — verifying pre-existing app handoff directories for owner-only
  non-inherited access and falling back immediately to private app-state `handoff-temp` and
  then `CommandFallback` if private access cannot be guaranteed). Protected forbidden roots
  (all configured, disabled, and discovered agent stores and skill folders, plus sessiontower's
  cache directory) MUST be kept separate from candidate write targets (workspace, temp handoff
  subdir, Git local exclude, exports, and the local state directory holding registry and lock
  files), and every candidate write target (including symlink/reparse checks) MUST be rejected
  if it falls inside a protected root.
- **FR-003**: When staging inside a Git repository (including linked worktrees, submodules, and
  external common directories where ownership is conservatively verified), the system MUST
  idempotently ensure `.sessiontower/` is excluded via the repository's local-only exclude
  mechanism (never `.gitignore`, and never substituting a root-anchored `/.sessiontower/`
  shortcut as equivalent). If ownership or local exclude cannot be safely verified inside a
  detected Git repository (or a parent `.gitignore` negation rule may override it), the system
  MUST stage the bundle in `UserTemp` with a warning so `git status --porcelain` stays empty.
  (Exact resolution algorithm lives in `research.md` R2.)
- **FR-004**: When session-folder mode has a missing or absent recorded folder, launch MUST
  fall back to `$HOME` (`resume-home` notice) while staging uses `UserTemp` (never
  `$HOME/.sessiontower/`). When staging is disabled (`--no-bundle`) or fails across both
  workspace and `UserTemp` (including when registry persistence fails and rolls back the new
  bundle), the system MUST fall back to bundle-less command-based relay (`CommandFallback`)
  while preserving both `--note` and turn slice:
  - `sessiontower show <ref> --transcript` accepts optional mutually exclusive `--last <N>` and
    `--from-turn <N>` (`N >= 1`), preserving the active slice flag in every pagination footer.
  - Both the initial load command and every `show --transcript` pagination footer MUST apply
    the same reference validation and quoting policy (keeping standard ASCII references
    unquoted for `v0.1.0` compatibility, quoting safe whitespace/punctuation, and refusing
    control or injection characters with exit `10`).
  - Default smart mode with no note stays identical to `v0.1.0`; explicit `--last <N>` /
    `--from-turn <N>` appends the matching flag to the load command (full mode already reads
    all turns).
  - `--note` is embedded masked inline (`<= 300` chars; cut cleanly at `300` chars with ellipsis
    and a 1-line stderr truncation warning if longer in bundle-less mode).
- **FR-005**: `BRIEF.md` MUST be generated deterministically and locally with zero network or
  LLM calls, distinguishing requested slice from rendered included turns. Full mode MUST remain
  lossless in `TRANSCRIPT.md` and File export; capped payloads enforce hard limits (`BRIEF.md`:
  fixed `24,000` chars; Clipboard: `clipboard_max_chars`, default `32,000`, valid
  `4,000..=200,000`). Section caps MUST scale proportionally as `note <= min(1_000, cap/5)`,
  `goal <= min(1_200, cap/5)`, `footprint <= min(3_200, cap/4)`, and metadata plus banners
  `<= 650` (deterministically shortening long titles, folder paths, and session references so
  headers, banners, and continuation footers never exceed `650` chars), reserving `>= 750`
  chars for the newest turn even at `cap = 4,000`. `BRIEF.md` contains session metadata (source
  agent, session reference, masked title following `FR-015` provenance rules, folder, time
  span, total turn counts, `BRIEF.md` masked-secret count), optional masked steering note,
  `## Opening goal` (omitted only when the first user turn remains present untruncated after
  budget fitting; reinstated if dropped or cut), a deterministic summary of up to `30` unique
  referenced/modified file paths and key tool commands, the active turn slice (defaulting to
  the latest `8` user/assistant turns, truncating oversized individual turns with a `Turn #N`
  pointer into `TRANSCRIPT.md`), an omission count when earlier turns are excluded, and a short
  pointer to `TRANSCRIPT.md`.
- **FR-006**: The target agent's opening message MUST stay concise (within OS command-line limits,
  ≤ 1,200 characters), reference `BRIEF.md` as the single required initial read, mention
  `TRANSCRIPT.md` strictly as optional on-demand context, include any masked steering note (or
  confirm it is at the top of `BRIEF.md` when long), and stay localized in the active UI language.
- **FR-007**: System MUST record each staged bundle's path, root directory, creation
  timestamp, and `bundle.json` digest in the local handoff registry, serializing all registry
  updates with an advisory lock file in the local state directory. Transient I/O or lock errors
  MUST leave the existing registry untouched and roll back any newly staged bundle to
  `CommandFallback` (emitting an explicit `stderr` warning if rollback partially fails). Parse
  or schema corruption MUST create a mandatory non-overwriting backup before resetting
  (leaving the original file untouched if backup fails), then attempt verified salvage from the
  corrupt bytes and deterministic roots so existing bundles remain tracked, reporting
  `corrupt_backups` in `doctor`. Cleanup MUST NEVER recursively delete bundle directories and
  MUST re-check protected-path safety immediately before deletion. Only verified sessiontower
  bundles (validated bundle ID format, bundle directory directly under its recorded root,
  unchanged non-symlink/non-reparse ancestors, OS object identity preserved through deletion,
  parsed `bundle.json` `<= 64 KiB` matching the registry's metadata digest plus version,
  bundle ID, creation timestamp, staging mode, and content digests for `BRIEF.md` and
  `TRANSCRIPT.md`, containing ONLY `BRIEF.md`, `TRANSCRIPT.md`, and `bundle.json`) may be
  deleted by removing `BRIEF.md` and `TRANSCRIPT.md` first and `bundle.json` last (keeping
  `bundle.json` and the registry entry intact for retry if partial file deletion fails),
  followed by non-recursive removal of empty bundle/parent directories; unknown, replaced, or
  user-modified files MUST be preserved and reported as `skipped_unverified`. Live child agent
  processes are not PID-tracked; automatic sweeps during `relay` and `doctor` enforce TTL
  (`24` hours) and per-root cap (`20`) while skipping bundles newer than `60` seconds (launch
  grace window) and never blocking the `50 ms` first TUI frame. Manual `sessiontower relay
  --clean` MUST remove all verified tracked bundles immediately on explicit user invocation
  regardless of age (`remaining_bundles == 0`, preserving unverified or user-modified entries
  as `skipped_unverified`). (Deletion and backup rules live in `research.md` R3.)
- **FR-008**: Default TUI relay MUST remain achievable in 2 keypresses (`Tab`, then target number
  `1..3`) with zero mandatory confirmation dialogs or added steps.
- **FR-009**: Users MUST be able to optionally configure three pre-relay parameters inside the
  unified `Tab` Relay Picker modal (without taking keys from the main Search list) and via CLI
  flags before launching:
  - an optional steering note (`--note <text>`),
  - a turn slice cycling inside the picker through `Smart brief` (default) -> `Last 5 turns` ->
    `Last 15 turns` -> `Last 30 turns` -> `From Preview top turn onward` -> `Full` (and exact
    `--last <N>`, `--from-turn <N>`, `--full` on CLI),
  - a target working folder toggle between the session's recorded folder and the current launch
    folder (`--cwd <session|here|PATH>` on CLI).
- **FR-010**: Inside the unified `Tab` Relay Picker modal (and equivalent screen-reader prompt),
  users MUST be able to see active steering, slice, and target-folder overrides before pressing
  the final launch key.
- **FR-011**: Users MUST be able to copy a self-contained, secret-masked Markdown handoff
  document to the clipboard in a single action from inside the unified `Tab` Relay Picker modal
  or via `sessiontower relay <ref> --copy`, honoring any active steering note and slice
  selection. On Windows, native clipboard writes MUST include OS clipboard history and
  cloud-sync exclusion metadata so handoff text is not persisted in clipboard history or synced
  across devices; if setting any privacy exclusion format fails, native copy MUST abort without
  reporting `confirmed` and fall back to OSC 52 or file fallback. When `SSH_TTY` or
  `SSH_CONNECTION` is set on any OS, local desktop clipboards MUST be skipped in favor of
  interactive OSC 52 or file fallback. Production binaries and contracts MUST contain zero test
  environment backdoors (no test clipboard override env var or `"test_file"` method).
- **FR-012**: Clipboard export MUST enforce a configurable paste-friendly character cap
  (`clipboard_max_chars`, default `32,000`, valid `4,000..=200,000`) separate from the OSC 52
  raw UTF-8 byte cap (`74,994` bytes = `<= 99,992` Base64 bytes). Proportional section caps
  (`FR-005`) preserve header, steering note, opening goal, deterministic file/tool trail, and
  newest turns while clearly stating how many older turns were omitted.
- **FR-013**: Delivery outcomes MUST be distinguished as `confirmed` (native OS clipboard),
  `best_effort` (OSC 52 emitted), or `saved_file` (fallback file saved). When a native OS
  clipboard is unavailable:
  - OSC 52 MUST NEVER be emitted when `--json` or `--screen-reader` (plain) is active; those
    modes fall straight to `file_fallback`.
  - In interactive TTY modes, OSC 52 is attempted only when raw UTF-8 payload length is
    `<= 74,994` bytes; exceeding `74,994` bytes falls back automatically to `file_fallback`.
  - On headless CLI `--copy --json` exit `12`, stdout emits structured `mode: "copy"` JSON
    (`method: "file_fallback"`, `delivery: "saved_file"`, `fallback_path`) and stderr emits
    `{"error":{"code":"clipboard_unavailable","message":"..."}}`.
- **FR-014**: Users MUST be able to export a standalone, secret-masked Markdown handoff document
  from inside the unified `Tab` Relay Picker modal or via `sessiontower relay <ref> --output
  [path]` containing the full selected turn slice. Both default and explicit `--output <PATH>`
  writes MUST complete without leaving partial files on write failure or overwriting any
  existing file (exact algorithm in `research.md` R1): explicit existing paths fail with
  `export_exists` (exit `1`), and targets inside `.git/`, agent stores or skill folders,
  sessiontower's cache directory, or symlink/reparse targets are rejected.
- **FR-015**: Secret masking (built-in patterns plus `relay.extra_secret_patterns`) MUST be
  applied uniformly before every truncation across `BRIEF.md`, `TRANSCRIPT.md`, opening
  messages, session names, `show --transcript`, steering notes, clipboard output, and exported
  Markdown files so no truncation boundary (`100`-char title, `160`-char footprint, `200`-char
  tool bullet, `300`/`1,000`-char note, `1,200`-char opening goal, or turn body cuts) leaks a
  partial secret token. Title provenance MUST be checked consistently across all title
  consumers: recover and mask the unclipped first user prompt only when the cached title
  matches the clipped first-prompt prefix (preserving distinct custom 200-char user titles,
  and falling back to the short session ID if the transcript cannot be read for a potentially
  clipped title). The TUI steering-note editor accepts up to `4,096` raw input chars and MUST
  reject typing or pasting beyond `4,096` chars (leaving the draft unchanged rather than
  pre-cutting a potential secret token), while CLI `--note` masks the full unclipped argument
  before cutting to `1,000` / `300` chars. `masked_secrets` counts MUST be reported strictly
  per artifact (`BRIEF.md` counts replacements inside `BRIEF.md`; `TRANSCRIPT.md` counts
  replacements inside `TRANSCRIPT.md`; `bundle.json` reports total distinct replacements across
  the bundle without double-counting shared turns; exports report replacements inside the
  exported text).
- **FR-016**: All new user-facing strings (TUI labels, notices, errors, CLI help, and opening
  messages) MUST be shipped completely across all five supported languages (`en`, `ko`, `ja`,
  `zh`, `es`), and screen-reader mode MUST offer equivalent numbered/prompted access to steering,
  slice, folder override, and export actions without redraws.
- **FR-017**: `sessiontower relay` MUST serve as the single unified CLI entry point (mutually
  exclusive destination flags `--to <agent>`, `--copy`, `--output [path]`, plus `--clean`).
  `sessiontower show <ref> --transcript` gains optional mutually exclusive `--last <N>` and
  `--from-turn <N>` (`N >= 1`). Existing `v0.1.0` CLI commands, exit codes, and JSON schema v1
  fields MUST remain backward compatible; new machine-readable fields and `--json` outputs MUST
  be strictly additive.
- **FR-018**: Source agent stores MUST remain strictly read-only, no third-party logos or icons
  may be added, and TUI startup/preview/animation budgets (Constitution Principle IV) MUST NOT
  regress (all bundle I/O runs only when a relay or export is triggered, never during list scan
  or frame rendering). Upgrading from `v0.1.0` to `v0.2.0` triggers one honest session and brief
  cache rebuild due to new top-level configuration; subsequent handoff-only updates preserve
  warm caches.

### Key Entities

- **HandoffBundle**: A unique owner-only staged directory containing `BRIEF.md`, `TRANSCRIPT.md`
  (with numbered `Turn #N` headers), and minimal metadata (bundle ID, creation timestamp, source
  session reference, staging mode, masked count, slice spec) used for deterministic lookup,
  verification, and expiry cleanup (`root_dir` is recorded in `HandoffRegistry`).
- **HandoffRegistry**: A small local state file tracking staged bundle paths, roots, creation
  timestamps, and bundle metadata digests across all visited workspaces so expired bundles are
  swept automatically even for folders the user does not reopen.
- **HandoffBrief**: The Tier-1 structured Markdown payload (`<= 24,000` characters) combining
  session metadata, optional steering note, opening user goal, deterministic file/tool trail
  (up to `30` unique entries), selected recent exchanges (with `Turn #N` truncation pointers for
  oversized turns), omission notice, and pointer to `TRANSCRIPT.md`.
- **HandoffSlice**: The user-selected portion of a session's turns (`smart`, `last(N)`,
  `from_turn(N)`, or `full`; TUI preset cycle: `smart` -> `last 5` -> `last 15` -> `last 30` ->
  `from Preview top turn` -> `full`) applied consistently across bundle generation, clipboard
  copy, and file export.
- **SteeringNote**: An optional user-supplied instruction appended to the handoff brief, export,
  and opening message after secret masking and length safety checks.
- **HandoffExport**: A single self-contained Markdown rendering tailored for clipboard pasting
  (size-capped with oldest-middle omission) or standalone file saving (full selected slice).

## Success Criteria *(mandatory)*

### Measurable Outcomes

- **SC-001**: Automated core/bundle assertions confirm workspace-local bundle generation with
  zero external-home path references inside initial `BRIEF.md` prompts; separately, a manual
  3-agent sandbox execution matrix (Claude Code, Codex CLI, and Antigravity CLI) confirms `0`
  external-home permission failures when loading initial handoff context from a staged
  workspace bundle (baseline: permission denials or bypass prompts when invoking commands that
  read external agent stores).
- **SC-002**: Validated on fixtures of `200+` turns / `5+` transcript pages (`ceil(chars /
  20,000)` baseline pages), automated core/bundle checks confirm `BRIEF.md` carries metadata,
  steering note, opening goal (unless the first user turn is present untruncated), touched-file
  trail, and latest exchanges within `24,000` chars; the manual 3-agent sandbox matrix confirms
  the receiving agent obtains initial context in `1` file read (`BRIEF.md`) before its first
  continuation response.
- **SC-003**: Default handoff speed stays at `<= 2` keypresses (`Tab -> 1..3`) with zero added
  modal steps when optional controls are untouched.
- **SC-004**: Exporting a session to clipboard or Markdown file takes `1` keystroke inside the
  open Relay Picker (`c` or `e`; `2` from the main list via `Tab -> c/e`) or `1` CLI command,
  and file export completes in under `250 ms` (release-mode median of `5` runs on a `< 10 MiB`,
  `~8 MiB`, synthetic transcript, measured from session read/parse through masking, rendering,
  and file write completion, excluding external OS clipboard IPC).
- **SC-005**: After staging a bundle inside any clean Git repository (standard repo or worktree,
  including exclude-failure `UserTemp` fallback), `git status --porcelain` remains byte-for-byte
  empty and `.gitignore` is unchanged.
- **SC-006**: 100% of injected test secret patterns placed in fields actually included in each
  output (titles, folders, turns, tool lines, and steering notes, including values straddling
  handoff truncation boundaries) appear as `[secret masked]` across `BRIEF.md`, `TRANSCRIPT.md`,
  opening message, clipboard output, and exported Markdown files, while excluded or truncated
  fields expose zero raw or partial secret tokens, with explicit per-artifact `masked_secrets`
  counts.
- **SC-007**: With 1,000 warm-cached sessions, TUI first interactive frame stays `<= 50 ms`,
  cached preview stays `<= 30 ms`, and full Picker frame rendering (including post-`c`/`e`
  status transitions across all 5 locales) stays `<= 5 ms` (not cards-only). One-time
  `v0.1.0 -> v0.2.0` cache rebuild is expected on upgrade; subsequent handoff-only updates
  preserve warm caches.

## Assumptions

- **Existing agent set**: `002-relay-handoff` targets Claude Code, Codex CLI, and Antigravity
  CLI (`agy` already covers the user's Gemini CLI workflow). Adding unverified third-party
  adapters (OpenCode, Aider, etc.) is deferred to a future specification after local format
  verification.
- **Deterministic extraction only**: Per Constitution `v1.1.0` Principle V, `sessiontower` never
  invokes cloud or local LLMs, performs zero network requests, and confines persistent caches
  under `cache_dir` strictly to agent-store data. Semantic continuation summaries remain the
  receiving agent's responsibility upon reading `BRIEF.md`.
- **Defaults and contracts**: `BRIEF.md` cap (`24,000` chars) is fixed. Configurable defaults
  in `config.toml` (retention `24` hours and `20` per root, default brief turn count `8`, and
  clipboard cap `32,000` chars) are defined canonically in `FR-005`, `FR-007`, and
  `contracts/config.md`. Exact modal keycap letters are defined in `contracts/keys.md`.
- **Previous spec compatibility**: Existing `v0.1.0` contracts in `specs/001-session-relay/`
  remain valid unless explicitly extended in `specs/002-relay-handoff/contracts/`.
