# Quickstart Validation: Session Relay

Proves the spec's user stories end-to-end. Contracts: [cli](contracts/cli.md),
[keys](contracts/keys.md), [config](contracts/config.md),
[integrations](contracts/integrations.md), [skill](contracts/skill.md).

## Prerequisites

- Real sessions from Claude Code, Codex CLI and Antigravity CLI where available, or the
  fixture corpus: `cargo xtask corpus --sessions 1000 --out <dir>` and point each agent at it
  through its `agents.<id>.root` config key. Relay scenarios need at least two agents installed; scenario 19
  needs exactly one.
- The built binary on PATH (`cargo build --release` or a release install).

## Scenarios

1. **Detect** — `agent-relay doctor` lists each installed agent with a session count > 0 and
   0 warnings on fixtures. (FR-001)
2. **List** — `agent-relay list --json --limit 5` returns sessions from more than one agent,
   newest first; ids match what each agent's own picker shows; the JSON matches the shape in
   the CLI contract. (FR-002, FR-010)
3. **TUI budget** — run `agent-relay` twice on the 1,000-session corpus; after the second run
   `doctor --json` shows `last_launch.first_frame_ms` ≤ 50. (SC-001, Constitution IV)
4. **Filter + preview** — type part of a known title; the session is selected; its preview
   shows the same last exchanges as `agent-relay show <ref> --brief`. Then type two words you
   wrote in two different messages of a session whose title contains neither: that session
   appears with a matching message line under it; `agent-relay search "<words>" --json` returns
   it with `via_message` set. Select a session whose transcript is about 25 MB for the first
   time, then move away and back to it: `doctor --json` shows `preview_first_max_ms` ≤ 300
   (with `preview_first_bytes` ≈ 25 MB) and `preview_cached_max_ms` ≤ 30.
   (FR-003, FR-004, SC-002)
5. **Resume** — Enter on a Codex session: Codex opens that session in its folder. Repeat with a
   Claude session whose recorded folder was deleted: it opens from home, resumes, and the user
   sees the "placed a copy" notice; the original file's hash is unchanged. Add one message
   and exit, then list again: the session appears once, now pointing at the copy; resume it
   again: it opens directly, with no new copy and no refusal. (FR-005, FR-009)
6. **Relay** — with no skill, MCP server or hook installed in Codex: Tab on a Claude session →
   press Codex's card number → Codex starts in the session folder, runs the load command,
   reads every page, and its first answer names at least one decision, one file path and the
   next step from the original conversation. `agent-relay relay <ref> --to codex --print`
   shows the same command; the opening message has no transcript body and is ≤ 1,200
   characters. Esc in the picker returns to the list with filter and selection intact. Repeat
   with targets Claude Code and Antigravity. Record which files under the target agent's store
   change during the relay, then start that agent directly with the same opening message and
   record again: the two sets are the same (the tool adds no writes of its own).
   (FR-007, FR-008, FR-009, SC-003)
7. **Transcript** — on a fixture session containing a Claude compaction summary, duplicate
   records, tool calls and a sub-agent: `show <ref> --transcript` pages are each ≤ 20,000
   characters, end with the correct next command, concatenate to the same turns as
   `show <ref> --json`, show each tool call as one line, and contain none of the
   excluded records. (FR-016)
8. **Integrations** — for each target in `integrate`, paste the snippet, press the key, reach
   the list, quit, and land back where you were. In tmux and Zellij, resume a session and exit
   the agent: the popup closes. (FR-012, Story 4)
9. **Offline** — with networking disabled, run scenarios 1–5, 7, 11 and
   `relay <ref> --to codex --print`: all pass (starting an agent is out of scope, since agents
   need their own network). A packet capture shows no traffic from the `agent-relay` process
   during scenarios 1–13. (FR-011)
10. **Drift** — corrupt one record type in a fixture; `cargo test` fails with the adapter
    and record named; listing the same data still succeeds with `warnings: 1`. (Constitution III)
