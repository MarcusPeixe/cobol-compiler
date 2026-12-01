# Parser (`src/parser/`)

Scoped decisions and conventions for the AST (`ast.rs`), parser (`builder.rs`), errors (`errors.rs`), and AST printer (`printer.rs`). Cross-cutting rules live in [AGENTS.md](../../AGENTS.md).

## Decisions

- `VALUE` is optional on elementary items (a deviation from the spec, which requires it): items without one start as spaces or zeros.
- `VALUE` accepts a signed numeric literal (`VALUE -5`); `GO TO` accepts the `TO` word.
- Working-storage entries accept `VALUE` and `VALUES` followed by numeric/string literals or common figurative constants (`ZERO(S)`, `ZEROES`, `SPACE(S)`, `HIGH-VALUE(S)`, `LOW-VALUE(S)`, `QUOTE(S)`, `NULL(S)`).
- Arithmetic statements support `ADD ... TO|GIVING`, `SUBTRACT ... FROM [GIVING ...]`, `MULTIPLY ... BY [GIVING ...]`, and `DIVIDE ... BY ... [GIVING ...] [REMAINDER ...]` or `DIVIDE ... INTO ... [GIVING ...]`, including `ON SIZE ERROR` statement bodies.
- Procedure statements support `PERFORM ... UNTIL`, `COMPUTE target = expression`, intrinsic `FUNCTION name(arguments)` expressions, and abbreviated relational conditions such as `item = "A" OR "B"`.
- Qualified data references using `OF` or `IN` are retained in the identifier expression.
- **Error recovery:** Unsupported or malformed syntax produces a source-spanned `cobol::parser::unsupported_syntax` or `cobol::parser::parse_error` diagnostic. Recovery synchronizes at later divisions, `WORKING-STORAGE`, statement starts, sentence periods, and control-flow boundaries so later declarations and statements can still be parsed. Skipped syntax is diagnosed, not represented as successfully parsed AST nodes. All `prog001`–`prog007` examples parse without errors; error recovery and failure snapshots are exercised by `parser_test_unsupported_recovery.cob` (uses `ALTER` and `SORT`, which are unsupported; update the fixture if either gets implemented) and `parser_test_failure.cob`.
- A paragraph header is a name followed by a period that begins a sentence (previous token is a period), so `UNSTRING ... INTO WS-A.` is not split into a paragraph. A paragraph body ends at the next paragraph or section header.
- Also implemented: `SOURCE-COMPUTER`/`OBJECT-COMPUTER` entries, procedure `SECTION`s (paragraphs are also kept in the flat paragraph list), level-88 condition names (`VALUE[S]` with `THRU` ranges; `Condition::ConditionName`), `REDEFINES`, `RELATIVE KEY`, `CONTINUE`, `EXIT`, `CALL ... USING`, `STRING` (operands grouped per `DELIMITED BY SIZE|expr`, `WITH POINTER`, `ON OVERFLOW`) and `UNSTRING` (`DELIMITED BY [ALL] ... OR ...`, `DELIMITER IN`, `COUNT IN`, `POINTER`, `TALLYING`, `ON OVERFLOW`).
- Beyond the spec, valid COBOL used by the examples is implemented: `FILE-CONTROL`/`SELECT` (ASSIGN, ORGANIZATION, ACCESS MODE, RECORD/ALTERNATE KEY, FILE STATUS), FD with `BLOCK`/`RECORD CONTAINS` and record layouts, `OCCURS n [TIMES]`, `INDEXED BY`, subscripts `NAME(i[, j])`, figurative constants as expressions, `DISPLAY ... WITH NO ADVANCING`, and the statements `SET`, `SEARCH` (AT END/WHEN), `INSPECT` (TALLYING/REPLACING/CONVERTING with BEFORE/AFTER), `EVALUATE` (subject value or `TRUE`/`FALSE`, stacked `WHEN`s, `THRU` ranges, `ANY`, `WHEN OTHER`; `EvaluateChoice` in the AST), `SEARCH ALL`, `INITIALIZE`, reference modification `NAME(start:[length])` (`Expression::RefMod`), `WRITE ... BEFORE|AFTER ADVANCING n LINES|PAGE`, `OPEN`, `CLOSE`, `READ`, `WRITE`, `START` with AT END / INVALID KEY handlers. `PERFORM` supports the plain form, `THRU`/`THROUGH`, `n TIMES`, `UNTIL`, `VARYING ... FROM ... BY ... UNTIL` (paragraph or inline) and inline bodies with `END-PERFORM`; `WITH TEST BEFORE|AFTER` is accepted and ignored. `EVALUATE ... ALSO`, `PERFORM VARYING ... AFTER` (nested varying), `PERFORM THRU` combined with TIMES/UNTIL/VARYING (`PerformControl`), and subscripts followed by reference modification `A(i)(a:b)` are supported.

## AST Printer & Snapshots

- The AST dump lives in `src/parser/printer.rs` (`format_program`), shared by the CLI and the parser/semantic golden tests.
- Print every node in the AST tree (all divisions, sections, fields, statements), including empty ones. Never count statements; always list them individually.
- Changing `src/parser/printer.rs` or the AST changes every parser and semantic golden: review each `.snap.new` diff before `cargo insta accept`.
- Diagnostic codes: `cobol::parser::{parse_error, unsupported_syntax}`.
