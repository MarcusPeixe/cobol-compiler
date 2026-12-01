---
name: update-snapshots
description: >-
  Workflow for reviewing, auditing, and accepting insta golden snapshot updates in
  tests/snapshots/ across lexer, parser, semantic, and codegen test suites. Use
  when compiler output changes and golden tests fail or produce .snap.new files.
---

# Update Golden Snapshots (`insta`)

Use this skill when golden tests in `tests/` fail or emit `.snap.new` files after an intentional compiler change.

## Steps

1. **Generate pending diffs without blindly overwriting snapshots:**
   - If `cargo-insta` is available on `PATH`:
     ```sh
     nix develop --command cargo insta test
     ```
   - Otherwise, run `cargo test` (which writes `.snap.new` files alongside changed snapshots in `tests/snapshots/`):
     ```sh
     nix develop --command cargo test
     ```
2. **Audit every changed snapshot before accepting:**
   - Inspect each `.snap.new` diff against its `.snap` counterpart (e.g. `diff -u tests/snapshots/<name>.snap tests/snapshots/<name>.snap.new`).
   - Confirm that:
     - None of `prog001`–`prog007` gained an error diagnostic (`ERROR cobol::...`). If one did, fix the compiler rather than accepting the error.
     - Structural nodes in AST/semantic snapshots are still printed completely (no abbreviated counts or dropped empty sections).
     - Any changes to `src/parser/printer.rs` or the AST that cascaded across parser and semantic goldens are all intentional.
3. **Accept reviewed snapshots:**
   - Interactive review (when `cargo-insta` is installed):
     ```sh
     cargo insta review
     ```
     or accept all after reviewing diffs:
     ```sh
     cargo insta accept
     ```
   - If `cargo-insta` is not installed (note: `cargo-insta` is not currently bundled in `flake.nix`), only after inspecting the `.snap.new` diffs, re-run the specific test target with `INSTA_UPDATE=always`:
     ```sh
     INSTA_UPDATE=always nix develop --command cargo test --test <suite>
     ```
4. **Verify clean test pass and diff:**
   ```sh
   nix develop --command cargo test
   jj --no-pager diff tests/snapshots/
   ```
   Confirm no leftover `.snap.new` files remain and all unit, golden, and Mars end-to-end tests pass.
