use std::fmt::Write as _;
use std::fs;
use std::io::Write as _;
use std::path::{Path, PathBuf};
use std::process::{Command, Output, Stdio};
use std::sync::OnceLock;
use std::sync::atomic::{AtomicUsize, Ordering};

use cobol_compiler::codegen::{Subprogram, c, collect_static_calls, find_subprogram};
use cobol_compiler::diagnostics::Diagnostic;
use cobol_compiler::lexer::lex;
use cobol_compiler::parser::parse;
use cobol_compiler::preprocess::{FsLoader, preprocess};
use cobol_compiler::semantic::analyze;
use cobol_compiler::source::{ReaderOptions, SourceMap};

static NEXT_DIRECTORY: AtomicUsize = AtomicUsize::new(0);
static RUNTIME_ARTIFACTS: OnceLock<(PathBuf, PathBuf)> = OnceLock::new();

struct TestDirectory(PathBuf);

impl TestDirectory {
    fn new() -> Self {
        loop {
            let id = NEXT_DIRECTORY.fetch_add(1, Ordering::Relaxed);
            let path =
                std::env::temp_dir().join(format!("cobol-codegen-c-{}-{id}", std::process::id()));
            match fs::create_dir(&path) {
                Ok(()) => return Self(path),
                Err(error) if error.kind() == std::io::ErrorKind::AlreadyExists => continue,
                Err(error) => panic!("cannot create test directory {}: {error}", path.display()),
            }
        }
    }

    fn path(&self) -> &Path {
        &self.0
    }
}

impl Drop for TestDirectory {
    fn drop(&mut self) {
        if let Err(error) = fs::remove_dir_all(&self.0) {
            eprintln!("cannot remove test directory {}: {error}", self.0.display());
        }
    }
}

fn examples_dir() -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR")).join("cobol-examples")
}

fn compiler() -> Command {
    Command::new(env!("CARGO_BIN_EXE_cobol-compiler"))
}

fn runtime_artifacts() -> &'static (PathBuf, PathBuf) {
    RUNTIME_ARTIFACTS.get_or_init(|| {
        let dir = Path::new(env!("CARGO_TARGET_TMPDIR"))
            .join(format!("cobol-c-rt-{}", std::process::id()));
        fs::create_dir_all(&dir).expect("cannot create C runtime build directory");
        let header_path = dir.join("cobol_runtime.h");
        let source_path = dir.join("cobol_runtime.c");
        let object_path = dir.join("cobol_runtime.o");
        fs::write(&header_path, c::RUNTIME_HEADER).expect("cannot write cobol_runtime.h");
        fs::write(
            &source_path,
            format!("#include \"cobol_runtime.h\"\n\n{}", c::RUNTIME_IMPL),
        )
        .expect("cannot write cobol_runtime.c");
        let output = Command::new("cc")
            .args([
                "-std=c11",
                "-pedantic-errors",
                "-Wall",
                "-Wextra",
                "-Werror",
                "-c",
            ])
            .arg(&source_path)
            .arg("-o")
            .arg(&object_path)
            .output()
            .expect("C compiler `cc` is required for C codegen tests");
        assert_success(&output);
        (dir, object_path)
    })
}

fn generated_c(name: &str) -> String {
    let output = compiler()
        .args(["compile", "--target", "c"])
        .arg(examples_dir().join(name))
        .output()
        .expect("cannot run COBOL compiler");
    assert_success(&output);
    String::from_utf8(output.stdout).expect("generated C should be UTF-8")
}

fn compile_c(directory: &TestDirectory, standalone_source: &str) -> PathBuf {
    let (rt_dir, rt_obj) = runtime_artifacts();
    let source_path = directory.path().join("program.c");
    let executable = directory.path().join("program");
    let program_body = c::strip_runtime(standalone_source);
    let source = format!("#include \"cobol_runtime.h\"\n\n{program_body}");
    fs::write(&source_path, source).expect("cannot write generated C");
    let output = Command::new("cc")
        .args([
            "-std=c11",
            "-pedantic-errors",
            "-Wall",
            "-Wextra",
            "-Werror",
            "-I",
        ])
        .arg(rt_dir)
        .arg(&source_path)
        .arg(rt_obj)
        .arg("-o")
        .arg(&executable)
        .output()
        .expect("C compiler `cc` is required for C codegen tests");
    assert_success(&output);
    executable
}

fn compile_c_standalone(directory: &TestDirectory, standalone_source: &str) -> PathBuf {
    let source_path = directory.path().join("standalone.c");
    let executable = directory.path().join("standalone");
    fs::write(&source_path, standalone_source).expect("cannot write standalone C");
    let output = Command::new("cc")
        .args([
            "-std=c11",
            "-pedantic-errors",
            "-Wall",
            "-Wextra",
            "-Werror",
        ])
        .arg(&source_path)
        .arg("-o")
        .arg(&executable)
        .output()
        .expect("C compiler `cc` is required for standalone check");
    assert_success(&output);
    executable
}

fn run(executable: &Path, directory: &TestDirectory, input: &[u8]) -> Output {
    let mut child = Command::new(executable)
        .current_dir(directory.path())
        .stdin(Stdio::piped())
        .stdout(Stdio::piped())
        .stderr(Stdio::piped())
        .spawn()
        .expect("cannot run generated program");
    child
        .stdin
        .take()
        .expect("missing program stdin")
        .write_all(input)
        .expect("cannot send program input");
    child.wait_with_output().expect("cannot wait for program")
}

