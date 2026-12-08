use std::collections::{HashSet, VecDeque};
use std::path::{Path, PathBuf};
use std::process::ExitCode;

use anyhow::Context;
use clap::{Parser, Subcommand, ValueEnum};

use cobol_compiler::codegen::{
    self, Subprogram, collect_static_calls, find_subprogram, generate_with_subprograms,
};
use cobol_compiler::diagnostics::Diagnostic;
use cobol_compiler::lexer::lex;
use cobol_compiler::parser::parse;
use cobol_compiler::preprocess::{FsLoader, preprocess};
use cobol_compiler::semantic::{analyze, format_symbol_table};
use cobol_compiler::source::{ReaderOptions, SourceMap};

#[derive(Parser)]
#[command(version, about = "A COBOL compiler")]
struct Cli {
    #[command(subcommand)]
    command: Command,
}

#[derive(Subcommand)]
enum Command {
    /// Preprocess and tokenize a source file, printing one token per line.
    Lex {
        file: PathBuf,
        /// Directory to search for COPY books (repeatable). The source file's own directory is always searched first.
        #[arg(short = 'I', long = "include", value_name = "DIR")]
        include: Vec<PathBuf>,
        /// Compile lines with 'D' in column 7 instead of skipping them.
        #[arg(long)]
        debug_lines: bool,
    },
    /// Parse a source file and print the abstract syntax tree.
    Parse {
        file: PathBuf,
        /// Directory to search for COPY books (repeatable). The source file's own directory is always searched first.
        #[arg(short = 'I', long = "include", value_name = "DIR")]
        include: Vec<PathBuf>,
        /// Compile lines with 'D' in column 7 instead of skipping them.
        #[arg(long)]
        debug_lines: bool,
    },
    /// Perform semantic analysis on a source file.
    Analyze {
        file: PathBuf,
        /// Directory to search for COPY books (repeatable). The source file's own directory is always searched first.
        #[arg(short = 'I', long = "include", value_name = "DIR")]
        include: Vec<PathBuf>,
        /// Compile lines with 'D' in column 7 instead of skipping them.
        #[arg(long)]
        debug_lines: bool,
    },
    /// Compile a source file to MIPS assembly (default) or standalone C11.
    Compile {
        file: PathBuf,
        /// Directory to search for COPY books (repeatable). The source file's own directory is always searched first.
        #[arg(short = 'I', long = "include", value_name = "DIR")]
        include: Vec<PathBuf>,
        /// Compile lines with 'D' in column 7 instead of skipping them.
        #[arg(long)]
        debug_lines: bool,
        /// Target backend (`mips` or `c`).
        #[arg(long, value_enum, default_value_t = Target::Mips)]
        target: Target,
        /// Write the generated output to this file instead of stdout.
        #[arg(short, long, value_name = "FILE")]
        output: Option<PathBuf>,
        /// Run the compiled program (`Mars nc` for mips, `cc` + execute for c).
        #[arg(long)]
        run: bool,
    },
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, ValueEnum)]
enum Target {
    #[default]
    Mips,
    C,
}

fn main() -> anyhow::Result<ExitCode> {
    match Cli::parse().command {
        Command::Lex {
            file,
            include,
            debug_lines,
        } => run_lex(&file, include, debug_lines),
        Command::Parse {
            file,
            include,
            debug_lines,
        } => run_parse(&file, include, debug_lines),
        Command::Analyze {
            file,
            include,
            debug_lines,
        } => run_analyze(&file, include, debug_lines),
        Command::Compile {
            file,
            include,
            debug_lines,
            target,
            output,
            run,
        } => match target {
            Target::Mips => run_compile(&file, include, debug_lines, output.as_deref(), run),
            Target::C => run_compile_c(&file, include, debug_lines, output.as_deref(), run),
        },
    }
}

struct LexedSource {
    map: SourceMap,
    tokens: Vec<cobol_compiler::lexer::Token>,
    diagnostics: Vec<Diagnostic>,
}