11. **Folder scope** — open the TUI from a project folder: sessions of every folder are listed,
    newest first. Press Ctrl+D: only that folder's sessions remain and the header shows it;
    press again: all return with the same session selected. Typing `dir:<part>` narrows by
    folder. (FR-002, FR-017)
12. **Optional skill** — `agent-relay skill install --agent codex`; in Codex ask for "the
    Claude session about <topic>": Codex finds it with `search --json` and reads it with
    `show --transcript`. Relay (scenario 6) behaves the same with or without the skill. Edit
    the installed SKILL.md and run `skill install` again: exit 6, file unchanged. (Story 5)
13. **Secrets** — run `show --transcript` on `fixtures/secrets`: every sample secret appears as
    `[secret masked]` and the page-1 header reports the count; the secret-free sample comes out
    unchanged. A session whose first message contains a sample key: its title is masked in
    `list --json`, in `relay --print`, and `search --json` masks `via_message`. In the TUI, the
    picker shows the "will read this conversation" line and relaying still takes ≤ 3 keys.
    The source transcript file's hash is unchanged. (FR-018, SC-003, SC-007)
14. **Language** — set the OS (or `LANG=ko_KR.UTF-8`) to Korean: list, preview, picker and the
    relay opening message (`relay --print`) contain no English UI text; Korean and emoji
    titles stay aligned in their columns. Set `LANG=de_DE.UTF-8`: everything is English.
    Remove one key from `ko.ftl`: only that string appears in English, and CI reports it.
    (FR-019, FR-020, SC-008)
15. **Colour** — run with `NO_COLOR=1`; then in a light terminal theme; then in a terminal that
    answers neither OSC 11 nor sets `COLORFGBG`: agents and the selected row are identifiable
    in all three, the last one uses no palette colours, and the contrast unit test passes for
    both palettes and the tinted-background fallback. Launch once in a dark theme, switch the
    terminal to a light theme and launch again: within a second of the first frame the screen
    is redrawn with the light palette. (FR-021, SC-009)
16. **Screen reader** — `agent-relay --screen-reader`: find a session by typing, choose it by
    number, relay it to another agent by number; the output has no escape sequences other
    than plain newlines (checked by snapshot). Repeat once with NVDA on Windows and once with
    VoiceOver on macOS. (FR-022, SC-009)
17. **New session** — in the list press Ctrl+O, press a card number: that agent starts a new
    session in the current folder with no opening message. (FR-006)
18. **Reduce motion** — set `ui.reduce_motion = true`: the picker shows still monograms; with
    it off, `doctor --json` shows `animation_frame_max_ms` ≤ 5 after opening the picker.
    (FR-014, Constitution IV)
19. **Single agent** — with only Codex installed (others removed from PATH and their stores
    absent): the list opens with Codex sessions and no errors; the picker shows other agents
    as disabled with the reason. (FR-015)
20. **Relocation guard** — for a Claude session whose folder was deleted: (a) place a shorter
    prefix of the session file at the home slug: resume replaces it with the full file, says so,
    and opens; (b) place a diverged copy (same length or longer, different bytes before the end
    of the shorter file): the list shows the session once with the "diverged copies" marker,
    resume is refused with the reason and the documented exit code, and neither file is
    changed. (FR-009, Constitution II)
21. **Memory** — with the 1,000-session corpus, open the list and leave it idle 10 s, then quit:
    `doctor --json` shows `last_launch.rss_idle_mb` < 30. (SC-005)
22. **Config overrides** — set a different glyph, colour and `start` command for Codex in
    `config.toml`: the list and picker show the new glyph and colour, and
    `relay <ref> --to codex --print` uses the new command. Add an unknown key: the tool still
    starts and `doctor` warns. (FR-013)
23. **First install** — on a clean VM of each tier-1 OS, a person new to the tool follows the
    README from "not installed" to "first resume via hotkey"; time it. (SC-004)

SC-006 (format changes caught before users report them) is measured over releases from the
drift job and issue reports; it is not a pre-release scenario.
