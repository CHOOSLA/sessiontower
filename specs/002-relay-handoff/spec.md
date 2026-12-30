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
- Q: How are staged bundles secured, excluded, and cleaned? -> A: Private owner-only bundles
  inside the target workspace (or a verified private temporary folder), local-only repository
  ignore rules, a locked local tracking registry, safe non-recursive removal, automatic sweeps
  with a grace window, and manual cleanup (see `FR-002`, `FR-003`, `FR-007`; exact paths and
  rules live in `research.md` and `contracts/bundle.md`).
- Q: How are brief, clipboard, and remote-terminal size caps structured? -> A: Tier-1 `BRIEF.md`
  cap with proportional section scaling; separate clipboard character limit and remote-terminal
  transfer byte limit; lossless `TRANSCRIPT.md` and file export (see `FR-005`, `FR-012`,
  `FR-013`, `FR-014`).
- Q: What command-line surface exposes all modes? -> A: A single unified `sessiontower relay`
  command with backward-compatible structured output extensions and turn-range flags for
  bundle-less viewing (see `FR-004`, `FR-017`; exact syntax in `contracts/cli.md`).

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

When the target folder is inside a source-control repository, the tool keeps the repository
working tree clean by adding a local-only ignore entry without ever changing the project's
shared ignore file (if that local rule cannot be safely updated, staging falls back to a
private temporary folder with a warning). Bundle folders and files are created from the start
with owner-only privacy protections on every supported operating system (never altering the
system temporary root's own permissions, and falling back immediately if private access cannot
be guaranteed) and tracked in a lock-serialized local registry so expired verified bundles are
swept non-recursively across previously visited folders during normal runs, health checks, and
manual cleanup. The target agent opens with a short message pointing straight to `BRIEF.md`
first and noting that `TRANSCRIPT.md` is available in the same folder only if deeper history
is needed.

**Why this priority**: This directly removes the two biggest real-world failure modes of `v0.1.0`
relay (sandbox permission errors and multi-page context overload) while keeping the instant
two-keypress interaction unchanged.

**Independent Test**: On a multi-page session inside a clean repository, trigger a relay to a
target agent running in a workspace-scoped sandbox. Confirm the agent reads `BRIEF.md` in one
step with zero external-home permission prompts, answers what was decided and what comes next,
leaves the repository status completely clean, and retains `TRANSCRIPT.md` alongside it.

**Acceptance Scenarios**:

1. **Given** a multi-page session and a writable target repository, **When** the user relays
   it with default options, **Then** `.sessiontower/handoff/<bundle-id>/BRIEF.md` and
   `TRANSCRIPT.md` are created, all known secret formats in both files are masked, and the
   repository shows no new untracked or modified entries.
2. **Given** a target agent started with the relayed opening message, **When** it loads the
   session context, **Then** it reads `BRIEF.md` directly inside its workspace without invoking
   commands that read external agent home folders, and only consults `TRANSCRIPT.md` on demand.
3. **Given** the target workspace is read-only, missing, inside a protected agent store, or a
   repository whose local ignore rules cannot be safely updated, **When** the user relays a
   session, **Then** the tool falls back gracefully to a verified user-private temporary handoff
   location (`UserTemp`), or to bundle-less command-based relay (`CommandFallback`) preserving
   any steering note and explicit turn slice when no writable location exists, and informs the
   user concisely.
4. **Given** expired bundles (> 24 hours) or excess bundles (> 20 per root) exist in the current
   workspace or in another previously visited folder recorded in the local handoff registry,
   **When** a relay or health check runs, **Then** expired or oldest excess verified bundles
   older than the 60-second launch grace window are removed non-recursively across tracked
   roots (note: live target agent sessions are not process-tracked; automatic sweeps protect
   bundles within the 60-second grace window and unexpired bundles within the retention window
   and per-root cap) without deleting unknown files or anything outside the tool's own verified
   handoff roots.
   **And When** manual cleanup runs explicitly, **Then** all tracked verified handoff bundles
   across all roots are removed immediately regardless of age (zero verified bundles
   remaining), while any unverified or foreign entries are preserved and reported.
