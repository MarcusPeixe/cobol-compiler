//! Translation of analyzed COBOL programs into standalone C11.

use std::collections::HashMap;
use std::fmt::Write as _;

use super::Subprogram;
use crate::diagnostics::Diagnostic;
use crate::parser::{
    AcceptFrom, AddStatement, BinaryOperator, CallPassingMode, CallStatement, ClassKind, Condition,
    ConditionValue, DataItem, DisplayItem, DivideStatement, EvaluateChoice, EvaluateStatement,
    Expression, FileControl, GoToStatement, InitializeCategory, InitializeReplacing,
    InitializeStatement, InspectMode, InspectRegion, InspectStatement, IoHandlers, Literal,
    MultiplyStatement, OpenStatement, PerformAfter, PerformControl, PerformStatement,
    PerformVarying, ReadStatement, SearchStatement, SetKind, SetStatement, StartStatement,
    Statement, StringStatement, SubtractStatement, UnaryOperator, UnstringStatement,
    WriteStatement,
};
use crate::semantic::{AnalyzedProgram, DataType, ItemLayout, PictureInfo, Scope, SymbolKind};
use crate::source::Span;

pub const RUNTIME_HEADER: &str = include_str!("runtime.h");
pub const RUNTIME_IMPL: &str = include_str!("runtime.c");
pub const PROGRAM_MARKER: &str = "/* === COBOL PROGRAM === */\n";

/// Strips the embedded C runtime from standalone generated C source.
pub fn strip_runtime(source: &str) -> &str {
    source
        .split_once(PROGRAM_MARKER)
        .map_or(source, |(_, body)| body)
}

/// Generates C only when all encountered constructs can be translated.
pub fn generate(program: &AnalyzedProgram) -> Result<String, Vec<Diagnostic>> {
    generate_with_subprograms(program, &[])
}

/// Generates standalone C11 linking `program` with statically resolved `subprograms`.
pub fn generate_with_subprograms(
    program: &AnalyzedProgram,
    subprograms: &[Subprogram],
) -> Result<String, Vec<Diagnostic>> {
    let mut targets: HashMap<String, SubprogramTarget> = HashMap::new();
    let mut linkage_counts = Vec::with_capacity(subprograms.len());
    for (index, subprogram) in subprograms.iter().enumerate() {
        let prefix = format!("sub{index}_");
        let entry_fn = format!("{prefix}cob_entry");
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
                param_ptrs.push((format!("{prefix}cob_lnk_{linkage_index}"), size));
            }
        }
        linkage_counts.push(subprogram.analyzed.layout.linkage.len());
        targets.insert(
            subprogram.call_name.to_ascii_uppercase(),
            SubprogramTarget {
                entry_fn,
                param_ptrs,
            },
        );
    }

    let mut sub_gens = Vec::with_capacity(subprograms.len());
    for (index, subprogram) in subprograms.iter().enumerate() {
        let mut sub_gen = Generator::new(
            &subprogram.analyzed,
            format!("sub{index}_"),
            true,
            targets.clone(),
        );
        sub_gen.collect_storage();
        sub_gen.collect_files();
        sub_gen.collect_procedures();
        sub_gen.emit_module();
        sub_gens.push(sub_gen);
    }

    let mut main_gen = Generator::new(program, String::new(), false, targets);
    main_gen.collect_storage();
    main_gen.collect_files();
    main_gen.collect_procedures();
    main_gen.emit_module();

    let mut diagnostics = Vec::new();
    diagnostics.append(&mut main_gen.diagnostics);
    for sub_gen in &mut sub_gens {
        diagnostics.append(&mut sub_gen.diagnostics);
    }
    if !diagnostics.is_empty() {
        return Err(diagnostics);
    }

    let needs_return_code =
        main_gen.needs_return_code || sub_gens.iter().any(|sub_gen| sub_gen.needs_return_code);
    let mut out = String::new();
    out.push_str(RUNTIME_HEADER);
    out.push('\n');
    out.push_str(RUNTIME_IMPL);
    out.push('\n');
    out.push_str(PROGRAM_MARKER);
    if needs_return_code {
        out.push_str("static long long cob_return_code = 0;\n");
    }
    for (index, &count) in linkage_counts.iter().enumerate() {
        for linkage_index in 0..count {
            writeln!(
                out,
                "static unsigned char *sub{index}_cob_lnk_{linkage_index};"
            )
            .unwrap();
        }
        writeln!(out, "static void sub{index}_cob_entry(void);").unwrap();
    }
    if !sub_gens.is_empty() {
        out.push('\n');
    }
    for sub_gen in &sub_gens {
        out.push_str(&sub_gen.output);
        out.push('\n');
    }
    out.push_str(&main_gen.output);
    Ok(out)
}

#[derive(Clone)]
struct SubprogramTarget {
    entry_fn: String,
    param_ptrs: Vec<(String, usize)>,
}

struct Generator<'a> {
    program: &'a AnalyzedProgram,
    prefix: String,
    is_subprogram: bool,
    subprograms: HashMap<String, SubprogramTarget>,
    needs_return_code: bool,
    linkage_count: usize,
    output: String,
    diagnostics: Vec<Diagnostic>,
    items: Vec<Item>,
    indexes: Vec<Index>,
    files: Vec<File>,
    condition_names: Vec<ConditionNameDef>,
    units: Vec<Vec<Statement>>,
    paragraphs: HashMap<String, usize>,
    sections: HashMap<String, (usize, usize)>,
    in_unit: bool,
    loop_stack: Vec<LoopLabels>,
    next_temporary: usize,
}

impl<'a> Generator<'a> {
    fn new(
        program: &'a AnalyzedProgram,
        prefix: String,
        is_subprogram: bool,
        subprograms: HashMap<String, SubprogramTarget>,
    ) -> Self {
        Self {
            program,
            prefix,
            is_subprogram,
            subprograms,
            needs_return_code: false,
            linkage_count: 0,
            output: String::new(),
            diagnostics: Vec::new(),
            items: Vec::new(),
            indexes: Vec::new(),
            files: Vec::new(),
            condition_names: Vec::new(),
            units: Vec::new(),
            paragraphs: HashMap::new(),
            sections: HashMap::new(),
            in_unit: false,
            loop_stack: Vec::new(),
            next_temporary: 0,
        }
    }
}

#[derive(Clone)]
struct ConditionNameDef {
    name: String,
    qualifiers: Vec<String>,
    values: Vec<ConditionValue>,
}

struct LoopLabels {
    cycle_label: String,
    end_label: String,
    used_cycle: bool,
    used_end: bool,
}

#[derive(Clone)]
struct Dimension {
    count: usize,
    stride: usize,
}

#[derive(Clone)]
struct Item {
    declaration: DataItem,
    offset: usize,
    element_size: usize,
    picture: Option<PictureInfo>,
    dimensions: Vec<Dimension>,
    file: Option<usize>,
    linkage: Option<usize>,
    children: Vec<usize>,
    qualifiers: Vec<String>,
    redefined: bool,
    has_group_value: bool,
}

#[derive(Clone)]
struct Index {
    name: String,
    table: Span,
    count: usize,
}

#[derive(Clone, Copy, PartialEq, Eq)]
enum FileOrganization {
    Sequential,
    LineSequential,
    Indexed,
    Relative,
}

#[derive(Clone, Copy, PartialEq, Eq)]
enum FileAccessMode {
    Sequential,
    Random,
    Dynamic,
}

#[derive(Clone)]
struct File {
    index: usize,
    control: FileControl,
    record: Item,
    keys: Vec<Item>,
    key_duplicates: Vec<bool>,
    organization: FileOrganization,
    access_mode: FileAccessMode,
}

impl File {
    fn is_indexed(&self) -> bool {
        self.organization == FileOrganization::Indexed
    }

    fn is_relative_random(&self) -> bool {
        self.organization == FileOrganization::Relative
            && self.access_mode != FileAccessMode::Sequential
    }

    fn has_duplicate_keys(&self) -> bool {
        self.key_duplicates.iter().any(|&dup| dup)
    }
}

enum Binding {
    Item(usize),
    Index(usize),
    ReturnCode,
}

enum EvaluateSubject {
    Numeric(String),
    Text(String),
    Bool(bool),
}

