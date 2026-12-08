//! Code generation: analyzed COBOL program to MIPS assembly for MARS.
//!
//! The generator walks the AST directly (no intermediate representation).
//! Working storage is one static buffer `ws` laid out by
//! [`crate::semantic::compute_layout`] and kept in DISPLAY format; arithmetic
//! converts fields to 32-bit scaled integers (so values are limited to about
//! nine digits) and converts back when storing. See `AGENTS.md` for the
//! conventions shared with the runtime in [`runtime`].

mod data;
mod expr;
mod indexed;
mod initialize;
mod inspect;
mod io;
mod relative;
mod runtime;
mod stmt;
mod string;
mod wide;

use std::collections::{HashMap, HashSet};
use std::path::PathBuf;

use crate::diagnostics::Diagnostic;
use crate::parser::{Expression, PerformStatement, Program, Statement};
use crate::semantic::{AnalyzedProgram, StorageLayout};
use crate::source::Span;

/// A compiled subprogram linked statically with the main program.
pub struct Subprogram {
    pub call_name: String,
    pub analyzed: AnalyzedProgram,
}

#[derive(Clone)]
pub(crate) struct SubprogramTarget {
    pub(crate) entry_label: String,
    pub(crate) param_ptrs: Vec<(String, usize)>,
}

/// Generates MIPS assembly for a standalone program. Unsupported constructs
/// produce `cobol::codegen::unsupported` errors; the assembly is then incomplete
/// and must not be used.
pub fn generate(analyzed: &AnalyzedProgram) -> (String, Vec<Diagnostic>) {
    generate_with_subprograms(analyzed, &[])
}

