# Key and Mouse Contract (TUI)

Default keys and mouse interactions of the full-screen interface. The six actions listed under
`[keys]` in config ([config.md](config.md)) can be rebound; movement keys, `Esc`, `Ctrl+C`,
unmodified navigation/editing keys (`↑`, `↓`, `←`, `→`, `Home`, `End`, `PgUp`, `PgDn`,
`Backspace`, `Delete`, `Insert`), and the picker's number keys are fixed. `shift-tab` and
`backtab` canonicalize to the same binding (`backtab`). A rebinding to a printable character
without `Ctrl` or `Alt`, to a fixed key, or to a key already bound by another `[keys]` action
is ignored with a `doctor` warning; the screen-reader mode does not use these keys (it reads
numbered answers, research R17).

## Precedence Rules

1. **Configured `[keys]` take precedence** over secondary built-in shortcuts (`Ctrl+R`,
   `Ctrl+L`, `Ctrl+A`, `Ctrl+N/P/J/K/W`, `Ctrl+/`, `Alt+←/→`) in both `List` and `Preview`
   focus. For example, rebinding `keys.relay = "ctrl-r"` opens the relay picker instead of
   toggling preview focus, and `keys.clear_filter = "ctrl-l"` clears the filter instead of
   cycling the interface language. Secondary footer hints and preview action hints reflect
   the active bindings (overridden secondary items are omitted from the footer).
2. In `List` focus, typed printable characters without `Ctrl` or `Alt` always go to the
   filter.
3. In `Preview` focus, `Esc` always returns to `List` focus instead of quitting, and
   unmodified navigation keys scroll the chat rather than moving the session list.
4. While the picker modal is open, `Ctrl+L` cycles the interface language live unless
   `keys.resume` is rebound to `ctrl-l`.

## Focus Modes

- **`List` (default)**: Keyboard typing edits the search filter; `↑`/`↓` move the selected
  session. The right-side preview stays visible and updates for the selected session,
  anchored to the newest message at the bottom.
- **`Preview` (scroll focus)**: Entered via `Ctrl+R`, `Alt+→`, or clicking inside the
  preview panel. Keyboard navigation scrolls through the bounded Stage 2 conversation window
  (`sessiontower_core::window::read_window`: up to 300 turns, 192 KiB) line by line and page
  by page (research R18).

## List Focus

| Key | Action | Requirement |
|-----|--------|-------------|
| `↑` / `↓`, `Ctrl+P` / `Ctrl+N`, `Ctrl+K` / `Ctrl+J` | Move selection up / down | FR-002 |
| `PgUp` / `PgDn`, `Home` / `End` | Move by page / to first or last | FR-002 |
| printable characters, `Backspace` | Edit the filter (`dir:<text>` and `agent:<prefix>` supported, case-insensitive) | FR-003, FR-017 |
| `Ctrl+W` | Delete previous whitespace-delimited word from the filter | FR-003 |
| `Ctrl+U` (`keys.clear_filter`) | Clear the filter | FR-003 |
| `Ctrl+A` | Cycle the agent filter tabs (`All` -> each enabled agent -> `All`) | FR-017 |
| `Ctrl+D` (`keys.folder_toggle`) | Toggle all folders <-> current folder only | FR-017 |
| `Ctrl+T` (`keys.preview_toggle`), `Ctrl+/` | Show / hide the preview pane | Story 2, FR-004 |
| `Ctrl+R`, `Alt+→` | Enter `Preview` scroll focus (when preview is shown) | FR-004 |
| `Alt+↑` / `Alt+↓` | Scroll chat preview up / down by 3 lines, keeping list selection | FR-004 |
| `Alt+PgUp` / `Alt+PgDn` | Scroll chat preview up / down by one viewport page | FR-004 |
| `Alt+Home` / `Alt+End` | Jump chat preview to oldest / newest line | FR-004 |
| `Ctrl+L` | Cycle interface language across shipped locales for this run | FR-019 |
| `Enter` (`keys.resume`) | Resume the selected session in its agent and folder | FR-005 |
| `Tab` (`keys.relay`) | Open the picker to relay the selected session | FR-007 |
| `Ctrl+O` (`keys.new_session`) | Open the picker to start a new session in the current folder | FR-006 |
| `Esc`, `Ctrl+C` | Quit (`Esc` is ignored during the first 400 ms after launch) | Edge Cases |

## Preview Focus

