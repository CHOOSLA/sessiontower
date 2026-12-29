# Phase 0 Research: Session Relay

Sources of evidence: the owner's working prototype (WezTerm + Python `resume_tui.py` +
`convo.py` + Rust `handoff-modal`, measured on Windows 11, 845 sessions, 2026-12-08), and a
survey of comparable open-source projects (see end).

## R1. Implementation language and packaging

- **Decision**: Rust, one binary per target, no runtime dependencies.
- **Rationale**: Prototype measurements — the same animated card picker took 47 ms/frame
  (median) in Python vs 0.85 ms in Rust at 150×40; Python interpreter start alone is ~45 ms,
  i.e. the whole first-frame budget (Constitution IV). A single binary is also what makes
  fzf/zoxide/atuin installable everywhere (Constitution I).
- **Alternatives considered**: Python via `uvx` (fast-resume does this; easy to ship but cannot
  meet the 50 ms budget and needs uv/Python); Go + Bubble Tea (agent-deck; equally viable, but
  the existing renderer is Rust); Electron/Tauri app (contradicts the project's reason to
  exist: heavy desktop apps).

## R2. TUI stack and fuzzy matching

- **Decision**: ratatui on crossterm for layout and input; `nucleo` (the matcher used by the
  Helix editor) for fuzzy filtering; the existing braille z-buffer renderer from
  `handoff-rs` ported as a ratatui widget for the card animation.
- **Rationale**: crossterm already proved correct on Windows ConPTY in the prototype (key
  release events must be filtered). nucleo handles 100k+ items incrementally and supports
  Unicode. An embedded matcher removes the fzf dependency and the per-move process spawn.
- **Alternatives considered**: shelling out to fzf (prototype path; needs fzf installed, and
  preview spawns a process per cursor move: measured 90–250 ms); `skim` as a library (heavier,
  owns the whole screen, harder to host the card picker).

## R3. Fast listing: index cache and refresh strategy

- **Decision**: Keep a versioned on-disk index in the user cache dir keyed by transcript path
  with (size, mtime). On launch: render immediately from the index, then rescan in a background
  thread and swap rows in place, keeping the selection by (agent, session id).
- **Rationale**: Prototype profiling found listing cost dominated by filesystem calls, not
  parsing: a double directory walk, a separate `stat` per file, and re-reading 1,383 Antigravity
  title files every launch. Fixing those took listing from 0.6–0.8 s to 0.15 s; showing the
  cached list first and reloading in place (fzf `reload-sync` + `--id-nth`) removed it from the
  perceived path entirely. The Rust design keeps both ideas.
