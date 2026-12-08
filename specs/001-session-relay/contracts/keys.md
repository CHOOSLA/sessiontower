# Key Contract (TUI)

Default keys of the full-screen interface. Every binding can be changed under `[keys]` in
config ([config.md](config.md)); the screen-reader mode does not use these keys (it reads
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
| Esc, Ctrl+C | Quit (Esc is ignored during the first 400 ms after launch) | Edge Cases |

## Picker (relay or new session)

| Key | Action |
|-----|--------|
| 1 … 9 | Choose the card with that number immediately (numbers are printed on the cards) |
| ← / →, Shift+Tab / Tab | Move between cards |
| Enter | Choose the highlighted card |
| Esc | Back to the list with the same filter and selection |

Card order: installed agents other than the source agent first, in configured order, then the
source agent ("new session of the same agent"). The first card is highlighted on open.
Disabled cards (agent not installed) are shown with the reason and cannot be chosen.

## Keystroke budget (SC-003)

From a selected session, relay to any installed agent = Tab + its number = 2 keys; relay to
the highlighted first card = Tab + Enter = 2 keys. Prompts that the target agent itself shows
after it starts are outside the tool and not counted.
