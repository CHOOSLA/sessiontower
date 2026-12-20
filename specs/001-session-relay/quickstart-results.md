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
| 3, 21 Budget on real data | Over budget: warm first frame 61–70 ms (budget 50 ms on the 1,000-session corpus, which measures 31 ms on the same machine). Decoding the 7.7 MB index takes about 55 ms: 21 ms message text, 5 ms prompt ids, 28 ms the rest of 2,666 entries. Idle RSS 24.5 MB (budget 30), refresh 187–221 ms. |
| 4 Filter + preview | CLI part passed: `search` by words of a user message returns the session with `via_message` set; `show --brief --json` has `session`, `tail` (8 turns), `version`. First preview of the largest transcript (691 MB) 608 ms, cached 0.4 ms; the 300 ms budget is set for 25 MB. TUI part not run yet. |
| 6 Relay | `--print` part passed: the opening message to Codex is 599 characters (Korean 466), has no transcript body, and quotes the binary's path with a space; the load command as written prints page 1/6 (19,692 characters) ending with the quoted next-page command. Starting the agents is not run yet. |
| 14 Language | Passed by OS language: with no `--lang` or config, `doctor` is Korean; `relay --print --lang ko` has no English UI text. |

### Found and fixed

- A cache made by an older build kept its parse results for unchanged files: one 2025 Codex
  rollout showed 20 warnings from a parser version before the 2025 format was known, while a
  fresh cache showed 0. The index now stores a fingerprint of the parsing code and parses
  every store again when it differs; the list shows the cached rows meanwhile, while a command
  waits for the parse (about 20 s once on this store).
- 2025 Codex rollouts had no time, so they sorted last without a date. Their header's time now
  dates them.
- Every refresh compared each pair of copies of a Claude session byte by byte, about 4.3 GB
  per refresh on this store (1.4 s warm in the OS file cache, far more after a reboot). The
  result is now kept until either copy's size or time changes: `list` went from 1.7 s to
  0.3 s, and a transcript page takes 0.4 s (research R6 had measured about 1.8 s before).

### Still open

- The warm first frame on this store (61–70 ms) is over the 50 ms budget; see scenario 3.
- A copy that is still being written to, such as a relocated session in use, is compared
  again on every refresh (research R5).
- Not run yet on this machine: the TUI parts of scenarios 4, 5, 6, 8, 11, 15–18, 20, 22, and
  scenarios 9, 12, 19, 23, 24.
