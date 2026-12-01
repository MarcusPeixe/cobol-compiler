---
applyTo: "misc/*.typ,typst-src/*.typ"
---

# Typst report rules

- The report is written in Portuguese and follows the requirements in `misc/instructions.md`.
- Follow the `lambda-notes` template used in `misc/example.typ` (`#callout`, `#quote`, `#figure(table(...))`, fenced code blocks, `=`/`==` headings).
- `typst` is available in the Nix dev shell (`flake.nix`), so reports can be compiled locally with `nix develop --command typst compile typst-src/<report>.typ documents/<report>.pdf`.
- Cite decisions from `AGENTS.md` instead of redefining them.
- Leave user-owned placeholders (authors, AI tools used, pasted test/error outputs) untouched unless asked.
- Report files with pasted compiler outputs (such as `typst-src/lexer-report.typ`) can be large (2000+ lines): use `grep -n` and narrow `view` ranges. Upcoming reports cover Parser, Semantic Analysis, and Code Generation.
- Repository URL: https://github.com/MarcusPeixe/cobol-compiler (the completed lexer report in `typst-src/lexer-report.typ` links to `tree/lexer`).
