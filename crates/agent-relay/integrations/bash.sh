# agent-relay for bash 4+: Ctrl+X, then R opens the session list from the prompt; you come back
# to the same prompt when the agent or the list exits. Add to ~/.bashrc.
agent_relay_widget() {
  # The terminal itself, not the /dev/tty alias, when stdin already is one (macOS kqueue
  # cannot wait on the alias).
  if [ -t 0 ]; then
    agent-relay --after-exit close
  else
    agent-relay --after-exit close </dev/tty
  fi
}
bind -x '"\C-xr": agent_relay_widget'
bind -x '"\C-xR": agent_relay_widget'
