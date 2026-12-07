# sandbox

Locks the agent's commands to the project. With it on, Dusk Code offers the Sandbox
approval mode: commands run without asking, and each can write only in the chat's
project, its workspace and the temporary folders, never read duskcode's config folder,
where the keys are. Reading elsewhere and the network stay open. On macOS a team's
member in a worktree of its own may not write in your checkout or another task's
worktree, whatever the chat's mode.

1. Install sandbox from Plugins, Workshop, and switch it on.
2. Choose Sandbox under Settings, Safety, or for one chat in the access menu.

Dusk Code starts each confined command as
`./bin/sandbox --policy <json> -- sh -c <command>`; the program confines itself and then
runs the command in its place. macOS uses Seatbelt (`sandbox-exec`), Linux uses Landlock
(Linux 5.13 or later). It runs outside the plugin sandbox, since one sandbox cannot start
inside another, so switching it on is trusting it with every command. See "Confining
commands" in Dusk Code's docs/plugins.md.
