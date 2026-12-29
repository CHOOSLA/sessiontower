# Feature Specification: Session Relay — find, resume and relay coding-agent sessions

**Feature Branch**: `main` (no feature branch; Spec Kit git extension not installed)

**Created**: 2026-12-09

**Status**: Draft

**Input**: User description: "Generalise my personal setup — one hotkey opens a list of past
Claude Code, Codex and Antigravity conversations with a preview; Enter resumes one, Tab hands it
off to another agent through an animated three-card picker — so that as many people as possible
can use it, without running several heavy agent desktop apps side by side."

## Context

Developers now use more than one terminal coding agent. Each agent keeps its own history and
offers only its own resume picker, scoped to one agent and often to one directory. Seeing several conversations at once means opening several desktop
apps, which is slow and memory-hungry. Existing open-source tools either browse history *or*
move a session between agents, but not both in one flow: the leading browser (fast-resume)
resumes only in the original agent, and the relay tools assume the source session is still open
or require installing skills, MCP servers or hooks.

This feature delivers one fast, local, terminal-native flow: **see every session → preview →
resume, or relay it to a different agent**.

## Clarifications

### Session 2026-12-09

- Q: When a session is relayed, how does the receiving agent get the previous conversation's
  context? → A: The target agent is started with a short opening message asking it to load and
  continue the source conversation, and the message contains the read-only command that prints
  that conversation's cleaned transcript. The receiving agent reads the transcript and
  summarises it itself. Nothing has to be installed; the companion skill is optional. The
  transcript excludes compaction summaries and duplicated records.
- Q: When the user types in the list, what text is matched? → A: Title, folder and agent name,
  plus every message the user typed in that session. Assistant replies are not searched in v1.
- Q: Which agents does v1 support? → A: Claude Code, Codex CLI and Antigravity CLI. Other
  agents (Gemini CLI, OpenCode, …) are added after v1 as new adapters; the adapter structure
  must not need changes elsewhere to add one.
- Q: Does v1 handle sessions that arrive from other machines through sync? → A: No. v1 handles
  sessions stored on this machine and assumes no sync method. Only sync-independent cases are
  handled: a missing recorded folder falls back to home with a notice, and a session id seen
  twice is listed once. Cross-machine sync is out of scope.
- Q: In what order does the list open? → A: All sessions from every folder, newest first. One
  key narrows the list to sessions of the current folder and back, and typing `dir:<text>` in
  the filter narrows by folder.
- Q: When relaying, how is the fact handled that the conversation goes to another vendor's AI?
  → A: The card picker shows a one-line notice that the conversation's content will be read
  by the chosen agent, and the transcript printed for relay masks common secret formats (API
  keys, access tokens, private keys, password/secret/token assignments) as `[secret masked]`.
  The agent's own files are not changed; only the printed output is masked. No extra
  confirmation step.
- Q: How is the interface language chosen, and which languages ship in v1? → A: It follows the
  operating system's language setting, falls back to English, and can be set in config. v1
  ships English and Korean; further languages are added as one translation file each. The
  relay opening message uses the same language.
- Q: How far does v1 go on accessibility? → A: Keyboard-only use and reduce motion (already
  specified), plus: colour is never the only cue (agent name or glyph always shown as text),
  `NO_COLOR` is honoured, text contrast is at least 4.5:1 on both light and dark terminal
  backgrounds, and a screen-reader mode prints a numbered list and plain prompts line by line
  with no redraws or animation, enabled by config or a command-line option.

### Session 2026-12-09 (second)

- Q: With thousands of sessions, does the list hold all of them from the start? → A: Yes, the
  list always holds every session. A cap on the number of results applies only to output
  requested by other programs.
- Q: When several words are typed, where must they be found? → A: Each word may be found
  anywhere in the session — title, folder, agent name or any of the user's messages — and
  different words may be in different messages. Sessions matched by title, folder or agent
  name alone rank above sessions that needed messages, and the message line holding the most
  words is shown.
- Q: After a Claude session is resumed from a copy placed under home and continued there,
  which file is the session? → A: The copy, when it begins with the original's full content
  and only adds to it; later resumes use it directly. When the two files differ before the end
  of the shorter one, neither is assumed to be the session: resume is refused with the reason.
- Q: The terminal's background is only known after asking it at each launch; what colours does
  the first screen use before the answer arrives? → A: The colours chosen for the background
  known from the previous launch. When the answer arrives and differs, the screen is redrawn
  in place with colours for the new background.

