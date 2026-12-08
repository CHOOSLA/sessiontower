# Integration Contract

An integration is a snippet that, on a key press, runs `agent-relay` with the current working
directory in a fresh tab, pane or popup. Snippets never contain logic beyond that;
`agent-relay integrate <target>` prints the current version.

What stays open afterwards follows `launch.after_exit` (research R7):

- Tabs (WezTerm, kitty, Windows Terminal): default `shell` — after a resumed or relayed agent
  exits, the tab keeps an interactive shell in the session folder; closing the list without
  choosing closes the tab.
- Popups and floating panes (tmux, Zellij): the snippet passes `--after-exit close`, so the
  popup closes when the agent exits or the list is closed.
- Shell key widgets: the widget runs `agent-relay --after-exit close` in the current shell;
  when the agent exits, the user is back at that same prompt (no nested shell).

| Target | Mechanism | Default key |
|--------|-----------|-------------|
| WezTerm | `wezterm.action.SpawnCommandInNewTab { args = {'agent-relay'}, cwd = pane cwd }` | Leader+Shift+N |
| tmux ≥ 3.2 | `bind-key R display-popup -E -w 90% -h 90% -d '#{pane_current_path}' agent-relay --after-exit close` | prefix R |
| Zellij | keybind `Run "agent-relay" "--after-exit" "close" { floating true; close_on_exit true }` | Alt+R |
| kitty | `map ctrl+shift+r launch --type=tab --cwd=current agent-relay` | Ctrl+Shift+R |
| Windows Terminal | action `wt -w 0 nt -d . agent-relay` bound in settings.json | Ctrl+Shift+R |
| zsh / bash / fish / PowerShell | key widget that runs `agent-relay --after-exit close` in the current prompt | Ctrl+X R |

Contract checks (CI smoke test): each snippet parses in its host format where a linter exists,
and the command it runs is exactly `agent-relay` (plus cwd and, for popups and shell widgets,
`--after-exit close`), so upgrading the binary never requires editing user config.
