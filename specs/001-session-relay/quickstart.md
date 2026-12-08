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
   shows the same last exchanges as `agent-relay show <ref> --brief`. (FR-003, FR-004)
5. **Resume** — Enter on a Codex session: Codex opens that session in its folder. Repeat with a
   Claude session recorded under a different folder: it resumes and the user sees the
   "placed a copy" notice; the original file's hash is unchanged. (FR-005, FR-009)
6. **Relay** — Tab on a Claude session → pick Codex → Codex starts in the session folder; its
   first answer references the original topic. `agent-relay relay <ref> --to codex --print`
   shows the same command. Esc in the picker returns to the list with filter and selection
   intact. (FR-007, FR-008, SC-003)
7. **Skill pull** — `agent-relay skill install --agent codex`, repeat 6: the opening message
   now includes the `show --full` instruction and Codex runs it. (FR-008, Story 5)
8. **Integrations** — for each target in `integrate`, paste the snippet, press the key, reach
   the list, quit, and land back where you were. (FR-012, Story 4)
9. **Offline** — run scenarios 2–6 with networking disabled; all pass; a packet capture shows
   no traffic from the process. (FR-011)
10. **Drift** — corrupt one record type in a fixture; `cargo test` fails with the adapter
    and record named; listing the same data still succeeds with `warnings: 1`. (Constitution III)
