use std::io::Write;
use std::path::PathBuf;
use std::process::{Command, Stdio};

use cobol_compiler::codegen::{
    Subprogram, collect_static_calls, find_subprogram, generate, generate_with_subprograms,
};
use cobol_compiler::lexer::lex;
use cobol_compiler::parser::parse;
use cobol_compiler::preprocess::{FsLoader, preprocess};
use cobol_compiler::semantic::analyze;
use cobol_compiler::source::{ReaderOptions, SourceMap};

#[test]
fn test_control_flow() {
    test_codegen_golden("codegen_test_control_flow.cob");
}

#[test]
fn test_codegen_failure_golden() {
    let root = PathBuf::from(env!("CARGO_MANIFEST_DIR"));
    let relative_path = "cobol-examples/codegen_test_failure.cob";
    let source = std::fs::read_to_string(root.join(relative_path)).expect("cannot read source");
    let mut source_map = SourceMap::default();
    let file_id = source_map.add_file(relative_path, source);
    let loader = FsLoader {
        search_dirs: vec![root.join("cobol-examples")],
    };
    let (logical_text, mut diagnostics) =
        preprocess(&mut source_map, file_id, ReaderOptions::default(), &loader);
    let (tokens, lexer_diagnostics) = lex(&logical_text);
    diagnostics.extend(lexer_diagnostics);
    let (program, parser_diagnostics) = parse(tokens);
    diagnostics.extend(parser_diagnostics);
    let (analyzed, semantic_diagnostics) = analyze(&program);
    diagnostics.extend(semantic_diagnostics);
    assert!(
        !diagnostics.iter().any(|d| d.is_error()),
        "fixture must reach code generation without earlier errors: {diagnostics:?}"
    );

    let (_, diagnostics) = generate(&analyzed);
    assert!(
        diagnostics.iter().any(|d| d.is_error()),
        "code generation unexpectedly succeeded"
    );
    let mut snapshot = String::new();
    for diagnostic in &diagnostics {
        let location = diagnostic.span.map_or_else(
            || "<unknown>".to_string(),
            |span| {
                let file = &source_map.file(span.file).name;
                let (line, column) = source_map.line_col(span.file, span.start);
                format!("{file}:{line:03}:{column:03}")
            },
        );
        snapshot.push_str(&format!(
            "ERROR {} {location} {}\n",
            diagnostic.code, diagnostic.message
        ));
    }
    insta::assert_snapshot!("codegen_test_failure", snapshot);
}

#[test]
fn test_prog001_divisoes() {
    test_codegen_golden("prog001_divisoes.cob");
}

#[test]
fn test_prog002_operacoes() {
    test_codegen_golden("prog002_operacoes.cob");
}

#[test]
fn test_prog003_calculadora() {
    test_codegen_golden("prog003_calculadora.cob");
}

#[test]
fn test_prog004_folha_pgto() {
    test_codegen_golden("prog004_folha_pgto.cob");
}

#[test]
fn test_search() {
    test_codegen_golden("codegen_test_search.cob");
}

#[test]
fn test_inspect() {
    test_codegen_golden("codegen_test_inspect.cob");
}

#[test]
fn test_inspect_multiple() {
    test_codegen_golden("codegen_test_inspect_multiple.cob");
}

#[test]
fn test_inspect_variable() {
    test_codegen_golden("codegen_test_inspect_variable.cob");
}

#[test]
fn test_prog005_strings() {
    test_codegen_golden("prog005_strings.cob");
}

#[test]
fn test_prog006_files() {
    test_codegen_golden("prog006_files.cob");
}

#[test]
fn test_file_status() {
    test_codegen_golden("codegen_test_file_status.cob");
}

#[test]
fn test_file_read() {
    test_codegen_golden("codegen_test_file_read.cob");
}

#[test]
fn test_write_advancing() {
    test_codegen_golden("codegen_test_write_advancing.cob");
}

#[test]
fn test_initialize() {
    test_codegen_golden("codegen_test_initialize.cob");
}

#[test]
fn test_divide_into() {
    test_codegen_golden("codegen_test_divide_into.cob");
}

#[test]
fn test_indexed_file() {
    test_codegen_golden("codegen_test_indexed_file.cob");
}

#[test]
fn test_signed_indexed_key() {
    test_codegen_golden("codegen_test_signed_indexed_key.cob");
}

#[test]
fn test_wide_move() {
    test_codegen_golden("codegen_test_wide_move.cob");
}

#[test]
fn test_wide_add_subtract() {
    test_codegen_golden("codegen_test_wide_add_subtract.cob");
}

#[test]
fn test_wide_expression() {
    test_codegen_golden("codegen_test_wide_expression.cob");
}

#[test]
fn test_wide_editing() {
    test_codegen_golden("codegen_test_wide_editing.cob");
}

#[test]
fn test_prog007_loja() {
    test_codegen_golden("prog007_loja.cob");
}

#[test]
fn test_search_all() {
    test_codegen_golden("codegen_test_search_all.cob");
}

#[test]
fn test_search_all_subscript() {
    test_codegen_golden("codegen_test_search_all_subscript.cob");
}

#[test]
fn test_relative_file() {
    test_codegen_golden("codegen_test_relative_file.cob");
}

#[test]
fn test_relative_random() {
    test_codegen_golden("codegen_test_relative_random.cob");
}

#[test]
fn test_indexed_write_advancing() {
    test_codegen_golden("codegen_test_indexed_write_advancing.cob");
}

#[test]
fn test_wide_power() {
    test_codegen_golden("codegen_test_wide_power.cob");
}