fn lex_into_map(
    path: &Path,
    include: &[PathBuf],
    debug_lines: bool,
    map: &mut SourceMap,
) -> anyhow::Result<(Vec<cobol_compiler::lexer::Token>, Vec<Diagnostic>)> {
    let text =
        std::fs::read_to_string(path).with_context(|| format!("cannot read {}", path.display()))?;
    let root = map.add_file(path.display().to_string(), text);

    let dir = path
        .parent()
        .filter(|p| !p.as_os_str().is_empty())
        .unwrap_or(Path::new("."));
    let mut search_dirs = Vec::with_capacity(include.len() + 1);
    search_dirs.push(dir.to_path_buf());
    search_dirs.extend_from_slice(include);
    let loader = FsLoader { search_dirs };

    let (logical, mut diagnostics) = preprocess(map, root, ReaderOptions { debug_lines }, &loader);
    let (tokens, lex_diagnostics) = lex(&logical);
    diagnostics.extend(lex_diagnostics);
    Ok((tokens, diagnostics))
}

fn lex_file(path: &Path, include: Vec<PathBuf>, debug_lines: bool) -> anyhow::Result<LexedSource> {
    let mut map = SourceMap::default();
    let (tokens, diagnostics) = lex_into_map(path, &include, debug_lines, &mut map)?;
    Ok(LexedSource {
        map,
        tokens,
        diagnostics,
    })
}

struct AnalyzedUnit {
    map: SourceMap,
    analyzed: cobol_compiler::semantic::AnalyzedProgram,
    subprograms: Vec<Subprogram>,
    diagnostics: Vec<Diagnostic>,
}

fn compile_frontend(
    path: &Path,
    include: Vec<PathBuf>,
    debug_lines: bool,
) -> anyhow::Result<AnalyzedUnit> {
    let dir = path
        .parent()
        .filter(|p| !p.as_os_str().is_empty())
        .unwrap_or(Path::new("."));
    let mut search_dirs = Vec::with_capacity(include.len() + 1);
    search_dirs.push(dir.to_path_buf());
    search_dirs.extend(include);

    let mut map = SourceMap::default();
    let (tokens, mut diagnostics) = lex_into_map(path, &search_dirs, debug_lines, &mut map)?;
    let (program, parse_diagnostics) = parse(tokens);
    diagnostics.extend(parse_diagnostics);
    let (analyzed, semantic_diagnostics) = analyze(&program);
    diagnostics.extend(semantic_diagnostics);

    let mut subprograms = Vec::new();
    let mut visited = HashSet::new();
    visited.insert(
        analyzed
            .program
            .identification_division
            .program_id
            .to_ascii_uppercase(),
    );
    let mut queue: VecDeque<String> = collect_static_calls(&analyzed.program)
        .into_iter()
        .collect();
    while let Some(call_name) = queue.pop_front() {
        let key = call_name.to_ascii_uppercase();
        if !visited.insert(key.clone()) {
            continue;
        }
        let Some(sub_path) = find_subprogram(&search_dirs, &call_name) else {
            continue;
        };
        let (sub_tokens, sub_lex_diags) =
            lex_into_map(&sub_path, &search_dirs, debug_lines, &mut map)?;
        diagnostics.extend(sub_lex_diags);
        let (sub_program, sub_parse_diags) = parse(sub_tokens);
        diagnostics.extend(sub_parse_diags);
        let (sub_analyzed, sub_semantic_diags) = analyze(&sub_program);
        diagnostics.extend(sub_semantic_diags);
        for nested_call in collect_static_calls(&sub_analyzed.program) {
            queue.push_back(nested_call);
        }
        subprograms.push(Subprogram {
            call_name: key,
            analyzed: sub_analyzed,
        });
    }

    Ok(AnalyzedUnit {
        map,
        analyzed,
        subprograms,
        diagnostics,
    })
}