- **Directory scanning**: use directory iteration that returns metadata with the entry
  (Windows `FindFirstFile` data via `std::fs::read_dir` + `DirEntry::metadata` is cheap on
  Windows; on Unix use `metadata` only for candidates matching the adapter's file pattern).
  Parse only files whose (size, mtime) changed, and for append-only JSONL parse only the new tail.
- **Search text in the index**: each entry also stores the session's user messages (see R13),
  extracted during the same parse, so filtering never opens transcripts.
- **First frame from the rows alone**: the index file starts with the length of the list
  rows, then the rows as the last refresh left them, then the index. The first frame reads and
  decodes only the rows. The background thread then decodes the index and sends the same rows
  with the message texts before it rescans, since a rescan of every store after an upgrade can
  take a minute; the list filters them again as they arrive, so a message match appears then.
  On a real store of 1,126 sessions (7.7 MB index) decoding the whole file took about 55 ms and
  the first frame 61–70 ms; with the rows alone it is 12–14 ms. For the first tens of
  milliseconds the filter matches titles, folders and agent names but not messages. Keeping
  the rows in the same file means one atomic write keeps rows and index from the same refresh,
  and the index is read through the handle that read the rows, so a save in between does not
  mix two files.
- **Alternatives considered**: full-text search index (tantivy, as fast-resume does) — deferred
  to a follow-up feature; filesystem watchers — unnecessary for a launcher that lives seconds.

## R4. Preview

- **Decision**: In-process preview with a brief cache keyed by (path, size, mtime). On a cache
  hit the brief is drawn in the same frame as the selection change (no debounce). On a miss the
  pane shows the session header at once and a worker thread builds the brief; misses are
  debounced ~30 ms so holding an arrow key does not start a parse per row. Only cache hits are
  measured against the 30 ms budget (Constitution IV, SC-002); first views have their own
  300 ms budget.
- **Rationale**: Prototype: first preview of a 23 MB transcript took ~130 ms to parse; a cached
  brief brought repeat previews to the process-spawn floor (~90 ms). In-process removes the
  spawn, so repeats drop to ≪ 30 ms (SC-002). For first views, read the file **backwards** for
  the last N turns rather than parsing from the start.
- **Claude replays**: when a selected tail uses UUIDs, look for earlier occurrences of those
  UUIDs in the prefix. If the file reused a selected UUID, stream forward with the transcript
  adapter's first-occurrence rule. The large benchmark includes distinct UUID-bearing turns.
- **Measurement**: the TUI records the slowest cached-preview draw and the slowest animation
  frame of the run into the state directory at exit (`doctor` shows them; CI checks them on
  the generated corpus).
- **Alternatives considered**: debouncing every selection change (breaks the 30 ms budget for
  cached previews); external preview process per move (prototype, 90–250 ms).

## R5. Agent adapters (what we know about each store)

Observed on the owner's machines (Windows/macOS/Linux) and encoded in `convo.py`; none of these
formats is officially documented, hence fixtures (Constitution III).

| Agent | Location under the agent home (home variable) | Session file | Title source | Resume | Start with message |
|-------|---------------------|--------------|--------------|--------|--------------------|
| Claude Code | `<home>/projects/<slug>/`, home `~/.claude` (`CLAUDE_CONFIG_DIR`) | `<uuid>.jsonl`; `agent-*.jsonl` and `<id>/subagents/` are sub-agents | summary / first user prompt | `claude --resume <id>` | `claude -n <name> <prompt>` |
| Codex CLI | `<home>/sessions/**/rollout-*.jsonl`, `<home>/archived_sessions/`, home `~/.codex` (`CODEX_HOME`) | `rollout-<ts>-<uuid>.jsonl` | `session_index.jsonl` thread name / first prompt | `codex resume <id>` | `codex <prompt>` |
| Antigravity CLI | `<home>/brain/<id>/.system_generated/logs/transcript.jsonl`, home `~/.gemini/antigravity-cli` (no variable exists; config `agents.agy.root`) | per-conversation dir | `annotations/<id>.pbtxt` `title:` (octal-escaped UTF-8), else summary DB `title`, else first prompt; folder from `<home>/conversation_summaries.db`, else `<home>/history.jsonl` (see the Antigravity decision) | `agy --conversation <id>` | `agy -i <prompt>` |

- **Antigravity facts checked on 2026-12-09 (agy 1.5.26, Windows)**: `agy --help` lists
  `--conversation <id>` (resume) and `-i`/`--prompt-interactive` (start with a prompt and stay
  interactive). Neither the help nor the binary's environment-variable names include a data
  location override, so FR-001's "documented overrides" means none for Antigravity; the config
  key `agents.agy.root` is the only way to point it elsewhere (also used by fixtures). The
  store has both `brain/` and `conversations/`, and the changelog mentions a changed default
  location for conversations, so **phase 1 starts with a store-layout spike**: confirm which
  directory holds transcripts and titles on each OS and record a fixture per layout. (Superseded by the spike and the decision below: only
  conversations with `transcript.jsonl` are listed.)
- **Antigravity store-layout spike (T008), Windows, agy 1.5.27, 2026-12-09** (read-only;
  counts from the owner's store, no content copied):
  - `agy conversations list` counts 721 saved conversations: `conversations/<id>.db` (535,
    SQLite: `steps`, `gen_metadata`, … with protobuf blobs; the current format) and
    `conversations/<id>.pb` (187, protobuf; older, last written 2026-07). This is the agent's
    own store.
  - `brain/<id>/.system_generated/logs/transcript.jsonl` exists for 485 of them only. It is a
    derived JSONL log (records `USER_INPUT`, `PLANNER_RESPONSE`, `GENERIC`, `SYSTEM_MESSAGE`,
    …; fields `step_index`, `source`, `type`, `status`, `created_at` as ISO 8601 UTC,
    `content`). Missing for all `.pb` conversations and for 50 `.db` ones (44 top-level), so
    an adapter reading only transcripts lists roughly 400 of about 700 top-level conversations.
  - Titles: `annotations/<id>.pbtxt` holds one field, `title: "…"` (octal-escaped UTF-8), for
    698 ids including most without a transcript.
  - Folder: not in the transcript. `history.jsonl` (`conversationId`, `display`, `timestamp`
    ms, `workspace`) covers 246 of the 485 (it starts 2026-05). `conversation_summaries.db`
    (SQLite: `title`, `preview`, `workspace_uris` as `file://` URIs, `parent_conversation_id`,
    `nesting_depth`, `agent_name`, `last_modified_time`; table `conversation_parents`) covers
    nearly all.
  - Sub-agents: 79 transcripts start with `SYSTEM_MESSAGE` from `SYSTEM` whose content has
    `[Message] timestamp=… sender=…`; the summary DB also marks them with
    `parent_conversation_id` / `nesting_depth` / `conversation_parents`.
  - Skill folder: the owner's working personal skills are in `~/.gemini/config/skills/`, which
    is **outside** the home `~/.gemini/antigravity-cli`. The binary also names `.agents/skills`,
    `.agent/skills`, `.gemini/skills`, `.claude/skills`, `.codex/skills` (likely workspace
    discovery; unverified).
- **Antigravity store-layout spike (T009, Linux portion), Ubuntu x86_64, 2026-12-09**:
  inspected the existing installation over SSH without modifying the store. Its CLI data is at
  `~/.gemini/antigravity-cli`, with 500 `brain/<id>/.system_generated/logs/transcript.jsonl`
  files, 698 `annotations/<id>.pbtxt` titles, and `history.jsonl` workspace entries. A private
  copy of `conversation_summaries.db` passed `quick_check` and exposed the Windows columns
  and `conversation_parents` table. The source had no active WAL at the time of the check.
  The first records identified 47 parent-message sub-agents. In 120 transcripts, all 14,409
  sampled `created_at` values used ISO 8601. The scan
  also observed `CHECKPOINT` and `ERROR_MESSAGE` records. All 485 Windows transcripts
  use ISO 8601 as well; an earlier `MM/DD/YYYY hh:mm:ss` reading on Windows came from
  PowerShell turning the JSON string into a date, not from the file (rechecked 2026-12-09). The
  adapter reads ISO 8601 only and ignores these non-conversation records.
  Personal skills are at `~/.gemini/config/skills`. The installed binary did not report its
  version when queried noninteractively. The macOS check is still open.
- **Antigravity decision (owner, 2026-12-09, after the spike)**: list only conversations that
  have `transcript.jsonl`. An older `.pb` or `.db` conversation without this log is not listed.
  The adapter reads the transcript for IDs where both a transcript and a raw store exist.
  The raw `.pb` and `.db` conversation data is not decoded (it is compressed, encrypted or
  stored as undocumented protobuf).
  Title from `annotations/<id>.pbtxt`, falling back to the summary DB `title` and then the
  first prompt. Folder and sub-agent marks come from `<home>/conversation_summaries.db`: first
  `file://` URI of `workspace_uris` as the folder; sub-agent if `parent_conversation_id` is
  set, `nesting_depth` > 0, `agent_name` is set, or the id is in `conversation_parents`; plus
  the transcript rule above. `<home>/history.jsonl` `workspace` is the folder fallback when
  the DB has none.
  - **Read-only access**: the summary DB is in WAL mode and open while agy runs; opening it,
    even read-only, takes locks in its `-shm` file. The adapter therefore never opens the
    original with SQLite. Change check: size and mtime of the DB and its `-wal`, plus the DB
    header change counter (bytes 24–27) and the WAL header salts (bytes 16–23), read as plain
    bytes, which takes no SQLite lock. On a change, during the background refresh (R3, not
    before the first frame), it copies both files into a temporary folder in the cache dir,
    re-reads the sources' sizes, mtimes and header bytes, and copies again (up to three tries)
    if they moved; then it opens the copy read-only and runs `PRAGMA quick_check` and the queries.
    When validation succeeds and the source still matches, it renames the new generation folder
    and publishes it by atomically replacing `source.json`. Any failure keeps the previous
    snapshot and counts a warning. The copy is never opened with `immutable=1`
    (that would ignore the WAL). When the source DB is gone the snapshot is deleted
    (Constitution II, V).
  - **Alternative rejected**: decoding `.db` step protobufs (no schema; silent breakage on
    agy updates); text files only (no folder for about half the conversations, so resume
    would open in the home folder).
- **Home resolution**: config `agents.<id>.root`, then the agent's own variable, then the
  default (Constitution: environment overrides before defaults). Session stores are derived
  from the resolved home, so a user who moved an agent with its variable needs no extra
  configuration (quickstart 24). The skill folder follows its own rule (data-model
  `AgentSpec.skill_dir`, R9): under the home for Claude Code and Codex, outside it for
  Antigravity.
- **Rationale for the table**: these locations and commands come from the owner's prototype;
  none is officially documented, which is why fixtures and the drift job exist
  (Constitution III, R12).
- **Claude Code resume quirk**: `claude --resume` only searches the project folder derived from
  the *current* directory (slug = every non-alphanumeric char → `-`). Resume normally runs in
  the recorded folder, so the slug matches. Only when that folder no longer exists (the session
  then opens from home) does resume fail with "Failed to resume session". Decision (spec
  Clarifications, second session): in that case only, look at the home slug —
  - no file: place a byte-identical copy of the session file there and tell the user;
  - the file there *is* the session file (see Duplicates): resume it directly;
  - the file there is a byte prefix of the session file (an older copy): replace it with the
    session file, which only adds lines, and tell the user;
  - the file there has diverged (neither file is a byte prefix of the other): write nothing
    and refuse the resume with the reason (exit code in the CLI contract).
  Claude appends to the file it resumes, so after a relocated resume the home copy is the
  longest file and, by the rule below, becomes the session (prototype `prepare_claude`,
  Constitution II).
  The older copy is extended with the verified missing suffix without overwriting its
  existing bytes. Windows excludes other writers for the extension. On Unix the lock
  is advisory. If an agent writes without locking and the resulting file differs from the
  staged source, resume is refused and the existing bytes are kept.
- **Duplicates**: the same id can appear more than once on one machine (e.g. a Claude session
  resumed from another folder, or the relocated copy above). If every file is a byte prefix of
  the longest one, the longest is the session and the others are earlier snapshots. If two
  files have diverged, the session is still listed once (most recently active file, as the spec's edge case says, used for
  preview and relay, which are read-only) with a "diverged copies" marker, and resume is
  refused with the reason. Checking prefixes reads only the shorter file's length from each
  and runs only when an id has more than one file. The result is kept in the index until
  either file's size or modification time changes, because stores with many copies made every
  refresh read gigabytes (4.3 GB for 163 sessions with copies on one real store). Like the
  scan, this trusts the stamps: a rewrite that keeps both is not seen. A copy still being
  written to changes its stamp on every append; when the scan continued it from its cached
  entry and the shorter copy ends before the old parse offset, the result is kept too, so a
  relocated session in use is not compared on every refresh. That also trusts the scan's
  `fingerprint` of the bytes before the offset (their first 4 KiB and last 64 KiB): a growing
  rewrite that keeps both windows hides a divergence until the next full comparison. Resume
  compares the bytes again before it writes (`extend_prefix`), so no data is lost.
- **Sessions from other machines**: out of v1 (spec Clarifications Q4). Neither Claude Code nor
  Codex syncs history natively, and third-party sync tools differ in layout and path rewriting
  (claude-code-sync, claude-session-sync, codex-claude-transfer, codexSync, …), so the tool
  assumes none. The prototype's cross-OS path mapping is not ported.
- **Sub-agents**: Claude `agent-*` and `<id>/subagents/`, Codex `session_meta.source.subagent`,
  Antigravity conversations whose first record is a `SYSTEM_MESSAGE` with `sender=` or that
  the summary DB marks as children (Antigravity decision above) are hidden.
- **Next adapters**: Gemini CLI, OpenCode (both appear in comparable tools); out of v1.
- **Alternatives considered**: reading the agents' own indexes only (Codex SQLite,
  `session_index.jsonl`) — not available for every agent and may lag the transcript files;
  asking each agent CLI to list its sessions — no agent offers a machine-readable listing.

## R6. Relay mechanism

- **Decision** (spec Clarifications Q1): Start the target agent's CLI with a short opening
  message (contract: [cli.md](contracts/cli.md#relay-opening-message-text-contract)) that
  names the source agent, short id, title and folder, and asks the agent to run
  `<bin> show <agent>:<id> --transcript`, read every page, state briefly
  what it understood, and continue. The receiving agent does the summarising.
- **Load command details**:
  - `<bin>` is the bare name `sessiontower` when that name on the PATH given to the agent is this
    binary; otherwise the absolute path with forward slashes (`C:/…/sessiontower.exe` on
    Windows), double-quoted when it contains a space, with a note that PowerShell needs `&`
    before a quoted path; a path with characters quotes cannot protect is refused. Which
    shell's PATH is checked, the exact characters and the exit code: CLI contract.
  - `--transcript` prints the cleaned transcript (FR-016): user and assistant messages in order;
    Claude compaction summaries (`isCompactSummary`), Codex compacted-history items, duplicate
    records and sub-agent transcripts removed; tool calls reduced to one line each; secrets in
    known formats masked (FR-018, R15).
  - Output is paged at ≤ 20,000 characters. Each page except the last ends with `page i/n` and
    the exact command for the next page; the last ends with the end marker. Reason: agents cap command output (Claude Code's default is
    about 30,000 characters); in the 2026-12-09 test Claude worked around a 44,727-character
    transcript by redirecting it to a file and reading that, which other agents may not do.
  - The opening message is at most 1,200 characters, well inside the Windows command-line
    limit (32,767) and cmd.exe's (8,191). Its title is secret-masked like all other output.
- **Rationale**: This is the owner's working mechanism (target started with "continue this,
  load it with the skill"), with the skill replaced by a command so nothing is installed.
  Test on 2026-12-09 (one run each): Claude Code and Codex given the load command recovered
  decisions, file paths and next steps; given only an excerpt they could not name a path.
  None of the surveyed relay tools put the whole transcript into the first prompt either; they
  start from a short entry and let the agent read more on demand (cli-handoff `handoff
  history`, session-handoff `handoff_read`).
- **Alternatives considered**:
  - Inline brief or rule-extracted note in the first message (handover style) — loses file
    paths and decisions; rule extraction is weak on informal, non-English conversations.
  - Source agent writes a checkpoint (cli-handoff, session-handoff) — requires the source
    session to be running and skills/MCP/hooks installed in both agents; our source session is
    usually closed.
  - Writing the target agent's native transcript format (session-porter) or the official
    Claude→Codex importer (claude-codex-bridge) — undocumented formats, breaks on updates,
    writes into agent stores (Constitution II), one direction only for the importer.
  - Injecting the transcript through startup options (Claude `--append-system-prompt-file`,
    Codex `-c developer_instructions`) — tested: works on Claude; Codex hits the Windows
    command-line limit beyond ~28k characters; Antigravity has no such option. Possible later
    enhancement, not v1.
- **Failure mode**: if the agent cannot run the command (permission declined, misconfigured
  sandbox), the opening message asks it to say so instead of guessing (spec Edge Cases).
- **Antigravity relay (tested 2026-12-09, agy 1.5.26, `--print --sandbox`)**: a 455-character
  opening message with a paged load command (3 pages of ≤ 20,000 chars, each ending with the
  next-page command). The agent ran all three pages without being told the page count and
  answered all three test questions correctly, including the open decision at the very end of
  the transcript and the exact file paths; 108 s end to end. Sandbox mode did not block the
  read-only command.
- **Interactive runs**: tests ran in non-interactive print mode. In a normal interactive start
  the agent may ask the user once to allow the load command; that prompt belongs to the agent
  and is outside SC-003's count.
- **Implementation check (2026-12-19, Windows 11, release build, real stores)**: a Claude
  session of 936 turns (79 user, 679 tool calls, 11 masked secrets) gave 11 pages, the largest
  19,959 characters, the last ending with the end marker; page 12 gave exit 7. `relay --to
  codex --print` and `--to claude --print` produced the opening message and the `codex …` /
  `claude -n 'relay: …' …` lines. With the binary copied to a folder whose path has a space and
  that is not on PATH, the message quoted the absolute path and added the PowerShell `&` line;
  running the printed load command with `&` in PowerShell printed page 1 whose footer repeats
  the quoted path. Each page rescans only the store of the agent named in the reference
  (≈ 0.4 s here for Claude, ≈ 0.5 s for a bare prefix, which rescans every store, on a store
  of 1,126 sessions once copy comparisons were kept), so a page is never older than the
  conversation file.
  Still to do by hand: an interactive Tab relay into each target agent (quickstart 6), which
  needs a person at the terminal.
- **Known limits found in review (2026-12-19, not fixed in v1)**: Windows PowerShell 5.1 (the
  fallback when `pwsh` is absent) passes native arguments the legacy way, so the `"` inside the
  opening message can split it for an `.exe` agent; user command templates must use bare
  `{prompt}`/`{name}` (inside `"…"` the single quotes no longer protect `$` and backticks); a
  turn whose text imitates a page footer could make the reading agent stop early. Fixed in
  the same review: PowerShell's U+201A/U+201B quotes, backslashes under fish, shells outside
  the sh family and fish (now `/bin/sh`), `.cmd` targets without a shell (refused with a
  reason), the extensionless npm script found before `.cmd`, lookup shells taking the
  terminal (own session on Unix), the picker waiting for the agent check, stale pages from
  the cached index, control characters in tool lines, and art size on large terminals.

## R7. Launching the agent from the launcher

- **Decision**: Unix: `chdir` to the session folder and `exec` the agent through the user's
  login shell (`$SHELL -l -i -c '<cmd>; exec $SHELL -l -i'`) so aliases/PATH from shell
  profiles apply and the tab stays usable after the agent exits. Windows: spawn the user's
  shell (`pwsh` if present, else `powershell`) with `-NoExit -Command <cmd>`. Configurable
  `after_exit = "shell" | "close"` and `use_shell = true | false`.
- **Rationale**: Prototype lessons — terminals spawn launchers with a minimal GUI PATH (macOS),
  and users wrap agents in shell functions; running through a login shell finds them.
- **Agent home**: a launched agent is given `CLAUDE_CONFIG_DIR` or `CODEX_HOME` only when
  `agents.<id>.root` set its home. A default or inherited home leaves the environment as it
  was: Claude Code reads `.claude.json` from inside `CLAUDE_CONFIG_DIR` when that is set and
  from beside `~/.claude` when it is not, so exporting the default changes its global config.
- **Popups and shell widgets**: integrations that open a popup or floating pane (tmux,
  Zellij) or run from a shell key widget pass `--after-exit close`, so the popup closes, or
  the user returns to the same prompt, when the agent exits instead of landing in a nested
  shell.
- **Alternatives considered**: spawning the agent directly without a shell (misses aliases and
  profile PATH); asking the terminal to open a new tab for the agent (terminal-specific, breaks
  Constitution I).

## R8. Terminal integration surface

- **Decision**: Ship `sessiontower integrate <target>` that prints a snippet, plus docs. Targets:
  WezTerm (`SpawnCommandInNewTab` from a key binding), tmux (`display-popup -E`, 3.2+), Zellij
  (`zellij run --floating`), kitty (`launch --type=tab`), Windows Terminal (`wt -w 0 nt`),
  shell widgets (zsh `bindkey` widget, bash `bind -x`, fish `bind`, PowerShell
  `Set-PSReadLineKeyHandler`).
- **Rationale**: The key belongs to the user's environment; the binary stays terminal-agnostic.
- **Startup keystroke leak**: the prototype saw Esc arriving in the first ~0.4 s of a new tab
  and closing the picker; ignore Esc for the first 400 ms.
- **Alternatives considered**: an OS-global hotkey daemon (needs a background process and OS
  permissions; out of scope per spec Assumptions); plugins per terminal (more code per target
  for the same result).

## R9. Companion skill and optional MCP

- **Decision**: Optional. One `SKILL.md` (Agent Skills format) that calls the CLI's `--json`
  commands so an agent can find past sessions on request ("the Codex session about login").
  Relay does not depend on it. `sessiontower skill install` copies it into each detected agent's
  user skill folder (data-model `AgentSpec.skill_dir`): `<claude home>/skills/`,
  `<codex home>/skills/`, and for Antigravity `~/.gemini/config/skills/`, which is not under its
  home (confirmed on Windows and Linux in R5; macOS remains open) — each overridable by config
  `agents.<id>.skills` — as `sessiontower/` with a marker file recording the hash of each
  file written. It writes only into an absent folder, or upgrades a folder whose marker
  matches and whose files are unchanged; anything else is left untouched and reported. MCP
  server (`sessiontower mcp`, stdio) is a follow-up after v1 exposing the same commands.
- **Rationale**: Constitution VI — agents and the TUI must see the same parser output. The
  owner's current setup keeps a separate Python parser for the skill; this design removes it.
  The marker rule lets upgrades work without ever overwriting a user's own or edited files
  (Constitution II: not an agent transcript, index or settings file).
- **Alternatives considered**: a `--force` overwrite (can destroy a user's edits); asking users
  to copy the file by hand (error-prone, defeats `doctor`'s version check).

## R10. Card art

- **Decision**: Original art only (Constitution VII). Two built-in styles: (a) "wordmark" — an
  extruded, slowly rotating 3D rendering of each agent's short wordmark (`CLAUDE`, `CODEX`,
  `AGY`) or a user-configured glyph override through the braille z-buffer renderer; (b) "still"
  — a static coloured 2x2 quadrant-block monogram for reduce-motion and disabled cards.
  Users may supply their own frames file (plain text frames) or an SVG path to extrude.
- **Rationale**: The prototype's renderer (SDF bevel extrusion, 30 fps, ~1 ms/frame) is
  reusable with any outline; only the third-party outlines/mascots must go.
- **Alternatives considered**: agent logos or mascots (trademarks; Constitution VII); no art
  (loses the recognisable picker the owner's flow is built around; reduce-motion covers users
  who do not want it).

## R11. Distribution

- **Decision**: `dist` (axodotdev, formerly cargo-dist) in GitHub Actions to build all tier-1
  targets, publish GitHub Releases with checksums, a shell/PowerShell installer and a Homebrew
  tap; Scoop bucket, winget manifest and crates.io (`publish-crates.yml`, idempotent sparse-index
  check publishing `sessiontower-core` then `sessiontower`) updated from the release;
  `cargo install sessiontower`.
- **Rationale**: Constitution "built by CI, never by hand"; one tool covers most channels.
- **Alternatives considered**: hand-written release workflow per channel (more to maintain);
  npm or PyPI wrappers around the binary (fast-resume ships via uv/npm; useful later for reach,
  but adds a runtime to install).

## R12. Fixture and drift testing

- **Decision**: `fixtures/<agent>/<format-version>/` holds a miniature copy of the agent's
  store as a directory tree — transcripts plus every side file the adapter reads (Claude
  project folders, Codex `session_index.jsonl`, Antigravity `annotations/*.pbtxt` and
  per-conversation directories) — produced by an `xtask anonymize` command (replaces text
  with same-length lorem, keeps structure, ids and timestamps). Adapters are pointed at a
  fixture root through `agents.<id>.root`; one fixture run per agent that has a variable uses the
  variable instead (`CLAUDE_CONFIG_DIR`, `CODEX_HOME`). Snapshot the parsed `Session`/`Turn` output
  with `insta`. A scheduled CI job installs the latest agent CLIs and runs a smoke
  conversation where possible, to catch format changes early (SC-006).
- **Alternatives considered**: synthetic hand-written transcripts only (miss real-world
  records); keeping un-anonymised real transcripts (privacy, Constitution V spirit).
- **First drift found (2026-12-19, Phase 6)**: against this machine's real stores (1,121
  sessions), 528 sessions reported about 11,000 skipped records, all of them record types
  the adapters did not list yet. Claude Code 2.1.347 adds request, ownership, file-history and
  app bookkeeping records (`api-request*`, `session-owner`, `bridge-session`, `call-started`,
  `cost-state`, `frame-link`, `artifact-*`, `relocated`, `continued-in` and others). Codex adds
  `additional_tools`, `configuration_update` and `realtime_item`, and its 2025 files have an
  untyped header and `{"record_type":"state"}` markers. Antigravity writes one step per tool
  result (`RUN_COMMAND`, `VIEW_FILE`, `CODE_ACTION` and 12 more) and a contentless
  `USER_INPUT` when a prompt is withdrawn. None of these is a turn, so all of them are now
  known and ignored; `tests/drift.rs` keeps a trimmed sample of each. After the change, 34
  warnings remain in 6 sessions, and they are real: lines of broken JSON. The index file moved to
  `index-v4.bin` so cached warnings are recounted. A manual bump is easy to miss: a v4 cache
  written by a development build before the 2025 Codex format was known kept 20 of those
  warnings for an unchanged file ([quickstart-results.md](quickstart-results.md)). Since
  `index-v5.bin` the index and the Antigravity title cache are keyed by a fingerprint of the
  code that parses (`build.rs`: lib.rs, the adapters, the index and every module they name as
  `<module>::`, transitively), and the brief cache by one of the code that makes briefs, so
  entries made by other code are made again. A release that changes only other modules, such
  as `launch.rs` or `relay.rs`, keeps the cache; `config.rs` is inside, through `state.rs`. A
  module used without its name, such as `use crate::text as t`, would escape the scan, so CI
  builds sessiontower-core with only each closure's modules (`SESSIONTOWER_CORE_CLOSURE`),
  which fails then. Files that need parsing are parsed on up to 8 threads, largest first. From
  an empty cache, with the files in the OS cache, a full parse of the 7 GB store took
  20.6–21.4 s on one thread and 5.8–6.2 s after; without them it had taken up to 84 s. The
  first command after an upgrade took 4.1 s, less than from empty because the copy comparisons
  (R5) are kept.
  Two builds of different parsing code that share one cache, such as a release and a development
  build, still parse every store again each time the other one ran.

## R13. Search over the user's own messages

- **Decision** (spec Clarifications Q2, FR-003): the query is split into words (`dir:<text>`
  is taken out first, R14). Each remaining word must match somewhere in the session: fuzzily
  (nucleo) in title, folder or agent name, or as a case-insensitive substring in any of the
  user's messages — different words may hit different messages. Ranking: sessions where all
  words hit fields first (by fuzzy score), then sessions needing messages, then recency. For
  the latter, the row shows the line of the message containing the most message-matched words,
  truncated around the first hit.
- **Bounds**: per session, store the cleaned text of each user message up to its first 2,000
  characters (pasted logs are cut; FR-003 states this limit) — typically a few KB per session,
  kept in the index (R3).
- **Rationale**: fuzzy matching over long free text matches almost anything; substring over
  messages plus fuzzy over short fields keeps results meaningful. No separate full-text index,
  so the first-frame budget holds (Constitution IV).
- **Alternatives considered**: titles only (prototype; misses sessions with poor titles);
  assistant replies too (fast-resume with tantivy; heavier, deferred).

## R14. List order and folder scope

- **Decision** (spec Clarifications Q5): open with all folders, newest first. One key (default
  `Ctrl+D`) toggles "current folder only"; the header shows the state. `dir:<text>` in the
  query narrows by folder substring and combines with other words. The selection is kept by
  `(agent, id)` across toggles.
- **Folder comparison**: normalised absolute paths; case-insensitive on Windows and macOS;
  trailing separators ignored. "Current folder" matches the folder itself, not subfolders.
- **Rationale**: the agents' own pickers already cover "this folder" (`codex resume` filters by
  cwd unless `--all`; `claude --resume` is folder-scoped); cross-agent browsers default to
  all sessions with a folder filter (fast-resume `dir:` / `-d`, agent-sessions `f`).
- **Alternatives considered**: current-folder sessions first, then the rest (no precedent
  found); current folder only with a key for all (what the agents' own pickers already do).

## R15. Secret masking and cross-vendor notice

- **Decision** (spec Clarifications, Q6; FR-018): one masker (`mask.rs`) is applied at every
  exit point where text leaves the tool for another program or agent: `show` in every form
  (`--transcript` pages, `--brief`, `--json`), `list`/`search` output (titles, `via_message`)
  and the relay opening message (title). Matches become `[secret masked]`. The TUI's own screen is not masked (it never
  leaves the machine). The card picker footer reads "<target> will read this conversation
  (secrets in known formats are masked)".
- **Patterns (v1)**: well-known prefixed keys and tokens (e.g. `sk-…`, `sk-ant-…`, `ghp_…`,
  `github_pat_…`, `xox[baprs]-…`, `AKIA…`, `AIza…`), JWTs (three base64url parts), PEM private
  key blocks, `Authorization: Bearer …` values, and the value side of assignments whose name
  contains `password`, `passwd`, `secret`, `token` or `api_key`/`apikey` (`=`, `:` and JSON
  forms). Users may add regexes in config (`relay.extra_secret_patterns`).
- **Rationale**: the receiving agent rarely needs the secret value to continue a task; masking
  known formats prevents the common accident (a pasted key travelling to another vendor)
  without adding a keystroke. Agent files stay untouched (Constitution II).
- **Alternatives considered**: README note only (users would not notice); per-relay
  confirmation (adds a keystroke, conflicts with SC-003); entropy-based detection (noisy on
  hashes, ids and code — rejected for v1).
- **Testing**: a published sample set with at least one example per pattern, plus a
  secret-free sample conversation that must come out unchanged (SC-007).
- **Limits**: unknown formats pass through; documented as best effort.

## R16. Interface language and wide characters

- **Decision** (spec Clarifications, Q7):
  - Strings live in Fluent files (`crates/sessiontower-core/locales/<lang>.ftl`, Project Fluent via
    `fluent-bundle`). `build.rs` embeds every file in that folder, so a new language is one
    new `.ftl` file in a pull request; Fluent handles plurals and word order per language.
  - Language = `ui.language` from config if set, else the OS setting (`sys-locale`: `LANGUAGE` /
    `LC_ALL` / `LC_MESSAGES` / `LANG` on Unix, in that order as `sys-locale` reads them, the
    user UI language on Windows and macOS), else English; `--lang` comes before all of them.
    The first one given decides (`auto` in any case means not given): a chosen language
    without a translation file is shown in English, not in the next one, and `doctor` warns
    about such a `ui.language`. Matching is by primary tag (`ko-KR` → `ko`). Missing keys
    fall back to English one by one.
  - The relay opening message is a Fluent message too, so it follows the same language.
  - Relative times ("3 h ago") come from Fluent messages; absolute times use ISO-like
    `YYYY-MM-DD HH:MM` in local time, which reads correctly in every locale.
  - Text width: every cell computation uses `unicode-width` (as ratatui does); truncation cuts
    on grapheme boundaries (`unicode-segmentation`) and adds `…` only when it fits.
- **Rationale**: the relay opening message decides the language the receiving agent answers
  in, so it must follow the user's language; Fluent is the Rust ecosystem's maintained
  localisation system and keeps translations to one file per language.
- **CI check**: every `.ftl` file is compared with `en.ftl`. A variable English does not
  provide, a message English lacks or a too-long `relay-opening` fails the build for any
  language. Missing messages fail it for the five promised complete languages (`en`, `ko`, `ja`,
  `zh`, `es` in `xtask/src/ftl.rs`); in additional community languages they are shown in English
  and listed in the release notes (SC-008).
- **Alternatives considered**: gettext `.po` (needs tooling, weaker on plurals for some
  languages); plain TOML key/value (no plural or gender rules); English only (Q7 rejected).

## R17. Accessibility

- **Decision** (spec Clarifications, Q8):
  - **No colour-only cues**: rows always show the agent name (or its glyph plus name in the
    header legend); the selected row has a `›` marker and reverse video, not just colour.
  - **Themes**: two built-in palettes — light, each colour ≥ 4.5:1 against white; dark, each
    ≥ 4.5:1 against black (SC-009). `ui.theme = auto | dark | light`; `auto` asks the terminal
    for its background colour (OSC 11, followed by a Device Attributes request; up to 500 ms
    after the first frame), then tries `COLORFGBG`.
    - Exact background known (OSC 11): pick the palette by luminance, then check each palette
      colour against that exact background and replace any below 4.5:1 with the terminal's
      default foreground (FR-021 holds on tinted themes such as Solarized).
    - Only light/dark known (`COLORFGBG`) or declared (`ui.theme = light|dark`): use that
      palette; its colours are verified against white or black respectively, which is the
      background the user declared (FR-021 "as declared").
    - Unknown: no palette colours at all — terminal default colours plus bold, reverse and
      markers, the same rendering as `NO_COLOR` (FR-021).
    Body text always uses the terminal's own default colours; palette colours are accents.
    To protect the 50 ms first-frame budget (Constitution IV), the last detected background is
    remembered per terminal (keyed by `TERM_PROGRAM`, `TERM`, `COLORFGBG`) in the **state**
    directory and the first frame uses it. On every launch the OSC 11 query is then sent once
    in the background after the first frame; if the answer differs (the user changed theme),
    the palette is recomputed and the screen redrawn in place, and the remembered value
    updated (Constitution IV allows stale data first if replaced in place). If no answer
    arrives within the timeout and `COLORFGBG` is not set, the background is unknown for this
    launch: the screen is redrawn in place with no palette colours and the remembered value
    for that key is removed, so a terminal that shares the key with another cannot keep
    inheriting its palette. With nothing remembered, the first frame uses no palette colours
    until the answer arrives.
    The wait ends as soon as the Device Attributes answer arrives, which every terminal sends
    after any OSC 11 answer; only "Device Attributes but no OSC 11" counts as no answer above.
    If nothing at all arrives within 500 ms (a slow SSH link), the remembered value stays,
    `COLORFGBG` is used when nothing is remembered, and a late OSC 11 answer is dropped from the
    input instead of reaching the filter. Input already waiting when the list opens skips the
    query for that launch; characters typed during the wait are passed to the filter.
  - **`NO_COLOR`** (no-color.org): when set and non-empty, no colour is emitted; bold, reverse
    and markers carry the meaning.
  - **Screen-reader mode** (`--screen-reader` or `ui.screen_reader = true`): a separate plain
    front-end over the same core — prompts read from stdin, results written as numbered lines
    (`3. Codex · Fix login redirect · app · 2 h ago`), no alternate screen, no cursor
    addressing, no animation. Flow: query → numbered matches → choose → action (resume /
    relay / preview) → for relay, numbered targets. It shares the compact picker's text and
    the CLI's commands, so it adds a front-end, not new logic (Constitution VI).
  - **Reduce motion** stays as specified; screen-reader mode implies it.
- **Rationale**: a full-screen TUI that relies on colour and constant redraws excludes
  colour-blind users, light-theme users and screen-reader users; the measures above cost a
  front-end and two palettes, not new core logic.
- **Testing**: palette contrast computed in a unit test (WCAG relative-luminance formula),
  including the per-colour fallback against sample tinted backgrounds;
  screen-reader mode covered by snapshot tests of its exact output; a manual pass with NVDA
  (Windows) and VoiceOver (macOS) per release (SC-009).
- **Alternatives considered**: relying on terminal-side accessibility only (full-screen TUIs
  redraw constantly and are effectively unreadable to screen readers); a single palette valid
  on both backgrounds (only a narrow mid-luminance band reaches 4.5:1 on both white and black,
  too few distinguishable colours).

## R18. Two-stage bottom-first Markdown preview, mouse capture lifecycle, and focus model

- **Decision**:
  - **Stage 2 window in core (`sessiontower-core/src/window.rs`)**: Stage 1 renders the cached
    8-turn backward brief immediately (preserving R4's 30 ms cached and 300 ms first-view
    budgets), anchored bottom-first (`scroll_from_bottom = 0`) so the newest message appears
    right away. Truncation notices use `truncated_older: bool` from the reader (never inferred
    from `user_turns`) and print the full unambiguous `<agent>:<full-id>` reference wrapped to
    the pane width. Scrolling upward or entering `Preview` focus triggers Stage 2 via
    `sessiontower_core::window::read_window` (keeping Constitution VI intact and keeping
    `window.rs` outside `build.rs`'s `BRIEF` fingerprint closure). Limits are
    `MAX_WINDOW_TURNS = 300`, `MAX_WINDOW_BYTES = 192 * 1024`, `MAX_WINDOW_TURN_CHARS = 8_000`,
    and `MAX_WINDOW_TURN_BYTES = 20 * 1024` (char-boundary floor), so 8 long Korean/CJK turns
    (`160 KiB`) always fit inside the window. `preview.rs` keeps a single tracked worker
    (`Option<(BriefKey, Job)>`) cancelled/dropped on switch or `clear()`, checks `job_key` on
    `Disconnected`, keeps `content_key` without `title` for scroll preservation, sets
    `want_window` if scroll/focus happens during `Body::Waiting`, caps pre-Stage-2 buffered
    wheel scroll at `last_max_scroll + 15` (at most 5 wheel notches), marks Stage 1 complete
    via `stage1_is_complete` when `!truncated_older` and every non-tool turn is shorter than
    `TURN_LIMIT`, anchors Stage 1 to Stage 2 expansion to the bottom visible line via
    `LineAnchor` (`turns_from_end`, `line_in_turn`, `extra_up`) so expanding older turns above
    the viewport never catapults the view upward, keeps `BorderType::Rounded` on the preview
    frame (using accented bold border colour for focus so the border never merges with a thick
    scrollbar thumb), draws a capped `"▐"` border scrollbar (`draw_border_scrollbar` in
    `list.rs`), and tracks `last_viewport_height` for `page_step()`.
  - **Static UUID replay scan (`brief.rs`)**: Compiling a dynamic 400-UUID alternation regex
    exceeds `regex-syntax`'s literal limit (250) and disables prefilters, costing 2 to 5 MB
    heap and 150 to 350 ms per scan. `prefix_replays` uses a static
    `OnceLock<regex::bytes::Regex>` matching `r#""uuid"\s*:\s*""#` and scans the quoted string
    bytes directly (`saw_backslash` or `keys.contains(val)`).
  - **Zero-dependency linear-time Markdown (`markdown.rs`) and list highlighting (`list.rs`)**:
    Single-pass renderer for headings, bold, Unicode-safe italic (`disallow_preceding_ws` for
    `*2 * 3*`), strike, inline code, links (no `[`, `]`, `\n` in label; one-level balanced
    parentheses in URL), blockquotes, lists and checkboxes, tables, horizontal rules, and
    fenced code blocks with merged equal-style `Span`s (preventing `RenderedCache` bloat) and
    linear-time unclosed delimiter handling (`no_close_*` flags, advancing by `ticks` on
    unclosed backticks). `wrap_line`, `find_last_space_split`, and `tail_fit` iterate over
    grapheme clusters (`UnicodeSegmentation::graphemes(true)`). `highlight_terms` uses
    `partition_point` over `(l_start, l_end, orig_start, orig_end)`. Sticky speaker headers
    use `enum LineKind` so blank spacer lines never duplicate headings and 1-line `Role::Tool`
    rows are never overwritten.
  - **WCAG 4.5:1 contrast across surfaces (`theme.rs`, `list.rs`, `markdown.rs`, `picker.rs`)**:
    Drop `Modifier::DIM` on explicit `Color::Rgb` styles; check code-fence language labels with
    `muted_style()`, inline code / lang badge / highlighted picker card titles with
    `style_on_pill()`, `44..49`-col age text with `on_surface()`, active tab pill with
    `checked_on`, and `keycap_style(true/false)` against explicit backgrounds (never pairing
    `Color::Reset` with `pill_bg`).
  - **Mouse capture lifecycle (`tui/mod.rs`, `app.rs`, `osc.rs`)**: `EnableMouseCapture` runs
    **after** `osc::query(THEME_WAIT)` completes so `?1003h` motion bytes and Windows ConPTY
    VT input toggling cannot interfere with OSC 11 theme detection. On drop,
    `DisableMouseCapture` runs **before** `disable_raw_mode()`. `osc.rs` expires `LateReply`
    after 5 s or 64 swallowed keys and never swallows `Ctrl+C`. Passive `Moved`/`Drag`/`Up`
    events return early without resetting `last_input`, and `bench.rs` waits for
    `!preview.busy()` before sampling `rss_idle_mb` so SC-005 includes live Stage 2 memory.
  - **Precedence, canonical keys, and focus (`config.rs`, `app.rs`, `list.rs`, `picker.rs`)**:
    `shift-tab` and `backtab` canonicalize to `{ code: "backtab", shift: false }`. Fixed keys
    (`esc`, `ctrl-c`, unmodified nav/backspace) and duplicate `[keys]` bindings are rejected
    with `doctor` warnings. Configured `[keys]` win over secondary shortcuts (`Ctrl+R`,
    `Ctrl+L`, `Ctrl+A`, `Ctrl+N/P/J/K/W`, `Ctrl+/`, `Alt+Left/Right`) in both `List` and
    `Preview` focus, and overridden secondary footer items are hidden. `tui-preview-actions`
    uses live formatted `$resume` / `$relay` keys. `Picker` resolves `UNTITLED` per current
    language and skips background list/preview draws when full-screen (`!Picker::modal(area)`).
  - **Phase 11 TUI rendering, ConPTY race fix, CJK modal safety, and 3-layer gate**:
    - `markdown.rs` renders block-level GFM box-grid tables (`render_table_block` with
      backtick/escape-aware cell splitting, water-filling column widths and in-cell wrapping),
      closed 4-sided code boxes, full-width horizontal rules and 4-cell tab stops.
    - `osc.rs` holds an RAII `VtInputGuard` that enables Windows `ENABLE_VIRTUAL_TERMINAL_INPUT`
      before flushing `QUERY`, eliminating a ConPTY startup input-ordering race.
    - `picker.rs` clears width-2 glyphs straddling `modal_rect.x - 1` and `modal_rect.right() - 1`
      before `Clear` + `dialog`, preventing CJK background titles from erasing rounded modal
      corners.
    - `probe.rs` (5 languages x 8 resolutions x 6 themes = 240 combinations), `tests/tui_pty.rs`
      (real PTY integration suite via `portable-pty` + `vt100`) and `xtask/src/budget.rs`
      (60fps scroll/list frame budget check: `0 > 16.67 ms`) form the 3-layer verification gate.
  - **Rationale**: Keeps bottom-first Markdown reading, smooth hover-wheel scrolling, strict
    WCAG contrast, and real-store `< 30 MB` RSS headroom intact without breaking Constitution
    I, IV, V, or VI.

## Comparable projects surveyed

- Browse/resume across agents: angristan/fast-resume (Rust/ratatui, tantivy index, 14 agents
  incl. Antigravity; resumes only in the original agent), jinguo998/agent-sessions (Go;
  incl. Antigravity), materkey/ccfullsearch, fortytwode/claude-browse (fzf).
- Move sessions between agents: jjlien06/cli-handoff (source writes checkpoint via MCP),
  beverlynngroup/session-handoff (plugin + hooks), shouvikkkk/handover (rule-extracted note +
  hook/wrapper), liwala/session-porter (native format conversion),
  AndrewAvery7/claude-codex-bridge (official importer), openonion/handoff.
- Sync between machines (out of scope): perfectra1n/claude-code-sync, claude-session-sync,
  tawanorg/claude-sync, ahmojo/codex-claude-transfer, codexSync — each covers one or two agents.
- Run many agents: asheshgoplani/agent-deck (Go, tmux).
- Gap this project fills: one keystroke flow from finding a closed session to continuing it in
  a different agent, with nothing installed in the agents; terminal-agnostic single binary.