impl Generator<'_> {
    fn collect_storage(&mut self) {
        let Some(data) = self.program.program.data_division.clone() else {
            return;
        };
        let layout = self.program.layout.clone();
        if let Some(working_storage) = data.working_storage_section {
            for (item, item_layout) in working_storage
                .data_items
                .iter()
                .zip(&layout.working_storage)
            {
                self.collect_item(item, item_layout, &[], None, None, &[], false, false);
            }
        }
        if let Some(file_section) = data.file_section {
            for (file_index, file_layout) in layout.files.iter().enumerate() {
                if let Some(file) = file_section
                    .file_descriptions
                    .iter()
                    .find(|file| file.file_name.eq_ignore_ascii_case(&file_layout.name))
                {
                    for (record, record_layout) in file.records.iter().zip(&file_layout.records) {
                        self.collect_item(
                            record,
                            record_layout,
                            &[],
                            Some(file_index),
                            None,
                            &[],
                            false,
                            false,
                        );
                    }
                }
            }
        }
        if let Some(linkage_section) = data.linkage_section {
            self.linkage_count = layout.linkage.len();
            for (linkage_index, (item, item_layout)) in linkage_section
                .data_items
                .iter()
                .zip(&layout.linkage)
                .enumerate()
            {
                self.collect_item(
                    item,
                    item_layout,
                    &[],
                    None,
                    Some(linkage_index),
                    &[],
                    false,
                    false,
                );
            }
        }
    }

    #[allow(clippy::too_many_arguments)]
    fn collect_item(
        &mut self,
        declaration: &DataItem,
        layout: &ItemLayout,
        parents: &[Dimension],
        file: Option<usize>,
        linkage: Option<usize>,
        ancestors: &[String],
        redefined: bool,
        has_group_value: bool,
    ) -> usize {
        let mut dimensions = parents.to_vec();
        if let Some(count) = layout.occurs {
            dimensions.push(Dimension {
                count,
                stride: layout.element_size,
            });
            for name in &declaration.indexed_by {
                self.indexes.push(Index {
                    name: name.clone(),
                    table: declaration.span,
                    count,
                });
            }
        }
        let mut qualifiers = Vec::with_capacity(ancestors.len() + 1);
        qualifiers.push(declaration.name.to_ascii_uppercase());
        qualifiers.extend(ancestors.iter().cloned());
        for condition in &declaration.condition_names {
            self.condition_names.push(ConditionNameDef {
                name: condition.name.to_ascii_uppercase(),
                qualifiers: qualifiers.clone(),
                values: condition.values.clone(),
            });
        }
        let is_redefined = redefined || declaration.redefines.is_some();
        let child_has_group_value =
            has_group_value || (!declaration.children.is_empty() && declaration.value.is_some());
        if declaration
            .picture
            .as_ref()
            .is_some_and(|picture| picture.to_ascii_uppercase().contains('P'))
        {
            self.unsupported(declaration.span, "PICTURE scaling position");
        }
        if layout
            .picture
            .as_ref()
            .is_some_and(|picture| effective_digits(picture) > 2048)
        {
            self.unsupported(declaration.span, "PICTURE exceeding runtime precision");
        }
        if let Some(info) = &layout.picture
            && info.edited
            && info.data_type == DataType::Numeric
            && !supported_edited_picture(&info.pattern)
        {
            self.unsupported(declaration.span, "edited PICTURE");
        }
        let item_index = self.items.len();
        self.items.push(Item {
            declaration: declaration.clone(),
            offset: layout.offset,
            element_size: layout.element_size,
            picture: layout.picture.clone(),
            dimensions: dimensions.clone(),
            file,
            linkage,
            children: Vec::new(),
            qualifiers: qualifiers.clone(),
            redefined: is_redefined,
            has_group_value,
        });
        let mut children = Vec::with_capacity(declaration.children.len());
        for (child, child_layout) in declaration.children.iter().zip(&layout.children) {
            children.push(self.collect_item(
                child,
                child_layout,
                &dimensions,
                file,
                linkage,
                &qualifiers,
                is_redefined,
                child_has_group_value,
            ));
        }
        self.items[item_index].children = children;
        item_index
    }

    fn collect_files(&mut self) {
        let controls = self
            .program
            .program
            .environment_division
            .as_ref()
            .and_then(|division| division.input_output_section.as_ref())
            .map(|section| section.file_controls.clone())
            .unwrap_or_default();
        let layouts = self.program.layout.files.clone();
        for (index, layout) in layouts.iter().enumerate() {
            let Some(control) = controls
                .iter()
                .find(|control| control.file_name.eq_ignore_ascii_case(&layout.name))
                .cloned()
            else {
                let span = self.program.program.identification_division.span;
                self.unsupported(span, "file without SELECT");
                continue;
            };
            if layout.records.len() != 1 || layout.record_size == 0 {
                self.unsupported(control.span, "file with multiple or empty records");
                continue;
            }
            let Some(record) = self
                .items
                .iter()
                .find(|item| item.file == Some(index) && item.declaration.level == 1)
                .cloned()
            else {
                self.unsupported(control.span, "file without a record layout");
                continue;
            };
            let organization = match control
                .organization
                .as_deref()
                .map(str::to_ascii_uppercase)
                .as_deref()
            {
                None | Some("SEQUENTIAL") => FileOrganization::Sequential,
                Some("LINE SEQUENTIAL") => FileOrganization::LineSequential,
                Some("INDEXED") => FileOrganization::Indexed,
                Some("RELATIVE") => FileOrganization::Relative,
                _ => {
                    self.unsupported(control.span, "file organization");
                    continue;
                }
            };
            let access_mode = match control
                .access_mode
                .as_deref()
                .map(str::to_ascii_uppercase)
                .as_deref()
            {
                None | Some("SEQUENTIAL") => FileAccessMode::Sequential,
                Some("RANDOM") => FileAccessMode::Random,
                Some("DYNAMIC") => FileAccessMode::Dynamic,
                _ => {
                    self.unsupported(control.span, "file access mode");
                    continue;
                }
            };
            let indexed = organization == FileOrganization::Indexed;
            if matches!(
                organization,
                FileOrganization::Sequential | FileOrganization::LineSequential
            ) && access_mode != FileAccessMode::Sequential
            {
                self.unsupported(control.span, "sequential access mode");
            }
            if !indexed && (control.record_key.is_some() || !control.alternate_keys.is_empty()) {
                self.unsupported(control.span, "keys on a sequential file");
            }
            if organization == FileOrganization::Relative
                && access_mode != FileAccessMode::Sequential
            {
                if let Some(relative_key) = &control.relative_key {
                    if let Some((_, item)) = self.field_expression(relative_key)
                        && !item_is_numeric(&item)
                    {
                        self.unsupported(expression_span(relative_key), "non-numeric RELATIVE KEY");
                    }
                } else {
                    self.unsupported(control.span, "relative file without RELATIVE KEY");
                }
            }
            if control.assign_to.is_none() {
                self.unsupported(control.span, "file without ASSIGN");
            }
            let mut keys = Vec::new();
            let mut key_duplicates = Vec::new();
            for (key, duplicates) in control.record_key.iter().map(|key| (key, false)).chain(
                control
                    .alternate_keys
                    .iter()
                    .map(|key| (&key.expression, key.duplicates)),
            ) {
                let Expression::Identifier(name, span) = key else {
                    self.unsupported(expression_span(key), "file key expression");
                    continue;
                };
                match self.resolve(name, *span) {
                    Some(Binding::Item(item_index)) => {
                        let item = &self.items[item_index];
                        if item.file == Some(index)
                            && item.dimensions.is_empty()
                            && !item.picture.as_ref().is_some_and(|picture| picture.edited)
                            && item.offset + item.element_size <= layout.record_size
                        {
                            keys.push(item.clone());
                            key_duplicates.push(duplicates);
                        } else {
                            self.unsupported(*span, "file key layout");
                        }
                    }
                    Some(_) => self.unsupported(*span, "file key layout"),
                    None => {}
                }
            }
            if indexed && control.record_key.is_none() {
                self.unsupported(control.span, "indexed file without a record key");
            }
            self.files.push(File {
                index,
                control,
                record,
                keys,
                key_duplicates,
                organization,
                access_mode,
            });
        }
    }

    fn collect_procedures(&mut self) {
        let Some(division) = self.program.program.procedure_division.clone() else {
            return;
        };
        for paragraph in &division.paragraphs {
            if division.sections.iter().any(|section| {
                section
                    .paragraphs
                    .iter()
                    .any(|member| member.span == paragraph.span)
            }) {
                continue;
            }
            let number = self.units.len();
            self.units.push(paragraph.statements.clone());
            self.paragraphs
                .entry(paragraph.name.to_ascii_uppercase())
                .or_insert(number);
        }
        for section in &division.sections {
            let first = self.units.len();
            if !section.statements.is_empty() || section.paragraphs.is_empty() {
                self.units.push(section.statements.clone());
            }
            for paragraph in &section.paragraphs {
                let number = self.units.len();
                self.units.push(paragraph.statements.clone());
                self.paragraphs
                    .entry(paragraph.name.to_ascii_uppercase())
                    .or_insert(number);
            }
            let last = self.units.len() - 1;
            self.sections
                .entry(section.name.to_ascii_uppercase())
                .or_insert((first, last));
        }
    }

    fn procedure_range(&self, name: &str) -> Option<(usize, usize)> {
        let upper = name.to_ascii_uppercase();
        self.paragraphs
            .get(&upper)
            .map(|&index| (index, index))
            .or_else(|| self.sections.get(&upper).copied())
    }

    fn emit_module(&mut self) {
        let prefix = self.prefix.clone();
        if !self.is_subprogram {
            for linkage_index in 0..self.linkage_count {
                writeln!(
                    self.output,
                    "static unsigned char *{prefix}cob_lnk_{linkage_index};"
                )
                .unwrap();
            }
        } else {
            writeln!(self.output, "static int {prefix}cob_initialized = 0;").unwrap();
            writeln!(self.output, "static int {prefix}cob_returning = 0;").unwrap();
        }
        writeln!(
            self.output,
            "static unsigned char {prefix}cob_ws[{}];",
            self.program.layout.working_storage_size.max(1)
        )
        .unwrap();
        for (index, file) in self.program.layout.files.iter().enumerate() {
            writeln!(
                self.output,
                "static unsigned char {prefix}cob_file_buffer_{index}[{}];",
                file.record_size.max(1)
            )
            .unwrap();
        }
        for index in 0..self.indexes.len() {
            writeln!(self.output, "static long long {prefix}cob_index_{index};").unwrap();
        }
        for file in &self.files {
            if !file.keys.is_empty() {
                writeln!(
                    self.output,
                    "static const CobKey {prefix}cob_keys_{}[] = {{",
                    file.index
                )
                .unwrap();
                for key in &file.keys {
                    let (digits, scale, kind, signed) = match &key.picture {
                        Some(picture) if picture.data_type == DataType::Numeric => (
                            picture.digits,
                            picture.scale,
                            1,
                            usize::from(picture.signed),
                        ),
                        _ => (0, 0, 0, 0),
                    };
                    writeln!(
                        self.output,
                        "    {{{}, {}, {digits}, {scale}, {kind}, {signed}}},",
                        key.offset, key.element_size
                    )
                    .unwrap();
                }
                self.output.push_str("};\n");
            }
            if file.has_duplicate_keys() {
                let flags: Vec<&str> = file
                    .key_duplicates
                    .iter()
                    .map(|&dup| if dup { "1" } else { "0" })
                    .collect();
                writeln!(
                    self.output,
                    "static const int {prefix}cob_key_dups_{}[] = {{{}}};",
                    file.index,
                    flags.join(", ")
                )
                .unwrap();
            }
            writeln!(
                self.output,
                "static CobFile {prefix}cob_file_{};",
                file.index
            )
            .unwrap();
        }
        self.output.push('\n');
        self.emit_initialization();

        let statements = self
            .program
            .program
            .procedure_division
            .as_ref()
            .map(|division| division.statements.clone())
            .unwrap_or_default();

        if !self.units.is_empty() {
            writeln!(
                self.output,
                "static void {prefix}cob_run(int unit, int end_unit);"
            )
            .unwrap();
            for index in 0..self.units.len() {
                writeln!(self.output, "static int {prefix}cob_unit_{index}(void);").unwrap();
            }
            self.output.push('\n');

            writeln!(
                self.output,
                "static void {prefix}cob_run(int unit, int end_unit) {{"
            )
            .unwrap();
            writeln!(
                self.output,
                "    while (unit >= 0 && unit < {}) {{",
                self.units.len()
            )
            .unwrap();
            self.output.push_str("        int current = unit;\n");
            self.output.push_str("        int next;\n");
            self.output.push_str("        switch (current) {\n");
            for index in 0..self.units.len() {
                writeln!(
                    self.output,
                    "            case {index}: next = {prefix}cob_unit_{index}(); break;"
                )
                .unwrap();
            }
            self.output
                .push_str("            default: cob_fail(\"invalid procedure unit\"); return;\n");
            self.output.push_str("        }\n");
            if self.is_subprogram {
                writeln!(self.output, "        if ({prefix}cob_returning) {{").unwrap();
                self.output.push_str("            return;\n");
                self.output.push_str("        }\n");
            }
            self.output.push_str("        if (next == -1) {\n");
            self.output
                .push_str("            if (current == end_unit) {\n");
            self.output.push_str("                return;\n");
            self.output.push_str("            }\n");
            self.output.push_str("            unit = current + 1;\n");
            self.output.push_str("        } else {\n");
            self.output.push_str("            unit = next;\n");
            self.output.push_str("        }\n");
            self.output.push_str("    }\n");
            if !self.is_subprogram {
                self.output.push_str("    if (end_unit >= 0) {\n");
                self.output.push_str("        exit(EXIT_SUCCESS);\n");
                self.output.push_str("    }\n");
            } else {
                self.output.push_str("    (void)end_unit;\n");
            }
            self.output.push_str("}\n\n");

            for (index, unit_statements) in self.units.clone().iter().enumerate() {
                self.in_unit = true;
                writeln!(self.output, "static int {prefix}cob_unit_{index}(void) {{").unwrap();
                for statement in unit_statements {
                    self.emit_statement(statement, 1);
                }
                debug_assert!(self.loop_stack.is_empty());
                self.in_unit = false;
                self.output.push_str("    return -1;\n}\n\n");
            }
        }

        self.in_unit = false;
        if self.is_subprogram {
            writeln!(self.output, "static void {prefix}cob_entry(void) {{").unwrap();
            writeln!(self.output, "    if (!{prefix}cob_initialized) {{").unwrap();
            writeln!(self.output, "        {prefix}cob_initialize();").unwrap();
            writeln!(self.output, "        {prefix}cob_initialized = 1;").unwrap();
            self.output.push_str("    }\n");
            writeln!(self.output, "    {prefix}cob_returning = 0;").unwrap();
            writeln!(self.output, "    (void){prefix}cob_returning;").unwrap();
            for statement in &statements {
                self.emit_statement(statement, 1);
            }
            debug_assert!(self.loop_stack.is_empty());
            if !self.units.is_empty() {
                writeln!(self.output, "    {prefix}cob_run(0, -1);").unwrap();
            }
            self.output.push_str("}\n");
        } else {
            writeln!(
                self.output,
                "int main(void) {{\n    {prefix}cob_initialize();"
            )
            .unwrap();
            if self.needs_return_code {
                self.output.push_str("    (void)cob_return_code;\n");
            }
            for statement in &statements {
                self.emit_statement(statement, 1);
            }
            debug_assert!(self.loop_stack.is_empty());
            if !self.units.is_empty() {
                writeln!(self.output, "    {prefix}cob_run(0, -1);").unwrap();
            }
            self.output.push_str("    return EXIT_SUCCESS;\n}\n");
        }
    }

    fn emit_initialization(&mut self) {
        let prefix = self.prefix.clone();
        writeln!(self.output, "static void {prefix}cob_initialize(void) {{").unwrap();
        self.line(
            1,
            &format!("memset({prefix}cob_ws, ' ', sizeof({prefix}cob_ws));"),
        );
        for index in 0..self.program.layout.files.len() {
            self.line(
                1,
                &format!(
                    "memset({prefix}cob_file_buffer_{index}, ' ', sizeof({prefix}cob_file_buffer_{index}));"
                ),
            );
        }
        for index in 0..self.indexes.len() {
            self.line(1, &format!("{prefix}cob_index_{index} = 0;"));
        }
        for linkage_index in 0..self.linkage_count {
            self.line(1, &format!("(void){prefix}cob_lnk_{linkage_index};"));
        }
        for (item_index, item) in self.items.clone().iter().enumerate() {
            if item.redefined || item.linkage.is_some() {
                continue;
            }
            let is_group = !item.declaration.children.is_empty();
            if is_group {
                if item.declaration.value.is_none() {
                    continue;
                }
            } else if (item.has_group_value || !item_is_numeric(item))
                && item.declaration.value.is_none()
            {
                continue;
            }
            let mut offset = item.offset.to_string();
            for (dimension_index, dimension) in item.dimensions.iter().enumerate() {
                let variable = format!("cob_init_{item_index}_{dimension_index}");
                self.line(
                    dimension_index + 1,
                    &format!(
                        "for (size_t {variable} = 0; {variable} < {}; ++{variable}) {{",
                        dimension.count
                    ),
                );
                write!(offset, " + {variable} * {}", dimension.stride).unwrap();
            }
            let indent = item.dimensions.len() + 1;
            let field = self.field_for_item(item, &offset);
            if !is_group
                && item
                    .picture
                    .as_ref()
                    .is_some_and(|picture| picture.data_type == DataType::Numeric)
            {
                self.line(
                    indent,
                    &format!("(void)cob_store({field}, cob_num_integer(0), 0);"),
                );
            }
            if let Some(value) = &item.declaration.value {
                self.emit_initial_value(item, &field, value, indent);
            }
            for dimension_index in (0..item.dimensions.len()).rev() {
                self.line(dimension_index + 1, "}");
            }
        }
        let prefix = self.prefix.clone();
        for file in self.files.clone() {
            self.line(
                1,
                &format!(
                    "{prefix}cob_file_{0}.record = {prefix}cob_file_buffer_{0};",
                    file.index
                ),
            );
            self.line(
                1,
                &format!(
                    "{prefix}cob_file_{}.record_size = {};",
                    file.index, file.record.element_size
                ),
            );
            self.line(
                1,
                &format!(
                    "{prefix}cob_file_{}.indexed = {};",
                    file.index,
                    usize::from(file.is_indexed())
                ),
            );
            match file.organization {
                FileOrganization::LineSequential => {
                    self.line(
                        1,
                        &format!(
                            "{prefix}cob_file_{}.organization = COB_ORG_LINE_SEQUENTIAL;",
                            file.index
                        ),
                    );
                }
                FileOrganization::Relative => {
                    self.line(
                        1,
                        &format!(
                            "{prefix}cob_file_{}.organization = COB_ORG_RELATIVE;",
                            file.index
                        ),
                    );
                }
                FileOrganization::Sequential | FileOrganization::Indexed => {}
            }
            if file.is_relative_random() {
                let access = match file.access_mode {
                    FileAccessMode::Random => "COB_ACCESS_RANDOM",
                    FileAccessMode::Dynamic => "COB_ACCESS_DYNAMIC",
                    FileAccessMode::Sequential => "COB_ACCESS_SEQUENTIAL",
                };
                self.line(
                    1,
                    &format!("{prefix}cob_file_{}.access_mode = {access};", file.index),
                );
            }
            if !file.keys.is_empty() {
                self.line(
                    1,
                    &format!(
                        "{prefix}cob_file_{0}.keys = {prefix}cob_keys_{0};",
                        file.index
                    ),
                );
                self.line(
                    1,
                    &format!(
                        "{prefix}cob_file_{}.key_count = {};",
                        file.index,
                        file.keys.len()
                    ),
                );
            }
            if file.has_duplicate_keys() {
                self.line(
                    1,
                    &format!(
                        "{prefix}cob_file_{0}.key_duplicates = {prefix}cob_key_dups_{0};",
                        file.index
                    ),
                );
            }
            if let Some(status) = &file.control.file_status
                && let Some((field, item)) = self.field_expression(status)
            {
                if item.element_size < 2 {
                    self.unsupported(expression_span(status), "short FILE STATUS item");
                } else {
                    self.line(
                        1,
                        &format!("{prefix}cob_file_{}.status = {field};", file.index),
                    );
                    self.line(
                        1,
                        &format!("{prefix}cob_file_{}.has_status = 1;", file.index),
                    );
                }
            }
        }
        self.output.push_str("}\n\n");
    }

    fn emit_initial_value(&mut self, item: &Item, field: &str, value: &Literal, indent: usize) {
        let numeric = item.declaration.children.is_empty() && item_is_numeric(item);
        match value {
            Literal::Numeric(value, _) | Literal::String(value, _) => {
                if numeric {
                    self.line(
                        indent,
                        &format!(
                            "(void)cob_store({field}, cob_num_parse({}, {}), 0);",
                            c_string(value),
                            value.len()
                        ),
                    );
                } else {
                    self.line(
                        indent,
                        &format!(
                            "cob_move_text({field}, cob_text({}, {}));",
                            c_string(value),
                            value.len()
                        ),
                    );
                }
            }
            Literal::FigurativeConstant(value, span) => {
                self.emit_fill(field, numeric, value, *span, indent);
            }
            Literal::All(value, _) => self.line(
                indent,
                &format!(
                    "cob_fill_all({field}, cob_text({}, {}));",
                    c_string(value),
                    value.len()
                ),
            ),
        }
    }

    fn field_for_item(&mut self, item: &Item, offset: &str) -> String {
        let storage = if let Some(linkage_index) = item.linkage {
            format!("{}cob_lnk_{linkage_index}", self.prefix)
        } else if let Some(index) = item.file {
            format!("{}cob_file_buffer_{index}", self.prefix)
        } else {
            format!("{}cob_ws", self.prefix)
        };
        let (digits, scale, kind, signed, picture) = match &item.picture {
            Some(picture) if picture.data_type == DataType::Numeric => {
                let expanded = if picture.edited {
                    picture.pattern.clone()
                } else {
                    String::new()
                };
                (
                    effective_digits(picture),
                    picture.scale,
                    if picture.edited { 2 } else { 1 },
                    usize::from(picture.signed),
                    expanded,
                )
            }
            _ => (0, 0, 0, 0, String::new()),
        };
        format!(
            "cob_field({storage} + ({offset}), {}, {digits}, {scale}, {kind}, {signed}, {})",
            item.element_size,
            c_string(&picture)
        )
    }

    fn resolve(&mut self, name: &str, span: Span) -> Option<Binding> {
        let symbols = self
            .program
            .symbol_table
            .lookup_data_name(name, Scope::Global);
        if symbols.is_empty() && name.eq_ignore_ascii_case("RETURN-CODE") {
            self.needs_return_code = true;
            return Some(Binding::ReturnCode);
        }
        let [symbol] = symbols.as_slice() else {
            self.unsupported(span, "unresolved or ambiguous data name");
            return None;
        };
        match symbol.kind {
            SymbolKind::DataItem => {
                if let Some(item) = self
                    .items
                    .iter()
                    .position(|item| item.declaration.span == symbol.span)
                {
                    Some(Binding::Item(item))
                } else {
                    self.unsupported(span, "data item without storage");
                    None
                }
            }
            SymbolKind::IndexName => {
                if let Some(index) = self
                    .indexes
                    .iter()
                    .position(|index| index.name.eq_ignore_ascii_case(&symbol.name))
                {
                    Some(Binding::Index(index))
                } else {
                    self.unsupported(span, "index without a table");
                    None
                }
            }
            _ => {
                self.unsupported(span, "data reference");
                None
            }
        }
    }

    fn field_expression(&mut self, expression: &Expression) -> Option<(String, Item)> {
        if let Expression::RefMod {
            base,
            start,
            length,
            ..
        } = expression
        {
            let (base_field, base_item) = self.field_expression(base)?;
            let start_expr = self.numeric_expression(start, None)?;
            let (has_len, len_expr) = match length {
                Some(length) => (1, self.numeric_expression(length, None)?),
                None => (0, "cob_num_integer(0)".to_string()),
            };
            let refmod_item = Item {
                picture: None,
                dimensions: Vec::new(),
                children: Vec::new(),
                ..base_item
            };
            return Some((
                format!("cob_refmod({base_field}, {start_expr}, {has_len}, {len_expr})"),
                refmod_item,
            ));
        }
        let (name, indices, span) = match expression {
            Expression::Identifier(name, span) => (name, &[][..], *span),
            Expression::Subscript {
                name,
                indices,
                span,
            } => (name, indices.as_slice(), *span),
            _ => {
                self.unsupported(expression_span(expression), "storage reference");
                return None;
            }
        };
        let Binding::Item(item_index) = self.resolve(name, span)? else {
            self.unsupported(span, "index as a storage item");
            return None;
        };
        let item = self.items[item_index].clone();
        if item.dimensions.len() != indices.len() {
            self.unsupported(span, "table reference without matching subscripts");
            return None;
        }
        let mut offset = item.offset.to_string();
        for (dimension, index) in item.dimensions.iter().zip(indices) {
            let value = self.numeric_expression(index, None)?;
            write!(
                offset,
                " + cob_index({value}, {}) * {}",
                dimension.count, dimension.stride
            )
            .unwrap();
        }
        let field = self.field_for_item(&item, &offset);
        Some((field, item))
    }

    fn numeric_expression(
        &mut self,
        expression: &Expression,
        power_scale: Option<usize>,
    ) -> Option<String> {
        self.numeric_expression_checked(expression, power_scale, None)
    }

    fn numeric_expression_checked(
        &mut self,
        expression: &Expression,
        power_scale: Option<usize>,
        size_error: Option<usize>,
    ) -> Option<String> {
        match expression {
            Expression::NumericLiteral(value, _) => Some(format!(
                "cob_num_parse({}, {})",
                c_string(value),
                value.len()
            )),
            Expression::FigurativeConstant(value, _) if is_zero(value) => {
                Some("cob_num_integer(0)".to_string())
            }
            Expression::Identifier(name, span) => match self.resolve(name, *span)? {
                Binding::Index(index) => {
                    Some(format!("cob_num_integer({}cob_index_{index})", self.prefix))
                }
                Binding::ReturnCode => Some("cob_num_integer(cob_return_code)".to_string()),
                Binding::Item(_) => {
                    let (field, item) = self.field_expression(expression)?;
                    if !item_is_numeric(&item) {
                        self.unsupported(*span, "non-numeric arithmetic operand");
                        None
                    } else {
                        Some(format!("cob_load({field})"))
                    }
                }
            },
            Expression::Subscript { span, .. } => {
                let (field, item) = self.field_expression(expression)?;
                if !item_is_numeric(&item) {
                    self.unsupported(*span, "non-numeric arithmetic operand");
                    None
                } else {
                    Some(format!("cob_load({field})"))
                }
            }
            Expression::UnaryOp { op, operand, .. } => {
                let operand = self.numeric_expression_checked(operand, None, size_error)?;
                Some(match op {
                    UnaryOperator::Plus => operand,
                    UnaryOperator::Minus => format!("cob_num_negate({operand})"),
                })
            }
            Expression::BinaryOp {
                left,
                op,
                right,
                span,
            } => {
                let left = self.numeric_expression_checked(left, None, size_error)?;
                let right = self.numeric_expression_checked(right, None, size_error)?;
                match op {
                    BinaryOperator::Add => Some(format!("cob_num_add({left}, {right})")),
                    BinaryOperator::Subtract => Some(format!("cob_num_subtract({left}, {right})")),
                    BinaryOperator::Multiply => Some(format!("cob_num_multiply({left}, {right})")),
                    BinaryOperator::Divide => match size_error {
                        Some(id) => Some(format!(
                            "cob_num_divide_checked({left}, {right}, &cob_size_{id})"
                        )),
                        None => Some(format!("cob_num_divide({left}, {right})")),
                    },
                    BinaryOperator::Power => {
                        let scale = power_scale.unwrap_or(18);
                        match size_error {
                            Some(id) => Some(format!(
                                "cob_num_power_checked({left}, {right}, {scale}, &cob_size_{id})"
                            )),
                            None => Some(format!("cob_num_power({left}, {right}, {scale})")),
                        }
                    }
                    _ => {
                        self.unsupported(*span, "relational arithmetic expression");
                        None
                    }
                }
            }
            Expression::FunctionCall {
                name,
                arguments,
                span,
            } => {
                let upper = name.to_ascii_uppercase();
                match (upper.as_str(), arguments.as_slice()) {
                    ("LENGTH", [arg]) => {
                        if let Some((arg_name, indices, arg_span)) = expr_name_and_indices(arg) {
                            match self.resolve(arg_name, arg_span)? {
                                Binding::Item(idx) => {
                                    let _ = indices;
                                    return Some(format!(
                                        "cob_num_integer({})",
                                        self.items[idx].element_size
                                    ));
                                }
                                Binding::Index(_) | Binding::ReturnCode => {}
                            }
                        }
                        let text = self.text_expression(arg)?;
                        Some(format!("cob_num_integer((long long)({text}).length)"))
                    }
                    ("ORD", [arg]) => {
                        let text = self.text_expression(arg)?;
                        Some(format!("cob_func_ord({text})"))
                    }
                    ("MOD", [left, right]) => {
                        let left = self.numeric_expression_checked(left, None, size_error)?;
                        let right = self.numeric_expression_checked(right, None, size_error)?;
                        let err_ptr = size_error
                            .map_or_else(|| "NULL".to_string(), |id| format!("&cob_size_{id}"));
                        Some(format!("cob_func_mod({left}, {right}, {err_ptr})"))
                    }
                    ("INTEGER-OF-DATE", [arg]) => {
                        let value = self.numeric_expression_checked(arg, None, size_error)?;
                        Some(format!("cob_func_integer_of_date({value})"))
                    }
                    _ => {
                        self.unsupported(*span, "intrinsic function");
                        None
                    }
                }
            }
            _ => {
                self.unsupported(expression_span(expression), "numeric expression");
                None
            }
        }
    }

    fn text_expression(&mut self, expression: &Expression) -> Option<String> {
        match expression {
            Expression::StringLiteral(value, _) => {
                Some(format!("cob_text({}, {})", c_string(value), value.len()))
            }
            Expression::FigurativeConstant(value, span) => match value.as_str() {
                "SPACE" | "SPACES" => Some("cob_text(\" \", 1)".to_string()),
                "ZERO" | "ZEROS" | "ZEROES" => Some("cob_text(\"0\", 1)".to_string()),
                "LOW-VALUE" | "LOW-VALUES" | "NULL" | "NULLS" => {
                    Some("cob_text(\"\\0\", 1)".to_string())
                }
                "HIGH-VALUE" | "HIGH-VALUES" => Some("cob_text(\"\\377\", 1)".to_string()),
                "QUOTE" | "QUOTES" => Some("cob_text(\"\\\"\", 1)".to_string()),
                _ => {
                    self.unsupported(*span, "figurative constant");
                    None
                }
            },
            Expression::Identifier(_, _)
            | Expression::Subscript { .. }
            | Expression::RefMod { .. } => {
                let (field, _) = self.field_expression(expression)?;
                Some(format!("cob_field_text({field})"))
            }
            Expression::FunctionCall {
                name,
                arguments,
                span,
            } => {
                let upper = name.to_ascii_uppercase();
                match (upper.as_str(), arguments.as_slice()) {
                    ("UPPER-CASE", [arg]) => {
                        let text = self.text_expression(arg)?;
                        Some(format!("cob_func_upper({text})"))
                    }
                    ("LOWER-CASE", [arg]) => {
                        let text = self.text_expression(arg)?;
                        Some(format!("cob_func_lower({text})"))
                    }
                    ("REVERSE", [arg]) => {
                        let text = self.text_expression(arg)?;
                        Some(format!("cob_func_reverse({text})"))
                    }
                    _ => {
                        self.unsupported(*span, "intrinsic function");
                        None
                    }
                }
            }
            _ => {
                self.unsupported(expression_span(expression), "text expression");
                None
            }
        }
    }

    fn emit_fill(&mut self, field: &str, numeric: bool, value: &str, span: Span, indent: usize) {
        if numeric && is_zero(value) {
            self.line(
                indent,
                &format!("(void)cob_store({field}, cob_num_integer(0), 0);"),
            );
            return;
        }
        let Some(byte) = figurative_c_byte(value) else {
            self.unsupported(span, "figurative constant");
            return;
        };
        if numeric {
            self.unsupported(span, "figurative constant for numeric item");
        } else {
            self.line(indent, &format!("cob_fill({field}, {byte});"));
        }
    }

    fn emit_statement(&mut self, statement: &Statement, indent: usize) {
        match statement {
            Statement::Display(display) => {
                for item in &display.items {
                    match item {
                        DisplayItem::String(value, _)
                        | DisplayItem::Expression(Expression::StringLiteral(value, _)) => {
                            self.line(
                                indent,
                                &format!("cob_display({}, {});", c_string(value), value.len()),
                            );
                        }
                        DisplayItem::Expression(expression) => {
                            self.emit_display(expression, indent)
                        }
                    }
                }
                if !display.no_advancing {
                    self.line(indent, "cob_display(\"\\n\", 1);");
                }
            }
            Statement::Move(value) => {
                if value.corresponding {
                    self.emit_move_corresponding(&value.source, &value.targets, value.span, indent);
                } else {
                    self.emit_move(&value.source, &value.targets, indent);
                }
            }
            Statement::Initialize(value) => self.emit_initialize(value, indent),
            Statement::Accept(value) => {
                if let Some((field, _)) = self.field_expression(&value.target) {
                    if let Some(from) = value.from {
                        let mode = match from {
                            AcceptFrom::Date => 0,
                            AcceptFrom::DateYyyyMmDd => 1,
                            AcceptFrom::Day => 2,
                            AcceptFrom::DayYyyyDdd => 3,
                            AcceptFrom::DayOfWeek => 4,
                            AcceptFrom::Time => 5,
                        };
                        self.line(indent, &format!("cob_accept_from({field}, {mode});"));
                    } else {
                        self.line(indent, &format!("cob_accept({field});"));
                    }
                }
            }
            Statement::Compute(value) => self.emit_compute(value, indent),
            Statement::Add(value) => self.emit_add(value, indent),
            Statement::Subtract(value) => self.emit_subtract(value, indent),
            Statement::Multiply(value) => self.emit_multiply(value, indent),
            Statement::Divide(value) => self.emit_divide(value, indent),
            Statement::String(value) => self.emit_string(value, indent),
            Statement::Unstring(value) => self.emit_unstring(value, indent),
            Statement::If(value) => {
                if let Some(condition) = self.condition(&value.condition) {
                    self.line(indent, &format!("if ({condition}) {{"));
                    self.emit_block(&value.then_statements, indent + 1);
                    if let Some(otherwise) = &value.else_statements {
                        self.line(indent, "} else {");
                        self.emit_block(otherwise, indent + 1);
                    }
                    self.line(indent, "}");
                }
            }
            Statement::Perform(value) => self.emit_perform(value, indent),
            Statement::Set(value) => self.emit_set(value, indent),
            Statement::Search(value) => self.emit_search(value, indent),
            Statement::Inspect(value) => self.emit_inspect(value, indent),
            Statement::Evaluate(value) => self.emit_evaluate(value, indent),
            Statement::Open(value) => self.emit_open(value, indent),
            Statement::Close(value) => {
                for (name, span) in &value.files {
                    if let Some(file) = self.file(name, *span) {
                        let temporary = self.temporary();
                        let prefix = self.prefix.clone();
                        self.line(indent, "{");
                        self.line(
                            indent + 1,
                            &format!(
                                "int cob_status_{temporary} = cob_file_close(&{prefix}cob_file_{});",
                                file.index
                            ),
                        );
                        self.line(
                            indent + 1,
                            &format!(
                                "cob_file_check(&{prefix}cob_file_{}, cob_status_{temporary}, 0);",
                                file.index
                            ),
                        );
                        self.line(indent, "}");
                    }
                }
            }
            Statement::Read(value) => self.emit_read(value, indent),
            Statement::Write(value) => self.emit_write(value, indent),
            Statement::Start(value) => self.emit_start(value, indent),
            Statement::Call(call) => self.emit_call(call, indent),
            Statement::Continue(_) | Statement::Exit(_) | Statement::Paragraph(..) => {}
            Statement::ExitProgram(_) => {
                if self.is_subprogram {
                    self.line(indent, &format!("{}cob_returning = 1;", self.prefix));
                    self.line(
                        indent,
                        if self.in_unit {
                            "return -2;"
                        } else {
                            "return;"
                        },
                    );
                }
            }
            Statement::ExitParagraph(span) => {
                if self.in_unit {
                    self.line(indent, "return -1;");
                } else {
                    self.unsupported(*span, "EXIT PARAGRAPH outside a paragraph");
                }
            }
            Statement::ExitPerform { cycle, span } => match self.loop_stack.last_mut() {
                Some(labels) => {
                    let target = if *cycle {
                        labels.used_cycle = true;
                        labels.cycle_label.clone()
                    } else {
                        labels.used_end = true;
                        labels.end_label.clone()
                    };
                    self.line(indent, &format!("goto {target};"));
                }
                None => self.unsupported(*span, "EXIT PERFORM outside inline PERFORM"),
            },
            Statement::GoTo(go_to) => self.emit_go_to(go_to, indent),
            Statement::StopRun(_) => {
                self.line(indent, "exit(EXIT_SUCCESS);");
            }
            Statement::Goback(_) => {
                if self.is_subprogram {
                    self.line(indent, &format!("{}cob_returning = 1;", self.prefix));
                    self.line(
                        indent,
                        if self.in_unit {
                            "return -2;"
                        } else {
                            "return;"
                        },
                    );
                } else {
                    self.line(indent, "exit(EXIT_SUCCESS);");
                }
            }
        }
    }

    fn emit_call(&mut self, call: &CallStatement, indent: usize) {
        let Expression::StringLiteral(name, _) = &call.program else {
            self.unsupported(call.span, "statement");
            return;
        };
        let Some(target) = self.subprograms.get(&name.to_ascii_uppercase()).cloned() else {
            self.unsupported(call.span, "statement");
            return;
        };
        let mut temps_to_free = Vec::new();
        self.line(indent, "{");
        for (arg, (ptr_name, param_size)) in call.using.iter().zip(target.param_ptrs.iter()) {
            let arg_is_field = matches!(
                arg.expression,
                Expression::Identifier(..)
                    | Expression::Subscript { .. }
                    | Expression::RefMod { .. }
            ) && !self.is_return_code(&arg.expression);
            if arg.mode == CallPassingMode::Reference && arg_is_field {
                if let Some((field_expr, _)) = self.field_expression(&arg.expression) {
                    self.line(indent + 1, &format!("{ptr_name} = ({field_expr}).data;"));
                }
            } else if arg_is_field {
                if let Some((field_expr, item)) = self.field_expression(&arg.expression) {
                    let temp = self.temporary();
                    let copy_size = item.element_size.max(*param_size).max(1);
                    self.line(
                        indent + 1,
                        &format!("CobField cob_argf_{temp} = {field_expr};"),
                    );
                    self.line(
                        indent + 1,
                        &format!("unsigned char *cob_arg_{temp} = malloc({copy_size});"),
                    );
                    self.line(
                        indent + 1,
                        &format!("if (cob_arg_{temp} == NULL) cob_fail(\"out of memory\");"),
                    );
                    self.line(
                        indent + 1,
                        &format!("memset(cob_arg_{temp}, ' ', {copy_size});"),
                    );
                    self.line(
                        indent + 1,
                        &format!(
                            "memcpy(cob_arg_{temp}, cob_argf_{temp}.data, cob_argf_{temp}.length < {copy_size} ? cob_argf_{temp}.length : {copy_size});"
                        ),
                    );
                    self.line(indent + 1, &format!("{ptr_name} = cob_arg_{temp};"));
                    temps_to_free.push(format!("cob_arg_{temp}"));
                }
            } else if self.expression_is_numeric(&arg.expression) == Some(true) {
                if let Some(num_expr) = self.numeric_expression(&arg.expression, None) {
                    let temp = self.temporary();
                    let copy_size = (*param_size).max(1);
                    self.line(
                        indent + 1,
                        &format!("unsigned char *cob_arg_{temp} = malloc({copy_size});"),
                    );
                    self.line(
                        indent + 1,
                        &format!("if (cob_arg_{temp} == NULL) cob_fail(\"out of memory\");"),
                    );
                    self.line(
                        indent + 1,
                        &format!(
                            "(void)cob_store(cob_field(cob_arg_{temp}, {copy_size}, {copy_size}, 0, 1, 0, \"\"), {num_expr}, 0);"
                        ),
                    );
                    self.line(indent + 1, &format!("{ptr_name} = cob_arg_{temp};"));
                    temps_to_free.push(format!("cob_arg_{temp}"));
                }
            } else if let Some(text_expr) = self.text_expression(&arg.expression) {
                let temp = self.temporary();
                let copy_size = (*param_size).max(1);
                self.line(
                    indent + 1,
                    &format!("unsigned char *cob_arg_{temp} = malloc({copy_size});"),
                );
                self.line(
                    indent + 1,
                    &format!("if (cob_arg_{temp} == NULL) cob_fail(\"out of memory\");"),
                );
                self.line(
                    indent + 1,
                    &format!(
                        "cob_move_text(cob_field(cob_arg_{temp}, {copy_size}, 0, 0, 0, 0, \"\"), {text_expr});"
                    ),
                );
                self.line(indent + 1, &format!("{ptr_name} = cob_arg_{temp};"));
                temps_to_free.push(format!("cob_arg_{temp}"));
            }
        }
        self.line(indent + 1, &format!("{}();", target.entry_fn));
        for temp in temps_to_free {
            self.line(indent + 1, &format!("free({temp});"));
        }
        if let Some(returning) = &call.returning {
            self.needs_return_code = true;
            self.arithmetic_store(
                returning,
                "cob_num_integer(cob_return_code)",
                None,
                indent + 1,
            );
        }
        self.line(indent, "}");
    }

    fn emit_block(&mut self, statements: &[Statement], indent: usize) {
        for statement in statements {
            self.emit_statement(statement, indent);
        }
    }

    fn emit_cob_run_call(&mut self, first: usize, last: usize, indent: usize) {
        self.line(indent, &format!("{}cob_run({first}, {last});", self.prefix));
        if self.is_subprogram {
            let ret = if self.in_unit {
                "return -2;"
            } else {
                "return;"
            };
            self.line(indent, &format!("if ({}cob_returning) {ret}", self.prefix));
        }
    }

    fn emit_go_to(&mut self, go_to: &GoToStatement, indent: usize) {
        let Some((first, _)) = self.procedure_range(&go_to.target) else {
            self.unsupported(go_to.span, "unknown paragraph");
            return;
        };
        if self.in_unit {
            self.line(indent, &format!("return {first};"));
        } else {
            self.line(indent, &format!("{}cob_run({first}, -1);", self.prefix));
            if self.is_subprogram {
                self.line(indent, "return;");
            } else {
                self.line(indent, "return EXIT_SUCCESS;");
            }
        }
    }

    fn resolve_perform_range(
        &mut self,
        first: &str,
        last: &str,
        span: Span,
    ) -> Option<(usize, usize)> {
        let (Some((first_start, _)), Some((_, last_end))) =
            (self.procedure_range(first), self.procedure_range(last))
        else {
            self.unsupported(span, "unknown paragraph");
            return None;
        };
        Some((first_start, last_end))
    }

    fn emit_perform(&mut self, perform: &PerformStatement, indent: usize) {
        match perform {
            PerformStatement::ProcedureName(name, span) => {
                if let Some((first, last)) = self.resolve_perform_range(name, name, *span) {
                    self.emit_cob_run_call(first, last, indent);
                }
            }
            PerformStatement::Thru {
                first,
                last,
                span,
                control,
            } => {
                let Some(range) = self.resolve_perform_range(first, last, *span) else {
                    return;
                };
                match control {
                    None => self.emit_cob_run_call(range.0, range.1, indent),
                    Some(PerformControl::Times(times)) => {
                        self.emit_perform_times(times, false, indent, |this, ind| {
                            this.emit_cob_run_call(range.0, range.1, ind);
                        });
                    }
                    Some(PerformControl::Until(condition)) => {
                        self.emit_perform_until(condition, false, indent, |this, ind| {
                            this.emit_cob_run_call(range.0, range.1, ind);
                        });
                    }
                    Some(PerformControl::Varying(varying)) => {
                        self.emit_perform_varying(varying, Some(range), indent);
                    }
                }
            }
            PerformStatement::Times {
                times,
                paragraph,
                span,
            } => {
                if let Some((first, last)) = self.resolve_perform_range(paragraph, paragraph, *span)
                {
                    self.emit_perform_times(times, false, indent, |this, ind| {
                        this.emit_cob_run_call(first, last, ind);
                    });
                }
            }
            PerformStatement::Until {
                condition,
                paragraph,
                span,
            } => {
                if let Some((first, last)) = self.resolve_perform_range(paragraph, paragraph, *span)
                {
                    self.emit_perform_until(condition, false, indent, |this, ind| {
                        this.emit_cob_run_call(first, last, ind);
                    });
                }
            }
            PerformStatement::Varying(varying) => {
                if let Some(paragraph) = &varying.paragraph {
                    if let Some(range) =
                        self.resolve_perform_range(paragraph, paragraph, varying.span)
                    {
                        self.emit_perform_varying(varying, Some(range), indent);
                    }
                } else {
                    self.emit_perform_varying(varying, None, indent);
                }
            }
            PerformStatement::Inline(inline) => {
                if let Some(times) = &inline.times {
                    self.emit_perform_times(times, true, indent, |this, ind| {
                        this.emit_block(&inline.body, ind);
                    });
                } else if let Some(condition) = &inline.condition {
                    self.emit_perform_until(condition, true, indent, |this, ind| {
                        this.emit_block(&inline.body, ind);
                    });
                } else {
                    let id = self.temporary();
                    let cycle_label = format!("cob_cycle_{id}");
                    let end_label = format!("cob_end_{id}");
                    self.loop_stack.push(LoopLabels {
                        cycle_label: cycle_label.clone(),
                        end_label: end_label.clone(),
                        used_cycle: false,
                        used_end: false,
                    });
                    self.emit_block(&inline.body, indent);
                    let labels = self.loop_stack.pop().expect("loop stack underflow");
                    if labels.used_cycle {
                        self.line(indent, &format!("{cycle_label}:;"));
                    }
                    if labels.used_end {
                        self.line(indent, &format!("{end_label}:;"));
                    }
                }
            }
        }
    }

    fn emit_perform_times(
        &mut self,
        times: &Expression,
        inline: bool,
        indent: usize,
        body: impl FnOnce(&mut Self, usize),
    ) {
        let Some(expr) = self.numeric_expression(times, None) else {
            return;
        };
        let id = self.temporary();
        let cycle_label = format!("cob_cycle_{id}");
        let end_label = format!("cob_end_{id}");
        self.line(indent, "{");
        self.line(
            indent + 1,
            &format!("long long cob_times_{id} = cob_num_to_integer({expr});"),
        );
        self.line(indent + 1, &format!("while (cob_times_{id} > 0) {{"));
        self.line(indent + 2, &format!("--cob_times_{id};"));
        if inline {
            self.loop_stack.push(LoopLabels {
                cycle_label: cycle_label.clone(),
                end_label: end_label.clone(),
                used_cycle: false,
                used_end: false,
            });
            body(self, indent + 2);
            let labels = self.loop_stack.pop().expect("loop stack underflow");
            if labels.used_cycle {
                self.line(indent + 2, &format!("{cycle_label}:;"));
            }
            self.line(indent + 1, "}");
            if labels.used_end {
                self.line(indent + 1, &format!("{end_label}:;"));
            }
        } else {
            body(self, indent + 2);
            self.line(indent + 1, "}");
        }
        self.line(indent, "}");
    }

    fn emit_perform_until(
        &mut self,
        condition: &Condition,
        inline: bool,
        indent: usize,
        body: impl FnOnce(&mut Self, usize),
    ) {
        let Some(cond) = self.condition(condition) else {
            return;
        };
        if inline {
            let id = self.temporary();
            let cycle_label = format!("cob_cycle_{id}");
            let end_label = format!("cob_end_{id}");
            self.line(indent, &format!("while (!({cond})) {{"));
            self.loop_stack.push(LoopLabels {
                cycle_label: cycle_label.clone(),
                end_label: end_label.clone(),
                used_cycle: false,
                used_end: false,
            });
            body(self, indent + 1);
            let labels = self.loop_stack.pop().expect("loop stack underflow");
            if labels.used_cycle {
                self.line(indent + 1, &format!("{cycle_label}:;"));
            }
            self.line(indent, "}");
            if labels.used_end {
                self.line(indent, &format!("{end_label}:;"));
            }
        } else {
            self.line(indent, &format!("while (!({cond})) {{"));
            body(self, indent + 1);
            self.line(indent, "}");
        }
    }

    fn emit_perform_varying(
        &mut self,
        varying: &PerformVarying,
        target_range: Option<(usize, usize)>,
        indent: usize,
    ) {
        let clauses: Vec<(&Expression, &Expression, &Expression, &Condition)> = std::iter::once((
            &varying.variable,
            &varying.from,
            &varying.by,
            &varying.condition,
        ))
        .chain(varying.after.iter().map(|after: &PerformAfter| {
            (&after.variable, &after.from, &after.by, &after.condition)
        }))
        .collect();

        if target_range.is_none() {
            let id = self.temporary();
            let cycle_label = format!("cob_cycle_{id}");
            let end_label = format!("cob_end_{id}");
            self.loop_stack.push(LoopLabels {
                cycle_label,
                end_label: end_label.clone(),
                used_cycle: false,
                used_end: false,
            });
            self.emit_varying_clauses(&clauses, target_range, &varying.body, indent);
            let labels = self.loop_stack.pop().expect("loop stack underflow");
            if labels.used_end {
                self.line(indent, &format!("{end_label}:;"));
            }
        } else {
            self.emit_varying_clauses(&clauses, target_range, &varying.body, indent);
        }
    }

    fn emit_varying_clauses(
        &mut self,
        clauses: &[(&Expression, &Expression, &Expression, &Condition)],
        target_range: Option<(usize, usize)>,
        body: &[Statement],
        indent: usize,
    ) {
        let Some((variable, from, by, condition)) = clauses.first().copied() else {
            if let Some((first, last)) = target_range {
                self.emit_cob_run_call(first, last, indent);
            } else {
                self.emit_block(body, indent);
                if let Some(labels) = self.loop_stack.last()
                    && labels.used_cycle
                {
                    let label = labels.cycle_label.clone();
                    self.line(indent, &format!("{label}:;"));
                }
            }
            return;
        };

        self.emit_varying_assign(variable, from, indent);
        let Some(cond) = self.condition(condition) else {
            return;
        };
        self.line(indent, &format!("while (!({cond})) {{"));
        self.emit_varying_clauses(&clauses[1..], target_range, body, indent + 1);
        self.emit_varying_step(variable, by, indent + 1);
        self.line(indent, "}");
    }

    fn is_return_code(&mut self, expression: &Expression) -> bool {
        if let Expression::Identifier(name, span) = expression
            && name.eq_ignore_ascii_case("RETURN-CODE")
        {
            return matches!(self.resolve(name, *span), Some(Binding::ReturnCode));
        }
        false
    }

    fn emit_varying_assign(&mut self, target: &Expression, value: &Expression, indent: usize) {
        let Some(value_expr) = self.numeric_expression(value, None) else {
            return;
        };
        if let Expression::Identifier(name, span) = target {
            match self.resolve(name, *span) {
                Some(Binding::Index(index)) => {
                    self.line(
                        indent,
                        &format!(
                            "{}cob_index_{index} = cob_num_to_integer({value_expr});",
                            self.prefix
                        ),
                    );
                    return;
                }
                Some(Binding::ReturnCode) => {
                    self.line(
                        indent,
                        &format!("cob_return_code = cob_num_to_integer({value_expr});"),
                    );
                    return;
                }
                Some(Binding::Item(_)) => {}
                None => return,
            }
        }
        if let Some((field, item)) = self.field_expression(target) {
            if !item_is_numeric(&item) {
                self.unsupported(
                    expression_span(target),
                    "non-numeric PERFORM VARYING variable",
                );
                return;
            }
            self.line(
                indent,
                &format!("(void)cob_store({field}, {value_expr}, 0);"),
            );
        }
    }

    fn emit_varying_step(&mut self, target: &Expression, by: &Expression, indent: usize) {
        let Some(by_expr) = self.numeric_expression(by, None) else {
            return;
        };
        if let Expression::Identifier(name, span) = target {
            match self.resolve(name, *span) {
                Some(Binding::Index(index)) => {
                    let prefix = self.prefix.clone();
                    self.line(
                        indent,
                        &format!(
                            "{prefix}cob_index_{index} = cob_index_add({prefix}cob_index_{index}, cob_num_to_integer({by_expr}));"
                        ),
                    );
                    return;
                }
                Some(Binding::ReturnCode) => {
                    self.line(
                        indent,
                        &format!(
                            "cob_return_code = cob_index_add(cob_return_code, cob_num_to_integer({by_expr}));"
                        ),
                    );
                    return;
                }
                Some(Binding::Item(_)) => {}
                None => return,
            }
        }
        if let Some((field, item)) = self.field_expression(target) {
            if !item_is_numeric(&item) {
                self.unsupported(
                    expression_span(target),
                    "non-numeric PERFORM VARYING variable",
                );
                return;
            }
            self.line(
                indent,
                &format!("(void)cob_store({field}, cob_num_add(cob_load({field}), {by_expr}), 0);"),
            );
        }
    }

    fn resolve_condition_name_def(&self, name: &str) -> Option<&ConditionNameDef> {
        let mut words = name.split_whitespace();
        let base = words.next()?.to_ascii_uppercase();
        let requested: Vec<String> = words
            .filter(|word| !word.eq_ignore_ascii_case("OF") && !word.eq_ignore_ascii_case("IN"))
            .map(str::to_ascii_uppercase)
            .collect();
        let mut matches = self.condition_names.iter().filter(|definition| {
            let mut declared = definition.qualifiers.iter();
            definition.name == base
                && requested
                    .iter()
                    .all(|wanted| declared.any(|qualifier| qualifier == wanted))
        });
        let definition = matches.next()?;
        if matches.next().is_some() {
            return None;
        }
        Some(definition)
    }

    fn expand_condition_name(
        &self,
        name: &str,
        indices: &[Expression],
        span: Span,
    ) -> Option<Condition> {
        let definition = self.resolve_condition_name_def(name)?;
        let variable_name = definition.qualifiers.join(" OF ");
        let variable = if indices.is_empty() {
            Expression::Identifier(variable_name, span)
        } else {
            Expression::Subscript {
                name: variable_name,
                indices: indices.to_vec(),
                span,
            }
        };
        let relation = |op, literal: &Literal| Condition::Relation {
            left: variable.clone(),
            op,
            right: literal_expression(literal),
            span,
        };
        definition
            .values
            .iter()
            .map(|value| match &value.through {
                None => relation(BinaryOperator::Equal, &value.first),
                Some(last) => Condition::And {
                    left: Box::new(relation(BinaryOperator::GreaterThanOrEqual, &value.first)),
                    right: Box::new(relation(BinaryOperator::LessThanOrEqual, last)),
                    span,
                },
            })
            .reduce(|left, right| Condition::Or {
                left: Box::new(left),
                right: Box::new(right),
                span,
            })
    }

    fn condition(&mut self, condition: &Condition) -> Option<String> {
        match condition {
            Condition::Relation {
                left,
                op,
                right,
                span,
            } => {
                let operator = match op {
                    BinaryOperator::Equal => "==",
                    BinaryOperator::NotEqual => "!=",
                    BinaryOperator::LessThan => "<",
                    BinaryOperator::LessThanOrEqual => "<=",
                    BinaryOperator::GreaterThan => ">",
                    BinaryOperator::GreaterThanOrEqual => ">=",
                    _ => {
                        self.unsupported(*span, "condition operator");
                        return None;
                    }
                };
                let comparison = if let Expression::FigurativeConstant(word, fspan) = right
                    && !matches!(left, Expression::FigurativeConstant(..))
                {
                    let left_numeric = self.expression_is_numeric(left)?;
                    if left_numeric && is_zero(word) {
                        format!(
                            "cob_num_compare({}, cob_num_integer(0))",
                            self.numeric_expression(left, None)?
                        )
                    } else if !left_numeric {
                        let Some(byte) = figurative_c_byte(word) else {
                            self.unsupported(*fspan, "figurative constant");
                            return None;
                        };
                        format!(
                            "cob_text_compare_fill({}, {byte})",
                            self.text_expression(left)?
                        )
                    } else {
                        self.unsupported(*span, "comparison between numeric and text values");
                        return None;
                    }
                } else if let Expression::FigurativeConstant(word, fspan) = left
                    && !matches!(right, Expression::FigurativeConstant(..))
                {
                    let right_numeric = self.expression_is_numeric(right)?;
                    if right_numeric && is_zero(word) {
                        format!(
                            "cob_num_compare(cob_num_integer(0), {})",
                            self.numeric_expression(right, None)?
                        )
                    } else if !right_numeric {
                        let Some(byte) = figurative_c_byte(word) else {
                            self.unsupported(*fspan, "figurative constant");
                            return None;
                        };
                        format!(
                            "(-cob_text_compare_fill({}, {byte}))",
                            self.text_expression(right)?
                        )
                    } else {
                        self.unsupported(*span, "comparison between numeric and text values");
                        return None;
                    }
                } else {
                    let left_numeric = self.expression_is_numeric(left)?;
                    let right_numeric = self.expression_is_numeric(right)?;
                    if left_numeric && right_numeric {
                        format!(
                            "cob_num_compare({}, {})",
                            self.numeric_expression(left, None)?,
                            self.numeric_expression(right, None)?
                        )
                    } else if !left_numeric && !right_numeric {
                        format!(
                            "cob_text_compare({}, {})",
                            self.text_expression(left)?,
                            self.text_expression(right)?
                        )
                    } else {
                        self.unsupported(*span, "comparison between numeric and text values");
                        return None;
                    }
                };
                Some(format!("({comparison} {operator} 0)"))
            }
            Condition::And { left, right, .. } => Some(format!(
                "({} && {})",
                self.condition(left)?,
                self.condition(right)?
            )),
            Condition::Or { left, right, .. } => Some(format!(
                "({} || {})",
                self.condition(left)?,
                self.condition(right)?
            )),
            Condition::Not { condition, .. } => Some(format!("!({})", self.condition(condition)?)),
            Condition::ConditionName {
                name,
                indices,
                span,
            } => {
                let Some(expanded) = self.expand_condition_name(name, indices, *span) else {
                    self.unsupported(*span, "level-88 condition");
                    return None;
                };
                self.condition(&expanded)
            }
            Condition::Class {
                operand,
                class,
                negated,
                ..
            } => {
                let text = self.text_expression(operand)?;
                let kind = match class {
                    ClassKind::Numeric => "COB_CLASS_NUMERIC",
                    ClassKind::Alphabetic => "COB_CLASS_ALPHABETIC",
                    ClassKind::AlphabeticLower => "COB_CLASS_ALPHABETIC_LOWER",
                    ClassKind::AlphabeticUpper => "COB_CLASS_ALPHABETIC_UPPER",
                };
                let allow_overpunch = usize::from(
                    *class == ClassKind::Numeric
                        && match operand {
                            Expression::Identifier(name, span)
                            | Expression::Subscript { name, span, .. } => self
                                .resolve(name, *span)
                                .is_some_and(|binding| match binding {
                                    Binding::Item(idx) => {
                                        self.items[idx].picture.as_ref().is_some_and(|pic| {
                                            pic.signed
                                                && !pic.edited
                                                && pic.data_type == DataType::Numeric
                                        })
                                    }
                                    Binding::Index(_) | Binding::ReturnCode => false,
                                }),
                            _ => false,
                        },
                );
                let check = format!("cob_check_class({text}, {kind}, {allow_overpunch})");
                Some(if *negated { format!("!{check}") } else { check })
            }
        }
    }

    fn sum_expressions(&mut self, operands: &[Expression]) -> Option<String> {
        let mut sum = "cob_num_integer(0)".to_string();
        for operand in operands {
            sum = format!(
                "cob_num_add({sum}, {})",
                self.numeric_expression(operand, None)?
            );
        }
        Some(sum)
    }

    fn arithmetic_store(
        &mut self,
        target: &Expression,
        value: &str,
        size_error: Option<usize>,
        indent: usize,
    ) {
        if self.is_return_code(target) {
            self.line(
                indent,
                &format!("cob_return_code = cob_num_to_integer({value});"),
            );
            return;
        }
        let Some((field, item)) = self.field_expression(target) else {
            return;
        };
        if !item_is_numeric(&item) {
            self.unsupported(
                expression_span(target),
                "non-numeric arithmetic destination",
            );
            return;
        }
        if let Some(id) = size_error {
            self.line(
                indent,
                &format!("cob_size_{id} |= cob_store({field}, {value}, 1);"),
            );
        } else {
            self.line(indent, &format!("(void)cob_store({field}, {value}, 0);"));
        }
    }

    fn begin_arithmetic(
        &mut self,
        on_error: &[Statement],
        not_on_error: &[Statement],
        indent: usize,
    ) -> Option<usize> {
        self.line(indent, "{");
        if on_error.is_empty() && not_on_error.is_empty() {
            None
        } else {
            let id = self.temporary();
            self.line(indent + 1, &format!("int cob_size_{id} = 0;"));
            Some(id)
        }
    }

    fn end_arithmetic(
        &mut self,
        on_error: &[Statement],
        not_on_error: &[Statement],
        size_error: Option<usize>,
        indent: usize,
    ) {
        if let Some(id) = size_error {
            if !on_error.is_empty() && !not_on_error.is_empty() {
                self.line(indent + 1, &format!("if (cob_size_{id}) {{"));
                self.emit_block(on_error, indent + 2);
                self.line(indent + 1, "} else {");
                self.emit_block(not_on_error, indent + 2);
                self.line(indent + 1, "}");
            } else if !on_error.is_empty() {
                self.line(indent + 1, &format!("if (cob_size_{id}) {{"));
                self.emit_block(on_error, indent + 2);
                self.line(indent + 1, "}");
            } else if !not_on_error.is_empty() {
                self.line(indent + 1, &format!("if (!cob_size_{id}) {{"));
                self.emit_block(not_on_error, indent + 2);
                self.line(indent + 1, "}");
            } else {
                self.line(indent + 1, &format!("(void)cob_size_{id};"));
            }
        }
        self.line(indent, "}");
    }

    fn emit_compute(&mut self, compute: &crate::parser::ComputeStatement, indent: usize) {
        if self.is_return_code(&compute.target) {
            if compute.on_size_error.is_empty() && compute.not_on_size_error.is_empty() {
                if let Some(expression) = self.numeric_expression(&compute.expression, Some(0)) {
                    self.line(
                        indent,
                        &format!("cob_return_code = cob_num_to_integer({expression});"),
                    );
                }
                return;
            }
            let size_error =
                self.begin_arithmetic(&compute.on_size_error, &compute.not_on_size_error, indent);
            let id = size_error.expect("size_error allocated when handlers present");
            if let Some(expression) =
                self.numeric_expression_checked(&compute.expression, Some(0), size_error)
            {
                let tmp = self.temporary();
                self.line(
                    indent + 1,
                    &format!("CobNum cob_value_{tmp} = {expression};"),
                );
                self.line(indent + 1, &format!("if (!cob_size_{id}) {{"));
                self.line(
                    indent + 2,
                    &format!("cob_return_code = cob_num_to_integer(cob_value_{tmp});"),
                );
                self.line(indent + 1, "}");
            }
            self.end_arithmetic(
                &compute.on_size_error,
                &compute.not_on_size_error,
                size_error,
                indent,
            );
            return;
        }
        let Some((field, item)) = self.field_expression(&compute.target) else {
            return;
        };
        if !item_is_numeric(&item) {
            self.unsupported(compute.span, "non-numeric COMPUTE destination");
            return;
        }
        let target_scale = item.picture.as_ref().map(|picture| picture.scale);
        let rounded = usize::from(compute.rounded);
        if compute.on_size_error.is_empty() && compute.not_on_size_error.is_empty() {
            if let Some(expression) = self.numeric_expression(&compute.expression, target_scale) {
                if compute.rounded {
                    self.line(
                        indent,
                        &format!("(void)cob_store_rounded({field}, {expression}, 0, 1);"),
                    );
                } else {
                    self.line(
                        indent,
                        &format!("(void)cob_store({field}, {expression}, 0);"),
                    );
                }
            }
            return;
        }
        let size_error =
            self.begin_arithmetic(&compute.on_size_error, &compute.not_on_size_error, indent);
        let id = size_error.expect("size_error allocated when handlers present");
        if let Some(expression) =
            self.numeric_expression_checked(&compute.expression, target_scale, size_error)
        {
            let tmp = self.temporary();
            self.line(
                indent + 1,
                &format!("CobNum cob_value_{tmp} = {expression};"),
            );
            self.line(indent + 1, &format!("if (!cob_size_{id}) {{"));
            let store = if compute.rounded {
                format!("cob_store_rounded({field}, cob_value_{tmp}, 1, {rounded})")
            } else {
                format!("cob_store({field}, cob_value_{tmp}, 1)")
            };
            self.line(indent + 2, &format!("cob_size_{id} |= {store};"));
            self.line(indent + 1, "}");
        }
        self.end_arithmetic(
            &compute.on_size_error,
            &compute.not_on_size_error,
            size_error,
            indent,
        );
    }

    fn emit_add(&mut self, add: &AddStatement, indent: usize) {
        let Some(sum) = self.sum_expressions(&add.operands) else {
            return;
        };
        let value = self.temporary();
        let size_error = self.begin_arithmetic(&add.on_size_error, &add.not_on_size_error, indent);
        self.line(indent + 1, &format!("CobNum cob_value_{value} = {sum};"));
        if add.giving {
            for target in &add.targets {
                self.arithmetic_store(
                    target,
                    &format!("cob_value_{value}"),
                    size_error,
                    indent + 1,
                );
            }
        } else if !add.giving_targets.is_empty() {
            if add.targets.len() != 1 {
                self.unsupported(add.span, "ADD TO GIVING with multiple source targets");
            } else if let Some(base) = self.numeric_expression(&add.targets[0], None) {
                self.line(
                    indent + 1,
                    &format!("cob_value_{value} = cob_num_add(cob_value_{value}, {base});"),
                );
                for target in &add.giving_targets {
                    self.arithmetic_store(
                        target,
                        &format!("cob_value_{value}"),
                        size_error,
                        indent + 1,
                    );
                }
            }
        } else {
            for target in &add.targets {
                if let Some(base) = self.numeric_expression(target, None) {
                    self.arithmetic_store(
                        target,
                        &format!("cob_num_add({base}, cob_value_{value})"),
                        size_error,
                        indent + 1,
                    );
                }
            }
        }
        self.end_arithmetic(
            &add.on_size_error,
            &add.not_on_size_error,
            size_error,
            indent,
        );
    }

    fn emit_subtract(&mut self, subtract: &SubtractStatement, indent: usize) {
        let Some(sum) = self.sum_expressions(&subtract.operands) else {
            return;
        };
        let value = self.temporary();
        let size_error =
            self.begin_arithmetic(&subtract.on_size_error, &subtract.not_on_size_error, indent);
        self.line(indent + 1, &format!("CobNum cob_value_{value} = {sum};"));
        if subtract.giving.is_empty() {
            for target in &subtract.from {
                if let Some(base) = self.numeric_expression(target, None) {
                    self.arithmetic_store(
                        target,
                        &format!("cob_num_subtract({base}, cob_value_{value})"),
                        size_error,
                        indent + 1,
                    );
                }
            }
        } else if subtract.from.len() != 1 {
            self.unsupported(
                subtract.span,
                "SUBTRACT GIVING with multiple source targets",
            );
        } else if let Some(base) = self.numeric_expression(&subtract.from[0], None) {
            self.line(
                indent + 1,
                &format!("cob_value_{value} = cob_num_subtract({base}, cob_value_{value});"),
            );
            for target in &subtract.giving {
                self.arithmetic_store(
                    target,
                    &format!("cob_value_{value}"),
                    size_error,
                    indent + 1,
                );
            }
        }
        self.end_arithmetic(
            &subtract.on_size_error,
            &subtract.not_on_size_error,
            size_error,
            indent,
        );
    }

    fn emit_multiply(&mut self, multiply: &MultiplyStatement, indent: usize) {
        let Some(factor) = self.numeric_expression(&multiply.factor, None) else {
            return;
        };
        let value = self.temporary();
        let size_error =
            self.begin_arithmetic(&multiply.on_size_error, &multiply.not_on_size_error, indent);
        self.line(indent + 1, &format!("CobNum cob_value_{value} = {factor};"));
        if multiply.giving.is_empty() {
            for target in &multiply.by {
                if let Some(base) = self.numeric_expression(target, None) {
                    self.arithmetic_store(
                        target,
                        &format!("cob_num_multiply({base}, cob_value_{value})"),
                        size_error,
                        indent + 1,
                    );
                }
            }
        } else if multiply.by.len() != 1 {
            self.unsupported(
                multiply.span,
                "MULTIPLY GIVING with multiple source targets",
            );
        } else if let Some(base) = self.numeric_expression(&multiply.by[0], None) {
            self.line(
                indent + 1,
                &format!("cob_value_{value} = cob_num_multiply({base}, cob_value_{value});"),
            );
            for target in &multiply.giving {
                self.arithmetic_store(
                    target,
                    &format!("cob_value_{value}"),
                    size_error,
                    indent + 1,
                );
            }
        }
        self.end_arithmetic(
            &multiply.on_size_error,
            &multiply.not_on_size_error,
            size_error,
            indent,
        );
    }

    fn emit_divide(&mut self, divide: &DivideStatement, indent: usize) {
        if divide.giving.is_empty() && divide.into_targets.is_empty() {
            self.unsupported(divide.span, "DIVIDE without GIVING");
            return;
        }
        if !divide.into_targets.is_empty() {
            if divide.remainder.is_some() {
                self.unsupported(divide.span, "DIVIDE INTO with REMAINDER without GIVING");
                return;
            }
            let Some(divisor) = self.numeric_expression(&divide.divisor, None) else {
                return;
            };
            let value = self.temporary();
            let size_error =
                self.begin_arithmetic(&divide.on_size_error, &divide.not_on_size_error, indent);
            self.line(
                indent + 1,
                &format!("CobNum cob_divisor_{value} = {divisor};"),
            );
            self.line(
                indent + 1,
                &format!("if (cob_divisor_{value}.sign == 0) {{"),
            );
            if let Some(id) = size_error {
                self.line(indent + 2, &format!("cob_size_{id} = 1;"));
            } else {
                self.line(indent + 2, "cob_fail(\"division by zero\");");
            }
            self.line(indent + 1, "} else {");
            for target in &divide.into_targets {
                if let Some(base) = self.numeric_expression(target, None) {
                    self.arithmetic_store(
                        target,
                        &format!("cob_num_divide({base}, cob_divisor_{value})"),
                        size_error,
                        indent + 2,
                    );
                }
            }
            self.line(indent + 1, "}");
            self.end_arithmetic(
                &divide.on_size_error,
                &divide.not_on_size_error,
                size_error,
                indent,
            );
            return;
        }
        let (Some(dividend), Some(divisor)) = (
            self.numeric_expression(&divide.dividend, None),
            self.numeric_expression(&divide.divisor, None),
        ) else {
            return;
        };
        let value = self.temporary();
        let size_error =
            self.begin_arithmetic(&divide.on_size_error, &divide.not_on_size_error, indent);
        self.line(
            indent + 1,
            &format!("CobNum cob_dividend_{value} = {dividend};"),
        );
        self.line(
            indent + 1,
            &format!("CobNum cob_divisor_{value} = {divisor};"),
        );
        self.line(
            indent + 1,
            &format!("if (cob_divisor_{value}.sign == 0) {{"),
        );
        if let Some(id) = size_error {
            self.line(indent + 2, &format!("cob_size_{id} = 1;"));
        } else {
            self.line(indent + 2, "cob_fail(\"division by zero\");");
        }
        self.line(indent + 1, "} else {");
        self.line(
            indent + 2,
            &format!("CobNum cob_quotient_{value} = cob_num_divide(cob_dividend_{value}, cob_divisor_{value});"),
        );
        for target in &divide.giving {
            self.arithmetic_store(
                target,
                &format!("cob_quotient_{value}"),
                size_error,
                indent + 2,
            );
        }
        if let Some(remainder) = &divide.remainder {
            if divide.giving.len() != 1 {
                self.unsupported(divide.span, "DIVIDE REMAINDER with multiple quotients");
            } else if let Some(quotient) = self.numeric_expression(&divide.giving[0], None) {
                if let Some(id) = size_error {
                    self.line(indent + 2, &format!("if (!cob_size_{id}) {{"));
                }
                let remainder_indent = indent + 2 + usize::from(size_error.is_some());
                self.arithmetic_store(
                    remainder,
                    &format!("cob_num_subtract(cob_dividend_{value}, cob_num_multiply(cob_divisor_{value}, {quotient}))"),
                    size_error,
                    remainder_indent,
                );
                if size_error.is_some() {
                    self.line(indent + 2, "}");
                }
            }
        }
        self.line(indent + 1, "}");
        self.end_arithmetic(
            &divide.on_size_error,
            &divide.not_on_size_error,
            size_error,
            indent,
        );
    }

    fn emit_set(&mut self, set: &SetStatement, indent: usize) {
        if set.kind == SetKind::To
            && matches!(
                &set.value,
                Expression::FigurativeConstant(word, _) if word == "TRUE"
            )
        {
            for target in &set.targets {
                let Some((name, indices, span)) = expr_name_and_indices(target) else {
                    self.unsupported(set.span, "SET target TO TRUE");
                    continue;
                };
                let Some(definition) = self.resolve_condition_name_def(name).cloned() else {
                    self.unsupported(span, "unknown condition-name");
                    continue;
                };
                let Some(first_value) = definition.values.first() else {
                    self.unsupported(span, "condition-name without VALUE");
                    continue;
                };
                let parent_name = definition.qualifiers.join(" OF ");
                let parent_expr = if indices.is_empty() {
                    Expression::Identifier(parent_name, span)
                } else {
                    Expression::Subscript {
                        name: parent_name,
                        indices: indices.to_vec(),
                        span,
                    }
                };
                let value_expr = literal_expression(&first_value.first);
                self.emit_move(&value_expr, &[parent_expr], indent);
            }
            return;
        }
        let Some(value) = self.numeric_expression(&set.value, None) else {
            return;
        };
        let temporary = self.temporary();
        self.line(indent, "{");
        self.line(
            indent + 1,
            &format!("long long cob_set_{temporary} = cob_num_to_integer({value});"),
        );
        for target in &set.targets {
            let Expression::Identifier(name, span) = target else {
                self.unsupported(expression_span(target), "SET target");
                continue;
            };
            match self.resolve(name, *span) {
                Some(Binding::Index(index)) => {
                    let prefix = self.prefix.clone();
                    let value = match set.kind {
                        SetKind::To => format!("cob_set_{temporary}"),
                        SetKind::UpBy => {
                            format!("cob_index_add({prefix}cob_index_{index}, cob_set_{temporary})")
                        }
                        SetKind::DownBy => {
                            format!(
                                "cob_index_subtract({prefix}cob_index_{index}, cob_set_{temporary})"
                            )
                        }
                    };
                    self.line(indent + 1, &format!("{prefix}cob_index_{index} = {value};"));
                }
                Some(Binding::Item(_) | Binding::ReturnCode) => {
                    self.unsupported(*span, "SET data item")
                }
                None => {}
            }
        }
        self.line(indent, "}");
    }

    fn emit_search(&mut self, search: &SearchStatement, indent: usize) {
        let Some((name, indices, span)) = expr_name_and_indices(&search.table) else {
            self.unsupported(expression_span(&search.table), "SEARCH table");
            return;
        };
        let Some(Binding::Item(table_index)) = self.resolve(name, span) else {
            return;
        };
        let table = self.items[table_index].clone();
        if table.declaration.occurs.is_none() || indices.len() + 1 != table.dimensions.len() {
            self.unsupported(search.span, "SEARCH table subscripts");
            return;
        }
        let Some((index, index_info)) = self
            .indexes
            .iter()
            .enumerate()
            .find(|(_, index)| index.table == table.declaration.span)
            .map(|(index, info)| (index, info.clone()))
        else {
            self.unsupported(search.span, "SEARCH table without an index");
            return;
        };

        if search.all {
            if search.varying.is_some() {
                self.unsupported(search.span, "SEARCH ALL with VARYING");
                return;
            }
            let [when] = search.whens.as_slice() else {
                self.unsupported(search.span, "SEARCH ALL requires one WHEN clause");
                return;
            };
            let Condition::Relation {
                left,
                op: BinaryOperator::Equal,
                right,
                ..
            } = &when.condition
            else {
                self.unsupported(search.span, "SEARCH ALL requires equality condition");
                return;
            };
            let left_in_table = self.item_in_table(left, &table.qualifiers);
            let right_in_table = self.item_in_table(right, &table.qualifiers);
            let (key_expr, val_expr) = match (left_in_table, right_in_table) {
                (true, false) => (left, right),
                (false, true) => (right, left),
                _ => {
                    self.unsupported(search.span, "SEARCH ALL must compare a table key");
                    return;
                }
            };
            let key_base = expr_name_and_indices(key_expr)
                .map(|(k, _, _)| {
                    k.split_whitespace()
                        .next()
                        .unwrap_or(k)
                        .to_ascii_uppercase()
                })
                .unwrap_or_default();
            let ascending = !table.declaration.occurs_keys.iter().any(|ok| {
                !ok.ascending && ok.keys.iter().any(|k| k.eq_ignore_ascii_case(&key_base))
            });
            let Some(found_cond) = self.condition(&when.condition) else {
                return;
            };
            let step_rel = Condition::Relation {
                left: key_expr.clone(),
                op: if ascending {
                    BinaryOperator::LessThan
                } else {
                    BinaryOperator::GreaterThan
                },
                right: val_expr.clone(),
                span: search.span,
            };
            let Some(go_right_cond) = self.condition(&step_rel) else {
                return;
            };
            let temporary = self.temporary();
            self.line(indent, "{");
            self.line(indent + 1, &format!("int cob_found_{temporary} = 0;"));
            self.line(indent + 1, &format!("long long cob_low_{temporary} = 1;"));
            self.line(
                indent + 1,
                &format!("long long cob_high_{temporary} = {};", index_info.count),
            );
            let prefix = self.prefix.clone();
            self.line(
                indent + 1,
                &format!("while (cob_low_{temporary} <= cob_high_{temporary}) {{"),
            );
            self.line(
                indent + 2,
                &format!(
                    "{prefix}cob_index_{index} = cob_low_{temporary} + (cob_high_{temporary} - cob_low_{temporary}) / 2;"
                ),
            );
            self.line(indent + 2, &format!("if ({found_cond}) {{"));
            self.line(indent + 3, &format!("cob_found_{temporary} = 1;"));
            self.emit_block(&when.statements, indent + 3);
            self.line(indent + 3, "break;");
            self.line(indent + 2, &format!("}} else if ({go_right_cond}) {{"));
            self.line(
                indent + 3,
                &format!("cob_low_{temporary} = {prefix}cob_index_{index} + 1;"),
            );
            self.line(indent + 2, "} else {");
            self.line(
                indent + 3,
                &format!("cob_high_{temporary} = {prefix}cob_index_{index} - 1;"),
            );
            self.line(indent + 2, "}");
            self.line(indent + 1, "}");
            if let Some(at_end) = &search.at_end {
                self.line(indent + 1, &format!("if (!cob_found_{temporary}) {{"));
                self.emit_block(at_end, indent + 2);
                self.line(indent + 1, "}");
            } else {
                self.line(indent + 1, &format!("(void)cob_found_{temporary};"));
            }
            self.line(indent, "}");
            return;
        }

        let temporary = self.temporary();
        let prefix = self.prefix.clone();
        self.line(indent, "{");
        self.line(indent + 1, &format!("int cob_found_{temporary} = 0;"));
        self.line(
            indent + 1,
            &format!("if ({prefix}cob_index_{index} < 1) cob_fail(\"invalid SEARCH index\");"),
        );
        self.line(
            indent + 1,
            &format!(
                "for (; (unsigned long long){prefix}cob_index_{index} <= {}ULL; ++{prefix}cob_index_{index}) {{",
                index_info.count
            ),
        );
        for when in &search.whens {
            if let Some(condition) = self.condition(&when.condition) {
                self.line(indent + 2, &format!("if ({condition}) {{"));
                self.line(indent + 3, &format!("cob_found_{temporary} = 1;"));
                self.emit_block(&when.statements, indent + 3);
                self.line(indent + 3, "break;");
                self.line(indent + 2, "}");
            }
        }
        if let Some(varying) = &search.varying
            && !matches!(
                varying,
                Expression::Identifier(vname, _) if vname.eq_ignore_ascii_case(&index_info.name)
            )
        {
            let one = Expression::NumericLiteral("1".to_string(), search.span);
            self.emit_varying_step(varying, &one, indent + 2);
        }
        self.line(indent + 1, "}");
        if let Some(at_end) = &search.at_end {
            self.line(indent + 1, &format!("if (!cob_found_{temporary}) {{"));
            self.emit_block(at_end, indent + 2);
            self.line(indent + 1, "}");
        } else {
            self.line(indent + 1, &format!("(void)cob_found_{temporary};"));
        }
        self.line(indent, "}");
    }

    fn item_in_table(&mut self, expression: &Expression, table_qualifiers: &[String]) -> bool {
        let Some((name, _, span)) = expr_name_and_indices(expression) else {
            return false;
        };
        let Some(Binding::Item(idx)) = self.resolve(name, span) else {
            return false;
        };
        let q = &self.items[idx].qualifiers;
        q.len() >= table_qualifiers.len() && q.ends_with(table_qualifiers)
    }

    fn emit_evaluate(&mut self, evaluate: &EvaluateStatement, indent: usize) {
        let subjects: Vec<&Expression> = std::iter::once(&evaluate.subject)
            .chain(&evaluate.also_subjects)
            .collect();
        let temporary = self.temporary();
        self.line(indent, "{");
        let mut eval_subjects = Vec::with_capacity(subjects.len());
        for (column, subject) in subjects.iter().enumerate() {
            match subject {
                Expression::FigurativeConstant(word, _) if word == "TRUE" => {
                    eval_subjects.push(EvaluateSubject::Bool(true));
                }
                Expression::FigurativeConstant(word, _) if word == "FALSE" => {
                    eval_subjects.push(EvaluateSubject::Bool(false));
                }
                _ => {
                    let Some(numeric) = self.expression_is_numeric(subject) else {
                        self.line(indent, "}");
                        return;
                    };
                    let value = if numeric {
                        self.numeric_expression(subject, None)
                    } else {
                        self.text_expression(subject)
                    };
                    let Some(value) = value else {
                        self.line(indent, "}");
                        return;
                    };
                    let var = if subjects.len() == 1 {
                        format!("cob_subject_{temporary}")
                    } else {
                        format!("cob_subject_{temporary}_{column}")
                    };
                    self.line(
                        indent + 1,
                        &format!(
                            "{} {var} = {value};",
                            if numeric { "CobNum" } else { "CobText" }
                        ),
                    );
                    self.line(indent + 1, &format!("(void){var};"));
                    eval_subjects.push(if numeric {
                        EvaluateSubject::Numeric(var)
                    } else {
                        EvaluateSubject::Text(var)
                    });
                }
            }
        }

        let mut first = true;
        for when in &evaluate.whens {
            if when.other {
                if first {
                    self.line(indent + 1, "if (1) {");
                } else {
                    self.line(indent + 1, "else {");
                }
            } else {
                if when.choices.is_empty() {
                    self.unsupported(when.span, "empty EVALUATE WHEN");
                    continue;
                }
                let mut rows = Vec::new();
                for (row_index, first_choice) in when.choices.iter().enumerate() {
                    let also_row = when
                        .also_choices
                        .get(row_index)
                        .map(Vec::as_slice)
                        .unwrap_or(&[]);
                    if also_row.len() != evaluate.also_subjects.len() {
                        self.unsupported(when.span, "EVALUATE ALSO choice count");
                        continue;
                    }
                    let mut column_checks = Vec::new();
                    let mut row_ok = true;
                    for (subject, choice) in eval_subjects
                        .iter()
                        .zip(std::iter::once(first_choice).chain(also_row.iter()))
                    {
                        match self.evaluate_choice(subject, choice) {
                            Ok(Some(check)) => column_checks.push(check),
                            Ok(None) => {}
                            Err(()) => {
                                row_ok = false;
                                break;
                            }
                        }
                    }
                    if row_ok {
                        let row_expr = match column_checks.len() {
                            0 => "1".to_string(),
                            1 => column_checks.pop().unwrap(),
                            _ => format!("({})", column_checks.join(" && ")),
                        };
                        rows.push(row_expr);
                    }
                }
                if rows.is_empty() {
                    continue;
                }
                self.line(
                    indent + 1,
                    &format!(
                        "{}if ({}) {{",
                        if first { "" } else { "else " },
                        rows.join(" || ")
                    ),
                );
            }
            self.emit_block(&when.statements, indent + 2);
            self.line(indent + 1, "}");
            first = false;
        }
        self.line(indent, "}");
    }

    fn evaluate_choice(
        &mut self,
        subject: &EvaluateSubject,
        choice: &EvaluateChoice,
    ) -> Result<Option<String>, ()> {
        let compare = |var: &str, numeric: bool, value: &str| {
            format!(
                "{}({var}, {value})",
                if numeric {
                    "cob_num_compare"
                } else {
                    "cob_text_compare"
                }
            )
        };
        match choice {
            EvaluateChoice::Any => Ok(None),
            EvaluateChoice::Condition(condition) => {
                let checked = self.condition(condition).ok_or(())?;
                if matches!(subject, EvaluateSubject::Bool(false)) {
                    Ok(Some(format!("!({checked})")))
                } else {
                    Ok(Some(checked))
                }
            }
            EvaluateChoice::Value(value) => match subject {
                EvaluateSubject::Bool(_) => {
                    self.unsupported(expression_span(value), "EVALUATE choice category");
                    Err(())
                }
                EvaluateSubject::Text(var)
                    if matches!(value, Expression::FigurativeConstant(..)) =>
                {
                    let Expression::FigurativeConstant(word, span) = value else {
                        unreachable!();
                    };
                    let Some(byte) = figurative_c_byte(word) else {
                        self.unsupported(*span, "figurative constant");
                        return Err(());
                    };
                    Ok(Some(format!("(cob_text_compare_fill({var}, {byte}) == 0)")))
                }
                EvaluateSubject::Numeric(var) | EvaluateSubject::Text(var) => {
                    let numeric = matches!(subject, EvaluateSubject::Numeric(_));
                    let actual = self.expression_is_numeric(value).ok_or(())?;
                    if actual != numeric {
                        self.unsupported(expression_span(value), "EVALUATE choice category");
                        return Err(());
                    }
                    let rendered = if numeric {
                        self.numeric_expression(value, None).ok_or(())?
                    } else {
                        self.text_expression(value).ok_or(())?
                    };
                    Ok(Some(format!("({} == 0)", compare(var, numeric, &rendered))))
                }
            },
            EvaluateChoice::Range(first, last) => match subject {
                EvaluateSubject::Bool(_) => {
                    self.unsupported(expression_span(first), "EVALUATE choice category");
                    Err(())
                }
                EvaluateSubject::Numeric(var) | EvaluateSubject::Text(var) => {
                    let numeric = matches!(subject, EvaluateSubject::Numeric(_));
                    let mut bound_compare = |bound: &Expression| -> Result<String, ()> {
                        if !numeric && let Expression::FigurativeConstant(word, span) = bound {
                            let Some(byte) = figurative_c_byte(word) else {
                                self.unsupported(*span, "figurative constant");
                                return Err(());
                            };
                            return Ok(format!("cob_text_compare_fill({var}, {byte})"));
                        }
                        let bound_num = self.expression_is_numeric(bound).ok_or(())?;
                        if bound_num != numeric {
                            self.unsupported(expression_span(bound), "EVALUATE choice category");
                            return Err(());
                        }
                        let rendered = if numeric {
                            self.numeric_expression(bound, None).ok_or(())?
                        } else {
                            self.text_expression(bound).ok_or(())?
                        };
                        Ok(compare(var, numeric, &rendered))
                    };
                    let first_cmp = bound_compare(first)?;
                    let last_cmp = bound_compare(last)?;
                    Ok(Some(format!("({first_cmp} >= 0 && {last_cmp} <= 0)")))
                }
            },
        }
    }

    fn inspect_region(&mut self, region: &InspectRegion) -> Option<String> {
        let after = match &region.after {
            Some(value) => format!("1, {}", self.text_expression(value)?),
            None => "0, cob_text(\"\", 0)".to_string(),
        };
        let before = match &region.before {
            Some(value) => format!("1, {}", self.text_expression(value)?),
            None => "0, cob_text(\"\", 0)".to_string(),
        };
        Some(format!("{after}, {before}"))
    }

    fn emit_inspect(&mut self, inspect: &InspectStatement, indent: usize) {
        let is_func_tally = matches!(inspect.target, Expression::FunctionCall { .. })
            && inspect.replacing.is_empty()
            && inspect.converting.is_none();
        let (target, func_cleanup) = if is_func_tally {
            let Some(text) = self.text_expression(&inspect.target) else {
                return;
            };
            let tmp = self.temporary();
            self.line(indent, "{");
            self.line(indent + 1, &format!("CobText cob_insp_src_{tmp} = {text};"));
            self.line(
                indent + 1,
                &format!("unsigned char *cob_insp_buf_{tmp} = cob_copy_text(cob_insp_src_{tmp});"),
            );
            self.line(
                indent + 1,
                &format!(
                    "CobField cob_insp_fld_{tmp} = cob_field(cob_insp_buf_{tmp}, cob_insp_src_{tmp}.length, 0, 0, 0, 0, \"\");"
                ),
            );
            (format!("cob_insp_fld_{tmp}"), Some(tmp))
        } else {
            let Some((target, _)) = self.field_expression(&inspect.target) else {
                return;
            };
            (target, None)
        };
        let stmt_indent = indent + usize::from(func_cleanup.is_some());
        for tally in &inspect.tallying {
            let Some((counter, counter_item)) = self.field_expression(&tally.counter) else {
                continue;
            };
            if !item_is_numeric(&counter_item) {
                self.unsupported(expression_span(&tally.counter), "INSPECT counter");
                continue;
            }
            let pattern = match &tally.pattern {
                Some(value) => self.text_expression(value),
                None => Some("cob_text(\"\", 0)".to_string()),
            };
            if let (Some(pattern), Some(region)) = (pattern, self.inspect_region(&tally.region)) {
                self.line(
                    stmt_indent,
                    &format!(
                        "cob_inspect_tally({target}, {counter}, {}, {pattern}, {region});",
                        inspect_mode(tally.mode)
                    ),
                );
            }
        }
        if inspect.replacing.len() > 1 {
            let mut rules = Vec::with_capacity(inspect.replacing.len());
            for replacement in &inspect.replacing {
                let pattern = match &replacement.pattern {
                    Some(value) => self.text_expression(value),
                    None => Some("cob_text(\"\", 0)".to_string()),
                };
                let by = self.text_expression(&replacement.by);
                if let (Some(pattern), Some(by), Some(region)) =
                    (pattern, by, self.inspect_region(&replacement.region))
                {
                    rules.push(format!(
                        "{{{}, {pattern}, {by}, {region}}}",
                        inspect_mode(replacement.mode)
                    ));
                }
            }
            if rules.len() == inspect.replacing.len() {
                let tmp = self.temporary();
                self.line(stmt_indent, "{");
                self.line(
                    stmt_indent + 1,
                    &format!(
                        "const CobInspectRule cob_rules_{tmp}[] = {{ {} }};",
                        rules.join(", ")
                    ),
                );
                self.line(
                    stmt_indent + 1,
                    &format!(
                        "cob_inspect_replace_multi({target}, cob_rules_{tmp}, {});",
                        rules.len()
                    ),
                );
                self.line(stmt_indent, "}");
            }
        } else {
            for replacement in &inspect.replacing {
                let pattern = match &replacement.pattern {
                    Some(value) => self.text_expression(value),
                    None => Some("cob_text(\"\", 0)".to_string()),
                };
                let by = self.text_expression(&replacement.by);
                if let (Some(pattern), Some(by), Some(region)) =
                    (pattern, by, self.inspect_region(&replacement.region))
                {
                    self.line(
                        stmt_indent,
                        &format!(
                            "cob_inspect_replace({target}, {}, {pattern}, {by}, {region});",
                            inspect_mode(replacement.mode)
                        ),
                    );
                }
            }
        }
        if let Some(convert) = &inspect.converting {
            let from = self.text_expression(&convert.from);
            let to = self.text_expression(&convert.to);
            if let (Some(from), Some(to), Some(region)) =
                (from, to, self.inspect_region(&convert.region))
            {
                self.line(
                    stmt_indent,
                    &format!("cob_inspect_convert({target}, {from}, {to}, {region});"),
                );
            }
        }
        if let Some(tmp) = func_cleanup {
            self.line(stmt_indent, &format!("free(cob_insp_buf_{tmp});"));
            self.line(indent, "}");
        }
    }

    fn string_text_expression(&mut self, expression: &Expression) -> Option<String> {
        match expression {
            Expression::NumericLiteral(value, _) => {
                Some(format!("cob_text({}, {})", c_string(value), value.len()))
            }
            _ => self.text_expression(expression),
        }
    }

    fn emit_integer_store(&mut self, target: &Expression, value_expr: &str, indent: usize) {
        if let Expression::Identifier(name, span) = target {
            match self.resolve(name, *span) {
                Some(Binding::Index(index)) => {
                    self.line(
                        indent,
                        &format!("{}cob_index_{index} = {value_expr};", self.prefix),
                    );
                    return;
                }
                Some(Binding::ReturnCode) => {
                    self.line(indent, &format!("cob_return_code = {value_expr};"));
                    return;
                }
                Some(Binding::Item(_)) => {}
                None => return,
            }
        }
        if let Some((field, item)) = self.field_expression(target) {
            if !item_is_numeric(&item) {
                self.unsupported(expression_span(target), "non-numeric integer target");
                return;
            }
            self.line(
                indent,
                &format!("(void)cob_store({field}, cob_num_integer({value_expr}), 0);"),
            );
        }
    }

    fn emit_string(&mut self, string: &StringStatement, indent: usize) {
        let Some((target_field, _)) = self.field_expression(&string.target) else {
            return;
        };
        let ptr_init = match &string.pointer {
            Some(ptr) => {
                let Some(expr) = self.numeric_expression(ptr, None) else {
                    return;
                };
                format!("cob_num_to_integer({expr})")
            }
            None => "1".to_string(),
        };
        let id = self.temporary();
        self.line(indent, "{");
        self.line(
            indent + 1,
            &format!("CobField cob_str_dst_{id} = {target_field};"),
        );
        self.line(
            indent + 1,
            &format!("long long cob_str_ptr_{id} = {ptr_init};"),
        );
        self.line(
            indent + 1,
            &format!(
                "int cob_str_ovf_{id} = (cob_str_ptr_{id} < 1 || (unsigned long long)cob_str_ptr_{id} > cob_str_dst_{id}.length);"
            ),
        );
        for source in &string.sources {
            let (has_delim, delim_expr) = match &source.delimiter {
                Some(delim) => {
                    let Some(expr) = self.string_text_expression(delim) else {
                        self.line(indent, "}");
                        return;
                    };
                    ("1", expr)
                }
                None => ("0", "cob_text(\"\", 0)".to_string()),
            };
            for operand in &source.operands {
                let Some(piece) = self.string_text_expression(operand) else {
                    self.line(indent, "}");
                    return;
                };
                self.line(indent + 1, &format!("if (!cob_str_ovf_{id}) {{"));
                self.line(
                    indent + 2,
                    &format!(
                        "cob_str_ovf_{id} = cob_string_append(cob_str_dst_{id}, {piece}, {has_delim}, {delim_expr}, &cob_str_ptr_{id});"
                    ),
                );
                self.line(indent + 1, "}");
            }
        }
        if let Some(ptr) = &string.pointer {
            self.emit_integer_store(ptr, &format!("cob_str_ptr_{id}"), indent + 1);
        }
        if !string.on_overflow.is_empty() && !string.not_on_overflow.is_empty() {
            self.line(indent + 1, &format!("if (cob_str_ovf_{id}) {{"));
            self.emit_block(&string.on_overflow, indent + 2);
            self.line(indent + 1, "} else {");
            self.emit_block(&string.not_on_overflow, indent + 2);
            self.line(indent + 1, "}");
        } else if !string.on_overflow.is_empty() {
            self.line(indent + 1, &format!("if (cob_str_ovf_{id}) {{"));
            self.emit_block(&string.on_overflow, indent + 2);
            self.line(indent + 1, "}");
        } else if !string.not_on_overflow.is_empty() {
            self.line(indent + 1, &format!("if (!cob_str_ovf_{id}) {{"));
            self.emit_block(&string.not_on_overflow, indent + 2);
            self.line(indent + 1, "}");
        } else {
            self.line(indent + 1, &format!("(void)cob_str_ovf_{id};"));
        }
        self.line(indent, "}");
    }

    fn emit_unstring(&mut self, unstring: &UnstringStatement, indent: usize) {
        let Some(src_text) = self.string_text_expression(&unstring.source) else {
            return;
        };
        let ptr_init = match &unstring.pointer {
            Some(ptr) => {
                let Some(expr) = self.numeric_expression(ptr, None) else {
                    return;
                };
                format!("cob_num_to_integer({expr})")
            }
            None => "1".to_string(),
        };
        let mut delim_inits = Vec::with_capacity(unstring.delimiters.len());
        for delim in &unstring.delimiters {
            let Some(expr) = self.string_text_expression(&delim.expression) else {
                return;
            };
            delim_inits.push(format!("{{{}, {expr}}}", usize::from(delim.all)));
        }
        let id = self.temporary();
        self.line(indent, "{");
        self.line(
            indent + 1,
            &format!("CobText cob_unstr_raw_{id} = {src_text};"),
        );
        self.line(
            indent + 1,
            &format!("unsigned char *cob_unstr_copy_{id} = cob_copy_text(cob_unstr_raw_{id});"),
        );
        self.line(
            indent + 1,
            &format!(
                "CobText cob_unstr_src_{id} = cob_text(cob_unstr_copy_{id}, cob_unstr_raw_{id}.length);"
            ),
        );
        self.line(
            indent + 1,
            &format!("long long cob_unstr_ptr_{id} = {ptr_init};"),
        );
        self.line(indent + 1, &format!("long long cob_unstr_cnt_{id} = 0;"));
        self.line(
            indent + 1,
            &format!(
                "int cob_unstr_ovf_{id} = (cob_unstr_ptr_{id} < 1 || (unsigned long long)cob_unstr_ptr_{id} > cob_unstr_src_{id}.length);"
            ),
        );
        let (delims_ptr, delims_len) = if delim_inits.is_empty() {
            ("NULL".to_string(), 0)
        } else {
            self.line(
                indent + 1,
                &format!(
                    "const CobDelimiter cob_unstr_delims_{id}[] = {{ {} }};",
                    delim_inits.join(", ")
                ),
            );
            (format!("cob_unstr_delims_{id}"), delim_inits.len())
        };
        for target in &unstring.targets {
            let t = self.temporary();
            self.line(indent + 1, &format!("if (!cob_unstr_ovf_{id}) {{"));
            self.line(
                indent + 2,
                &format!("CobText cob_unstr_f_{t}, cob_unstr_d_{t};"),
            );
            self.line(
                indent + 2,
                &format!(
                    "if (cob_unstring_next(cob_unstr_src_{id}, {delims_ptr}, {delims_len}, &cob_unstr_ptr_{id}, &cob_unstr_f_{t}, &cob_unstr_d_{t})) {{"
                ),
            );
            if let Some((target_field, _)) = self.field_expression(&target.expression) {
                self.line(
                    indent + 3,
                    &format!("cob_unstring_store({target_field}, cob_unstr_f_{t});"),
                );
            }
            if let Some(delim_into) = &target.delimiter_into
                && let Some((delim_field, _)) = self.field_expression(delim_into)
            {
                self.line(
                    indent + 3,
                    &format!("cob_unstring_store({delim_field}, cob_unstr_d_{t});"),
                );
            }
            if let Some(count_into) = &target.count_into {
                self.emit_integer_store(
                    count_into,
                    &format!("(long long)cob_unstr_f_{t}.length"),
                    indent + 3,
                );
            }
            self.line(indent + 3, &format!("++cob_unstr_cnt_{id};"));
            self.line(indent + 2, "}");
            self.line(indent + 1, "}");
        }
        self.line(
            indent + 1,
            &format!(
                "if (!cob_unstr_ovf_{id} && (unsigned long long)cob_unstr_ptr_{id} <= cob_unstr_src_{id}.length) cob_unstr_ovf_{id} = 1;"
            ),
        );
        self.line(indent + 1, &format!("free(cob_unstr_copy_{id});"));
        if let Some(ptr) = &unstring.pointer {
            self.emit_integer_store(ptr, &format!("cob_unstr_ptr_{id}"), indent + 1);
        }
        if let Some(tallying) = &unstring.tallying {
            if let Expression::Identifier(name, span) = tallying
                && let Some(Binding::Index(index)) = self.resolve(name, *span)
            {
                let prefix = self.prefix.clone();
                self.line(
                    indent + 1,
                    &format!(
                        "{prefix}cob_index_{index} = cob_index_add({prefix}cob_index_{index}, cob_unstr_cnt_{id});"
                    ),
                );
            } else if self.is_return_code(tallying) {
                self.line(
                    indent + 1,
                    &format!(
                        "cob_return_code = cob_index_add(cob_return_code, cob_unstr_cnt_{id});"
                    ),
                );
            } else if let Some((field, item)) = self.field_expression(tallying) {
                if !item_is_numeric(&item) {
                    self.unsupported(expression_span(tallying), "non-numeric TALLYING target");
                } else {
                    self.line(
                        indent + 1,
                        &format!(
                            "(void)cob_store({field}, cob_num_add(cob_load({field}), cob_num_integer(cob_unstr_cnt_{id})), 0);"
                        ),
                    );
                }
            }
        } else {
            self.line(indent + 1, &format!("(void)cob_unstr_cnt_{id};"));
        }
        if !unstring.on_overflow.is_empty() && !unstring.not_on_overflow.is_empty() {
            self.line(indent + 1, &format!("if (cob_unstr_ovf_{id}) {{"));
            self.emit_block(&unstring.on_overflow, indent + 2);
            self.line(indent + 1, "} else {");
            self.emit_block(&unstring.not_on_overflow, indent + 2);
            self.line(indent + 1, "}");
        } else if !unstring.on_overflow.is_empty() {
            self.line(indent + 1, &format!("if (cob_unstr_ovf_{id}) {{"));
            self.emit_block(&unstring.on_overflow, indent + 2);
            self.line(indent + 1, "}");
        } else if !unstring.not_on_overflow.is_empty() {
            self.line(indent + 1, &format!("if (!cob_unstr_ovf_{id}) {{"));
            self.emit_block(&unstring.not_on_overflow, indent + 2);
            self.line(indent + 1, "}");
        } else {
            self.line(indent + 1, &format!("(void)cob_unstr_ovf_{id};"));
        }
        self.line(indent, "}");
    }

    fn file(&mut self, name: &str, span: Span) -> Option<File> {
        let file = self
            .files
            .iter()
            .find(|file| file.control.file_name.eq_ignore_ascii_case(name))
            .cloned();
        if file.is_none() {
            self.unsupported(span, "unknown file");
        }
        file
    }

    fn file_key(&mut self, file: &File, expression: &Expression) -> Option<usize> {
        let Expression::Identifier(name, span) = expression else {
            self.unsupported(expression_span(expression), "file key expression");
            return None;
        };
        let Some(Binding::Item(item_index)) = self.resolve(name, *span) else {
            return None;
        };
        let key = file
            .keys
            .iter()
            .position(|key| key.declaration.span == self.items[item_index].declaration.span);
        if key.is_none() {
            self.unsupported(*span, "undeclared file key");
        }
        key
    }

    fn emit_open(&mut self, open: &OpenStatement, indent: usize) {
        for group in &open.groups {
            let mode = match group.mode.as_str() {
                "INPUT" => "COB_FILE_INPUT",
                "OUTPUT" => "COB_FILE_OUTPUT",
                "I-O" => "COB_FILE_IO",
                "EXTEND" => "COB_FILE_EXTEND",
                _ => {
                    self.unsupported(open.span, "OPEN mode");
                    continue;
                }
            };
            for (name, span) in &group.files {
                let Some(file) = self.file(name, *span) else {
                    continue;
                };
                if (file.is_indexed() || file.is_relative_random()) && mode == "COB_FILE_EXTEND" {
                    self.unsupported(*span, "OPEN EXTEND for a non-sequential file");
                    continue;
                }
                let Some(assignment) = &file.control.assign_to else {
                    self.unsupported(*span, "file without ASSIGN");
                    continue;
                };
                let Some(assignment) = self.text_expression(assignment) else {
                    continue;
                };
                let temporary = self.temporary();
                let prefix = self.prefix.clone();
                self.line(indent, "{");
                self.line(
                    indent + 1,
                    &format!(
                        "int cob_status_{temporary} = cob_file_open(&{prefix}cob_file_{}, {assignment}, {mode});",
                        file.index
                    ),
                );
                self.line(
                    indent + 1,
                    &format!(
                        "cob_file_check(&{prefix}cob_file_{}, cob_status_{temporary}, 0);",
                        file.index
                    ),
                );
                self.line(indent, "}");
            }
        }
    }

    fn emit_io_handlers(
        &mut self,
        file: &File,
        handlers: &IoHandlers,
        status: usize,
        indent: usize,
    ) {
        let at_end = handlers.at_end.is_some();
        let invalid = handlers.invalid_key.is_some();
        let invalid_cond = if file.is_relative_random() {
            format!(
                "cob_status_{status} == 21 || cob_status_{status} == 22 || cob_status_{status} == 23 || cob_status_{status} == 24"
            )
        } else {
            format!(
                "cob_status_{status} == 21 || cob_status_{status} == 22 || cob_status_{status} == 23"
            )
        };
        if let Some(statements) = &handlers.at_end {
            self.line(indent, &format!("if (cob_status_{status} == 10) {{"));
            self.emit_block(statements, indent + 1);
            self.line(indent, "}");
        }
        if let Some(statements) = &handlers.invalid_key {
            self.line(indent, &format!("if ({invalid_cond}) {{"));
            self.emit_block(statements, indent + 1);
            self.line(indent, "}");
        }
        self.line(
            indent,
            &format!(
                "cob_file_check(&{}cob_file_{}, cob_status_{status}, ({} && cob_status_{status} == 10) || ({} && ({invalid_cond})));",
                self.prefix,
                file.index,
                usize::from(at_end),
                usize::from(invalid)
            ),
        );
    }

    fn emit_read(&mut self, read: &ReadStatement, indent: usize) {
        let Some(file) = self.file(&read.file.0, read.file.1) else {
            return;
        };
        let call = if file.is_relative_random() {
            let keyed = read.key.is_some() || file.access_mode == FileAccessMode::Random;
            if (keyed && (read.handlers.at_end.is_some() || read.handlers.not_at_end.is_some()))
                || (!keyed
                    && (read.handlers.invalid_key.is_some()
                        || read.handlers.not_invalid_key.is_some()))
            {
                self.unsupported(read.span, "READ handler for the wrong access form");
                return;
            }
            if keyed {
                let Some(key_expr_ast) = read.key.as_ref().or(file.control.relative_key.as_ref())
                else {
                    self.unsupported(read.span, "relative file without RELATIVE KEY");
                    return;
                };
                let Some(key_expr) = self.numeric_expression(key_expr_ast, None) else {
                    return;
                };
                format!(
                    "cob_file_read_relative(&{}cob_file_{}, 1, {key_expr})",
                    self.prefix, file.index
                )
            } else {
                format!(
                    "cob_file_read_relative(&{}cob_file_{}, 0, cob_num_integer(0))",
                    self.prefix, file.index
                )
            }
        } else {
            if !file.is_indexed() && read.key.is_some() {
                self.unsupported(read.span, "keyed READ of a sequential file");
                return;
            }
            if (read.key.is_some()
                && (read.handlers.at_end.is_some() || read.handlers.not_at_end.is_some()))
                || (read.key.is_none()
                    && (read.handlers.invalid_key.is_some()
                        || read.handlers.not_invalid_key.is_some()))
            {
                self.unsupported(read.span, "READ handler for the wrong access form");
                return;
            }
            let key = match &read.key {
                Some(expression) => match self.file_key(&file, expression) {
                    Some(key) => key.to_string(),
                    None => return,
                },
                None => "-1".to_string(),
            };
            format!(
                "cob_file_read(&{}cob_file_{}, {key})",
                self.prefix, file.index
            )
        };
        let status = self.temporary();
        self.line(indent, "{");
        self.line(indent + 1, &format!("int cob_status_{status} = {call};"));
        let ok_cond = if file.has_duplicate_keys() {
            format!("cob_status_{status} == 0 || cob_status_{status} == 2")
        } else {
            format!("cob_status_{status} == 0")
        };
        self.line(indent + 1, &format!("if ({ok_cond}) {{"));
        if let Some(into) = &read.into {
            let source = Expression::Identifier(
                file.record.declaration.name.clone(),
                file.record.declaration.span,
            );
            self.emit_move(&source, std::slice::from_ref(into), indent + 2);
        }
        if let Some(statements) = &read.handlers.not_at_end {
            self.emit_block(statements, indent + 2);
        }
        if let Some(statements) = &read.handlers.not_invalid_key {
            self.emit_block(statements, indent + 2);
        }
        self.line(indent + 1, "}");
        self.emit_io_handlers(&file, &read.handlers, status, indent + 1);
        self.line(indent, "}");
    }

    fn emit_write(&mut self, write: &WriteStatement, indent: usize) {
        if write.handlers.at_end.is_some() || write.handlers.not_at_end.is_some() {
            self.unsupported(write.span, "WRITE AT END handler");
            return;
        }
        let Some((_, record)) = self.field_expression(&write.record) else {
            return;
        };
        let Some(file_index) = record.file else {
            self.unsupported(write.span, "WRITE of working-storage item");
            return;
        };
        let Some(file) = self
            .files
            .iter()
            .find(|file| file.index == file_index)
            .cloned()
        else {
            self.unsupported(write.span, "WRITE without file layout");
            return;
        };
        if record.declaration.span != file.record.declaration.span {
            self.unsupported(write.span, "WRITE of a non-record item");
            return;
        }
        let call = if file.is_relative_random() {
            if write.advancing.is_some() {
                self.unsupported(write.span, "relative WRITE with advancing");
                return;
            }
            let Some(relative_key) = &file.control.relative_key else {
                self.unsupported(write.span, "relative file without RELATIVE KEY");
                return;
            };
            let Some(key_expr) = self.numeric_expression(relative_key, None) else {
                return;
            };
            format!(
                "cob_file_write_relative(&{}cob_file_{}, {key_expr})",
                self.prefix, file.index
            )
        } else if let Some(advancing) = &write.advancing {
            let before = usize::from(advancing.before);
            if let Some(lines) = &advancing.lines {
                let Some(lines_expr) = self.numeric_expression(lines, None) else {
                    return;
                };
                format!(
                    "cob_file_write_advancing(&{}cob_file_{}, {before}, 0, {lines_expr})",
                    self.prefix, file.index
                )
            } else {
                format!(
                    "cob_file_write_advancing(&{}cob_file_{}, {before}, 1, cob_num_integer(1))",
                    self.prefix, file.index
                )
            }
        } else {
            format!("cob_file_write(&{}cob_file_{})", self.prefix, file.index)
        };
        if let Some(source) = &write.from {
            self.emit_move(source, std::slice::from_ref(&write.record), indent);
        }
        let status = self.temporary();
        self.line(indent, "{");
        self.line(indent + 1, &format!("int cob_status_{status} = {call};"));
        if let Some(statements) = &write.handlers.not_invalid_key {
            let ok_cond = if file.has_duplicate_keys() {
                format!("cob_status_{status} == 0 || cob_status_{status} == 2")
            } else {
                format!("cob_status_{status} == 0")
            };
            self.line(indent + 1, &format!("if ({ok_cond}) {{"));
            self.emit_block(statements, indent + 2);
            self.line(indent + 1, "}");
        }
        self.emit_io_handlers(&file, &write.handlers, status, indent + 1);
        self.line(indent, "}");
    }

    fn emit_start(&mut self, start: &StartStatement, indent: usize) {
        if start.handlers.at_end.is_some() || start.handlers.not_at_end.is_some() {
            self.unsupported(start.span, "START AT END handler");
            return;
        }
        let Some(file) = self.file(&start.file.0, start.file.1) else {
            return;
        };
        let Some((operator, key)) = &start.key else {
            self.unsupported(start.span, "START without a key");
            return;
        };
        let (relation, is_equal) = match operator {
            BinaryOperator::Equal => ("COB_START_EQ", true),
            BinaryOperator::GreaterThan => ("COB_START_GT", false),
            BinaryOperator::GreaterThanOrEqual => ("COB_START_GE", false),
            BinaryOperator::LessThan => ("COB_START_LT", false),
            BinaryOperator::LessThanOrEqual => ("COB_START_LE", false),
            _ => {
                self.unsupported(start.span, "START key relation");
                return;
            }
        };
        let call = if file.is_relative_random() {
            let Some(key_expr) = self.numeric_expression(key, None) else {
                return;
            };
            format!(
                "cob_file_start_relative(&{}cob_file_{}, {key_expr}, {relation})",
                self.prefix, file.index
            )
        } else if file.is_indexed() {
            let Some(key_index) = self.file_key(&file, key) else {
                return;
            };
            if is_equal {
                format!(
                    "cob_file_start(&{}cob_file_{}, {key_index})",
                    self.prefix, file.index
                )
            } else {
                format!(
                    "cob_file_start_rel(&{}cob_file_{}, {key_index}, {relation})",
                    self.prefix, file.index
                )
            }
        } else {
            self.unsupported(start.span, "START of a non-indexed file");
            return;
        };
        let status = self.temporary();
        self.line(indent, "{");
        self.line(indent + 1, &format!("int cob_status_{status} = {call};"));
        if let Some(statements) = &start.handlers.not_invalid_key {
            self.line(indent + 1, &format!("if (cob_status_{status} == 0) {{"));
            self.emit_block(statements, indent + 2);
            self.line(indent + 1, "}");
        }
        self.emit_io_handlers(&file, &start.handlers, status, indent + 1);
        self.line(indent, "}");
    }

    fn emit_display(&mut self, expression: &Expression, indent: usize) {
        match expression {
            Expression::NumericLiteral(value, _) => self.line(
                indent,
                &format!("cob_display({}, {});", c_string(value), value.len()),
            ),
            Expression::Identifier(name, span) => match self.resolve(name, *span) {
                Some(Binding::Index(index)) => {
                    self.line(
                        indent,
                        &format!("cob_display_index({}cob_index_{index});", self.prefix),
                    );
                }
                Some(Binding::ReturnCode) => {
                    self.line(indent, "cob_display_index(cob_return_code);");
                }
                Some(Binding::Item(_)) => {
                    if let Some((field, _)) = self.field_expression(expression) {
                        self.line(indent, &format!("cob_display_field({field});"));
                    }
                }
                None => {}
            },
            Expression::Subscript { .. } | Expression::RefMod { .. } => {
                if let Some((field, _)) = self.field_expression(expression) {
                    self.line(indent, &format!("cob_display_field({field});"));
                }
            }
            Expression::FigurativeConstant(value, span) => {
                if matches!(value.as_str(), "HIGH-VALUE" | "HIGH-VALUES") {
                    self.line(indent, "cob_display(\"\\377\", 1);");
                    return;
                }
                let text = match value.as_str() {
                    "SPACE" | "SPACES" => " ",
                    "ZERO" | "ZEROS" | "ZEROES" => "0",
                    "LOW-VALUE" | "LOW-VALUES" | "NULL" | "NULLS" => "\0",
                    "QUOTE" | "QUOTES" => "\"",
                    _ => {
                        self.unsupported(*span, "DISPLAY figurative constant");
                        return;
                    }
                };
                self.line(indent, &format!("cob_display({}, 1);", c_string(text)));
            }
            Expression::FunctionCall { .. }
            | Expression::BinaryOp { .. }
            | Expression::UnaryOp { .. } => {
                if self.expression_is_numeric(expression) == Some(true) {
                    if let Some(num) = self.numeric_expression(expression, None) {
                        self.line(indent, &format!("cob_display_num({num});"));
                    }
                } else if let Some(text) = self.text_expression(expression) {
                    let tmp = self.temporary();
                    self.line(indent, "{");
                    self.line(indent + 1, &format!("CobText cob_disp_{tmp} = {text};"));
                    self.line(
                        indent + 1,
                        &format!(
                            "cob_display((const char *)cob_disp_{tmp}.data, cob_disp_{tmp}.length);"
                        ),
                    );
                    self.line(indent, "}");
                }
            }
            _ => self.unsupported(expression_span(expression), "DISPLAY operand"),
        }
    }

    fn emit_initialize(&mut self, init: &InitializeStatement, indent: usize) {
        for target in &init.targets {
            let Some((name, indices, span)) = expr_name_and_indices(target) else {
                self.unsupported(init.span, "INITIALIZE target");
                continue;
            };
            let Some(Binding::Item(item_index)) = self.resolve(name, span) else {
                self.unsupported(span, "INITIALIZE target");
                continue;
            };
            let root = self.items[item_index].clone();
            if indices.len() > root.dimensions.len() {
                self.unsupported(span, "table reference without matching subscripts");
                continue;
            }
            let mut offset = root.offset.to_string();
            let mut ok = true;
            for (dimension, index) in root.dimensions.iter().zip(indices) {
                let Some(value) = self.numeric_expression(index, None) else {
                    ok = false;
                    break;
                };
                write!(
                    offset,
                    " + cob_index({value}, {}) * {}",
                    dimension.count, dimension.stride
                )
                .unwrap();
            }
            if !ok {
                continue;
            }
            let base_id = self.temporary();
            let base_var = format!("cob_init_base_{base_id}");
            self.line(indent, "{");
            self.line(indent + 1, &format!("size_t {base_var} = {offset};"));
            let mut loop_offsets = Vec::new();
            self.emit_initialize_item(
                item_index,
                root.offset,
                &base_var,
                indices.len(),
                &mut loop_offsets,
                &init.replacing,
                indent + 1,
            );
            self.line(indent, "}");
        }
    }

    #[allow(clippy::too_many_arguments)]
    fn emit_initialize_item(
        &mut self,
        item_index: usize,
        root_offset: usize,
        base_var: &str,
        bound_dims: usize,
        loop_offsets: &mut Vec<(String, usize)>,
        replacing: &[InitializeReplacing],
        indent: usize,
    ) {
        let item = self.items[item_index].clone();
        if item.declaration.name.eq_ignore_ascii_case("FILLER")
            || item.declaration.redefines.is_some()
        {
            return;
        }
        let mut loop_indent = indent;
        let loop_pushed = if item.dimensions.len() > bound_dims
            && let Some(dim) = item
                .dimensions
                .last()
                .filter(|_| item.declaration.occurs.is_some())
        {
            let tmp = self.temporary();
            let var = format!("cob_init_{tmp}");
            self.line(
                indent,
                &format!("for (size_t {var} = 0; {var} < {}; ++{var}) {{", dim.count),
            );
            loop_offsets.push((var, dim.stride));
            loop_indent += 1;
            true
        } else {
            false
        };

        if item.children.is_empty() {
            let mut offset = format!("{base_var} + {}", item.offset - root_offset);
            for (var, stride) in loop_offsets.iter() {
                write!(offset, " + {var} * {stride}").unwrap();
            }
            let field = self.field_for_item(&item, &offset);
            let category = initialize_category(&item);
            let is_numeric_val = matches!(
                category,
                InitializeCategory::Numeric | InitializeCategory::NumericEdited
            );
            if let Some(rep) = replacing.iter().find(|rep| rep.category == category) {
                match &rep.value {
                    Expression::FigurativeConstant(word, span)
                        if !(is_numeric_val && is_zero(word)) =>
                    {
                        self.emit_fill(&field, false, word, *span, loop_indent);
                    }
                    Expression::FigurativeConstant(..) if is_numeric_val => {
                        self.line(
                            loop_indent,
                            &format!("(void)cob_store({field}, cob_num_integer(0), 0);"),
                        );
                    }
                    _ if is_numeric_val => {
                        if self.expression_is_numeric(&rep.value) == Some(true) {
                            if let Some(expr) = self.numeric_expression(&rep.value, None) {
                                self.line(
                                    loop_indent,
                                    &format!("(void)cob_store({field}, {expr}, 0);"),
                                );
                            }
                        } else if let Some(text) = self.text_expression(&rep.value) {
                            let tmp = self.temporary();
                            self.line(loop_indent, &format!("CobText cob_rep_{tmp} = {text};"));
                            self.line(
                                loop_indent,
                                &format!(
                                    "(void)cob_store({field}, cob_num_parse((const char *)cob_rep_{tmp}.data, cob_rep_{tmp}.length), 0);"
                                ),
                            );
                        }
                    }
                    _ => {
                        if let Some(text) = self.text_expression(&rep.value) {
                            self.line(loop_indent, &format!("cob_move_text({field}, {text});"));
                        }
                    }
                }
            } else if is_numeric_val {
                self.line(
                    loop_indent,
                    &format!("(void)cob_store({field}, cob_num_integer(0), 0);"),
                );
            } else {
                self.line(loop_indent, &format!("cob_fill({field}, ' ');"));
            }
        } else {
            for child in item.children {
                self.emit_initialize_item(
                    child,
                    root_offset,
                    base_var,
                    bound_dims,
                    loop_offsets,
                    replacing,
                    loop_indent,
                );
            }
        }

        if loop_pushed {
            loop_offsets.pop();
            self.line(indent, "}");
        }
    }

    fn emit_move_corresponding(
        &mut self,
        source: &Expression,
        targets: &[Expression],
        span: Span,
        indent: usize,
    ) {
        let Some((src_name, src_indices, _)) = expr_name_and_indices(source) else {
            self.unsupported(span, "MOVE CORRESPONDING source");
            return;
        };
        let Some(Binding::Item(src_index)) = self.resolve(src_name, span) else {
            self.unsupported(span, "MOVE CORRESPONDING source");
            return;
        };
        for target in targets {
            let Some((dst_name, dst_indices, _)) = expr_name_and_indices(target) else {
                self.unsupported(span, "MOVE CORRESPONDING target");
                continue;
            };
            let Some(Binding::Item(dst_index)) = self.resolve(dst_name, span) else {
                self.unsupported(span, "MOVE CORRESPONDING target");
                continue;
            };
            self.emit_move_corr_items(src_index, src_indices, dst_index, dst_indices, span, indent);
        }
    }

    fn emit_move_corr_items(
        &mut self,
        src_index: usize,
        src_indices: &[Expression],
        dst_index: usize,
        dst_indices: &[Expression],
        span: Span,
        indent: usize,
    ) {
        let src_children = self.items[src_index].children.clone();
        let dst_children = self.items[dst_index].children.clone();
        for src_child_idx in src_children {
            let src_child = self.items[src_child_idx].clone();
            if src_child.declaration.name.eq_ignore_ascii_case("FILLER")
                || src_child.declaration.occurs.is_some()
                || src_child.declaration.redefines.is_some()
            {
                continue;
            }
            let Some(dst_child_idx) = dst_children.iter().copied().find(|&idx| {
                let c = &self.items[idx];
                !c.declaration.name.eq_ignore_ascii_case("FILLER")
                    && c.declaration.occurs.is_none()
                    && c.declaration.redefines.is_none()
                    && c.declaration
                        .name
                        .eq_ignore_ascii_case(&src_child.declaration.name)
            }) else {
                continue;
            };
            let dst_child = self.items[dst_child_idx].clone();
            if !src_child.children.is_empty() && !dst_child.children.is_empty() {
                self.emit_move_corr_items(
                    src_child_idx,
                    src_indices,
                    dst_child_idx,
                    dst_indices,
                    span,
                    indent,
                );
            } else if src_child.children.is_empty() && dst_child.children.is_empty() {
                let make_ref = |qualifiers: &[String], indices: &[Expression]| {
                    let full_name = qualifiers.join(" OF ");
                    if indices.is_empty() {
                        Expression::Identifier(full_name, span)
                    } else {
                        Expression::Subscript {
                            name: full_name,
                            indices: indices.to_vec(),
                            span,
                        }
                    }
                };
                self.emit_move(
                    &make_ref(&src_child.qualifiers, src_indices),
                    &[make_ref(&dst_child.qualifiers, dst_indices)],
                    indent,
                );
            }
        }
    }

    fn emit_move(&mut self, source: &Expression, targets: &[Expression], indent: usize) {
        if let Expression::FigurativeConstant(value, span) = source {
            for target in targets {
                if self.is_return_code(target) {
                    if is_zero(value) {
                        self.line(indent, "cob_return_code = 0;");
                    } else {
                        self.unsupported(*span, "figurative constant for numeric item");
                    }
                } else if let Some((field, item)) = self.field_expression(target) {
                    self.emit_fill(&field, item_is_numeric(&item), value, *span, indent);
                }
            }
            return;
        }
        let upper = match source {
            Expression::FunctionCall {
                name, arguments, ..
            } if name.eq_ignore_ascii_case("UPPER-CASE") && arguments.len() == 1 => {
                Some(&arguments[0])
            }
            _ => None,
        };
        let numeric = if upper.is_some() {
            false
        } else {
            match self.expression_is_numeric(source) {
                Some(value) => value,
                None => return,
            }
        };
        let temporary = self.temporary();
        self.line(indent, "{");
        if numeric {
            let source_is_storage_item = match source {
                Expression::Identifier(name, span) => {
                    matches!(self.resolve(name, *span), Some(Binding::Item(_)))
                }
                Expression::Subscript { .. } => true,
                _ => false,
            };
            let need_num = !source_is_storage_item
                || targets
                    .iter()
                    .any(|target| self.expression_is_numeric(target) == Some(true));
            if need_num {
                let Some(value) = self.numeric_expression(source, None) else {
                    self.line(indent, "}");
                    return;
                };
                self.line(
                    indent + 1,
                    &format!("CobNum cob_move_{temporary} = {value};"),
                );
            }
            let copy_text = source_is_storage_item
                && targets
                    .iter()
                    .any(|target| self.expression_is_numeric(target) == Some(false));
            if copy_text && let Some(text) = self.text_expression(source) {
                self.line(
                    indent + 1,
                    &format!("CobText cob_text_{temporary} = {text};"),
                );
                self.line(
                    indent + 1,
                    &format!(
                        "unsigned char *cob_copy_{temporary} = cob_copy_text(cob_text_{temporary});"
                    ),
                );
                self.line(
                    indent + 1,
                    &format!("cob_text_{temporary} = cob_text(cob_copy_{temporary}, cob_text_{temporary}.length);"),
                );
            }
            for target in targets {
                if self.is_return_code(target) {
                    self.line(
                        indent + 1,
                        &format!("cob_return_code = cob_num_to_integer(cob_move_{temporary});"),
                    );
                } else if let Some((field, item)) = self.field_expression(target) {
                    if item_is_numeric(&item) {
                        self.line(
                            indent + 1,
                            &format!("(void)cob_store({field}, cob_move_{temporary}, 0);"),
                        );
                    } else if source_is_storage_item {
                        self.line(
                            indent + 1,
                            &format!("cob_move_text({field}, cob_text_{temporary});"),
                        );
                    } else {
                        self.line(
                            indent + 1,
                            &format!("cob_move_num_to_text({field}, cob_move_{temporary});"),
                        );
                    }
                }
            }
            if copy_text {
                self.line(indent + 1, &format!("free(cob_copy_{temporary});"));
            }
        } else {
            let Some(text) = self.text_expression(upper.unwrap_or(source)) else {
                self.line(indent, "}");
                return;
            };
            self.line(
                indent + 1,
                &format!("CobText cob_text_{temporary} = {text};"),
            );
            self.line(
                indent + 1,
                &format!(
                    "unsigned char *cob_copy_{temporary} = cob_copy_text(cob_text_{temporary});"
                ),
            );
            self.line(
                indent + 1,
                &format!("cob_text_{temporary} = cob_text(cob_copy_{temporary}, cob_text_{temporary}.length);"),
            );
            for target in targets {
                if self.is_return_code(target) {
                    self.line(
                        indent + 1,
                        &format!(
                            "cob_return_code = cob_num_to_integer(cob_num_parse((const char *)cob_text_{temporary}.data, cob_text_{temporary}.length));"
                        ),
                    );
                } else if let Some((field, item)) = self.field_expression(target) {
                    if item_is_numeric(&item) {
                        self.line(
                            indent + 1,
                            &format!(
                                "(void)cob_store({field}, cob_num_parse((const char *)cob_text_{temporary}.data, cob_text_{temporary}.length), 0);"
                            ),
                        );
                    } else {
                        let function = if upper.is_some() {
                            "cob_move_upper"
                        } else {
                            "cob_move_text"
                        };
                        self.line(
                            indent + 1,
                            &format!("{function}({field}, cob_text_{temporary});"),
                        );
                    }
                }
            }
            self.line(indent + 1, &format!("free(cob_copy_{temporary});"));
        }
        self.line(indent, "}");
    }

    fn expression_is_numeric(&mut self, expression: &Expression) -> Option<bool> {
        match expression {
            Expression::NumericLiteral(..)
            | Expression::BinaryOp { .. }
            | Expression::UnaryOp { .. } => Some(true),
            Expression::StringLiteral(..) | Expression::RefMod { .. } => Some(false),
            Expression::FunctionCall { name, span, .. } => {
                let upper = name.to_ascii_uppercase();
                match upper.as_str() {
                    "LENGTH" | "ORD" | "MOD" | "INTEGER-OF-DATE" => Some(true),
                    "UPPER-CASE" | "LOWER-CASE" | "REVERSE" => Some(false),
                    _ => {
                        self.unsupported(*span, "intrinsic function");
                        None
                    }
                }
            }
            Expression::FigurativeConstant(value, _) if is_zero(value) => Some(true),
            Expression::FigurativeConstant(value, span) => {
                if figurative_c_byte(value).is_some() {
                    Some(false)
                } else {
                    self.unsupported(*span, "figurative constant");
                    None
                }
            }
            Expression::Identifier(name, span) => match self.resolve(name, *span)? {
                Binding::Item(item) => Some(item_is_numeric(&self.items[item])),
                Binding::Index(_) | Binding::ReturnCode => Some(true),
            },
            Expression::Subscript { .. } => {
                let (_, item) = self.field_expression(expression)?;
                Some(item_is_numeric(&item))
            }
        }
    }

    fn temporary(&mut self) -> usize {
        let result = self.next_temporary;
        self.next_temporary += 1;
        result
    }

    fn line(&mut self, indent: usize, text: &str) {
        writeln!(self.output, "{}{text}", "    ".repeat(indent)).unwrap();
    }

    fn unsupported(&mut self, span: Span, feature: &str) {
        self.diagnostics.push(
            Diagnostic::error(
                "cobol::codegen::unsupported",
                format!("C code generation does not support this {feature}"),
            )
            .with_span(span),
        );
    }
}

