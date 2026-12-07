# AGENTS.md

Guidance for people and AI agents working on this repository. Root `AGENTS.md` plus the phase-scoped `AGENTS.md` files below are the single source of truth for decisions: when you make a decision or learn something others need, add it to the appropriate `AGENTS.md` **in the same change** (other documents, such as reports, must cite it rather than redefine it).

Current phase, open questions, and next steps live in [STATUS.md](STATUS.md). Read it before starting work.

## Scoped Decision Docs

Phase-specific decisions, diagnostic codes, and test/report rules live in directory-scoped `AGENTS.md` files (loaded hierarchically) so root `AGENTS.md` stays concise:

| Scope | File | Covers |
| --- | --- | --- |
| Lexer, source & `COPY` | [src/lexer/AGENTS.md](src/lexer/AGENTS.md) | Fixed-format reader, `COPY` preprocessor, tokenization, lexer diagnostics |
| Parser & AST printer | [src/parser/AGENTS.md](src/parser/AGENTS.md) | Grammar, AST, recovery, `printer.rs`, parser diagnostics |
| Semantic analysis & layout | [src/semantic/AGENTS.md](src/semantic/AGENTS.md) | 8 + deeper checks, DISPLAY storage layout, semantic diagnostics |
| Codegen (MIPS & C) | [src/codegen/AGENTS.md](src/codegen/AGENTS.md) | MARS MIPS (`mips/`) & C11 (`c/`) generation, runtimes, file I/O, `prog007` |
| Tests & goldens | [tests/AGENTS.md](tests/AGENTS.md) | Unit tests, `insta` snapshots, `cobol-examples/` fixtures, Mars runs |
| Typst reports | [typst-src/AGENTS.md](typst-src/AGENTS.md) | Portuguese reports, `lambda-notes` template, `typst` compilation |

GitHub Copilot scoped rules also live in [.github/instructions/](.github/instructions) (`tests.instructions.md`, `report.instructions.md`). Antigravity workspace skills and lifecycle hooks live in [.agents/skills/](.agents/skills) and [.agents/hooks.json](.agents/hooks.json).

## Project

A COBOL compiler in Rust, built in phases. Each phase is its own module with comprehensive unit tests. The language spec is [misc/EspecificacaoCOBOL.pdf](misc/EspecificacaoCOBOL.pdf) (Portuguese). For usage see [README.md](README.md).

## Workflow

