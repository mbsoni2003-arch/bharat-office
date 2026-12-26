# OfficeCLI Integration for Bharat Slides

Bharat Office integrates [`iOfficeAI/OfficeCLI`](https://github.com/iOfficeAI/OfficeCLI) (cloned in `OfficeCLI/`, Apache 2.0) in three ways:

1. **Installed Single Binary (`~/.local/bin/officecli`)**
   - Official `v1.0.167` Linux x64 binary, SHA-256 verified during setup.
   - Works standalone for `.pptx`, `.docx`, and `.xlsx` automation.
   - Built-in stdio MCP server: `officecli mcp`.

2. **In-App Bridge & Gemini AI Slides Agent (`apps/bharat-office/src/officecli_bridge.rs`)**
   - Open **Bharat Slides** and click **Gemini** in the top bar to toggle the **OfficeCLI AI Agent** drawer.
   - Natural-language prompts generate a structured OfficeCLI command plan via Gemini (`GEMINI_API_KEY` or saved settings key), execute it against the open deck (using `officecli` when installed or the pure-Rust `bharat-slides` fallback), validate/reload the edited `.pptx`, and push an undo snapshot so `Ctrl+Z` cleanly reverts AI edits.
   - Power users can also execute direct OfficeCLI commands (e.g., `add / --type slide --prop title="Summary"`) right inside the drawer.

3. **Headless CLI Bridge (`bharat-office --officecli ...` / `--slides-cli ...`)**
   - External AI agents can run `bharat-office --officecli <cmd> ...` (delegates to `officecli` when installed, else pure-Rust fallback) or `bharat-office --slides-cli <cmd> ...` (always pure-Rust via `bharat-slides`).

## MCP Server Config

Copy `wordcraft/.mcp/officecli.json` into your AI client's MCP configuration:

```json
{
  "mcpServers": {
    "officecli": {
      "command": "officecli",
      "args": ["mcp"],
      "env": {
        "OFFICECLI_NO_AUTO_RESIDENT": "1"
      }
    }
  }
}
```

## AI Agent Skill

Load `skills/bharat-slides-officecli/SKILL.md` (and optionally `OfficeCLI/skills/officecli-pptx/SKILL.md` for advanced OOXML/Morph animations) into your agent.