5. **Given** a repository with a clean shared ignore file, **When** a bundle is staged,
   **Then** the shared ignore file is never modified; only the repository's local-only ignore
   rules are updated idempotently to hide the tool's handoff folder (never using a root-only
   shortcut that misses nested subfolders), or staging falls back to `UserTemp` with a warning
   if a safe update fails.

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
   session-folder mode encounters a missing or absent recorded folder, launch falls back to the
   user's home folder with a brief notice while staging uses `UserTemp`, never polluting the
   home folder.)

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
3. **Given** a headless or remote terminal environment where no desktop clipboard is available,
   **When** the user triggers clipboard copy in an interactive terminal (neither structured
   machine output nor screen-reader mode), **Then** the tool attempts remote-terminal
   clipboard transfer only when the encoded payload fits within `74,994` raw bytes (best-effort
   delivery) and otherwise falls back automatically to saving a unique local file. When
   structured machine output or screen-reader mode is active without a local clipboard, remote
   terminal transfer sequences are never emitted and copy falls straight to saving a fallback
   file (headless copy exits with code `12` and reports the saved path plus an error detail;
   exact schema in `contracts/cli.md`).
4. **Given** the user triggers Markdown file export, **When** no custom path is provided (or an
   explicit destination is provided), **Then** a self-contained secret-masked Markdown document
   containing the full selected slice is written cleanly without leaving partial files or
   overwriting any existing file: default exports pick a unique filename, explicit existing
   paths fail safely (exit `1`), and destinations inside source-control metadata, agent stores
   or skill folders, the tool's internal cache, or redirected links are rejected.

---

### User Story 4 - Script and skill parity via unified command-line surface (Priority: P3)

Automation scripts, editor plugins, and the companion agent skill can stage two-tier bundles,
pass steering notes and turn slices, override target folders, copy or export portable handoff
documents, and clean stale bundles through one unified `sessiontower relay` command surface
with backward-compatible structured output extensions and without invoking the full-screen
interface (exact flags and schemas live in `contracts/cli.md`).

**Why this priority**: Keeping one core and one symmetric command surface behind both the `Tab`
picker hub and the machine-readable command line aligns with Constitution Principle VI and
enables headless testing and agent-to-agent automation.

**Independent Test**: Invoke the unified relay command across staging, copy, file export,
preview dry-run, bundle-less, cleanup, and structured output modes against fixture sessions;
verify the staged `BRIEF.md` and `TRANSCRIPT.md` match interactive output byte-for-byte for
the same options, verify manual cleanup removes all tracked verified bundles regardless of age
(preserving any unverified entries), verify bundle-less transcript slicing preserves turn
ranges across pages, and verify existing `v0.1.0` commands remain backward compatible.

**Acceptance Scenarios**:

1. **Given** an existing `v0.1.0` script calls the relay or transcript commands, **When** run
   on the updated binary, **Then** it continues to succeed with compatible exit codes and
   backward-compatible structured output (additive fields only).
2. **Given** a user invokes a dry-run relay with optional note, slice, or folder overrides,
   **When** run, **Then** the tool composes the exact same bundle and command contract used by
   the interactive picker without launching an agent or modifying repository ignore rules.
3. **Given** a user requests structured output for copy, file export, or cleanup, **When** run,
   **Then** the output includes metadata such as bundle location, document paths, masked secret
   count, omission counts, cleaned bundle count, or export path.

---

### Edge Cases

- **Read-only, missing, or protected target folder**: Staging refuses targets inside any
  configured, disabled, or discovered agent store or skill folder, inside the tool's internal
  cache, or through redirected links. When session-folder mode has a missing or absent
  recorded folder, launch falls back to the user's home folder with a brief notice while
  staging uses `UserTemp` (never creating a handoff folder inside the home root). If
  `UserTemp` also fails or cannot guarantee owner-only access, fall back to `CommandFallback`
  preserving the steering note (masked inline, `<= 300` chars) and explicit turn slice.
- **Linked worktrees, sub-repositories, and ignore-rule failures**: When a repository links
  its metadata to an external folder, verify repository ownership conservatively without
  following redirected links, crossing unrelated folders, or touching agent stores, skill
  folders, or the internal cache. If ownership, ignore safety, or higher-priority ignore
  negation rules are uncertain inside a detected repository, stage in `UserTemp` with a
  warning so the working tree stays clean (`SC-005`).
