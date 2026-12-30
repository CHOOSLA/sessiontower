# CLI Contract Extensions (`002-relay-handoff`, JSON schema v1 additive)

All `v0.1.0` commands, flags, exit codes, and JSON schema v1 fields documented in
`specs/001-session-relay/contracts/cli.md` remain backward compatible. This document defines
the extended `show --transcript` slice flags, the unified `sessiontower relay` surface, and
additive `doctor --json` fields.

## Command Matrix

```text
sessiontower show <ref> --transcript [--last <N> | --from-turn <N>] [--page <N>]

sessiontower relay <ref> (--to <agent> | --copy | --output [PATH])
    [--note <TEXT>]
    [--last <N> | --from-turn <N> | --full]
    [--cwd <session|here|PATH>]
    [--no-bundle]
    [--print]
    [--json]

sessiontower relay --clean [--json]
```

### `show <ref> --transcript` Slice Extensions

- `--last <N>` and `--from-turn <N>` are mutually exclusive (`N >= 1`; `0` or both together
  exits `2`).
- Slicing selects conversational turns (`Role::User | Role::Assistant`; tool calls stay
  attached to their turn), then paginates the sliced output with `--page <N>` (unchanged
  `<= 20,000` char pages, `page i/n` footer, exit `7` when out of range).
- **Every pagination footer preserves the active slice flag**: when `--last <N>` or
  `--from-turn <N>` is supplied, the `next:` command emits
  `sessiontower show <ref> --transcript --last <N> --page <p+1>` (or
  `--from-turn <N> --page <p+1>`), accounting for the extended footer length inside the
  `20,000`-char page budget.
- **Shared reference validation and quoting (`format_cli_ref`)**: both `relay`
  `load_command` and every `show <ref> --transcript` pagination footer (both `reserve` and
  rendered `footer`) validate and format `<ref>` via the same helper: standard ASCII
  `<agent>:<id>` stays unquoted (preserving byte-for-byte `v0.1.0` unsliced compatibility),
  safe whitespace or quotable punctuation is quoted consistently, and control or shell
  injection characters exit `10` (`relay_refused`).
- When `--from-turn <N>` exceeds the total turn count `M` on a non-empty session, it clamps
  to the final turn `M..=M` with a clamped-turn notice; empty sessions yield 0 turns.
- Without `--last` or `--from-turn`, output is identical to `v0.1.0` (for standard ASCII
  references).

### `--output` `clap` Contract

`--output` is declared in Rust `clap` as:

```rust
#[arg(long, num_args = 0..=1)]
output: Option<Option<PathBuf>>,
```

- Do NOT set `allow_hyphen_values = true`.
- Do NOT force `require_equals = true`.
- `sessiontower relay <ref> --output` -> default non-overwriting path.
- `sessiontower relay <ref> --output --json` -> default non-overwriting path with JSON output.
- `sessiontower relay <ref> --output result.md` -> writes to `result.md`.
- `sessiontower relay --output=result.md <ref>` -> writes to `result.md`.
- `sessiontower relay --output <ref>` -> `<ref>` is parsed as `PATH`, so the missing
  positional `<ref>` exits `2`.

### Flag Combination Truth Table

| Combination | Result | Notes |
|-------------|--------|-------|
| Exactly one of `--to <agent>`, `--copy`, `--output [PATH]`, `--clean` | Valid | Zero or more than one exits `2`. |
| `--clean` alone or `--clean --json` | Valid | Removes tracked handoff bundles across all roots and prunes missing registry entries. |
| `--clean` with `<ref>` or any other flag except `--json` | Invalid (exit `2`) | Rejects `--note`, `--last`, `--from-turn`, `--full`, `--cwd`, `--no-bundle`, `--print`. |
| `--print` with `--to <agent>` | Valid | Dry-run; writes zero bundles, zero registry files, zero workspace/temp files, zero Git `info/exclude` mutations. |
| `--print` without `--to` (`--copy`, `--output`, `--clean`) | Invalid (exit `2`) | `--print` is accepted ONLY with `--to`. |
| `--no-bundle` with `--to <agent>` | Valid | Skips staging files; uses `CommandFallback` / `v0.1.0` command-based opening prompt. |
| `--no-bundle` without `--to` (`--copy`, `--output`, `--clean`) | Invalid (exit `2`) | `--no-bundle` is accepted ONLY with `--to`. |
| `--json` with `--copy`, `--output`, `--clean`, or `--to --print` | Valid | Emits schema v1 JSON on stdout. |
| `--to <agent> --json` without `--print` | Invalid (exit `2`) | Without `--print`, stdout/stderr belong to the launched interactive agent. |
| `--last <N>`, `--from-turn <N>`, `--full` (at most one; `N >= 1`) | Valid | Any pair together, or `N == 0`, exits `2`. |
| `--last <N>` / `--from-turn <N>` / `--note <TEXT>` with `--no-bundle` | Valid (`3-B`) | Preserves slice via `show <ref> --transcript --last/--from-turn` and inline masked `--note` (`<= 300` chars; longer notes are cut cleanly at 300 chars with ellipsis plus a 1-line `stderr` warning). |
| `--cwd <MODE>` with `--copy` | Valid | Sets the default fallback folder if clipboard is unavailable (or `$HOME` if read-only). |
| `--cwd <MODE>` with `--output` | Valid | Sets the default output folder when `PATH` is omitted (or `$HOME` if read-only). |

