use std::collections::{HashMap, HashSet};

use crate::diagnostics::Diagnostic;
use crate::parser::{
    BinaryOperator, Condition, DataItem, EvaluateChoice, Expression, FileDescription,
    InitializeCategory, InspectRegion, IoHandlers, Literal, PerformStatement, Program, SetKind,
    Statement,
};
use crate::source::{FileId, Span};

use super::errors;
use super::layout::{StorageLayout, compute_layout, picture_info};
use super::symbol_table::{Scope, Symbol, SymbolKind, SymbolTable};
use super::type_system::{
    DataType, can_operate_arithmetic, is_move_compatible, is_valid_picture, parse_picture,
};

#[derive(Debug, Clone)]
pub struct AnalyzedProgram {
    pub program: Program,
    pub symbol_table: SymbolTable,
    pub layout: StorageLayout,
}

/// Table facts about a declared data item, used to check subscripts and I/O.
#[derive(Debug, Clone, Default)]
struct ItemInfo {
    /// Number of `OCCURS` clauses on the item and its ancestors.
    table_depth: usize,
    /// Bounds of each enclosing/current `OCCURS` dimension.
    table_bounds: Vec<usize>,
    /// For a record under an FD, the file it belongs to.
    file: Option<String>,
}

pub struct SemanticAnalyzer<'a> {
    program: &'a Program,
    symbol_table: SymbolTable,
    paragraphs: HashSet<String>,
    sections: HashSet<String>,
    files: HashSet<String>,
    items: HashMap<(String, Vec<String>), ItemInfo>,
    diagnostics: Vec<Diagnostic>,
}

pub fn analyze(program: &Program) -> (AnalyzedProgram, Vec<Diagnostic>) {
    let mut analyzer = SemanticAnalyzer::new(program);
    analyzer.collect_symbols();
    analyzer.validate_program();
    (
        AnalyzedProgram {
            program: program.clone(),
            symbol_table: analyzer.symbol_table,
            layout: compute_layout(program.data_division.as_ref()),
        },
        analyzer.diagnostics,
    )
}

impl<'a> SemanticAnalyzer<'a> {
    pub fn new(program: &'a Program) -> Self {
        Self {
            program,
            symbol_table: SymbolTable::default(),
            paragraphs: HashSet::new(),
            sections: HashSet::new(),
            files: HashSet::new(),
            items: HashMap::new(),
            diagnostics: Vec::new(),
        }
    }

    fn item_info(&self, name: &str) -> Option<&ItemInfo> {
        let (base_name, qualifiers) = split_qualified_name(name);
        let mut matches = self
            .items
            .iter()
            .filter(|((item_name, item_qualifiers), _)| {
                item_name == &base_name.to_ascii_uppercase()
                    && qualifiers_match(item_qualifiers, &qualifiers)
            })
            .map(|(_, info)| info);
        let info = matches.next()?;
        matches.next().is_none().then_some(info)
    }

    fn matching_data_items(&self, name: &str) -> Vec<Symbol> {
        let (base_name, qualifiers) = split_qualified_name(name);
        let mut matches: Vec<Symbol> = self
            .symbol_table
            .lookup_all(base_name, Scope::Global)
            .iter()
            .filter(|symbol| {
                matches!(
                    symbol.kind,
                    SymbolKind::DataItem | SymbolKind::IndexName | SymbolKind::ConditionName
                ) && qualifiers_match(&symbol.qualifiers, &qualifiers)
            })
            .cloned()
            .collect();
        if matches.is_empty()
            && qualifiers.is_empty()
            && base_name.eq_ignore_ascii_case("RETURN-CODE")
        {
            matches.push(Symbol {
                name: "RETURN-CODE".to_string(),
                qualifiers: Vec::new(),
                span: Span::new(FileId(0), 0, 0),
                data_type: DataType::Numeric,
                kind: SymbolKind::DataItem,
                level: 77,
                scope: Scope::Global,
            });
        }
        matches
    }

    fn unique_data_item(&self, name: &str) -> Option<Symbol> {
        let mut matches = self.matching_data_items(name).into_iter();
        let item = matches.next()?;
        matches.next().is_none().then_some(item)
    }

    fn resolve_data_item(&mut self, name: &str, span: Span) -> Option<Symbol> {
        let matches = self.matching_data_items(name);
        match matches.as_slice() {
            [symbol] => Some(symbol.clone()),
            [] => {
                self.diagnostics
                    .push(errors::undefined_identifier(name, span));
                None
            }
            _ => {
                self.diagnostics
                    .push(errors::ambiguous_identifier(name, span));
                None
            }
        }
    }