#[test]
fn test_text_to_numeric() {
    test_codegen_golden("codegen_test_text_to_numeric.cob");
}

#[test]
fn test_condition_names() {
    test_codegen_golden("codegen_test_condition_names.cob");
}

#[test]
fn test_string_unstring() {
    test_codegen_golden("codegen_test_string_unstring.cob");
}

#[test]
fn test_procedure_sections() {
    test_codegen_golden("codegen_test_procedure_sections.cob");
}

#[test]
fn test_computed_move() {
    test_codegen_golden("codegen_test_computed_move.cob");
}

#[test]
fn test_duplicate_alternate_key() {
    test_codegen_golden("codegen_test_duplicate_alternate_key.cob");
}

#[test]
fn run_control_flow() {
    let Some(output) = run_in_mars("codegen_test_control_flow.cob", "") else {
        return;
    };
    assert_eq!(
        output,
        "TOTAL=0015\nSHOW COBOL   \nSHOW COBOL   \nTOTAL=0039\nNEG=-005\nTWO\nCOB\nBIG\n"
    );
}

#[test]
fn run_prog001_divisoes() {
    let Some(output) = run_in_mars("prog001_divisoes.cob", "") else {
        return;
    };
    assert_eq!(output, "Hello world\nEnio Basso - 2\n");
}

#[test]
fn run_prog002_operacoes() {
    let Some(output) = run_in_mars("prog002_operacoes.cob", "") else {
        return;
    };
    assert!(output.contains("DIVIDE A BY 2 GIVING B REMAINDER C .-->\nA= 81 , B= 40 , C= 01\n"));
    assert!(output.ends_with("ON SIZE ERROR -->99\n"));
}

#[test]
fn run_prog003_calculadora() {
    let input = "1\ns\n10\n3.5\n1\np\n2\n3\n1\nd\n7\n2\n1\nu\n3\n10\n2\n";
    let Some(output) = run_in_mars("prog003_calculadora.cob", input) else {
        return;
    };
    let results: Vec<&str> = output
        .lines()
        .filter(|line| line.starts_with("Resultado:"))
        .collect();
    assert_eq!(
        results,
        [
            "Resultado:          13.50",
            "Resultado:           8.00",
            "Resultado:           3.50",
            "Resultado:           7.00"
        ]
    );
}

#[test]
fn run_prog004_folha_pgto() {
    let Some(output) = run_in_mars("prog004_folha_pgto.cob", "") else {
        return;
    };
    assert!(output.contains("SALARIO(IDX)=22222.22\nDPTO(IDX,1)=A2\n"));
    assert!(output.contains("'WHEN NOME(TID) = MARIA'\nTID=2\n"));
    assert!(output.ends_with(&format!(
        "JOSEA1111111A1A4{}FABIO3333333A2A3\n",
        "\0".repeat(16)
    )));
}

#[test]
fn run_search() {
    let Some(output) = run_in_mars("codegen_test_search.cob", "") else {
        return;
    };
    assert_eq!(output, "FOUND 2 1\nEND 4\n");
}

#[test]
fn run_inspect() {
    let Some(output) = run_in_mars("codegen_test_inspect.cob", "") else {
        return;
    };
    assert_eq!(
        output,
        "LEADING=05\nAFTER-MISSING=00\nFIRST=XYABAA\nREPLACE-LEADING=ZYABAA\nCONVERT=231B11\n"
    );
}

#[test]
fn run_inspect_multiple() {
    let Some(output) = run_in_mars("codegen_test_inspect_multiple.cob", "") else {
        return;
    };
    assert_eq!(
        output,
        "PRIORITY=XYZQAA\nONCE=BCCBBB\nREGION=QAABZZ\nSNAPSHOT=123456\n"
    );
}

#[test]
fn run_inspect_variable() {
    let Some(output) = run_in_mars("codegen_test_inspect_variable.cob", "") else {
        return;
    };
    assert_eq!(
        output,
        "TALLY=2\nAFTER=4\nMULTIPLE=XYXYZA\nSINGLE=XBXBBX\nCONVERT=XYXYYX\n"
    );
}

#[test]
fn run_inspect_invalid() {
    for input in [
        "1\n0\n1\n",
        "1\n5\n1\n",
        "0\n1\n1\n",
        "4\n2\n2\n",
        "1\n2\n1\n",
    ] {
        let Some(output) = run_in_mars("codegen_test_inspect_invalid.cob", input) else {
            return;
        };
        assert_eq!(
            output,
            "Invalid INSPECT operand length or reference modification\n"
        );
    }
}

#[test]
fn run_wide_expression() {
    let Some(output) = run_in_mars("codegen_test_wide_expression.cob", "") else {
        return;
    };
    assert_eq!(
        output,
        "PRODUCT=-001851851827.68\nEXACT=+000000000001.00\n\
         FRACTIONS=+000000000001.00\nSIGNS=+000000000001.00\n\
         QUOTIENT=+000493827156.04\nNEGATIVE-DIVISOR=+000617283944.56\n\
         ALIASED=+001234567890.00\nDivision by zero in wide expression\n"
    );
}

#[test]
fn run_wide_editing() {
    let Some(output) = run_in_mars("codegen_test_wide_editing.cob", "") else {
        return;
    };
    assert_eq!(
        output,
        format!(
            "WIDE=[-{}12345678901234567890.00]!\nNARROW=[{}42.00]!\nLARGE-NARROW=[{}42]!\n",
            " ".repeat(13),
            " ".repeat(32),
            " ".repeat(36)
        )
    );
}

