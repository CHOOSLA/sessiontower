<!--
Sync Impact Report
- Version change: 1.0.1 -> 1.1.0 (MINOR: Principle V extended for local handoff/export)
- Modified principles: V. Local Only (explicitly permits user-initiated Copy/Export of
  secret-masked handoff documents to user-owned local files, local OS clipboard with Windows
  history/cloud exclusion formats, interactive terminal OSC 52 escape sequences on the active
  terminal stream, and owner-only auto-expiring masked workspace/temp handoff bundles; states
  explicitly that persistent caches under cache_dir remain strictly agent-store-only)
- Added sections: none
- Removed sections: none
- Templates requiring updates: none
- Follow-up TODOs: none
-->

# sessiontower Constitution

## Core Principles

### I. One Binary, Any Terminal

The product MUST ship as a single self-contained executable per platform. A user who has
none of Python, Node, fzf, tmux or a specific terminal emulator MUST still be able to list,
preview, resume and hand off sessions. Terminal emulators, multiplexers, shells and editors
are reached through optional integration snippets that only call the binary; no core feature
may exist only inside one integration.

Rationale: the reach of a tool like fzf, zoxide or atuin comes from "install one thing, works
everywhere". A WezTerm-only or desktop-app-only product excludes most of its audience.

### II. Agent Data Is Read-Only

The tool MUST NOT modify, rewrite, truncate or delete any transcript, index or settings file
that belongs to a coding agent. When an agent can only resume a session from a specific
location, the tool MAY place a byte-identical copy there, MUST NOT overwrite a copy that is
ahead of or diverged from the source, and MUST tell the user it did so.

Rationale: session history is the user's work record. A browsing tool that can lose it will
not be trusted, and agent vendors change their storage without notice.

### III. Adapters Are Isolated and Fixture-Tested

Each agent (Claude Code, Codex CLI, Antigravity CLI, and any later one) MUST be supported by
one adapter that owns discovery, parsing and the resume/start commands for that agent. Every
adapter MUST ship with anonymised real-format fixture transcripts covering each format version
it claims to support, and the test suite MUST fail when a fixture stops parsing to the
expected result. Unknown record types MUST be skipped and counted, never crash the listing.

Rationale: none of the agents document their transcript formats. Format drift is the main
long-term risk, so it must be detected by tests, not by users.

### IV. Instant by Budget

Measured on a machine with 1,000 sessions across all agents and a warm cache:
first interactive frame ≤ 50 ms after launch, preview of an already-seen session ≤ 30 ms,
animation frames ≤ 5 ms. Stale cached data MAY be shown first if fresh data replaces it in
place without moving the user's selection. A change that breaks a budget MUST NOT merge
without a recorded justification.

Rationale: the project exists because opening several agent desktop apps is heavy and slow.
Being slow would remove the reason to use it.

### V. Local Only

The tool MUST NOT make network requests, collect telemetry, invoke cloud or local LLMs, or
transmit transcript content in the background. Handoff passes context to another locally
installed agent only. Persistent caches under the user's cache directory (`cache_dir`) remain
strictly agent-store-only and contain nothing that is not already on disk in the agents' own
stores.

The following user-initiated local operations are explicitly permitted when secret masking is
applied first:

- Copy/Export of secret-masked handoff documents to user-owned local files;
- writing secret-masked handoff text to the local OS clipboard (setting Windows history and
  cloud-sync exclusion formats);
- emitting interactive terminal OSC 52 escape sequences on the active terminal stream when
  requested by the user in an interactive terminal session; and
- staging owner-only (`0700`/`0600` on Unix; user-profile ACL-safe temp directory on Windows)
  auto-expiring masked workspace or temporary handoff bundles tracked for cleanup.

Rationale: transcripts contain code, credentials and personal context. Users must be able to
adopt the tool without a security review, and any user-requested local export or handoff
artifact stays masked, owner-scoped, and strictly on the user's machine.

### VI. One Core, Many Front-Ends

Session discovery, parsing, summarising and handoff logic MUST live in one library with a
stable machine-readable CLI (`--json`). The TUI, agent skills, an optional MCP server and
editor or terminal integrations MUST consume that contract instead of re-implementing
parsing. A second implementation of any agent's format in another language is prohibited.

Rationale: two parsers drift apart and show users different session lists.

### VII. No Borrowed Brands

The repository and release artifacts MUST NOT contain third-party mascots, logos or icons
(e.g. Anthropic's Clawd, OpenAI's logo, Google's Antigravity icon). Agents are identified by
name and user-configurable colour and glyph. Users MAY supply their own art via configuration.

Rationale: trademark and licence safety for a public project.

## Platform & Distribution Constraints

- Language: Rust (stable toolchain). Terminal I/O via crossterm; TUI via ratatui.
- Tier-1 targets: Windows x86_64, macOS aarch64 and x86_64, Linux x86_64 and aarch64 (musl).
- Release channels: GitHub Releases with checksums, Homebrew tap, Scoop bucket, winget,
  `cargo install`, and a one-line install script. Built by CI, never by hand.
- Configuration is one optional TOML file; with no config file the tool MUST work with
  defaults for every agent it detects.
- Agent locations MUST honour each agent's own environment overrides
  (e.g. `CODEX_HOME`) before defaults.

## Development Workflow & Quality Gates

- Every adapter change includes or updates fixtures (Principle III).
- CI runs on all tier-1 targets: unit tests, fixture tests, and a performance check against
  the budgets in Principle IV using a generated 1,000-session corpus.
- The `--json` contract is versioned; breaking it requires a MAJOR release and a migration
  note for skill/integration authors.
- Integrations are tested by at least a smoke test that the snippet invokes the binary with
  valid arguments.

## Governance

This constitution supersedes other practice documents in the repository. Specs, plans and
reviews MUST check conformance with the principles above; any deviation MUST be listed in the
plan's Complexity Tracking table with the reason and the simpler alternative rejected.
Amendments are made by pull request that updates this file, bumps the version by semantic
rules (MAJOR: principle removed or redefined; MINOR: principle or section added; PATCH:
wording), and updates dependent templates if affected.

**Version**: 1.1.0 | **Ratified**: 2026-12-09 | **Last Amended**: 2026-12-30