    fn collect_symbols(&mut self) {
        if let Some(data_division) = &self.program.data_division {
            if let Some(file_section) = &data_division.file_section {
                for file in &file_section.file_descriptions {
                    self.declare_file(file);
                }
            }
            if let Some(working_storage) = &data_division.working_storage_section {
                for item in &working_storage.data_items {
                    self.declare_data_item(item, 0, None, &[], &[]);
                }
            }
            if let Some(linkage) = &data_division.linkage_section {
                for item in &linkage.data_items {
                    self.declare_data_item(item, 0, None, &[], &[]);
                }
            }
        }

        if let Some(procedure_division) = &self.program.procedure_division {
            for section in &procedure_division.sections {
                let name = section.name.to_ascii_uppercase();
                self.sections.insert(name.clone());
                self.declare(Symbol {
                    name,
                    qualifiers: Vec::new(),
                    span: section.span,
                    data_type: DataType::Alphanumeric,
                    kind: SymbolKind::Section,
                    level: 0,
                    scope: Scope::Global,
                });
            }
            for paragraph in &procedure_division.paragraphs {
                let name = paragraph.name.to_ascii_uppercase();
                self.paragraphs.insert(name.clone());
                self.declare(Symbol {
                    name,
                    qualifiers: Vec::new(),
                    span: paragraph.span,
                    data_type: DataType::Alphanumeric,
                    kind: SymbolKind::Paragraph,
                    level: 0,
                    scope: Scope::Global,
                });
            }
        }
    }

    fn declare_data_item(
        &mut self,
        item: &DataItem,
        parent_depth: usize,
        file: Option<&str>,
        parents: &[String],
        parent_bounds: &[usize],
    ) {
        let is_filler = item.name.eq_ignore_ascii_case("FILLER");
        let depth = parent_depth + usize::from(item.occurs.is_some());
        let mut table_bounds = parent_bounds.to_vec();
        if let Some(bound) = item
            .occurs
            .as_deref()
            .and_then(|count| count.parse::<usize>().ok())
            .filter(|count| *count > 0)
        {
            table_bounds.push(bound);
        }
        let qualifiers: Vec<_> = parents
            .iter()
            .rev()
            .map(|parent| parent.to_ascii_uppercase())
            .collect();
        let data_type = item
            .picture
            .as_deref()
            .map(parse_picture)
            .unwrap_or(DataType::Alphanumeric);
        if !is_filler {
            self.items
                .entry((item.name.to_ascii_uppercase(), qualifiers.clone()))
                .or_insert(ItemInfo {
                    table_depth: depth,
                    table_bounds: table_bounds.clone(),
                    file: file.map(str::to_string),
                });
            self.declare(Symbol {
                name: item.name.to_ascii_uppercase(),
                qualifiers: qualifiers.clone(),
                span: item.span,
                data_type,
                kind: SymbolKind::DataItem,
                level: item.level,
                scope: Scope::Global,
            });
        }
        let mut condition_qualifiers = if is_filler {
            Vec::new()
        } else {
            vec![item.name.to_ascii_uppercase()]
        };
        condition_qualifiers.extend(qualifiers.iter().cloned());
        for condition_name in &item.condition_names {
            self.declare(Symbol {
                name: condition_name.name.to_ascii_uppercase(),
                qualifiers: condition_qualifiers.clone(),
                span: condition_name.span,
                data_type,
                kind: SymbolKind::ConditionName,
                level: 88,
                scope: Scope::Global,
            });
        }
        for index_name in &item.indexed_by {
            self.declare(Symbol {
                name: index_name.to_ascii_uppercase(),
                qualifiers: Vec::new(),
                span: item.span,
                data_type: DataType::Numeric,
                kind: SymbolKind::IndexName,
                level: 0,
                scope: Scope::Global,
            });
        }
        let mut child_parents = parents.to_vec();
        if !is_filler {
            child_parents.push(item.name.clone());
        }
        for child in &item.children {
            self.declare_data_item(child, depth, file, &child_parents, &table_bounds);
        }
    }

    fn declare_file(&mut self, file: &FileDescription) {
        let name = file.file_name.to_ascii_uppercase();
        self.files.insert(name.clone());
        self.declare(Symbol {
            name,
            qualifiers: Vec::new(),
            span: file.span,
            data_type: DataType::Alphanumeric,
            kind: SymbolKind::File,
            level: 0,
            scope: Scope::Global,
        });
        for record in &file.records {
            self.declare_data_item(
                record,
                0,
                Some(&file.file_name.to_ascii_uppercase()),
                &[],
                &[],
            );
        }
    }

    fn declare(&mut self, symbol: Symbol) {
        if !self.symbol_table.declare(symbol.clone()) {
            self.diagnostics
                .push(errors::duplicate_identifier(&symbol.name, symbol.span));
        }
    }

    fn validate_program(&mut self) {
        if let Some(data_division) = &self.program.data_division {
            if let Some(file_section) = &data_division.file_section {
                for file in &file_section.file_descriptions {
                    self.validate_data_items(&file.records);
                }
            }
            if let Some(working_storage) = &data_division.working_storage_section {
                self.validate_data_items(&working_storage.data_items);
            }
            if let Some(linkage) = &data_division.linkage_section {
                self.validate_data_items(&linkage.data_items);
            }
        }
        self.validate_file_controls();

        if let Some(procedure_division) = &self.program.procedure_division {
            for param in &procedure_division.using {
                self.resolve_data_item(param, procedure_division.span);
            }
            self.validate_block(&procedure_division.statements);
            for section in &procedure_division.sections {
                self.validate_block(&section.statements);
            }
            for paragraph in &procedure_division.paragraphs {
                self.validate_block(&paragraph.statements);
            }
        }
    }

