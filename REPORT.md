# File I/O Requirements for Passing `cobol-tests/*.cbl` Programs

This report classifies all **57** passing programs in `cobol-tests/` (both `--target mips` and `--target c`) by whether they require pre-existing data files to run.

## Summary

| Category | Count | Role breakdown | Crash on missing file? |
| --- | ---: | --- | --- |
| No files required | 25 | 22 Main, 3 Subprograms | No |
| Output / Extend only (self-creating) | 5 | 3 Main, 2 Subprograms | No |
| Pre-existing input file with `FILE STATUS` | 2 | 2 Main | No (status `35` handled) |
| Pre-existing input file without `FILE STATUS` | 25 | 23 Main, 2 Subprograms | Yes (`I/O error` / exit) |
| **Total** | **57** | **50 Main, 7 Subprograms** | |

---

## 1. No Files Required (25 programs)

These programs declare no `FILE-CONTROL` / `FD` entries and perform no file operations.

| Program | Role | Reads stdin (`ACCEPT`) | Notes |
| --- | --- | --- | --- |
| `CAD0002A.cbl` | Subprogram (`LINKAGE`) | Yes | User registration screen/input helper |
| `CAIXAREG.cbl` | Main | Yes | |
| `CALCMD01.cbl` | Main | Yes | |
| `MINICALC.cbl` | Main | Yes | |
| `PROG001A.cbl` | Main | No | |
| `PROG003A.cbl` | Main | No | |
| `PROG004A.cbl` | Main | Yes | |
| `PROG007A.cbl` | Main | Yes | |
| `PROG011A.cbl` | Main | No | |
| `PROG012A.cbl` | Main | No | |
| `PROG014A.cbl` | Main | No | |
| `PROG015A.cbl` | Main | No | |
| `PROG016A.cbl` | Main | No | Calls `PROGDATA` and `PROGTIME` |
| `PROG017A.cbl` | Main | Yes | |
| `PROG019A.cbl` | Main | Yes | |
| `PROG020A.cbl` | Main | Yes | |
| `PROG022A.cbl` | Main | Yes | |
| `PROG029A.cbl` | Main | Yes | |
| `PROG033A.cbl` | Main | Yes | |
| `PROGDATA.cbl` | Subprogram (`LINKAGE`) | Yes | Called by `PROG016A` |
| `PROGTEST4.cbl` | Main | No | |
| `PROGTIME.cbl` | Subprogram (`LINKAGE`) | No | Called by `PROG016A` |
| `VALCNPJ.cbl` | Main | No | |
| `VALCPF01.cbl` | Main | Yes | |
| `VALIDA1A.cbl` | Main | Yes | |

---

## 2. Self-Creating Files — `OUTPUT` / `EXTEND` Only (5 programs)

These programs only open files with `OUTPUT` or `EXTEND`, so the runtime creates the file automatically if it does not yet exist.

| Program | Role | Assigned File(s) | Open Mode | Reads stdin |
| --- | --- | --- | --- | --- |
| `CAD0004A.cbl` | Main | `CADASTRO.dat` | `OUTPUT` | Yes |
| `GRAV001A.cbl` | Subprogram (`LINKAGE`) | `SEQSAI02.dat` | `OUTPUT` | No |
| `PROG009A.cbl` | Main | `SEQSAI01.dat` | `OUTPUT` | Yes |
| `PROG040A.cbl` | Main | `CADASTRO2.dat` | `EXTEND` | Yes |
| `REL0001A.cbl` | Subprogram (`LINKAGE`) | `REL0001A.txt` | `OUTPUT` | No |

---

## 3. Pre-Existing Input File With `FILE STATUS` (2 programs)

These programs open a pre-existing file with `OPEN INPUT`, but declare `FILE STATUS` and handle a missing file (`35`) without crashing.

| Program | Role | Input File | Reads stdin | Notes |
| --- | --- | --- | --- | --- |
| `LOGIN01A.cbl` | Main | `USUARIO.dat` | Yes | Checks `FILE STATUS` after `OPEN INPUT`; needs populated `USUARIO.dat` to authenticate |
| `PROG021A.cbl` | Main | `USUARIO.dat` | Yes | Checks `FILE STATUS` after `OPEN INPUT`; needs populated `USUARIO.dat` to authenticate |

---

## 4. Pre-Existing Input File Without `FILE STATUS` (25 programs)

These programs execute `OPEN INPUT` without a `FILE STATUS` clause. Running them in a directory where the required input file does not exist causes an immediate `I/O error` (MIPS) or `unhandled file status 35` (C).