#[test]
fn wide_expression_precision_limit() {
    let (_, allowed) = compile_with_diagnostics("codegen_test_wide_precision_limit.cob");
    assert!(!allowed.iter().any(|d| d.is_error()), "{allowed:?}");
    let (_, exceeded) = compile_with_diagnostics("codegen_test_wide_precision_exceeded.cob");
    assert!(
        exceeded.iter().any(|d| {
            d.code == "cobol::codegen::unsupported"
                && d.message
                    .contains("wide expression exceeds 512 digit precision")
        }),
        "{exceeded:?}"
    );
}

#[test]
fn run_prog005_strings() {
    let Some(output) = run_in_mars("prog005_strings.cob", "") else {
        return;
    };
    assert!(output.contains("CONT=03 - FOR ALL 'L'\n"));
    assert!(output.contains("CONT=09 - AFTER INITIAL ' '\n"));
    assert!(output.contains("SAUX=' GOOD-DAY      ' - HOLA-DAY TO GOOD-DAY'\n"));
    assert!(output.contains("SAUX='hello world    ' - CONVERTING'\n"));
    assert!(output.ends_with("SAUX='FFFFFFFFFFFFFFF' - REPLACING \n"));
}

#[test]
fn run_prog006_files() {
    let dir = std::env::temp_dir().join(format!(
        "cobol-codegen-prog006-{}-{}",
        std::process::id(),
        std::time::SystemTime::now()
            .duration_since(std::time::UNIX_EPOCH)
            .expect("system clock before epoch")
            .as_nanos()
    ));
    std::fs::create_dir(&dir).expect("cannot create test directory");
    let output = run_in_mars_in_dir("prog006_files.cob", "", Some(&dir));
    let file = dir.join("DADOS.TXT");
    let bytes = if output.is_some() {
        Some(std::fs::read(&file).expect("cannot read output file"))
    } else {
        None
    };
    if bytes.is_some() {
        std::fs::remove_file(&file).expect("cannot remove output file");
    }
    std::fs::remove_dir(&dir).expect("cannot remove test directory");
    let Some(output) = output else { return };
    assert!(output.contains("TRABALHADOR(IDX)=MARIA2222222A2  \n"));
    assert_eq!(
        bytes.expect("Mars produced output"),
        b"00001JOSEA     000001111111A1A4\
          00002MARIA     000002222222A2  \
          00003FABIO     000003333333A2A3"
    );
}

#[test]
fn run_file_status() {
    let dir = std::env::temp_dir().join(format!(
        "cobol-codegen-file-status-{}-{}",
        std::process::id(),
        std::time::SystemTime::now()
            .duration_since(std::time::UNIX_EPOCH)
            .expect("system clock before epoch")
            .as_nanos()
    ));
    std::fs::create_dir(&dir).expect("cannot create test directory");
    let output = run_in_mars_in_dir("codegen_test_file_status.cob", "", Some(&dir));
    let bytes = if output.is_some() {
        let path = dir.join("STATUS.TXT");
        let bytes = std::fs::read(&path).expect("cannot read output file");
        std::fs::remove_file(&path).expect("cannot remove output file");
        Some(bytes)
    } else {
        None
    };
    std::fs::remove_dir(&dir).expect("cannot remove test directory");
    let Some(output) = output else { return };
    assert_eq!(
        output,
        "OPEN=00\nOPEN-AGAIN=41\nWRITE=00\nCLOSE=00\nCLOSE-AGAIN=42\nMISSING=35\n"
    );
    assert_eq!(bytes.as_deref(), Some(&b"ABC"[..]));
}

#[test]
fn run_file_read() {
    let dir = std::env::temp_dir().join(format!(
        "cobol-codegen-file-read-{}-{}",
        std::process::id(),
        std::time::SystemTime::now()
            .duration_since(std::time::UNIX_EPOCH)
            .expect("system clock before epoch")
            .as_nanos()
    ));
    std::fs::create_dir(&dir).expect("cannot create test directory");
    let output = run_in_mars_in_dir("codegen_test_file_read.cob", "", Some(&dir));
    if output.is_some() {
        std::fs::remove_file(dir.join("READ.TXT")).expect("cannot remove output file");
    }
    std::fs::remove_dir(&dir).expect("cannot remove test directory");
    let Some(output) = output else { return };
    assert_eq!(output, "BAD-WRITE=48\nREAD=ABC\nSTATUS=00\nEND=10\n");
}

#[test]
fn run_initialize() {
    let Some(output) = run_in_mars("codegen_test_initialize.cob", "") else {
        return;
    };
    assert_eq!(output, "ALL=   00Q   00Q\nONE=   00Q   00X\nEDIT=   0\n");
}

#[test]
fn run_divide_into() {
    let Some(output) = run_in_mars("codegen_test_divide_into.cob", "") else {
        return;
    };
    assert_eq!(output, "RESULT=01,04\nSIZE ERROR\nAFTER=04\nGIVING=04\n");
}

#[test]
fn run_indexed_file() {
    let dir = std::env::temp_dir().join(format!(
        "cobol-codegen-indexed-{}-{}",
        std::process::id(),
        std::time::SystemTime::now()
            .duration_since(std::time::UNIX_EPOCH)
            .expect("system clock before epoch")
            .as_nanos()
    ));
    std::fs::create_dir(&dir).expect("cannot create test directory");
    let output = run_in_mars_in_dir("codegen_test_indexed_file.cob", "", Some(&dir));
    let bytes = if output.is_some() {
        let path = dir.join("INDEX.DAT");
        let bytes = std::fs::read(&path).expect("cannot read indexed file");
        std::fs::remove_file(&path).expect("cannot remove indexed file");
        Some(bytes)
    } else {
        None
    };
    std::fs::remove_dir(&dir).expect("cannot remove test directory");
    let Some(output) = output else { return };
    assert_eq!(
        output,
        "DUP-ID=22\nDUP-NAME=22\nFOUND=02DEF\nSTART=00\n\
         NEXT=02DEF\nNEXT=03GHI\nEND=10\nLESS=02DEF\n\
         MISSING=23\nALTERNATE=01ABC\n"
    );
    assert_eq!(bytes.as_deref(), Some(&b"01ABC02DEF03GHI"[..]));
}