    fn validate_file_controls(&mut self) {
        let Some(section) = self
            .program
            .environment_division
            .as_ref()
            .and_then(|environment| environment.input_output_section.as_ref())
        else {
            return;
        };
        for control in &section.file_controls {
            if !self.files.contains(&control.file_name.to_ascii_uppercase()) {
                self.diagnostics
                    .push(errors::file_not_declared(&control.file_name, control.span));
            }
            for expression in control
                .assign_to
                .iter()
                .chain(&control.record_key)
                .chain(&control.relative_key)
                .chain(control.alternate_keys.iter().map(|key| &key.expression))
                .chain(&control.file_status)
            {
                self.expression_type(expression);
            }
            if let Some(relative_key) = &control.relative_key {
                self.check_numeric_expression(relative_key);
            }
        }
    }

    fn check_file(&mut self, file: &(String, Span)) {
        if !self.files.contains(&file.0.to_ascii_uppercase()) {
            self.diagnostics
                .push(errors::file_not_declared(&file.0, file.1));
        }
    }

    fn validate_block(&mut self, statements: &[Statement]) {
        for statement in statements {
            self.validate_statement(statement);
        }
    }

    fn validate_handlers(&mut self, handlers: &IoHandlers) {
        for block in [
            &handlers.at_end,
            &handlers.not_at_end,
            &handlers.invalid_key,
            &handlers.not_invalid_key,
        ]
        .into_iter()
        .flatten()
        {
            self.validate_block(block);
        }
    }

    fn validate_varying(&mut self, varying: &crate::parser::PerformVarying) {
        if let Some(paragraph) = &varying.paragraph {
            self.check_paragraph(paragraph, varying.span);
        }
        for (variable, from, by, condition) in std::iter::once((
            &varying.variable,
            &varying.from,
            &varying.by,
            &varying.condition,
        ))
        .chain(
            varying
                .after
                .iter()
                .map(|after| (&after.variable, &after.from, &after.by, &after.condition)),
        ) {
            self.check_numeric_expression(variable);
            self.check_numeric_expression(from);
            self.check_numeric_expression(by);
            self.validate_condition(condition);
        }
        self.validate_block(&varying.body);
    }

    fn validate_region(&mut self, region: &InspectRegion) {
        for limit in region.before.iter().chain(&region.after) {
            self.check_operand_type(limit, "text");
        }
    }

    fn validate_data_items(&mut self, items: &[DataItem]) {
        for (index, item) in items.iter().enumerate() {
            if let Some(name) = &item.redefines {
                let target = items[..index]
                    .iter()
                    .find(|candidate| candidate.name.eq_ignore_ascii_case(name));
                if !target.is_some_and(|target| target.level == item.level) {
                    self.diagnostics
                        .push(errors::invalid_redefines(name, item.span));
                }
            }
            self.validate_data_item(item);
        }
    }

    fn validate_data_item(&mut self, item: &DataItem) {
        if let Some(picture) = &item.picture
            && !is_valid_picture(picture)
        {
            self.diagnostics
                .push(errors::invalid_picture(picture, item.span));
        }
        if item.picture.is_some() && !item.children.is_empty() {
            self.diagnostics
                .push(errors::group_with_picture(&item.name, item.span));
        }
        if item.picture.is_none() && item.children.is_empty() {
            self.diagnostics
                .push(errors::missing_picture(&item.name, item.span));
        }
        if let Some(count) = &item.occurs
            && !count.parse::<usize>().is_ok_and(|count| count > 0)
        {
            self.diagnostics
                .push(errors::invalid_occurs(&item.name, item.span));
        }
        self.validate_value(item);
        self.validate_data_items(&item.children);
    }

    fn validate_value(&mut self, item: &DataItem) {
        if let Some(value) = &item.value {
            self.validate_literal_value(item, value);
        }
        for condition_name in &item.condition_names {
            for value in &condition_name.values {
                self.validate_literal_value(item, &value.first);
                if let Some(through) = &value.through {
                    self.validate_literal_value(item, through);
                }
            }
        }
    }

    fn validate_literal_value(&mut self, item: &DataItem, value: &Literal) {
        let Some(info) = item.picture.as_deref().and_then(picture_info) else {
            return;
        };
        match value {
            Literal::String(text, span) => {
                if info.data_type == DataType::Numeric {
                    self.diagnostics
                        .push(errors::value_type_mismatch(&item.name, *span));
                } else if text.chars().count() > info.size {
                    self.diagnostics
                        .push(errors::value_too_long(&item.name, *span));
                }
            }
            Literal::Numeric(text, span) => {
                if info.data_type != DataType::Numeric {
                    self.diagnostics
                        .push(errors::value_type_mismatch(&item.name, *span));
                } else if !info.edited {
                    let (integer, fraction) = text.split_once('.').unwrap_or((text, ""));
                    let integer_digits = integer.trim_start_matches('0').len();
                    if integer_digits > info.integer_digits() || fraction.len() > info.scale {
                        self.diagnostics
                            .push(errors::value_too_long(&item.name, *span));
                    }
                }
            }
            Literal::FigurativeConstant(..) => {}
            Literal::All(text, span) => {
                if text.is_empty()
                    || (info.data_type == DataType::Numeric
                        && !text.chars().all(|c| c.is_ascii_digit()))
                {
                    self.diagnostics
                        .push(errors::value_type_mismatch(&item.name, *span));
                }
            }
        }
    }