| Flag | Default | Meaning |
|------|---------|---------|
| `--to <agent>` | - | Target agent (`claude`, `codex`, `agy`). Stages 2-tier bundle unless `--no-bundle` or `relay.stage_bundle = false`, then launches agent. |
| `--copy` | - | Copies self-contained secret-masked Markdown export (capped at `relay.clipboard_max_chars`, default `32,000`). Uses OS clipboard, OSC 52 on interactive TTY (when neither `--json` nor `--screen-reader`), or falls back to saving a file with exit `12`. |
| `--output [PATH]` | - | Writes full selected slice as secret-masked Markdown with non-clobbering sibling-temp + link/rename creation (never leaves partial files or overwrites). When `PATH` is omitted, uses non-overwriting `sessiontower-handoff-<agent>-<safe_id_slug>.md` (appending `-2`, `-3`, ...) in the target folder (or `$HOME` if read-only). |
| `--note <TEXT>` | none | Optional steering instruction (masked; max `1,000` chars in `BRIEF.md`/export, inline in prompt when `<= 300` chars). With `--no-bundle`, inline masked note is capped at `300` chars with ellipsis and 1-line `stderr` warning if cut. |
| `--last <N>` | smart (`8`) | Include the latest `N` conversational turns (`Role::User | Role::Assistant`; tools attached as bullets). |
| `--from-turn <N>` | smart (`8`) | Include conversational turns `N..=M` (1-based; `N == 0` exits `2`; when `N > M` on a non-empty session, clamps to final turn `M..=M` with a clamped-turn notice; empty sessions yield 0 turns). |
| `--full` | smart (`8`) | Include all conversational turns `1..=M`. |
| `--cwd <MODE>` | `session` | `session` (recorded `session.cwd`, fallback `$HOME`), `here` (current launch dir), or explicit existing directory `PATH`. |
| `--no-bundle` | false | Skip staging files and use the command-based opening prompt (`<bin> show <ref> --transcript`, plus `--last`/`--from-turn` when requested). |
| `--print` | false | Dry-run with `--to <agent>`: print rendered command (or JSON plan) with zero bundle/registry/workspace/temp/Git `info/exclude` writes. |
| `--clean` | false | Immediately remove all tracked handoff bundles across all roots (plus empty `.sessiontower/handoff` / `.sessiontower` parent dirs) and prune missing registry entries. |

## `--print` Contract

- `--print` writes zero bundles, zero registry files, zero workspace/temp files, and zero Git
  `info/exclude` mutations. Normal `cache_dir` index read/refresh remains identical to
  `v0.1.0` `resume --print`.
- Default `sessiontower relay <ref> --to <agent> --print` emits the planned `BRIEF.md` launch
  command (and `relay_plan` JSON with `--json`) without staging any files on disk.
- `sessiontower relay <ref> --to <agent> --no-bundle --print` preserves the exact `v0.1.0`
  executable `<bin> show <ref> --transcript` command (with `--last`/`--from-turn` and inline
  masked `--note` when supplied).

## Exit Codes (Additive)

All existing exit codes (`0, 1, 2, 3, 4, 5, 7, 10`) stay identical. Exit `12` is added and
existing codes gain the clarified conditions below:

