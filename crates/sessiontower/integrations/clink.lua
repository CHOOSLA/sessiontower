-- sessiontower for Clink (cmd.exe): Alt+Shift+N (or Ctrl+X, then R) opens the session list from
-- the prompt; you come back to the same prompt when the agent or the list exits. Place in your
-- Clink scripts directory (run `clink info` to locate it).
function sessiontower_widget(rl_buffer)
    os.execute("sessiontower --after-exit close")
    if rl_buffer and rl_buffer.refreshline then
        rl_buffer:refreshline()
    end
end

rl.setbinding([[\eN]], [["luafunc:sessiontower_widget"]])
rl.setbinding([[\C-xr]], [["luafunc:sessiontower_widget"]])
rl.setbinding([[\C-xR]], [["luafunc:sessiontower_widget"]])
