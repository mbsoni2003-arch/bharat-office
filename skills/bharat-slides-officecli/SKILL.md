---
name: bharat-slides-officecli
description: Create, inspect, edit, validate, and preview PowerPoint (.pptx) presentations for Bharat Slides using OfficeCLI (or bharat-office's built-in Rust fallback).
---

# Bharat Slides + OfficeCLI

Use `officecli` (installed at `~/.local/bin/officecli` from `iOfficeAI/OfficeCLI`, Apache 2.0) to build and edit `.pptx` presentations programmatically. If `officecli` is unavailable, `bharat-office --slides-cli` supports the same core PPTX verbs in pure Rust.

## Preferred Workflow

1. **Create or inspect**
   - `officecli create deck.pptx`
   - `officecli get deck.pptx / --json`
   - `officecli view deck.pptx outline`
2. **Edit with 1-based paths**
   - Add slide: `officecli add deck.pptx / --type slide --prop title="Q4 Review" --prop background=1A1A2E`
   - Add shape/text: `officecli add deck.pptx '/slide[1]' --type shape --prop text="Revenue +25%" --prop x=2cm --prop y=5cm --prop w=28cm --prop h=3cm --prop size=24 --prop color=FFFFFF`
   - Set notes: `officecli set deck.pptx '/slide[1]/notes' --prop text="Key talking points"`
   - Remove element/slide: `officecli rm deck.pptx '/slide[2]/shape[1]'`
   - Atomic batch: `officecli batch deck.pptx --commands $'add / --type slide --prop title="Roadmap"\nadd /slide[2] --type shape --prop text="Phase 1"'`
3. **Validate & preview**
   - `officecli validate deck.pptx --json`
   - `officecli view deck.pptx issues`
   - `officecli view deck.pptx html` (or `svg` for handout grid)
4. **Open in Bharat Slides**
   - `bharat-office deck.pptx`
   - Inside Bharat Slides, click **Gemini** in the top bar to run natural-language edits or direct OfficeCLI commands with live reload and `Ctrl+Z` undo.

## Built-in Rust Fallback / Headless Bridge

```bash
bharat-office --officecli status
bharat-office --slides-cli create deck.pptx
bharat-office --slides-cli add deck.pptx / --type slide --prop title="Hello"
bharat-office --slides-cli validate deck.pptx --json
```

For full OfficeCLI schema help, run `officecli help pptx`, `officecli help pptx shape`, or refer to `OfficeCLI/skills/officecli-pptx/SKILL.md`.