fn assert_success(output: &Output) {
    assert!(
        output.status.success(),
        "command failed: {}\nstdout:\n{}\nstderr:\n{}",
        output.status,
        escaped(&output.stdout),
        escaped(&output.stderr)
    );
}

fn escaped(bytes: &[u8]) -> String {
    let mut result = String::new();
    for &byte in bytes {
        match byte {
            b'\n' => result.push('\n'),
            b'\\' => result.push_str("\\\\"),
            32..=126 => result.push(char::from(byte)),
            _ => write!(result, "\\x{byte:02x}").expect("writing to a string cannot fail"),
        }
    }
    result
}

fn snapshot_example(name: &str, source: &str, results: &[(&str, &[u8])]) {
    let body = c::strip_runtime(source);
    let mut snapshot = format!("GENERATED C:\n{body}");
    for (label, bytes) in results {
        writeln!(snapshot, "\n{label}:").expect("writing to a string cannot fail");
        snapshot.push_str(&escaped(bytes));
        snapshot.push('\n');
    }
    insta::assert_snapshot!(name, snapshot);
}

#[test]
fn test_prog001_divisoes() {
    let source = generated_c("prog001_divisoes.cob");
    let directory = TestDirectory::new();
    let executable = compile_c(&directory, &source);
    let output = run(&executable, &directory, b"");
    assert_success(&output);
    assert_eq!(output.stdout, b"Hello world\nEnio Basso - 2\n");

    let standalone = compile_c_standalone(&directory, &source);
    let standalone_out = run(&standalone, &directory, b"");
    assert_success(&standalone_out);
    assert_eq!(standalone_out.stdout, output.stdout);

    snapshot_example("prog001_divisoes", &source, &[("STDOUT", &output.stdout)]);
}

#[test]
fn test_prog002_operacoes() {
    let source = generated_c("prog002_operacoes.cob");
    let directory = TestDirectory::new();
    let executable = compile_c(&directory, &source);
    let output = run(&executable, &directory, b"");
    assert_success(&output);
    assert!(escaped(&output.stdout).contains("A= 81 , B= 40 , C= 01"));
    assert!(escaped(&output.stdout).contains("ON SIZE ERROR -->99"));
    snapshot_example("prog002_operacoes", &source, &[("STDOUT", &output.stdout)]);
}

#[test]
fn test_prog003_calculadora() {
    let source = generated_c("prog003_calculadora.cob");
    let directory = TestDirectory::new();
    let executable = compile_c(&directory, &source);
    let output = run(
        &executable,
        &directory,
        b"1\nS\n1.25\n2.50\n1\nU\n1.25\n2.50\n1\nM\n-1.25\n2\n\
          1\nD\n5\n2\n1\nP\n2\n0.5\n1\nP\n2\n-1\n2\n",
    );
    assert_success(&output);
    let text = escaped(&output.stdout);
    for value in ["3.75", "1.25", "-         2.50", "2.50", "1.41", "0.50"] {
        assert!(text.contains(value), "missing result {value}: {text}");
    }
    snapshot_example(
        "prog003_calculadora",
        &source,
        &[("STDOUT", &output.stdout)],
    );
}

#[test]
fn test_prog004_folha_pgto() {
    let source = generated_c("prog004_folha_pgto.cob");
    let directory = TestDirectory::new();
    let executable = compile_c(&directory, &source);
    let output = run(&executable, &directory, b"");
    assert_success(&output);
    assert!(output.stdout.contains(&0));
    assert!(escaped(&output.stdout).contains("TRABALHADOR(TID)=MARIA"));
    snapshot_example("prog004_folha_pgto", &source, &[("STDOUT", &output.stdout)]);
}

#[test]
fn test_prog005_strings() {
    let source = generated_c("prog005_strings.cob");
    let directory = TestDirectory::new();
    let executable = compile_c(&directory, &source);
    let output = run(&executable, &directory, b"");
    assert_success(&output);
    let text = escaped(&output.stdout);
    assert!(text.contains("CONT=15 - FOR CHARACTERS"));
    assert!(text.contains("SAUX='FFFFFFFFFFFFFFF'"));
    snapshot_example("prog005_strings", &source, &[("STDOUT", &output.stdout)]);
}

#[test]
fn test_prog006_files() {
    let source = generated_c("prog006_files.cob");
    let directory = TestDirectory::new();
    let executable = compile_c(&directory, &source);
    let output = run(&executable, &directory, b"");
    assert_success(&output);
    let file = fs::read(directory.path().join("DADOS.TXT")).expect("missing sequential file");
    assert_eq!(
        file,
        b"00001JOSEA     000001111111A1A4\
          00002MARIA     000002222222A2  \
          00003FABIO     000003333333A2A3"
    );
    snapshot_example(
        "prog006_files",
        &source,
        &[("STDOUT", &output.stdout), ("DADOS.TXT", &file)],
    );
}

