# Source language. Every user-facing string of sessiontower lives here first;
# other .ftl files translate these keys and fall back to English per key.

untitled = (untitled)
diverged-marker = diverged copies
masking-failed = The configured secret masker could not be loaded.
search-no-match = No matching sessions.
resume-not-found = No session matches { $reference }.
resume-ambiguous = More than one session matches { $reference }. Use a longer agent-qualified reference.
resume-diverged = Resume refused because copies of this session have diverged.
resume-unavailable = { $agent } is unavailable. Check that its configured command is installed.
resume-io = Could not resume the session. { $detail }
resume-home = The original folder is unavailable. Resuming from { $folder }.
resume-copied = Placed a copy of the Claude transcript at { $path }.
resume-updated = Updated the older Claude transcript copy at { $path }.

doctor-installed = installed
doctor-unavailable = unavailable
doctor-agent = { $agent } ({ $installed }) · { $sessions } sessions · { $warnings } warnings · { $root }
doctor-warning = Configuration warning · { $detail }
config-unreadable = { $path }: cannot read ({ $detail })
config-invalid-toml = config is not valid TOML, using defaults: { $detail }
config-not-table = { $path }: expected a table
config-unknown-agent = { $path }: unknown agent
config-unknown-section = { $path }: unknown section
config-unknown-key = { $path }: unknown key or invalid value; ignored
config-untranslated = ui.language: there is no translation for `{ $lang }`, so English is used
config-typed-key = { $path }: `{ $key }` is a typed character; it stays in the filter and the default `{ $default }` is kept
config-fixed-key = { $path }: `{ $key }` is reserved for quitting or navigation; the default `{ $default }` is kept
config-duplicate-key = { $path }: `{ $key }` is already bound to { $other }; the default `{ $default }` is kept
config-bad-regex = relay.extra_secret_patterns: `{ $pattern }` is not a valid regex; skipped
config-relay-range = { $path }: { $value } is out of range ({ $min }..{ $max }); using default { $default }
error-session-id = The session ID has characters that agent session IDs never contain.
error-copy-changed = The Claude Code transcript changed while it was being copied; try again.
error-copy-destination = { $path } is in the way of the copy: it is not a regular file.
error-command = The command `{ $command }` is empty or has an unclosed quote.
error-program-missing = { $program } was not found on PATH.
error-batch-file = { $program } is a batch file, which cannot receive these arguments intact. Set use_shell = true under [launch], or point the command at the agent's .exe.
doctor-color = Colour warning · { $agent } colour { $color } is { $ratio }:1 against the background { $background } (needs 4.5:1), so the default colour is used
doctor-paths = Cache { $cache } · State { $state }
doctor-launch = Last launch · first frame { $first } ms · refresh { $refresh } ms · idle RSS { $rss } MB
doctor-preview = Last preview · first { $first } ms · transcript { $bytes } bytes · cached { $cached } ms
doctor-picker = Last picker · slowest art frame { $frame } ms

