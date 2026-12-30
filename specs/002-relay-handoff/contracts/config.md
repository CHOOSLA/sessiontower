# Config Contract Extensions (`002-relay-handoff`)

Extends `specs/001-session-relay/contracts/config.md`. All new keys live under the existing
`[relay]` table, are strictly optional, and default cleanly when `config.toml` is absent.

In Rust, `Config.relay: RelayConfig` replaces the former top-level
`Config.extra_secret_patterns` field; the TOML key path stays `[relay].extra_secret_patterns`
(`Config.relay.extra_secret_patterns`).

```toml
[relay]
extra_secret_patterns = []   # existing: extra regexes added to built-in secret masking
stage_bundle = true          # true: stage BRIEF.md + TRANSCRIPT.md inside target folder (with UserTemp / command fallback)
                             # false: always use command-based relay (`sessiontower show <ref> --transcript`)
bundle_ttl_hours = 24        # hours before a staged bundle is swept across all tracked folders (valid: 1..=720)
max_bundles = 20             # maximum retained bundles per handoff root before oldest are pruned (valid: 1..=200)
brief_turns = 8              # default conversational turns in Smart BRIEF.md (valid: 1..=100)
clipboard_max_chars = 32000  # hard character cap for --copy / picker Copy export (valid: 4000..=200000)
```

## Validation and Warning Rules

Consistent with `specs/001-session-relay/contracts/config.md`:
- Unknown keys never abort startup; they emit a localized `doctor` warning.
- Out-of-range numeric values clamp or fall back to the default value and emit a localized
  `doctor` warning (never crash or silently disable secret masking):
  - `bundle_ttl_hours == 0` or `> 720` -> default `24` + warning
  - `max_bundles == 0` or `> 200` -> default `20` + warning
  - `brief_turns == 0` or `> 100` -> default `8` + warning
  - `clipboard_max_chars < 4000` or `> 200000` -> default `32000` + warning
- `clipboard_max_chars` (default `32000`, valid `4000..=200000`) is a character cap
  independent of the `74,994` raw UTF-8 byte OSC 52 cap (`<= 99,992` Base64 bytes). If a
  payload fits within `clipboard_max_chars` but exceeds `74,994` raw UTF-8 bytes on the OSC 52
  path, `--copy` skips OSC 52 and falls back to `file_fallback` (exit `12`).
- `BRIEF.md`'s `24,000`-character cap is fixed (not configurable in `config.toml`).
- `Config.relay.extra_secret_patterns` continues to behave identically (secret masking cannot
  be disabled).
- No config key is added for external LLM endpoints or background network sync (Constitution
  Principle V v1.1.0: zero network, LLM, or background sync; user-initiated export, native
  clipboard, and OSC 52 are allowed).
