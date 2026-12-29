# Data Model: Session Relay

All entities are in-memory structures in `sessiontower-core`. Persisted files, and nothing else:

| Where | What | Constitution |
|-------|------|--------------|
| cache dir | `IndexEntry`, `BriefCache`, Antigravity title cache and summary-DB copy — derived only from agent stores. The empty `claude-relocation.lock` serializes copy operations across relay processes. | V |
| state dir | `TerminalTheme`, `LaunchStats` — small records that are not agent data and contain no transcript text | V covers caches only; these are not caches |
| config dir | `config.toml`, written only by the user | — |
| agent stores | Claude relocation copy when a session's recorded folder is gone (R5); optional skill folder on `skill install` (R9) | II (the copy is its MAY clause; the skill folder is not an agent file) |

Cache dir = `$XDG_CACHE_HOME/sessiontower` (macOS `~/Library/Caches/sessiontower`, Windows
`%LOCALAPPDATA%\sessiontower\cache`). State dir = `$XDG_STATE_HOME/sessiontower` (default
`~/.local/state/sessiontower`; macOS `~/Library/Application Support/sessiontower/state`,
Windows `%LOCALAPPDATA%\sessiontower\state`).

## AgentId

Enum: `claude`, `codex`, `agy` (v1). Serialised as lowercase string. New agents are added as
new variants with an adapter.

## AgentSpec

| Field | Type | Notes |
|-------|------|-------|
| id | AgentId | |
| display_name | string | "Claude Code", "Codex", "Antigravity" |
| home | path | the agent's home: config `agents.<id>.root`, else its environment variable (`CLAUDE_CONFIG_DIR`, `CODEX_HOME`; Antigravity has none), else the default (`~/.claude`, `~/.codex`, `~/.gemini/antigravity-cli`). Session stores are found relative to it (research R5) |
| home_from_config | bool | `home` came from `agents.<id>.root`. Only then is a launched agent given `CLAUDE_CONFIG_DIR` / `CODEX_HOME`; a default or inherited home leaves the environment as it was (research R7) |
| skill_dir | path | user skill folder: config `agents.<id>.skills`, else `<home>/skills` for Claude Code and Codex, `~/.gemini/config/skills` for Antigravity (not under its home; research R9) |
| installed | bool | executable found on PATH (or configured command resolves) |
| resume_cmd | template | e.g. `claude --resume {id}`; config-overridable |
| start_cmd | template | start with the relay opening message, e.g. `codex {prompt}`; `{name}` = "relay: <title>" for agents that accept a session name (Claude `-n`), with the title masked and cut to 100 characters, the same rules as the opening message (FR-018); config-overridable |
| new_cmd | template | start a new session with no message, e.g. `codex`; config-overridable (FR-006) |
| color | RGB | config-overridable |
| glyph | string (1 cell) | config-overridable; overrides the built-in card wordmark (`CLAUDE`, `CODEX`, `AGY`) when customized |
| skill_installed | bool | optional companion skill folder present (reported by `doctor`; relay does not depend on it) |

## Session

| Field | Type | Validation / rule |
|-------|------|-------------------|
| agent | AgentId | |
| id | string | non-empty; unique per agent after de-duplication |
| title | string | first non-empty of: agent title store → first cleaned user prompt → "(untitled)"; single line |
| cwd | path? | project folder as recorded (Antigravity: summary DB, else `history.jsonl`; research R5); `cwd_exists` computed at launch |
| first_at / last_at | timestamp | last_at = time of last user or assistant message (not file mtime) |
| user_turns | u32 | count of real user prompts (commands/system injections excluded) |
| user_texts | Vec<string> | cleaned user messages, each cut to its first 2,000 chars; search only (FR-003, research R13) |
| transcript | path | the file chosen after de-duplication: the longest when the others are byte prefixes of it, else the most recently active; after a relocated resume this is the relocated copy (research R5) |
| diverged | bool | true when this id has files that are not prefixes of one another; resume is refused (research R5) |
| is_subagent | bool | hidden from list when true |
| warnings | u32 | unknown/invalid records skipped (`warnings` in JSON) |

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
| text | string | rendered, <= 1,200 chars per turn; CLI `show --brief` and Stage 1 TUI preview |
| truncated_older | bool | true when `read_tail` stopped before the start of the transcript (never inferred from `user_turns`) |

