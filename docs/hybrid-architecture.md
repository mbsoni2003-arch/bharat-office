# Hybrid Architecture: WordCraft × ONLYOFFICE

This document defines the architecture, licensing boundary, format routing, and theming model for combining **WordCraft**'s native pure-Rust word processor (shortcuts, ribbon, Quick Access Toolbar, layout, and UI) with **ONLYOFFICE `core`'s `X2tConverter` (`x2t`)** document-processing engine and **ONLYOFFICE-inspired UI themes**.

## Goals

1. **Preserve 100% of WordCraft's keyboard shortcuts and ribbon management**:
   - `crates/engine/src/keymap.rs` (`craft_keymap::Overrides`, conflict reassignment, `Alt+Q` command search, legacy JSON import) remains the single source of truth.
   - `crates/engine/src/ribbon.rs` (13 built-in tabs, 7 contextual tabs, custom tabs/groups, tab reordering/hiding, customizable Quick Access Toolbar) remains backward-compatible with saved layouts.
2. **Add ONLYOFFICE's document-processing power via an isolated sidecar (`crates/oo-bridge`)**:
   - Invoke `x2t` over XML `<TaskQueueDataConvert>` files in a restricted temp directory with timeout protection and strict output validation.
   - Never link AGPL-3.0 C++ libraries into the MIT/Apache-2.0 Rust binary.
3. **Add ONLYOFFICE-inspired theming (`crates/ui-egui/src/theme/presets.rs`)**:
   - `System`, `Classic Light`, `Light`, `Modern Light`, `Gray`, `Dark`, `Modern Dark`, and `Contrast Dark`.
   - Selectable accent palette (`ONLYOFFICE Blue`, `Word Blue`, `Emerald`, `Burgundy`, `Amber`, `Slate`, or custom RGB hex).
   - Live switching without restart, independent of the document canvas Dark Page toggle.

## Licensing Boundary

| Component | License | Integration Model |
| --- | --- | --- |
| WordCraft (`crates/*`, `apps/*`, `crates/oo-bridge`) | `MIT OR Apache-2.0` | Compiled into the desktop binary |
| ONLYOFFICE `x2t` (`onlyoffice/core/X2tConverter`) | `AGPL-3.0-only` | Separate optional external executable (`x2t`) invoked as a subprocess |
| ONLYOFFICE non-code assets (if ever bundled) | `CC-BY-SA-4.0` | Not bundled; themes use original color palettes |

When `x2t` is **not** installed or the `oo-engine` feature is disabled (including WASM/`wordcraft-web` builds), the app runs identically in **Native** mode with zero C++ dependencies.

## Format Routing Matrix (`ProcessingEngine`)

| Mode | `.docx`/`.docm`/`.dotx`/`.dotm` | `.doc`/`.dot` | `.rtf` / `.odt` / `.ott` / `.fodt` | `.hwp` / `.hwpx` / `.epub` / `.fb2` | `.md` / `.txt` / `.html` / `.json` |
| --- | --- | --- | --- | --- | --- |
| `Auto` *(default)* | Native fast path; retry via `x2t` on parse error | `x2t` → `.docx` when available, else `wordcraft-docbin` | Native fast path; retry via `x2t` on parse error | `x2t` → `.docx` | Native fast path |
| `OnlyOffice` | `x2t` normalize → `.docx` | `x2t` → `.docx` | `x2t` → `.docx` | `x2t` → `.docx` | Native fast path |
| `Native` | Native only | `wordcraft-docbin` only | Native only | Unsupported error | Native only |

Password-protected files keep WordCraft's normalized error contract (`needs_password` / `wrong_password`) and passwords are never written to logs or persisted on disk.

## Feature Flag Design

- `oo-engine` (enabled on desktop builds when desired; disabled on `wasm32`): compiles `wordcraft-oo-bridge` into `wordcraft-engine` and exposes runtime `x2t` discovery (`Auto`, `Native`, `OnlyOffice`).
- Without `oo-engine`, `ProcessingEngine` still compiles cleanly and defaults to `Native` with a clear status message explaining `x2t` support is not compiled in.
