# Companion Skill Contract

Optional. Relay works without it (research R6); the skill lets an agent find a past session
when the user asks for one by topic.

Folder `crates/agent-relay/skills/agent-relay/` in the repo, installed by `agent-relay skill install` as
`<agent skill dir>/agent-relay/SKILL.md`, where the skill dir is data-model
`AgentSpec.skill_dir` (research R9): `<home>/skills` for Claude Code and Codex, so agents moved
with `CLAUDE_CONFIG_DIR` or `CODEX_HOME` get the skill in the right place, and
`~/.gemini/config/skills` for Antigravity; config `agents.<id>.skills` overrides either.

- Front-matter `name: agent-relay`, a description that triggers on requests to find, load or
  continue a past conversation from any coding agent.
- Body instructs the agent to call only these commands:
  `agent-relay list --json`, `agent-relay search <query> --json`, and
  `agent-relay show <ref> --transcript [--page N]` (read every page).
- Contains no parsing logic and no paths to agent stores (Constitution VI).
- Versioned with the JSON schema MAJOR and the agent-relay version; `doctor` warns when an
  installed skill is older than the binary. One written by a newer agent-relay is left alone.
