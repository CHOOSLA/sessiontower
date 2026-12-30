# sessiontower for Nushell: Alt+Shift+N (or Ctrl+O on macOS) opens the session list from the
# prompt; you come back to the same prompt when the agent or the list exits. Add to ~/.config/nushell/config.nu.
$env.config.keybindings ++= [
    {
        name: sessiontower_alt_shift_n
        modifier: alt_shift
        keycode: char_n
        mode: [emacs vi_normal vi_insert]
        event: {
            send: executehostcommand
            cmd: "sessiontower --after-exit close"
        }
    }
    {
        name: sessiontower_ctrl_o
        modifier: control
        keycode: char_o
        mode: [emacs vi_normal vi_insert]
        event: {
            send: executehostcommand
            cmd: "sessiontower --after-exit close"
        }
    }
]
