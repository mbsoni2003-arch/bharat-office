# Bharat Office

A fast, sovereign, pure-Rust desktop office suite inspired by **Microsoft Office 2007+**, built with `egui` and designed for Indian languages, government/legal/academic workflows, and offline privacy.

> **Core Trio:** **Bharat Writer** (Word) · **Bharat Calc** (Excel) · **Bharat Slides** (PowerPoint)  
> **Author & Website:** Mihir Soni · [mihirautomation.in](https://mihirautomation.in)

> **Canary Version — Not Ready for Daily Usage Yet**  
> I want Indians to have a real, homegrown option alongside **Microsoft Office** — so I am building **Bharat Office** to look and feel as close to Microsoft Office as possible, completely offline and built in pure Rust. This is an early **Canary preview** I am actively working on next after **M-ITR & M-GST** ([mihirautomation.in/bharat-office](https://mihirautomation.in/bharat-office)). It is **not production-ready yet**, but you can try it today!  
> **Join the journey:** Star the repo, test Canary builds on non-critical files, [open issues](https://github.com/mbsoni2003-arch/bharat-office/issues) for bugs or UI differences vs MS Office, or send pull requests — let's build India's office suite together.


---

## Screenshots

| **Bharat Calc — Insert Chart Studio** | **Bharat Calc — Formulas & Function Library** |
| :---: | :---: |
| ![Bharat Calc Chart Studio](assets/screenshots/bharat-calc-chart-studio.png) | ![Bharat Calc Formulas](assets/screenshots/bharat-calc-formulas.png) |

| **Bharat Slides — Design & Live Themes** | **Bharat Slides — Animations & Thumbnails** |
| :---: | :---: |
| ![Bharat Slides Design](assets/screenshots/bharat-slides-design.png) | ![Bharat Slides Animations](assets/screenshots/bharat-slides-animations.png) |

**Bharat Writer — Obsidian Tiranga Dark Ribbon (Home & Layout)**

![Bharat Writer Home Ribbon](assets/screenshots/bharat-writer-home-dark.png)
![Bharat Writer Layout Ribbon](assets/screenshots/bharat-writer-layout-dark.png)

> *Note: Screenshots include early-build captures for visual reference; current builds add full Office 2007 subfunction dialogs, SmartArt Studio, lossless `.xlsx`/`.pptx` round-trip persistence, and the OfficeCLI AI Slides Agent.*

---

## Key Features

### Bharat Writer (Word alternative)
- Full **References** tab matching Word 2007's 6 groups: **Table of Contents**, **Footnotes & Endnotes** (w/ `Convert…`), **Citations & Bibliography** (12 styles incl. APA, Chicago, IEEE, MLA, Harvard, Turabian, ISO 690), **Captions** (w/ `New Label…` & `Numbering…`), **Table of Figures** (w/ `Options…`, `Modify…`, & live Print Preview), **Index**, and **Table of Authorities** (`Mark Citation` w/ `\s`/`\c`, `passim`, category filtering).
- Full **Core-Tab Dialogs**: **Borders & Shading** (incl. Page Border Art presets), **Custom Watermark**, **Drop Cap**, **Columns**, **Envelopes & Labels**, **Restrict Formatting & Editing**, **Hyperlink**, **Chart Edit Data**, **Bookmark**, **Content Control Properties**, **Match Fields**, **Spelling & Grammar**, **Thesaurus**, **Selection Pane**, **Document Switcher** / Split View / Zoom.
- **SmartArt Studio** (8 layouts, 7 palettes, docked Text Pane), **Mail Merge**, **Track Changes**, **Compare & Combine** (incl. headers/footers & comments), **PDF/A-2b** archival export, **22 Scheduled Indian Languages**, ₹ Lakh/Crore & GST calculator, and Hindi transliteration.
- Optional **Google Gemini** AI assistant drawer (`GEMINI_API_KEY` or saved in settings).

### Bharat Calc (Excel alternative)
- **72+ / 87-function catalog** with searchable **Insert Function Wizard (`Shift+F3`)** & clickable `fx` bar (financial, statistical, engineering, lookup, GST & India).
- **Excel 2007 Data & Analytics**: **PivotTable V2** (cross-tab, report filter, click-to-drill-down), **Analysis ToolPak** (Descriptive Stats, Correlation Matrix, Moving Average, Linear Regression w/ Output Range & New Worksheet), **Bounded Solver** (integer constraint, live trace & sparkline), **FX Converter**, **Format Cells** (w/ Protection tab & live grouped sample previews), **3-tab Data Validation**, **Multi-Level Custom Sort** (cols `A–IV`, formula-safe), **AutoFilter** (searchable), **Subtotal**, **Conditional Formatting Rules Manager**, **Format as Table**, **Sparklines**, **Slicers**, and **VBA Macro Recorder / IDE**.
- Lossless `.xlsx` / `.xlsm` round-trip persistence (standard OOXML parts + `xl/bharatMeta.json` sidecar preserving charts, notes, sparklines, slicers, tables, filters, groups, hidden rows/cols, scenarios, frozen panes, page setup, and VBA modules).

### Bharat Slides (PowerPoint alternative)
- **PowerPoint 2007 Dialogs**: **Set Up Slide Show** (Speaker/Individual/Kiosk, range, loop, timings, pen color), **Header & Footer** (live IST date, non-destructive footer tagging), **Format Background** (solid & real vertical gradients), **Page Setup**, **Effect Options** (`transition_ms`, `auto_advance_ms`, `anim_trigger`), **Action Settings**, **Slide Master Editor**, and **4 Deck Templates**.
- **Presentation Experience**: Full-screen slideshow & **Presenter View**, **Rehearse Timings**, freehand **Ink Annotations**, **End-of-Show** screen, **SmartArt Studio**, inline **Table & Chart Data Editors**, **Group / Regroup**, canvas previews for all 8 animations & transitions, **HTML5 Slideshow Bundle**, and **Handout SVG** export.
- Lossless `.pptx` / `.ppsx` / `.potx` / `.pptm` round-trip (valid `commentAuthors.xml`, `<a:buChar>` bullets, `<p:timing>` + `ppt/bharatMeta.json` sidecar).
- **[OfficeCLI](https://github.com/iOfficeAI/OfficeCLI) AI Slides Agent**: Docked **Gemini + OfficeCLI** drawer inside Bharat Slides with live deck reload & `Ctrl+Z` undo, plus headless CLI flags (`bharat-office --officecli ...` and pure-Rust fallback `bharat-office --slides-cli ...`). See [docs/OFFICECLI_INTEGRATION.md](docs/OFFICECLI_INTEGRATION.md) and [skills/bharat-slides-officecli/SKILL.md](skills/bharat-slides-officecli/SKILL.md).

### Cross-App Platform Features
- **OOXML Office Theme (`.thmx`)** import/export across Writer & Slides.
- **Protected View** safety banner for Mark-of-the-Web (`:Zone.Identifier`) and Downloads files.
- **Atomic Crash Recovery** across Writer, Calc, and Slides.
- **Linux Desktop Integration**: `.desktop` entry with 31 MIME types and `.deb` packaging script in `scripts/packaging/`.

---

## Building & Running

**Requirements:** Rust `1.95+` (edition 2024).

```bash
# Build & run
cargo build --release -p bharat-office
./target/release/bharat-office

# Run Core Trio tests
cargo test -p bharat-ribbon -p bharat-slides -p bharat-calc -p bharat-office

# Optional: Install to ~/.local/bin (Linux)
cp target/release/bharat-office ~/.local/bin/bharat-office
strip ~/.local/bin/bharat-office
```

### Headless Slides CLI (for AI Agents)

```bash
bharat-office --officecli status
bharat-office --slides-cli create deck.pptx
bharat-office --slides-cli add deck.pptx / --type slide --prop title="Hello Bharat"
bharat-office --slides-cli validate deck.pptx --json
```

For MCP integration, see [.mcp/officecli.json](.mcp/officecli.json).

---

## Repository Layout

- `apps/bharat-office/` — Unified desktop shell (Writer, Calc, Slides UI, dialogs, recovery, themes, OfficeCLI bridge).
- `crates/bharat-*` — Modular Bharat Office crates (`bharat-calc`, `bharat-slides`, `bharat-ribbon`, `bharat-dialogs`, `bharat-panes`, `bharat-backstage`, `bharat-canvas`, `bharat-design`, `bharat-icons`, `bharat-indic`, `bharat-shell`, `bharat-templates`, etc.).
- `crates/{doc,docx,docbin,engine,fonts,formats,geom,layout,pdf,render,oo-bridge,...}` — Document engine & OOXML/PDF/render stack (see [UPSTREAM_WORDCRAFT_README.md](UPSTREAM_WORDCRAFT_README.md)).
- `packaging/` & `scripts/packaging/` — Linux, macOS, and Windows packaging assets.
- `skills/bharat-slides-officecli/` — AI agent skill for programmatic slide creation & editing.

---

## Open-Source Credits

Bharat Office is built exclusively on open-source software. Full license texts and crate-level attributions live in [LICENSE-MIT](LICENSE-MIT), [LICENSE-APACHE](LICENSE-APACHE), [NOTICE](NOTICE), [ATTRIBUTION.md](ATTRIBUTION.md), and [THIRD_PARTY_NOTICES.md](THIRD_PARTY_NOTICES.md).

### Core Upstream & Tools
- **[WordCraft](https://github.com/storytold/wordcraft)** (MIT / Apache-2.0) — document model, layout engine, DOCX/ODT/RTF/PDF/render stack, and command architecture.
- **[craft-libs](https://github.com/storytold/craft-libs)** (MIT / Apache-2.0) — `craft-xlsx`, `craft-xml`, `craft-proof`, `craft-font-store`, `craft-font-catalog`, `craft-ssip`, `craft-codepage`, `craft-keymap`, `craft-metafile`, and patched `krilla` (PDF/A-2b archival export) & `hayro`.
- **[OfficeCLI](https://github.com/iOfficeAI/OfficeCLI)** (Apache-2.0) — optional AI-agent CLI & MCP server integrated for programmatic `.pptx` creation and editing in Bharat Slides.
- **[egui](https://github.com/emilk/egui) / `eframe` / `wgpu` / `winit`** (MIT / Apache-2.0) — cross-platform GPU-accelerated UI framework (using the upstream `storytold/egui` and `storytold/winit` forks pinned in `Cargo.toml`).

### Key Rust Crates Used
- **[`serde`](https://github.com/serde-rs/serde)** & **[`serde_json`](https://github.com/serde-rs/json)** (MIT / Apache-2.0) — serialization & state/metadata persistence.
- **[`quick-xml`](https://github.com/tafia/quick-xml)** (MIT) — pure-Rust OOXML parsing and generation.
- **[`zip`](https://github.com/zip-rs/zip2)** (MIT) — `.docx`, `.xlsx`, `.pptx`, and `.thmx` archive handling.
- **[`rfd`](https://github.com/PolyMeilex/rfd)** (MIT) — native OS file dialogs.
- **[`ureq`](https://github.com/algesten/ureq)** (MIT / Apache-2.0) — lightweight HTTP client.
- **[`image`](https://github.com/image-rs/image)** (MIT / Apache-2.0) — PNG/image decoding and icons.
- **[`chrono`](https://github.com/chronotope/chrono)** (MIT / Apache-2.0) — date & time utilities.
- **[`kurbo`](https://github.com/linebender/kurbo)** (MIT / Apache-2.0), **[`thiserror`](https://github.com/dtolnay/thiserror)** (MIT / Apache-2.0), and **[`clap`](https://github.com/clap-rs/clap)** (MIT / Apache-2.0).

### Optional External Open-Source Sidecars (Never Linked)
- **[LibreOffice](https://www.libreoffice.org/)** (MPL-2.0) — optional headless formula recalculation and legacy conversion backend.
- **[ONLYOFFICE Document Server (`x2t`)](https://github.com/ONLYOFFICE/core)** (AGPL-3.0) — optional external document conversion sidecar invoked strictly out-of-process when installed.

## License

Dual-licensed under **MIT OR Apache-2.0** — see [LICENSE-MIT](LICENSE-MIT) and [LICENSE-APACHE](LICENSE-APACHE).

