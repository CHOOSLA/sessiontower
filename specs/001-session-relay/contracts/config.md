# Config Contract (optional `config.toml`)

Location: `$XDG_CONFIG_HOME/agent-relay/config.toml`, macOS `~/Library/Application Support/agent-relay/`
also accepted, Windows `%APPDATA%\agent-relay\config.toml`. `AGENT_RELAY_CONFIG` overrides.
Every key is optional; absent file = defaults.

```toml
[ui]
language = "auto"        # auto = OS setting; or a tag like "en", "ko" (UI and relay message)
theme = "auto"           # auto | dark | light (auto asks the terminal for its background)
screen_reader = false    # plain line-by-line front-end; implies reduce_motion
reduce_motion = false    # card art static
preview = "right"        # right | bottom | hidden
list_limit = 500

[launch]
use_shell = true         # run agent through login shell (aliases/PATH)
after_exit = "shell"     # shell | close (popup integrations pass --after-exit close)
ignore_esc_ms = 400

[agents.claude]
enabled = true
color = "#b35c00"             # checked like palette colours: below 4.5:1 → default fg + doctor warning
glyph = "C"
resume = "claude --resume {id}"
start = "claude -n {name} {prompt}"
root = "~/.claude/projects"   # overrides env/default

[agents.codex]
start = "codex {prompt}"

[agents.agy]
art = "~/my-art/agy.frames"   # user-supplied frames file or .svg outline

[keys]                       # defaults and meanings: contracts/keys.md
resume = "enter"
relay = "tab"
new_session = "ctrl-o"
folder_toggle = "ctrl-d"     # all sessions ↔ current folder only
preview_toggle = "ctrl-t"
clear_filter = "ctrl-u"

[relay]
page_chars = 20000           # transcript page size for `show --transcript`
extra_secret_patterns = []   # extra regexes to mask, added to the built-in set (masking cannot be turned off)
```

Unknown keys produce a `doctor` warning, never a startup failure. `NO_COLOR` (environment)
always wins over theme colours.
