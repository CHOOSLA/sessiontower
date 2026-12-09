# Key Contract (TUI)

Default keys of the full-screen interface. The six actions listed under `[keys]` in config
([config.md](config.md)) can be rebound; movement keys, Esc, Ctrl+C and the picker's number
keys are fixed. A rebinding to a printable character without Ctrl or Alt is ignored with a
`doctor` warning, because typed characters belong to the filter; the screen-reader mode does not use these keys (it reads
numbered answers, research R17). Typed printable characters always go to the filter.

## List

| Key | Action | Requirement |
|-----|--------|-------------|
| ↑ / ↓ | Move selection | FR-002 |
| PgUp / PgDn, Home / End | Move by page / to first or last | FR-002 |
| printable characters, Backspace | Edit the filter (`dir:<text>` supported) | FR-003, FR-017 |
| Ctrl+U | Clear the filter | FR-003 |
| Enter | Resume the selected session in its agent and folder | FR-005 |
| Tab | Open the picker to relay the selected session | FR-007 |
| Ctrl+O | Open the picker to start a new session in the current folder | FR-006 |
| Ctrl+D | Toggle all folders ↔ current folder only | FR-017 |
| Ctrl+T | Show / hide the preview pane | Story 2 |
| Alt+↑ / Alt+↓ | Move to older or newer turns in the preview, keeping the list selection | Story 2 |
| Esc, Ctrl+C | Quit (Esc is ignored during the first 400 ms after launch) | Edge Cases |

## Picker (relay or new session)

| Key | Action |
|-----|--------|
| 1 … 9 | Choose the card with that number immediately (numbers are printed on the cards) |
| ← / →, Shift+Tab / Tab | Move between cards |
| Enter | Choose the highlighted card |
| Esc | Back to the list with the same filter and selection |

Card order (relay picker): the supported agents other than the source agent first, in the
built-in order Claude Code, Codex, Antigravity, then the source agent ("new session of the
same agent"). New-session picker (Ctrl+O): the same built-in order, with no source agent. The
first enabled card is highlighted on open. Agents that are not installed are shown as disabled
cards with the reason and cannot be chosen. The card picker needs at least 80 columns × 24
rows; below that a compact one-line-per-agent text picker with the same numbers is shown.

## Keystroke budget (SC-003)

From a selected session, relay to any installed agent = Tab + its number = 2 keys; relay to
the highlighted first card = Tab + Enter = 2 keys. Prompts that the target agent itself shows
after it starts are outside the tool and not counted.
