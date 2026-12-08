# Config Contract (optional `config.toml`)

Location: `$XDG_CONFIG_HOME/agent-relay/config.toml`, macOS `~/Library/Application Support/agent-relay/`
also accepted, Windows `%APPDATA%\agent-relay\config.toml`. `AGENT_RELAY_CONFIG` overrides.
Every key is optional; absent file = defaults.

```toml
[ui]
language = "en"          # fixed strings in UI and relay message
reduce_motion = false    # card art static
preview = "right"        # right | bottom | hidden
list_limit = 500

[launch]
use_shell = true         # run agent through login shell (aliases/PATH)
after_exit = "shell"     # shell | close
ignore_esc_ms = 400

[agents.claude]
enabled = true
color = "#d97757"
glyph = "C"
resume = "claude --resume {id}"
start = "claude -n {name} {prompt}"
root = "~/.claude/projects"   # overrides env/default

[agents.codex]
start = "codex {prompt}"

[agents.agy]
art = "~/my-art/agy.frames"   # user-supplied frames file or .svg outline

[relay]
brief_chars = 3000
pull_with_skill = true
```

Unknown keys produce a `doctor` warning, never a startup failure.