## PreviewWindow

In-memory only (read-only, unpersisted, built by `sessiontower_core::window::read_window`
outside the `BRIEF` and `PARSER` fingerprint closures).

| Field | Type | Notes |
|-------|------|-------|
| turns | Vec<Turn> | newest turns in forward order, capped at `MAX_WINDOW_TURNS = 300` and `MAX_WINDOW_BYTES = 192 * 1024` |
| per-turn cap | limit | `MAX_WINDOW_TURN_CHARS = 8_000` chars and `MAX_WINDOW_TURN_BYTES = 20 * 1024` bytes (UTF-8 char-boundary floor), guaranteeing at least 8 full Korean/CJK turns (`8 * 20 KiB = 160 KiB <= 192 KiB`) |
| truncated_older | bool | true when earlier turns exist before the window start |
| transcript_bytes | u64 | source transcript file size |
| bytes_read | u64 | bytes scanned during the backward read (plus replay scan when triggered) |

In the TUI preview pane, display is two-stage and anchored bottom-first (newest line at the
bottom, `scroll_from_bottom = 0`): Stage 1 renders the cached 8-turn brief immediately with
zero-dependency Markdown and code-block styling (plus a clipped notice when `truncated_older`
is true); Stage 2 loads a `PreviewWindow` in a background thread when the user scrolls up or
focuses `Preview`, keeping idle RSS safely under 30 MB (research R18).

## Transcript (relay / `show --transcript`)

| Field | Type | Notes |
|-------|------|-------|
| session | Session | header source |
| turns | Vec<Turn> | user + assistant in order, tool calls as one line each (`<tool>: <target>`); compaction summaries, duplicate records and sub-agent transcripts removed (FR-016) |
| masked | u32 | number of `[secret masked]` replacements (shown in the page-1 header) |
| pages | Vec<string> | rendered markdown, secret-masked (FR-018), split at turn boundaries, each ≤ 20,000 chars (a single longer turn is split inside); every page but the last ends with `page i/n` and the next-page command; the last ends with the end marker (contracts/cli.md) |

Deterministic: same transcript file and same patterns → same pages (fixture-testable).
The same masker applies to every machine-readable output and the opening message (FR-018).

## SearchMatch

| Field | Type | Notes |
|-------|------|-------|
| session | (AgentId, id) | |
| score | i64 | fuzzy score of words matched in title/folder/agent; sessions needing messages rank below sessions matched by fields alone, then by recency |
| via_message | string? | line of the user message containing the most message-matched words; set when any word matched only through messages |

Query grammar: whitespace-separated words; `dir:<text>` narrows by folder substring and
`agent:<prefix>` narrows by agent id or display-name prefix (both case-insensitive); every
other word must match in a field (fuzzy) or in any user message (substring), and different
words may match different messages (FR-003, FR-017, research R13, R14).

## ListScope

`All` (default) or `CurrentFolder(path)`; toggled by one key; selection preserved by
`(agent, id)`.

## Relay