/// Generates MIPS assembly linking `analyzed` with statically resolved `subprograms`.
pub fn generate_with_subprograms(
    analyzed: &AnalyzedProgram,
    subprograms: &[Subprogram],
) -> (String, Vec<Diagnostic>) {
    let mut targets: HashMap<String, SubprogramTarget> = HashMap::new();
    let mut all_file_fd_labels: Vec<String> = (0..analyzed.layout.files.len())
        .map(|number| format!("file_fd_{number}"))
        .collect();

    for (index, subprogram) in subprograms.iter().enumerate() {
        let prefix = format!("sub{index}_");
        let entry_label = format!("{prefix}entry");
        let using = subprogram
            .analyzed
            .program
            .procedure_division
            .as_ref()
            .map(|proc_div| proc_div.using.as_slice())
            .unwrap_or(&[]);
        let mut param_ptrs = Vec::with_capacity(using.len());
        for param in using {
            if let Some(linkage_index) = subprogram
                .analyzed
                .layout
                .linkage
                .iter()
                .position(|item| item.name.eq_ignore_ascii_case(param))
            {
                let size = subprogram.analyzed.layout.linkage[linkage_index].size;
                param_ptrs.push((format!("{prefix}lnk_{linkage_index}"), size));
            }
        }
        targets.insert(
            subprogram.call_name.to_ascii_uppercase(),
            SubprogramTarget {
                entry_label,
                param_ptrs,
            },
        );
        for number in 0..subprogram.analyzed.layout.files.len() {
            all_file_fd_labels.push(format!("{prefix}file_fd_{number}"));
        }
    }

    let mut main_gen = Generator::new(
        analyzed,
        String::new(),
        false,
        targets.clone(),
        all_file_fd_labels.clone(),
    );
    main_gen.program(analyzed);

    let mut sub_gens = Vec::with_capacity(subprograms.len());
    for (index, subprogram) in subprograms.iter().enumerate() {
        let mut sub_gen = Generator::new(
            &subprogram.analyzed,
            format!("sub{index}_"),
            true,
            targets.clone(),
            all_file_fd_labels.clone(),
        );
        sub_gen.program(&subprogram.analyzed);
        sub_gens.push(sub_gen);
    }

    let needs_return_code =
        main_gen.needs_return_code || sub_gens.iter().any(|sub_gen| sub_gen.needs_return_code);
    let needs_datetime =
        main_gen.needs_datetime || sub_gens.iter().any(|sub_gen| sub_gen.needs_datetime);
    let needs_int_of_date =
        main_gen.needs_int_of_date || sub_gens.iter().any(|sub_gen| sub_gen.needs_int_of_date);
    let needs_indexed =
        main_gen.needs_indexed || sub_gens.iter().any(|sub_gen| sub_gen.needs_indexed);
    let needs_relative =
        main_gen.needs_relative || sub_gens.iter().any(|sub_gen| sub_gen.needs_relative);
    let needs_inspect =
        main_gen.needs_inspect || sub_gens.iter().any(|sub_gen| sub_gen.needs_inspect);
    let needs_string = main_gen.needs_string || sub_gens.iter().any(|sub_gen| sub_gen.needs_string);
    let needs_wide = main_gen.needs_wide || sub_gens.iter().any(|sub_gen| sub_gen.needs_wide);
    let needs_wide_arithmetic = main_gen.needs_wide_arithmetic
        || sub_gens.iter().any(|sub_gen| sub_gen.needs_wide_arithmetic);
    let edit_digits_size = sub_gens
        .iter()
        .fold(main_gen.edit_digits_size, |max_size, sub_gen| {
            max_size.max(sub_gen.edit_digits_size)
        });

    let mut diagnostics = Vec::new();
    diagnostics.append(&mut main_gen.diagnostics);
    for sub_gen in &mut sub_gens {
        diagnostics.append(&mut sub_gen.diagnostics);
    }

    let mut out = format!(
        "# Generated by cobol-compiler from program {}\n    .data\n",
        analyzed.program.identification_division.program_id
    );
    main_gen.emit_data_section(&mut out, true, needs_return_code, edit_digits_size);
    for sub_gen in &sub_gens {
        out.push_str("    .align 2\n");
        sub_gen.emit_data_section(&mut out, false, false, edit_digits_size);
    }

    out.push_str(&main_gen.text);
    for sub_gen in &sub_gens {
        out.push_str(&sub_gen.text);
    }
    if needs_indexed {
        out.push_str(indexed::RUNTIME);
    }
    if needs_relative {
        out.push_str(relative::RUNTIME);
    }
    if needs_inspect {
        out.push_str(inspect::RUNTIME);
    }
    if needs_string {
        out.push_str(string::RUNTIME);
    }
    if needs_wide {
        out.push_str(wide::RUNTIME);
    }
    if needs_wide_arithmetic {
        out.push_str(wide::ARITHMETIC_RUNTIME);
    }
    if needs_datetime {
        out.push_str(runtime::DATETIME_RUNTIME);
    }
    if needs_int_of_date {
        out.push_str(runtime::INT_OF_DATE_RUNTIME);
    }
    out.push_str(runtime::RUNTIME);

    (out, diagnostics)
}

/// Collects unique uppercased program names from static `CALL 'NAME'` statements.
pub fn collect_static_calls(program: &Program) -> Vec<String> {
    fn walk_statements(statements: &[Statement], calls: &mut Vec<String>) {
        for statement in statements {
            if let Statement::Call(call) = statement
                && let Expression::StringLiteral(name, _) = &call.program
            {
                let upper = name.to_ascii_uppercase();
                if !calls.contains(&upper) {
                    calls.push(upper);
                }
            }
            for nested in stmt::nested_statements(statement) {
                walk_statements(nested, calls);
            }
        }
    }

    let mut calls = Vec::new();
    if let Some(procedure) = &program.procedure_division {
        walk_statements(&procedure.statements, &mut calls);
        for section in &procedure.sections {
            walk_statements(&section.statements, &mut calls);
            for paragraph in &section.paragraphs {
                walk_statements(&paragraph.statements, &mut calls);
            }
        }
        for paragraph in &procedure.paragraphs {
            if !procedure.sections.iter().any(|section| {
                section
                    .paragraphs
                    .iter()
                    .any(|member| member.span == paragraph.span)
            }) {
                walk_statements(&paragraph.statements, &mut calls);
            }
        }
    }
    calls
}

