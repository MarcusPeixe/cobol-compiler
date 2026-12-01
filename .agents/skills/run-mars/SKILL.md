---
name: run-mars
description: >-
  Compile a COBOL file to MIPS assembly and execute it under MARS (Mars nc) inside
  an isolated temporary directory so runtime files like PROG10-001.DAT or DADOS.TXT
  do not clutter the workspace. Use when running or testing compiled COBOL programs
  ad hoc with Mars.
---

# Run a COBOL Program with MARS

Use the bundled helper script [scripts/run-mars.sh](./scripts/run-mars.sh) to compile a `.cob` file and run it under `Mars nc` inside a clean temporary directory that is automatically removed on exit.

## Usage

```sh
./.agents/skills/run-mars/scripts/run-mars.sh <cobol-file> [-- extra-compile-args...]
```

Examples:

```sh
# Run a standalone program
./.agents/skills/run-mars/scripts/run-mars.sh cobol-examples/prog001_divisoes.cob

# Supply stdin for interactive ACCEPT programs
printf "1\ns\n10\n3.5\n" | ./.agents/skills/run-mars/scripts/run-mars.sh cobol-examples/prog003_calculadora.cob

# Pass -I or --debug-lines to the compiler after --
./.agents/skills/run-mars/scripts/run-mars.sh path/to/prog.cob -- -I path/to/copybooks --debug-lines
```

## Notes

- Running inside an ephemeral `mktemp -d` directory prevents generated data/key files (such as `DADOS.TXT`, `PROG10-001.DAT`, or `PROG10-001.KEY`) from being left in the repository root.
- The script automatically wraps compilation and `Mars` in `nix develop --command` if `cargo` or `Mars` is not already on `PATH`.
- `Mars` prints one extra trailing newline on exit (expected MARS behavior).
