use std::collections::{HashSet, VecDeque};
use std::fs;
use std::path::{Path, PathBuf};
use std::process::Command;
use std::sync::atomic::{AtomicUsize, Ordering};

use cobol_compiler::codegen::{Subprogram, c, collect_static_calls, find_subprogram, mips};
use cobol_compiler::diagnostics::Diagnostic;
use cobol_compiler::lexer::lex;
use cobol_compiler::parser::parse;
use cobol_compiler::preprocess::{FsLoader, preprocess};
use cobol_compiler::semantic::{AnalyzedProgram, analyze};
use cobol_compiler::source::{ReaderOptions, SourceMap};

const EXPECTED_PASSING: &[&str] = &[
    "BUSCA01A.cbl",
    "CAD0002A.cbl",
    "CAD0004A.cbl",
    "CAIXAREG.cbl",
    "CALCMD01.cbl",
    "GRAV001A.cbl",
    "LER0001A.cbl",
    "LER0002A.cbl",
    "LOGIN01A.cbl",
    "MINICALC.cbl",
    "PROG001A.cbl",
    "PROG003A.cbl",
    "PROG004A.cbl",
    "PROG005A.cbl",
    "PROG007A.cbl",
    "PROG008A.cbl",
    "PROG009A.cbl",
    "PROG011A.cbl",
    "PROG012A.cbl",
    "PROG014A.cbl",
    "PROG015A.cbl",
    "PROG016A.cbl",
    "PROG017A.cbl",
    "PROG019A.cbl",
    "PROG020A.cbl",
    "PROG021A.cbl",
    "PROG022A.cbl",
    "PROG023A.cbl",
    "PROG023B.cbl",
    "PROG023D.cbl",
    "PROG023E.cbl",
    "PROG024A.cbl",
    "PROG027A.cbl",
    "PROG028A.cbl",
    "PROG029A.cbl",
    "PROG033A.cbl",
    "PROG034A.cbl",
    "PROG035A.cbl",
    "PROG036A.cbl",
    "PROG037A.cbl",
    "PROG038A.cbl",
    "PROG039A.cbl",
    "PROG040A.cbl",
    "PROG041A.cbl",
    "PROG042B.cbl",
    "PROG043A.cbl",
    "PROG044A.cbl",
    "PROG045A.cbl",
    "PROGDATA.cbl",
    "PROGTEST4.cbl",
    "PROGTIME.cbl",
    "REL0001A.cbl",
    "REL0002A.cbl",
    "SORT002A.cbl",
    "VALCNPJ.cbl",
    "VALCPF01.cbl",
    "VALIDA1A.cbl",
];

static NEXT_DIR: AtomicUsize = AtomicUsize::new(0);

struct TempDir(PathBuf);

impl TempDir {
    fn new() -> Self {
        loop {
            let id = NEXT_DIR.fetch_add(1, Ordering::Relaxed);
            let path =
                std::env::temp_dir().join(format!("cobol-corpus-c-{}-{id}", std::process::id()));
            match fs::create_dir(&path) {
                Ok(()) => return Self(path),
                Err(err) if err.kind() == std::io::ErrorKind::AlreadyExists => continue,
                Err(err) => panic!("cannot create {}: {err}", path.display()),
            }
        }
    }

    fn path(&self) -> &Path {
        &self.0
    }
}

impl Drop for TempDir {
    fn drop(&mut self) {
        let _ = fs::remove_dir_all(&self.0);
    }
}

fn corpus_dir() -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR")).join("cobol-tests")
}

fn compile_corpus_file(
    corpus_dir: &Path,
    path: &Path,
) -> Result<(AnalyzedProgram, Vec<Subprogram>), Vec<Diagnostic>> {
    let mut source_map = SourceMap::default();
    let loader = FsLoader {
        search_dirs: vec![corpus_dir.to_path_buf()],
    };
    let mut diagnostics = Vec::new();

    let analyze_source = |map: &mut SourceMap, file: &Path, diags: &mut Vec<Diagnostic>| {
        let text = fs::read_to_string(file).expect("corpus file should be readable");
        let file_id = map.add_file(file.display().to_string(), text);
        let (logical, pp_diags) = preprocess(map, file_id, ReaderOptions::default(), &loader);
        diags.extend(pp_diags);
        let (tokens, lex_diags) = lex(&logical);
        diags.extend(lex_diags);
        let (program, parse_diags) = parse(tokens);
        diags.extend(parse_diags);
        let (analyzed, sem_diags) = analyze(&program);
        diags.extend(sem_diags);
        analyzed
    };

    let main_analyzed = analyze_source(&mut source_map, path, &mut diagnostics);
    let mut subprograms = Vec::new();
    let mut visited = HashSet::new();
    visited.insert(
        main_analyzed
            .program
            .identification_division
            .program_id
            .to_ascii_uppercase(),
    );
    let mut queue: VecDeque<String> = collect_static_calls(&main_analyzed.program)
        .into_iter()
        .collect();
    while let Some(call_name) = queue.pop_front() {
        let key = call_name.to_ascii_uppercase();
        if !visited.insert(key.clone()) {
            continue;
        }
        let Some(sub_path) =
            find_subprogram(std::slice::from_ref(&corpus_dir.to_path_buf()), &call_name)
        else {
            continue;
        };
        let sub_analyzed = analyze_source(&mut source_map, &sub_path, &mut diagnostics);
        for nested in collect_static_calls(&sub_analyzed.program) {
            queue.push_back(nested);
        }
        subprograms.push(Subprogram {
            call_name: key,
            analyzed: sub_analyzed,
        });
    }

    if diagnostics.iter().any(Diagnostic::is_error) {
        Err(diagnostics)
    } else {
        Ok((main_analyzed, subprograms))
    }
}

