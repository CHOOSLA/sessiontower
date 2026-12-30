# sessiontower for PowerShell 7 (PSReadLine): Alt+Shift+N opens the session list from the prompt;
# you come back to the same prompt when the agent or the list exits. Add to $PROFILE.
# Uses 'Alt+N' (Alt+Shift+N in PSReadLine) so Windows mode's Ctrl+X (Cut) stays intact.
# Start-Process -NoNewWindow attaches directly to the console/TTY (PSReadLine redirects pipeline
# output inside a ScriptBlock, which would fail sessiontower's interactive-terminal check).
Set-PSReadLineKeyHandler -Chord 'Alt+N' -BriefDescription 'sessiontower' -ScriptBlock {
    $wd = if ($PWD.Provider.Name -eq 'FileSystem') { $PWD.ProviderPath } else { $HOME }
    Start-Process -NoNewWindow -Wait -WorkingDirectory $wd -FilePath 'sessiontower' -ArgumentList '--after-exit', 'close'
    [Microsoft.PowerShell.PSConsoleReadLine]::InvokePrompt()
}
