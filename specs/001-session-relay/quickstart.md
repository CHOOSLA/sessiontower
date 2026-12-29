# Quickstart Validation: Session Relay

Proves the spec's user stories end-to-end. Contracts: [cli](contracts/cli.md),
[keys](contracts/keys.md), [config](contracts/config.md),
[integrations](contracts/integrations.md), [skill](contracts/skill.md).

## Prerequisites

- Real sessions from Claude Code, Codex CLI and Antigravity CLI where available, or the
  fixture corpus: `cargo xtask corpus --sessions 1000 --large-mb 25 --out <dir>` (built in
  phase 1). It writes one home per agent (`<dir>/claude`, `<dir>/codex`, `<dir>/agy`) in each
  agent's own layout, including one session of about 25 MB for scenario 4; point each agent's
  `agents.<id>.root` at its folder. Relay scenarios need at least two
  agents installed; scenario 19 needs exactly one.
- The built binary on PATH (`cargo build --release` or a release install).

## Scenarios

1. **Detect** — `sessiontower doctor` lists each installed agent with a session count > 0 and
   0 warnings on fixtures. (FR-001)
2. **List** — `sessiontower list --json --limit 5` returns sessions from more than one agent,
   newest first; on real sessions, ids match what each agent's own picker shows, except that for Antigravity only conversations with a readable transcript are listed (research R5); the JSON matches the shape in
   the CLI contract. On the fixture with a sub-agent transcript, that transcript is not listed
   as a session. (FR-002, FR-010)
3. **TUI budget** — run `sessiontower` twice on the 1,000-session corpus; after the second run
   `doctor --json` shows `last_launch.first_frame_ms` ≤ 50. (SC-001, Constitution IV)
4. **Filter + preview** — type part of a known title; the session is selected; its preview
   shows the same last exchanges as `sessiontower show <ref> --brief --json` (`tail`),
   anchored bottom-first with Markdown/code-block formatting and a clipped/capped notice
   (showing the full `<agent>:<full-id>` reference) when earlier turns exist. Roll the mouse
   wheel over the right preview without clicking (or press `Ctrl+R` and use
   `↑`/`↓`/`PgUp`/`PgDn`/`Home`/`End`): earlier turns load in the background (Stage 2 window
   up to 300 turns / 192 KiB) and scrolling stays smooth without losing list selection. Click the search box (or press
   `Esc` in preview focus) to resume typing. Narrow the terminal to 70 columns and press
   `Ctrl+T` twice: the preview hides and comes back with the same session selected. Filter to
   zero matches: the bordered preview panel still renders its empty-state message. Then type
   two words you wrote in two different messages of a session whose title contains neither:
   that session appears with a matching message line under it; `sessiontower search "<words>" --json`
   returns it with `via_message` set. Select a session whose transcript is about 25 MB for the
   first time, then move away and back to it: `doctor --json` shows `preview_first_max_ms` <= 300
   (with `preview_first_bytes` approx. 25 MB) and `preview_cached_max_ms` <= 30.
   (FR-003, FR-004, FR-010, SC-002)
5. **Resume** — Enter on a Codex session: Codex opens that session in its folder. Repeat with a
   Claude session whose recorded folder was deleted: it opens from home, resumes, and the user
   sees the "placed a copy" notice; the original file's hash is unchanged. Add one message
   and exit, then list again: the session appears once, now pointing at the copy; resume it
   again: it opens directly, with no new copy and no refusal. (FR-005, FR-009)
6. **Relay** — with no skill, MCP server or hook installed in Codex: Tab on a Claude session →
   press Codex's card number → Codex starts in the session folder, runs the load command,
   reads every page, and its first answer names at least one decision, one file path and the
   next step from the original conversation. `sessiontower relay <ref> --to codex --print`
   shows the same command; the opening message has no transcript body and is ≤ 1,200
   characters. Run the relay once with the binary installed in a folder whose path contains a
   space and not on PATH: the load command is quoted and the agent still loads every page.
   Esc in the picker returns to the list with filter and selection intact. Resize
   the terminal to 70×20 and press Tab: the compact text picker appears with the same numbers. Repeat
   with targets Claude Code and Antigravity. Record which files under the target agent's store
   change during the relay, then start that agent directly with the same opening message and
   record again: the two sets are the same (the tool adds no writes of its own).
   (FR-007, FR-008, FR-009, SC-003)
