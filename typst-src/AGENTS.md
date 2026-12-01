# Typst Reports (`typst-src/`)

Scoped guidelines for writing and compiling course reports in Portuguese. Cross-cutting rules live in [AGENTS.md](../AGENTS.md).

## Report Conventions

- Reports are written in Portuguese and follow the requirements in [misc/instructions.md](../misc/instructions.md).
- Follow the `lambda-notes` template used in [misc/example.typ](../misc/example.typ) (`#callout`, `#quote`, `#figure(table(...))`, fenced code blocks, `=`/`==` headings).
- `typst` is available in the Nix dev shell (`flake.nix`), so reports can be compiled locally with:
  ```sh
  nix develop --command typst compile typst-src/<report>.typ documents/<report>.pdf
  ```
- Cite technical decisions from the root and phase `AGENTS.md` files rather than redefining them.
- Leave user-owned placeholders (authors, AI tools used, pasted test/error outputs) untouched unless asked.
- Report files with pasted compiler outputs (such as `typst-src/lexer-report.typ`) can be large (2000+ lines): use `rg -n` / `grep -n` and narrow `read_file` line ranges.
- Repository URL: `https://github.com/MarcusPeixe/cobol-compiler` (`typst-src/lexer-report.typ` links to `tree/lexer`).
- Completed report: `typst-src/lexer-report.typ` -> `documents/lexer-report.pdf`. Upcoming reports: Parser, Semantic Analysis, and Code Generation.
