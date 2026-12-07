# Lexer, Source Reader & Preprocessor (`src/lexer/`, `src/source/`, `src/preprocess/`)

Scoped decisions and gotchas for fixed-format reading, `COPY` preprocessing, and lexing. Cross-cutting workflow and conventions live in [AGENTS.md](../../AGENTS.md).

Note: `src/source/` and `src/preprocess/` are sibling directories at the same depth; this file documents all pre-parser stages together.

## Lexer and Source Handling

- Fixed format only (no free format). Columns 1-6 and 73+ are ignored, column 7 is the indicator.
- Comment lines (`*`, `/`) are dropped, and COBOL 2002 `*>` inline comments are stripped to end of line outside string literals in both `read_fixed_format` and `Scanner::run`. `D` lines are skipped unless `--debug-lines` is given. Continuation lines (`-`) are joined for string literals (the previous line is padded to column 72) and for words split across lines (no quote after the `-`: the text glues directly onto the previous line, e.g. `T` + `-AB-X` becomes `TAB-X`).
- Case-insensitive: keywords and identifiers are uppercased in tokens. The original text stays available through the span.
- Only the 14 keywords from spec section 2.2 are reserved. Everything else (`PROGRAM-ID`, `VALUE`, `TO`, `AND`, `END-IF`...) is an identifier. The parser decides what they mean. `PIC` and `PICTURE` are special-cased.
- Identifiers: 1-30 characters of A-Z, 0-9 and `-`, not ending with a hyphen. Longer or hyphen-terminated words are errors.
- `_` is also accepted inside identifiers (but cannot start one) with a lexer warning `cobol::lexer::underscore_in_identifier`. This deviates from the spec; it exists because the professor's examples in `cobol-examples/` use names like `PROG008_STRING`.
- Comment-entry paragraphs: inside the IDENTIFICATION DIVISION, a paragraph named `AUTHOR`, `INSTALLATION`, `DATE-WRITTEN`, `DATE-COMPILED`, `SECURITY` or `REMARKS` has free-text contents. The lexer emits the name, `.`, one `CommentEntry` token (whitespace collapsed) and `.`. The text ends at the first `.` followed by whitespace or end of input. These words are ordinary identifiers elsewhere.
- Numeric literals are unsigned. `+` and `-` are always separate tokens, and the parser folds signs into literals.
- A `.` followed by a non-digit is a period token, so `1.` lexes as `1` then `.`. A `.` inside digits (`45.67`) is a decimal point.
- After `PIC`/`PICTURE` (and an optional `IS`, emitted as an identifier) the lexer emits one `PictureString` token, such as `S9(3)V99`. A trailing `.` is not part of it.
- Symbols: `. , ; : ( ) + - * / ** = < > <= >=` (`:` is used by reference modification).
- Tokens carry no Area A / Area B information. The fixed-format reader warns about misplaced lines (`cobol::source::area_misplacement`): division, section and paragraph headers, `SPECIAL-NAMES.`, `END PROGRAM`, and level `01`/`77` entries belong in Area A; other lines belong in Area B. Levels `02`–`49`, `66` and `88` may start in either area. These are warnings only.
- There is no end-of-file token.

## `COPY` Preprocessor

- Runs before the lexer, as a separate module (`src/preprocess/`).
- Supports `COPY name.`, `COPY 'name'.`, `COPY name OF|IN lib.` (the library is ignored) and nested copybooks. Cycles are reported as errors.
- `COPY ... REPLACING`, `REPLACE` and compiler directives are not supported (`REPLACING` reports an error).
- Copybooks are searched in the source file's directory, then `-I` directories, trying the name as written, lowercase and uppercase, with extensions `""`, `.cpy`, `.cbl`, `.cob`, `.copy`. Names containing path separators or `..` are rejected.

## Gotchas & Diagnostics

- The lexer emits no EOF token, and `+`/`-` are always separate tokens.
- Lexer warnings do not fail lexing (exit code 0); lexer errors fail lexing (and fail the 7 example golden tests, while `test_lexer_failure` intentionally snapshots errors).
- A literal continuation pads the previous line to column 72; an unterminated string stops at end of line.
- Comment-entry text ends at the first `.` followed by whitespace, so `Enio B. Basso` would end early.
- Changing lexer output requires reviewing and updating `tests/snapshots/lexer_golden_tests__*.snap` via `cargo insta test` / `cargo insta review`.
- Diagnostic codes:
  - `cobol::source::{invalid_indicator, bad_continuation, area_misplacement}`
  - `cobol::preprocess::{copybook_error, recursive_copy, missing_name, missing_period, replacing_unsupported}`
  - `cobol::lexer::{illegal_character, unterminated_string, trailing_hyphen, identifier_too_long, underscore_in_identifier, missing_picture}`
