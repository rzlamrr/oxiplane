# Use Oxiplane with an AI agent

Agent access lets an AI agent on your computer, such as Claude Code, Codex, Claude Desktop or Cursor, use your Telegram account through the running copy of Oxiplane. It's off by default, and while it's off the only trace is one switch in Settings > Advanced. Turn it on in Settings > Advanced > Agent access. That page shows setup commands with the path of your installed Oxiplane, a setup prompt you can paste into any agent, and a Terminal command row that installs the `oxi` command. The executable and MCP server use the name `oxi`. For source builds, use the executable path shown in Settings. The examples below assume Oxiplane is where the one-line installer puts it.

**First, install the `oxi` command** so a terminal can find it. Without it, `oxi agent --help` says "command not found", because Oxiplane's executable lives inside its app folder. Click Install under Settings > Agent access > Terminal command, or run the first line for your system below. On Windows (experimental) it adds Oxiplane's folder to your PATH for `oxi-cli`, and the setup installer does that too. On Linux (experimental) the one-line installer already puts `oxi` on your PATH. Then open a new terminal and run `oxi agent --help` (`oxi-cli agent --help` on Windows).

Windows (PowerShell, experimental):

```powershell
& "$env:LOCALAPPDATA\Programs\Oxiplane\oxi-cli.exe" agent install-command              # oxi-cli on PATH, first
claude mcp add --scope user oxi -- "$env:LOCALAPPDATA\Programs\Oxiplane\oxi.exe" mcp   # Claude Code
codex mcp add oxi -- "$env:LOCALAPPDATA\Programs\Oxiplane\oxi.exe" mcp                 # Codex
& "$env:LOCALAPPDATA\Programs\Oxiplane\oxi-cli.exe" agent connect claude-desktop --yes   # or cursor
& "$env:LOCALAPPDATA\Programs\Oxiplane\oxi-cli.exe" agent install-skill                  # Oxiplane skill for Claude Code
```

Linux (experimental):

```sh
claude mcp add --scope user oxi -- ~/.local/bin/oxi mcp   # Claude Code
codex mcp add oxi -- ~/.local/bin/oxi mcp                 # Codex
~/.local/bin/oxi agent connect claude-desktop --yes         # or cursor; Claude Desktop has no official Linux build
~/.local/bin/oxi agent install-skill                        # Oxiplane skill for Claude Code
```

`agent connect` merges Oxiplane into the app's MCP config after a backup. Any other MCP app can run Oxiplane as a stdio server: the executable, with the argument `mcp`. Scripts and agents that don't speak MCP use the same tools from the command line: `oxi agent status`, `oxi agent read --chat saved`, `oxi agent send --chat @some_bot --text /start`, or `oxi agent call <tool> --json '{…}'` for any tool. `oxi agent --help` lists every command and exit code. On Windows, run these with `oxi-cli` instead of `oxi.exe`. `oxi.exe` is a windowed program, so a terminal doesn't wait for it or get its exit code, and `oxi-cli.exe` does both.

Agents can read the chats you grant (by default Saved Messages, bots and your own channels), search them, send and edit messages, react, and manage drafts and folders. They can also make raw TDLib calls under the same grants and, if you turn on a second switch, click and type in Oxiplane's window. Oxiplane asks you before an agent goes outside its grants. Every send shows in an activity log, can wait for your click, and is paced to stay inside Telegram's limits.

Some limits hold whatever the agent asks. Oxiplane never sends your data to an AI service itself; the agent you run asks Oxiplane for it. There's no network listener, only a local socket with a per-launch token. There is no bulk export, and Telegram's terms don't allow training AI models on your chats. The [agent guide](../src/agent/guide.md) has the tools, recipes and errors.
