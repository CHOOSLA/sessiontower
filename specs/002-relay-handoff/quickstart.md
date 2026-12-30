# Quickstart Validation Guide: Rich Session Handoff (`002-relay-handoff`)

End-to-end validation scenarios covering `US1`-`US4`, `FR-001`-`FR-018`, and `SC-001`-`SC-007`.
Contract details live in [contracts/cli.md](contracts/cli.md), [contracts/keys.md](contracts/keys.md),
[contracts/config.md](contracts/config.md), and [contracts/bundle.md](contracts/bundle.md).

## Prerequisites

- Built `sessiontower` binary (`cargo build --release --locked -p sessiontower`)
- At least two fixture or local sessions, including:
  - one long **220+ turn / 6+ page** synthetic or fixture session with tool calls (matching
    `SC-002`)
  - one session containing a test secret pattern such as `sk-...` or `password=demo-secret`,
    including a secret placed straddling each handoff truncation boundary (`100`-char title cut,
    `160`-char footprint cut, `200`-char tool bullet cut, `300`/`1,000`-char steering note cut,
    `1,200`-char opening goal cut, and `24,000`/`clipboard_max_chars` turn body cut)
- A clean test Git repository (plus a nested monorepo subdirectory `packages/web/`, a Git
  worktree, and a fixture with a symlink/invalid `.git` file)

## Scenarios

### Q1. Workspace two-tier bundle staging and clean Git status (`US1`, `FR-001`-`FR-003`, `SC-005`)
1. Inside a clean Git repository, run `sessiontower relay <long-ref> --to codex` (or `Tab -> 1`).
2. Confirm `.sessiontower/handoff/<bundle-id>/{BRIEF.md,TRANSCRIPT.md,bundle.json}` exist.
3. Run `git check-ignore -q .sessiontower/` -> expect exit code `0`.
4. Run `git status --porcelain` -> expect completely empty output.
5. Run `git diff .gitignore` -> expect no changes.
6. Check `.git/info/exclude` -> expect exactly one `.sessiontower/` line (repeating relay does
   not duplicate it).

### Q2. Sandbox read without external-home access (`US1`, `FR-002`, `FR-006`, `SC-001`, `SC-002`)
Run this explicit **3-agent manual sandbox matrix** (separate from automated Rust bundle
assertions), confirming `external_home_accesses == 0` and `brief_reads == 1` prior to the first
continuation response for each agent:

| Target agent | Opening prompt points to `BRIEF.md` | `brief_reads == 1` | `external_home_accesses == 0` | Summarizes decisions and next steps |
|--------------|--------------------------------------|--------------------|-------------------------------|-------------------------------------|
| Claude Code | [x] | [ ] | [ ] | [ ] |
| Codex CLI | [x] | [ ] | [x] | [ ] |
| Antigravity CLI | [x] | [x] | [x] | [x] |

Windows live Q2 run notes (`2026-12-30`):
- **Antigravity CLI (`--sandbox`)**: passed live end-to-end (`status: SUCCESS`, `brief_reads == 1`, `transcript_reads == 0`, `external_home_accesses == 0`, accurate 3-decision and next-step summary, zero raw `ghp_` secrets).
- **Codex CLI (`--sandbox read-only`)**: first live run uncovered that protected `D:P` ACLs stripped `CodexSandboxUsers` and Codex's synthetic capability SID, causing `Access is denied` on `BRIEF.md`. After switching verified-private roots to preserve parent ACL inheritance (`5dfc162`), quota-free OS-level verification via `codex sandbox` (elevated Windows Restricted-Token Sandbox) read the staged `BRIEF.md` with **`exit 0`** while blocking `C:\Users\cnckd\.claude` (`exit 1`, `Access is denied`). Live LLM continuation replies for both default `gpt-6.2-sol` and `-m gpt-6.3-astra` were blocked locally by the shared ChatGPT account usage limit (resets at 11:01 PM).
- **Claude Code (`--restricted --tools Read`)**: opening prompt pointed directly to `BRIEF.md`. Live runs with both default `claude-opus-5-6` (`--safe-mode`) and `--model sonnet` (no `--safe-mode`, restored `LOCALAPPDATA`) returned HTTP 403 `oauth_not_allowed_for_organization` from Anthropic's server (inactive subscription billing/org status).

