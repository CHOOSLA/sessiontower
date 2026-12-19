# Source language. Every user-facing string of agent-relay lives here first;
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
doctor-color = Colour warning · { $agent } colour { $color } is { $ratio }:1 against the background { $background } (needs 4.5:1), so the default colour is used
doctor-paths = Cache { $cache } · State { $state }
doctor-launch = Last launch · first frame { $first } ms · refresh { $refresh } ms · idle RSS { $rss } MB
doctor-preview = Last preview · first { $first } ms · transcript { $bytes } bytes · cached { $cached } ms
doctor-picker = Last picker · slowest art frame { $frame } ms

tui-no-agents = No agents or sessions found. Run agent-relay doctor to check the configured locations.
tui-no-sessions = No sessions to display.
tui-terminal-required = The session list needs an interactive terminal. Use agent-relay list for plain output.
tui-error = Could not open the session list. { $detail }
tui-refresh-failed = The background refresh ended before returning the session list.
tui-all-folders = All folders
tui-current-folder = Current folder · { $folder }
tui-filter = Filter    { $query }
tui-help = ↑/↓ Move · { $resume } Resume · { $relay } Relay · { $new } New · { $folder } Folders · { $preview } Preview · Esc Quit
tui-skipped-records = Some records were skipped. Check agent-relay doctor and update agent-relay.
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
brief-scroll-title = Preview · Alt+↑/↓ Turns
brief-loading = Loading recent turns…
brief-empty = No turns to preview.
brief-unavailable = Session preview is unavailable.
bench-preview-failed = The selected preview did not render.
bench-preview-timeout = The benchmark timed out waiting for a preview.

# Relay (contracts/cli.md "Relay opening message"). A line may not start with `[` in Fluent,
# hence { "[" }. relay-opening must stay ≤ 500 characters
# in every language; the receiving agent answers in this language.
relay-opening =
    { "[" }agent-relay] Continue my { $agent } conversation { $identity }.
    Load it first by running: { $load }
    It prints the conversation in pages; read every page (each page ends with the command for the next).
    Then tell me in a few lines what was decided and what is next, and continue from there.
    If you cannot run the command, say so instead of guessing.
relay-identity = "{ $title }" ({ $id }, folder: { $folder })
relay-identity-no-folder = "{ $title }" ({ $id })
relay-identity-id-only = { $id }
relay-opening-pwsh = In PowerShell, put & before the quoted path.
relay-session-name = relay: { $title }
relay-unsafe-path = This program's path has a character that cannot be quoted safely for every shell. Put agent-relay on PATH and try again.
relay-too-long = The relay message would be longer than 1,200 characters. Install agent-relay in a shorter path or put it on PATH.
relay-io = Could not start the agent. { $detail }
relay-batch-file = Could not start the agent: { $program } is a batch file, which cannot receive this message. Set use_shell = true under [launch], or point the command at the agent's .exe.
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
picker-help = 1–{ $last } Choose · ←/→ Move · Enter Choose · Esc Back
plain-intro = agent-relay, screen-reader mode. Sessions are listed newest first.
plain-matches = { $count ->
    [one] 1 session:
   *[other] { $count } sessions:
}
plain-no-matches = No sessions match.
plain-more = { $count } more; type words to narrow the list.
plain-choose = Type a number to choose a session, words to search, n for a new session, or q to quit:
plain-actions = Type r to resume, t to relay to another agent, p to preview, b to go back, or q to quit:
plain-relay-to = Relay to:
plain-new-with = New session with:
plain-agent-choose = Type the number of an agent, or b to go back:
plain-invalid = That is not one of the choices.
skill-none = No agent to install the skill for: none of the chosen agents is installed or has a home folder here.
skill-dry-run = Dry run: nothing is written.
skill-would-write = { $agent }: would write the skill to { $folder }
skill-would-upgrade = { $agent }: would update the skill in { $folder }
skill-written = { $agent }: skill written to { $folder }
skill-upgraded = { $agent }: skill updated in { $folder }
skill-current = { $agent }: the skill in { $folder } is up to date
skill-foreign = { $agent }: { $folder } exists and was not written by agent-relay; nothing written there
skill-edited = { $agent }: { $file } in { $folder } was changed or removed since agent-relay wrote it; nothing written there
skill-io = { $agent }: could not write the skill to { $folder }. { $detail }
doctor-skill-outdated = Skill warning · the { $agent } skill in { $folder } is older than this agent-relay; run agent-relay skill install
skill-newer = { $agent }: the skill in { $folder } was written by a newer agent-relay; left as it is
skill-disabled = { $agent } is turned off in the config (agents.{ $id }.enabled = false); nothing written for it
