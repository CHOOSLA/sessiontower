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
doctor-paths = Cache { $cache } · State { $state }
doctor-launch = Last launch · first frame { $first } ms · refresh { $refresh } ms · idle RSS { $rss } MB
doctor-preview = Last preview · first { $first } ms · transcript { $bytes } bytes · cached { $cached } ms

tui-no-agents = No agents or sessions found. Run agent-relay doctor to check the configured locations.
tui-no-sessions = No sessions to display.
tui-terminal-required = The session list needs an interactive terminal. Use agent-relay list for plain output.
tui-error = Could not open the session list. { $detail }
tui-refresh-failed = The background refresh ended before returning the session list.
tui-all-folders = All folders
tui-current-folder = Current folder · { $folder }
tui-filter = Filter    { $query }
tui-help = ↑/↓ Move · { $resume } Resume · { $folder } Folders · { $preview } Preview · Esc Quit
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