/// Searches `search_dirs` for a COBOL source matching `name` with `.cbl` or `.cob` extension.
pub fn find_subprogram(search_dirs: &[PathBuf], name: &str) -> Option<PathBuf> {
    let valid = !name.is_empty()
        && name
            .bytes()
            .all(|b| b.is_ascii_alphanumeric() || b == b'-' || b == b'_' || b == b'.')
        && !name.contains("..");
    if !valid {
        return None;
    }
    let variants = [name.to_string(), name.to_uppercase(), name.to_lowercase()];
    let extensions = [".cbl", ".cob", ".CBL", ".COB"];
    for dir in search_dirs {
        for variant in &variants {
            for ext in extensions {
                let path = dir.join(format!("{variant}{ext}"));
                if path.is_file() {
                    return Some(path);
                }
            }
        }
    }
    None
}

pub(crate) struct Generator<'a> {
    layout: &'a StorageLayout,
    prefix: String,
    is_subprogram: bool,
    subprograms: HashMap<String, SubprogramTarget>,
    all_file_fd_labels: Vec<String>,
    /// Level-88 declarations, used to expand condition-name conditions.
    condition_names: Vec<ConditionNameDef<'a>>,
    text: String,
    pool: Vec<Vec<u8>>,
    words: Vec<String>,
    indexes: Vec<String>,
    table_indexes: HashMap<Vec<String>, Vec<String>>,
    file_controls: HashMap<String, &'a crate::parser::FileControl>,
    needs_inspect: bool,
    needs_string: bool,
    needs_indexed: bool,
    needs_relative: bool,
    needs_wide: bool,
    needs_wide_arithmetic: bool,
    needs_return_code: bool,
    needs_datetime: bool,
    needs_int_of_date: bool,
    edit_digits_size: usize,
    paragraphs: HashMap<String, usize>,
    pub(crate) unit_labels: Vec<String>,
    /// Procedure sections as (first, last) unit numbers.
    sections: HashMap<String, (usize, usize)>,
    perform_ends: HashSet<usize>,
    loop_stack: Vec<(String, String)>,
    current_unit_end: Option<String>,
    labels: usize,
    diagnostics: Vec<Diagnostic>,
    /// Statement-level flags for arithmetic stores.
    guard: bool,
    size_check: bool,
    rounded: bool,
    /// Minimum scale of a division result.
    div_scale: u32,
}

/// A level-88 condition-name and the item it tests.
pub(crate) struct ConditionNameDef<'a> {
    name: String,
    /// The conditional variable first, then its containing groups.
    qualifiers: Vec<String>,
    values: &'a [crate::parser::ConditionValue],
}

