@echo off
setlocal
if not exist "%~dp0herdr.exe" (
    echo Place Start-Herdr.cmd and its bin folder next to the patched herdr.exe.
    exit /b 1
)
if not defined HERDR_CODEX_ORIGINAL (
    for %%I in (codex.cmd codex.exe) do if not defined HERDR_CODEX_ORIGINAL set "HERDR_CODEX_ORIGINAL=%%~$PATH:I"
)
if not defined HERDR_CODEX_ORIGINAL (
    echo Codex CLI was not found on PATH.
    exit /b 1
)
set "HERDR_CODEX_TITLE_BINDING=1"
"%~dp0herdr.exe" %*
exit /b %errorlevel%