#[test]
fn run_signed_indexed_key() {
    let dir = std::env::temp_dir().join(format!(
        "cobol-codegen-signed-indexed-{}-{}",
        std::process::id(),
        std::time::SystemTime::now()
            .duration_since(std::time::UNIX_EPOCH)
            .expect("system clock before epoch")
            .as_nanos()
    ));
    std::fs::create_dir(&dir).expect("cannot create test directory");
    let output = run_in_mars_in_dir("codegen_test_signed_indexed_key.cob", "", Some(&dir));
    if output.is_some() {
        std::fs::remove_file(dir.join("SIGNED.DAT")).expect("cannot remove indexed file");
    }
    std::fs::remove_dir(&dir).expect("cannot remove test directory");
    let Some(output) = output else { return };
    assert_eq!(
        output,
        "ALT-DUP=02\nZERO-DUP=22\nORDER=-10\nORDER=-02\nORDER=+00\n\
         ORDER=+01\nEND=10\nGREATER=+00\nLESS-EQUAL=-02\n\
         ALT=-02:02\nALT-NEXT=+01:00\n"
    );
}

#[test]
fn run_write_advancing() {
    let dir = std::env::temp_dir().join(format!(
        "cobol-codegen-advancing-{}-{}",
        std::process::id(),
        std::time::SystemTime::now()
            .duration_since(std::time::UNIX_EPOCH)
            .expect("system clock before epoch")
            .as_nanos()
    ));
    std::fs::create_dir(&dir).expect("cannot create test directory");
    let output = run_in_mars_in_dir("codegen_test_write_advancing.cob", "", Some(&dir));
    let bytes = if output.is_some() {
        let path = dir.join("ADVANCE.DAT");
        let bytes = std::fs::read(&path).expect("cannot read output file");
        std::fs::remove_file(&path).expect("cannot remove output file");
        Some(bytes)
    } else {
        None
    };
    std::fs::remove_dir(&dir).expect("cannot remove test directory");
    let Some(output) = output else { return };
    assert_eq!(output, "STATUS=00\nINVALID=30\nINVALID-BEFORE=30\n");
    assert_eq!(bytes.as_deref(), Some(&b"\n\nONE1TWO2\x0c\nEND3ZERO"[..]));
}

#[test]
fn run_duplicate_alternate_key() {
    let dir = std::env::temp_dir().join(format!(
        "cobol-codegen-duplicate-key-{}-{}",
        std::process::id(),
        std::time::SystemTime::now()
            .duration_since(std::time::UNIX_EPOCH)
            .expect("system clock before epoch")
            .as_nanos()
    ));
    std::fs::create_dir(&dir).expect("cannot create test directory");
    let output = run_in_mars_in_dir("codegen_test_duplicate_alternate_key.cob", "", Some(&dir));
    let bytes = if output.is_some() {
        let path = dir.join("INDEX.DAT");
        let bytes = std::fs::read(&path).expect("cannot read indexed file");
        std::fs::remove_file(&path).expect("cannot remove indexed file");
        Some(bytes)
    } else {
        None
    };
    std::fs::remove_dir(&dir).expect("cannot remove test directory");
    let Some(output) = output else { return };
    assert_eq!(
        output,
        "FIRST-WRITE=00\nDUP-WRITE=02\nTHIRD-WRITE=02\nDUP-PRIMARY=22\n\
         KEY=03ABC:02\nNEXT=01ABC:02\nNEXT=04ABC:00\nNEXT=02DEF:00\n\
         END=10\nSTART=03ABC:02\nREOPEN-WRITE=02\n"
    );
    assert_eq!(bytes.as_deref(), Some(&b"03ABC01ABC02DEF04ABC05ABC"[..]));
}

#[test]
fn run_wide_move() {
    let Some(output) = run_in_mars(
        "codegen_test_wide_move.cob",
        "9876543210\n12345678.91\n-8765432109\n",
    ) else {
        return;
    };
    assert_eq!(
        output,
        "LARGE=1234567890\nDECIMAL=34567890.00\n\
         TRUNCATED=0034567890\nSIGNED=-001234567890\n\
         EDITED-NEGATIVE=-1234567890.00\nEDITED-LARGE= 9876543210.00\n\
         UNSIGNED=1234567890\n\
         LARGE-EQUAL\nNEGATIVE-LESS\nDECIMAL-EQUAL\nZERO-EQUAL\n\
         INCREMENT=2147483648\nOVERFLOW\nPRESERVED=9999999999\n\
         INPUT=9876543210,12345678.91,-8765432109\n"
    );
}

#[test]
fn run_wide_add_subtract() {
    let Some(output) = run_in_mars("codegen_test_wide_add_subtract.cob", "") else {
        return;
    };
    assert_eq!(
        output,
        "ADD=+100000000000.01\nSUBTRACT=-000000000000.99\n\
         NEGATIVE=-000000000001.01\nCOMPUTE=+123456789011.31\n\
         ZERO=+000000000000.00\nPRODUCT=-003086419725.30\n\
         QUOTIENT=-000493827156.04\nREMAINDER=-000000000000.02\nDIVIDE-ZERO\n\
         QUOTIENT-PRESERVED=-000493827156.04\n\
         QUOTIENT-SMALL-DIVISOR=+000000010000.00\n\
         INTO=+000000000001.00,+000000000004.00\n\
         PRODUCT-NARROW=+009999800001.00\nPRODUCT-OVERFLOW\n\
         PRODUCT-PRESERVED=+009999800001.00\n\
         OVERFLOW\nPRESERVED=+999999999999.99\n\
         SMALL-OVERFLOW\nSMALL=55\n"
    );
}