impl<'a> Generator<'a> {
    fn new(
        analyzed: &'a AnalyzedProgram,
        prefix: String,
        is_subprogram: bool,
        subprograms: HashMap<String, SubprogramTarget>,
        all_file_fd_labels: Vec<String>,
    ) -> Self {
        let mut indexes = Vec::new();
        let mut table_indexes = HashMap::new();
        let mut condition_names = Vec::new();
        if let Some(data) = &analyzed.program.data_division {
            if let Some(section) = &data.working_storage_section {
                for item in &section.data_items {
                    collect_indexes(item, &mut Vec::new(), &mut indexes, &mut table_indexes);
                    collect_condition_names(item, &mut Vec::new(), &mut condition_names);
                }
            }
            if let Some(section) = &data.linkage_section {
                for item in &section.data_items {
                    collect_indexes(item, &mut Vec::new(), &mut indexes, &mut table_indexes);
                    collect_condition_names(item, &mut Vec::new(), &mut condition_names);
                }
            }
            if let Some(section) = &data.file_section {
                for file in &section.file_descriptions {
                    for record in &file.records {
                        collect_condition_names(record, &mut Vec::new(), &mut condition_names);
                    }
                }
            }
        }
        let mut paragraphs = HashMap::new();
        let file_controls = analyzed
            .program
            .environment_division
            .as_ref()
            .and_then(|division| division.input_output_section.as_ref())
            .map(|section| {
                section
                    .file_controls
                    .iter()
                    .map(|control| (control.file_name.to_ascii_uppercase(), control))
                    .collect()
            })
            .unwrap_or_default();
        let mut unit_labels = Vec::new();
        let mut sections = HashMap::new();
        if let Some(procedure) = &analyzed.program.procedure_division {
            for paragraph in &procedure.paragraphs {
                if procedure.sections.iter().any(|section| {
                    section
                        .paragraphs
                        .iter()
                        .any(|member| member.span == paragraph.span)
                }) {
                    continue;
                }
                let number = unit_labels.len();
                let name = paragraph.name.to_ascii_uppercase();
                unit_labels.push(para_label(&prefix, number, &name));
                paragraphs.entry(name).or_insert(number);
            }
            for section in &procedure.sections {
                let first = unit_labels.len();
                if !section.statements.is_empty() || section.paragraphs.is_empty() {
                    let number = unit_labels.len();
                    unit_labels.push(sec_label(
                        &prefix,
                        number,
                        &section.name.to_ascii_uppercase(),
                    ));
                }
                for paragraph in &section.paragraphs {
                    let number = unit_labels.len();
                    let name = paragraph.name.to_ascii_uppercase();
                    unit_labels.push(para_label(&prefix, number, &name));
                    paragraphs.entry(name).or_insert(number);
                }
                let last = unit_labels.len() - 1;
                sections
                    .entry(section.name.to_ascii_uppercase())
                    .or_insert((first, last));
            }
        }
        Generator {
            layout: &analyzed.layout,
            prefix,
            is_subprogram,
            subprograms,
            all_file_fd_labels,
            condition_names,
            text: String::new(),
            pool: Vec::new(),
            words: Vec::new(),
            indexes,
            table_indexes,
            file_controls,
            needs_inspect: false,
            needs_string: false,
            needs_indexed: false,
            needs_relative: false,
            needs_wide: false,
            needs_wide_arithmetic: false,
            needs_return_code: false,
            needs_datetime: false,
            needs_int_of_date: false,
            edit_digits_size: 32,
            paragraphs,
            unit_labels,
            sections,
            perform_ends: HashSet::new(),
            loop_stack: Vec::new(),
            current_unit_end: None,
            labels: 0,
            diagnostics: Vec::new(),
            guard: false,
            size_check: false,
            rounded: false,
            div_scale: 4,
        }
    }

    pub(super) fn sym(&self, name: &str) -> String {
        format!("{}{name}", self.prefix)
    }

    pub(super) fn file_sym(&self, kind: &str, number: usize) -> String {
        format!("{}file_{kind}_{number}", self.prefix)
    }

    pub(super) fn index_label(&self, name: &str) -> String {
        format!("{}idx_{}", self.prefix, sanitize(name))
    }

    pub(super) fn lnk_label(&self, index: usize) -> String {
        format!("{}lnk_{index}", self.prefix)
    }