#[test]
fn test_prog007_loja() {
    let source = generated_c("prog007_loja.cob");
    let directory = TestDirectory::new();
    let executable = compile_c(&directory, &source);
    let first = run(
        &executable,
        &directory,
        b"1\nAPPLE\n12.50\n3\nFRESH\n4\n1\n5\n",
    );
    assert_success(&first);
    assert!(escaped(&first.stdout).contains("NOME: APPLE"));
    let second = run(
        &executable,
        &directory,
        b"4\n1\n1\nPEAR\n2.75\n5\nSWEET\n5\n",
    );
    assert_success(&second);
    assert!(escaped(&second.stdout).contains("NOME: APPLE"));
    let data = fs::read(directory.path().join("PROG10-001.DAT")).expect("missing indexed file");
    let key = fs::read(directory.path().join("PROG10-001.KEY")).expect("missing key file");
    assert_eq!(
        data,
        b"0000000001APPLE     000000001250000000000300FRESH               \
          0000000002PEAR      000000000275000000000500SWEET               "
    );
    assert_eq!(key, b"0000000002");
    snapshot_example(
        "prog007_loja",
        &source,
        &[
            ("FIRST RUN", &first.stdout),
            ("SECOND RUN", &second.stdout),
            ("PROG10-001.DAT", &data),
            ("PROG10-001.KEY", &key),
        ],
    );
}

#[test]
fn test_numeric() {
    let source = generated_c("codegen_test_numeric.cob");
    let directory = TestDirectory::new();
    let executable = compile_c(&directory, &source);
    let output = run(&executable, &directory, b"");
    assert_success(&output);
    assert_eq!(
        output.stdout,
        b"SIGNED=-0000125\n\
          EDITED=-    1.25\n\
          SUM=     0.30\n\
          RATIONAL=     1.00\n\
          ROOT=     1.41\n\
          NEGATIVE-POWER=     0.50\n\
          SIZE=99\n\
          DIVZERO=42\n\
          QUOTIENT=03 REMAINDER=1\n"
    );
}

#[test]
fn test_qualified_names() {
    let source = generated_c("codegen_test_qualified_names.cob");
    let directory = TestDirectory::new();
    let executable = compile_c(&directory, &source);
    let output = run(&executable, &directory, b"");
    assert_success(&output);
    assert_eq!(output.stdout, b"QUALIFIED=034\nSUM=046\n");
}

#[test]
fn test_file_status() {
    let source = generated_c("codegen_c_test_file_status.cob");
    let directory = TestDirectory::new();
    let executable = compile_c(&directory, &source);
    let output = run(&executable, &directory, b"");
    assert_success(&output);
    assert_eq!(
        output.stdout,
        b"MISSING=35\nWRITE=00\nREAD-OUTPUT=47\nDUPLICATE=22\n\
          SIGNED=-02\nNOT-FOUND=23\n"
    );
    assert_eq!(
        fs::read(directory.path().join("status.dat")).unwrap(),
        b"01AA0rBB"
    );
}

#[test]
fn test_control_flow() {
    let source = generated_c("codegen_c_test_control_flow.cob");
    let directory = TestDirectory::new();
    let executable = compile_c(&directory, &source);
    let output = run(&executable, &directory, b"");
    assert_success(&output);
    assert_eq!(output.stdout, b"HIT\nANY\nDONE\n??/??=??'\n");
}

#[test]
fn test_move_overlap() {
    let source = generated_c("codegen_test_move_overlap.cob");
    let directory = TestDirectory::new();
    let executable = compile_c(&directory, &source);
    let output = run(&executable, &directory, b"");
    assert_success(&output);
    assert_eq!(output.stdout, b"IDX=3 TEXT=123\n");
}

#[test]
fn test_procedure_sections() {
    let source = generated_c("codegen_test_procedure_sections.cob");
    let directory = TestDirectory::new();
    let executable = compile_c(&directory, &source);
    let output = run(&executable, &directory, b"");
    assert_success(&output);
    assert_eq!(
        output.stdout,
        b"WORK ONE\nWORK TWO\nWORK ONE\nWORK TWO\nLAST\nLAST\nLAST\nCOUNT 3\nDONE\n"
    );
}

#[test]
fn test_direct_procedure() {
    let source = generated_c("codegen_test_direct_procedure.cob");
    let directory = TestDirectory::new();
    let executable = compile_c(&directory, &source);
    let output = run(&executable, &directory, b"");
    assert_success(&output);
    assert_eq!(
        output.stdout,
        b"OK-12!\nEQ-OK\nCMP-OK\nIN-SEC\nSEC-EXIT\nIN-SEC\nSEC-EXIT\n"
    );
}

#[test]
fn test_wave1_control_flow() {
    let source = generated_c("codegen_c_test_wave1.cob");
    let directory = TestDirectory::new();
    let executable = compile_c(&directory, &source);
    let output = run(&executable, &directory, b"");
    assert_success(&output);
    assert_eq!(
        output.stdout,
        b"T1=+0006\n\
          T2=+0032\n\
          T3=+0005\n\
          T4=+0004\n\
          T5=+0006\n\
          T6=+0021\n\
          T7=+0006\n\
          T8=+0006\n\
          THRU=+01\n\
          THRU=+02\n\
          THRU-B=+03\n\
          THRU=+03\n\
          THRU-B=+04\n\
          THRU=+04\n\
          THRU-B=+05\n\
          THRU=+10\n\
          THRU-B=+11\n\
          EARLY-1\n\
          EV1=ADULT\n\
          EV2=NOT-MINOR\n\
          EV3=MATCH\n\
          EV4=GE25\n\
          BYE\n"
    );
}