#[test]
fn run_prog007_loja() {
    let dir = std::env::temp_dir().join(format!(
        "cobol-codegen-prog007-{}-{}",
        std::process::id(),
        std::time::SystemTime::now()
            .duration_since(std::time::UNIX_EPOCH)
            .expect("system clock before epoch")
            .as_nanos()
    ));
    std::fs::create_dir(&dir).expect("cannot create test directory");
    let key = dir.join("PROG10-001.KEY");
    let data = dir.join("PROG10-001.DAT");
    // First run: no files exist, so both are created (status 35 path).
    let first = run_in_mars_in_dir(
        "prog007_loja.cob",
        "1\nPEN\n12.34\n2\nA PEN\n4\n1\n5\n",
        Some(&dir),
    );
    let first_key = std::fs::read(&key).ok();
    // Second run: the persisted key gives the next product PID 2.
    let second = run_in_mars_in_dir(
        "prog007_loja.cob",
        "1\nPENCIL\n1.5\n4\nA PENCIL\n4\n1\n4\n2\n5\n",
        Some(&dir),
    );
    let second_key = std::fs::read(&key).ok();
    let bytes = std::fs::read(&data).ok();
    let _ = std::fs::remove_file(&data);
    let _ = std::fs::remove_file(&key);
    std::fs::remove_dir(&dir).expect("cannot remove test directory");
    let (Some(first), Some(second)) = (first, second) else {
        return;
    };
    assert!(
        first.contains("PROG10-001.KEY NOT FOUND - CREATING NEW"),
        "{first}"
    );
    assert!(
        first.contains("PROG10-001.DAT NOT FOUND - CREATING NEW"),
        "{first}"
    );
    assert!(first.contains("PRODUTO ARMAZENADO"), "{first}");
    assert!(first.contains("NOME: PEN"), "{first}");
    assert!(first.contains("VALOR: 0000000012.34"), "{first}");
    assert!(first.contains("QUANTIDADE: 0000000002.00"), "{first}");
    assert!(first.contains("DESCRICAO: A PEN"), "{first}");
    assert!(!first.contains("ERRO"), "{first}");
    assert!(first.ends_with("BYE\n"), "{first}");
    assert_eq!(first_key.as_deref(), Some(&b"0000000001"[..]));
    assert!(second.contains("PROG10-001.KEY FOUND"), "{second}");
    assert!(second.contains("PROG10-001.DAT FOUND"), "{second}");
    assert!(!second.contains("JAH EXISTE"), "{second}");
    assert!(second.contains("WS-ULTIMO-PID --> 0000000002"), "{second}");
    assert!(second.contains("NOME: PEN"), "{second}");
    assert!(second.contains("VALOR: 0000000012.34"), "{second}");
    assert!(second.contains("DESCRICAO: A PENCIL"), "{second}");
    assert!(!second.contains("ERRO"), "{second}");
    assert!(second.ends_with("BYE\n"), "{second}");
    assert_eq!(second_key.as_deref(), Some(&b"0000000002"[..]));
    assert_eq!(
        bytes.as_deref(),
        Some(
            &b"0000000001PEN       000000001234000000000200A PEN               \
               0000000002PENCIL    000000000150000000000400A PENCIL            "[..]
        )
    );
}

#[test]
fn run_search_all() {
    let Some(output) = run_in_mars("codegen_test_search_all.cob", "") else {
        return;
    };
    assert_eq!(output, "FOUND=2\nMISSING\n");
}

#[test]
fn run_search_all_subscript() {
    let Some(output) = run_in_mars("codegen_test_search_all_subscript.cob", "") else {
        return;
    };
    assert_eq!(output, "FOUND=2\n");
}

#[test]
fn run_relative_file() {
    let dir = std::env::temp_dir().join(format!(
        "cobol-codegen-relative-{}-{}",
        std::process::id(),
        std::time::SystemTime::now()
            .duration_since(std::time::UNIX_EPOCH)
            .expect("system clock before epoch")
            .as_nanos()
    ));
    std::fs::create_dir(&dir).expect("cannot create test directory");
    let output = run_in_mars_in_dir("codegen_test_relative_file.cob", "", Some(&dir));
    let bytes = if output.is_some() {
        let path = dir.join("RELATIVE.DAT");
        let bytes = std::fs::read(&path).expect("cannot read relative file");
        std::fs::remove_file(path).expect("cannot remove relative file");
        Some(bytes)
    } else {
        None
    };
    std::fs::remove_dir(&dir).expect("cannot remove test directory");
    let Some(output) = output else { return };
    assert_eq!(output, "READ=ONE\nREAD=TWO\nEND\nSTATUS=10\n");
    assert_eq!(bytes.as_deref(), Some(&b"ONETWO"[..]));
}