| Code | Error `code` | Meaning |
|------|--------------|---------|
| `12` | `clipboard_unavailable` | `--copy` could not deliver via native clipboard or OSC 52 (including oversized OSC 52 payloads or `--json`/`--screen-reader` without native clipboard). The export was saved to the fallback Markdown file path. |
| `1` | `folder_missing` | `--cwd <PATH>` does not exist or is not a directory. |
| `1` | `export_exists` | Explicit `--output <PATH>` already exists; files are never overwritten (non-clobbering sibling-temp + link/rename creation). |
| `1` | `unsafe_write_target` | Candidate write target (workspace, temp handoff subdir, Git `info/exclude`, export, or state registry/lock path) resolves inside `.git/`, `Config::protected_paths()` (all enabled/disabled `agent.home` / `agent.skill_dir` plus `cache_dir`), or through a symlink/reparse point. |
| `10` | `relay_refused` / `relay_too_long` | Applies to `CommandFallback` / `--no-bundle` when `<bin>` path contains unsafe shell characters or the load command cannot fit, AND to bundle mode when the complete rendered launch command exceeds OS limits (including Windows UTF-16 `<= 7,500` code units across `use_shell=true`, direct `render_args`, `.cmd`/`.bat` refusal, and custom `agents.<id>.start` templates). |

### Dual-Stream Contract for `relay <ref> --copy --json` Exit `12`

When `sessiontower relay <ref> --copy --json` falls back to saving a file (exit `12`):
- `stdout` emits the structured `mode: "copy"` JSON object with `"method": "file_fallback"`,
  `"delivery": "saved_file"`, and `"fallback_path": "<path>"`.
- `stderr` emits `{"error":{"code":"clipboard_unavailable","message":"..."}}`.

## Clipboard and OSC 52 Rules

- Delivery order for `--copy` (and picker Copy):
  1. Native OS clipboard (skipped on **any OS** — Windows, macOS, Linux — whenever `SSH_TTY` or
     `SSH_CONNECTION` is set; on Windows, aborted without reporting `confirmed` if any privacy
     exclusion format fails) -> `"method": "native"`, `"delivery": "confirmed"`.
  2. OSC 52 on an interactive TTY (note: tmux `>= 3.3` requires `set -g allow-passthrough on`)
     -> `"method": "osc52"`, `"delivery": "best_effort"`.
  3. Saved Markdown fallback file (exit `12`) -> `"method": "file_fallback"`,
     `"delivery": "saved_file"`.
- `--json` and `--screen-reader` stdout NEVER emit OSC 52 escape sequences. Without a native
  clipboard, those modes go directly to `file_fallback` (exit `12`).
- OSC 52 raw UTF-8 byte cap is `74,994` bytes (`<= 99,992` Base64 bytes). If the encoded
  payload exceeds `74,994` raw UTF-8 bytes, `--copy` skips OSC 52 and triggers `file_fallback`
  (exit `12`).
- Only `"native"`, `"osc52"`, and `"file_fallback"` exist as delivery methods in the public
  CLI contract (no test-only clipboard environment override).

## Additive JSON Shapes (Schema v1)

### `relay <ref> --to <agent> --print --json`
```json
{
  "version": 1,
  "mode": "relay_plan",
  "session": "claude:1f3a9c2b-...",
  "to": "codex",
  "cwd": "/path/to/project",
  "staging": "workspace",
  "bundle_dir": "/path/to/project/.sessiontower/handoff/<bundle_id>",
  "brief_path": "/path/to/project/.sessiontower/handoff/<bundle_id>/BRIEF.md",
  "transcript_path": "/path/to/project/.sessiontower/handoff/<bundle_id>/TRANSCRIPT.md",
  "slice": { "kind": "smart", "turns": 8 },
  "masked_secrets": 2,
  "command": "codex '[sessiontower] ...'"
}
```
(`staging` is `"workspace"`, `"user_temp"`, or `"command_fallback"`; path fields are `null` for
`"command_fallback"`. `slice` uses one of: `{ "kind": "smart", "turns": <brief_turns> }`,
`{ "kind": "last", "turns": <n> }`, `{ "kind": "from_turn", "from_turn": <n> }`, or
`{ "kind": "full" }`. `masked_secrets` reports total distinct replacements across the planned
bundle (`TRANSCRIPT.md` plus steering note, matching `HandoffBundleMeta.masked_secrets`), or
replacements inside the opening message for `"command_fallback"`.)

### `relay <ref> --copy --json`
```json
{
  "version": 1,
  "mode": "copy",
  "session": "claude:1f3a9c2b-...",
  "method": "native",
  "delivery": "confirmed",
  "chars": 14820,
  "omitted_older_turns": 12,
  "masked_secrets": 2,
  "fallback_path": null
}
```
(`method` is `"native" | "osc52" | "file_fallback"`; `delivery` is
`"confirmed" | "best_effort" | "saved_file"`. On `"file_fallback"`, exit code is `12`,
`fallback_path` holds the written Markdown path, and `stderr` also emits
`{"error":{"code":"clipboard_unavailable","message":"..."}}`.)