    fn validate_statement(&mut self, statement: &Statement) {
        match statement {
            Statement::Move(move_statement) => {
                let source_type = self.expression_type(&move_statement.source);
                for target in &move_statement.targets {
                    let target_type = self.expression_type(target);
                    if let (Some(source_type), Some(target_type)) = (source_type, target_type)
                        && !is_move_compatible(source_type, target_type)
                        && !matches!(
                            (source_type, target_type),
                            (DataType::Alphanumeric, DataType::Numeric)
                        )
                    {
                        self.diagnostics.push(errors::incompatible_move(
                            data_type_name(source_type),
                            data_type_name(target_type),
                            move_statement.span,
                        ));
                    }
                }
            }
            Statement::Compute(compute_statement) => {
                self.check_numeric_expression(&compute_statement.target);
                self.check_numeric_expression(&compute_statement.expression);
                self.validate_block(&compute_statement.on_size_error);
                self.validate_block(&compute_statement.not_on_size_error);
            }
            Statement::Display(display_statement) => {
                for item in &display_statement.items {
                    if let crate::parser::DisplayItem::Expression(expression) = item {
                        self.expression_type(expression);
                    }
                }
            }
            Statement::Accept(accept_statement) => {
                self.expression_type(&accept_statement.target);
            }
            Statement::Perform(perform_statement) => match perform_statement {
                PerformStatement::ProcedureName(name, span) => self.check_paragraph(name, *span),
                PerformStatement::Times {
                    times,
                    paragraph,
                    span,
                } => {
                    self.check_numeric_expression(times);
                    self.check_paragraph(paragraph, *span);
                }
                PerformStatement::Until {
                    condition,
                    paragraph,
                    span,
                } => {
                    self.validate_condition(condition);
                    self.check_paragraph(paragraph, *span);
                }
                PerformStatement::Thru {
                    first,
                    last,
                    span,
                    control,
                } => {
                    self.check_paragraph(first, *span);
                    self.check_paragraph(last, *span);
                    if let Some(control) = control {
                        match control {
                            crate::parser::PerformControl::Times(times) => {
                                self.check_numeric_expression(times);
                            }
                            crate::parser::PerformControl::Until(condition) => {
                                self.validate_condition(condition);
                            }
                            crate::parser::PerformControl::Varying(varying) => {
                                self.validate_varying(varying);
                            }
                        }
                    }
                }
                PerformStatement::Varying(varying) => {
                    self.validate_varying(varying);
                }
                PerformStatement::Inline(inline) => {
                    if let Some(times) = &inline.times {
                        self.check_numeric_expression(times);
                    }
                    if let Some(condition) = &inline.condition {
                        self.validate_condition(condition);
                    }
                    self.validate_block(&inline.body);
                }
            },
            Statement::If(if_statement) => {
                self.validate_condition(&if_statement.condition);
                for nested in &if_statement.then_statements {
                    self.validate_statement(nested);
                }
                if let Some(else_statements) = &if_statement.else_statements {
                    for nested in else_statements {
                        self.validate_statement(nested);
                    }
                }
            }
            Statement::Add(statement) => {
                for expression in statement
                    .operands
                    .iter()
                    .chain(&statement.targets)
                    .chain(&statement.giving_targets)
                {
                    self.check_numeric_expression(expression);
                }
                self.validate_block(&statement.on_size_error);
                self.validate_block(&statement.not_on_size_error);
            }
            Statement::Subtract(statement) => {
                for expression in statement
                    .operands
                    .iter()
                    .chain(&statement.from)
                    .chain(&statement.giving)
                {
                    self.check_numeric_expression(expression);
                }
                self.validate_block(&statement.on_size_error);
                self.validate_block(&statement.not_on_size_error);
            }
            Statement::Multiply(statement) => {
                self.check_numeric_expression(&statement.factor);
                for expression in statement.by.iter().chain(&statement.giving) {
                    self.check_numeric_expression(expression);
                }
                self.validate_block(&statement.on_size_error);
                self.validate_block(&statement.not_on_size_error);
            }
            Statement::Divide(statement) => {
                self.check_numeric_expression(&statement.dividend);
                self.check_numeric_expression(&statement.divisor);
                for expression in &statement.into_targets {
                    self.check_numeric_expression(expression);
                }
                for expression in &statement.giving {
                    self.check_numeric_expression(expression);
                }
                if let Some(remainder) = &statement.remainder {
                    self.check_numeric_expression(remainder);
                }
                self.validate_block(&statement.on_size_error);
                self.validate_block(&statement.not_on_size_error);
            }
            Statement::GoTo(go_to) => self.check_paragraph(&go_to.target, go_to.span),
            Statement::StopRun(_)
            | Statement::Goback(_)
            | Statement::ExitProgram(_)
            | Statement::ExitParagraph(_)
            | Statement::Continue(_)
            | Statement::Exit(_)
            | Statement::ExitPerform { .. }
            | Statement::Paragraph(_, _) => {}
            Statement::Set(statement) => {
                if statement.kind == SetKind::To
                    && matches!(
                        &statement.value,
                        Expression::FigurativeConstant(word, _) if word == "TRUE"
                    )
                {
                    for target in &statement.targets {
                        match target {
                            Expression::Identifier(name, span) => {
                                self.validate_condition_name_ref(name, &[], *span);
                            }
                            Expression::Subscript {
                                name,
                                indices,
                                span,
                            } => {
                                self.validate_condition_name_ref(name, indices, *span);
                            }
                            other => {
                                self.diagnostics.push(errors::not_a_condition_name(
                                    &format_expression_name(other),
                                    expression_span(other),
                                ));
                            }
                        }
                    }
                } else {
                    for target in &statement.targets {
                        self.check_numeric_expression(target);
                    }
                    self.check_numeric_expression(&statement.value);
                }
            }
            Statement::Search(statement) => {
                self.validate_search_table(&statement.table);
                if let Some(varying) = &statement.varying {
                    self.expression_type(varying);
                }
                if let Some(at_end) = &statement.at_end {
                    self.validate_block(at_end);
                }
                for when in &statement.whens {
                    self.validate_condition(&when.condition);
                    self.validate_block(&when.statements);
                }
            }
            Statement::Inspect(statement) => {
                self.check_operand_type(&statement.target, "text");
                for tally in &statement.tallying {
                    self.check_numeric_expression(&tally.counter);
                    if let Some(pattern) = &tally.pattern {
                        self.check_operand_type(pattern, "text");
                    }
                    self.validate_region(&tally.region);
                }
                for replace in &statement.replacing {
                    if let Some(pattern) = &replace.pattern {
                        self.check_operand_type(pattern, "text");
                    }
                    self.check_operand_type(&replace.by, "text");
                    self.validate_region(&replace.region);
                }
                if let Some(convert) = &statement.converting {
                    self.check_operand_type(&convert.from, "text");
                    self.check_operand_type(&convert.to, "text");
                    self.validate_region(&convert.region);
                }
            }
            Statement::Evaluate(statement) => {
                let subject_type = self.expression_type(&statement.subject);
                let also_types: Vec<_> = statement
                    .also_subjects
                    .iter()
                    .map(|subject| self.expression_type(subject))
                    .collect();
                for when in &statement.whens {
                    for choice in &when.choices {
                        self.validate_evaluate_choice(subject_type, choice);
                    }
                    for row in &when.also_choices {
                        for (choice, also_type) in row.iter().zip(&also_types) {
                            self.validate_evaluate_choice(*also_type, choice);
                        }
                    }
                    self.validate_block(&when.statements);
                }
            }
            Statement::Open(statement) => {
                for group in &statement.groups {
                    for file in &group.files {
                        self.check_file(file);
                    }
                }
            }
            Statement::Close(statement) => {
                for file in &statement.files {
                    self.check_file(file);
                }
            }
            Statement::Read(statement) => {
                self.check_file(&statement.file);
                if let Some(key) = &statement.key {
                    self.validate_read_key(&statement.file.0, key);
                }
                if let Some(into) = &statement.into {
                    let target_type = self.expression_type(into);
                    if let Some(target_type) = target_type {
                        for record_type in self.file_record_types(&statement.file.0) {
                            if !is_move_compatible(record_type, target_type) {
                                self.diagnostics.push(errors::incompatible_move(
                                    data_type_name(record_type),
                                    data_type_name(target_type),
                                    statement.span,
                                ));
                                break;
                            }
                        }
                    }
                }
                self.validate_handlers(&statement.handlers);
            }
            Statement::Write(statement) => {
                let record_type = self.expression_type(&statement.record);
                if let Expression::Identifier(name, span) = &statement.record {
                    let is_record = self.item_info(name).is_some_and(|info| info.file.is_some())
                        && self.unique_data_item(name).is_some_and(|symbol| {
                            symbol.kind == SymbolKind::DataItem && symbol.level == 1
                        });
                    if !is_record && self.item_info(name).is_some() {
                        self.diagnostics.push(errors::not_a_record(name, *span));
                    }
                }
                if let Some(from) = &statement.from {
                    let from_type = self.expression_type(from);
                    if let (Some(from_type), Some(record_type)) = (from_type, record_type)
                        && !is_move_compatible(from_type, record_type)
                    {
                        self.diagnostics.push(errors::incompatible_move(
                            data_type_name(from_type),
                            data_type_name(record_type),
                            statement.span,
                        ));
                    }
                }
                if let Some(lines) = statement
                    .advancing
                    .as_ref()
                    .and_then(|advancing| advancing.lines.as_ref())
                {
                    self.check_numeric_expression(lines);
                }
                self.validate_handlers(&statement.handlers);
            }
            Statement::Initialize(statement) => {
                for target in &statement.targets {
                    self.expression_type(target);
                }
                for rep in &statement.replacing {
                    match rep.category {
                        InitializeCategory::Numeric | InitializeCategory::NumericEdited => {
                            self.check_numeric_expression(&rep.value);
                        }
                        InitializeCategory::Alphabetic
                        | InitializeCategory::Alphanumeric
                        | InitializeCategory::AlphanumericEdited => {
                            self.expression_type(&rep.value);
                        }
                    }
                }
            }
            Statement::Call(statement) => {
                self.check_operand_type(&statement.program, "text");
                for argument in &statement.using {
                    self.expression_type(&argument.expression);
                }
                if let Some(returning) = &statement.returning {
                    self.expression_type(returning);
                }
            }
            Statement::String(statement) => {
                for source in &statement.sources {
                    for operand in &source.operands {
                        self.check_operand_type(operand, "text");
                    }
                    if let Some(delimiter) = &source.delimiter {
                        self.check_operand_type(delimiter, "text");
                    }
                }
                self.check_operand_type(&statement.target, "text");
                if let Some(pointer) = &statement.pointer {
                    self.check_numeric_expression(pointer);
                }
                self.validate_block(&statement.on_overflow);
                self.validate_block(&statement.not_on_overflow);
            }
            Statement::Unstring(statement) => {
                self.check_operand_type(&statement.source, "text");
                for delimiter in &statement.delimiters {
                    self.check_operand_type(&delimiter.expression, "text");
                }
                for target in &statement.targets {
                    // Numeric DISPLAY receiving fields are valid.
                    self.expression_type(&target.expression);
                    if let Some(delimiter) = &target.delimiter_into {
                        self.check_operand_type(delimiter, "text");
                    }
                    if let Some(count) = &target.count_into {
                        self.check_numeric_expression(count);
                    }
                }
                if let Some(pointer) = &statement.pointer {
                    self.check_numeric_expression(pointer);
                }
                if let Some(tallying) = &statement.tallying {
                    self.check_numeric_expression(tallying);
                }
                self.validate_block(&statement.on_overflow);
                self.validate_block(&statement.not_on_overflow);
            }
            Statement::Start(statement) => {
                self.check_file(&statement.file);
                if let Some((_, key)) = &statement.key {
                    self.expression_type(key);
                }
                self.validate_handlers(&statement.handlers);
            }
        }
    }