    fn program(&mut self, analyzed: &AnalyzedProgram) {
        if self.is_subprogram {
            self.emit_raw(&format!("    .text\n{}entry:\n", self.prefix));
            self.emit("addiu $sp, $sp, -8");
            self.emit("sw $ra, 0($sp)");
            self.emit("lw $t0, perf_sp");
            self.emit("sw $t0, 4($sp)");
            self.emit("la $t1, perf_stack");
            self.emit("addu $t1, $t1, $t0");
            self.emit("sw $zero, 0($t1)");
            self.emit("sw $zero, 4($t1)");
            self.emit("addiu $t0, $t0, 8");
            self.emit("sw $t0, perf_sp");
        } else {
            self.emit_raw("    .text\n    .globl main\nmain:\n");
        }
        if let Some(procedure) = &analyzed.program.procedure_division {
            let mut ends = HashSet::new();
            collect_perform_ends(&procedure.statements, &mut ends);
            for section in &procedure.sections {
                collect_perform_ends(&section.statements, &mut ends);
            }
            for paragraph in &procedure.paragraphs {
                collect_perform_ends(&paragraph.statements, &mut ends);
            }
            self.perform_ends = ends
                .iter()
                .filter_map(|name| self.procedure_range(name))
                .map(|(_, last)| last)
                .collect();

            self.statements(&procedure.statements);
            let mut unit_number = 0;
            for paragraph in &procedure.paragraphs {
                if procedure.sections.iter().any(|section| {
                    section
                        .paragraphs
                        .iter()
                        .any(|member| member.span == paragraph.span)
                }) {
                    continue;
                }
                self.emit_unit(unit_number, &paragraph.statements);
                unit_number += 1;
            }
            for section in &procedure.sections {
                if !section.statements.is_empty() || section.paragraphs.is_empty() {
                    self.emit_unit(unit_number, &section.statements);
                    unit_number += 1;
                }
                for paragraph in &section.paragraphs {
                    self.emit_unit(unit_number, &paragraph.statements);
                    unit_number += 1;
                }
            }
        }
        if self.is_subprogram {
            self.label(&format!("{}return", self.prefix));
            self.emit("lw $t0, 4($sp)");
            self.emit("sw $t0, perf_sp");
            self.emit("lw $ra, 0($sp)");
            self.emit("addiu $sp, $sp, 8");
            self.emit("jr $ra");
        } else {
            self.emit("li $v0, 10");
            self.emit("syscall");
        }
    }

    fn emit_unit(&mut self, number: usize, statements: &[Statement]) {
        let label = self.unit_labels[number].clone();
        self.label(&label);
        let unit_end = has_exit_paragraph(statements).then(|| self.new_label("para_end"));
        self.current_unit_end = unit_end.clone();
        self.statements(statements);
        self.current_unit_end = None;
        if let Some(end) = unit_end {
            self.label(&end);
        }
        if self.perform_ends.contains(&number) {
            let skip = self.new_label("pend");
            self.emit("lw $t0, perf_sp");
            self.emit(format!("beqz $t0, {skip}"));
            self.emit("la $t1, perf_stack");
            self.emit("addu $t1, $t1, $t0");
            self.emit("lw $t2, -8($t1)");
            self.emit(format!("li $t3, {}", number + 1));
            self.emit(format!("bne $t2, $t3, {skip}"));
            self.emit("lw $t4, -4($t1)");
            self.emit("addiu $t0, $t0, -8");
            self.emit("sw $t0, perf_sp");
            self.emit("jr $t4");
            self.label(&skip);
        }
    }

    fn emit_data_section(
        &self,
        out: &mut String,
        include_globals: bool,
        include_return_code: bool,
        edit_digits_size: usize,
    ) {
        out.push_str(&format!("{}:\n", self.sym("ws")));
        out.push_str(&data::data_directives(&data::initial_image(self.layout)));
        out.push_str("    .align 2\n");
        if include_globals {
            out.push_str("size_err: .word 0\nperf_sp: .word 0\n");
            if include_return_code {
                out.push_str("return_code: .word 0\n");
            }
        }
        for index in 0..self.layout.linkage.len() {
            out.push_str(&format!("{}: .word 0\n", self.lnk_label(index)));
        }
        for (number, file) in self.layout.files.iter().enumerate() {
            out.push_str(&format!(
                "{}: .word -1\n{}: .word 0\n{}: .space {}\n    .align 2\n",
                self.file_sym("fd", number),
                self.file_sym("mode", number),
                self.file_sym("buf", number),
                file.record_size.max(1)
            ));
            if self
                .file_controls
                .get(&file.name)
                .is_some_and(|control| control.organization.as_deref() == Some("INDEXED"))
            {
                out.push_str(&format!(
                    "{}: .word 0\n{}: .word 0\n{}: .word 0\n{}: .word 0\n{}: .word 0\n{}: .word 0\n{}: .space 256\n",
                    self.file_sym("index", number),
                    self.file_sym("cursor", number),
                    self.file_sym("cursor_pending", number),
                    self.file_sym("cursor_offset", number),
                    self.file_sym("cursor_length", number),
                    self.file_sym("cursor_signed", number),
                    self.file_sym("path", number),
                ));
            }
            if self.file_controls.get(&file.name).is_some_and(|control| {
                control.organization.as_deref() == Some("RELATIVE")
                    && control
                        .access_mode
                        .as_deref()
                        .is_some_and(|mode| !mode.eq_ignore_ascii_case("SEQUENTIAL"))
            }) {
                out.push_str(&format!(
                    "{}: .word 0\n{}: .word 0\n{}: .word 1\n{}: .space 256\n",
                    self.file_sym("relative_head", number),
                    self.file_sym("relative_max", number),
                    self.file_sym("relative_cursor", number),
                    self.file_sym("path", number),
                ));
            }
        }
        for index in &self.indexes {
            out.push_str(&format!("{}: .word 1\n", self.index_label(index)));
        }
        for word in &self.words {
            out.push_str(&format!("{word}: .word 0\n"));
        }
        if include_globals {
            out.push_str("perf_stack: .space 1024\n");
            out.push_str(&format!(
                "tmp_buf: .space 256\nfn_buf: .space 256\ned_digits: .space {}\n",
                edit_digits_size
            ));
        }
        for (number, bytes) in self.pool.iter().enumerate() {
            out.push_str(&format!("{}lit_{number}:\n", self.prefix));
            out.push_str(&data::literal_directive(bytes, true));
        }
    }