1. Launch a relayed session in each workspace-scoped sandboxed agent.
2. Confirm the opening prompt points directly to `.sessiontower/handoff/<bundle-id>/BRIEF.md`.
3. Record `brief_reads` and `external_home_accesses` before the first continuation reply.

### Q3. `BRIEF.md` cap, 30-entry footprint, and `Turn #N` truncation pointer (`FR-005`, `SC-002`)
1. Relay a session containing 50+ unique tool calls and one 60,000-character assistant reply.
2. Confirm `BRIEF.md` character count is `<= 24,000`.
3. Confirm `## Touched files and commands` lists at most `30` unique entries plus overflow note.
4. Confirm the oversized turn shows a `[truncated; read full text in TRANSCRIPT.md under Turn #N]`
   pointer and `TRANSCRIPT.md` holds the full unclipped turn under that exact `Turn #N` heading.

### Q4. Monorepo subdir, Git worktree, submodule, external `commondir`, and non-Git staging (`Edge Cases`, `FR-003`)
1. Standard repo and nested monorepo subdir (`packages/web/`): verify
   `git check-ignore -q .sessiontower/` exits `0`, matches `git rev-parse --git-path info/exclude`,
   and keeps `git status --porcelain` empty.
2. Linked Git worktree (`gitdir:` file + `<wt_gitdir>/gitdir` back-link) and real submodule
   (`.git/modules/` or `core.worktree`): verify `info/exclude` parity against
   `git rev-parse --git-path info/exclude` and empty `git status --porcelain`.
3. External `commondir` on `.git/` directory, unrelated Git dir, symlink/invalid `.git` file,
   or broad parent `.gitignore` negation (`!*` / `!.*`): confirm staging does **not** cross
   outside the target repo and falls back safely to `UserTemp` with a warning.
4. Plain non-Git directory: confirm no `.git` folder is created and the bundle still stages
   cleanly.

### Q5. Missing `session.cwd`, read-only target, and Windows temp fallback (`US1`, `FR-004`)
1. Missing `session.cwd`: confirm `launch_cwd = $HOME`, `staging = UserTemp`, and no
   `$HOME/.sessiontower/` directory is created.
2. Read-only target folder (or non-writable mock root): run `sessiontower relay <ref> --to codex`
   and confirm fallback to Unix `<os_temp>/sessiontower-handoff-<euid>/<bundle-id>/` (or Windows
   `<user_temp>/sessiontower-handoff/<bundle-id>/` / `paths.state/handoff-temp/<bundle-id>/`)
   with a one-line notice, and `CommandFallback` when staging fails completely.
3. Windows shared/inherited workspace or pre-created shared `<user_temp>/sessiontower-handoff`:
   verify verified-private parent ACL inheritance on newly created dirs/files (preserving
   `CodexSandboxUsers` / `S-1-15-*` / unmapped foreign-domain capability SIDs while rejecting
   `Everyone`, `Authenticated Users`, `BUILTIN\Users`, and other local/domain users), verify
   `%TEMP%`'s own root ACL is never modified, and verify shared dirs fall back to `UserTemp` /
   `paths.state/handoff-temp/<bundle-id>/` (with strict `D:P`), then `CommandFallback`.

### Q6. Owner-only permissions, `HandoffRegistry` expiry sweep, and `relay --clean` (`FR-007`)
1. On Unix, verify bundle directory mode is `0700` and file modes are `0600`; on Windows,
   verify sandbox-compatible private ACL inheritance on verified-private `Workspace` and
   `UserTemp` subdirs, and strict protected `D:P` ACLs on `paths.state/handoff-temp` fallback
   and explicit exports into shared directories.
2. Verify `state_dir/handoff-registry.json` contains only paths, timestamps, and `meta_sha256`
   (no transcript text, titles, or notes). Verify corrupt registry triggers mandatory
   non-overwriting `.corrupt-<timestamp>.json` backup (preserving original on backup failure),
   salvages verified entries / scans deterministic roots, and reports `corrupt_backups` in
   `doctor --json`.
3. Backdate **both** `bundle.json` and the matching registry entry (recomputing `meta_sha256`,
   or using a test clock) past 24 hours and verify auto-sweep honors the 60s grace window for
   freshly created bundles before running `sessiontower doctor --json` -> confirm the expired
   bundle is deleted across folders and `handoff_bundles.expired_removed >= 1`.