    fn check_paragraph(&mut self, name: &str, span: Span) {
        let name = name.to_ascii_uppercase();
        if !self.paragraphs.contains(&name) && !self.sections.contains(&name) {
            self.diagnostics
                .push(errors::undefined_paragraph(&name, span));
        }
    }

    fn expression_type(&mut self, expression: &Expression) -> Option<DataType> {
        match expression {
            Expression::Identifier(name, span) => self
                .resolve_data_item(name, *span)
                .map(|symbol| symbol.data_type),
            Expression::Subscript {
                name,
                indices,
                span,
            } => {
                for (dimension, index) in indices.iter().enumerate() {
                    self.check_numeric_expression(index);
                    if is_numeric_literal_expression(index)
                        && numeric_literal_value(index).is_none()
                    {
                        self.diagnostics
                            .push(errors::invalid_subscript_value(expression_span(index)));
                    }
                    if let (Some(info), Some(value)) =
                        (self.item_info(name), numeric_literal_value(index))
                        && let Some(bound) = info.table_bounds.get(dimension)
                        && (value < 1 || value > *bound as i128)
                    {
                        self.diagnostics.push(errors::subscript_out_of_bounds(
                            name,
                            &value.to_string(),
                            *bound,
                            *span,
                        ));
                    }
                }
                let symbol = self.resolve_data_item(name, *span)?;
                if symbol.kind != SymbolKind::DataItem {
                    self.diagnostics
                        .push(errors::subscript_on_non_table(name, *span));
                    return None;
                }
                if let Some(depth) = self.item_info(name).map(|info| info.table_depth) {
                    if depth == 0 {
                        self.diagnostics
                            .push(errors::subscript_on_non_table(name, *span));
                    } else if depth != indices.len() {
                        self.diagnostics.push(errors::subscript_count(
                            name,
                            depth,
                            indices.len(),
                            *span,
                        ));
                    }
                }
                Some(symbol.data_type)
            }
            Expression::RefMod {
                name,
                base,
                start,
                length,
                span,
            } => {
                self.expression_type(base);
                self.check_numeric_expression(start);
                if let Some(length) = length {
                    self.check_numeric_expression(length);
                }
                match self.resolve_data_item(name, *span) {
                    Some(symbol) if symbol.kind == SymbolKind::DataItem => {
                        Some(DataType::Alphanumeric)
                    }
                    Some(_) => {
                        self.diagnostics
                            .push(errors::undefined_identifier(name, *span));
                        None
                    }
                    None => None,
                }
            }
            Expression::FigurativeConstant(_, _) => None,
            Expression::NumericLiteral(_, _) => Some(DataType::Numeric),
            Expression::StringLiteral(_, _) => Some(DataType::Alphanumeric),
            Expression::FunctionCall {
                name, arguments, ..
            } => {
                let argument_types = arguments
                    .iter()
                    .map(|argument| self.expression_type(argument))
                    .collect::<Vec<_>>();
                if name.eq_ignore_ascii_case("LENGTH")
                    || name.eq_ignore_ascii_case("ORD")
                    || name.eq_ignore_ascii_case("MOD")
                    || name.eq_ignore_ascii_case("INTEGER-OF-DATE")
                {
                    Some(DataType::Numeric)
                } else if name.eq_ignore_ascii_case("UPPER-CASE") {
                    argument_types
                        .first()
                        .copied()
                        .flatten()
                        .or(Some(DataType::Alphanumeric))
                } else {
                    Some(DataType::Alphanumeric)
                }
            }
            Expression::UnaryOp { operand, span, .. } => {
                self.check_numeric_expression_at(operand, *span);
                Some(DataType::Numeric)
            }
            Expression::BinaryOp {
                left,
                op,
                right,
                span,
            } => {
                let left_type = self.expression_type(left);
                let right_type = self.expression_type(right);
                if is_arithmetic_operator(*op) {
                    for data_type in [left_type, right_type].into_iter().flatten() {
                        if !can_operate_arithmetic(data_type) {
                            self.diagnostics
                                .push(errors::numeric_operand_required(*span));
                        }
                    }
                    Some(DataType::Numeric)
                } else {
                    left_type.or(right_type)
                }
            }
        }
    }