#[test]
fn test_control_flow_full() {
    let source = generated_c("codegen_test_control_flow.cob");
    let directory = TestDirectory::new();
    let executable = compile_c(&directory, &source);
    let output = run(&executable, &directory, b"");
    assert_success(&output);
    assert_eq!(
        output.stdout,
        b"TOTAL=0015\nSHOW COBOL   \nSHOW COBOL   \nTOTAL=0039\nNEG=-005\nTWO\nCOB\nBIG\n"
    );
}

#[test]
fn test_condition_names() {
    let source = generated_c("codegen_test_condition_names.cob");
    let directory = TestDirectory::new();
    let executable = compile_c(&directory, &source);
    let output = run(&executable, &directory, b"");
    assert_success(&output);
    assert_eq!(
        output.stdout,
        b"ACTIVE\nNOT CLOSED\nCLOSED\nPASS\nOR CONDITION\nSET 1\nSET 3\n\
          CLOSED PASS\nX NOT PERFECT\n"
    );
}

#[test]
fn test_initialize() {
    let source = generated_c("codegen_test_initialize.cob");
    let directory = TestDirectory::new();
    let executable = compile_c(&directory, &source);
    let output = run(&executable, &directory, b"");
    assert_success(&output);
    assert_eq!(
        output.stdout,
        b"ALL=   00Q   00Q\nONE=   00Q   00X\nEDIT=   0\n"
    );
}

#[test]
fn test_text_to_numeric() {
    let source = generated_c("codegen_test_text_to_numeric.cob");
    let directory = TestDirectory::new();
    let executable = compile_c(&directory, &source);
    let output = run(&executable, &directory, b"");
    assert_success(&output);
    assert_eq!(
        output.stdout,
        b"NUMBER=-0012345\nWIDE=+12345678901234\nEDIT=[$123.45]\n"
    );
}

#[test]
fn test_computed_move() {
    let source = generated_c("codegen_test_computed_move.cob");
    let directory = TestDirectory::new();
    let executable = compile_c(&directory, &source);
    let output = run(&executable, &directory, b"");
    assert_success(&output);
    assert_eq!(
        output.stdout,
        b"ADD=7           \nDIVIDE=3.5         \nNEGATIVE=-3          \n"
    );
}

#[test]
fn test_wide_editing() {
    let source = generated_c("codegen_test_wide_editing.cob");
    let directory = TestDirectory::new();
    let executable = compile_c(&directory, &source);
    let output = run(&executable, &directory, b"");
    assert_success(&output);
    let expected = format!(
        "WIDE=[-{}12345678901234567890.00]!\nNARROW=[{}42.00]!\nLARGE-NARROW=[{}42]!\n",
        " ".repeat(13),
        " ".repeat(32),
        " ".repeat(36)
    );
    assert_eq!(output.stdout, expected.as_bytes());
}

#[test]
fn test_wave2() {
    let source = generated_c("codegen_c_test_wave2.cob");
    let directory = TestDirectory::new();
    let executable = compile_c(&directory, &source);
    let output = run(&executable, &directory, b"");
    assert_success(&output);
    assert_eq!(
        output.stdout,
        b"REDEF=1240|12|40\n\
          GRP=XY12|XY|12\n\
          ALL=-----|ABABA\n\
          SET88=Y|OK \n\
          CLS1=OK\n\
          CLS2=OK\n\
          EVCLS=OK\n\
          RM1=BC|DEF\n\
          RM2=AQ DEF\n\
          INIT=*   |009|*   009!\n\
          CORR=Z12YES\n\
          FIG=OK\n\
          EVFIG=OK\n\
          CM=[ 1,234.56] ST=[*1,234.56]\n\
          FX=[$ 1,234.56] FC=[$1,234.56]\n\
          B=[12 34] Z=[4500] D=[07/12/2026]\n\
          FLT1=[  $5.25]\n\
          FLT2=[$123.45]\n\
          SGN1=[  +5] [  -5]\n\
          SGN2=[  -5] [   5]\n"
    );
}

#[test]
fn test_divide_into() {
    let source = generated_c("codegen_test_divide_into.cob");
    let directory = TestDirectory::new();
    let executable = compile_c(&directory, &source);
    let output = run(&executable, &directory, b"");
    assert_success(&output);
    assert_eq!(
        output.stdout,
        b"RESULT=01,04\nSIZE ERROR\nAFTER=04\nGIVING=04\n"
    );
}

#[test]
fn test_string_unstring() {
    let source = generated_c("codegen_test_string_unstring.cob");
    let directory = TestDirectory::new();
    let executable = compile_c(&directory, &source);
    let output = run(&executable, &directory, b"");
    assert_success(&output);
    assert_eq!(
        output.stdout,
        b"[JOHN, SMITH         ]\nSTRING OVERFLOW\n[ABCDEF] 07\nUNSTRING OVERFLOW\n\
          012|AB  |  |02\nCD  |    |04\nUNSTRING OVERFLOW 11\n"
    );
}

#[test]
fn test_search() {
    let source = generated_c("codegen_test_search.cob");
    let directory = TestDirectory::new();
    let executable = compile_c(&directory, &source);
    let output = run(&executable, &directory, b"");
    assert_success(&output);
    assert_eq!(output.stdout, b"FOUND 2 1\nEND 4\n");
}

