# CLI Contract (`agent-relay`, JSON schema v1)

All commands accept `--json` (machine output, stable within a MAJOR version) unless noted.
Human output may change freely. Errors go to stderr; JSON errors are
`{"error": {"code": "...", "message": "..."}}`.

`<ref>` = `<agent>:<id-or-unique-prefix>` (e.g. `codex:019b2c4e`) or a bare id prefix unique
across agents.

| Command | Purpose | Exit codes |
|---------|---------|------------|
| `agent-relay` | Open the TUI (list → preview → resume / relay) | 0 launched or closed normally; 2 no agents found |
| `agent-relay list [--agent A]... [--limit N] [--cwd PATH] [--json]` | Sessions newest first | 0 |
| `agent-relay search <phrase> [--agent A]... [--limit N] [--json]` | Title/folder match; `--content` also scans transcript text | 0; 1 no match |
| `agent-relay show <ref> [--brief \| --full] [--last N] [--format md\|json]` | Brief or full transcript | 0; 3 ref not found; 4 ambiguous |
| `agent-relay resume <ref> [--print]` | Resume in original agent/folder; `--print` shows the command only | agent's exit code; 3/4 |
| `agent-relay relay <ref> --to <agent> [--print] [--no-skill]` | Start target agent with handoff | agent's exit code; 3/4; 5 target not installed |
| `agent-relay new <agent> [--cwd PATH]` | Start a new session | agent's exit code |
| `agent-relay pick-target --src <agent> [--title T]` | Card picker only; prints chosen agent | 0 chosen; 1 cancelled; 2 terminal too small |
| `agent-relay integrate <wezterm\|tmux\|zellij\|kitty\|wt\|zsh\|bash\|fish\|pwsh>` | Print snippet | 0 |
| `agent-relay skill install [--agent A]... [--dry-run]` | Copy companion skill into agents' skill folders (new folder only) | 0; 6 folder exists and differs (use `--force`) |
| `agent-relay doctor [--json]` | Agents found, roots, counts, skipped records, cache state, timing of last launch | 0; 1 problems found |
| `agent-relay mcp` | (P3) stdio MCP server exposing list/search/show | — |

## JSON shapes

`list` / `search`:

```json
{"version": 1, "sessions": [
  {"agent": "codex", "id": "019b2c4e-…", "title": "Fix login redirect",
   "cwd": "/home/u/app", "first_at": "2026-12-07T07:21:00Z", "last_at": "2026-12-07T09:46:00Z",
   "user_turns": 18, "transcript": "/home/u/.codex/sessions/…jsonl", "warnings": 0}
]}
```

`show --format json`:

```json
{"version": 1, "session": { …as above… },
 "turns": [{"role": "user", "at": "…", "text": "…"}, {"role": "assistant", "at": "…", "text": "…"}]}
```

`doctor --json`: `{"version":1,"agents":[{"id","installed","root","sessions","warnings","skill_installed"}],"cache":{"path","entries","bytes"},"last_launch_ms":{"first_frame","refresh"}}`

## Relay opening message (text contract)

```
[agent-relay] Continuing <source-agent> session <short-id> "<title>" (folder: <cwd>).
<If skill installed:> Load the full conversation first: run `agent-relay show <agent>:<id> --full`.
Brief of the conversation so far:
<brief, ≤ 3,000 chars>
```

Language of the fixed lines follows `ui.language` in config (default: English).
