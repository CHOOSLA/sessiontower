# CLI Contract (`agent-relay`, JSON schema v1)

Every command that produces data accepts `--json` (machine output, stable within a MAJOR
version). Human output may change freely. Errors go to stderr; JSON errors are
`{"error": {"code": "...", "message": "..."}}`.

Global options: `--screen-reader` (plain line-by-line front-end instead of the TUI, research
R17), `--lang <tag>` (overrides `ui.language` for this run), `--after-exit shell|close`
(overrides `launch.after_exit` for this run; popup and shell-widget integrations pass
`close`). JSON output and keys are never translated; human output follows the interface
language. TUI keys: [keys.md](keys.md).

Secret masking (FR-018, research R15) applies to every output another program or agent can
read: `list`, `search` and `show` in every form (`--json`, `--brief`, `--transcript`; titles,
`via_message`, turns) and the relay opening message. The TUI's own screen is not masked.

`<ref>` = `<agent>:<id-or-unique-prefix>` (e.g. `codex:019b2c4e`) or a bare id prefix unique
across agents.

| Command | Purpose | Exit codes |
|---------|---------|------------|
| `agent-relay` | Open the TUI (list → preview → resume / relay / new) | see below |
| `agent-relay list [--agent A]... [--limit N] [--cwd PATH] [--json]` | Sessions newest first; all of them unless `--limit` | 0 |
| `agent-relay search <query> [--agent A]... [--limit N] [--json]` | Same matching as the TUI filter (FR-003, research R13) | 0; 1 no match |
| `agent-relay show <ref> --brief [--last N]` | Preview brief (same as the TUI pane) | 0; 3 ref not found; 4 ambiguous |
| `agent-relay show <ref> --transcript [--page N]` | Cleaned transcript page (FR-016), ≤ 20,000 chars, footer `page i/n` + next command; used by relay | 0; 3/4; 7 page out of range |
| `agent-relay show <ref> --json` | Whole cleaned transcript as JSON (unpaged) | 0; 3/4 |
| `agent-relay resume <ref> [--print]` | Resume in original agent/folder; `--print` shows the command only | see below; 8 refused: diverged copies of the session (research R5) |
| `agent-relay relay <ref> --to <agent> [--print]` | Start target agent with the opening message; `--print` shows the command only | see below; 5 target not installed |
| `agent-relay new <agent> [--cwd PATH] [--print]` | Start a new session (FR-006) | see below; 5 not installed |
| `agent-relay integrate <wezterm\|tmux\|zellij\|kitty\|wt\|zsh\|bash\|fish\|pwsh>` | Print snippet | 0 |
| `agent-relay skill install [--agent A]... [--dry-run]` | Optional: create `agent-relay/` in agents' skill folders; relay does not need it. Writes only when the folder is absent, or when it holds this tool's marker file and its files are unchanged since this tool wrote them (upgrade). Never overwrites anything else. | 0; 6 folder exists and was not written by this tool, or was edited (nothing written; message says which) |
| `agent-relay doctor [--json]` | Agents found, roots, counts, skipped records, cache and state paths, timings of last launch | 0; 1 problems found |

**Exit codes of commands that start an agent** (`agent-relay`, `resume`, `relay`, `new`): the
tool's own codes (2 no agents found, 3, 4, 5, 8) are returned only when it fails before an agent
starts. Once an agent has started, the process exit code is that of the agent, or of the shell
left behind when `after_exit = shell`; callers must not interpret it as a tool error.

The MCP server (`agent-relay mcp`) is a follow-up after v1 and not part of this contract.

## JSON shapes

`list`:

```json
{"version": 1, "sessions": [
  {"agent": "codex", "id": "019b2c4e-…", "title": "Fix login redirect",
   "cwd": "/home/u/app", "first_at": "2026-12-07T07:21:00Z", "last_at": "2026-12-07T09:46:00Z",
   "user_turns": 18, "transcript": "/home/u/.codex/sessions/…jsonl", "warnings": 0}
]}
```

`search`: same as `list`, and each session also has `"via_message"` — the line of the user
message containing the most message-matched words when any query word matched only through
messages, otherwise `null`.

`show --json`:

```json
{"version": 1, "session": { …as in list… },
 "turns": [{"role": "user", "at": "…", "text": "…"}, {"role": "assistant", "at": "…", "text": "…"},
           {"role": "tool", "at": "…", "text": "Edit: src/main.rs"}]}
```

`doctor --json`: `{"version":1,"agents":[{"id","installed","root","sessions","warnings","skill_installed"}],"cache":{"path","entries","bytes"},"state":{"path"},"last_launch":{"first_frame_ms","refresh_ms","preview_cached_max_ms","preview_first_max_ms","preview_first_bytes","animation_frame_max_ms","rss_idle_mb"}}`

These are read from `LaunchStats` in the state directory (data-model), written by the TUI at
exit, so `doctor` and CI can check the Constitution IV budgets, SC-002 and SC-005.

## Relay opening message (text contract)

```
[agent-relay] Continue my <source-agent> conversation "<title>" (<short-id>, folder: <cwd>).
Load it first by running: <abs-path>/agent-relay show <agent>:<id> --transcript
It prints the conversation in pages; read every page (each page ends with the command for the next).
Then tell me in a few lines what was decided and what is next, and continue from there.
If you cannot run the command, say so instead of guessing.
```

Rules:

- Contains no transcript body (only the masked title); total length ≤ 1,200 characters
  (research R6).
- `<abs-path>` is this binary's absolute path with forward slashes, so the command works in
  the agent's bash, PowerShell or cmd shell.
- The fixed lines are the Fluent message `relay-opening` in the interface language
  (research R16); the English text above is the source string.
- The card picker shows one footer line before a choice is made:
  `<target> will read this conversation (secrets in known formats are masked)` (FR-018).
- Transcript page format (`show --transcript`): a header with agent, title, folder, time span,
  turn count and number of masked secrets on page 1; turns as `### <role> · <time>` followed
  by text, tool calls as one line `· <tool>: <target>`; footer
  `— page i/n — next: <abs-path>/agent-relay show <agent>:<id> --transcript --page <i+1>`
  (last page: `— page n/n — end —`).
