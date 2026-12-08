# Quickstart Validation: Session Relay

Proves the spec's user stories end-to-end. Contracts: [cli](contracts/cli.md),
[config](contracts/config.md), [integrations](contracts/integrations.md), [skill](contracts/skill.md).

## Prerequisites

- A machine with at least two of: Claude Code, Codex CLI, Antigravity CLI, each with a few
  real sessions (or the fixture corpus: `cargo xtask corpus --sessions 1000 --out /tmp/corpus`
  and point roots there via env overrides).
- The built binary on PATH (`cargo build --release` or a release install).

## Scenarios

1. **Detect** — `agent-relay doctor` lists each installed agent with a session count > 0 and
   0 warnings on fixtures. (FR-001, FR-015)
2. **List** — `agent-relay list --json --limit 5` returns sessions from more than one agent,
   newest first; ids match what each agent's own picker shows. (FR-002)
3. **TUI budget** — run `agent-relay` twice; the second launch's `doctor --json`
   `last_launch_ms.first_frame` ≤ 50 on the 1,000-session corpus. (SC-001)
4. **Filter + preview** — type part of a known title; the session is selected; its preview
   shows the same last exchanges as `agent-relay show <ref> --brief`. Then type a phrase you
   wrote in some session whose title does not contain it: that session appears with the
   matching message line under it; `agent-relay search "<phrase>" --json` returns it with
   `via_message` set. (FR-003, FR-004)
5. **Resume** — Enter on a Codex session: Codex opens that session in its folder. Repeat with a
   Claude session whose recorded folder was deleted: it opens from home, resumes, and the user
   sees the "placed a copy" notice; the original file's hash is unchanged. (FR-005, FR-009)
6. **Relay** — with no skill, MCP server or hook installed in Codex: Tab on a Claude session →
   pick Codex → Codex starts in the session folder, runs the load command, reads every page,
   and its first answer names at least one decision, one file path and the next step from the
   original conversation. `agent-relay relay <ref> --to codex --print` shows the same command;
   the message has no transcript content and is ≤ ~1,000 chars. Esc in the picker returns to
   the list with filter and selection intact. Repeat with targets Claude Code and Antigravity.
   Hash every file under the target agent's store before and after: unchanged except the new
   session the agent itself creates. (FR-007, FR-008, FR-009, SC-003)
7. **Transcript** — on a fixture session containing a Claude compaction summary, duplicate
   records and a sub-agent: `show <ref> --transcript` pages are each ≤ 20,000 chars, end with
   the correct next command, concatenate to the same turns as `show <ref> --format json`, and
   contain none of the excluded records. (FR-016)
8. **Integrations** — for each target in `integrate`, paste the snippet, press the key, reach
   the list, quit, and land back where you were. (FR-012, Story 4)
9. **Offline** — run scenarios 2–6 with networking disabled; all pass; a packet capture shows
   no traffic from the process. (FR-011)
10. **Drift** — corrupt one record type in a fixture; `cargo test` fails with the adapter
    and record named; listing the same data still succeeds with `warnings: 1`. (Constitution III)
11. **Folder scope** — open the TUI from a project folder: sessions of every folder are listed,
    newest first. Press the folder toggle: only that folder's sessions remain and the header
    shows it; press again: all return with the same session selected. Typing `dir:<part>`
    narrows by folder. (FR-002, FR-017)
12. **Optional skill** — `agent-relay skill install --agent codex`; in Codex ask for "the
    Claude session about <topic>": Codex finds it with `search --json` and reads it with
    `show --transcript`. Relay (scenario 6) behaves the same with or without the skill.
    (Story 5)
13. **Secrets** — run `show --transcript` on the published secret sample set: every sample
    secret appears as `[secret masked]` and the page-1 header reports the count; the
    secret-free sample comes out unchanged. In the TUI, Tab on a session shows the
    "will read this conversation" line in the picker, and relaying still takes ≤ 3 keys.
    The source transcript file's hash is unchanged. (FR-018, SC-003, SC-007)
14. **Language** — set the OS (or `LANG=ko_KR.UTF-8`) to Korean: list, preview, picker and the
    relay opening message (`relay --print`) contain no English UI text; Korean and emoji
    titles stay aligned in their columns. Set `LANG=de_DE.UTF-8`: everything is English.
    Remove one key from `ko.ftl`: only that string appears in English, and CI reports it.
    (FR-019, FR-020, SC-008)
15. **Colour** — run with `NO_COLOR=1`, then with a light terminal theme: agents and the
    selected row are identifiable without colour; the contrast unit test passes for both
    palettes. (FR-021, SC-009)
16. **Screen reader** — `agent-relay --screen-reader`: find a session by typing, choose it by
    number, relay it to another agent by number; the output has no escape sequences other
    than plain newlines (checked by snapshot). Repeat once with NVDA on Windows and once with
    VoiceOver on macOS. (FR-022, SC-009)
