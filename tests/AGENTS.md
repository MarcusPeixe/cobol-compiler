# Tests & Golden Snapshots (`tests/`)

Scoped testing conventions for unit tests and `insta` golden integration tests. Cross-cutting rules live in [AGENTS.md](../AGENTS.md).

## Unit vs. Integration Tests

- Every module directory holds `mod.rs` and a sibling `tests.rs` declared at the bottom of `mod.rs` with `#[cfg(test)] mod tests;` (exception: `src/semantic/type_system.rs` currently keeps its unit tests inline).
- Integration tests live in `tests/` and use the `insta` crate for golden snapshot assertions under `tests/snapshots/`:
  - `tests/lexer_golden_tests.rs` lexes 8 files in `cobol-examples/` (`prog001`–`prog007` plus `lexer_test_failure.cob`) through the library and compares against `tests/snapshots/lexer_golden_tests__*.snap`. Format: `file:LLL:CCC  TOKEN` lines, a blank line, `DIAGNOSTICS:`, then `<SEVERITY> <code> <file:line:col> <message>` lines. Lexer errors fail the 7 example tests; `test_lexer_failure` intentionally snapshots errors via `test_lexer_golden_with_errors`.
  - `tests/parser_golden_tests.rs` snapshots the complete AST (`src/parser/printer.rs`). Parser goldens normally fail when parser errors occur; only fixtures intentionally testing unsupported syntax or parse errors (`parser_test_unsupported_recovery.cob`, `parser_test_failure.cob`) allow and snapshot diagnostics via `test_parser_golden_with_errors`.
  - `tests/semantic_golden_tests.rs` snapshots the complete AST, `SYMBOL TABLE:`, `STORAGE LAYOUT:`, and `DIAGNOSTICS:` across 18 programs (11 `semantic_test_*.cob` including `semantic_test_failure.cob`, plus `prog001`–`prog007`).
  - `tests/codegen_golden_tests.rs` snapshots generated MIPS assembly (`tests/snapshots/codegen_golden_tests__*.snap`), error output for `codegen_test_failure.cob`, and runs end-to-end `run_*` tests under `Mars nc` (silently skipping when `Mars` is not on `PATH`; passes `JAVA_TOOL_OPTIONS` `-Djava.awt.headless=true -Dapple.awt.UIElement=true` and `flake.nix` wraps `Mars` headlessly for CLI invocations so macOS does not focus-steal).
  - `tests/codegen_c_golden_tests.rs` tests `--target c`: compiles `src/codegen/c/runtime.c` once per run (`OnceLock` -> `cobol_runtime.o`), snapshots runtime-stripped C program bodies via `codegen::c::strip_runtime` + stdout/file outputs (`tests/snapshots/codegen_c_golden_tests__*.snap`), verifies standalone C11 compilation (`-std=c11 -pedantic-errors -Wall -Wextra -Werror`) on `prog001`, and exercises `--target c --run`.
  - `tests/cobol_tests_regression.rs` verifies MIPS-vs-C parity across the 82-file `cobol-tests/*.cbl` corpus (asserting all 57 expected programs compile cleanly on both `--target mips` and `--target c` with zero MARS runs) and compiles every generated C program with `cc -std=c11 -pedantic-errors -Wall -Wextra -Werror -c`.

## Targeted Test Workflows

- **C backend + corpus + unit tests (zero MARS runs):** `cargo test --lib --test cobol_tests_regression --test codegen_c_golden_tests` (or `cargo test --test codegen_c_golden_tests` for C integration tests only).
- **Skip MARS execution across the whole suite:** `cargo test -- --skip run_`.

## Test Fixtures & Output Design

- **Never write test COBOL programs inline in Rust.** Always create separate `.cob` files in `cobol-examples/` named `{PHASE}_test_{TEST_NAME}.cob`, matching the test function name (e.g., `parser_test_minimal_program.cob` for `test_minimal_program()`).
- **Never edit `prog001`–`prog006`** in `cobol-examples/`; if any `prog00X` program produces an error diagnostic, fix the compiler instead of accepting the error in a snapshot.
- **Complete output:** Maximize information in golden outputs (every division, section, field, statement, even empty ones; never count or abbreviate statements).
- **Snapshot workflow:** Review `.snap.new` diffs with `cargo insta test`, `cargo insta review`, or `cargo insta accept` / `cargo insta reject` before committing; never overwrite snapshots blindly.
- Finish changes with `nix develop --command cargo fmt`, `nix develop --command cargo clippy --all-targets` (warning-free), and `nix develop --command cargo test`.
