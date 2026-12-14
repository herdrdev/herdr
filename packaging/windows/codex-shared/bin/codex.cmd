@echo off
if not defined HERDR_CODEX_ORIGINAL exit /b 1
"%HERDR_CODEX_ORIGINAL%" -c "tui.terminal_title=['app-name','thread-id']" %*