tui-no-agents = No agents or sessions found. Run sessiontower doctor to check the configured locations.
tui-no-sessions = No sessions to display.
tui-loading-sessions = Loading sessions…
tui-terminal-required = The session list needs an interactive terminal. Use sessiontower list for plain output.
tui-error = Could not open the session list. { $detail }
tui-refresh-failed = The background refresh ended before returning the session list.
tui-search-title = Search
tui-search-placeholder = Search titles, folders (dir:), agents (agent:), or your messages…
tui-sessions-title = Sessions
tui-agent-all = All
tui-refreshing = Refreshing…
tui-warnings-badge = ! skipped records (doctor)
tui-scope-all = All folders
tui-scope-here = Folder: { $folder }
tui-action-resume = Resume
tui-action-relay = Relay
tui-action-new = New
tui-action-agent = Agent
tui-action-folder = Folder
tui-action-preview = Preview
tui-action-focus = Chat scroll
tui-action-lang = Lang
tui-action-scroll = Scroll
tui-action-page = Page
tui-lang-badge = EN
tui-action-back = Back to list
tui-action-quit = Quit
tui-preview-focused = Preview [Scroll]
tui-preview-loading-full = Loading earlier turns…
tui-preview-latest = Latest
tui-preview-wheel = Wheel
tui-preview-actions = { $resume }: Resume in { $agent }   { $relay }: Relay to another AI
tui-preview-diverged = ! Diverged copies - Resume disabled, { $relay } relay available
tui-preview-turns = { $count } turns
tui-preview-clipped = … earlier lines above (Wheel / Alt+↑ for older turns)
tui-preview-capped = … earlier turns omitted - open full transcript: sessiontower show { $ref } --transcript
tui-time-now = just now
tui-time-minutes = { $count } min ago
tui-time-hours = { $count } h ago
tui-time-days = { $count } d ago
bench-missing-open = The benchmark script must begin with open.
bench-invalid = Invalid benchmark step · { $step }
bench-with-command = The benchmark script must be used without a subcommand.
bench-refresh-timeout = The benchmark timed out waiting for the session refresh.
bench-cached-count = Expected { $expected } cached sessions before refresh and found { $actual }.
brief-header =
    { $agent } · { $title } · { $id }
    { $cwd }
    { $first } → { $last } · { $turns } user turns
brief-unknown = —
brief-user = User
brief-assistant = Assistant
brief-tool = Tool
brief-io = Could not read the session preview. { $detail }
brief-title = Preview
brief-loading = Loading recent turns…
brief-empty = No turns to preview.
brief-unavailable = Session preview is unavailable.
bench-preview-failed = The selected preview did not render.
bench-preview-timeout = The benchmark timed out waiting for a preview.

# Relay (contracts/cli.md "Relay opening message"). A line may not start with `[` in Fluent,
# hence { "[" }. relay-opening must stay ≤ 500 characters
# in every language; the receiving agent answers in this language.
relay-opening =
    { "[" }sessiontower] Continue my { $agent } conversation { $identity }.
    Load it first by running: { $load }
    It prints the conversation in pages; read every page (each page ends with the command for the next).
    Then tell me in a few lines what was decided and what is next, and continue from there.
    If you cannot run the command, say so instead of guessing.
relay-identity = "{ $title }" ({ $id }, folder: { $folder })
relay-identity-no-folder = "{ $title }" ({ $id })
relay-identity-id-only = { $id }
relay-opening-pwsh = In PowerShell, put & before the quoted path.
relay-opening-bundle =
    { "[" }sessiontower] Continue my { $agent } conversation { $identity }.
    First, read this handoff brief once (secrets in known formats are masked): { $brief }
    Only if you need earlier details or full text of a truncated turn, search or read: { $transcript }
