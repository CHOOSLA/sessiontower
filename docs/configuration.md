# Configuration and accessibility

Everything works with zero configuration. To customise settings, create `config.toml` at:

- Linux / macOS: `$XDG_CONFIG_HOME/sessiontower/config.toml` (defaults to `~/.config/sessiontower/config.toml`; macOS also accepts `~/Library/Application Support/sessiontower/config.toml`)
- Windows: `%APPDATA%\sessiontower\config.toml`

Set `SESSIONTOWER_CONFIG` to use another path.

Full schema contracts:
- Base configuration: [config.md](../specs/001-session-relay/contracts/config.md)
- Relay and handoff contracts: [specs/002-relay-handoff/contracts/](../specs/002-relay-handoff/contracts/)

## Key options

- **`[relay]`**: `stage_bundle` (`true`), `brief_turns` (`8`), `clipboard_max_chars` (`32000`), `bundle_ttl_hours` (`24`), `max_bundles` (`50`), `extra_secret_patterns` (`[]`).
- **Languages**: `ui.language = "auto"` follows your OS language and falls back to English when untranslated. Shipped languages are `en`, `ko`, `ja`, `zh`, and `es`.
- **Themes and contrast**: `ui.theme = "auto"` detects light or dark terminals once per launch via OSC 11; set `"dark"` or `"light"` to override. Every colour is checked against a 4.5:1 WCAG contrast ratio, and `NO_COLOR` disables colour output.
- **Screen reader and motion**: pass `--screen-reader` (or set `ui.screen_reader = true`, which implies `reduce_motion`) for plain numbered prompts without alternate-screen cursor movement. Set `ui.reduce_motion = true` for static card art.
- **Card art**: animated 3D wordmarks (`CLAUDE`, `CODEX`, `AGY`) are generated from the built-in pixel font. Override any agent locally with `agents.<id>.glyph` or point `agents.<id>.art` at a plain-text `.frames` file (frames separated by `---`) or an `.svg` path outline.

## Companion agent skill

`sessiontower skill install` installs an optional `sessiontower` skill into each detected agent's skill folder so you can ask an agent to find and read a past session ("the Codex session about login") through the `--json` CLI. Relaying works without it.

The installer writes only into an absent folder, or updates a folder containing its marker file when all installed files are unchanged (if any file was edited, it exits with code 6 without overwriting). Use `--dry-run` to preview target folders and `--agent <id>` (repeatable) to limit installation to specific agents.