fn c_string(value: &str) -> String {
    let mut result = String::from("\"");
    for byte in value.bytes() {
        match byte {
            b'"' => result.push_str("\\\""),
            b'\\' => result.push_str("\\\\"),
            b'?' => result.push_str("\\?"),
            0x20..=0x7e => result.push(char::from(byte)),
            _ => write!(result, "\\{byte:03o}").unwrap(),
        }
    }
    result.push('"');
    result
}

fn is_zero(value: &str) -> bool {
    matches!(value, "ZERO" | "ZEROS" | "ZEROES")
}

fn figurative_c_byte(value: &str) -> Option<&'static str> {
    match value {
        "ZERO" | "ZEROS" | "ZEROES" => Some("'0'"),
        "SPACE" | "SPACES" => Some("' '"),
        "LOW-VALUE" | "LOW-VALUES" | "NULL" | "NULLS" => Some("0"),
        "HIGH-VALUE" | "HIGH-VALUES" => Some("UCHAR_MAX"),
        "QUOTE" | "QUOTES" => Some("'\"'"),
        _ => None,
    }
}

fn expr_name_and_indices(expression: &Expression) -> Option<(&str, &[Expression], Span)> {
    match expression {
        Expression::Identifier(name, span) => Some((name, &[], *span)),
        Expression::Subscript {
            name,
            indices,
            span,
        } => Some((name, indices, *span)),
        _ => None,
    }
}

