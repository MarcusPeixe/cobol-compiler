# STATUS

Volatile project state. Rules and decisions are in [AGENTS.md](AGENTS.md); update this file when a phase starts or finishes.

| Phase | Status |
| --- | --- |
| 1. Lexer (with fixed-format reader and `COPY` preprocessor) | Done (unit tests, Area A/B warnings, 8 `insta` golden tests over the 7 examples and `lexer_test_failure.cob`) |
| 2. Parser | Done (32 file-based golden tests using `insta`; full AST pretty-printing; all `prog001`–`prog007` parse cleanly) |
| 3. Semantic analysis | Done (8 semantic checks plus deeper checks; `analyze` CLI; 20 golden tests via `insta` snapshots) |
| 4. Code generation | Done for the spec and examples (MIPS for MARS; `prog001`–`prog007` compile and run (`prog007` from an empty directory, across two runs); static whole-program `CALL` linking; `compile` CLI; 85 codegen tests: asm goldens, error snapshot, and Mars end-to-end runs) |

Test totals: 162 library unit tests, 8 lexer golden, 32 parser golden, 20 semantic golden, 85 codegen (`cargo test`).

## Deliverables

- `typst-src/lexer-report.typ` (Portuguese Typst report source) and its compiled PDF `documents/lexer-report.pdf` (complete).
- **Parser:** Complete AST with all divisions/sections/fields/statements, including procedure sections, level-88 condition names, `REDEFINES`, `EVALUATE ... ALSO`, `PERFORM ... AFTER`, `STRING`/`UNSTRING`, `CALL`, `CONTINUE`/`EXIT`. Recovery and error reporting are covered by `parser_test_unsupported_recovery.cob` (`ALTER`, `SORT`) and `parser_test_failure.cob`.
- **Semantic analysis:** `src/semantic/`, CLI `cobol-compiler analyze <file> [-I dir]... [--debug-lines]`. Goldens include the AST, symbol table, storage layout (with `REDEFINES` overlays) and diagnostics.
- **Code generation:** direct AST → MIPS (no IR), `cobol-compiler compile <file> [-I dir]... [--debug-lines] [-o out.asm] [--run]`.

## Next steps

- Report: Parser, Semantic Analysis and Code Generation reports need to be written in Typst and compiled to PDF.

## Remaining codegen limitations

- External/dynamic `CALL` (e.g., C library calls or non-literal targets) and dynamically resolved COBOL subprograms not present in search directories are unsupported in codegen (`cobol::codegen::unsupported`); static COBOL `CALL 'NAME'` targets resolved in source/`-I` directories are statically linked.
- Indexed files use this compiler's raw fixed-record format, not GnuCOBOL's indexed-file format. MARS indexed-file and relative-file nodes are allocated without reclamation across repeated opens. Relative `WRITE` with advancing is unsupported.
- MARS does not distinguish missing files from other open failures: a failed `OPEN INPUT`/`I-O` is reported as `35`, any other failed open as `30`.
- `prog007` was patched (with approval, pending discussion with the professor) to reopen its key file `OUTPUT` before writing it and reopen a newly created data file `I-O`, so lookups work on the first run too.
- Nested wide arithmetic has a 512-digit intermediate precision limit; other arithmetic uses 32-bit scaled integers (about 9 digits). Exponentiation in wide expressions needs an integer exponent.

## Open questions

- `COPY ... REPLACING`, `REPLACE`, `ROUNDED` on `ADD`/`SUBTRACT`/`MULTIPLY`/`DIVIDE` (supported on `COMPUTE ... ROUNDED`), and procedure-local scopes are not implemented.
- Decided architecture (see [AGENTS.md](AGENTS.md)): Phase 4 backend is MIPS assembly for MARS (`Mars` in the dev shell), and storage layout is DISPLAY-only, one byte per position.