#[test]
fn run_relative_random() {
    let dir = std::env::temp_dir().join(format!(
        "cobol-codegen-relative-random-{}-{}",
        std::process::id(),
        std::time::SystemTime::now()
            .duration_since(std::time::UNIX_EPOCH)
            .expect("system clock before epoch")
            .as_nanos()
    ));
    std::fs::create_dir(&dir).expect("cannot create test directory");
    let output = run_in_mars_in_dir("codegen_test_relative_random.cob", "", Some(&dir));
    let bytes = if output.is_some() {
        let path = dir.join("RELATIVE-RANDOM.DAT");
        let bytes = std::fs::read(&path).expect("cannot read relative file");
        std::fs::remove_file(path).expect("cannot remove relative file");
        Some(bytes)
    } else {
        None
    };
    std::fs::remove_dir(&dir).expect("cannot remove test directory");
    let Some(output) = output else { return };
    assert_eq!(bytes.as_deref(), Some(&b"ONETWO"[..]));
    assert_eq!(output, "NEXT=ONE\nREAD=TWO\nMISSING\nSTATUS=23\n");
}

#[test]
fn run_indexed_write_advancing() {
    let dir = std::env::temp_dir().join(format!(
        "cobol-codegen-indexed-advancing-{}-{}",
        std::process::id(),
        std::time::SystemTime::now()
            .duration_since(std::time::UNIX_EPOCH)
            .expect("system clock before epoch")
            .as_nanos()
    ));
    std::fs::create_dir(&dir).expect("cannot create test directory");
    let output = run_in_mars_in_dir("codegen_test_indexed_write_advancing.cob", "", Some(&dir));
    let bytes = if output.is_some() {
        let path = dir.join("INDEX-ADVANCE.DAT");
        let bytes = std::fs::read(&path).expect("cannot read indexed file");
        std::fs::remove_file(path).expect("cannot remove indexed file");
        Some(bytes)
    } else {
        None
    };
    std::fs::remove_dir(&dir).expect("cannot remove test directory");
    let Some(output) = output else { return };
    assert_eq!(output, "");
    assert_eq!(bytes.as_deref(), Some(&b"\n1A2B\n"[..]));
}

#[test]
fn run_wide_power() {
    let Some(output) = run_in_mars("codegen_test_wide_power.cob", "") else {
        return;
    };
    let result = 123456_i64.pow(3);
    assert_eq!(output, format!("POWER=+{result:036}\n"));
}

#[test]
fn run_text_to_numeric() {
    let Some(output) = run_in_mars("codegen_test_text_to_numeric.cob", "") else {
        return;
    };
    assert_eq!(
        output,
        "NUMBER=-00123.45\nWIDE=+123456789012.34\nEDIT=[$123.45]\n"
    );
}

#[test]
fn run_condition_names() {
    let Some(output) = run_in_mars("codegen_test_condition_names.cob", "") else {
        return;
    };
    assert_eq!(
        output,
        "ACTIVE\nNOT CLOSED\nCLOSED\nPASS\nOR CONDITION\nSET 1\nSET 3\n\
         CLOSED PASS\nX NOT PERFECT\n"
    );
}

#[test]
fn run_string_unstring() {
    let Some(output) = run_in_mars("codegen_test_string_unstring.cob", "") else {
        return;
    };
    assert_eq!(
        output,
        "[JOHN, SMITH         ]\nSTRING OVERFLOW\n[ABCDEF] 07\nUNSTRING OVERFLOW\n\
         012|AB  |  |02\nCD  |    |04\nUNSTRING OVERFLOW 11\n"
    );
}

#[test]
fn run_procedure_sections() {
    let Some(output) = run_in_mars("codegen_test_procedure_sections.cob", "") else {
        return;
    };
    assert_eq!(
        output,
        "WORK ONE\nWORK TWO\nWORK ONE\nWORK TWO\nLAST\nLAST\nLAST\nCOUNT 3\nDONE\n"
    );
}
#[test]
fn run_computed_move() {
    let Some(output) = run_in_mars("codegen_test_computed_move.cob", "") else {
        return;
    };
    assert_eq!(
        output,
        "ADD=7           \nDIVIDE=3.5000      \nNEGATIVE=-3          \n"
    );
}

#[test]
fn test_direct_procedure() {
    test_codegen_golden("codegen_test_direct_procedure.cob");
}

#[test]
fn run_direct_procedure() {
    let Some(output) = run_in_mars("codegen_test_direct_procedure.cob", "") else {
        return;
    };
    assert_eq!(
        output,
        "OK-12!\nEQ-OK\nCMP-OK\nIN-SEC\nSEC-EXIT\nIN-SEC\nSEC-EXIT\n"
    );
}

#[test]
fn test_line_sequential() {
    test_codegen_golden("codegen_test_line_sequential.cob");
}

#[test]
fn run_line_sequential() {
    let dir = std::env::temp_dir().join(format!(
        "cobol-codegen-line-seq-{}-{}",
        std::process::id(),
        std::time::SystemTime::now()
            .duration_since(std::time::UNIX_EPOCH)
            .expect("system clock before epoch")
            .as_nanos()
    ));
    std::fs::create_dir(&dir).expect("cannot create test directory");
    let output = run_in_mars_in_dir("codegen_test_line_sequential.cob", "", Some(&dir));
    let bytes = if output.is_some() {
        let path = dir.join("LINES.TXT");
        let bytes = std::fs::read(&path).expect("cannot read line sequential file");
        std::fs::remove_file(path).expect("cannot remove line sequential file");
        Some(bytes)
    } else {
        None
    };
    std::fs::remove_dir(&dir).expect("cannot remove test directory");
    let Some(output) = output else { return };
    assert_eq!(output, "[ALPHA   ]\n[BETA    ]\n[GAMMA 12]\nEOF=10\n");
    assert_eq!(
        bytes.as_deref(),
        Some(&b"ALPHA   \nBETA    \nGAMMA 12\n"[..])
    );
}