    fn check_numeric_expression(&mut self, expression: &Expression) {
        self.check_numeric_expression_at(expression, expression_span(expression));
    }

    fn check_numeric_expression_at(&mut self, expression: &Expression, span: Span) {
        if let Some(data_type) = self.expression_type(expression)
            && !can_operate_arithmetic(data_type)
        {
            self.diagnostics
                .push(errors::numeric_operand_required(span));
        }
    }

    fn check_operand_type(&mut self, expression: &Expression, expected: &str) {
        if let Some(actual) = self.expression_type(expression)
            && ((expected == "text" && actual == DataType::Numeric)
                || (expected == "numeric" && actual != DataType::Numeric))
        {
            self.diagnostics.push(errors::invalid_operand_type(
                expected,
                actual,
                expression_span(expression),
            ));
        }
    }

    fn validate_read_key(&mut self, file_name: &str, key: &Expression) {
        let controls = self
            .program
            .environment_division
            .as_ref()
            .and_then(|environment| environment.input_output_section.as_ref())
            .map(|section| {
                section
                    .file_controls
                    .iter()
                    .filter(|control| control.file_name.eq_ignore_ascii_case(file_name))
                    .collect::<Vec<_>>()
            })
            .unwrap_or_default();
        let keys = controls
            .iter()
            .flat_map(|control| {
                control
                    .record_key
                    .iter()
                    .chain(
                        control
                            .alternate_keys
                            .iter()
                            .map(|alternate| &alternate.expression),
                    )
                    .chain(&control.relative_key)
            })
            .collect::<Vec<_>>();
        let requested = expression_name(key);
        let is_declared = requested.is_some_and(|requested| {
            keys.iter().any(|declared| {
                expression_name(declared)
                    .is_some_and(|declared| declared.eq_ignore_ascii_case(requested))
            })
        });
        if !is_declared {
            self.diagnostics.push(errors::invalid_file_key(
                &format_expression_name(key),
                file_name,
                expression_span(key),
            ));
        }
        self.expression_type(key);
    }