relay-opening-bundle-note = User instruction: { $note }
relay-opening-bundle-note-pointer = Read the user's instruction under "Steering instruction" at the top of BRIEF.md.
relay-opening-bundle-closing = Then summarize in a few lines what was decided and what is next, and continue from there.
relay-note-truncated = Note: steering instruction exceeded 300 characters and was truncated inline.
relay-staging-fallback = Notice: staged bundle fell back ({ $reason }).
relay-rollback-partial = Warning: could not fully clean up staged bundle at { $path }; remove it manually or run sessiontower relay --clean.
relay-clean-summary = Removed { $removed } bundles, pruned { $pruned } missing entries, { $remaining } remaining, { $skipped } skipped as unverified.
doctor-handoff-bundles = Handoff bundles: { $active } active, { $expired } expired removed, { $roots } roots, { $skipped } skipped unverified, { $backups } corrupt backups
relay-session-name = relay: { $title }
relay-unsafe-path = This program's path has a character that cannot be quoted safely for every shell. Put sessiontower on PATH and try again.
relay-too-long = The relay message would be longer than 1,200 characters. Install sessiontower in a shorter path or put it on PATH.
relay-io = Could not start the agent. { $detail }
new-folder-missing = The folder { $folder } does not exist.
show-usage = Choose --brief, --transcript or --json.
transcript-io = Could not read the session transcript. { $detail }
transcript-page-range = Page { $page } does not exist; this transcript has { $total } pages.
picker-relay-title = Relay · { $title }
picker-new-title = New session · { $folder }
picker-relay-notice = { $target } will read this conversation (secrets in known formats are masked)
picker-new-notice = { $agent } starts a new session in { $folder }
picker-disabled = { $agent } is not installed, so it cannot be chosen.
picker-none = No agents are enabled.
picker-checking = Checking which agents are installed…
picker-checking-card = checking…
picker-not-installed = not installed
picker-same-agent = new session
picker-card-relay = Relay here
picker-card-new = Start new
picker-help = 1–{ $last } Choose · ←/→ Move · Enter Choose · Esc Back
picker-pill-note = n Note
picker-pill-slice = s Slice
picker-pill-folder = d Folder
picker-pill-copy = c Copy
picker-pill-export = e Export
picker-copy-confirmed = Copied { $chars } chars to clipboard ({ $masked } secrets masked)
picker-copy-osc52 = Sent { $chars } chars via OSC 52 (terminal support required; { $masked } secrets masked)
picker-copy-fallback = Clipboard unavailable; saved to { $path }
picker-export-saved = Saved handoff to { $path } ({ $chars } chars, { $masked } secrets masked)
picker-export-error = Export failed: { $detail }
picker-slice-smart = Smart
picker-slice-last = Last { $count }
picker-slice-top = From top
picker-slice-full = Full
picker-folder-session = Session
picker-folder-current = Current
picker-note-label = Note:
picker-note-hint = Type instruction, Enter save, Esc cancel, Ctrl+U clear
picker-note-limit = Note limit reached (4,096 chars max); input ignored
picker-anchor-fallback = Notice: preview top turn could not be uniquely matched; using Smart brief.
plain-intro = sessiontower, screen-reader mode. Sessions are listed newest first.
plain-matches = { $count ->
    [one] 1 session:
   *[other] { $count } sessions:
}
plain-no-matches = No sessions match.
plain-more = { $count } more; type words to narrow the list.
plain-choose = Type a number to choose a session, words to search, n for a new session, or q to quit:
plain-actions = Type r to resume, t to relay to another agent, p to preview, b to go back, or q to quit:
plain-via-message = Matched in a message: { $line }
plain-relay-to = Relay to:
plain-relay-notice = The agent you choose will read this conversation (secrets in known formats are masked).
plain-new-with = New session with:
plain-agent-choose = Type the number of an agent, or b to go back:
plain-relay-choose = Type the number of an agent, n for note, s for slice, d for folder, c to copy, e to export, or b to go back:
plain-note-prompt = Enter steering note (empty clears):
plain-note-saved = Note saved: { $note }
plain-note-cleared = Note cleared.
plain-slice-prompt = Slice: 1 Smart, 2 Last 5, 3 Last 15, 4 Last 30, 5 Full (b to cancel):
plain-slice-set = Slice set to: { $slice }
plain-folder-set = Target folder set to: { $folder }
plain-invalid = That is not one of the choices.
skill-none = No agent to install the skill for: none of the chosen agents is installed or has a home folder here.
skill-dry-run = Dry run: nothing is written.
skill-would-write = { $agent }: would write the skill to { $folder }
skill-would-upgrade = { $agent }: would update the skill in { $folder }
skill-written = { $agent }: skill written to { $folder }
skill-upgraded = { $agent }: skill updated in { $folder }
skill-current = { $agent }: the skill in { $folder } is up to date
skill-foreign = { $agent }: { $folder } exists and was not written by sessiontower; nothing written there
skill-edited = { $agent }: { $file } in { $folder } was changed or removed since sessiontower wrote it; nothing written there
skill-io = { $agent }: could not write the skill to { $folder }. { $detail }
doctor-skill-outdated = Skill warning · the { $agent } skill in { $folder } is older than this sessiontower; run sessiontower skill install
skill-newer = { $agent }: the skill in { $folder } was written by a newer sessiontower; left as it is
skill-disabled = { $agent } is turned off in the config (agents.{ $id }.enabled = false); nothing written for it

