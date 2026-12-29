# Quickstart Results

Results of [quickstart.md](quickstart.md) runs on real machines (T083, T090; the relay check
of T068 goes to research R6). Each entry names the build, the machine and what was checked; a
scenario is only marked passed for the parts actually run.

## Windows 11 x86_64, real stores, 2026-12-21

Build: release from the commit that adds this file, which is `d8b5387` plus the fixes below;
the binary in a folder whose path has a space and not on PATH. Stores: Claude Code 531
sessions (7.1 GB, 163 sessions with copies in other project folders), Codex 242, Antigravity
353. OS display language Korean.

| Scenario | Result |
|----------|--------|
| 1 Detect | Passed. All three agents found with counts. Warnings: Claude 12 and Antigravity 2 are lines of invalid JSON in the stores (checked with a separate parser), so counting them is right; `doctor` exits 1 for them. |
| 2 List | Passed for the JSON shape and order: `list --json --limit 5` returns Claude, Codex and Antigravity sessions newest first with every contract field. The comparison with each agent's own picker is not done yet. |
| 3, 21 Budget on real data | Passed after a fix: warm first frame 8.1–13.8 ms (budget 50 ms on the 1,000-session corpus). It was 61–70 ms, because the whole 7.7 MB index was decoded first (about 55 ms); the first frame now reads only the list rows. Idle RSS 23.7–24.1 MB (budget 30), refresh 211–348 ms, which now includes decoding the index and showing the cached message texts. Right after a launch that parsed every store, idle RSS was 36–39 MB, with the old build too. |
| 4 Filter + preview | CLI part passed: `search` by words of a user message returns the session with `via_message` set; `show --brief --json` has `session`, `tail` (8 turns), `version`. First preview of the largest transcript (691 MB) 608 ms, cached 0.4 ms; the 300 ms budget is set for 25 MB. TUI part not run yet. |
| 6 Relay | `--print` part passed: the opening message to Codex is 599 characters (Korean 466), has no transcript body, and quotes the binary's path with a space; the load command as written prints page 1/6 (19,692 characters) ending with the quoted next-page command. Starting the agents is not run yet. |
| 7 Transcript on real data | Real-data part passed for the largest session of each agent: Claude 6 pages, Codex 13, Antigravity 40, each ≤ 20,000 characters; every page but the last ends with the command for the next one, the last with the end marker; the turn headers are the user and assistant turns of `show --json` in the same order, and there is one line per tool call (310, 358 and 1,890). Antigravity replies contain markdown `###` headings of their own, which a reader must not take for turn headers. The fixture part (compaction summary, duplicates, sub-agent, excluded records) is covered by the test suite, not rerun by hand. |
| 14 Language | CLI part passed after a fix. By OS language with no `--lang` or config, `doctor` is Korean; `relay --print --lang ko` has no English UI text; `show --transcript` pages are the same in Korean and English. `--lang de` gave Korean, the OS language, instead of English; now `doctor`, `list` and `relay --print` with `--lang de` equal the English output, and `doctor` warns about a `ui.language` with no translation. With `doctor-paths` removed from ko.ftl, only that line was English and `cargo xtask ftl-check` failed for ko. The list, preview and picker in Korean and the column alignment are not checked yet. |
| 18 Motion | Not passed yet: `animation_frame_max_ms` after opening both pickers was 1.3–1.7 ms in 10 runs, but 6.4 ms in the first run after the binary was replaced (budget 5). Still monograms and the art file are not checked yet. |
| 19 Single agent | CLI part passed with `PATH` holding only Codex's folder, `launch.use_shell = false` and no Claude or Antigravity store: `doctor` shows Claude Code and Antigravity unavailable and Codex installed, and the list opens (bench). With `agents.claude.root` at a fixture copy, its sessions are listed and `resume` exits 5 with the reason; the copy is unchanged. The disabled cards in the picker are not checked yet. |
| 22 Config overrides | CLI part passed on fixture copies: overridden Codex `start` and `resume` appear in `relay --to codex --print` and `resume --print`; with `ui.theme = "dark"` a colour of 1.10:1 is reported and replaced by the default; an unknown key is reported and ignored. Glyph and colour in the list are not checked yet. |
| 24 Location variables | Passed on fixture copies: with `CLAUDE_CONFIG_DIR` and `CODEX_HOME` at moved copies, `doctor` shows those roots with the same counts as config roots at the originals; `skill install --dry-run` names `<CLAUDE_CONFIG_DIR>\skills`, `<CODEX_HOME>\skills` and `~\.gemini\config\skills`, or `agents.agy.skills` when set; `agents.codex.root` wins over `CODEX_HOME`. Nothing was written. |

### Found and fixed

- A cache made by an older build kept its parse results for unchanged files: one 2025 Codex
  rollout showed 20 warnings from a parser version before the 2025 format was known, while a
  fresh cache showed 0. The index now stores a fingerprint of the parsing code and parses
  every store again when it differs; the list shows the cached rows meanwhile.
- That parse took 20–84 s on this store, depending on what the OS still had cached, and a
  command such as `show` waited for it after every upgrade. The fingerprint now covers only
  the modules that parse, and changed files are parsed on several threads: a full parse takes
  5.8–6.2 s instead of 20.6–21.4 s with the files in the OS cache, the first command after an
  upgrade 4.1 s, and `list --json` gives the same 1,130 sessions as before. The peak working
  set of that parse went from 74 MB to 90–96 MB.
- 2025 Codex rollouts had no time, so they sorted last without a date. Their header's time now
  dates them.
