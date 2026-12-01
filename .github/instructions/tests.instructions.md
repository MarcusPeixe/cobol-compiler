---
applyTo: "tests/**,src/**/tests.rs"
---

# Testing rules

- Unit tests live in a sibling `tests.rs` next to each `mod.rs`, declared with `#[cfg(test)] mod tests;` (exception: `src/semantic/type_system.rs` currently keeps its unit tests inline).
- Integration tests are single files in `tests/` using `insta` snapshots under `tests/snapshots/`:
  - `tests/lexer_golden_tests.rs` lexes 8 files in `cobol-examples/` (`prog001`–`prog007` plus `lexer_test_failure.cob`) through the library and compares against `tests/snapshots/lexer_golden_tests__*.snap`. Format: `file:LLL:CCC  TOKEN` lines, a blank line, `DIAGNOSTICS:`, then `<SEVERITY> <code> <file:line:col> <message>` lines. Lexer errors fail the 7 example tests; `test_lexer_failure` intentionally snapshots errors.
  - `tests/parser_golden_tests.rs`, `tests/semantic_golden_tests.rs`, and `tests/codegen_golden_tests.rs` snapshot AST, symbol table/storage layout, and generated MIPS assembly respectively; `tests/codegen_golden_tests.rs` also includes `run_*` end-to-end tests that execute `Mars nc` (skipping if `Mars` is not on `PATH`).
- When golden output changes intentionally, review and accept changes with `cargo insta test`, `cargo insta review`, or `cargo insta accept`; do not overwrite snapshots blindly.
- Parser goldens normally fail when parser errors occur. For fixtures intentionally testing unsupported syntax or parse errors (`parser_test_unsupported_recovery.cob`, `parser_test_failure.cob`), allow and snapshot the recovery diagnostics as described in `AGENTS.md`.
- Run with `nix develop --command cargo test`; finish with `cargo fmt` and `cargo clippy --all-targets` warning-free.