4. Add an extra user file (`user-note.txt`) inside one tracked bundle dir, modify `BRIEF.md`
   bytes (`brief_sha256` mismatch), and replace `bundle.json` together with body files
   (`meta_sha256` mismatch), run cleanup, and confirm non-recursive verified deletion
   preserves all three with `skipped_unverified >= 3`.
5. Run `sessiontower relay --clean --json` on verified tracked bundles -> confirm all verified
   bundles are removed (`remaining_bundles == 0`) and empty `.sessiontower/handoff` /
   `.sessiontower` directories are removed.

### Q7. Two-keypress default preserved (`US2`, `FR-008`, `SC-003`)
1. Open the TUI, select a session, press `Tab`, then press `1`.
2. Confirm the relay launches immediately with default smart brief, no steering note, and
   session's recorded folder in 2 keypresses.

### Q8. Optional steering note, slice presets, and folder toggle in `Tab` picker (`US2`, `FR-009`, `FR-010`)
1. Scroll the Preview pane up to an earlier turn and press `Tab`.
2. Press `n`, type a short instruction, press `Enter` -> verify note pill updates (`Esc` cancels
   an unsaved edit without closing the modal).
3. Press `s` repeatedly -> verify cycle: `Smart brief` -> `Last 5` -> `Last 15` -> `Last 30` ->
   `From Preview top` -> `Full`.
4. Press `d` -> verify toggle between `Session folder` and `Current folder`.
5. Press `1` -> confirm target launches in the current folder and `BRIEF.md` reflects the note
   and selected turn slice.

### Q9. Clipboard copy, OSC 52 cap, and headless fallback (`US3` core/TUI, `US4` CLI, `FR-011`-`FR-013`, `SC-004`)
1. **US3 Unit test injection**: run unit tests using the injected `ClipboardBackend` trait in
   `clipboard.rs` to verify `# sessiontower handoff export v1`, `[secret masked]`,
   `chars <= clipboard_max_chars`, `omitted_older_turns > 0`, Windows privacy-format failure
   abort (never reporting `confirmed`), and remote-first SSH skip on **all OSes** without any
   test env-var hook.
2. **US3 Interactive PTY OSC 52 capture (`tests/tui_pty.rs`)**: launch under `SSH_TTY` (and
   separately with `$TMUX` set) and confirm OSC 52 output respects the `<= 74,994` raw UTF-8
   byte cap and emits double-ESC passthrough under `$TMUX`.
3. **US4 Headless non-TTY fallback**: run `sessiontower relay <long-ref> --copy --json` under
   `SSH_CONNECTION` with no TTY on any OS -> verify exit code `12`, `stdout` JSON containing
   `"mode": "copy"`, `"method": "file_fallback"`, `"delivery": "saved_file"`, and a valid
   `fallback_path`, AND `stderr` JSON containing
   `{"error":{"code":"clipboard_unavailable",...}}`.

### Q10. Standalone Markdown file export (`US3` TUI/core, `US4` CLI, `FR-014`, `SC-004`)
1. **US3**: trigger TUI `e` / core `HandoffExport` twice in the same folder and verify two
   distinct non-overwriting `sessiontower-handoff-<agent>-<safe_id_slug>*.md` files.
2. **US4**: run `sessiontower relay <long-ref> --full --output --json` twice in the same
   folder -> confirm two distinct non-overwriting files are created, each holding the full
   masked conversation.
3. **US4**: run `sessiontower relay <ref> --output <existing-file>` -> confirm exit code `1`
   (`export_exists`) without overwriting `<existing-file>`.
4. **US4**: run `sessiontower relay <ref> --output` targeting a path inside `agent.home`
   (enabled or disabled), `cache_dir`, or `.git/` -> confirm exit code `1`
   (`unsafe_write_target`).

### Q11. Uniform secret masking across every surface (`US1`-`US3` core/TUI, `US4` CLI, `FR-015`, `SC-006`)
1. Seed test secrets (including a custom `relay.extra_secret_patterns` regex) in title (both a
   clipped first-prompt secret straddling the 200-char adapter boundary AND a distinct custom
   200-char user title that must stay preserved), folder, user message, assistant reply, tool
   command, and CLI `--note` (unclipped masking before `300`/`1,000` cut). Also verify the TUI
   note editor rejects typing/pasting beyond `4,096` chars atomically without pre-cutting a
   potential secret token. Verify straddling cuts at `100`-char title, `160`-char footprint,
   `200`-char tool bullet, `300`/`1,000`-char output note, `1,200`-char opening goal, and
   `24,000`/`clipboard_max_chars` turn body, plus metadata reduction staying `<= 650` chars at
   `cap = 4,000`.
