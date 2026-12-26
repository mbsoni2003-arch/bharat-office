# Third-Party Notices

## WordCraft Core
- **License:** `MIT OR Apache-2.0`
- **Source:** https://github.com/storytold/wordcraft
- Covers all Rust crates under `crates/` (including `crates/oo-bridge`) and `apps/`.

## ONLYOFFICE `x2t` Converter Sidecar (Optional External Executable)
- **License:** `AGPL-3.0-only` (GNU Affero General Public License, version 3)
- **Copyright:** Copyright (C) Ascensio System SIA, 2009–2026
- **Source:** https://github.com/ONLYOFFICE/core (`X2tConverter`)
- **Non-code assets (if distributed separately):** `CC-BY-SA-4.0`
- **Integration Boundary:** `x2t` is **never linked** into the WordCraft Rust binary. When enabled via `--features oo-engine` and present on the system, it is invoked strictly as an external subprocess over XML configuration files.
- **Redistribution Note:** Any distribution that bundles the `x2t` binary must satisfy AGPL-3.0-only obligations for `x2t` (including license text, copyright notices, and corresponding source availability).
