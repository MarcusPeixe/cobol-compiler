# COBOL Compiler

A COBOL compiler written in Rust, built in phases. The language specification is [misc/EspecificacaoCOBOL.pdf](misc/EspecificacaoCOBOL.pdf).

## Status

| Phase | Status |
| --- | --- |
| Fixed-format source reader, `COPY` preprocessor, and lexer | Complete |
| Parser | Complete |
| Semantic analysis | Complete |
| Code generation (MIPS for MARS) | Complete |

The pipeline is: fixed-format source reader -> `COPY` expansion -> lexer -> parser -> semantic analysis -> MIPS code generation.
Code generation translates the analyzed AST directly to MIPS for MARS; there is no intermediate representation. The implementation is a substantial COBOL subset, not a complete COBOL compiler. Current support and remaining work are tracked in [STATUS.md](STATUS.md) and [AGENTS.md](AGENTS.md).

Compile and run a program (inside `nix develop`):

```sh
cargo run -- compile cobol-examples/prog001_divisoes.cob --run
cargo run -- compile prog.cob -o prog.asm   # then: Mars nc prog.asm
```

## Setup

The Rust toolchain (`rustc`, `cargo`, `clippy`, `rustfmt`, `rust-analyzer`), `mars-mips` (`Mars`), and `typst` are provided by the Nix flake:

```sh
nix develop
```

## Usage

```sh
cargo run -- lex <FILE> [-I <DIR>]... [--debug-lines]
cargo run -- parse <FILE> [-I <DIR>]... [--debug-lines]
cargo run -- analyze <FILE> [-I <DIR>]... [--debug-lines]
cargo run -- compile <FILE> [-I <DIR>]... [--debug-lines] [-o <FILE>] [--run]
```

| Option | Description |
| --- | --- |
| `-I`, `--include <DIR>` | Extra directory to search for `COPY` books. Can be repeated. The source file's own directory is always searched first. |
| `--debug-lines` | Compile lines with `D` in column 7 instead of skipping them. |
| `-o`, `--output <FILE>` | (`compile` only) Write the generated MIPS assembly to `<FILE>` instead of stdout. |
| `--run` | (`compile` only) Execute the generated assembly with `Mars nc` (requires `Mars` on `PATH`). |

The subcommands are:

- `lex`: preprocesses and tokenizes a fixed-format source file, printing one token per line.
- `parse`: parses the source and prints a complete pretty-printed AST.
- `analyze`: parses the source and prints the AST, symbol table, storage layout, and diagnostics.
- `compile`: runs parsing and semantic analysis, generates MARS MIPS assembly, and writes it to stdout or `-o`. Use `--run` to execute it with `Mars nc`.

Try the lexer on the included example:

```sh
cargo run -- lex misc/example.cob
```

Lex output is printed as `file:LLL:CCC  TOKEN` (zero-padded line and column, separated by two spaces):

```
misc/example.cob:002:008  IDENTIFIER PROGRAM-ID
misc/example.cob:011:020  STRING "HELLO, "
```

Compiler diagnostics are shown on stderr with the offending source highlighted. Commands exit with a non-zero status if an error occurs.

## Parser

The parser builds an AST for the supported divisions, sections, data declarations, paragraphs, and statements, including empty structural nodes. Its supported syntax includes arithmetic, `PERFORM` forms (including `THRU`, `TIMES`, `UNTIL`, `VARYING ... AFTER`), `COMPUTE`, intrinsic `FUNCTION` calls, qualified names, table access and reference modification, procedure sections, level-88 condition names, `REDEFINES`, file clauses and I/O, `SEARCH`, `INSPECT`, `EVALUATE` (with `ALSO`), `STRING`, `UNSTRING`, `CALL`, `CONTINUE`/`EXIT`, and error recovery. See [AGENTS.md](AGENTS.md) for precise support boundaries.

Golden tests use [insta](https://insta.rs/) snapshots in `tests/parser_golden_tests.rs`. Test source programs follow the `parser_test_*.cob` naming convention in `cobol-examples/`.

## Semantic analysis

`analyze` runs eight semantic checks:

- Identifier uniqueness
- `MOVE` compatibility
- Undefined references for `PERFORM` and `GO TO`
- File association
- Picture validation
- Scope rules
- Type inference
- Numeric operations

Additional validation covers table subscript shape and constant bounds, file record/key and `READ ... INTO` compatibility, and operand categories for `INSPECT` and `SET`.

The output includes the original AST, a symbol-table summary, and the DISPLAY storage layout. Semantic diagnostics use the shared source-spanned diagnostic system, and analysis continues after errors.

Semantic golden tests use [insta](https://insta.rs/) snapshots in `tests/semantic_golden_tests.rs`. Focused fixtures use the `semantic_test_*.cob` naming convention in `cobol-examples/`.

## Code generation

The backend emits MIPS assembly for the MARS simulator. Working storage is represented in DISPLAY format, and the generator walks the analyzed AST directly rather than lowering to an IR. It supports the tested arithmetic (including wide DISPLAY numbers), control flow (paragraphs, sections, condition names), table operations, `SEARCH`/`SEARCH ALL`, `INSPECT`, `STRING`/`UNSTRING`, initialization, numeric editing, and sequential, indexed, and relative file operations described in [AGENTS.md](AGENTS.md). `CALL` is not generated; see [STATUS.md](STATUS.md) for the remaining limitations.

Code generation tests live in `tests/codegen_golden_tests.rs`, combining [insta](https://insta.rs/) `.asm` snapshots (`codegen_test_*.cob` and `prog001`–`prog007`) with `run_*` end-to-end tests that execute `Mars nc` (skipping automatically if `Mars` is not on `PATH`).

## Source format

Source files must be in COBOL fixed format:

| Columns | Meaning |
| --- | --- |
| 1-6 | Sequence numbers (ignored) |
| 7 | Indicator: `*` or `/` comment, `-` continuation, `D` debug line |
| 8-11 | Area A: divisions, sections, paragraphs, and selected data entries |
| 12-72 | Area B: statements, clauses, and subordinate data entries |
| 73+ | Ignored |

Misplaced Area A/Area B lines produce source warnings. `COPY name.` is expanded before lexing; nested copybooks are supported, but `COPY ... REPLACING` is not.

`VALUE` clauses are optional, matching normal COBOL usage; the supplied project PDF describes them as mandatory for elementary items.

Report sources are in `typst-src/`, and compiled PDF reports are in `documents/`. The separate `misc/example.typ` file is a Typst example, not a report source. The Nix development shell includes `typst`.

Project rules and decisions live in [AGENTS.md](AGENTS.md), while the current phase state and next steps live in [STATUS.md](STATUS.md).

## Tests

```sh
cargo test
cargo clippy --all-targets
cargo fmt --check
```

Before submitting a change, also run `cargo fmt`, `cargo clippy --all-targets` (warning-free), and `cargo test`. When `Mars` is on `PATH` (as inside `nix develop`), `cargo test` also runs the MIPS end-to-end tests.

Golden snapshot changes must be reviewed with the `insta` commands (requires `cargo-insta`, which is not bundled in `flake.nix`):

```sh
cargo insta test
cargo insta review
cargo insta accept
cargo insta reject
```