#[test]
fn test_search_all() {
    let source = generated_c("codegen_test_search_all.cob");
    let directory = TestDirectory::new();
    let executable = compile_c(&directory, &source);
    let output = run(&executable, &directory, b"");
    assert_success(&output);
    assert_eq!(output.stdout, b"FOUND=2\nMISSING\n");
}

#[test]
fn test_search_all_subscript() {
    let source = generated_c("codegen_test_search_all_subscript.cob");
    let directory = TestDirectory::new();
    let executable = compile_c(&directory, &source);
    let output = run(&executable, &directory, b"");
    assert_success(&output);
    assert_eq!(output.stdout, b"FOUND=2\n");
}

#[test]
fn test_inspect_multiple() {
    let source = generated_c("codegen_test_inspect_multiple.cob");
    let directory = TestDirectory::new();
    let executable = compile_c(&directory, &source);
    let output = run(&executable, &directory, b"");
    assert_success(&output);
    assert_eq!(
        output.stdout,
        b"PRIORITY=XYZQAA\nONCE=BCCBBB\nREGION=QAABZZ\nSNAPSHOT=123456\n"
    );
}

#[test]
fn test_inspect_variable() {
    let source = generated_c("codegen_test_inspect_variable.cob");
    let directory = TestDirectory::new();
    let executable = compile_c(&directory, &source);
    let output = run(&executable, &directory, b"");
    assert_success(&output);
    assert_eq!(
        output.stdout,
        b"TALLY=2\nAFTER=4\nMULTIPLE=XYXYZA\nSINGLE=XBXBBX\nCONVERT=XYXYYX\n"
    );
}

#[test]
fn test_inspect_invalid() {
    let source = generated_c("codegen_test_inspect_invalid.cob");
    let directory = TestDirectory::new();
    let executable = compile_c(&directory, &source);
    for input in [
        &b"1\n0\n1\n"[..],
        &b"1\n5\n1\n"[..],
        &b"0\n1\n1\n"[..],
        &b"4\n2\n2\n"[..],
        &b"1\n2\n1\n"[..],
    ] {
        let output = run(&executable, &directory, input);
        assert!(!output.status.success(), "expected failure for {input:?}");
    }
}

#[test]
fn test_accept_datetime() {
    let source = generated_c("codegen_test_accept_datetime.cob");
    let directory = TestDirectory::new();
    let executable = compile_c(&directory, &source);
    let output = run(&executable, &directory, b"");
    assert_success(&output);
    let text = String::from_utf8(output.stdout).unwrap();
    let lines: Vec<&str> = text.lines().collect();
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
    assert!((2020..=2100).contains(&yyyy));
    assert!((1..=12).contains(&mm));
    assert!((1..=31).contains(&dd));
    assert_eq!(d6, &d8[2..]);

    let day5 = lines[2].strip_prefix("DAY5=").expect("DAY5=");
    assert_eq!(day5.len(), 5);
    let day7 = lines[3].strip_prefix("DAY7=").expect("DAY7=");
    assert_eq!(day7.len(), 7);
    assert_eq!(day5, &day7[2..]);
    let ddd: u32 = day7[4..7].parse().unwrap();
    assert!((1..=366).contains(&ddd));

    let dow = lines[4].strip_prefix("DOW=").expect("DOW=");
    assert_eq!(dow.len(), 1);
    assert!(("1"..="7").contains(&dow));

    let tm = lines[5].strip_prefix("TM=").expect("TM=");
    assert_eq!(tm.len(), 8);
    assert!(tm.bytes().all(|b| b.is_ascii_digit()));
}

#[test]
fn test_wave4_shared() {
    let source = generated_c("codegen_test_wave4.cob");
    let directory = TestDirectory::new();
    let executable = compile_c(&directory, &source);
    let output = run(&executable, &directory, b"");
    assert_success(&output);
    assert_eq!(
        output.stdout,
        concat!(
            "X9=DESCRICAO\n",
            "MM=12\n",
            "REV=09\n",
            "ORD=066 MOD=002\n",
            "IOD=00145732|00000001\n",
            "R1=00124\n",
            "R2=00123\n",
            "WR=00000000403\n",
            "WD=00000000062\n",
            "CORR=Z12YES\n",
            "OVF=YES\n",
            "NOOVF=OK|15\n",
            "E1=MINOR\n",
            "E2=NOTNUM\n",
            "PARA=START\n",
        )
        .as_bytes()
    );
}

#[test]
fn test_wave3() {
    let source = generated_c("codegen_c_test_wave3.cob");
    let directory = TestDirectory::new();
    let executable = compile_c(&directory, &source);
    let output = run(&executable, &directory, b"");
    assert_success(&output);
    assert_eq!(
        output.stdout,
        b"CMP-DZ=OK\n\
          CMP-OV=OK|00\n\
          CMP-POW=OK|09\n\
          SUB=OK|08\n\
          MUL=OK|16\n\
          DIV=OK|04\n\
          LOW=abcdef    \n\
          UP=ABCDEF\n\
          REV=fEdCbA\n\
          ORD=OK|6|06\n\
          MOD=+002 IOD=145732\n\
          UNSTR=012|000|034\n\
          DESC=3|B\n"
    );
}

