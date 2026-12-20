# sessiontower for fish: Ctrl+X, then R opens the session list from the prompt; you come back to
# the same prompt when the agent or the list exits. Add to ~/.config/fish/config.fish.
function sessiontower_widget
    # The terminal itself, not the /dev/tty alias, when stdin already is one (macOS kqueue
    # cannot wait on the alias).
    if isatty stdin
        sessiontower --after-exit close
    else
        sessiontower --after-exit close </dev/tty
    end
    commandline -f repaint
end
bind \cxr sessiontower_widget
bind \cxR sessiontower_widget
