# Integration Contract

An integration is a snippet that, on a key press, runs `sessiontower` with the current working
directory in a fresh tab, window, pane, popup or shell prompt. Snippets never contain logic
beyond that (plus safe local cwd lookup and terminal chord bridging where the host requires it);
`sessiontower integrate <target>` prints the current version. Snippets for terminals started
from a desktop GUI (WezTerm, Ghostty IPC example, kitty, Alacritty, Windows Terminal) call the
binary by the absolute path `integrate` finds at the time it runs, because such terminals may
not see the shell's PATH (e.g. Homebrew's folder on macOS); the others call `sessiontower`.

All targets default to conflict-free **`Alt+Shift+N` (Windows/Linux) / `Cmd+Shift+N` (macOS)**
so built-in terminal and shell bindings stay intact (kitty resize, foot scrollback search,
WezTerm reload, PowerShell `Ctrl+X` Cut). Shell widgets also bind a macOS-safe fallback
(`Ctrl+X, R` or `Ctrl+O`) for terminals without `Option as Alt`.

What stays open afterwards follows `launch.after_exit` (research R7):

- Tabs and new windows (WezTerm, kitty, Alacritty, Windows Terminal): default `shell` — after a
  resumed or relayed agent exits, the tab keeps an interactive shell in the session folder;
  closing the list without choosing closes the tab.
- Terminal bridge triggers (Ghostty, Rio, foot): send `Alt+Shift+N` (`\x1bN`) to the active
  shell widget, so the session list opens inside the existing prompt without losing shell
  context. For launching a new Ghostty tab/window directly while an agent is running, the
  Ghostty snippet also documents Linux `ghostty +new-window -e <abs path>` (D-Bus IPC) and
  macOS Ghostty 1.3+ AppleScript (`new surface configuration` with `working directory`).
- Popups and floating panes (tmux, Zellij): the snippet passes `--after-exit close`, so the
  popup closes when the agent exits or the list is closed.
- Shell key widgets (zsh, bash, fish, PowerShell, Nushell, Elvish, xonsh, Clink): the widget
  runs `sessiontower --after-exit close` in the current shell; when the agent exits, the user
  is back at that same prompt (no nested shell).

`<abs path>` is the binary's absolute path, filled in by `integrate` when it prints the snippet.

| Target (alias) | Mechanism | Default key |
|----------------|-----------|-------------|
| `wezterm` | `wezterm.action_callback` with `phys:N`, local `cwd` extraction (`DefaultDomain` fallback on remote SSH domains) and `SpawnCommandInNewTab { args = { '<abs path>' } }` | Alt+Shift+N (Windows/Linux) / Cmd+Shift+N (macOS) |
| `ghostty` | `keybind` sending `\x1bN` to active shell widget; comments include Linux `ghostty +new-window -e <abs path>` and macOS Ghostty 1.3+ AppleScript for direct new tabs | Alt+Shift+N / Cmd+Shift+N |
| `kitty` | `map alt+shift+n` and `map super+shift+n` running `launch --type=tab --cwd=current <abs path>` | Alt+Shift+N (Linux) / Cmd+Shift+N (macOS) |
| `alacritty` | `[[keyboard.bindings]]` (`Alt\|Shift` and `Super\|Shift`) running `command = { program = "alacritty", args = ["-e", "<abs path>"] }` | Alt+Shift+N / Cmd+Shift+N |
| `rio` | `[bindings]` `keys` entries (`alt \| shift` and `super \| shift`) with `esc = "\u001bN"` | Alt+Shift+N / Cmd+Shift+N |
| `foot` | `[text-bindings]` `\x1bN = Mod1+Shift+n` | Alt+Shift+N |
| `wt` (`windows-terminal`) | Modern `actions` entry (`id: "User.sessiontower"`, `newTab`, `commandline: <abs path>`) paired with `keybindings` entry | Alt+Shift+N |
| `tmux` ≥ 3.2 | `bind-key -n M-N` and `bind-key R` running `display-popup -E -w 90% -h 90% -d '#{pane_current_path}' sessiontower --after-exit close` | Alt+Shift+N or prefix R |
| `zellij` | keybind `Run "sessiontower" "--after-exit" "close" { floating true; close_on_exit true }` | Alt+Shift+N |
| `zsh` | zle widget bound in `emacs` and `viins` keymaps (`^[N`, `^Xr`, `^XR`) running `sessiontower --after-exit close` | Alt+Shift+N or Ctrl+X R |
| `bash` 4+ | `bind -x` widget bound in `emacs` and `vi-insert` keymaps (`\eN`, `\C-xr`, `\C-xR`) running `sessiontower --after-exit close` | Alt+Shift+N or Ctrl+X R |
| `fish` 3.x / 4.x | function bound in `default` and `insert` modes (`alt-shift-n` / `\eN` plus `ctrl-x,r` / `\cxr`) | Alt+Shift+N or Ctrl+X R |
| `pwsh` (`powershell`) | PSReadLine `Set-PSReadLineKeyHandler -Chord 'Alt+N'` invoking `Start-Process -NoNewWindow -Wait` with `--after-exit close` (preserves `Ctrl+X` Cut) | Alt+Shift+N |
| `nushell` (`nu`) | `$env.config.keybindings ++=` (`alt_shift` + `char_n` and `control` + `char_o`) with `executehostcommand` across `emacs`, `vi_normal`, `vi_insert` | Alt+Shift+N or Ctrl+O |
| `elvish` | `edit:insert:binding[Alt-N]` and `edit:insert:binding[Ctrl-O]` running `sessiontower --after-exit close` and redrawing | Alt+Shift+N or Ctrl+O |
| `xonsh` | `@events.on_ptk_create` using `run_in_terminal` + `subprocess.run` for `("escape", "N")`, `("c-x", "r")`, `("c-x", "R")` | Alt+Shift+N or Ctrl+X R |
| `clink` (`cmd`) | `rl.setbinding` for `\eN`, `\C-xr`, `\C-xR` calling `luafunc:sessiontower_widget` with `refreshline` | Alt+Shift+N or Ctrl+X R |

Windows Terminal cannot pass the current shell folder to a key action: `wt -d .` inside an
action means Terminal's own folder, not the shell's. The tab opens in the profile's starting
folder, where the list shows every session; `dir:` or the folder filter narrows it. Ghostty,
Rio and foot emit `\x1bN` (`Alt+Shift+N`) so the active shell widget inherits the exact prompt
folder. Alacritty launches a new window without binding to the old shell's folder.

Contract checks (CI smoke test): each snippet parses in its host format (Lua, WezTerm
`show-keys` verifying `phys:n` and intact `ReloadConfiguration`, Ghostty `+validate-config`,
`shlex`, TOML, JSON, `tmux list-keys` for both `root M-N` and `prefix R`, Zellij
`setup --check`, shell `-n`, PowerShell AST plus `PSReadLine` verification that `Alt+N` binds
across all three modes while Windows mode's `Ctrl+x` Cut remains intact, Nushell, Elvish,
Python AST + mock harness, Clink Lua mock harness) where installed, quotes paths containing
spaces safely, and executes exactly `sessiontower` or its absolute path. Live PTY tests feed
the exact `\x1bN` bridge bytes decoded from Ghostty, Rio and foot into `pwsh` (Windows ConPTY)
and `bash`/`zsh`/`fish` (Unix PTY, plus `Ctrl+X, r`) and assert the TUI renders and returns
cleanly to the prompt.