#[test]
fn test_line_sequential() {
    let source = generated_c("codegen_test_line_sequential.cob");
    let directory = TestDirectory::new();
    let executable = compile_c(&directory, &source);
    let output = run(&executable, &directory, b"");
    assert_success(&output);
    assert_eq!(
        output.stdout,
        b"[ALPHA   ]\n[BETA    ]\n[GAMMA 12]\nEOF=10\n"
    );
    assert_eq!(
        fs::read(directory.path().join("LINES.TXT")).unwrap(),
        b"ALPHA   \nBETA    \nGAMMA 12\n"
    );
}

#[test]
fn test_write_advancing() {
    let source = generated_c("codegen_test_write_advancing.cob");
    let directory = TestDirectory::new();
    let executable = compile_c(&directory, &source);
    let output = run(&executable, &directory, b"");
    assert_success(&output);
    assert_eq!(output.stdout, b"STATUS=00\nINVALID=30\nINVALID-BEFORE=30\n");
    assert_eq!(
        fs::read(directory.path().join("ADVANCE.DAT")).unwrap(),
        b"\n\nONE1TWO2\x0c\nEND3ZERO"
    );
}

#[test]
fn test_indexed_write_advancing() {
    let source = generated_c("codegen_test_indexed_write_advancing.cob");
    let directory = TestDirectory::new();
    let executable = compile_c(&directory, &source);
    let output = run(&executable, &directory, b"");
    assert_success(&output);
    assert_eq!(output.stdout, b"");
    assert_eq!(
        fs::read(directory.path().join("INDEX-ADVANCE.DAT")).unwrap(),
        b"\n1A2B\n"
    );
}

#[test]
fn test_indexed_file() {
    let source = generated_c("codegen_test_indexed_file.cob");
    let directory = TestDirectory::new();
    let executable = compile_c(&directory, &source);
    let output = run(&executable, &directory, b"");
    assert_success(&output);
    assert_eq!(
        output.stdout,
        b"DUP-ID=22\nDUP-NAME=22\nFOUND=02DEF\nSTART=00\n\
          NEXT=02DEF\nNEXT=03GHI\nEND=10\nLESS=02DEF\n\
          MISSING=23\nALTERNATE=01ABC\n"
    );
    assert_eq!(
        fs::read(directory.path().join("INDEX.DAT")).unwrap(),
        b"01ABC02DEF03GHI"
    );
}

#[test]
fn test_duplicate_alternate_key() {
    let source = generated_c("codegen_test_duplicate_alternate_key.cob");
    let directory = TestDirectory::new();
    let executable = compile_c(&directory, &source);
    let output = run(&executable, &directory, b"");
    assert_success(&output);
    assert_eq!(
        output.stdout,
        b"FIRST-WRITE=00\nDUP-WRITE=02\nTHIRD-WRITE=02\nDUP-PRIMARY=22\n\
          KEY=03ABC:02\nNEXT=01ABC:02\nNEXT=04ABC:00\nNEXT=02DEF:00\n\
          END=10\nSTART=03ABC:02\nREOPEN-WRITE=02\n"
    );
    assert_eq!(
        fs::read(directory.path().join("INDEX.DAT")).unwrap(),
        b"03ABC01ABC02DEF04ABC05ABC"
    );
}

#[test]
fn test_signed_indexed_key() {
    let source = generated_c("codegen_test_signed_indexed_key.cob");
    let directory = TestDirectory::new();
    let executable = compile_c(&directory, &source);
    let output = run(&executable, &directory, b"");
    assert_success(&output);
    assert_eq!(
        output.stdout,
        b"ALT-DUP=02\nZERO-DUP=22\nORDER=-10\nORDER=-02\nORDER=+00\n\
          ORDER=+01\nEND=10\nGREATER=+00\nLESS-EQUAL=-02\n\
          ALT=-02:02\nALT-NEXT=+01:00\n"
    );
}

#[test]
fn test_relative_file() {
    let source = generated_c("codegen_test_relative_file.cob");
    let directory = TestDirectory::new();
    let executable = compile_c(&directory, &source);
    let output = run(&executable, &directory, b"");
    assert_success(&output);
    assert_eq!(output.stdout, b"READ=ONE\nREAD=TWO\nEND\nSTATUS=10\n");
    assert_eq!(
        fs::read(directory.path().join("RELATIVE.DAT")).unwrap(),
        b"ONETWO"
    );
}

#[test]
fn test_relative_random() {
    let source = generated_c("codegen_test_relative_random.cob");
    let directory = TestDirectory::new();
    let executable = compile_c(&directory, &source);
    let output = run(&executable, &directory, b"");
    assert_success(&output);
    assert_eq!(output.stdout, b"NEXT=ONE\nREAD=TWO\nMISSING\nSTATUS=23\n");
    assert_eq!(
        fs::read(directory.path().join("RELATIVE-RANDOM.DAT")).unwrap(),
        b"ONETWO"
    );
}

#[test]
fn test_indexed_sequential_and_duplicates_compile() {
    for fixture in [
        "codegen_test_file_duplicates.cob",
        "codegen_test_indexed_sequential.cob",
    ] {
        let source = generated_c(fixture);
        let directory = TestDirectory::new();
        let _executable = compile_c(&directory, &source);
    }
}

