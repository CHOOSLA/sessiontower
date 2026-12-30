-- sessiontower for WezTerm: Cmd+Shift+N (macOS) or Alt+Shift+N (Windows/Linux) opens the
-- session list in a new tab in the current pane's local folder (falling back to the default
-- local domain when the pane is on a remote SSH domain). Uses phys:N so CJK/Hangul IMEs do not
-- swallow the key. Paste below `local config = wezterm.config_builder()` in wezterm.lua.
-- WezTerm started from the desktop may not see your shell's PATH, so the binary is called by
-- its full path.
do
  local is_darwin = wezterm.target_triple:find('darwin') ~= nil
  local is_windows = wezterm.target_triple:find('windows') ~= nil
  config.keys = config.keys or {}
  table.insert(config.keys, {
    key = 'phys:N',
    mods = is_darwin and 'SUPER|SHIFT' or 'ALT|SHIFT',
    action = wezterm.action_callback(function(window, pane)
      local spawn = { args = { {{SESSIONTOWER}} } }
      local domain = pane and pane.get_domain_name and pane:get_domain_name() or nil
      if domain and domain ~= 'local' and domain:find('^SSH') then
        spawn.domain = 'DefaultDomain'
      else
        local url = pane and pane.get_current_working_dir and pane:get_current_working_dir() or nil
        local path = url and url.file_path or nil
        if path and path ~= '' then
          if is_windows and path:match('^/[A-Za-z]:') then
            path = path:sub(2)
          end
          spawn.cwd = path
        end
      end
      window:perform_action(wezterm.action.SpawnCommandInNewTab(spawn), pane)
    end),
  })
end
