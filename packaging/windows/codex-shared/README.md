# Shared Codex sessions on Windows

This optional launcher is for a local Codex CLI and a local Herdr server. It addresses the pane attribution issue tracked in [herdrdev/herdr#4649](https://github.com/herdrdev/herdr/issues/4649). The daemon can run hooks with another client's pane environment.

## Use

Build this branch with the project's Windows toolchain and `cargo build --release --locked`. Place `Start-Herdr.cmd` and the entire `bin` directory beside that build's `herdr.exe` and packaged ConPTY runtime.

Start `Start-Herdr.cmd` when the desired Herdr server next starts. Attaching to a running server uses its existing settings. To try a separate layout, launch `Start-Herdr.cmd --session shared-test`. Use `codex` normally in those panes. For a missing or incorrect old binding, resume a known conversation with `codex resume <full-thread-id>` once.

After the first message is saved, check `herdr pane list`. Compare each pane's `agent_session.value` with the full ID shown by Codex. To return to standard behavior, use the ordinary launcher the next time the server starts.

## How it works

The launcher sets `HERDR_CODEX_TITLE_BINDING=1` for this process tree. Its pane-local command adds `-c "tui.terminal_title=['app-name','thread-id']"` for new and restored Codex clients. PowerShell aliases, custom functions and absolute paths can bypass this command. In that case, select only **App name** and **Thread ID** in Codex's terminal title settings.

In this mode Herdr ignores shared Codex hook identities and follows each foreground client's terminal title. Codex 0.177.4 truncates the ID in the title. Herdr resolves it against filenames in the server's `CODEX_HOME/sessions` (by default `~/.codex/sessions`). It reads directory entries only and rechecks the pane after the asynchronous lookup. The command uses the full matched UUID for restore.

Use the same local Codex home for the server and its panes. Missing files, ambiguous prefixes and active title overrides leave the last confirmed binding in place. A new thread may have no file until the first message is saved. Allow a few seconds for detection and snapshot persistence. The title is a display signal, so a program that can write to that PTY could imitate it.

## Regression checks

Run `cargo test --locked --bin herdr codex_titles`. In a separate test session, resume two distinct threads from the same folder, start a new thread in the first pane, and send a message. Verify the second ID stays put. Restart only the test session and compare both restored IDs with the last saved snapshot.
