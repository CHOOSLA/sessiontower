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
| 14 Language | Passed by OS language: with no `--lang` or config, `doctor` is Korean; `relay --print --lang ko` has no English UI text. |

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

### Still open

- After an upgrade that changes parsing code, the first command waits for the parse: 4.1 s
  on this store with the files in the OS cache. The list shows the cached rows meanwhile.
- A copy that is still being written to, such as a relocated session in use, is compared
  again on every refresh (research R5).
- Not run yet on this machine: the TUI parts of scenarios 4, 5, 6, 8, 11, 15–18, 20, 22, and
  scenarios 9, 12, 19, 23, 24.