## User Scenarios & Testing *(mandatory)*

### User Story 1 - Find and resume any past session from one list (Priority: P1)

A developer presses one key (or types one short command) in any terminal. A full-screen list
appears showing recent sessions from every installed agent, newest first, each with agent,
title, project folder and "last active" time. They type a few letters to filter, look at a
preview of the selected session, and press Enter. The original agent opens that session in the
session's own project folder.

**Why this priority**: This alone replaces three separate per-agent pickers and is the
everyday entry point. Every other story builds on the list.

**Independent Test**: With histories from at least two agents on disk, launch, filter to a
session from each agent, press Enter, and confirm the right agent resumes the right session
in the right folder.

**Acceptance Scenarios**:

1. **Given** sessions exist for Claude Code, Codex and Antigravity, **When** the user launches
   the list, **Then** sessions from all three appear in one list ordered by last activity.
2. **Given** the list is open, **When** the user types part of a title, folder name, or
   something they once asked in that session, **Then** only matching sessions remain and the
   best match is selected.
3. **Given** a session is selected, **When** the user presses Enter, **Then** the list closes
   and that agent resumes that session with the session's project folder as working directory.
4. **Given** a session's project folder no longer exists, **When** the user resumes it,
   **Then** it resumes from the home folder and the user is told why.
5. **Given** only one agent is installed, **When** the user launches the list, **Then** the
   tool works with that agent alone and shows no errors about the others.
6. **Given** the list was opened from a project folder, **When** the user presses the
   folder-toggle key, **Then** only that folder's sessions remain, and pressing it again shows
   all sessions with the same session still selected.

---

### User Story 2 - Preview a session before opening it (Priority: P1)

While moving through the list, a side pane shows a short brief of the highlighted session:
title, time span, number of user turns, working folder, and the last few exchanges.

**Why this priority**: Titles are often vague ("fix bug"). Without a preview users open the
wrong session, which costs far more time than the list saves.

**Independent Test**: Move the selection through ten sessions of different agents and confirm
each preview matches the session's actual last exchanges.

**Acceptance Scenarios**:

1. **Given** a session is highlighted, **When** the selection settles, **Then** the preview
   shows its last exchanges labelled by speaker.
2. **Given** a very large session (tens of MB), **When** it is previewed a second time,
   **Then** the preview appears without a noticeable wait.
3. **Given** a narrow terminal, **When** the user toggles the preview, **Then** it hides or
   shows without losing the selection.

---

### User Story 3 - Relay a session to a different agent (Priority: P2)

The user highlights a session and presses Tab. A centred picker shows one card per supported
agent (agents that are not installed appear disabled), with the session's own agent last ("new
session of the same agent"). Choosing a card starts
that agent in the session's project folder, already given the context of the original
conversation, so the user can continue the task there. Esc returns to the list with the same
filter and selection.

**Why this priority**: This is the differentiator — no other tool combines finding and
relaying in one keystroke flow — but it depends on Stories 1–2.

**Independent Test**: Relay a Claude Code session to Codex; confirm Codex starts in the
right folder and its first reply shows it knows what the original conversation was about.

**Acceptance Scenarios**:

1. **Given** a Claude Code session is highlighted, **When** the user presses Tab and picks
   Codex, **Then** Codex starts in that session's folder with an opening message that names
   the original agent, session and title and gives the command to load that conversation, and
   Codex's first reply shows it has read the conversation.
2. **Given** no skill, MCP server or hook is installed for the target agent, **When** relayed,
   **Then** scenario 1 still holds; if the companion skill is installed, the agent may load the
   conversation through it instead, with the same result.
3. **Given** the picker is open, **When** the user presses Esc, **Then** the list reappears
   with the same filter text and the same session selected.
4. **Given** the terminal is smaller than 80 columns × 24 rows, **When** Tab is pressed,
   **Then** a compact text picker is shown instead.
5. **Given** a session in which the user pasted an API key, **When** it is relayed, **Then**
   the picker said the conversation will be read by the target agent, and the transcript the
   target agent loads shows `[secret masked]` where the key was.
6. **Given** the user picks the same agent, **When** relayed, **Then** a new session of that
   agent starts with the relay opening message (the original session stays untouched).

---

### User Story 4 - Install once, use in any terminal (Priority: P2)