    fn emit(&mut self, line: impl AsRef<str>) {
        self.text.push_str("    ");
        self.text.push_str(line.as_ref());
        self.text.push('\n');
    }

    fn emit_raw(&mut self, text: &str) {
        self.text.push_str(text);
    }

    fn label(&mut self, name: &str) {
        self.text.push_str(name);
        self.text.push_str(":\n");
    }

    fn new_label(&mut self, prefix: &str) -> String {
        self.labels += 1;
        format!("{}{prefix}_{}", self.prefix, self.labels)
    }

    /// Allocates a zero-initialized data word and returns its label.
    fn new_word(&mut self, prefix: &str) -> String {
        let label = self.new_label(prefix);
        self.words.push(label.clone());
        label
    }

    /// Interns a literal in the string pool and returns its label.
    fn literal(&mut self, bytes: &[u8]) -> String {
        let position = match self.pool.iter().position(|known| known == bytes) {
            Some(position) => position,
            None => {
                self.pool.push(bytes.to_vec());
                self.pool.len() - 1
            }
        };
        format!("{}lit_{position}", self.prefix)
    }

    fn unsupported(&mut self, span: Span, what: &str) {
        self.diagnostics.push(
            Diagnostic::error(
                "cobol::codegen::unsupported",
                format!("{what} is not supported by the code generator"),
            )
            .with_span(span),
        );
    }

    fn push_v0(&mut self) {
        self.emit("addiu $sp, $sp, -4");
        self.emit("sw $v0, 0($sp)");
    }

    fn pop(&mut self, register: &str) {
        self.emit(format!("lw {register}, 0($sp)"));
        self.emit("addiu $sp, $sp, 4");
    }

    /// Pushes the `PERFORM` frame and jumps to `first`; execution resumes
    /// after the call once the paragraph `last` finishes.
    fn perform(&mut self, first: &str, last: &str, span: Span) {
        let (Some((first_number, _)), Some((_, last_number))) =
            (self.procedure_range(first), self.procedure_range(last))
        else {
            self.unsupported(span, &format!("PERFORM of unknown paragraph {first}"));
            return;
        };
        let resume = self.new_label("ret");
        self.emit("lw $t0, perf_sp");
        self.emit("la $t1, perf_stack");
        self.emit("addu $t1, $t1, $t0");
        self.emit(format!("li $t2, {}", last_number + 1));
        self.emit("sw $t2, 0($t1)");
        self.emit(format!("la $t2, {resume}"));
        self.emit("sw $t2, 4($t1)");
        self.emit("addiu $t0, $t0, 8");
        self.emit("sw $t0, perf_sp");
        self.emit(format!("j {}", self.unit_labels[first_number]));
        self.label(&resume);
    }