| Program | Role | Required Input File(s) | Other Declared / Output Files | Reads stdin |
| --- | --- | --- | --- | --- |
| `BUSCA01A.cbl` | Main | `CADASTRO2.dat` | — | Yes |
| `LER0001A.cbl` | Subprogram (`LINKAGE`) | `SEQENT01.dat` | — | No |
| `LER0002A.cbl` | Main | `CADASTRO2.dat` | — | No |
| `PROG005A.cbl` | Main | `SEQENT02.dat` | — | No |
| `PROG008A.cbl` | Main | `SEQENT01.dat` | — | No |
| `PROG023A.cbl` | Main | `ESTOQUE.dat` | `ESTOQUE.dat` (`OUTPUT`) | Yes |
| `PROG023B.cbl` | Main | `ESTOQUE.dat` | `ESTOQUE.dat` (`OUTPUT`) | Yes |
| `PROG023D.cbl` | Main | `ESTOQUE.dat` | `ESTOQUE.dat` (`OUTPUT`), `ARQLOG1.dat` | Yes |
| `PROG023E.cbl` | Main | `ESTOQUE.dat` | `ESTOQUE.dat` (`OUTPUT`), `ARQLOG1.dat` | Yes |
| `PROG024A.cbl` | Main | `BIBLIOTECA.dat` | `BIBLIOTECA.dat` (`OUTPUT`), `BIBLIOTECA.txt` | Yes |
| `PROG027A.cbl` | Main | `PRODUTOS.dat` | `NOTAFISCAL.dat` | No |
| `PROG028A.cbl` | Main | `FUNCIONARIO.dat` | `PONTO.dat` (`EXTEND`, then `INPUT`) | Yes |
| `PROG034A.cbl` | Main | `CADENT001.dat` | `CADASTRO1.dat` | No |
| `PROG035A.cbl` | Main | `CADASTRO1.dat` | — | No |
| `PROG036A.cbl` | Main | `CLASSENT.dat`, `CADASTRO1.dat` | `CADASTRO1.dat` (`OUTPUT`) | No |
| `PROG037A.cbl` | Main | `ALTENT01.dat`, `CADASTRO1.dat` | `CADASTRO1.dat` (`OUTPUT`) | No |
| `PROG038A.cbl` | Main | `ALTCONS01.dat`, `CADASTRO1.dat` | `ALTRET01.dat` (`OUTPUT`) | No |
| `PROG039A.cbl` | Main | `CADASTRO1.dat` | `CADASTRO1.dat` (`OUTPUT`) | Yes |
| `PROG041A.cbl` | Main | `CADASTRO2.dat` | — | No |
| `PROG042B.cbl` | Subprogram (`LINKAGE`) | `CADASTRO3.dat` | — | No |
| `PROG043A.cbl` | Main | `PRODCONS01.dat`, `CADASTRO2.dat` | `PRODRET01.dat` (`OUTPUT`) | No |
| `PROG044A.cbl` | Main | `CADASTRO3.dat` | — | No |
| `PROG045A.cbl` | Main | `PEDDET01.dat` | `CADASTRO3.dat`, `CADASTRO4.dat` (`OUTPUT`) | No |
| `REL0002A.cbl` | Main | `CADASTRO3.dat` | `REL0002A.txt` | No |
| `SORT002A.cbl` | Main | `CADASTRO3.dat` | — | Yes |

*(Note: Several programs overwrite their input file on `OPEN OUTPUT` after reading it into an in-memory table, such as `PROG023*`, `PROG024A`, `PROG036A`, `PROG037A`, and `PROG039A`.)*

---

## 5. Do Input Files Need Content, or Can They Be Empty?

- **Empty (0-byte) files prevent the crash:** Every program in Sections 3 and 4 uses `ORGANIZATION IS LINE SEQUENTIAL` and reads records with `READ ... AT END`. With an empty 0-byte file, `OPEN INPUT` succeeds (`00`), the first `READ` triggers `AT END` (`10`), and the program exits cleanly instead of failing on `OPEN`.
- **Testing real program logic requires populated records:** To exercise lookups, updates, merges, logins, or reports, each input file needs `\n`-terminated lines formatted according to its `FD` record layout (for example, `NOME PIC X(30)` + `IDADE PIC 9(02)` + `CPF PIC 9(11)` = 43 characters per line for `CADASTRO2.dat` in `BUSCA01A.cbl`). `LINE SEQUENTIAL` reads automatically space-pad short lines, but any `PIC 9(...)` positions used in numeric operations or comparisons must contain ASCII digits rather than spaces.
