---
name: hl2-prompt
description: Sets up the in-game `prompt` command of HL2-RS, with which an installed command line agent (Claude Code or OpenCode) carries out one request with console commands. Use when the user invokes /hl2-prompt or asks to set up `prompt` in the game.
disable-model-invocation: true
---

# Set up `prompt`

This is done once. `prompt` then runs without this skill. For a long conversation that may also
change the code, use `/hl2-session` instead.

1. Find the installed agents: `claude --version`, `opencode --version`. Neither: tell the user
   to install one and sign in with its own program; never ask for a key or a password.
2. Try one harmless request outside the game, so that sign-in problems show now:
   - `claude -p --tools "" -- "Say ok."` (sign in: `claude auth login`)
   - `opencode run -- "Say ok."`
3. In the game's developer console: `prompt_agent claude` or `prompt_agent opencode`. It is
   saved; `prompt_agent none` turns `prompt` off.
4. Tell the user:
   - `prompt make this wall brick` from the console, or a key: `bind F7 "prompt ..."`.
     Scripts, config files, map logic and RCON are refused.
   - The text, the console's recent lines and a snapshot of the view, picture included, go to the agent's provider, and
     each request costs what the agent's plan charges.
   - `prompt_cancel` stops it. `prompt_time_limit` (seconds, 120) and `prompt_max_commands`
     (40) limit it.
   - The agent has console commands, the snapshot's pictures, and reads and edits the running
     map's extension files. It has no other files, shell or web.
     It may not run `quit`, `exec`, `bind`, `alias`, RCON settings, `prompt` and a few like
     them. Cheats work, after `sv_cheats 1`, which it may set.

The fixed instruction (`plugins/hl2-debug/src/prompt/instruction.md`) and the command notes
(`commands.md` beside it) are built into the game; it adds the list of its own commands.
The refused commands are one table in `plugins/hl2-debug/src/prompt.rs`.