fn run_compile(
    path: &Path,
    include: Vec<PathBuf>,
    debug_lines: bool,
    output: Option<&Path>,
    run: bool,
) -> anyhow::Result<ExitCode> {
    let AnalyzedUnit {
        map,
        analyzed,
        subprograms,
        mut diagnostics,
    } = compile_frontend(path, include, debug_lines)?;

    let mut assembly = None;
    if !diagnostics.iter().any(Diagnostic::is_error) {
        let (text, codegen_diagnostics) = generate_with_subprograms(&analyzed, &subprograms);
        diagnostics.extend(codegen_diagnostics);
        assembly = Some(text);
    }
    let failed = diagnostics.iter().any(Diagnostic::is_error);
    for diagnostic in diagnostics {
        eprintln!("{:?}", diagnostic.into_report(&map));
    }
    let Some(assembly) = assembly.filter(|_| !failed) else {
        return Ok(ExitCode::FAILURE);
    };

    if run {
        let asm_path = output
            .map(Path::to_path_buf)
            .unwrap_or_else(|| std::env::temp_dir().join("cobol-compiler-out.asm"));
        std::fs::write(&asm_path, &assembly)
            .with_context(|| format!("cannot write {}", asm_path.display()))?;
        let status = std::process::Command::new("Mars")
            .arg("nc")
            .arg(&asm_path)
            .status()
            .context("cannot run Mars (enter `nix develop` first)")?;
        if output.is_none() {
            let _ = std::fs::remove_file(&asm_path);
        }
        return Ok(if status.success() {
            ExitCode::SUCCESS
        } else {
            ExitCode::FAILURE
        });
    }
    match output {
        Some(out) => std::fs::write(out, &assembly)
            .with_context(|| format!("cannot write {}", out.display()))?,
        None => print!("{assembly}"),
    }
    Ok(ExitCode::SUCCESS)
}

fn is_same_file(a: &Path, b: &Path) -> bool {
    #[cfg(unix)]
    {
        use std::os::unix::fs::MetadataExt;
        if let (Ok(ma), Ok(mb)) = (std::fs::metadata(a), std::fs::metadata(b)) {
            return ma.dev() == mb.dev() && ma.ino() == mb.ino();
        }
    }
    matches!(
        (std::fs::canonicalize(a), std::fs::canonicalize(b)),
        (Ok(ca), Ok(cb)) if ca == cb
    )
}

fn run_compile_c(
    path: &Path,
    include: Vec<PathBuf>,
    debug_lines: bool,
    output: Option<&Path>,
    run: bool,
) -> anyhow::Result<ExitCode> {
    if let Some(out) = output
        && is_same_file(path, out)
    {
        anyhow::bail!("output file must differ from the COBOL input");
    }

    let AnalyzedUnit {
        map,
        analyzed,
        subprograms,
        mut diagnostics,
    } = compile_frontend(path, include, debug_lines)?;

    let generated = if diagnostics.iter().any(Diagnostic::is_error) {
        None
    } else {
        match codegen::c::generate_with_subprograms(&analyzed, &subprograms) {
            Ok(c) => Some(c),
            Err(codegen_diagnostics) => {
                diagnostics.extend(codegen_diagnostics);
                None
            }
        }
    };
    let failed = diagnostics.iter().any(Diagnostic::is_error);
    for diagnostic in diagnostics {
        eprintln!("{:?}", diagnostic.into_report(&map));
    }
    let Some(c_source) = generated.filter(|_| !failed) else {
        return Ok(ExitCode::FAILURE);
    };

    if run {
        let pid = std::process::id();
        let c_path = output
            .map(Path::to_path_buf)
            .unwrap_or_else(|| std::env::temp_dir().join(format!("cobol-compiler-out-{pid}.c")));
        let bin_path = std::env::temp_dir().join(format!("cobol-compiler-out-{pid}"));
        std::fs::write(&c_path, &c_source)
            .with_context(|| format!("cannot write {}", c_path.display()))?;
        let compile_status = std::process::Command::new("cc")
            .arg("-std=c11")
            .arg(&c_path)
            .arg("-o")
            .arg(&bin_path)
            .status()
            .context("cannot run cc")?;
        if output.is_none() {
            let _ = std::fs::remove_file(&c_path);
        }
        if !compile_status.success() {
            let _ = std::fs::remove_file(&bin_path);
            return Ok(ExitCode::FAILURE);
        }
        let run_status = std::process::Command::new(&bin_path)
            .status()
            .with_context(|| format!("cannot run {}", bin_path.display()))?;
        let _ = std::fs::remove_file(&bin_path);
        return Ok(if run_status.success() {
            ExitCode::SUCCESS
        } else {
            ExitCode::FAILURE
        });
    }

    match output {
        Some(out) => std::fs::write(out, &c_source)
            .with_context(|| format!("cannot write {}", out.display()))?,
        None => print!("{c_source}"),
    }
    Ok(ExitCode::SUCCESS)
}

