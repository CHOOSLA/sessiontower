# CLI Contract (`sessiontower`, JSON schema v1)

Every command that produces data accepts `--json` (machine output, stable within a MAJOR
version). Human output may change freely, except the `show --transcript` page format below,
which other agents follow and is part of the versioned contract. Errors go to stderr; JSON errors are
`{"error": {"code": "...", "message": "..."}}`, where `code` is stable and `message` is for
people, in the interface language.

Global options: `--screen-reader` (plain line-by-line front-end instead of the TUI, research
R17), `--lang <tag>` (overrides `ui.language` for this run), `--after-exit shell|close`
(overrides `launch.after_exit` for this run; popup and shell-widget integrations pass
`close`). Live language cycling in the TUI (`Ctrl+L` or clicking the language badge) applies
for the rest of that run, including any relay opening message launched from it, without
modifying `config.toml`. JSON data and keys are never translated; human output follows the
interface language, `--help` included (clap's own usage-error sentences stay English). TUI
keys and mouse rules: [keys.md](keys.md).

Secret masking (FR-018, research R15) applies to every output another program or agent can
read: `list`, `search` and `show` in every form (`--json`, `--brief`, `--transcript`; titles,
`via_message`, turns) and the relay opening message. The TUI's own screen is not masked.

`<ref>` = `<agent>:<id-or-unique-prefix>` (e.g. `codex:019b2c4e`) or a bare id prefix unique
across agents.

| Command | Purpose | Exit codes |
|---------|---------|------------|
| `sessiontower` | Open the TUI (list → preview → resume / relay / new) | see below; 9 no agents found; 11 standard input or output is not a terminal (use `--screen-reader` or a command) |
| `sessiontower list [--agent A]... [--limit N] [--cwd PATH] [--json]` | Sessions newest first; all of them unless `--limit` | 0 |
| `sessiontower search <query> [--agent A]... [--limit N] [--json]` | Same matching as the TUI filter, including case-insensitive `dir:<text>` and `agent:<prefix>` tokens (FR-003, FR-017, research R13) | 0; 1 no match |
| `sessiontower show <ref> --brief [--last N] [--json]` | Preview brief (requires one of `--brief`, `--transcript`, or `--json`; bare `show` exits 2) | 0; 2 missing flag; 3 ref not found; 4 ambiguous |
| `sessiontower show <ref> --transcript [--page N]` | Cleaned transcript page (FR-016), ≤ 20,000 chars, footer `page i/n` + next command; used by relay | 0; 3/4; 7 page out of range |
| `sessiontower show <ref> --json` | Whole cleaned transcript as JSON (unpaged) | 0; 3/4 |
| `sessiontower resume <ref> [--print]` | Resume in original agent/folder; `--print` shows the command only | see below; 5 the session's agent is not installed; 8 refused: diverged copies of the session (research R5) |
| `sessiontower relay <ref> --to <agent> [--print]` | Start target agent with the opening message; `--print` shows the command only | see below; 5 target not installed; 10 opening message cannot fit (see Rules) |
| `sessiontower new <agent> [--cwd PATH] [--print]` | Start a new session (FR-006) | see below; 5 not installed |
| `sessiontower integrate <wezterm\|tmux\|zellij\|kitty\|wt\|zsh\|bash\|fish\|pwsh>` | Print snippet | 0 |
| `sessiontower skill install [--agent A]... [--dry-run]` | Optional: create `sessiontower/` in agents' skill folders; relay does not need it. Writes only when the folder is absent, or when it holds this tool's marker file and its files are unchanged since this tool wrote them (upgrade). Never overwrites anything else. | 0; 1 no agent in use, a named agent is disabled, or a write failed; 6 folder exists and was not written by this tool, or was edited (nothing written; message says which) |
| `sessiontower doctor [--json]` | Agents found, roots, counts, skipped records, cache and state paths, timings of last launch | 0; 1 problems found |

**Exit codes of commands that start an agent** (`sessiontower`, `resume`, `relay`, `new`): the
tool's own codes (3, 4, 5, 8, 9, 10, 11) are returned only when it fails before an agent
starts. Once an agent has started, the process exit code is that of the agent, or of the shell
left behind when `after_exit = shell`; callers must not interpret it as a tool error.

Exit code 2 is reserved for command-line usage errors (unknown option, missing argument) in
every command.

The MCP server (`sessiontower mcp`) is a follow-up after v1 and not part of this contract.

## JSON shapes

`list`:

```json
{"version": 1, "sessions": [
  {"agent": "codex", "id": "019b2c4e-…", "title": "Fix login redirect",
   "cwd": "/home/u/app", "first_at": "2026-12-07T07:21:00Z", "last_at": "2026-12-07T09:46:00Z",
   "user_turns": 18, "transcript": "/home/u/.codex/sessions/…jsonl", "warnings": 0,
   "diverged": false}
]}
```

`diverged` is true when the session has copies that are not prefixes of one another; resume
is then refused with exit 8 (research R5).

`search`: same as `list`, and each session also has `"via_message"` — the line of the user
message containing the most message-matched words when any query word matched only through
messages, otherwise `null`.

`show --brief --json`:

```json
{"version": 1, "session": { …as in list… },
 "tail": [{"role": "user", "at": "…", "text": "…"}, {"role": "assistant", "at": "…", "text": "…"}]}
```

`tail` holds the last N turns (default 8), each cut to 1,200 characters, as in the TUI pane.

`show --json`:

```json
{"version": 1, "session": { …as in list… },
 "turns": [{"role": "user", "at": "…", "text": "…"}, {"role": "assistant", "at": "…", "text": "…"},
           {"role": "tool", "at": "…", "text": "Edit: src/main.rs"}]}
```

`doctor --json`: `{"version":1,"agents":[{"id","installed","root","sessions","warnings","skill_installed"}],"cache":{"path","entries","bytes"},"state":{"path"},"config_warnings":["<text>"],"color_warnings":[{"agent","color","background","ratio"}],"skill_warnings":[{"agent","folder"}],"last_launch":{"first_frame_ms","refresh_ms","preview_cached_max_ms","preview_first_max_ms","preview_first_bytes","animation_frame_max_ms","rss_idle_mb"}}`

These are read from `LaunchStats` in the state directory (data-model), written by the TUI at
exit, so `doctor` and CI can check the Constitution IV budgets, SC-002 and SC-005.

## Relay opening message (text contract)

```
[sessiontower] Continue my <source-agent> conversation "<title>" (<short-id>, folder: <cwd>).
Load it first by running: <bin> show <agent>:<id> --transcript
It prints the conversation in pages; read every page (each page ends with the command for the next).
Then tell me in a few lines what was decided and what is next, and continue from there.
If you cannot run the command, say so instead of guessing.
```

Rules:

- Contains no transcript body (only the masked title); total length ≤ 1,200 characters
  (research R6). To keep that limit in every language: the title is cut to 100 characters and
  the folder to 200 characters, both on grapheme boundaries with `…` (the folder is cut in the
  middle); the load command is never cut; each locale's `relay-opening` text is at most 500
  characters (CI check). If the message would still exceed 1,200 characters, the folder is
  left out, then the title is replaced by the short id; if the load command alone still makes
  it too long, the relay is not started and exits with 10.
- `<bin>` is how the target agent should call this tool, decided once per relay:
  - if `sessiontower` resolves to this same binary in the shell the agent is started from
    (with `use_shell = true` the user's login shell is asked once, via `command -v` or
    `Get-Command`, since it may rebuild PATH; otherwise the tool's own PATH is searched), the
    bare name `sessiontower`;
  - otherwise this binary's absolute path including its file name (e.g.
    `C:/Users/Jane Doe/AppData/Local/sessiontower/sessiontower.exe`), with forward slashes; when
    it contains a space it is wrapped in double quotes, and the message adds the localised line
    "In PowerShell, put `&` before the quoted path." If the path contains a character that
    double quotes do not protect in every shell (`"`, `$`, `` ` ``, `%`, `!`), it is not used:
    the relay exits with 10 and asks the user to put `sessiontower` on PATH.
  The same `<bin>` is used in every page footer. Quickstart 6 runs once with the binary in a
  folder whose path contains a space.
- The fixed lines are the Fluent message `relay-opening` in the interface language
  (research R16); the English text above is the source string.
- The card picker shows one footer line before a choice is made:
  `<target> will read this conversation (secrets in known formats are masked)` (FR-018).
  Screen-reader mode has no highlighted card, so it prints `The agent you choose will read
  this conversation (secrets in known formats are masked).` before asking for the number.
- Transcript page format (`show --transcript`), versioned with the JSON schema MAJOR and not
  translated, so agents can rely on it in any interface language: a header with agent, title, folder, time span,
  turn count and number of masked secrets on page 1; turns as `### <role> · <time>` (role is the fixed token `user`, `assistant` or `tool`) followed
  by text, tool calls as one line `· <tool>: <target>`; footer
  `— page i/n — next: <bin> show <agent>:<id> --transcript --page <i+1>`
  (last page: `— page n/n — end —`).
