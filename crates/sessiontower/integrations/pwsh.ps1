# sessiontower for PowerShell 7 (PSReadLine): Ctrl+X, then R opens the session list from the
# prompt; you come back to the same prompt when the agent or the list exits. Add to $PROFILE.
Set-PSReadLineKeyHandler -Chord 'Ctrl+x,r' -BriefDescription 'sessiontower' -ScriptBlock {
    sessiontower --after-exit close
    [Microsoft.PowerShell.PSConsoleReadLine]::InvokePrompt()
}
