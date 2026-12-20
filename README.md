# sessiontower

One terminal list of your AI coding-agent sessions: Claude Code, Codex and Antigravity. Type to
filter, press Enter to resume a session in its own agent and folder, or press Tab to hand it to
another agent with the conversation attached.

sessiontower is a single binary. It needs none of Python, Node, fzf, tmux or a particular
terminal. It reads the agents' session files and never changes them.

## Install

| OS | Command |
|----|---------|
| macOS, Linux | `curl --proto '=https' --tlsv1.2 -LsSf https://github.com/CHOOSLA/sessiontower/releases/latest/download/sessiontower-installer.sh \| sh` |
| Windows | `powershell -ExecutionPolicy Bypass -c "irm https://github.com/CHOOSLA/sessiontower/releases/latest/download/sessiontower-installer.ps1 \| iex"` |
| Homebrew | `brew install CHOOSLA/tap/sessiontower` |
| Scoop | `scoop bucket add choosla https://github.com/CHOOSLA/scoop-bucket` then `scoop install sessiontower` |
| winget | `winget install CHOOSLA.sessiontower` |
| Cargo | `cargo install --locked --git https://github.com/CHOOSLA/sessiontower sessiontower` |

Release archives for Windows x86_64, macOS (Apple silicon and Intel) and Linux x86_64 and
aarch64 (static musl) are on the [releases page](https://github.com/CHOOSLA/sessiontower/releases),
each with a `.sha256` checksum.

Run `sessiontower doctor` afterwards. It shows which agents it found, where their sessions are
and how many it could read.

## Use

```sh
sessiontower                    # the list
sessiontower list --json        # sessions newest first, for scripts and other agents
sessiontower search login bug   # same matching as the list filter
sessiontower show claude:1f3a   # preview; --transcript for the whole conversation
sessiontower resume claude:1f3a
sessiontower relay claude:1f3a --to codex
```

In the list, Enter resumes, Tab opens the agent picker to relay, Ctrl+O starts a new session in
the current folder, Ctrl+D switches between all folders and this folder, and `dir:<text>` in the
filter matches folders. All keys are in [keys.md](specs/001-session-relay/contracts/keys.md).

## Key bindings

`sessiontower integrate <target>` prints a snippet that opens the list on a key press in the
current folder. Paste it into the file named below.

| Target | Where the snippet goes | Key |
|--------|------------------------|-----|
| `wezterm` | `wezterm.lua`, after `config` is created | Leader, then Shift+N |
| `tmux` | `~/.tmux.conf` (tmux 3.2 or later) | prefix, then R |
| `zellij` | `~/.config/zellij/config.kdl` | Alt+R |
| `kitty` | `~/.config/kitty/kitty.conf` | Ctrl+Shift+R |
| `wt` | Windows Terminal `settings.json`, merged into `actions` | Ctrl+Shift+R |
| `zsh` | `~/.zshrc` | Ctrl+X, then R |
| `bash` | `~/.bashrc` | Ctrl+X, then R |
| `fish` | `~/.config/fish/config.fish` | Ctrl+X, then R |
| `pwsh` | `$PROFILE` | Ctrl+X, then R |

For example, `sessiontower integrate zsh >> ~/.zshrc`.

Terminals you start from the desktop (WezTerm, kitty, Windows Terminal) often do not see the
PATH your shell sets, such as Homebrew's folder on macOS. Their snippets therefore call
sessiontower by the absolute path it had when you ran `integrate`. If you move the binary, run
`integrate` again. The other snippets call `sessiontower`, which must be on your shell's PATH.

Popups (tmux, Zellij) and shell widgets close when the agent exits. Tabs keep a shell open in the
session folder afterwards; set `launch.after_exit = "close"` to close them instead. Windows
Terminal opens the tab in the profile's starting folder, because a key action cannot see the
shell's current folder.

## Relaying a session

When you relay a session, the target agent starts with a short opening message. That message
tells it to run `sessiontower show <ref> --transcript` and read the conversation from there. The
printed transcript masks common secret formats, such as API keys, access tokens, private keys
and `password=` assignments, as `[secret masked]`. Masking is a best effort that reduces
accidental exposure. A secret in a format it does not recognise is passed on unchanged, so look
at a conversation before you relay it if it held credentials. You can add your own patterns
with `relay.extra_secret_patterns`. The agents' own files are never changed.

## Agent skill

`sessiontower skill install` adds an optional `sessiontower` skill to Claude Code, Codex and
Antigravity, so you can ask an agent for "the Codex session about login" and it finds and reads
it through the same commands. Relaying works without it. The command writes only into a folder
that does not exist yet, or updates one it wrote itself that you have not changed; anything
else is left alone and reported. `--dry-run` shows the folders first, and `--agent codex` limits
it to one agent. `doctor` warns when an installed skill is older than the binary.

## Language and accessibility

The interface and the relay opening message follow your OS language. English and Korean are
included. Choose one with `--lang ko` for a single run, or with `ui.language` in the config.

`--screen-reader`, or `ui.screen_reader = true`, replaces the full-screen list with numbered lines
and plain prompts. It uses no cursor movement and no alternate screen, so screen readers read it
line by line. `ui.reduce_motion = true` keeps the card art still.

The colour theme follows the terminal's background when the terminal reports it. Set
`ui.theme = "dark"` or `"light"` if it does not. Every colour is checked for a 4.5:1 contrast
ratio against the background. If a colour falls short, the default text colour is used, and
`doctor` warns about colours you set yourself. `NO_COLOR` turns all colours off.

## Configuration

Everything works without a config file. To change something, create `config.toml` in
`~/.config/sessiontower/` (macOS also accepts `~/Library/Application Support/sessiontower/`,
Windows uses `%APPDATA%\sessiontower\`), or point `SESSIONTOWER_CONFIG` at a file. Every key is
listed in [config.md](specs/001-session-relay/contracts/config.md).

## License

MIT or Apache-2.0, at your option.