fn literal_expression(literal: &Literal) -> Expression {
    match literal {
        Literal::Numeric(value, span) => Expression::NumericLiteral(value.clone(), *span),
        Literal::String(value, span) | Literal::All(value, span) => {
            Expression::StringLiteral(value.clone(), *span)
        }
        Literal::FigurativeConstant(value, span) => {
            Expression::FigurativeConstant(value.clone(), *span)
        }
    }
}

fn initialize_category(item: &Item) -> InitializeCategory {
    match &item.picture {
        Some(info) if info.data_type == DataType::Numeric && !info.edited => {
            InitializeCategory::Numeric
        }
        Some(info) if info.data_type == DataType::Numeric && info.edited => {
            InitializeCategory::NumericEdited
        }
        Some(info) if info.edited => InitializeCategory::AlphanumericEdited,
        Some(info) if info.data_type == DataType::Alphabetic => InitializeCategory::Alphabetic,
        _ => InitializeCategory::Alphanumeric,
    }
}

fn inspect_mode(mode: InspectMode) -> &'static str {
    match mode {
        InspectMode::Characters => "COB_INSPECT_CHARACTERS",
        InspectMode::All => "COB_INSPECT_ALL",
        InspectMode::Leading => "COB_INSPECT_LEADING",
        InspectMode::First => "COB_INSPECT_FIRST",
    }
}