#[test]
fn test_call_subprogram() {
    let examples = examples_dir();
    let analyze_source = |file_name: &Path| {
        let source = fs::read_to_string(file_name).expect("cannot read source");
        let mut source_map = SourceMap::default();
        let file_id = source_map.add_file(file_name.display().to_string(), source);
        let loader = FsLoader {
            search_dirs: vec![examples.clone()],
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
            !diagnostics.iter().any(Diagnostic::is_error),
            "{diagnostics:?}"
        );
        analyzed
    };

    let main_analyzed = analyze_source(&examples.join("codegen_test_call_main.cob"));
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
        let Some(sub_path) = find_subprogram(std::slice::from_ref(&examples), &call_name) else {
            continue;
        };
        let sub_analyzed = analyze_source(&sub_path);
        for nested in collect_static_calls(&sub_analyzed.program) {
            queue.push_back(nested);
        }
        subprograms.push(Subprogram {
            call_name: upper,
            analyzed: sub_analyzed,
        });
    }

    let source = c::generate_with_subprograms(&main_analyzed, &subprograms).unwrap();
    let directory = TestDirectory::new();
    let executable = compile_c(&directory, &source);
    let output = run(&executable, &directory, b"");
    assert_success(&output);
    assert_eq!(
        output.stdout,
        b"TEXT=UPDATE\nVAL=015\nKEEP=KEEP\nRET=042\nRC=42\n"
    );

    let cli_output = compiler()
        .args(["compile", "--target", "c", "--run"])
        .arg(examples.join("codegen_test_call_main.cob"))
        .output()
        .unwrap();
    assert_success(&cli_output);
    assert_eq!(
        cli_output.stdout,
        b"TEXT=UPDATE\nVAL=015\nKEEP=KEEP\nRET=042\nRC=42\n"
    );
}

#[test]
fn test_standalone_linkage_compiles() {
    let source = generated_c("codegen_test_call_sub.cob");
    let directory = TestDirectory::new();
    let _executable = compile_c(&directory, &source);
}

#[test]
fn test_unimplemented_variants_are_diagnosed() {
    let (fixture, message) = (
        "codegen_test_failure.cob",
        "C code generation does not support this statement",
    );
    let output = compiler()
        .args(["compile", "--target", "c"])
        .arg(examples_dir().join(fixture))
        .output()
        .unwrap();
    assert!(!output.status.success(), "{fixture} unexpectedly succeeded");
    assert!(
        output.stdout.is_empty(),
        "{fixture} generated partial output"
    );
    let stderr = escaped(&output.stderr);
    assert!(
        stderr.contains("cobol::codegen::unsupported") && stderr.contains(message),
        "{fixture}: {stderr}"
    );

    let parsed = compiler()
        .arg("parse")
        .arg(examples_dir().join("codegen_test_file_duplicates.cob"))
        .output()
        .unwrap();
    assert_success(&parsed);
    assert!(escaped(&parsed.stdout).contains("alternate key: TEST-NAME WITH DUPLICATES"));
}