- **Non-repository working folders**: Never initialize a repository; still stage inside the
  workspace handoff folder and rely on automatic expiry cleanup.
- **Concurrent relays, corrupt registry, and sweeps**: Each bundle uses a unique identifier,
  registry updates serialize on a local lock file, temporary read or lock errors leave the
  existing registry untouched and roll back any new bundle to `CommandFallback` (warning
  explicitly if rollback partially fails), and corrupt registries create a mandatory
  non-overwriting backup before resetting (preserving the original if backup fails) and
  recover verified existing bundles for expiry tracking, reporting backup counts during health
  checks. Automatic sweeps skip bundles newer than `60` seconds.
- **Foreign or modified files in a bundle folder**: Safe non-recursive deletion never
  recursively removes directories; any entry failing metadata or content-integrity checks or
  containing unexpected or user-modified files is preserved and reported as unverified.
- **Existing export destination**: Both default and explicit file exports use non-overwriting
  creation. An explicit existing path fails safely (exit `1`) rather than overwriting user
  files.
- **Oversized single turn or multi-megabyte transcript**: `BRIEF.md` and Clipboard enforce
  proportional section caps so the newest exchange and opening goal remain readable even when
  one tool output or pasted log is hundreds of kilobytes; `TRANSCRIPT.md` and File export keep
  the complete cleaned, masked selected slice.
- **Sessions with zero assistant replies or empty titles**: Valid `BRIEF.md` and `TRANSCRIPT.md`
  are still produced with localized untitled labels and graceful omission of empty sections.
- **Secrets in titles, folder paths, tool lines, or steering notes**: Secret masking runs
  before every truncation across every text field written to `BRIEF.md`, `TRANSCRIPT.md`, the
  opening message, the clipboard, and exported Markdown files so no cut boundary splits or
  leaks a partial secret token.
- **Interrupted or failed target launch**: The staged bundle stays subject to normal expiry
  and count cleanup (and can be removed explicitly via manual cleanup), leaving no orphan
  files outside verified handoff roots.
- **Special characters / spaces / Unicode in paths**: Paths passed inside the opening message
  handle spaces, CJK characters, and platform path separators safely without shell-injection
  hazards or broken quotes.
- **Unmodified existing behavior**: Source agent stores are never modified; `resume` and
  default transcript viewing stay untouched in safety guarantees.

## Requirements *(mandatory)*

### Functional Requirements

- **FR-001**: System MUST support generating a two-tier, secret-masked handoff bundle composed of
  `BRIEF.md` (Tier 1 primary context) and `TRANSCRIPT.md` (Tier 2 full cleaned history on demand)
  for any session belonging to Claude Code, Codex CLI, or Antigravity CLI.
- **FR-002**: By default, relay MUST stage the bundle inside the target working directory
  with creation-time owner-only access protections across every supported operating system
  (never altering the system temporary folder's own permissions; verifying pre-existing
  app-owned handoff folders for owner-only non-inherited access and falling back immediately
  to a private app-state temp folder and then `CommandFallback` if private access cannot be
  guaranteed; platform mechanisms live in `research.md` R1). Protected forbidden roots (all
  configured, disabled, and discovered agent stores and skill folders, plus the tool's
  internal cache) MUST be kept separate from candidate write targets (workspace, temp handoff
  folder, local repository ignore file, exports, and the local state folder holding registry
  and lock files), and every candidate write target (including redirected-link checks) MUST
  be rejected if it falls inside a protected root.
- **FR-003**: When staging inside a source-control repository (including linked worktrees,
  sub-repositories, and external common metadata folders where ownership is conservatively
  verified), the system MUST idempotently hide the handoff folder via local-only ignore rules
  (never modifying the shared ignore file, and never substituting a root-only shortcut that
  misses nested subfolders). If ownership or local ignore rules cannot be safely verified
  inside a detected repository (or a higher-priority ignore rule may negate hiding), the
  system MUST stage the bundle in `UserTemp` with a warning so the working tree stays clean.
  (Exact resolution algorithm lives in `research.md` R2.)
