# sessiontower for bash 4+: Alt+Shift+N (or Ctrl+X, then R on macOS) opens the session list from
# the prompt; you come back to the same prompt when the agent or the list exits. Add to ~/.bashrc.
sessiontower_widget() {
  # The terminal itself, not the /dev/tty alias, when stdin already is one (macOS kqueue
  # cannot wait on the alias).
  if [ -t 0 ]; then
    sessiontower --after-exit close
  else
    sessiontower --after-exit close </dev/tty
  fi
}
bind -m emacs -x '"\eN": sessiontower_widget'
bind -m vi-insert -x '"\eN": sessiontower_widget'
bind -m emacs -x '"\C-xr": sessiontower_widget'
bind -m emacs -x '"\C-xR": sessiontower_widget'
bind -m vi-insert -x '"\C-xr": sessiontower_widget'
bind -m vi-insert -x '"\C-xR": sessiontower_widget'