### `relay <ref> --output [PATH] --json`
```json
{
  "version": 1,
  "mode": "export",
  "session": "claude:1f3a9c2b-...",
  "output_path": "/path/to/project/sessiontower-handoff-claude-1f3a9c2b.md",
  "chars": 28410,
  "omitted_older_turns": 0,
  "masked_secrets": 2
}
```

### `relay --clean --json`
```json
{
  "version": 1,
  "mode": "clean",
  "removed_bundles": 4,
  "pruned_entries": 1,
  "remaining_bundles": 0,
  "skipped_unverified": 0
}
```

### `doctor --json` (additive field)
Adds `"handoff_bundles"` alongside existing `v0.1.0` keys (existing keys unchanged):
```json
"handoff_bundles": { "active": 3, "expired_removed": 1, "roots": 2, "skipped_unverified": 0, "corrupt_backups": 0 }
```

## Opening Message v2 and `CommandFallback` Contract

### Bundle Mode (`Workspace` or `UserTemp`)

Used when `staging` is `Workspace` or `UserTemp` (all fixed text localized in `en`, `ko`, `ja`,
`zh`, `es`, each locale template `<= 500` chars, final rendered message `<= 1,200` chars, and
complete rendered Windows launch command UTF-16 length `<= 7,500` code units across every
execution backend: `use_shell=true`, direct `render_args`, `.cmd`/`.bat` refusal, and custom
`agents.<id>.start` templates):

```text
[sessiontower] Continue my <source-agent> conversation "<title>" (<short-id>).
First, read this handoff brief once (secrets in known formats are masked): <brief-path>
Only if you need earlier details or full text of a truncated turn, search or read: <transcript-path>
<optional inline note line: User instruction: <masked-note>>
Then summarize in a few lines what was decided and what is next, and continue from there.
```

Length reduction ladder (`<= 1,200` chars):
1. Inline steering note included if `<= 300` chars and message fits.
2. Otherwise drop inline note text and emit the short pointer line:
   `Read the user's instruction under "Steering instruction" at the top of BRIEF.md.`
3. Cut `<title>` from `100` chars down to `40` chars, then replace identity with `<short-id>`.
4. If even `<brief-path>` + `<transcript-path>` exceed `1,200` chars, or if the rendered
   Windows launch command exceeds `7,500` UTF-16 code units, fall back to `CommandFallback` or
   exit `10` (`relay_too_long`) if the load command itself cannot fit.

When `staging` is `UserTemp` on Windows, paths use forward slashes and are double-quoted if
they contain spaces. `relay-opening-pwsh` is NEVER appended in bundle mode.

### `CommandFallback` / `--no-bundle` Mode

- Keeps the `v0.1.0` `relay-opening` template. `relay-opening-pwsh` is appended exclusively
  in `CommandFallback` / `--no-bundle` when `<bin>` is quoted (because it contains spaces).
- Rendered opening message stays `<= 1,200` chars; complete rendered Windows launch command
  stays `<= 7,500` UTF-16 code units across every execution backend (otherwise exit `10`,
  `relay_too_long` / `relay_refused`).
- `<ref>` passes the shared `format_cli_ref` validation and quoting helper (matching every
  `show --transcript` pagination footer; control/injection characters exit `10`,
  `relay_refused`).
- Behavior by slice and note:
  - `Smart` (or `--full`) with no `--note`: unchanged `v0.1.0` load command
    (`<bin> show <ref> --transcript`).
  - `--last <N>` or `--from-turn <N>`: appends `--last <N>` or `--from-turn <N>` to the load
    command (`<bin> show <ref> --transcript --last <N>` / `--from-turn <N>`), and every
    subsequent `--page` footer emitted by `show` preserves that flag.
  - `--note <TEXT>`: appends the masked note inline (`<= 300` chars). If longer than `300`
    chars, cuts cleanly at `300` chars with ellipsis and emits a 1-line `stderr` warning.

## Companion Skill (`SKILL.md`) Compatibility

`crates/sessiontower/skills/sessiontower/SKILL.md` may add one short optional note referencing
`sessiontower relay <reference> --copy` / `--output`, while preserving every existing command
string required by `tests/cli_skill.rs` (`sessiontower list --json`,
`sessiontower search "<words>" --json`, `sessiontower list --json --limit 20`,
`sessiontower show <reference> --transcript`, `--transcript --page N`, and the end marker) and
introducing zero forbidden store-path substrings.