#[test]
fn test_wave2() {
    test_codegen_golden("codegen_test_wave2.cob");
}

#[test]
fn run_wave2() {
    let Some(output) = run_in_mars("codegen_test_wave2.cob", "") else {
        return;
    };
    assert_eq!(
        output,
        "-----\n05.37\n012\nPAREN-THEN\nNUM-OK\nALPHA-OK\nSET88=Y\nLEN=5\nLENOF=4\nLOOP=1\nLOOP=3\nINIT=*   |009\n"
    );
}

#[test]
fn test_call_subprogram() {
    insta::assert_snapshot!(
        "codegen_test_call_main.cob",
        compile_linked("codegen_test_call_main.cob")
    );
}

#[test]
fn run_call_subprogram() {
    let Some(output) = run_linked_in_mars("codegen_test_call_main.cob", "") else {
        return;
    };
    assert_eq!(output, "TEXT=UPDATE\nVAL=015\nKEEP=KEEP\nRET=042\nRC=42\n");
}

#[test]
fn test_accept_datetime() {
    test_codegen_golden("codegen_test_accept_datetime.cob");
}

#[test]
fn run_accept_datetime() {
    let Some(output) = run_in_mars("codegen_test_accept_datetime.cob", "") else {
        return;
    };
    let lines: Vec<&str> = output.lines().collect();
    assert_eq!(lines.len(), 6, "unexpected lines: {lines:?}");

    let d6 = lines[0].strip_prefix("D6=").expect("D6=");
    assert_eq!(d6.len(), 6);
    assert!(d6.bytes().all(|b| b.is_ascii_digit()));

    let d8 = lines[1].strip_prefix("D8=").expect("D8=");
    assert_eq!(d8.len(), 8);
    assert!(d8.bytes().all(|b| b.is_ascii_digit()));
    let yyyy: u32 = d8[0..4].parse().unwrap();
    let mm: u32 = d8[4..6].parse().unwrap();
    let dd: u32 = d8[6..8].parse().unwrap();
    assert!((2020..=2100).contains(&yyyy), "year={yyyy}");
    assert!((1..=12).contains(&mm), "month={mm}");
    assert!((1..=31).contains(&dd), "day={dd}");
    assert_eq!(d6, &d8[2..8]);

    let day5 = lines[2].strip_prefix("DAY5=").expect("DAY5=");
    assert_eq!(day5.len(), 5);
    assert!(day5.bytes().all(|b| b.is_ascii_digit()));

    let day7 = lines[3].strip_prefix("DAY7=").expect("DAY7=");
    assert_eq!(day7.len(), 7);
    assert!(day7.bytes().all(|b| b.is_ascii_digit()));
    let ddd: u32 = day7[4..7].parse().unwrap();
    assert!((1..=366).contains(&ddd), "ddd={ddd}");
    assert_eq!(day5, &day7[2..7]);

    let dow = lines[4].strip_prefix("DOW=").expect("DOW=");
    let dow_num: u32 = dow.parse().unwrap();
    assert!((1..=7).contains(&dow_num), "dow={dow_num}");

    let tm = lines[5].strip_prefix("TM=").expect("TM=");
    assert_eq!(tm.len(), 8);
    assert!(tm.bytes().all(|b| b.is_ascii_digit()));
    let hh: u32 = tm[0..2].parse().unwrap();
    let mi: u32 = tm[2..4].parse().unwrap();
    let ss: u32 = tm[4..6].parse().unwrap();
    let cc: u32 = tm[6..8].parse().unwrap();
    assert!(hh <= 23 && mi <= 59 && ss <= 59 && cc <= 99, "tm={tm}");
}

#[test]
fn test_wave4() {
    test_codegen_golden("codegen_test_wave4.cob");
}

#[test]
fn run_wave4() {
    let Some(output) = run_in_mars("codegen_test_wave4.cob", "") else {
        return;
    };
    assert_eq!(
        output,
        concat!(
            "X9=DESCRICAO\n",
            "MM=12\n",
            "REV=09\n",
            "ORD=066 MOD=002\n",
            "IOD=00145732|00000001\n",
            "R1=001.24\n",
            "R2=001.23\n",
            "WR=000000004.03\n",
            "WD=000000000.62\n",
            "CORR=Z12YES\n",
            "OVF=YES\n",
            "NOOVF=OK|15\n",
            "E1=MINOR\n",
            "E2=NOTNUM\n",
            "PARA=START\n",
        )
    );
}

