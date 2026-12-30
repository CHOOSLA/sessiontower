# Key and Mouse Contract: Unified `Tab` Relay Picker (`002-relay-handoff`)

Extends `specs/001-session-relay/contracts/keys.md`. No new global keybindings are added to
the main `List` or `Preview` focus views, keeping search typing and existing `[keys]`
rebinding rules completely unchanged.

## Two-Keystroke Default Budget (`SC-003`)

From any selected session in the list:
- Relay to an installed agent with default options (`Smart brief`, no steering note, session's
  recorded folder) = `Tab` + `1..3` (or `Enter`) = **2 keypresses**.
- Zero confirmation dialogs or extra steps are added to the default path.
- Copy or Export (`SC-004`) takes **1 keypress inside the open Relay Picker** (`c` or `e`;
  **2 keypresses** from the main list via `Tab -> c/e`).

## Relay Picker Modal (`Tab` in Relay Mode)

The existing `New` session picker (`Ctrl+O`) stays unchanged (it has no source session to slice
or export). When the picker is opened for **Relay** (`Tab`), the following single-key actions
and clickable control pills are active:

| Key | Mouse Action | Action |
|-----|--------------|--------|
| `1` .. `9` | Left click enabled card | Stage 2-tier bundle with active options and launch agent immediately |
| `Enter` (`keys.resume`) | - | Launch highlighted enabled card with active options |
| `←` / `→`, `Shift+Tab` / `Tab`, `↑` / `↓` | Wheel up / down | Cycle highlighted agent card |
| `n` | Click `[n Note]` pill | Enter inline 1-line steering-note input sub-mode |
| `s` | Click `[s Slice]` pill | Cycle slice preset: `Smart brief` -> `Last 5 turns` -> `Last 15 turns` -> `Last 30 turns` -> `From Preview top` (skipped if Preview hidden or empty) -> `Full` |
| `d` | Click `[d Folder]` pill | Toggle target working folder: `Session folder` <-> `Current folder` (arbitrary `<PATH>` override via `--cwd <PATH>` is CLI-only; see `contracts/cli.md`) |
| `c` | Click `[c Copy]` pill | Copy secret-masked standalone Markdown export to clipboard via non-terminating `Picked::Copy` (modal stays open; clipboard I/O does not block the animation loop or exit the TUI; displays inline `confirmed`, `best_effort`, or `saved_file` status) |
| `e` | Click `[e Export]` pill | Write secret-masked standalone Markdown export to non-overwriting file path via non-terminating `Picked::Export` (modal stays open; export I/O does not block the animation loop or exit the TUI; displays saved path) |
| `Ctrl+L` | - | Cycle UI language live (unless `keys.resume` is rebound to `ctrl-l`) |
| `Esc` | Click outside modal | Close picker back to list (preserving filter and selection) |
| `Ctrl+C` | - | Quit |

Note: While inside the Relay Picker, lowercase/uppercase `n`, `s`, `d`, `c`, `e` are matched
case-insensitively (`N`/`S`/`D`/`C`/`E` trigger the same control when no conflicting `Ctrl` or
`Alt` modifier is pressed).

## Inline Steering-Note Input Sub-Mode (`n`)

Entered when pressing `n` (or clicking the `[n Note]` pill) inside the Relay Picker:
- Focus moves to a single-line text bar inside the modal (placeholder: localized hint).
- Printable characters append to the draft note up to `4,096` raw input chars so secret
  masking runs across the full input **before** cutting to `1,000` chars in `BRIEF.md`/export
  or `300` chars inline in the opening message. Typing beyond `4,096` chars is refused with a
  localized limit notice, and any paste that would push the draft past `4,096` chars is
  rejected atomically (leaving the existing draft buffer unchanged rather than pre-cutting a
  potential secret token).
- `Backspace` deletes the last grapheme/char.
- `Ctrl+W` deletes the previous whitespace-delimited word.
- `Ctrl+U` clears the draft note.
- `Enter` saves the draft note (trimmed; empty clears the note) and returns to Relay Picker
  control mode.
- `Esc` discards unsaved edits and returns to Relay Picker control mode (does **not** close
  the modal).
- `Ctrl+C` quits the program.

## Responsive Layout Rules

All terminal dimensions are partitioned exhaustively with zero gaps (evaluated in this exact
order):
- **Compact (`cols < 80 || rows < 24`)**: Checked FIRST (covers `92x20`, `79x30`, etc.). Renders
  numbered agent lines plus one truncated option/status line (`n s d c e`) above the help footer.
- **Modal (`cols >= 92 && rows >= 27`)**: Renders the centered card modal with 3 agent cards
  above a compact single-row control bar of pills (`[n Note: ...]`, `[s Slice: ...]`,
  `[d Folder: ...]`, `[c Copy]`, `[e Export]`), followed by the status/notice line and key hint
  footer.
- **Standard (all remaining `cols >= 80 && rows >= 24`)**: Explicitly covers `80..91 x 24..26`,
  `92x24`, `92x26`, `90x30`, etc. Renders a full-screen picker with a compact text summary line
  for active options and single-key hints below the cards.

CJK wide-character border clearing applied to the modal frame covers the control-bar rows as
well, preserving clean rounded corners across all 5 locales (`en`, `ko`, `ja`, `zh`, `es`).

## Status Feedback Inside the Modal

- After `c` (Copy): replaces the notice line temporarily with localized status distinguishing
  the three delivery outcomes:
  - `confirmed` (native OS clipboard): `Copied 14,820 chars to clipboard (2 secrets masked)`
  - `best_effort` (OSC 52 emitted to interactive terminal; terminal support governs clipboard
    acceptance): `Sent 14,820 chars via OSC 52 (terminal support required; 2 secrets masked)`
  - `saved_file` (automatic fallback file saved): `Clipboard unavailable; saved to <path>`
- After `e` (Export): `Saved handoff to <path> (28,410 chars, 2 secrets masked)`
- Active steering note, slice override, or current-folder override stays visibly reflected on
  its pill even after returning from note editing or switching language live via `Ctrl+L`.
- Post-`c` and post-`e` status-bar frames (including the longest localized status string across
  all 5 locales) stay within the `<= 5 ms` full `Picker::render` budget.

## Screen-Reader Mode (`--screen-reader`)

Line-by-line plain prompts without redraws or animation:
1. Optional prompt after choosing a session:
   `Options: Enter to pick agent, n to add note, s to change slice, d to toggle folder, c to copy, e to export, b to go back`
2. Displays the same cross-vendor secret-masking notice before final agent selection.
3. Supports immediate number input (`1..3`) right after opening the agent list when the user
   wants default instant relay.
4. Plain mode **never** emits OSC 52 escape sequences (zero-escape invariant matching
   `tests/plain.rs`). Without a native OS clipboard, `c` saves directly to `file_fallback` and
   prints the saved path as plain text.