| Key | Action | Requirement |
|-----|--------|-------------|
| `↑` / `k` / `Ctrl+P`, `↓` / `j` / `Ctrl+N` | Scroll chat up / down by 1 line | FR-004 |
| `Alt+↑` / `Alt+↓` | Scroll chat up / down by 3 lines | FR-004 |
| `PgUp` / `Ctrl+B` / `Alt+PgUp` | Scroll chat up by one viewport page | FR-004 |
| `PgDn` / `Space` / `Ctrl+F` / `Alt+PgDn` | Scroll chat down by one viewport page | FR-004 |
| `Home` / `g` / `Alt+Home` | Jump to oldest loaded turn | FR-004 |
| `End` / `G` / `Alt+End` | Jump to newest line (bottom anchor) | FR-004 |
| `Esc`, `←`, `q`, `/`, `Ctrl+R`, `Alt+←`, `Alt+→` | Return to `List` focus | FR-004 |
| `Ctrl+T` (`keys.preview_toggle`), `Ctrl+/` | Hide preview pane and return to `List` focus | FR-004 |
| `Ctrl+A` | Cycle the agent filter tabs | FR-017 |
| `Ctrl+D` (`keys.folder_toggle`) | Toggle all folders <-> current folder only | FR-017 |
| `Ctrl+U` (`keys.clear_filter`) | Clear the filter | FR-003 |
| `Ctrl+L` | Cycle interface language for this run | FR-019 |
| `Enter` (`keys.resume`) | Resume the selected session | FR-005 |
| `Tab` (`keys.relay`) | Open the relay picker | FR-007 |
| `Ctrl+O` (`keys.new_session`) | Open the new-session picker | FR-006 |
| `Ctrl+C` | Quit | Edge Cases |

## Mouse Contract

- **Lifecycle**: `EnableMouseCapture` runs **after** the OSC 11 background query completes so
  mouse motion bytes and Windows VT input toggling do not interfere with theme detection. On
  exit, `DisableMouseCapture` runs **before** `disable_raw_mode()` so the original console
  mode is restored cleanly on Windows.
- **Idle RSS protection (SC-005)**: Passive events (`Moved`, `Drag`, `Up`, other buttons)
  return immediately without resetting the 5-second idle timer used to sample `rss_idle_mb`.
- **Hover wheel scrolling (focus-independent)**:
  - Rolling the mouse wheel over the right-side **preview panel** scrolls the chat up / down
    by 3 lines **without** clicking or switching focus away from the search box. On upward
    scroll before the full conversation is loaded, Stage 2 loading starts asynchronously and
    queued scroll offset is preserved during intermediate draws.
  - Rolling the mouse wheel over the **session list** moves the selection up / down by 1 row.
  - While the **picker modal** is open, wheel up / down cycles the highlighted card.
- **Left clicks**:
  - **Language badge** (`EN` / `한글` in the search box): cycles interface language live.
  - **Scope pill** (`All folders` / `Folder: ...`): toggles all folders <-> current folder.
  - **Agent filter tab**: activates that agent; clicking the already-active agent tab resets
    the filter to `All`.
  - **Session row**: selects that row and returns focus to `List` (never launches an agent
    accidentally on single click).
  - **Search box or list panel border**: returns focus to `List` so typing resumes at once.
  - **Preview panel**: enters `Preview` focus and triggers Stage 2 full-conversation load.
  - **Picker card**: chooses an enabled card immediately; clicking a disabled card highlights
    it without closing. Clicking outside the modal closes the picker back to the list.

## Picker (relay or new session)

| Key | Action |
|-----|--------|
| `1` ... `9` | Choose the card with that number immediately (numbers are printed on the cards) |
| `←` / `→`, `Shift+Tab` / `Tab`, `↑` / `↓` | Move between cards |
| `Enter` (`keys.resume`) | Choose the highlighted enabled card |
| `Ctrl+L` | Cycle interface language live (unless rebound to `keys.resume`) |
| `Esc` | Back to the list with the same filter and selection |
| `Ctrl+C` | Quit |

Card order (relay picker): the supported agents other than the source agent first, in the
built-in order Claude Code, Codex, Antigravity, then the source agent ("new session of the
same agent"). New-session picker (`Ctrl+O`): the same built-in order, with no source agent.
The first enabled card is highlighted on open. Agents that are not installed are shown as
disabled cards with the reason and cannot be chosen. The card picker needs at least 80
columns x 24 rows; below that a compact one-line-per-agent text picker with the same numbers
is shown. Above 92 columns x 27 rows it renders as a centred rounded modal dialog over the
dimmed list and preview.

## Keystroke budget (SC-003)

From a selected session, relay to any installed agent = `Tab` + its number = 2 keys; relay to
the highlighted first card = `Tab` + `Enter` = 2 keys. Prompts that the target agent itself
shows after it starts are outside the tool and not counted.
