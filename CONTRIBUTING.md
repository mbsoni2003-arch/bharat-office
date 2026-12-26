# Contributing to Bharat Office

Thanks for contributing to Bharat Office!

## Development Standards
- **Rust Edition 2024**, workspace-managed dependencies in `Cargo.toml`.
- **Zero `unsafe` code** in `bharat-*` crates and `apps/bharat-office`.
- Keep changes modular and strictly scoped; add unit tests for new dialog/engine/round-trip behavior.

## Running Checks
```bash
cargo test -p bharat-ribbon -p bharat-slides -p bharat-calc -p bharat-office
cargo clippy -p bharat-office --all-targets
```

## Licensing
By submitting a contribution, you agree that your work will be dual-licensed under **MIT OR Apache-2.0**, matching the repository license.