#[test]
fn test_codegen_c_failure() {
    let root = PathBuf::from(env!("CARGO_MANIFEST_DIR"));
    let relative_path = Path::new("cobol-examples/codegen_test_failure.cob");
    let source = fs::read_to_string(root.join(relative_path)).expect("cannot read source");
    let mut source_map = SourceMap::default();
    let file_id = source_map.add_file("codegen_test_failure.cob", source);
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

    let earlier_errors: Vec<&Diagnostic> = diagnostics.iter().filter(|d| d.is_error()).collect();
    assert!(
        earlier_errors.is_empty(),
        "fixture must reach code generation without earlier errors: {earlier_errors:?}"
    );

    let codegen_diagnostics = match c::generate(&analyzed) {
        Ok(_) => panic!("code generation unexpectedly succeeded"),
        Err(diagnostics) => diagnostics,
    };
    let mut snapshot = String::new();
    for diagnostic in &codegen_diagnostics {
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

    insta::assert_snapshot!("codegen_c_test_failure", snapshot);
}

#[test]
fn test_runtime_errors() {
    let directory = TestDirectory::new();
    let source = generated_c("codegen_test_file_error.cob");
    let executable = compile_c(&directory, &source);
    let output = run(&executable, &directory, b"");
    assert!(!output.status.success());
    assert!(escaped(&output.stderr).contains("file status 35"));

    let source = generated_c("prog003_calculadora.cob");
    let executable = compile_c(&directory, &source);
    let output = run(&executable, &directory, b"1\nP\n-4\n0.5\n");
    assert!(!output.status.success());
    assert!(escaped(&output.stderr).contains("fractional power of a negative value"));

    let source = generated_c("codegen_test_bounds.cob");
    let executable = compile_c(&directory, &source);
    let output = run(&executable, &directory, b"");
    assert!(!output.status.success());
    assert!(escaped(&output.stderr).contains("table subscript out of bounds"));
}

#[test]
fn test_cli_compile_c() {
    let directory = TestDirectory::new();
    let input = directory.path().join("input.cob");
    let output_path = directory.path().join("output.c");
    fs::copy(examples_dir().join("codegen_test_copy.cob"), &input).unwrap();

    let missing_copybook = compiler()
        .args(["compile", "--target", "c"])
        .arg(&input)
        .output()
        .unwrap();
    assert!(!missing_copybook.status.success());
    assert!(missing_copybook.stdout.is_empty());
    assert!(escaped(&missing_copybook.stderr).contains("cobol::preprocess::copybook_error"));

    let stdout = compiler()
        .args(["compile", "--target", "c"])
        .arg(&input)
        .arg("-I")
        .arg(examples_dir())
        .output()
        .unwrap();
    assert_success(&stdout);
    let file_output = compiler()
        .args(["compile", "--target", "c"])
        .arg(&input)
        .arg("-I")
        .arg(examples_dir())
        .arg("-o")
        .arg(&output_path)
        .output()
        .unwrap();
    assert_success(&file_output);
    assert!(file_output.stdout.is_empty());
    assert_eq!(fs::read(&output_path).unwrap(), stdout.stdout);

    fs::write(&output_path, vec![b'X'; stdout.stdout.len() + 16]).unwrap();
    let overwritten = compiler()
        .args(["compile", "--target", "c"])
        .arg(&input)
        .arg("-I")
        .arg(examples_dir())
        .arg("-o")
        .arg(&output_path)
        .output()
        .unwrap();
    assert_success(&overwritten);
    assert_eq!(fs::read(&output_path).unwrap(), stdout.stdout);

    #[cfg(unix)]
    {
        let null_output = compiler()
            .args(["compile", "--target", "c"])
            .arg(&input)
            .arg("-I")
            .arg(examples_dir())
            .arg("-o")
            .arg("/dev/null")
            .output()
            .unwrap();
        assert_success(&null_output);
    }

    let run_output = compiler()
        .args(["compile", "--target", "c", "--run"])
        .arg(&input)
        .arg("-I")
        .arg(examples_dir())
        .output()
        .unwrap();
    assert_success(&run_output);
    assert_eq!(run_output.stdout, b"COPIED\n");

    let debug = compiler()
        .args(["compile", "--target", "c"])
        .arg(&input)
        .arg("-I")
        .arg(examples_dir())
        .arg("--debug-lines")
        .output()
        .unwrap();
    assert_success(&debug);
    let executable = compile_c(&directory, &String::from_utf8(debug.stdout).unwrap());
    let output = run(&executable, &directory, b"");
    assert_success(&output);
    assert_eq!(output.stdout, b"DEBUG\nCOPIED\n");

    fs::write(&output_path, b"unchanged").unwrap();
    let unsupported = compiler()
        .args(["compile", "--target", "c"])
        .arg(examples_dir().join("codegen_test_failure.cob"))
        .arg("-o")
        .arg(&output_path)
        .output()
        .unwrap();
    assert!(!unsupported.status.success());
    assert!(unsupported.stdout.is_empty());
    assert!(escaped(&unsupported.stderr).contains("cobol::codegen::unsupported"));
    assert_eq!(fs::read(&output_path).unwrap(), b"unchanged");

    let semantic_error = compiler()
        .args(["compile", "--target", "c"])
        .arg(examples_dir().join("semantic_test_undefined_identifier.cob"))
        .arg("-o")
        .arg(&output_path)
        .output()
        .unwrap();
    assert!(!semantic_error.status.success());
    assert!(semantic_error.stdout.is_empty());
    assert!(escaped(&semantic_error.stderr).contains("cobol::semantic::undefined_identifier"));
    assert_eq!(fs::read(&output_path).unwrap(), b"unchanged");

    let warning = compiler()
        .args(["compile", "--target", "c"])
        .arg(examples_dir().join("prog005_strings.cob"))
        .output()
        .unwrap();
    assert_success(&warning);
    assert!(warning.stdout.starts_with(b"#include"));
    assert!(escaped(&warning.stderr).contains("cobol::lexer::underscore_in_identifier"));

    let original = fs::read(&input).unwrap();
    let collision = compiler()
        .args(["compile", "--target", "c"])
        .arg(&input)
        .arg("-I")
        .arg(examples_dir())
        .arg("-o")
        .arg(&input)
        .output()
        .unwrap();
    assert!(!collision.status.success());
    assert_eq!(fs::read(&input).unwrap(), original);

    let hard_link = directory.path().join("input-hard-link.cob");
    fs::hard_link(&input, &hard_link).unwrap();
    let collision = compiler()
        .args(["compile", "--target", "c"])
        .arg(&input)
        .arg("-I")
        .arg(examples_dir())
        .arg("-o")
        .arg(&hard_link)
        .output()
        .unwrap();
    assert!(!collision.status.success());
    assert!(escaped(&collision.stderr).contains("output file must differ from the COBOL input"));
    assert_eq!(fs::read(&input).unwrap(), original);

    #[cfg(unix)]
    {
        let symlink = directory.path().join("input-symlink.cob");
        std::os::unix::fs::symlink(&input, &symlink).unwrap();
        let collision = compiler()
            .args(["compile", "--target", "c"])
            .arg(&input)
            .arg("-I")
            .arg(examples_dir())
            .arg("-o")
            .arg(&symlink)
            .output()
            .unwrap();
        assert!(!collision.status.success());
        assert!(
            escaped(&collision.stderr).contains("output file must differ from the COBOL input")
        );
        assert_eq!(fs::read(&input).unwrap(), original);
    }
}
