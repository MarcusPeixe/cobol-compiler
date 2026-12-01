---
name: cobol-report
description: >-
  Runbook for writing, updating, and compiling Portuguese course reports in Typst
  under typst-src/ to PDFs in documents/. Use when asked to draft, edit, or compile
  the Parser, Semantic Analysis, Code Generation, or Lexer Typst reports.
---

# COBOL Compiler Typst Reports

Use this skill when creating or updating Portuguese Typst reports in [typst-src/](../../../typst-src) and compiling them to [documents/](../../../documents).

## Steps

1. **Read the report conventions and template:**
   - [typst-src/AGENTS.md](../../../typst-src/AGENTS.md)
   - [misc/instructions.md](../../../misc/instructions.md)
   - [misc/example.typ](../../../misc/example.typ) (`lambda-notes` template: `#callout`, `#quote`, `#figure(table(...))`, fenced code blocks, `=`/`==` headings)
2. **Gather accurate facts from the repository:**
   - Read the scoped `AGENTS.md` for the phase being documented ([src/lexer/AGENTS.md](../../../src/lexer/AGENTS.md), [src/parser/AGENTS.md](../../../src/parser/AGENTS.md), [src/semantic/AGENTS.md](../../../src/semantic/AGENTS.md), or [src/codegen/AGENTS.md](../../../src/codegen/AGENTS.md)) and [STATUS.md](../../../STATUS.md).
   - Cite decisions from `AGENTS.md` rather than redefining them.
   - If reading `typst-src/lexer-report.typ` (2000+ lines), search with `rg -n` / `grep -n` and read narrow line ranges.
3. **Respect user-owned sections:**
   - Leave user-owned placeholders (authors, AI tools used, pasted test/error outputs) untouched unless the user explicitly asks to fill or update them.
   - Only paste real compiler outputs or test counts obtained by running commands in this workspace.
4. **Compile locally with Typst inside Nix:**
   ```sh
   nix develop --command typst compile typst-src/<report>.typ documents/<report>.pdf
   ```
5. **Verify:**
   - Confirm `typst compile` exited with status `0` and produced `documents/<report>.pdf`.
   - Do not commit (`jj commit` is left to the user).