| Field | Type | Notes |
|-------|------|-------|
| source | (AgentId, id) | |
| target | AgentId | may equal source.agent → new session of same agent |
| cwd | path | source.cwd if it exists, else home (user is told) |
| load_command | string | `<bin> show <agent>:<id> --transcript`; `<bin>` per the CLI contract (bare name if on the agent's PATH, else quoted absolute path) |
| opening_message | string | fixed template + source identity (masked title) + load_command; ≤ 1,200 chars; no transcript body |
| command | string | target.start_cmd rendered with shell-quoted `{prompt}` / `{name}` |

State: `Composed → Launched` (no persistence; dry-run prints `command`).

## IndexEntry (persisted)

`cache_dir/index-v{N}.bin` — the length of the list rows as a little-endian u64, the list rows
of the last refresh (each listed session's fields without `user_texts`, read alone for the
first frame, research R3), then the map transcript path → { size, mtime_ns, parse offset (for
append-only tail parsing), fingerprint, Session snapshot incl. `user_texts` }.
Bumping N invalidates; a save removes files of older versions. The index also stores a
fingerprint of the parsing code (a hash `build.rs` makes of the adapters, the index and the
modules they name): when it differs, every store is parsed again while the cached rows,
message texts included, still show, so a fix to an adapter reaches files that have not
changed. For an id with more than one file, whether the shorter
copy is a prefix of the longest is kept with both files' size and mtime and checked again only
when one changes, unless the longest only grew by appending and the shorter one ends before
the longest one's last parsed record (research R5). When a file has grown, parsing
continues from the stored offset only if the fingerprint still matches: a hash of the first
4 KiB and the last 64 KiB before the offset. An edit of the same length elsewhere in the old
part is not detected until the file is rewritten with a new size; otherwise the whole file is
parsed again. A scan reads up to the size taken when the file was opened, so records an agent
appends during the scan are read by the next refresh.
Atomic write (temp + rename). For Antigravity the folder, title and sub-agent mark also depend
on the summary snapshot and the annotation file; a new snapshot or a changed annotation
re-derives those fields for the affected entries without re-parsing the transcript.

## BriefCache (persisted)

`cache_dir/brief/<hash(agent,path,size,mtime,title)>.txt` stores the default eight cleaned
turns as JSON. The header and locale-specific rendering are generated from the current session.
Writes and least-recently-used pruning to 50 MB are serialized by `brief/prune.lock`.
`window.rs` lives outside the `BRIEF` fingerprint closure so Stage 2 changes do not invalidate
persisted Stage 1 briefs.

## Agent-specific title cache (persisted)

`cache_dir/titles-agy.bin` — pbtxt path → (size, mtime_ns, title). Rebuilt
lazily; entries for deleted files dropped.

## Antigravity summary snapshot (persisted)

`cache_dir/agy-summaries/` — the active generation contains a copy of the Antigravity
`<home>/conversation_summaries.db` and its `-wal`. `source.json` names the active generation and
holds the source home, sizes, mtimes, DB change counter and WAL salts. A refresh validates the
staged copy with `quick_check`, renames the staged directory, and atomically publishes its
manifest before retiring the old generation. Concurrent launchers serialize these steps with an
OS file lock on `cache_dir/agy-summaries.lock` (released when the process exits, so a crash
cannot leave it held). Under the lock every refresh removes generation and staging folders the
manifest does not name, so a crash or an old generation still open elsewhere is cleaned up
later. A launcher that cannot take the lock within 5 s reads the current generation without
it, counts a warning, and accepts the rows only if `source.json` named the same generation
before and after the read. The snapshot is deleted when its source is gone or the configured home has no summary
DB. The original is never opened with SQLite (research R5, Constitution II).

## TerminalTheme (persisted, state dir)

`state_dir/terminal-theme.toml` — key `(TERM_PROGRAM, TERM, COLORFGBG)` → { background RGB or
`light`/`dark`, detected_at }. Read before the first frame; re-checked by one OSC 11 query
after the first frame on every launch, updated when the answer differs, and removed when the
terminal does not answer and sets no `COLORFGBG` (research R17).
Deleting it only means the first frame of the next launch uses no palette colours.

## LaunchStats (persisted, state dir)

`state_dir/last-launch.json` — { first_frame_ms, refresh_ms, preview_cached_max_ms,
preview_first_max_ms, preview_first_bytes (size of that transcript), animation_frame_max_ms, rss_idle_mb
(sampled after 5 s without input), at }. Overwritten at each TUI exit; read by `doctor` and the
CI budget check (Constitution IV, SC-002, SC-005).

## SkillMarker (in the skill folder)

`<agent skill dir>/sessiontower/.sessiontower-skill` — { schema_version, version, files: [{path,
sha256}] } written by `skill install`; `version` is the sessiontower version that wrote it. An
upgrade proceeds only if every listed file still has its recorded hash (or this binary's
content, left by an upgrade interrupted before the marker), no file this version adds is
already there, and nothing in the folder is a link (research R9). A marker newer than the binary,
by schema or version, is left alone and not reported, so machines sharing a synced skill folder
never downgrade it.
