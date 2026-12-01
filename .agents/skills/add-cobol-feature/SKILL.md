---
name: add-cobol-feature
description: >-
  End-to-end checklist for implementing a new COBOL construct or fixing an unsupported
  feature across lexer, parser, AST printer, semantic analysis, MIPS codegen,
  test fixtures, insta snapshots, and scoped AGENTS.md docs. Use when adding COBOL
  language support or fixing errors on cobol-examples/prog00X.
---

# Add or Fix a COBOL Language Feature

Use this skill when implementing a new COBOL construct or fixing a missing feature discovered in `cobol-examples/prog00X`.

## Steps

1. **Read the relevant scoped decision docs first:**
   - [AGENTS.md](../../../AGENTS.md) and [STATUS.md](../../../STATUS.md)
   - Phase docs for each layer you will touch:
     - [src/lexer/AGENTS.md](../../../src/lexer/AGENTS.md)
     - [src/parser/AGENTS.md](../../../src/parser/AGENTS.md)
     - [src/semantic/AGENTS.md](../../../src/semantic/AGENTS.md)
     - [src/codegen/AGENTS.md](../../../src/codegen/AGENTS.md)
     - [tests/AGENTS.md](../../../tests/AGENTS.md)
2. **Implement cleanly across affected compiler phases:**
   - **Source / Preprocess / Lexer** (`src/source/`, `src/preprocess/`, `src/lexer/`): only if new tokens, indicators, or picture handling are required.
   - **Parser** (`src/parser/`): update AST nodes in `ast.rs`, parsing + error recovery in `builder.rs`, and **complete** formatting in `printer.rs` (`format_program`).
   - **Semantic analysis** (`src/semantic/`): update symbol collection, type checks in `analysis.rs`/`type_system.rs`, diagnostic builders in `errors.rs`, and `layout/` if storage representation changes.
   - **Codegen** (`src/codegen/`): emit MIPS assembly for MARS across `stmt.rs`, `expr.rs`, `data.rs`, `runtime.rs`, or specialized submodules (`wide.rs`, `string.rs`, `inspect.rs`, `initialize.rs`, `io.rs`, `indexed.rs`, `relative.rs`). Emit `cobol::codegen::unsupported` for anything intentionally left unsupported.
   - Keep `cobol-examples/prog001`–`prog006` unmodified; always fix the compiler rather than relaxing example assertions.
3. **Add tests (never inline COBOL in Rust):**
   - Add unit tests in the module's sibling `tests.rs` (or `src/semantic/type_system.rs` if extending type-system helpers).
   - Create separate `.cob` fixtures in `cobol-examples/` named `{phase}_test_{test_name}.cob` matching the golden test function name in `tests/{phase}_golden_tests.rs`.
   - For codegen features, add both a `.asm` golden test and a `run_*` end-to-end MARS execution test in `tests/codegen_golden_tests.rs`.
4. **Update snapshots carefully:**
   - Review every `.snap` / `.snap.new` diff (especially when `src/parser/printer.rs` changes, which affects all parser and semantic snapshots). Use the `update-snapshots` skill if many snapshots changed.
5. **Update documentation in the same change:**
   - Document any new design decisions, deviations, limits, or diagnostic codes in the relevant phase `AGENTS.md` and update test totals/deliverables in [STATUS.md](../../../STATUS.md).
6. **Verify before summarizing:**
   ```sh
   nix develop --command cargo fmt --check
   nix develop --command cargo clippy --all-targets -- -D warnings
   nix develop --command cargo test
   ```
   Summarize all changes directly in chat without creating a commit (`jj commit` is left to the user).