- **FR-004**: When session-folder mode has a missing or absent recorded folder, launch MUST
  fall back to the user's home folder with a brief notice while staging uses `UserTemp`
  (never creating a handoff folder inside the home root). When staging is disabled or fails
  across both workspace and `UserTemp` (including when registry persistence fails and rolls
  back the new bundle), the system MUST fall back to bundle-less command-based relay
  (`CommandFallback`) while preserving both the steering note and turn slice:
  - Bundle-less transcript viewing accepts optional mutually exclusive recent-turn or
    starting-turn limits (`N >= 1`), preserving the active turn slice in every continuation
    page footer.
  - Both the initial load command and every continuation page footer MUST apply the same
    session-reference validation and quoting policy (keeping standard references unchanged for
    `v0.1.0` compatibility, quoting safe whitespace/punctuation, and refusing unsafe control
    or injection characters with exit `10`).
  - Default smart mode with no steering note stays identical to `v0.1.0`; explicit turn
    limits append to the load command (full mode already reads all turns).
  - Steering notes are embedded masked inline (`<= 300` chars; cut cleanly at `300` chars with
    ellipsis and a 1-line warning if longer in bundle-less mode).
- **FR-005**: `BRIEF.md` MUST be generated deterministically and locally with zero network or
  LLM calls, distinguishing requested slice from rendered included turns. Full mode MUST remain
  lossless in `TRANSCRIPT.md` and File export; capped payloads enforce hard limits (`BRIEF.md`:
  fixed `24,000` chars; Clipboard: configurable, default `32,000`, valid `4,000..=200,000`).
  Section caps MUST scale proportionally as note `<= min(1,000, cap/5)`, goal
  `<= min(1,200, cap/5)`, tool/file trail `<= min(3,200, cap/4)`, and metadata plus banners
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
  timestamp, and metadata integrity digest in the local handoff registry, serializing all
  registry updates with an advisory lock file in the local state folder. Temporary read or lock
  errors MUST leave the existing registry untouched and roll back any newly staged bundle to
  `CommandFallback` (emitting an explicit warning if rollback partially fails). Corruption
  errors MUST create a mandatory non-overwriting backup before resetting (leaving the original
  file untouched if backup fails), then attempt verified salvage from the corrupt file and
  deterministic handoff roots so existing bundles remain tracked, reporting backup counts
  during health checks. Cleanup MUST NEVER recursively delete bundle folders and MUST re-check
  protected-path safety immediately before deletion. Only verified bundles (validated bundle
  identifier format, direct child of its recorded root, unchanged non-redirected ancestors,
  preserved file identity through removal, intact metadata `<= 64 KiB` matching the registry
  digest plus version, identifier, timestamp, staging mode, and content digests for both
  documents, containing ONLY the three bundle files) may be deleted by removing `BRIEF.md` and
  `TRANSCRIPT.md` first and the metadata file last (keeping metadata and the registry entry
  intact for retry if partial removal fails), followed by non-recursive removal of empty
  bundle/parent folders; unknown, replaced, or user-modified files MUST be preserved and
  reported as unverified. Live target agent sessions are not process-tracked; automatic sweeps
  during relays and health checks enforce retention (`24` hours) and per-root cap (`20`) while
  skipping bundles newer than `60` seconds (launch grace window) and never blocking the `50 ms`
  first interactive frame. Manual cleanup MUST remove all verified tracked bundles immediately
  on explicit user invocation regardless of age (preserving unverified or user-modified entries).
  (Exact deletion, digest, and backup algorithms live in `research.md` R3.)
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
  or via command line, honoring any active steering note and slice selection. On Windows,
  native clipboard writes MUST include OS clipboard history and cloud-sync exclusion flags so
  handoff text is not persisted in clipboard history or synced across devices; if setting any
  privacy exclusion flag fails, native copy MUST abort without reporting confirmed delivery and
  fall back to remote-terminal transfer or file fallback. When running inside a remote terminal
  session on any operating system, local desktop clipboards MUST be skipped in favor of
  interactive remote-terminal transfer or file fallback. Production builds and contracts MUST
  contain zero test-only clipboard overrides (details in `contracts/cli.md` and `research.md`
  R6).