A user on macOS, Linux or Windows installs the tool with their usual package manager and binds
it to a key in their terminal, multiplexer or shell by copying a provided snippet (WezTerm,
tmux, Zellij, kitty, Windows Terminal, plain zsh/bash/fish/PowerShell key binding).

**Why this priority**: Reach. A great flow that only works in one terminal stays a personal
dotfile.

**Independent Test**: On a clean machine of each OS, install via the documented channel, add
one snippet, press the key, and reach Story 1's list without installing anything else.

**Acceptance Scenarios**:

1. **Given** a clean machine with at least one agent installed, **When** the user installs the
   tool and runs it, **Then** it works with no further dependencies and no configuration file.
2. **Given** a supported terminal or shell, **When** the user adds the documented snippet,
   **Then** the key opens the list in a new tab, pane or popup and closing the list returns
   the user where they were.
3. **Given** an agent stores data in a non-default location via its own environment
   variable, **When** the tool runs, **Then** it finds that data.
4. **Given** the operating system language is Korean, **When** the user opens the list and
   relays a session, **Then** all interface text and the relay opening message are in Korean,
   and Korean titles line up in their columns.
5. **Given** a user with a screen reader turns on screen-reader mode, **When** they find,
   resume and relay a session, **Then** every step is plain numbered text read in order, with
   no redraws or animation.
6. **Given** `NO_COLOR` is set or the terminal has a light background, **When** the list and
   picker are shown, **Then** each agent and the selection are identifiable without colour and
   all text stays readable.

---

### User Story 5 - Agents can use the same history (Priority: P3)

Inside any agent, the user can ask "pull up the conversation where we fixed the login bug from
Codex". An optional companion skill lets the agent list, search and read sessions from all
agents through the same tool, so the agent and the list always agree. (An MCP server offering
the same is a follow-up after v1.)

**Why this priority**: Useful on its own (finding a past conversation from inside an agent), but
the core flow works without it.

**Independent Test**: With the skill installed in Claude Code, ask for a Codex session by
topic; confirm it is found and its transcript is read.

**Acceptance Scenarios**:

1. **Given** the companion skill is installed, **When** an agent asks for sessions matching a
   phrase, **Then** it receives the same sessions the list would show for that filter.
2. **Given** an agent requests a session's transcript, **When** returned, **Then** it is
   readable text with speaker labels, with tool noise reduced.

---

### Edge Cases

- An agent's transcript format changes after an update: unknown records are skipped and
  counted; sessions still list; a one-line notice suggests updating the tool.
- A transcript file is being written while read: the partial last line is ignored, no crash.
- The same session id appears in two places on this machine (e.g. Claude Code resumed it from
  another folder): one entry is shown, using the most complete copy; when the copies have
  diverged, the most recently active one is shown with a mark, and resume is refused.
- The session's recorded folder no longer exists and the agent can only resume sessions recorded
  under the current folder (Claude Code): the tool places a copy where the agent looks and
  says so (Constitution II). From then on the agent continues in that copy, so it becomes the
  session and later resumes use it directly. If a different copy that has diverged from the
  session is already there, nothing is written and resume is refused with the reason.
- Sub-agent / background-task transcripts are hidden from the list.
- Thousands of sessions: the list holds every session and still opens and filters within
  budget (SC-001).
- Non-ASCII titles (Korean, CJK, emoji) align correctly and truncate on character boundaries.
- The target agent for relay is not installed: its card is shown disabled with the reason.
- The target agent is not allowed to run the load command (permission prompt declined, sandbox
  misconfigured): the agent says so in its first reply; the tool does not pretend the context
  was transferred.
- The operating system language has no translation (e.g. German in v1): everything is shown in
  English; session titles and messages are always shown as written.
- A translation file lacks some strings (older translation, newer binary): the missing strings
  fall back to English individually.
- A secret in an unrecognised format is not masked; masking reduces accidental exposure but is
  not a guarantee, and the documentation says so. A harmless string that looks like a secret
  may be masked; the receiving agent sees `[secret masked]` in its place.
- The key is pressed and keystrokes leak into the new tab before the list draws: an Esc that
  arrives within the first fraction of a second does not close the list.

## Requirements *(mandatory)*

### Functional Requirements

- **FR-001**: System MUST discover sessions of Claude Code, Codex CLI and Antigravity CLI from
  their default locations, from each agent's documented location overrides where the agent
  has one, and from a location set in the tool's configuration.