fn run_lex(path: &Path, include: Vec<PathBuf>, debug_lines: bool) -> anyhow::Result<ExitCode> {
    let LexedSource {
        map,
        tokens,
        diagnostics,
    } = lex_file(path, include, debug_lines)?;

    for token in &tokens {
        let (line, col) = map.line_col(token.span.file, token.span.start);
        println!(
            "{}:{line:03}:{col:03}  {}",
            map.file(token.span.file).name,
            token.kind
        );
    }

    let failed = diagnostics.iter().any(Diagnostic::is_error);
    for diagnostic in diagnostics {
        eprintln!("{:?}", diagnostic.into_report(&map));
    }
    Ok(if failed {
        ExitCode::FAILURE
    } else {
        ExitCode::SUCCESS
    })
}

fn run_parse(path: &Path, include: Vec<PathBuf>, debug_lines: bool) -> anyhow::Result<ExitCode> {
    let LexedSource {
        map,
        tokens,
        mut diagnostics,
    } = lex_file(path, include, debug_lines)?;

    let (program, parse_diagnostics) = parse(tokens);
    diagnostics.extend(parse_diagnostics);

    print_ast(&program);

    let failed = diagnostics.iter().any(Diagnostic::is_error);
    for diagnostic in diagnostics {
        eprintln!("{:?}", diagnostic.into_report(&map));
    }
    Ok(if failed {
        ExitCode::FAILURE
    } else {
        ExitCode::SUCCESS
    })
}

fn print_ast(program: &cobol_compiler::parser::Program) {
    print!("{}", cobol_compiler::parser::format_program(program));
}

fn run_analyze(path: &Path, include: Vec<PathBuf>, debug_lines: bool) -> anyhow::Result<ExitCode> {
    let LexedSource {
        map,
        tokens,
        mut diagnostics,
    } = lex_file(path, include, debug_lines)?;

    let (program, parse_diagnostics) = parse(tokens);
    diagnostics.extend(parse_diagnostics);

    let (annotated, semantic_diagnostics) = analyze(&program);
    diagnostics.extend(semantic_diagnostics);

    // Print annotated AST
    print_ast(&annotated.program);

    // Print symbol table summary
    println!("\nSYMBOL TABLE:");
    print!("{}", format_symbol_table(&annotated.symbol_table));

    let failed = diagnostics.iter().any(Diagnostic::is_error);
    println!("\nSTORAGE LAYOUT:");
    print!(
        "{}",
        cobol_compiler::semantic::format_layout(&annotated.layout)
    );
    println!("\nDIAGNOSTICS:");
    if diagnostics.is_empty() {
        println!("  (none)");
    } else {
        for diagnostic in &diagnostics {
            eprintln!("{:?}", diagnostic.clone().into_report(&map));
        }
    }

    Ok(if failed {
        ExitCode::FAILURE
    } else {
        ExitCode::SUCCESS
    })
}
