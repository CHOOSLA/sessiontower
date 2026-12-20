# agent-relay for fish: Ctrl+X, then R opens the session list from the prompt; you come back to
# the same prompt when the agent or the list exits. Add to ~/.config/fish/config.fish.
function agent_relay_widget
    # The terminal itself, not the /dev/tty alias, when stdin already is one (macOS kqueue
    # cannot wait on the alias).
    if isatty stdin
        agent-relay --after-exit close
    else
        agent-relay --after-exit close </dev/tty
    end
    commandline -f repaint
end
bind \cxr agent_relay_widget
bind \cxR agent_relay_widget