    /// Resolves a paragraph or section name to its (first, last) paragraph
    /// numbers; paragraph names take precedence.
    fn procedure_range(&self, name: &str) -> Option<(usize, usize)> {
        let name = name.to_ascii_uppercase();
        self.paragraphs
            .get(&name)
            .map(|&number| (number, number))
            .or_else(|| self.sections.get(&name).copied())
    }
}

fn sanitize(name: &str) -> String {
    name.chars()
        .map(|ch| if ch.is_ascii_alphanumeric() { ch } else { '_' })
        .collect()
}

fn para_label(prefix: &str, number: usize, name: &str) -> String {
    format!("{prefix}para_{number}_{}", sanitize(name))
}

fn sec_label(prefix: &str, number: usize, name: &str) -> String {
    format!("{prefix}sec_{number}_{}", sanitize(name))
}

fn collect_condition_names<'a>(
    item: &'a crate::parser::DataItem,
    ancestors: &mut Vec<String>,
    out: &mut Vec<ConditionNameDef<'a>>,
) {
    ancestors.insert(0, item.name.to_ascii_uppercase());
    for condition in &item.condition_names {
        out.push(ConditionNameDef {
            name: condition.name.to_ascii_uppercase(),
            qualifiers: ancestors.clone(),
            values: &condition.values,
        });
    }
    for child in &item.children {
        collect_condition_names(child, ancestors, out);
    }
    ancestors.remove(0);
}

fn collect_indexes(
    item: &crate::parser::DataItem,
    path: &mut Vec<String>,
    out: &mut Vec<String>,
    table_indexes: &mut HashMap<Vec<String>, Vec<String>>,
) {
    path.push(item.name.to_ascii_uppercase());
    if !item.indexed_by.is_empty() {
        table_indexes.insert(
            path.clone(),
            item.indexed_by
                .iter()
                .map(|name| name.to_ascii_uppercase())
                .collect(),
        );
    }
    for name in &item.indexed_by {
        out.push(name.to_ascii_uppercase());
    }
    for child in &item.children {
        collect_indexes(child, path, out, table_indexes);
    }
    path.pop();
}

fn has_exit_paragraph(statements: &[Statement]) -> bool {
    statements.iter().any(|statement| match statement {
        Statement::ExitParagraph(_) => true,
        other => stmt::nested_statements(other)
            .into_iter()
            .any(has_exit_paragraph),
    })
}

/// Records every paragraph that some `PERFORM` can finish at.
fn collect_perform_ends(statements: &[Statement], ends: &mut HashSet<String>) {
    for statement in statements {
        if let Statement::Perform(perform) = statement {
            match perform {
                PerformStatement::ProcedureName(name, _) => {
                    ends.insert(name.to_ascii_uppercase());
                }
                PerformStatement::Thru { last, .. } => {
                    ends.insert(last.to_ascii_uppercase());
                }
                PerformStatement::Times { paragraph, .. }
                | PerformStatement::Until { paragraph, .. } => {
                    ends.insert(paragraph.to_ascii_uppercase());
                }
                PerformStatement::Varying(varying) => {
                    if let Some(paragraph) = &varying.paragraph {
                        ends.insert(paragraph.to_ascii_uppercase());
                    }
                }
                PerformStatement::Inline(_) => {}
            }
        }
        for nested in stmt::nested_statements(statement) {
            collect_perform_ends(nested, ends);
        }
    }
}

pub(crate) fn expression_span(expression: &Expression) -> Span {
    match expression {
        Expression::Identifier(_, span)
        | Expression::NumericLiteral(_, span)
        | Expression::StringLiteral(_, span)
        | Expression::FigurativeConstant(_, span)
        | Expression::Subscript { span, .. }
        | Expression::RefMod { span, .. }
        | Expression::FunctionCall { span, .. }
        | Expression::BinaryOp { span, .. }
        | Expression::UnaryOp { span, .. } => *span,
    }
}

#[cfg(test)]
mod tests;
