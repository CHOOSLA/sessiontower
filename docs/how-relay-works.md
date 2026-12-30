# How relay works

```text
  1. Pick any session          2. Press Tab (optional n/s/d/c/e)    3. Target reads BRIEF.md once
 +--------------------+       +----------------------------------+       +---------------------------+
 | Claude / Codex /   |  -->  | 1..3 launch target (2-key fast   |  -->  | .sessiontower/handoff/    |
 | Antigravity (local)|       | path), or c copy / e export      |       | <id>/BRIEF.md +           |
 +--------------------+       +----------------------------------+       | TRANSCRIPT.md (masked)    |
                                                                         +---------------------------+
```

## Two-tier handoff bundles

When you relay a session, `sessiontower` stages a sandbox-friendly bundle inside the target workspace at `.sessiontower/handoff/<bundle-id>/`:

- `BRIEF.md`: capped at 24,000 characters, read once by the target agent to pick up context immediately.
- `TRANSCRIPT.md`: full masked history for on-demand lookup if the agent needs earlier details.
- `bundle.json`: SHA-256 integrity hashes and bundle metadata.

Safety and cleanup behavior:
- **Git hygiene**: `.sessiontower/` is added to `.git/info/exclude` without ever touching tracked `.gitignore` files.
- **Permissions**: owner-only permissions (`0700`/`0600` on Unix; verified-private ACL inheritance preserving Windows sandbox capability SIDs on Windows, with strict `D:P` fallback on non-private roots).
- **Automatic cleanup**: bundles are tracked in a locked registry and expire automatically after 24 hours (configurable via `relay.bundle_ttl_hours`), or immediately with `sessiontower relay --clean`.
- **Clean fallbacks**: when a workspace is read-only or unavailable, `sessiontower` falls back to a user temp directory or to the legacy `show <ref> --transcript` paged command mode (`--no-bundle`), splitting output into pages of at most 20,000 characters.
- **No fragile format conversion**: `sessiontower` never writes undocumented session files into another agent's store, and never edits or deletes your original sessions.

## Secret masking

Known credential formats (API keys, access tokens, private keys, `password=` assignments) are replaced with `[secret masked]` before truncating titles, footprints, notes, briefs, transcripts, clipboard copies, or file exports.

Masking reduces accidental exposure but cannot catch unrecognised formats. Run `sessiontower relay <ref> --to <agent> --print` and `sessiontower show <ref> --transcript` to review sensitive conversations before relaying, and add custom regexes with `relay.extra_secret_patterns` in `config.toml`. The TUI screen itself is not masked.

## Safe folder relocation (`Enter`)

If a Claude Code project folder was moved or renamed, `sessiontower` writes a byte-identical copy only when the target path is empty (or extends an older prefix copy), and refuses to overwrite diverged histories.

## Supported agents

| Agent | ID | Default store | Override order | Resume (`Enter`) | Relay (`Tab`) | Optional skill path |
|-------|----|---------------|----------------|------------------|---------------|---------------------|
| Claude Code | `claude` | `~/.claude` | `agents.claude.root`, `CLAUDE_CONFIG_DIR`, default | yes (incl. safe folder relocation) | source and target | `<agent root>/skills/sessiontower/` |
| Codex CLI | `codex` | `~/.codex` | `agents.codex.root`, `CODEX_HOME`, default | yes | source and target | `<agent root>/skills/sessiontower/` |
| Antigravity CLI | `agy` | `~/.gemini/antigravity-cli` | `agents.agy.root`, default | yes | source and target | `~/.gemini/config/skills/sessiontower/` |

Disable any agent with `enabled = false` under `[agents.<id>]`, or override `resume`, `start`, `new`, `color`, `glyph`, `art`, or `skills` in `config.toml`.