fn item_is_numeric(item: &Item) -> bool {
    item.picture
        .as_ref()
        .is_some_and(|picture| picture.data_type == DataType::Numeric)
}

fn floating_digits(pattern: &str) -> usize {
    ['$', '+', '-']
        .into_iter()
        .map(|symbol| {
            pattern
                .bytes()
                .filter(|&b| b == symbol as u8)
                .count()
                .saturating_sub(1)
        })
        .sum()
}

fn effective_digits(picture: &PictureInfo) -> usize {
    picture.digits + floating_digits(&picture.pattern)
}

fn supported_edited_picture(pattern: &str) -> bool {
    pattern.chars().all(|ch| {
        matches!(
            ch,
            '9' | 'Z' | '*' | '.' | 'V' | ',' | 'B' | '0' | '/' | '$' | '+' | '-'
        )
    })
}

fn expression_span(expression: &Expression) -> Span {
    match expression {
        Expression::Identifier(_, span)
        | Expression::NumericLiteral(_, span)
        | Expression::StringLiteral(_, span)
        | Expression::FigurativeConstant(_, span) => *span,
        Expression::Subscript { span, .. }
        | Expression::RefMod { span, .. }
        | Expression::FunctionCall { span, .. }
        | Expression::BinaryOp { span, .. }
        | Expression::UnaryOp { span, .. } => *span,
    }
}

#[cfg(test)]
mod tests;