- **FR-012**: Clipboard export MUST enforce a configurable paste-friendly character cap
  (default `32,000`, valid `4,000..=200,000`) separate from the remote-terminal transfer limit
  (`74,994` raw bytes; exact encoding details in `research.md` R6). Proportional section caps
  (`FR-005`) preserve header, steering note, opening goal, deterministic file/tool trail, and
  newest turns while clearly stating how many older turns were omitted.
- **FR-013**: Delivery outcomes MUST be clearly distinguished as confirmed (native desktop
  clipboard), best-effort (remote-terminal clipboard transfer emitted), or saved-file (fallback
  file saved). When a native desktop clipboard is unavailable:
  - Remote-terminal transfer sequences MUST NEVER be emitted in structured machine output or
    screen-reader modes; those modes fall straight to saving a fallback file.
  - In interactive terminals, remote-terminal transfer is attempted only when the raw payload
    length is `<= 74,994` bytes; larger payloads fall back automatically to saving a file.
  - Headless command-line copy fallback exits with code `12`, emitting structured copy metadata
    and the saved path along with a clipboard-unavailable error detail (exact schemas in
    `contracts/cli.md`).
- **FR-014**: Users MUST be able to export a standalone, secret-masked Markdown handoff document
  from inside the unified `Tab` Relay Picker modal or via command line containing the full
  selected turn slice. Both default and explicit destinations MUST complete without leaving
  partial files on write failure or overwriting any existing file (exact algorithm in
  `research.md` R1): explicit existing paths fail safely (exit `1`), and targets inside
  source-control metadata, agent stores or skill folders, the tool's internal cache, or
  redirected links are rejected.
- **FR-015**: Secret masking (built-in patterns plus user-configured patterns) MUST be applied
  uniformly before every truncation across `BRIEF.md`, `TRANSCRIPT.md`, opening messages,
  session names, transcript views, steering notes, clipboard output, and exported Markdown
  files so no truncation boundary (`100`-char title, `160`-char footprint, `200`-char tool
  bullet, `300`/`1,000`-char note, `1,200`-char opening goal, or turn body cuts) leaks a
  partial secret token. Title provenance MUST be checked consistently across all title
  consumers: recover and mask the unclipped first user prompt only when the cached title
  matches the clipped first-prompt prefix (preserving distinct custom 200-char user titles,
  and falling back to the short session identifier if the transcript cannot be read for a
  potentially clipped title). The interactive steering-note editor accepts up to `4,096` raw
  input chars and MUST reject typing or pasting beyond `4,096` chars (leaving the draft
  unchanged rather than pre-cutting a potential secret token), while command-line notes mask
  the full unclipped input before cutting to `1,000` / `300` chars. Masked-secret counts MUST
  be reported strictly per artifact (`BRIEF.md` counts replacements inside `BRIEF.md`;
  `TRANSCRIPT.md` counts replacements inside `TRANSCRIPT.md`; bundle metadata reports total
  distinct replacements across the bundle without double-counting shared turns; exports report
  replacements inside the exported text).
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
- **SC-005**: After staging a bundle inside any clean repository (standard repository or linked
  worktree, including fallback when local ignore rules cannot be safely updated), the
  repository status remains completely clean and the shared ignore file is unchanged.
- **SC-006**: 100% of injected test secret patterns placed in fields actually included in each
  output (titles, folders, turns, tool lines, and steering notes, including values straddling
  handoff truncation boundaries) appear as `[secret masked]` across `BRIEF.md`, `TRANSCRIPT.md`,
  opening message, clipboard output, and exported Markdown files, while excluded or truncated
  fields expose zero raw or partial secret tokens, with explicit per-artifact masked-secret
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
  strictly to agent-store data. Semantic continuation summaries remain the receiving agent's
  responsibility upon reading `BRIEF.md`.
- **Defaults and contracts**: `BRIEF.md` cap (`24,000` chars) is fixed. Configurable defaults
  in `config.toml` (retention `24` hours and `20` per root, default brief turn count `8`, and
  clipboard cap `32,000` chars) are defined canonically in `FR-005`, `FR-007`, and
  `contracts/config.md`. Exact modal keycap letters are defined in `contracts/keys.md`.
- **Previous spec compatibility**: Existing `v0.1.0` contracts in `specs/001-session-relay/`
  remain valid unless explicitly extended in `specs/002-relay-handoff/contracts/`.