- **FR-002**: System MUST open with all discovered sessions from every folder in one list with
  agent, title, project folder and relative last-active time, ordered by last activity.
- **FR-003**: Users MUST be able to filter the list by typed text. A session matches when every
  typed word is found in it: either fuzzily in its title, folder or agent name, or
  (case-insensitive) in any of the user's own messages in that session — the words may be in
  different messages. At least the first 2,000 characters of each message are searched.
  Assistant replies are not matched in v1. When some words matched only through messages, the
  list MUST show the line of the message containing the most of those words, so the user sees
  why it matched.
- **FR-004**: System MUST show a preview of the selected session: title, start–end time, user
  turn count, working folder, and the last exchanges (default 8) with speaker labels. In the
  full-screen interface, the preview starts at the latest message, formats message structure
  and code blocks cleanly within the SC-002 preview budgets, keeps the active speaker label
  visible while scrolling mid-turn, indicates when earlier turns are omitted or capped, and
  lets users scroll into earlier turns by keyboard or mouse wheel without losing list
  selection. When a filter yields zero matches, the preview panel MUST still render its
  bordered frame with an empty-state message.
- **FR-005**: Users MUST be able to resume the selected session in its original agent and
  folder with one key.
- **FR-006**: Users MUST be able to start a new session of any installed agent in the current
  folder from the same list, choosing the agent in the same picker used for relay.
- **FR-007**: Users MUST be able to relay the selected session to any installed agent,
  including a new session of the same agent, through a card picker operated by keyboard, where
  any card can be chosen with a single key (its number).
- **FR-008**: A relay MUST start the target agent in the session's folder with a short opening
  message that identifies the source session (agent, short id, title) and asks the agent to
  load and continue it using a read-only command included in the message. The relay MUST NOT
  require any skill, MCP server or hook in the target agent, and MUST NOT write to the target
  agent's own storage.
- **FR-009**: System MUST never modify or delete an agent's own files (Constitution II).
- **FR-010**: System MUST offer a machine-readable interface to list, search, preview and
  export sessions, used by the companion skill and integrations.
- **FR-011**: System MUST make no network requests (Constitution V).
- **FR-012**: System MUST provide integration snippets for WezTerm, tmux, Zellij, kitty,
  Windows Terminal, and zsh/bash/fish/PowerShell key bindings.
- **FR-013**: System MUST let users override per-agent colour, glyph, resume command and
  start command in an optional config file. Support for agents beyond the three built in
  arrives with new releases of the tool, not through user configuration.
- **FR-014**: The card picker MUST show a small animated figure per agent made from original
  artwork (Constitution VII), and MUST respect a "reduce motion" setting.
- **FR-015**: System MUST work when only a subset of the supported agents is installed.
- **FR-016**: The transcript printed for relay MUST contain the user and assistant messages in
  order, with each tool call reduced to one line naming the tool and its target, and without
  compaction summaries, duplicated records or sub-agent transcripts.
- **FR-017**: Users MUST be able to toggle with one key between all sessions and only sessions
  whose folder is the current folder, to narrow by folder by typing `dir:<text>` (case-insensitive)
  in the filter, and to narrow by agent via `agent:<prefix>` (case-insensitive) or the
  full-screen interface's agent filter controls. Active scope and agent filter states MUST be
  visible on screen.
- **FR-018**: Every output of the tool that another program or agent can read — the relay
  transcript, the relay opening message (including the session title), and all
  machine-readable list, search and show output — MUST replace common secret formats (API keys,
  access tokens, private key blocks, and values assigned to names containing password, passwd,
  secret, token, api_key or apikey) with `[secret masked]`. The card picker MUST state in one
  line that the selected conversation will be read by the target agent. Neither may add a
  keystroke to the relay (SC-003).
- **FR-019**: All user-facing text, including the relay opening message, MUST be shown in the
  language chosen from the operating system's language setting, falling back to English when
  that language is not available, and MUST be overridable in config. In the full-screen
  interface, users MUST also be able to cycle across shipped languages for the current run
  without modifying config. v1 MUST ship English and Korean; adding a language MUST require
  only one new translation file.
- **FR-020**: The list, preview and picker MUST lay out text by its displayed width, so that
  titles and messages in wide scripts (Korean, Japanese, Chinese) and emoji never misalign
  columns or get cut mid-character.