- Cargo, `typst`, and `Mars` (`mars-mips`) are provided by the Nix dev shell (`flake.nix`). Run commands as `nix develop --command cargo <cmd>`, or enter `nix develop` first. Reports in `typst-src/` can be compiled locally inside `nix develop`.
- Before finishing a change: `cargo fmt`, `cargo clippy --all-targets` (keep it warning-free), and `cargo test`. CI runs fmt check, clippy with `-D warnings`, and `cargo test --locked`.
- **Snapshot testing (`insta`):** Golden tests use the `insta` crate. When test output changes, use `cargo insta test`, `cargo insta review`, `cargo insta accept`, or `cargo insta reject`, then run `cargo test` to verify.
- **Documentation and memory:** When documenting decisions, conventions, or preferences in `AGENTS.md`, also store them in GitHub Copilot Memory (repository-scoped) for discovery. `AGENTS.md` remains the single source of truth.
- **Version control:** This repository uses [Jujutsu](https://github.com/martinvonz/jj) (`jj`), not Git. Use `jj` commands for all VCS operations (`jj new`, `jj commit`, `jj branch`, `jj log`, `jj diff`, `jj rebase`, etc.). Never use `git` commands directly. The `.jj` directory holds Jujutsu state; `.git` remains for compatibility only.
- **Agents do not commit:** After implementing changes, do not create commits. Summarize what you changed **directly in the chat** (not in `/tmp/` or other temp files) and let the user manually commit using `jj commit`.
- **Never do:** add `--format` options to the CLI; treat `cobol-examples/` as spec-conformant (they target GnuCOBOL); edit `cobol-examples/prog001`–`prog006`; hand-edit goldens without checking the real output diff; or create summaries in temporary files like `/tmp/`.
- Every new module needs unit tests: a directory with `mod.rs` and a sibling `tests.rs` declared at the bottom of `mod.rs` with `#[cfg(test)] mod tests;` (exception: `src/semantic/type_system.rs` has inline tests).
- Library crate (`src/lib.rs`) plus a thin binary (`src/main.rs`). New phases get their own module and CLI subcommand.

## Layout & Pipeline

```
src/main.rs                 CLI (clap); anyhow is used only here
src/lib.rs                  module declarations
src/diagnostics/            shared Severity (I/W/E/S), Diagnostic, and miette integration
src/source/                 SourceMap, Span, LogicalText, fixed-format reader (`reader/`)
src/preprocess/             COPY expansion (runs before the lexer)
src/lexer/                  module root, `token/`, `scanner/`
src/parser/                 AST (`ast.rs`), parser (`builder.rs`), errors (`errors.rs`), printer (`printer.rs`), `tests.rs`
src/semantic/               symbol table, type system, checks, storage layout (`layout/`)
src/codegen/                dual codegen facade (`mod.rs`), `mips/` (MARS MIPS backend), `c/` (C11 backend)
tests/                      integration tests and `snapshots/` (`insta` goldens for all 4 phases)
.agents/                    workspace Antigravity skills (`skills/`) and guard hooks (`hooks.json`, `hooks/`)
misc/                       language spec, COBOL examples, and example.typ
documents/                  compiled PDF reports
typst-src/                  Typst report source files (except example.typ)
cobol-examples/             professor example programs (git subtree) and `{phase}_test_*.cob` test fixtures
```

Pipeline: `source file -> fixed-format reader -> COPY preprocessor -> lexer -> parser -> semantic analysis -> codegen (MIPS or C)`.

## Cross-Cutting Conventions

- **Errors:** `thiserror` for typed errors in library code, `anyhow` only in `main.rs`, `miette` for rendering. Every compiler message is a `diagnostics::Diagnostic` with a stable `cobol::<phase>::<name>` code.
- **Error recovery:** All phases collect diagnostics and continue rather than stopping at the first error.
- **Spans:** `Span` is a byte range in an original file (`FileId` into `SourceMap`). Text from copybooks keeps spans pointing into the copybook via `LogicalText`'s per-byte origin map.
- **File edits:** Use file edit/write tools rather than Python/`sed` via bash; use shell commands only to run builds, tests, and `jj` queries.
- **Fixing example failures:** If a `cobol-examples/prog00X` program produces an error diagnostic, treat it as a missing compiler feature and implement valid COBOL rather than accepting the error in a snapshot (only `prog007_loja.cob` was patched with approval; see [src/codegen/AGENTS.md](src/codegen/AGENTS.md)).
- **Test fixtures & outputs:** Never write test COBOL inline in Rust; place fixtures in `cobol-examples/{phase}_test_{test_name}.cob`. Maximize completeness in golden outputs (print every node/field, never abbreviate or count statements). See [tests/AGENTS.md](tests/AGENTS.md).

## CLI

- `cobol-compiler lex <file> [-I dir]... [--debug-lines]` — prints `file:LLL:CCC  TOKEN` (3-digit zero-padded, two spaces); no `--format` option. Diagnostics go to stderr; non-zero exit on error.
- `cobol-compiler parse <file> [-I dir]... [--debug-lines]` — prints the complete AST (`src/parser/printer.rs`); diagnostics to stderr.
- `cobol-compiler analyze <file> [-I dir]... [--debug-lines]` — prints AST, `SYMBOL TABLE:`, `STORAGE LAYOUT:`, and `DIAGNOSTICS:` (rendered diagnostics to stderr); non-zero exit on semantic errors.
- `cobol-compiler compile <file> [-I dir]... [--debug-lines] [--target mips|c] [-o <FILE>] [--run]` — writes MARS MIPS assembly (default) or standalone C11 (`--target c`) to stdout or `-o`, or compiles/runs (`Mars nc` for `mips`, `cc` + execute for `c`); non-zero exit on error.

## Gotchas

- **Use `jj` only** for VCS operations — never run `git` directly.
- **Keep `AGENTS.md` files modular:** put phase-specific details in the corresponding scoped `AGENTS.md` so this root file stays well below the 24 KB rule limit.
- **Diagnostic codes & phase quirks:** see [src/lexer/AGENTS.md](src/lexer/AGENTS.md), [src/parser/AGENTS.md](src/parser/AGENTS.md), [src/semantic/AGENTS.md](src/semantic/AGENTS.md), and [src/codegen/AGENTS.md](src/codegen/AGENTS.md).
