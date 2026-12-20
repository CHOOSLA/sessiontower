# Integration Contract

An integration is a snippet that, on a key press, runs `sessiontower` with the current working
directory in a fresh tab, pane or popup. Snippets never contain logic beyond that;
`sessiontower integrate <target>` prints the current version. Snippets for terminals that
are started from a desktop GUI (WezTerm, kitty, Windows Terminal) call the binary by the
absolute path `integrate` finds at the time it runs, because such terminals may not see the
shell's PATH (e.g. Homebrew's folder on macOS); the others call `sessiontower`.

What stays open afterwards follows `launch.after_exit` (research R7):

- Tabs (WezTerm, kitty, Windows Terminal): default `shell` — after a resumed or relayed agent
  exits, the tab keeps an interactive shell in the session folder; closing the list without
  choosing closes the tab.
- Popups and floating panes (tmux, Zellij): the snippet passes `--after-exit close`, so the
  popup closes when the agent exits or the list is closed.
- Shell key widgets: the widget runs `sessiontower --after-exit close` in the current shell;
  when the agent exits, the user is back at that same prompt (no nested shell).

`<abs path>` is the binary's absolute path, filled in by `integrate` when it prints the snippet.

| Target | Mechanism | Default key |
|--------|-----------|-------------|
| WezTerm | `wezterm.action.SpawnCommandInNewTab { args = {'<abs path>'}, cwd = pane cwd }` | Leader+Shift+N |
| tmux ≥ 3.2 | `bind-key R display-popup -E -w 90% -h 90% -d '#{pane_current_path}' sessiontower --after-exit close` | prefix R |
| Zellij | keybind `Run "sessiontower" "--after-exit" "close" { floating true; close_on_exit true }` | Alt+R |
| kitty | `map ctrl+shift+r launch --type=tab --cwd=current <abs path>` | Ctrl+Shift+R |
| Windows Terminal | `newTab` action with `commandline` `<abs path>`, merged into settings.json `actions` | Ctrl+Shift+R |
| zsh / bash / fish / PowerShell | key widget that runs `sessiontower --after-exit close` in the current prompt | Ctrl+X R |

Windows Terminal cannot pass the current shell folder to a key action: `wt -d .` inside an
action means Terminal's own folder, not the shell's. The tab opens in the profile's starting
folder, where the list shows every session; `dir:` or the folder filter narrows it. The other
targets open in the current folder.

Contract checks (CI smoke test): each snippet parses in its host format where a linter exists,
and the command it runs is exactly `sessiontower` or its absolute path (plus cwd and, for popups
and shell widgets, `--after-exit close`), so upgrading the binary in place never requires
editing user config.
