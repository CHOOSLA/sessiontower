# CLI Contract (`agent-relay`, JSON schema v1)

All commands accept `--json` (machine output, stable within a MAJOR version) unless noted.
Global options: `--screen-reader` (plain line-by-line front-end instead of the TUI, research
R17), `--lang <tag>` (overrides `ui.language` for this run), `--after-exit shell|close`
(overrides `launch.after_exit` for this run; popup integrations pass `close`). JSON output and
keys are never translated; human output follows the interface language. TUI keys:
[keys.md](keys.md).

Secret masking (FR-018, research R15) applies to every output another program or agent can
read: `list`/`search`/`show` JSON (titles, `via_message`, turns), `show --transcript`, and the
relay opening message. The TUI's own screen is not masked.
Human output may change freely. Errors go to stderr; JSON errors are
`{"error": {"code": "...", "message": "..."}}`.

`<ref>` = `<agent>:<id-or-unique-prefix>` (e.g. `codex:019b2c4e`) or a bare id prefix unique
across agents.

| Command | Purpose | Exit codes |
|---------|---------|------------|
| `agent-relay` | Open the TUI (list → preview → resume / relay) | 0 launched or closed normally; 2 no agents found |
| `agent-relay list [--agent A]... [--limit N] [--cwd PATH] [--json]` | Sessions newest first | 0 |
| `agent-relay search <query> [--agent A]... [--limit N] [--json]` | Same matching as the TUI filter: fuzzy title/folder/agent, all-words match over user messages, `dir:<text>` (FR-003, research R13) | 0; 1 no match |
| `agent-relay show <ref> --brief [--last N]` | Preview brief (same as the TUI pane) | 0; 3 ref not found; 4 ambiguous |
| `agent-relay show <ref> --transcript [--page N]` | Cleaned transcript page (FR-016), ≤ 20,000 chars, footer `page i/n` + next command; used by relay | 0; 3/4; 7 page out of range |
| `agent-relay show <ref> --format json` | Whole cleaned transcript as JSON (unpaged) | 0; 3/4 |
| `agent-relay resume <ref> [--print]` | Resume in original agent/folder; `--print` shows the command only | agent's exit code; 3/4 |
| `agent-relay relay <ref> --to <agent> [--print]` | Start target agent with the opening message; `--print` shows the command only | agent's exit code; 3/4; 5 target not installed |
| `agent-relay new <agent> [--cwd PATH]` | Start a new session | agent's exit code |
| `agent-relay pick-target --src <agent> [--title T]` | Card picker only (compact text picker when the terminal is small); prints chosen agent | 0 chosen; 1 cancelled; 2 not a terminal |
| `agent-relay integrate <wezterm\|tmux\|zellij\|kitty\|wt\|zsh\|bash\|fish\|pwsh>` | Print snippet | 0 |
| `agent-relay skill install [--agent A]... [--dry-run]` | Optional: create `agent-relay/` in agents' skill folders; relay does not need it. Writes only when the folder is absent, or when it holds this tool's marker file and its files are unchanged since this tool wrote them (upgrade). Never overwrites anything else. | 0; 6 folder exists and was not written by this tool, or was edited (nothing written; message says which) |
| `agent-relay doctor [--json]` | Agents found, roots, counts, skipped records, cache and state paths, timings of last launch | 0; 1 problems found |

The MCP server (`agent-relay mcp`) is a follow-up after v1 and not part of this contract.

## JSON shapes

`list` / `search`:

```json
{"version": 1, "sessions": [
  {"agent": "codex", "id": "019b2c4e-…", "title": "Fix login redirect",
   "cwd": "/home/u/app", "first_at": "2026-12-07T07:21:00Z", "last_at": "2026-12-07T09:46:00Z",
   "user_turns": 18, "transcript": "/home/u/.codex/sessions/…jsonl", "warnings": 0,
   "via_message": null}
]}
```

`via_message` (search only): the matching user-message line when the session matched only
through a message; otherwise `null`. `list` omits it.

`show --format json`:

```json
{"version": 1, "session": { …as above… },
 "turns": [{"role": "user", "at": "…", "text": "…"}, {"role": "assistant", "at": "…", "text": "…"}]}
```

`doctor --json`: `{"version":1,"agents":[{"id","installed","root","sessions","warnings","skill_installed"}],"cache":{"path","entries","bytes"},"state":{"path"},"last_launch_ms":{"first_frame","refresh","preview_cached_max","animation_frame_max"},"last_launch_rss_mb"}`

Timings and memory are written by the TUI to the state directory at exit (research R4,
data-model) so `doctor` and CI can check the Constitution IV budgets and SC-005.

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