2. Verify secret masking runs **before** every truncation so 100% of secrets in included
   fields appear as `[secret masked]` and excluded/truncated fields emit zero raw or partial
   secret tokens in `BRIEF.md`, `TRANSCRIPT.md`, opening message (`--print` in `US4`),
   `session_name`, `show --transcript`, clipboard export, and file export, with per-artifact
   `masked_secrets` counts (`TRANSCRIPT.md` does not count `BRIEF.md`-only steering-note
   replacements).
3. Export a `Full` slice clipped by `clipboard_max_chars` (including a session whose first turn
   is an assistant reply) and confirm `## Opening goal` is reinstated whenever `Turn #<U1>` is
   dropped or truncated by budget fitting.

### Q12. CLI parity, dry-run `--print`, `--no-bundle` slicing, and `clap` matrix (`US4`, `FR-017`)
1. Run `sessiontower relay <ref> --to codex --print --json` -> confirm zero bundles, registry
   files, workspace/temp files, or `.git/info/exclude` mutations (normal `cache_dir` index
   refresh matches `v0.1.0` `resume --print`).
2. Run `sessiontower relay <ref> --to codex --no-bundle --print` -> confirm legacy `v0.1.0`
   `show <ref> --transcript` command is preserved.
3. Run `sessiontower relay <ref> --to codex --no-bundle --last 5 --note "..." --print` ->
   confirm `--last 5` and inline masked note are passed (and verify a `> 300`-char note emits a
   stderr warning). Also run `sessiontower show <long-ref> --transcript --last 5` where those
   5 turns span **2+ pages** and confirm every pagination footer preserves `--last 5` (same for
   `--from-turn`), and verify `format_cli_ref` quoting parity (and exit `10` on control chars)
   between `load_command` and every pagination footer.
4. Verify the full `clap` parsing matrix:
   - `relay <ref> --output` (default path, succeeds)
   - `relay <ref> --output --json` (default path + JSON, succeeds)
   - `relay <ref> --output result.md` (explicit path, succeeds)
   - `relay --output=result.md <ref>` (explicit path before `<ref>`, succeeds)
   - `relay --output <ref>` (missing `<ref>`, exits `2`)
   - `relay <ref> --to codex --json` (interactive mode without `--print`, exits `2`)
   - `relay <ref> --copy --print` (mutually exclusive, exits `2`)
   - `--to` + `--copy`, `--last` + `--full`, and `--last 0` (exit `2`)

### Q13. 5-language completeness and screen-reader parity (`FR-016`)
1. Run `cargo xtask ftl-check` -> verify 0 missing keys across `en`, `ko`, `ja`, `zh`, `es` and
   all `relay-opening*` templates `<= 500` chars.
2. Run `sessiontower --screen-reader` and verify numbered prompts expose note, slice, folder,
   copy, export, instant `1..3` relay, and emit zero ANSI/OSC 52 escape sequences.

### Q14. Closure builds and Principle IV performance budgets (`FR-018`, `SC-007`)
1. Note the expected one-time `v0.1.0 -> v0.2.0` cache rebuild on first run.
2. Run `SESSIONTOWER_CORE_CLOSURE=parser cargo check -p sessiontower-core` and
   `SESSIONTOWER_CORE_CLOSURE=brief cargo check -p sessiontower-core` -> both pass, verifying
   `handoff` stays excluded from both closures.
3. Run `cargo xtask budget` -> first frame `<= 50 ms`, cached preview `<= 30 ms`, animation
   frame and full `Picker::render` across `n`/`s`/`d` and post-`c`/`e` status transitions
   (longest localized string across all 5 locales) `<= 5 ms`.
4. Benchmark release-mode file export latency on an `~8 MiB` (`< 10 MiB`) synthetic transcript
   (measured from session read/parse through masking, rendering, and sibling-temp + link/rename
   file write completion, excluding external OS clipboard IPC) -> confirm median-of-5 latency
   `< 250 ms`.