fn compile_linked(file_name: &str) -> String {
    let root = PathBuf::from(env!("CARGO_MANIFEST_DIR"));
    let examples_dir = root.join("cobol-examples");
    let source = std::fs::read_to_string(examples_dir.join(file_name)).expect("cannot read source");
    let mut source_map = SourceMap::default();
    let loader = FsLoader {
        search_dirs: vec![examples_dir.clone()],
    };
    let mut diagnostics = Vec::new();
    let analyze_source = |map: &mut SourceMap, name: &str, text: String, diags: &mut Vec<_>| {
        let file_id = map.add_file(name, text);
        let (logical, pp) = preprocess(map, file_id, ReaderOptions::default(), &loader);
        diags.extend(pp);
        let (tokens, lx) = lex(&logical);
        diags.extend(lx);
        let (program, ps) = parse(tokens);
        diags.extend(ps);
        let (analyzed, sm) = analyze(&program);
        diags.extend(sm);
        analyzed
    };

    let main_analyzed = analyze_source(&mut source_map, file_name, source, &mut diagnostics);
    let mut subprograms = Vec::new();
    let mut visited = std::collections::HashSet::new();
    visited.insert(
        main_analyzed
            .program
            .identification_division
            .program_id
            .to_ascii_uppercase(),
    );
    let mut queue: std::collections::VecDeque<String> =
        collect_static_calls(&main_analyzed.program)
            .into_iter()
            .collect();
    while let Some(call_name) = queue.pop_front() {
        let upper = call_name.to_ascii_uppercase();
        if !visited.insert(upper.clone()) {
            continue;
        }
        let Some(sub_path) = find_subprogram(std::slice::from_ref(&examples_dir), &call_name)
        else {
            continue;
        };
        let sub_src = std::fs::read_to_string(&sub_path).expect("cannot read subprogram");
        let sub_analyzed = analyze_source(
            &mut source_map,
            &sub_path.display().to_string(),
            sub_src,
            &mut diagnostics,
        );
        for next in collect_static_calls(&sub_analyzed.program) {
            queue.push_back(next);
        }
        subprograms.push(Subprogram {
            call_name: upper,
            analyzed: sub_analyzed,
        });
    }

    let (assembly, cg_diags) = generate_with_subprograms(&main_analyzed, &subprograms);
    diagnostics.extend(cg_diags);
    assert!(
        !diagnostics.iter().any(|d| d.is_error()),
        "unexpected errors: {diagnostics:?}"
    );
    assembly
}

fn compile(file_name: &str) -> String {
    let (assembly, diagnostics) = compile_with_diagnostics(file_name);
    assert!(
        !diagnostics.iter().any(|d| d.is_error()),
        "unexpected errors: {diagnostics:?}"
    );
    assembly
}

fn compile_with_diagnostics(
    file_name: &str,
) -> (String, Vec<cobol_compiler::diagnostics::Diagnostic>) {
    let root = PathBuf::from(env!("CARGO_MANIFEST_DIR"));
    let source = std::fs::read_to_string(root.join("cobol-examples").join(file_name))
        .expect("cannot read source");
    let mut source_map = SourceMap::default();
    let file_id = source_map.add_file("test.cob", source);
    let loader = FsLoader {
        search_dirs: Vec::new(),
    };
    let (logical_text, mut diagnostics) =
        preprocess(&mut source_map, file_id, ReaderOptions::default(), &loader);
    let (tokens, lexer_diagnostics) = lex(&logical_text);
    diagnostics.extend(lexer_diagnostics);
    let (program, parser_diagnostics) = parse(tokens);
    diagnostics.extend(parser_diagnostics);
    let (analyzed, semantic_diagnostics) = analyze(&program);
    diagnostics.extend(semantic_diagnostics);
    let (assembly, codegen_diagnostics) = generate(&analyzed);
    diagnostics.extend(codegen_diagnostics);
    (assembly, diagnostics)
}

fn test_codegen_golden(file_name: &str) {
    insta::assert_snapshot!(file_name, compile(file_name));
}

/// Runs the compiled program under `Mars nc`. Returns `None` (skipping the
/// test) when Mars is not installed.
fn run_in_mars(file_name: &str, input: &str) -> Option<String> {
    run_in_mars_in_dir(file_name, input, None)
}

fn run_in_mars_in_dir(
    file_name: &str,
    input: &str,
    directory: Option<&std::path::Path>,
) -> Option<String> {
    run_asm_in_mars(&compile(file_name), file_name, input, directory)
}

fn run_linked_in_mars(file_name: &str, input: &str) -> Option<String> {
    run_asm_in_mars(&compile_linked(file_name), file_name, input, None)
}

fn run_asm_in_mars(
    assembly: &str,
    file_name: &str,
    input: &str,
    directory: Option<&std::path::Path>,
) -> Option<String> {
    let path = std::env::temp_dir().join(format!(
        "cobol-compiler-{}-{}.asm",
        std::process::id(),
        file_name
    ));
    std::fs::write(&path, assembly).expect("cannot write assembly");
    let mut java_tool_options = std::env::var("JAVA_TOOL_OPTIONS").unwrap_or_default();
    for flag in ["-Djava.awt.headless=true", "-Dapple.awt.UIElement=true"] {
        if !java_tool_options
            .split_whitespace()
            .any(|existing| existing == flag)
        {
            if !java_tool_options.is_empty() {
                java_tool_options.push(' ');
            }
            java_tool_options.push_str(flag);
        }
    }
    let mut command = Command::new("Mars");
    command
        .arg("nc")
        .arg(&path)
        .env("JAVA_TOOL_OPTIONS", java_tool_options)
        .stdin(Stdio::piped())
        .stdout(Stdio::piped())
        .stderr(Stdio::piped());
    if let Some(directory) = directory {
        command.current_dir(directory);
    }
    let child = command.spawn();
    let mut child = match child {
        Ok(child) => child,
        Err(error) if error.kind() == std::io::ErrorKind::NotFound => {
            std::fs::remove_file(&path).expect("cannot remove assembly");
            eprintln!("skipping: Mars not found on PATH");
            return None;
        }
        Err(error) => panic!("cannot start Mars: {error}"),
    };
    child
        .stdin
        .take()
        .expect("stdin is piped")
        .write_all(input.as_bytes())
        .expect("cannot write stdin");
    let result = child.wait_with_output().expect("Mars did not finish");
    let _ = std::fs::remove_file(&path);
    assert!(
        result.status.success(),
        "Mars failed: {}",
        String::from_utf8_lossy(&result.stderr)
    );
    // Mars prints one extra newline when the program terminates.
    let stdout = String::from_utf8_lossy(&result.stdout);
    Some(stdout.strip_suffix('\n').unwrap_or(&stdout).to_string())
}