    fn validate_search_table(&mut self, table: &Expression) {
        let (name, span, indices) = match table {
            Expression::Identifier(name, span) => (name, *span, &[][..]),
            Expression::Subscript {
                name,
                indices,
                span,
            } => (name, *span, indices.as_slice()),
            _ => {
                self.expression_type(table);
                return;
            }
        };
        if indices.is_empty() {
            self.expression_type(table);
        } else {
            for (dimension, index) in indices.iter().enumerate() {
                self.check_numeric_expression(index);
                if is_numeric_literal_expression(index) && numeric_literal_value(index).is_none() {
                    self.diagnostics
                        .push(errors::invalid_subscript_value(expression_span(index)));
                }
                if let (Some(info), Some(value)) =
                    (self.item_info(name), numeric_literal_value(index))
                    && let Some(bound) = info.table_bounds.get(dimension)
                    && (value < 1 || value > *bound as i128)
                {
                    self.diagnostics.push(errors::subscript_out_of_bounds(
                        name,
                        &value.to_string(),
                        *bound,
                        span,
                    ));
                }
            }
            if let Some(symbol) = self.resolve_data_item(name, span)
                && symbol.kind != SymbolKind::DataItem
            {
                self.diagnostics
                    .push(errors::subscript_on_non_table(name, span));
            }
        }
        if let Some(depth) = self.item_info(name).map(|info| info.table_depth) {
            if depth == 0 {
                self.diagnostics
                    .push(errors::search_requires_table(name, span));
            } else if (indices.is_empty() && depth > 1)
                || (!indices.is_empty() && indices.len() + 1 != depth)
            {
                self.diagnostics.push(errors::subscript_count(
                    name,
                    depth.saturating_sub(1),
                    indices.len(),
                    span,
                ));
            }
        }
    }

    fn file_record_types(&self, file_name: &str) -> Vec<DataType> {
        let Some(file_section) = self
            .program
            .data_division
            .as_ref()
            .and_then(|division| division.file_section.as_ref())
        else {
            return Vec::new();
        };
        file_section
            .file_descriptions
            .iter()
            .filter(|file| file.file_name.eq_ignore_ascii_case(file_name))
            .flat_map(|file| &file.records)
            .map(|record| {
                record
                    .picture
                    .as_deref()
                    .map(parse_picture)
                    .unwrap_or(DataType::Alphanumeric)
            })
            .collect()
    }

    fn check_comparable(
        &mut self,
        left_type: Option<DataType>,
        right: &Expression,
        right_type: Option<DataType>,
    ) {
        if let (Some(left_type), Some(right_type)) = (left_type, right_type)
            && left_type != right_type
            && !(is_move_compatible(left_type, right_type)
                && is_move_compatible(right_type, left_type))
        {
            self.diagnostics.push(errors::type_mismatch(
                expression_span(right),
                left_type,
                right_type,
            ));
        }
    }

