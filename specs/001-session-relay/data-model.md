# Data Model: Session Relay

All entities are in-memory structures in `relay-core`; only `IndexEntry` and `BriefCache`
are persisted (cache dir). Nothing is written to agent stores except the Claude relocation copy
(Constitution II).

## AgentId

Enum: `claude`, `codex`, `agy` (v1). Serialised as lowercase string. New agents are added as
new variants with an adapter.

## AgentSpec

| Field | Type | Notes |
|-------|------|-------|
| id | AgentId | |
| display_name | string | "Claude Code", "Codex", "Antigravity" |
| root | path | resolved from env override, then default (research R5) |
| installed | bool | executable found on PATH (or configured command resolves) |
| resume_cmd | template | e.g. `claude --resume {id}`; config-overridable |
| start_cmd | template | e.g. `codex {prompt}`; `{name}` optional; config-overridable |
| color | RGB | config-overridable |
| glyph | string (1 cell) | config-overridable; also feeds the card art |
| skill_installed | bool | companion skill folder present for this agent |

## Session

| Field | Type | Validation / rule |
|-------|------|-------------------|
| agent | AgentId | |
| id | string | non-empty; unique per agent after de-duplication |
| title | string | first non-empty of: agent title store → first cleaned user prompt → "(untitled)"; single line |
| cwd | path? | project folder as recorded; mapped to a local path if recorded on another OS |
| first_at / last_at | timestamp | last_at = time of last user or assistant message (not file mtime) |
| user_turns | u32 | count of real user prompts (commands/system injections excluded) |
| transcript | path | the file chosen after de-duplication (largest) |
| is_subagent | bool | hidden from list when true |
| parse_warnings | u32 | unknown/invalid records skipped |

Identity across refreshes: `(agent, id)`. The list keeps the selection on this key.

## Turn

| Field | Type | Notes |
|-------|------|-------|
| role | enum user / assistant / tool | tool turns are summarised to one line |
| at | timestamp? | |
| text | string | cleaned (agent-specific wrappers removed) |

## Brief

| Field | Type | Notes |
|-------|------|-------|
| header | string | agent, title, time span, turns, short id, cwd |
| tail | Vec<Turn> | last N turns (default 8) |
| text | string | rendered, ≤ 1,200 chars per turn, ≤ 3,000 chars for relay variant |

## Relay

| Field | Type | Notes |
|-------|------|-------|
| source | (AgentId, id) | |
| target | AgentId | may equal source.agent → new session of same agent |
| cwd | path | source.cwd if it exists, else home (user is told) |
| opening_message | string | header + brief (+ skill instruction if target.skill_installed) |
| command | string | target.start_cmd rendered with shell-quoted `{prompt}` / `{name}` |

State: `Composed → Launched` (no persistence; dry-run prints `command`).

## IndexEntry (persisted)

`cache_dir/agent-relay/index-v{N}.bin` — map transcript path → { size, mtime_ns, parse
offset (for append-only tail parsing), Session snapshot }. Bumping N invalidates.
Atomic write (temp + rename).

## BriefCache (persisted)

`cache_dir/agent-relay/brief/<hash(path,size,mtime,title)>.txt`, LRU-pruned to 50 MB.

## Agent-specific title cache (persisted)

`cache_dir/agent-relay/titles-agy.bin` — pbtxt path → (size, mtime_ns, title). Rebuilt
lazily; entries for deleted files dropped.