- Every refresh compared each pair of copies of a Claude session byte by byte, about 4.3 GB
  per refresh on this store (1.4 s warm in the OS file cache, far more after a reboot). The
  result is now kept until either copy's size or time changes: `list` went from 1.7 s to
  0.3 s, and a transcript page takes 0.4 s (research R6 had measured about 1.8 s before).
- The warm first frame was over budget on this store; see scenario 3.
- A copy that was still being written to, such as a relocated session in use, was compared in
  full on every refresh and every transcript page; growth by appending now keeps the result
  (research R5).
- A language chosen with `--lang` or in config that has no translation file fell through to
  the OS language; it now gives English (research R16).

### Still open

- After an upgrade that changes parsing code, the first command waits for the parse: 4.1 s
  on this store with the files in the OS cache, 22 s right after a release build had pushed
  them out (84 s on one thread in a similar state). The list shows the cached rows meanwhile.
- Scenario 18: the first picker frame after the binary was replaced took 6.4 ms against 5;
  measure again after a reboot to tell a cold start from a real overrun.
- Not run yet on this machine: the comparison with each agent's own picker in scenario 2; the
  TUI parts of scenarios 4, 5, 6, 8, 11, 14–20 and 22; scenarios 9, 10, 12, 13 and 23 (10 and
  the fixture part of 13 are covered by the test suite).

## Windows 11 x86_64, post-Phase 10/11 verification, 2026-12-30

Build: release binary from `target/release/sessiontower.exe` (with `9dd146d` and `69f449f`, 5
shipped locales and 3D wordmark card art), copied to a temporary folder containing a space
(`Space Dir/sessiontower.exe`) off `PATH`. All checks ran against isolated temporary
`LOCALAPPDATA`, `APPDATA`, `XDG_CACHE_HOME` and `XDG_STATE_HOME` directories so real user
stores, caches and skills were untouched.

| Scenario | Result |
|----------|--------|
| 3, 21 Budget (1,000-session / 25 MiB corpus) | Passed via `cargo run -p xtask --locked -- budget`: warm first frame `11.68 ms` (limit `50 ms`), idle RSS `17.99 MB` with Stage 2 expanded (limit `30 MB`), first preview `79.15 ms` (limit `300 ms`), cached preview `1.28 ms` (limit `30 ms`), slowest picker art frame `0.91 ms` (limit `5.0 ms`), scroll and list frames `177` total (`p50 0.51 ms`, `p95 0.87 ms`, `max 1.95 ms`, `0 > 16.67 ms`). |
| 6 Relay (CLI, spaced path off `PATH`) | Passed: `relay <ref> --to codex --print --lang ko` quoted `Space Dir/sessiontower.exe` and included the PowerShell `&` hint; executing page 1 returned `10,630` characters (`<= 20,000`). Interactive agent start stays open (`T068`). |
| 8 Integrations (CLI generation) | Passed `9/9` targets (`wezterm`, `tmux`, `zellij`, `kitty`, `wt`, `zsh`, `bash`, `fish`, `pwsh`) exited 0 with non-empty snippets. Live hotkey/popup checks stay open (`T083`). |
| 12 Optional skill | Passed in isolated temp roots: `skill install` exited `0`; editing `codex/skills/sessiontower/SKILL.md` and re-running `skill install --agent codex` exited `6` without overwriting. |
| 13 Secrets | Passed on `fixtures/secrets/claude`: `list --json` contained `[secret masked]` and SHA-256 hashes of all fixture files were unchanged before and after. |
| 14 Language (5 locales + fallback) | Passed: `--lang de --help` matched `--lang en --help`; `ko`, `ja`, `zh` and `es` help text localized cleanly (`cargo xtask ftl-check --notes`: `en`, `es`, `ja`, `ko`, `zh` all complete, `184` messages each). Live `Ctrl+L` cycling across all 5 locales verified in `probe.rs` (`240` matrix combos) and `tui_pty.rs` (`ko -> ja` `"検索"` check). |
| 16 Screen reader (CLI) | Passed: `--screen-reader` with piped `q` emitted zero ANSI escape bytes (`0x1b`). NVDA and VoiceOver manual runs stay open (`T083`). |
| 18 Motion stability (10 back-to-back runs) | Resolved previous cold-run overrun: across 10 consecutive `--bench` runs opening both pickers from the copied `Space Dir/sessiontower.exe`, `first_frame_ms` ranged `17.22-24.58 ms` and `animation_frame_max_ms` ranged `0.85-1.26 ms` (run 1: `0.89 ms`, budget `5.0 ms`). |
| 19 Single agent (missing binary) | Passed: `resume` with a nonexistent binary exited `5`. |
| 22 Config warnings | `doctor --json` reported `config_warnings`: `ui.bogus_key: unknown key or invalid value; ignored`. Contrast-warning path is covered by `cli_doctor::a_configured_colour_below_the_contrast_ratio_is_reported` (requires a remembered or declared background). |
| 24 Location variables | Passed: `CLAUDE_CONFIG_DIR` resolved Claude root to temp corpus; `agents.codex.root` took precedence over `CODEX_HOME`. |

### Remaining manual checks before v0.1.0 tag

- `T009`: macOS Antigravity store-layout spike (Windows and Linux completed).
- `T068`: live interactive `Tab` relay into Codex, Claude Code and Antigravity (including spaced binary path off `PATH`).
- `T083`: interactive hotkeys across all 9 terminals/shells, NVDA (Windows) and VoiceOver (macOS) walkthroughs, and clean-VM first-install stopwatch timing.
- `T090`: full quickstart 1-24 pass on macOS (arm64/x86_64) and Linux (x86_64/arm64).
