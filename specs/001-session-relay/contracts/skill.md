# Companion Skill Contract

Folder `skills/agent-relay/` in the repo, installed by `agent-relay skill install` as
`<agent skill dir>/agent-relay/SKILL.md`.

- Front-matter `name: agent-relay`, a description that triggers on requests to find, load or
  continue a past conversation from any coding agent.
- Body instructs the agent to call only these commands and parse `--json`:
  `agent-relay list`, `agent-relay search <phrase>`, `agent-relay show <ref> --full --format md`.
- Contains no parsing logic and no paths to agent stores (Constitution VI).
- Versioned with the JSON schema MAJOR; `doctor` warns when an installed skill is older than
  the binary's schema.