- **FR-021**: Colour MUST never be the only way information is shown: every agent is also
  identified by its name or glyph as text, and selection is shown by more than colour. The tool
  MUST honour `NO_COLOR`. Any colour it applies to text MUST have at least 4.5:1 contrast
  against the terminal's background as declared by the user in config, or else as detected.
  The first screen MAY use the background detected at the previous launch; once the current
  background is detected, the screen MUST be redrawn in place with colours that meet the ratio
  against it. When the background is neither declared nor known, the tool MUST use only the
  terminal's own default colours plus bold and reverse video.
- **FR-022**: A screen-reader mode MUST offer the whole flow (filter, choose, resume, relay,
  choose target) as plain line-by-line output with numbered choices, without screen redraws,
  cursor movement or animation; it MUST be enabled by config or a command-line option and MUST
  NOT need a minimum terminal size.

### Key Entities

- **Agent**: a supported coding CLI; name, where its history lives, how to resume a session,
  how to start a new one with an opening message, display colour and glyph.
- **Session**: one conversation; agent, id, title, project folder, first/last activity, user
  turn count, the text of the user's messages (for search), location of its transcript,
  whether it is a sub-agent session.
- **Turn**: one exchange item in a session; speaker (user/assistant/tool), time, text.
- **Brief**: a bounded excerpt of a session used for the preview pane.
- **Relay**: source session + target agent + opening message (identification + load command).
- **Transcript**: the cleaned, secret-masked user/assistant messages of a session, with
  one-line tool calls, printed in pages for the receiving agent.

## Success Criteria *(mandatory)*

### Measurable Outcomes

- **SC-001**: With 1,000 sessions on disk, the list is visible and accepting input within
  0.05 s of launch on a typical laptop (after the first run).
- **SC-002**: Moving the selection to an already-previewed session updates the preview with no
  perceptible delay (≤ 0.03 s); first preview of a 25 MB session ≤ 0.3 s.
- **SC-003**: Once a session is selected, relaying it to any installed agent takes at most
  3 keystrokes in the tool (prompts shown afterwards by the target agent itself are not
  counted).
- **SC-004**: A new user on any tier-1 OS goes from "not installed" to "first resume via
  hotkey" in under 5 minutes following the README.
- **SC-005**: The tool's idle memory while the list is open stays under 30 MB, versus
  hundreds of MB per agent desktop app.
- **SC-006**: When an agent ships a transcript-format change, the project's automated checks
  detect it before users report it in at least 80% of cases (outcome tracked over releases).
- **SC-007**: Every secret in the published sample set (one or more examples per supported
  secret format) is masked in the relay transcript, and no line of a sample conversation
  without secrets is altered.
- **SC-008**: With the OS language set to Korean, every screen of the main flow (list,
  preview, picker, relay message) shows no English UI text; with an untranslated language,
  every screen is fully English. Every translation file covers 100% of the English strings at
  release, or the missing ones are listed in the release notes.
- **SC-009**: The full flow (find, resume, relay to another agent) can be completed in
  screen-reader mode with NVDA (Windows) and VoiceOver (macOS) without sighted help; every
  colour of the light palette measures ≥ 4.5:1 against white and every colour of the dark
  palette ≥ 4.5:1 against black.

## Assumptions

- Target users already run one or more terminal coding agents and have a terminal they like;
  the tool does not replace the agents or the terminal.
- v1 supports Claude Code, Codex CLI and Antigravity CLI. Gemini CLI and OpenCode are the
  next adapters; their absence does not block v1.
- A session counts as discovered when the agent keeps a readable record of it. Antigravity
  conversations stored only in its older format, or without its conversation log, cannot be
  read and are not listed; Antigravity itself can still open them.
- Summarising is left to the receiving agent, which reads the full cleaned transcript
  (typically 40–60k characters even for 20 MB raw files). Converting one agent's native
  transcript into another agent's native format, and injecting the transcript through
  agent-specific startup options, are out of scope for v1.
- v1 handles only sessions stored on this machine and assumes no particular sync method.
  Syncing between machines, and adapting to how third-party sync tools lay out or rewrite
  files, are out of scope.
- A global OS-level hotkey is out of scope; the key lives in the user's terminal, multiplexer
  or shell via snippets.
- Searching assistant replies (full-text over whole transcripts) is a follow-up feature; v1
  matches title, folder, agent and the user's own messages.