#[test]
fn test_cobol_tests_mips_and_c_parity() {
    let dir = corpus_dir();
    let mut files: Vec<PathBuf> = fs::read_dir(&dir)
        .expect("cobol-tests directory should exist")
        .filter_map(|entry| entry.ok().map(|e| e.path()))
        .filter(|path| path.extension().and_then(|ext| ext.to_str()) == Some("cbl"))
        .collect();
    files.sort();
    assert!(!files.is_empty(), "no .cbl files found in cobol-tests");

    let mut mips_passing = Vec::new();
    let mut c_passing = Vec::new();
    for path in &files {
        let name = path
            .file_name()
            .and_then(|n| n.to_str())
            .expect("valid utf8 filename")
            .to_string();
        let Ok((main_analyzed, subprograms)) = compile_corpus_file(&dir, path) else {
            continue;
        };
        let (_, mips_diags) = mips::generate_with_subprograms(&main_analyzed, &subprograms);
        if !mips_diags.iter().any(Diagnostic::is_error) {
            mips_passing.push(name.clone());
        }
        if c::generate_with_subprograms(&main_analyzed, &subprograms).is_ok() {
            c_passing.push(name);
        }
    }

    let expected: Vec<String> = EXPECTED_PASSING.iter().map(|s| (*s).to_string()).collect();
    assert_eq!(mips_passing, expected, "MIPS cobol-tests pass list changed");
    assert_eq!(c_passing, expected, "C cobol-tests pass list changed");
}

#[test]
fn test_cobol_tests_c_compiles_with_strict_c11() {
    let dir = corpus_dir();
    let temp = TempDir::new();
    let header_path = temp.path().join("cobol_runtime.h");
    fs::write(&header_path, c::RUNTIME_HEADER).expect("cannot write runtime header");

    let runtime_path = temp.path().join("cobol_runtime.c");
    let runtime_obj = temp.path().join("cobol_runtime.o");
    fs::write(
        &runtime_path,
        format!("#include \"cobol_runtime.h\"\n{}", c::RUNTIME_IMPL),
    )
    .expect("cannot write runtime source");
    let runtime_out = Command::new("cc")
        .args([
            "-std=c11",
            "-pedantic-errors",
            "-Wall",
            "-Wextra",
            "-Werror",
            "-c",
        ])
        .arg(&runtime_path)
        .arg("-o")
        .arg(&runtime_obj)
        .output()
        .expect("cc should run");
    assert!(
        runtime_out.status.success(),
        "C runtime failed strict C11 compilation:\n{}",
        String::from_utf8_lossy(&runtime_out.stderr)
    );

    for name in EXPECTED_PASSING {
        let path = dir.join(name);
        let (main_analyzed, subprograms) = compile_corpus_file(&dir, &path)
            .unwrap_or_else(|diags| panic!("{name} failed frontend: {diags:?}"));
        let source = c::generate_with_subprograms(&main_analyzed, &subprograms)
            .unwrap_or_else(|diags| panic!("{name} failed C codegen: {diags:?}"));
        let body = c::strip_runtime(&source);
        let c_file = temp.path().join(format!("{name}.c"));
        fs::write(&c_file, format!("#include \"cobol_runtime.h\"\n{body}"))
            .expect("cannot write generated C");

        let obj_file = temp.path().join("prog.o");
        let out = Command::new("cc")
            .args([
                "-std=c11",
                "-pedantic-errors",
                "-Wall",
                "-Wextra",
                "-Werror",
                "-c",
            ])
            .arg("-I")
            .arg(temp.path())
            .arg(&c_file)
            .arg("-o")
            .arg(&obj_file)
            .output()
            .expect("cc should run");
        assert!(
            out.status.success(),
            "{name} failed strict C11 compilation:\n{}",
            String::from_utf8_lossy(&out.stderr)
        );
    }
}
