# Config Contract (optional `config.toml`)

Location: `$XDG_CONFIG_HOME/sessiontower/config.toml`, macOS `~/Library/Application Support/sessiontower/`
also accepted, Windows `%APPDATA%\sessiontower\config.toml`. `SESSIONTOWER_CONFIG` overrides.
Every key is optional; absent file = defaults.

```toml
[ui]
language = "auto"        # auto = OS setting; or a tag like "en", "ko", "ja", "zh", "es" (UI and relay message);
                         # a tag with no translation gives English and a doctor warning.
                         # In the TUI, Ctrl+L or clicking the language badge cycles shipped
                         # locales for that run only (config.toml is never modified).
theme = "auto"           # auto | dark | light (auto asks the terminal for its background on every
                         # launch; dark/light declare it, and the palette is checked against black/white)
screen_reader = false    # plain line-by-line front-end; implies reduce_motion
reduce_motion = false    # card art static
preview = "right"        # right | bottom | hidden
                         # the list always holds every session (FR-002); `list --limit N` caps CLI output only

[launch]
use_shell = true         # run agent through login shell (aliases/PATH)
after_exit = "shell"     # shell | close (popup and shell-widget integrations pass --after-exit close)
ignore_esc_ms = 400

[agents.claude]
enabled = true                # false: the agent and its sessions are left out of discovery, the list and the pickers
color = "#b35c00"             # checked like palette colours: below 4.5:1 → default fg + doctor warning
glyph = "C"                   # 1-cell badge; custom value also overrides card wordmark (CLAUDE/CODEX/AGY)
resume = "claude --resume {id}"
start = "claude -n {name} {prompt}"   # relay: start with the opening message
new = "claude"                # new session, no message
# root = "~/.claude"          # agent home; set only to override. Order: this key, then CLAUDE_CONFIG_DIR, then default

[agents.codex]
start = "codex {prompt}"
resume = "codex resume {id}"
# root = "~/.codex"           # set only to override. Order: this key, then CODEX_HOME, then default

[agents.agy]
art = "~/my-art/agy.frames"   # user-supplied frames file or .svg outline
# root = "~/.gemini/antigravity-cli"   # Antigravity has no location variable; this key is the only override
# skills = "~/.gemini/config/skills"   # skill folder for `skill install`; Claude Code and Codex default to <home>/skills

[keys]                       # defaults, precedence and mouse rules: contracts/keys.md
                             # Rebound actions win over secondary built-in shortcuts (Ctrl+R,
                             # Ctrl+L, Ctrl+A, Ctrl+N/P/J/K/W, Ctrl+/) in both List and Preview focus.
                             # `shift-tab` and `backtab` normalize to `backtab`.
                             # Fixed keys (esc, ctrl-c, unmodified navigation/backspace) and
                             # duplicate bindings are ignored with a doctor warning.
resume = "enter"
relay = "tab"
new_session = "ctrl-o"
folder_toggle = "ctrl-d"     # all sessions ↔ current folder only
preview_toggle = "ctrl-t"
clear_filter = "ctrl-u"

[relay]
extra_secret_patterns = []   # extra regexes to mask, added to the built-in set (masking cannot be turned off)
```

Unknown keys produce a `doctor` warning, never a startup failure. `NO_COLOR` (environment)
always wins over theme colours.
