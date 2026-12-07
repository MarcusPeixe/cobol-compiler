# Semantic Analysis (`src/semantic/`)

Scoped decisions for semantic checks, type inference, storage layout, and diagnostics. Cross-cutting rules live in [AGENTS.md](../../AGENTS.md).

## Module Layout

- `analysis.rs`: main analyzer (`SemanticAnalyzer`, `analyze`, `AnalyzedProgram`)
- `layout/`: picture sizes and storage layout (`mod.rs`, `tests.rs`)
- `symbol_table.rs`: symbol management (`SymbolTable`, `SymbolKind`, `format_symbol_table`)
- `type_system.rs`: type inference and compatibility (also contains inline `#[cfg(test)] mod tests`)
- `errors.rs`: diagnostic codes and builders
- `tests.rs`: unit tests

## Decisions

- **8 semantic checks:** identifier uniqueness (multiple `FILLER` items are allowed: skipped from `SymbolTable` and `items` lookup, still laid out and validated), move compatibility, undefined references (`PERFORM`/`GO TO`), file association, picture validation, scope rules, type inference, numeric operations; direct statements in `PROCEDURE DIVISION` and `ProcedureSection` are also validated. `LINKAGE SECTION` data items are declared, validated, and resolved; `PROCEDURE DIVISION USING` parameters are resolved cleanly. Special register `RETURN-CODE` resolves implicitly on lookup (`DataType::Numeric`, level `77`) when not shadowed by a user declaration and is never inserted into `SymbolTable`.
- **Scopes:** Global (`DATA DIVISION` variables and `PROCEDURE DIVISION` paragraph names); procedure-local scopes are not yet implemented.
- **Data types:** Numeric (`PIC 9, S9, V, P, Z`), Alphabetic (`PIC A`), Alphanumeric (`PIC X, N`, or unknown). `parse_picture` ignores digits inside `(...)` repetition counts (e.g., `PIC X(09)` is `Alphanumeric`). Reference modification (`base(start:len)`) is valid on both text and numeric DISPLAY items and yields `Alphanumeric`; `FUNCTION LENGTH`, `ORD`, `MOD`, and `INTEGER-OF-DATE` are typed as `Numeric`.
- **Edited pictures:** `Z`, `*`, `$`, `+`, `-`, `B`, `0`, `/`, `,`, `.` are accepted by the semantic picture check; `Z` makes the item numeric.
- **Qualified data references:** resolve their `OF`/`IN` chain. The same data name may be declared under distinct containing groups; references that remain ambiguous must be qualified. Index names, paragraphs, files, and data items have distinct symbol kinds.
- **Error recovery:** Collect all diagnostics and continue checking (like lexer and parser).
- **Output:** The semantic golden dump uses the complete parser AST formatter (`format_program`), followed by `SYMBOL TABLE:` (with symbol kinds and data-name qualifiers), `STORAGE LAYOUT:`, and `DIAGNOSTICS:`. Per-node type annotations are deferred to future phases.
- **Deeper checks:** subscripts only on items inside an `OCCURS` table with the matching number of subscripts; `SEARCH` needs an `OCCURS` table; `WRITE` needs an 01 record of an FD (and `FROM` must be move-compatible); `VALUE` (including `VALUE ALL`) must match the PICTURE category and fit; group items cannot have `PICTURE`, elementary items need one; `OCCURS` count must be a positive integer; `EVALUATE` choices must be comparable with the subject (per `ALSO` column); literal subscripts must be within `OCCURS` bounds; `INSPECT`/`SET`/`STRING`/`INITIALIZE ... REPLACING` operands must have suitable types (`SET <cond> TO TRUE` validates level-88 condition names); `READ ... KEY` must name a record, alternate or relative key of the file; `REDEFINES` must name a preceding item at the same level; condition names in conditions must be level-88 entries; class condition (`Condition::Class`) operands are type-checked.
- **Storage layout (`src/semantic/layout/`, `AnalyzedProgram::layout`):** every item is DISPLAY, one byte per picture position (`S`, `V`, `P` take no space; edited symbols take one byte). Working-storage items are laid out contiguously from offset 0; groups sum their children; `OCCURS` multiplies size, and the stride equals the element size. A `REDEFINES` item shares the offset of the item it redefines and does not advance the parent's size. Each FD's records share one buffer at offset 0 (`record_size` = largest). Each top-level `LINKAGE SECTION` item is laid out independently at offset 0 (`StorageLayout::linkage`; `Resolved::linkage` records its parameter index); `format_layout` prints `LINKAGE SECTION` only when non-empty. `analyze` prints it under `STORAGE LAYOUT:` (`format_layout`); semantic goldens include it.
- **Golden tests:** 20 semantic golden tests via `insta` snapshots (`tests/semantic_golden_tests.rs`); 13 focused programs use the `semantic_test_*.cob` prefix (including `semantic_test_failure.cob`, `semantic_test_filler.cob`, and `semantic_test_linkage.cob`), and 7 additional tests exercise `prog001_divisoes.cob` through `prog007_loja.cob` in `cobol-examples/`.

## Diagnostic Codes

`cobol::semantic::{identifier_duplicate, ambiguous_identifier, move_incompatible, undefined_identifier, undefined_paragraph, file_not_declared, invalid_picture, type_mismatch, numeric_operand_required, subscript_on_non_table, subscript_count, invalid_occurs, value_type_mismatch, value_too_long, group_with_picture, missing_picture, not_a_record, search_requires_table, invalid_file_key, invalid_operand_type, invalid_redefines, invalid_subscript_value, not_a_condition_name, subscript_out_of_bounds}`
