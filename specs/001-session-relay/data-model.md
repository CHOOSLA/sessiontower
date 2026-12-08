# Data Model: Session Relay

All entities are in-memory structures in `relay-core`; only `IndexEntry` and `BriefCache`
are persisted (cache dir). Nothing is written to agent stores except the Claude relocation copy
when a session's recorded folder is gone (Constitution II, research R5).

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
| skill_installed | bool | optional companion skill folder present (reported by `doctor`; relay does not depend on it) |

## Session

| Field | Type | Validation / rule |
|-------|------|-------------------|
| agent | AgentId | |
| id | string | non-empty; unique per agent after de-duplication |
| title | string | first non-empty of: agent title store → first cleaned user prompt → "(untitled)"; single line |
| cwd | path? | project folder as recorded; `cwd_exists` computed at launch |
| first_at / last_at | timestamp | last_at = time of last user or assistant message (not file mtime) |
| user_turns | u32 | count of real user prompts (commands/system injections excluded) |
| user_texts | Vec<string> | cleaned user messages, each ≤ 2,000 chars; search only (research R13) |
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
| text | string | rendered, ≤ 1,200 chars per turn; preview pane only |

## Transcript (relay / `show --transcript`)

| Field | Type | Notes |
|-------|------|-------|
| session | Session | header source |
| turns | Vec<Turn> | user + assistant in order; compaction summaries, duplicate records and sub-agent transcripts removed (FR-016); tool turns one line each |
| masked | u32 | number of `[secret masked]` replacements (shown in the page-1 header) |
| pages | Vec<string> | rendered markdown, secret-masked (FR-018), split at turn boundaries, each ≤ 20,000 chars (a single longer turn is split inside); every page ends with `page i/n` and the next-page command |

Deterministic: same transcript file and same patterns → same pages (fixture-testable).
`show --format json` applies the same masking.

## SearchMatch

| Field | Type | Notes |
|-------|------|-------|
| session | (AgentId, id) | |
| score | i64 | fuzzy score on title/folder/agent; message-only hits rank below field hits, then by recency |
| via_message | string? | the matching user-message line, set when the session matched only through a message |

Query grammar: whitespace-separated words; `dir:<text>` narrows by folder substring; all words
must match (research R13, R14).

## ListScope

`All` (default) or `CurrentFolder(path)`; toggled by one key; selection preserved by
`(agent, id)`.

## Relay

| Field | Type | Notes |
|-------|------|-------|
| source | (AgentId, id) | |
| target | AgentId | may equal source.agent → new session of same agent |
| cwd | path | source.cwd if it exists, else home (user is told) |
| load_command | string | `<abs path of this binary, forward slashes> show <agent>:<id> --transcript` |
| opening_message | string | fixed template + source identity + load_command; ≤ ~1,000 chars; no transcript content |
| command | string | target.start_cmd rendered with shell-quoted `{prompt}` / `{name}` |

State: `Composed → Launched` (no persistence; dry-run prints `command`).

## IndexEntry (persisted)

`cache_dir/agent-relay/index-v{N}.bin` — map transcript path → { size, mtime_ns, parse
offset (for append-only tail parsing), Session snapshot incl. `user_texts` }. Bumping N
invalidates.
Atomic write (temp + rename).

## BriefCache (persisted)

`cache_dir/agent-relay/brief/<hash(path,size,mtime,title)>.txt`, LRU-pruned to 50 MB.

## Agent-specific title cache (persisted)

`cache_dir/agent-relay/titles-agy.bin` — pbtxt path → (size, mtime_ns, title). Rebuilt
lazily; entries for deleted files dropped.