    fn validate_evaluate_choice(
        &mut self,
        subject_type: Option<DataType>,
        choice: &EvaluateChoice,
    ) {
        match choice {
            EvaluateChoice::Value(expression) => {
                let choice_type = self.expression_type(expression);
                self.check_comparable(subject_type, expression, choice_type);
            }
            EvaluateChoice::Range(first, last) => {
                for bound in [first, last] {
                    let bound_type = self.expression_type(bound);
                    self.check_comparable(subject_type, bound, bound_type);
                }
            }
            EvaluateChoice::Condition(condition) => self.validate_condition(condition),
            EvaluateChoice::Any => {}
        }
    }

    fn validate_condition(&mut self, condition: &Condition) {
        match condition {
            Condition::ConditionName {
                name,
                indices,
                span,
            } => {
                self.validate_condition_name_ref(name, indices, *span);
            }
            Condition::Class { operand, .. } => {
                self.expression_type(operand);
            }
            Condition::Relation { left, right, .. } => {
                let left_type = self.expression_type(left);
                let right_type = self.expression_type(right);
                self.check_comparable(left_type, right, right_type);
            }
            Condition::And { left, right, .. } | Condition::Or { left, right, .. } => {
                self.validate_condition(left);
                self.validate_condition(right);
            }
            Condition::Not { condition, .. } => self.validate_condition(condition),
        }
    }

    fn validate_condition_name_ref(&mut self, name: &str, indices: &[Expression], span: Span) {
        let (base_name, qualifiers) = split_qualified_name(name);
        let candidates = self.symbol_table.lookup_all(base_name, Scope::Global);
        let is_other_symbol = candidates
            .iter()
            .any(|symbol| symbol.kind != SymbolKind::ConditionName);
        let matches: Vec<_> = candidates
            .iter()
            .filter(|symbol| {
                symbol.kind == SymbolKind::ConditionName
                    && qualifiers_match(&symbol.qualifiers, &qualifiers)
            })
            .cloned()
            .collect();
        let symbol = match matches.as_slice() {
            [symbol] => symbol,
            [] if is_other_symbol => {
                self.diagnostics
                    .push(errors::not_a_condition_name(name, span));
                return;
            }
            [] => {
                self.diagnostics
                    .push(errors::undefined_identifier(name, span));
                return;
            }
            _ => {
                self.diagnostics
                    .push(errors::ambiguous_identifier(name, span));
                return;
            }
        };
        let parent = symbol.qualifiers.join(" OF ");
        if indices.is_empty() {
            let depth = self.item_info(&parent).map_or(0, |info| info.table_depth);
            if depth != 0 {
                self.diagnostics
                    .push(errors::subscript_count(name, depth, 0, span));
            }
        } else {
            self.expression_type(&Expression::Subscript {
                name: parent,
                indices: indices.to_vec(),
                span,
            });
        }
    }
}

fn data_type_name(data_type: DataType) -> &'static str {
    match data_type {
        DataType::Numeric => "numeric",
        DataType::Alphabetic => "alphabetic",
        DataType::Alphanumeric => "alphanumeric",
    }
}

fn split_qualified_name(name: &str) -> (&str, Vec<String>) {
    let mut parts = name.split_whitespace();
    let base_name = parts.next().unwrap_or(name);
    let mut qualifiers = Vec::new();
    while let Some(connector) = parts.next() {
        let Some(qualifier) = parts.next() else {
            break;
        };
        if connector.eq_ignore_ascii_case("OF") || connector.eq_ignore_ascii_case("IN") {
            qualifiers.push(qualifier.to_ascii_uppercase());
        } else {
            break;
        }
    }
    (base_name, qualifiers)
}

fn qualifiers_match(declared: &[String], requested: &[String]) -> bool {
    declared.len() >= requested.len()
        && declared
            .iter()
            .zip(requested)
            .all(|(declared, requested)| declared.eq_ignore_ascii_case(requested))
}

fn is_arithmetic_operator(operator: BinaryOperator) -> bool {
    matches!(
        operator,
        BinaryOperator::Add
            | BinaryOperator::Subtract
            | BinaryOperator::Multiply
            | BinaryOperator::Divide
            | BinaryOperator::Power
    )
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

fn expression_name(expression: &Expression) -> Option<&str> {
    match expression {
        Expression::Identifier(name, _) => Some(name),
        _ => None,
    }
}

fn format_expression_name(expression: &Expression) -> String {
    expression_name(expression)
        .unwrap_or("<expression>")
        .to_string()
}

fn numeric_literal_value(expression: &Expression) -> Option<i128> {
    match expression {
        Expression::NumericLiteral(value, _) => value.parse().ok(),
        Expression::FigurativeConstant(value, _)
            if matches!(value.as_str(), "ZERO" | "ZEROS" | "ZEROES") =>
        {
            Some(0)
        }
        Expression::UnaryOp {
            op: crate::parser::UnaryOperator::Plus,
            operand,
            ..
        } => numeric_literal_value(operand),
        Expression::UnaryOp {
            op: crate::parser::UnaryOperator::Minus,
            operand,
            ..
        } => numeric_literal_value(operand)?.checked_neg(),
        _ => None,
    }
}

fn is_numeric_literal_expression(expression: &Expression) -> bool {
    match expression {
        Expression::NumericLiteral(_, _) | Expression::FigurativeConstant(_, _) => true,
        Expression::UnaryOp { operand, .. } => is_numeric_literal_expression(operand),
        _ => false,
    }
}
