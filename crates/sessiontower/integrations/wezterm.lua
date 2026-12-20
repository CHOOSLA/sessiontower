-- sessiontower for WezTerm: Leader, then Shift+N opens the session list in a new tab.
-- Paste below `local config = wezterm.config_builder()` in wezterm.lua (needs `config.leader`).
-- The new tab starts in the current pane's folder. WezTerm started from the desktop may not
-- see your shell's PATH, so the binary is called by its full path.
config.keys = config.keys or {}
table.insert(config.keys, {
  key = 'N',
  mods = 'LEADER|SHIFT',
  action = wezterm.action.SpawnCommandInNewTab { args = { {{SESSIONTOWER}} } },
})