# Command-line help. `cli-<command>` describes a command, `cli-arg-<option>` an option shared
# by commands, and `cli-<command>-<option>` one that a command words differently.
cli-usage = Usage:
cli-commands = Commands
cli-arguments = Arguments
cli-options = Options
cli-about = Find, resume and relay coding-agent sessions
cli-arg-screen-reader = Plain line-by-line front-end instead of the full-screen list
cli-arg-lang = Interface language for this run, such as en, ko, ja, zh or es (overrides ui.language)
cli-arg-after-exit = What stays open after the agent exits: shell or close (overrides launch.after_exit)
cli-arg-help = Print help
cli-arg-version = Print version
cli-help = Print this message or the help of the given command
cli-help-subcommand = The command to show help for
cli-list = Sessions newest first
cli-arg-agents = Only this agent's sessions: claude, codex or agy; repeat for more
cli-arg-limit = At most N sessions
cli-arg-cwd = Only sessions started in this folder
cli-arg-json = Print JSON for other programs
cli-search = Same matching as the list filter
cli-arg-query = Words to find in titles, folders and messages (supports dir: and agent:)
cli-show = Show a session: preview brief, paged transcript, or whole transcript as JSON
cli-arg-reference = The session: agent:id such as codex:019b2c4e, or an id prefix unique across agents
cli-arg-brief = The preview brief, as in the list's preview pane
cli-arg-last = Latest N turns to include (brief default 8; also filters --transcript)
cli-show-from-turn = Show conversational turns starting from 1-based turn N (with --transcript)
cli-arg-transcript = The cleaned transcript, one page at a time
cli-arg-page = Page of the transcript (default 1)
cli-resume = Resume a session in its own agent and folder
cli-arg-print = Print the command instead of running it
cli-relay = Start another agent (or a new session of the same one) on this session
cli-arg-to = The agent to start: claude, codex or agy
cli-relay-copy = Copy a secret-masked Markdown handoff document to the clipboard (or OSC 52 on SSH TTY)
cli-relay-output = Write a secret-masked Markdown handoff document to PATH (or an auto-named file)
cli-relay-note = Optional steering instruction to include in the handoff
cli-relay-last = Include only the latest N conversational turns
cli-relay-from-turn = Include conversational turns starting from 1-based turn N
cli-relay-full = Include all conversational turns in the handoff
cli-relay-cwd = Working or default export folder: session, here or an existing PATH
cli-relay-no-bundle = Skip staging bundle files and use the command-based opening prompt
cli-relay-clean = Remove all tracked handoff bundles and prune missing registry entries
cli-relay-json = Print JSON for --copy, --output, --clean or --to --print
cli-new = Start a new session of an agent
cli-arg-agent = The agent: claude, codex or agy
cli-new-cwd = Folder to start in (default: the current folder)
cli-integrate = Print the key-binding snippet for a terminal or shell
cli-arg-target = wezterm, tmux, zellij, ghostty, kitty, alacritty, rio, foot, wt (windows-terminal), zsh, bash, fish, pwsh (powershell), nushell (nu), elvish, xonsh or clink (cmd)
cli-skill = Optional companion skill
cli-skill-install = Create sessiontower/ in agents' skill folders
cli-skill-install-agents = Only for this agent: claude, codex or agy; repeat for more (default: every agent in use)
cli-arg-dry-run = Show what would be written, without writing
cli-doctor = Agents found, locations, counts and last-launch timings
