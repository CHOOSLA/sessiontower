# sessiontower for bash 4+: Ctrl+X, then R opens the session list from the prompt; you come back
# to the same prompt when the agent or the list exits. Add to ~/.bashrc.
sessiontower_widget() {
  # The terminal itself, not the /dev/tty alias, when stdin already is one (macOS kqueue
  # cannot wait on the alias).
  if [ -t 0 ]; then
    sessiontower --after-exit close
  else
    sessiontower --after-exit close </dev/tty
  fi
}
bind -x '"\C-xr": sessiontower_widget'
bind -x '"\C-xR": sessiontower_widget'