7. **Transcript** — on a fixture session containing a Claude compaction summary, duplicate
   records, tool calls and a sub-agent: `show <ref> --transcript` pages are each ≤ 20,000
   characters, each page but the last ends with the correct next command and the last ends with
   the end marker, concatenate to the same turns as
   `show <ref> --json`, show each tool call as one line, and contain none of the
   excluded records. (FR-016)
8. **Integrations** — for each target in `integrate`, paste the snippet, press the key, reach
   the list, quit, and land back where you were. In tmux and Zellij, resume a session and exit
   the agent: the popup closes. With a shell key widget, the prompt after the agent exits is
   the same shell (no nested shell). Press the key and Esc immediately: the list stays open;
   Esc after half a second quits. (FR-012, Story 4)
9. **Offline** — with networking disabled, run scenarios 1, 2 (without the comparison with the
   agents' own pickers), 3, 4, 7, 11, the CLI parts of 13, plus
   `resume <ref> --print` and `relay <ref> --to codex --print`: all pass. None of these starts
   an agent (on Unix the tool `exec`s into the agent, whose own traffic would be attributed to
   the same process). Capture on every interface including loopback during these runs: no
   packet belongs to the `sessiontower` process. (FR-011)
10. **Drift** — corrupt one record type in a fixture; `cargo test` fails with the adapter
    and record named; listing the same data still succeeds with `warnings: 1`. (Constitution III)
11. **Folder scope and agent filter** — open the TUI from a project folder: sessions of every
    folder are listed, newest first. Press Ctrl+D (or click the scope pill): only that
    folder's sessions remain and the filter bar shows it; press again: all return with the
    same session selected. Typing `dir:<part>` (case-insensitive) narrows by folder, and
    `agent:<prefix>` (case-insensitive) or `Ctrl+A` / agent filter tabs narrows by agent
    (clicking the active agent tab resets to `All`). (FR-002, FR-017)
12. **Optional skill** — `sessiontower skill install --agent codex`; in Codex ask for "the
    Claude session about <topic>": Codex finds it with `search --json` and reads it with
    `show --transcript`. Relay (scenario 6) behaves the same with or without the skill. Edit
    the installed SKILL.md and run `skill install` again: exit 6, file unchanged. (Story 5)
13. **Secrets** — run `show --transcript` on `fixtures/secrets`: every sample secret appears as
    `[secret masked]` and the page-1 header reports the count; the secret-free sample comes out
    unchanged. A session whose first message contains a sample key: its title is masked in
    `list --json`, in `relay --print`, and `search --json` masks `via_message`. In the TUI, the
    picker shows the "will read this conversation" line and relaying still takes ≤ 3 keys.
    The source transcript file's hash is unchanged. (FR-018, SC-003, SC-007)
14. **Language** — set the language to Korean as described below: list (including `"23시간 전"`
    without truncation even at 100 columns, and the `"한글"` badge), preview, picker and the
    relay opening message (`relay --print`) contain no English UI text; Korean and emoji titles
    stay aligned in their columns. Press `Ctrl+L` (or click the language badge) in the TUI to
    cycle across all five shipped languages (`en`, `ko`, `ja`, `zh`, `es`) live for that run
    without changing `config.toml`. Choose German the
    same way (or `--lang de`): everything is English. `show --transcript` page markers and the
    footer command are identical across languages. Remove one key from `ko.ftl`: only that
    string appears in English, and CI reports it. Set the language by OS: Linux `LANG`/`LC_ALL`;
    macOS the system language (System Settings › Language & Region); Windows the display
    language; or `--lang` anywhere. (FR-019, FR-020, SC-008)
15. **Colour** — run with `NO_COLOR=1`; then in a light terminal theme; then in a terminal that
    answers neither OSC 11 nor sets `COLORFGBG`: agents and the selected row are identifiable
    in all three, the last one uses no palette colours (also when it is run right after the
    light-theme run with the same `TERM_PROGRAM`, `TERM` and `COLORFGBG`: within a second the screen is redrawn without
    palette colours), and the contrast unit test passes for
    both palettes and the tinted-background fallback. Launch once in a dark theme, switch the
    terminal to a light theme and launch again: within a second of the first frame the screen
    is redrawn with the light palette. (FR-021, SC-009)
16. **Screen reader** — `sessiontower --screen-reader`: find a session by typing, choose it by
    number, relay it to another agent by number; the output has no escape sequences other
    than plain newlines (checked by snapshot). Repeat in a 40×10 terminal: the flow works the
    same. Repeat once with NVDA on Windows and once with
    VoiceOver on macOS. (FR-022, SC-009)
17. **New session** — in the list press Ctrl+O, press a card number: that agent starts a new
    session in the current folder with no opening message. (FR-006)
18. **Reduce motion and art** — set `ui.reduce_motion = true`: the picker shows still
    monograms; with it off, `doctor --json` shows `animation_frame_max_ms` ≤ 5 after opening the
    picker. Built-in card art renders 3D extruded wordmarks (`CLAUDE`, `CODEX`, `AGY`) from the
    original pixel font; set `agents.<id>.glyph` or `agents.agy.art` to a frames file to
    override. CI checks that the art directory holds only the renderer and
    generated or user-supplied art. (FR-014, Constitution IV, VII)
19. **Single agent** — with only Codex installed (`claude` and `agy` not on PATH, no Antigravity store):
    the list opens with Codex sessions and no errors; the picker shows other agents as
    disabled with the reason. Then point `agents.claude.root` at the Claude fixture home while
    `claude` stays off PATH: its sessions are listed, and resuming one exits 5 with the reason. (FR-015)
20. **Relocation guard** — for a Claude session whose folder was deleted: (a) place a shorter
    prefix of the session file at the home slug: resume replaces it with the full file, says so,
    and opens; (b) place a diverged copy (same length or longer, different bytes before the end
    of the shorter file): the list shows the session once with the "diverged copies" marker,
    resume is refused with the reason and the documented exit code, and neither file is
    changed. (FR-009, Constitution II)
21. **Memory** — with the 1,000-session corpus, expand the 25 MiB session into its Stage 2
    preview window (`Alt+Home`), leave the list idle 5.5 s after loading completes, then quit:
    `doctor --json` shows `last_launch.rss_idle_mb` < 30. (SC-005)
22. **Config overrides** — in a terminal whose background is detected, set a different glyph,
    colour, `start` and `resume` command for Codex in `config.toml`: the list and picker show
    the new glyph and colour, `relay <ref> --to codex --print` and `resume <ref> --print` use
    the new commands. Set a colour below 4.5:1 against that background: the default colour is
    used and `doctor` warns. Add an unknown key: the tool still
    starts and `doctor` warns. (FR-013)
23. **First install** — on a clean VM of each tier-1 OS, a person new to the tool follows the
    README from "not installed" to "first resume via hotkey"; time it. (SC-004)
24. **Agent location variables** — move a Claude store and a Codex store to other folders and
    set `CLAUDE_CONFIG_DIR` and `CODEX_HOME` to them, with no `agents.*.root` in config: `doctor`
    shows those roots and the same session counts; `skill install --dry-run` names
    `<CLAUDE_CONFIG_DIR>/skills`, `<CODEX_HOME>/skills` and `~/.gemini/config/skills`; with `agents.agy.skills` set it names that folder instead. Then set `agents.codex.root`: it
    wins over `CODEX_HOME`. (FR-001, Story 4, Constitution platform rules)

SC-006 (format changes caught before users report them) is measured over releases from the
drift job and issue reports; it is not a pre-release scenario.
