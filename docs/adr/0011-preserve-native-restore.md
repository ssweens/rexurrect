# Preserve Rex's carried-over sessions

This fork supersedes the automatic replacement decision in
[ADR-0008](0008-replace-sessions-rex-carried-over.md). Its explicit `restore --force`
behavior is unchanged.

Rex now resumes trusted programs, including Pi and Claude Code, in the original
blocks. Recreating a session would terminate those programs and replace the
session and block IDs. Auto-restore keeps the live session instead. It still
recreates sessions missing from Rex. It doesn't look for a blank app session
when it preserved an existing one.

Rex has no API to inject output into a live terminal. The zsh plugin replays the
snapshot into an interactive shell's own terminal at startup, matching the
original block ID and choosing the latest snapshot from before the server
started. It can queue a command at the prompt, but never executes it. A non-zsh
shell or a native program that starts without an interactive zsh prompt is not
a replay target. Native program resume doesn't depend on the plugin.

When Rexurrect has to create a missing Pi block, it uses the session ID from
Rex's chosen, trusted record. It constructs its own `pi --session <id>`
command; it doesn't reuse the report's executable, flags, or environment.
