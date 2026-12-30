# sessiontower for fish: Alt+Shift+N (or Ctrl+X, then R on macOS) opens the session list from the
# prompt; you come back to the same prompt when the agent or the list exits. Add to ~/.config/fish/config.fish.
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
set -l _st_major (string split '.' -- $version)[1]
if test "$_st_major" -ge 4
    bind -M default alt-shift-n sessiontower_widget
    bind -M insert alt-shift-n sessiontower_widget
    bind -M default ctrl-x,r sessiontower_widget
    bind -M default ctrl-x,shift-r sessiontower_widget
    bind -M insert ctrl-x,r sessiontower_widget
    bind -M insert ctrl-x,shift-r sessiontower_widget
else
    bind -M default \eN sessiontower_widget
    bind -M insert \eN sessiontower_widget
    bind -M default \cxr sessiontower_widget
    bind -M default \cxR sessiontower_widget
    bind -M insert \cxr sessiontower_widget
    bind -M insert \cxR sessiontower_widget
end
