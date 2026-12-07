//! Plain-text AST dump used by the CLI and the golden tests.
//! Every node is printed, including empty divisions and sections.

use super::ast::*;

pub fn format_program(program: &Program) -> String {
    let mut output = String::new();
    output.push_str("Program\n");
    output.push_str("  IdentificationDivision\n");
    output.push_str(&format!(
        "    program_id: {}\n",
        program.identification_division.program_id
    ));

    if let Some(author) = &program.identification_division.author {
        output.push_str(&format!("    author: {}\n", author));
    }
    if let Some(installation) = &program.identification_division.installation {
        output.push_str(&format!("    installation: {}\n", installation));
    }
    if let Some(date_written) = &program.identification_division.date_written {
        output.push_str(&format!("    date_written: {}\n", date_written));
    }
    if let Some(date_compiled) = &program.identification_division.date_compiled {
        output.push_str(&format!("    date_compiled: {}\n", date_compiled));
    }
    if let Some(security) = &program.identification_division.security {
        output.push_str(&format!("    security: {}\n", security));
    }
    if let Some(remarks) = &program.identification_division.remarks {
        output.push_str(&format!("    remarks: {}\n", remarks));
    }

    if let Some(env_div) = &program.environment_division {
        output.push_str("  EnvironmentDivision\n");
        if let Some(configuration) = &env_div.configuration_section {
            output.push_str("    ConfigurationSection\n");
            for (label, computer) in [
                ("SOURCE-COMPUTER", &configuration.source_computer),
                ("OBJECT-COMPUTER", &configuration.object_computer),
            ] {
                if let Some(computer) = computer {
                    output.push_str(&format!(
                        "      {label}: {}{}\n",
                        computer.name,
                        if computer.clauses.is_empty() {
                            String::new()
                        } else {
                            format!(" {}", computer.clauses.join(" "))
                        }
                    ));
                }
            }
            if let Some(special_names) = &configuration.special_names {
                output.push_str(&format!(
                    "      SPECIAL-NAMES{}\n",
                    if special_names.clauses.is_empty() {
                        String::new()
                    } else {
                        format!(": {}", special_names.clauses.join(" "))
                    }
                ));
            }
        }
        if let Some(section) = &env_div.input_output_section {
            output.push_str("    InputOutputSection\n");
            for control in &section.file_controls {
                format_file_control(&mut output, control);
            }
        }
    }

    if let Some(data_div) = &program.data_division {
        output.push_str("  DataDivision\n");
        if let Some(file_sec) = &data_div.file_section {
            output.push_str("    FileSection\n");
            for file_desc in &file_sec.file_descriptions {
                output.push_str(&format!("      FileDescription: {}\n", file_desc.file_name));
                for clause in &file_desc.clauses {
                    match clause {
                        FileClause::BlockContains(size, _) => {
                            output.push_str(&format!("        BLOCK CONTAINS: {size}\n"));
                        }
                        FileClause::RecordContains(size, _) => {
                            output.push_str(&format!("        RECORD CONTAINS: {size}\n"));
                        }
                    }
                }
                format_data_items(&mut output, &file_desc.records, 8);
            }
        }
        if let Some(work_sec) = &data_div.working_storage_section {
            output.push_str("    WorkingStorageSection\n");
            format_data_items(&mut output, &work_sec.data_items, 6);
        }
        if let Some(linkage_sec) = &data_div.linkage_section {
            output.push_str("    LinkageSection\n");
            format_data_items(&mut output, &linkage_sec.data_items, 6);
        }
    }

    if let Some(proc_div) = &program.procedure_division {
        output.push_str("  ProcedureDivision\n");
        if !proc_div.using.is_empty() {
            output.push_str(&format!("    Using: {}\n", proc_div.using.join(", ")));
        }
        for (i, stmt) in proc_div.statements.iter().enumerate() {
            format_statement(&mut output, stmt, 4, i);
        }
        for section in &proc_div.sections {
            output.push_str(&format!("    ProcedureSection: {}\n", section.name));
            for (i, stmt) in section.statements.iter().enumerate() {
                format_statement(&mut output, stmt, 6, i);
            }
            for para in &section.paragraphs {
                format_paragraph(&mut output, para, 6, 8);
            }
        }
        for para in &proc_div.paragraphs {
            if !proc_div.sections.iter().any(|section| {
                section
                    .paragraphs
                    .iter()
                    .any(|member| member.span == para.span)
            }) {
                format_paragraph(&mut output, para, 4, 6);
            }
        }
    }

    output
}

fn format_file_control(output: &mut String, control: &FileControl) {
    output.push_str(&format!("      FileControl: {}\n", control.file_name));
    if let Some(assign_to) = &control.assign_to {
        output.push_str(&format!(
            "        assign: {}\n",
            format_expression(assign_to)
        ));
    }
    if let Some(organization) = &control.organization {
        output.push_str(&format!("        organization: {organization}\n"));
    }
    if let Some(access_mode) = &control.access_mode {
        output.push_str(&format!("        access mode: {access_mode}\n"));
    }
    if let Some(key) = &control.record_key {
        output.push_str(&format!("        record key: {}\n", format_expression(key)));
    }
    if let Some(key) = &control.relative_key {
        output.push_str(&format!(
            "        relative key: {}\n",
            format_expression(key)
        ));
    }
    for key in &control.alternate_keys {
        output.push_str(&format!(
            "        alternate key: {}{}\n",
            format_expression(&key.expression),
            if key.duplicates {
                " WITH DUPLICATES"
            } else {
                ""
            }
        ));
    }
    if let Some(status) = &control.file_status {
        output.push_str(&format!(
            "        file status: {}\n",
            format_expression(status)
        ));
    }
}

pub(crate) fn format_data_items(output: &mut String, items: &[DataItem], indent: usize) {
    for item in items {
        let ind = " ".repeat(indent);
        output.push_str(&format!(
            "{}DataItem (level {}): {}\n",
            ind, item.level, item.name
        ));
        if let Some(pic) = &item.picture {
            output.push_str(&format!("{}  PIC: {}\n", ind, pic));
        }
        if let Some(usage) = &item.usage {
            output.push_str(&format!("{}  USAGE: {}\n", ind, usage));
        }
        if let Some(value) = &item.value {
            let value = format_literal(value);
            output.push_str(&format!("{}  VALUE: {}\n", ind, value));
        }
        if let Some(occurs) = &item.occurs {
            output.push_str(&format!("{}  OCCURS: {}\n", ind, occurs));
        }
        for key in &item.occurs_keys {
            let dir = if key.ascending {
                "ASCENDING"
            } else {
                "DESCENDING"
            };
            output.push_str(&format!("{}  {dir} KEY: {}\n", ind, key.keys.join(", ")));
        }
        if let Some(redefines) = &item.redefines {
            output.push_str(&format!("{}  REDEFINES: {}\n", ind, redefines));
        }
        if !item.indexed_by.is_empty() {
            output.push_str(&format!(
                "{}  INDEXED BY: {}\n",
                ind,
                item.indexed_by.join(", ")
            ));
        }
        for condition in &item.condition_names {
            let values = condition
                .values
                .iter()
                .map(|value| {
                    let first = format_literal(&value.first);
                    value.through.as_ref().map_or(first.clone(), |last| {
                        format!("{first} THRU {}", format_literal(last))
                    })
                })
                .collect::<Vec<_>>()
                .join(", ");
            output.push_str(&format!(
                "{}  CONDITION-NAME: {} VALUE {}\n",
                ind, condition.name, values
            ));
        }
        if !item.children.is_empty() {
            format_data_items(output, &item.children, indent + 2);
        }
    }
}

fn format_literal(literal: &Literal) -> String {
    match literal {
        Literal::Numeric(value, _) => value.clone(),
        Literal::String(value, _) => format!("\"{value}\""),
        Literal::FigurativeConstant(value, _) => value.clone(),
        Literal::All(value, _) => format!("ALL \"{value}\""),
    }
}

fn format_paragraph(
    output: &mut String,
    para: &Paragraph,
    paragraph_indent: usize,
    statement_indent: usize,
) {
    output.push_str(&format!(
        "{}Paragraph: {}\n",
        " ".repeat(paragraph_indent),
        para.name
    ));
    for (i, stmt) in para.statements.iter().enumerate() {
        format_statement(output, stmt, statement_indent, i);
    }
}

pub(crate) fn format_statement(output: &mut String, stmt: &Statement, indent: usize, index: usize) {
    let ind = " ".repeat(indent);

    match stmt {
        Statement::Display(display_stmt) => {
            output.push_str(&format!("{}[{}] DISPLAY\n", ind, index));
            for item in &display_stmt.items {
                match item {
                    DisplayItem::String(s, _) => {
                        output.push_str(&format!("{}      \"{}\"\n", ind, s));
                    }
                    DisplayItem::Expression(expr) => {
                        output.push_str(&format!("{}      {}\n", ind, format_expression(expr)));
                    }
                }
            }
            if display_stmt.no_advancing {
                output.push_str(&format!("{}      WITH NO ADVANCING\n", ind));
            }
        }
        Statement::Move(move_stmt) => {
            output.push_str(&format!("{}[{}] MOVE\n", ind, index));
            if move_stmt.corresponding {
                output.push_str(&format!("{}      corresponding: true\n", ind));
            }
            output.push_str(&format!(
                "{}      from: {}\n",
                ind,
                format_expression(&move_stmt.source)
            ));
            output.push_str(&format!("{}      to: ", ind));
            for (i, target) in move_stmt.targets.iter().enumerate() {
                if i > 0 {
                    output.push_str(", ");
                }
                output.push_str(&format_expression(target));
            }
            output.push('\n');
        }
        Statement::Compute(compute_stmt) => {
            output.push_str(&format!("{}[{}] COMPUTE\n", ind, index));
            output.push_str(&format!(
                "{}      target: {}\n",
                ind,
                format_expression(&compute_stmt.target)
            ));
            if compute_stmt.rounded {
                output.push_str(&format!("{}      rounded: true\n", ind));
            }
            output.push_str(&format!(
                "{}      expression: {}\n",
                ind,
                format_expression(&compute_stmt.expression)
            ));
            format_size_error_handlers(
                output,
                &compute_stmt.on_size_error,
                &compute_stmt.not_on_size_error,
                indent,
            );
        }
        Statement::Accept(accept_stmt) => {
            output.push_str(&format!("{}[{}] ACCEPT\n", ind, index));
            output.push_str(&format!(
                "{}      {}\n",
                ind,
                format_expression(&accept_stmt.target)
            ));
            if let Some(from) = &accept_stmt.from {
                let source = match from {
                    AcceptFrom::Date => "DATE",
                    AcceptFrom::DateYyyyMmDd => "DATE YYYYMMDD",
                    AcceptFrom::Day => "DAY",
                    AcceptFrom::DayYyyyDdd => "DAY YYYYDDD",
                    AcceptFrom::DayOfWeek => "DAY-OF-WEEK",
                    AcceptFrom::Time => "TIME",
                };
                output.push_str(&format!("{}      from: {source}\n", ind));
            }
        }
        Statement::Perform(perform_stmt) => {
            output.push_str(&format!("{}[{}] PERFORM\n", ind, index));
            match perform_stmt {
                PerformStatement::ProcedureName(name, _) => {
                    output.push_str(&format!("{}      {}\n", ind, name));
                }
                PerformStatement::Times {
                    times, paragraph, ..
                } => {
                    output.push_str(&format!(
                        "{}      {} times {}\n",
                        ind,
                        format_expression(times),
                        paragraph
                    ));
                }
                PerformStatement::Until {
                    paragraph,
                    condition,
                    ..
                } => {
                    output.push_str(&format!(
                        "{}      {} until {}\n",
                        ind,
                        paragraph,
                        format_condition(condition)
                    ));
                }
                PerformStatement::Thru { first, last, .. } => {
                    output.push_str(&format!("{}      {} thru {}\n", ind, first, last));
                    if let PerformStatement::Thru {
                        control: Some(control),
                        ..
                    } = perform_stmt
                    {
                        match control {
                            PerformControl::Times(times) => output.push_str(&format!(
                                "{}      times: {}\n",
                                ind,
                                format_expression(times)
                            )),
                            PerformControl::Until(condition) => output.push_str(&format!(
                                "{}      until: {}\n",
                                ind,
                                format_condition(condition)
                            )),
                            PerformControl::Varying(varying) => {
                                format_varying(output, varying, &ind)
                            }
                        }
                    }
                }
                PerformStatement::Varying(varying) => {
                    match &varying.paragraph {
                        Some(paragraph) => {
                            output.push_str(&format!("{}      paragraph: {}\n", ind, paragraph))
                        }
                        None => output.push_str(&format!("{}      inline\n", ind)),
                    }
                    output.push_str(&format!(
                        "{}      varying: {} from {} by {}\n",
                        ind,
                        format_expression(&varying.variable),
                        format_expression(&varying.from),
                        format_expression(&varying.by)
                    ));
                    for after in &varying.after {
                        output.push_str(&format!(
                            "{}      after varying: {} from {} by {} until {}\n",
                            ind,
                            format_expression(&after.variable),
                            format_expression(&after.from),
                            format_expression(&after.by),
                            format_condition(&after.condition)
                        ));
                    }
                    output.push_str(&format!(
                        "{}      until: {}\n",
                        ind,
                        format_condition(&varying.condition)
                    ));
                    if varying.paragraph.is_none() {
                        format_block(output, "body", &varying.body, indent);
                    }
                }
                PerformStatement::Inline(inline) => {
                    output.push_str(&format!("{}      inline\n", ind));
                    if let Some(times) = &inline.times {
                        output.push_str(&format!(
                            "{}      times: {}\n",
                            ind,
                            format_expression(times)
                        ));
                    }
                    if let Some(condition) = &inline.condition {
                        output.push_str(&format!(
                            "{}      until: {}\n",
                            ind,
                            format_condition(condition)
                        ));
                    }
                    format_block(output, "body", &inline.body, indent);
                }
            }
        }
        Statement::If(if_stmt) => {
            output.push_str(&format!("{}[{}] IF\n", ind, index));
            output.push_str(&format!(
                "{}      condition: {}\n",
                ind,
                format_condition(&if_stmt.condition)
            ));
            output.push_str(&format!("{}      then:\n", ind));
            for (nested_index, nested) in if_stmt.then_statements.iter().enumerate() {
                format_statement(output, nested, indent + 8, nested_index);
            }
            if let Some(else_stmts) = &if_stmt.else_statements {
                output.push_str(&format!("{}      else:\n", ind));
                for (nested_index, nested) in else_stmts.iter().enumerate() {
                    format_statement(output, nested, indent + 8, nested_index);
                }
            }
        }
        Statement::Add(add) => {
            output.push_str(&format!("{}[{}] ADD\n", ind, index));
            output.push_str(&format!(
                "{}      operands: {}\n",
                ind,
                format_expression_list(&add.operands)
            ));
            output.push_str(&format!(
                "{}      {}: {}\n",
                ind,
                if add.giving { "giving" } else { "to" },
                format_expression_list(&add.targets)
            ));
            if !add.giving_targets.is_empty() {
                output.push_str(&format!(
                    "{}      giving: {}\n",
                    ind,
                    format_expression_list(&add.giving_targets)
                ));
            }
            format_size_error_handlers(output, &add.on_size_error, &add.not_on_size_error, indent);
        }
        Statement::Subtract(subtract) => {
            output.push_str(&format!("{}[{}] SUBTRACT\n", ind, index));
            output.push_str(&format!(
                "{}      operands: {}\n",
                ind,
                format_expression_list(&subtract.operands)
            ));
            output.push_str(&format!(
                "{}      from: {}\n",
                ind,
                format_expression_list(&subtract.from)
            ));
            if !subtract.giving.is_empty() {
                output.push_str(&format!(
                    "{}      giving: {}\n",
                    ind,
                    format_expression_list(&subtract.giving)
                ));
            }
            format_size_error_handlers(
                output,
                &subtract.on_size_error,
                &subtract.not_on_size_error,
                indent,
            );
        }
        Statement::Multiply(multiply) => {
            output.push_str(&format!("{}[{}] MULTIPLY\n", ind, index));
            output.push_str(&format!(
                "{}      factor: {}\n",
                ind,
                format_expression(&multiply.factor)
            ));
            output.push_str(&format!(
                "{}      by: {}\n",
                ind,
                format_expression_list(&multiply.by)
            ));
            if !multiply.giving.is_empty() {
                output.push_str(&format!(
                    "{}      giving: {}\n",
                    ind,
                    format_expression_list(&multiply.giving)
                ));
            }
            format_size_error_handlers(
                output,
                &multiply.on_size_error,
                &multiply.not_on_size_error,
                indent,
            );
        }
        Statement::Divide(divide) => {
            output.push_str(&format!("{}[{}] DIVIDE\n", ind, index));
            output.push_str(&format!(
                "{}      dividend: {}\n",
                ind,
                format_expression(&divide.dividend)
            ));
            output.push_str(&format!(
                "{}      divisor: {}\n",
                ind,
                format_expression(&divide.divisor)
            ));
            if !divide.into_targets.is_empty() {
                output.push_str(&format!(
                    "{}      into: {}\n",
                    ind,
                    format_expression_list(&divide.into_targets)
                ));
            }
            if !divide.giving.is_empty() {
                output.push_str(&format!(
                    "{}      giving: {}\n",
                    ind,
                    format_expression_list(&divide.giving)
                ));
            }
            if let Some(remainder) = &divide.remainder {
                output.push_str(&format!(
                    "{}      remainder: {}\n",
                    ind,
                    format_expression(remainder)
                ));
            }
            format_size_error_handlers(
                output,
                &divide.on_size_error,
                &divide.not_on_size_error,
                indent,
            );
        }
        Statement::StopRun(_) => {
            output.push_str(&format!("{}[{}] STOP RUN\n", ind, index));
        }
        Statement::Goback(_) => {
            output.push_str(&format!("{}[{}] GOBACK\n", ind, index));
        }
        Statement::ExitProgram(_) => {
            output.push_str(&format!("{}[{}] EXIT PROGRAM\n", ind, index));
        }
        Statement::Continue(_) => {
            output.push_str(&format!("{}[{}] CONTINUE\n", ind, index));
        }
        Statement::Exit(_) => {
            output.push_str(&format!("{}[{}] EXIT\n", ind, index));
        }
        Statement::ExitParagraph(_) => {
            output.push_str(&format!("{}[{}] EXIT PARAGRAPH\n", ind, index));
        }
        Statement::ExitPerform { cycle, .. } => {
            let suffix = if *cycle { " CYCLE" } else { "" };
            output.push_str(&format!("{}[{}] EXIT PERFORM{suffix}\n", ind, index));
        }
        Statement::GoTo(goto_stmt) => {
            output.push_str(&format!("{}[{}] GO TO\n", ind, index));
            output.push_str(&format!("{}      {}\n", ind, goto_stmt.target));
        }
        Statement::Paragraph(_, _) => {
            // Paragraphs are handled separately in the procedure division loop
        }
        Statement::Set(set) => {
            output.push_str(&format!("{}[{}] SET\n", ind, index));
            output.push_str(&format!(
                "{}      targets: {}\n",
                ind,
                format_expression_list(&set.targets)
            ));
            let kind = match set.kind {
                SetKind::To => "to",
                SetKind::UpBy => "up by",
                SetKind::DownBy => "down by",
            };
            output.push_str(&format!(
                "{}      {}: {}\n",
                ind,
                kind,
                format_expression(&set.value)
            ));
        }
        Statement::Search(search) => {
            output.push_str(&format!("{}[{}] SEARCH\n", ind, index));
            if search.all {
                output.push_str(&format!("{}      all: true\n", ind));
            }
            output.push_str(&format!(
                "{}      table: {}\n",
                ind,
                format_expression(&search.table)
            ));
            if let Some(varying) = &search.varying {
                output.push_str(&format!(
                    "{}      varying: {}\n",
                    ind,
                    format_expression(varying)
                ));
            }
            if let Some(at_end) = &search.at_end {
                format_block(output, "at end", at_end, indent);
            }
            for when in &search.whens {
                output.push_str(&format!(
                    "{}      when: {}\n",
                    ind,
                    format_condition(&when.condition)
                ));
                for (nested_index, nested) in when.statements.iter().enumerate() {
                    format_statement(output, nested, indent + 8, nested_index);
                }
            }
        }
        Statement::Inspect(inspect) => {
            output.push_str(&format!("{}[{}] INSPECT\n", ind, index));
            output.push_str(&format!(
                "{}      target: {}\n",
                ind,
                format_expression(&inspect.target)
            ));
            for tally in &inspect.tallying {
                output.push_str(&format!(
                    "{}      tallying: {} for {}{}{}\n",
                    ind,
                    format_expression(&tally.counter),
                    format_inspect_mode(tally.mode),
                    format_optional_pattern(&tally.pattern),
                    format_region(&tally.region)
                ));
            }
            for replace in &inspect.replacing {
                output.push_str(&format!(
                    "{}      replacing: {}{} by {}{}\n",
                    ind,
                    format_inspect_mode(replace.mode),
                    format_optional_pattern(&replace.pattern),
                    format_expression(&replace.by),
                    format_region(&replace.region)
                ));
            }
            if let Some(convert) = &inspect.converting {
                output.push_str(&format!(
                    "{}      converting: {} to {}{}\n",
                    ind,
                    format_expression(&convert.from),
                    format_expression(&convert.to),
                    format_region(&convert.region)
                ));
            }
        }
        Statement::Evaluate(evaluate) => {
            output.push_str(&format!("{}[{}] EVALUATE\n", ind, index));
            output.push_str(&format!(
                "{}      subject: {}{}\n",
                ind,
                format_expression(&evaluate.subject),
                evaluate
                    .also_subjects
                    .iter()
                    .map(|s| format!(" ALSO {}", format_expression(s)))
                    .collect::<String>()
            ));
            for when in &evaluate.whens {
                let mut labels: Vec<String> = when
                    .choices
                    .iter()
                    .enumerate()
                    .map(|(choice_index, choice)| {
                        let extra = when
                            .also_choices
                            .get(choice_index)
                            .map(|row| {
                                row.iter()
                                    .map(|value| format!(" ALSO {}", format_choice(value)))
                                    .collect::<String>()
                            })
                            .unwrap_or_default();
                        format!("{}{}", format_choice(choice), extra)
                    })
                    .collect();
                if when.other {
                    labels.push("OTHER".to_string());
                }
                output.push_str(&format!("{}      when: {}\n", ind, labels.join(", ")));
                for (nested_index, nested) in when.statements.iter().enumerate() {
                    format_statement(output, nested, indent + 8, nested_index);
                }
            }
        }
        Statement::Open(open) => {
            output.push_str(&format!("{}[{}] OPEN\n", ind, index));
            for group in &open.groups {
                let files: Vec<&str> = group.files.iter().map(|(name, _)| name.as_str()).collect();
                output.push_str(&format!(
                    "{}      {}: {}\n",
                    ind,
                    group.mode,
                    files.join(", ")
                ));
            }
        }
        Statement::Close(close) => {
            output.push_str(&format!("{}[{}] CLOSE\n", ind, index));
            let files: Vec<&str> = close.files.iter().map(|(name, _)| name.as_str()).collect();
            output.push_str(&format!("{}      files: {}\n", ind, files.join(", ")));
        }
        Statement::Read(read) => {
            output.push_str(&format!("{}[{}] READ\n", ind, index));
            output.push_str(&format!("{}      file: {}\n", ind, read.file.0));
            if let Some(into) = &read.into {
                output.push_str(&format!("{}      into: {}\n", ind, format_expression(into)));
            }
            if let Some(key) = &read.key {
                output.push_str(&format!("{}      key: {}\n", ind, format_expression(key)));
            }
            format_handlers(output, &read.handlers, indent);
        }
        Statement::Write(write) => {
            output.push_str(&format!("{}[{}] WRITE\n", ind, index));
            output.push_str(&format!(
                "{}      record: {}\n",
                ind,
                format_expression(&write.record)
            ));
            if let Some(from) = &write.from {
                output.push_str(&format!("{}      from: {}\n", ind, format_expression(from)));
            }
            if let Some(advancing) = &write.advancing {
                let when = if advancing.before { "before" } else { "after" };
                let lines = advancing
                    .lines
                    .as_ref()
                    .map_or_else(|| "PAGE".to_string(), format_expression);
                output.push_str(&format!("{}      {} advancing: {}\n", ind, when, lines));
            }
            format_handlers(output, &write.handlers, indent);
        }
        Statement::Initialize(initialize) => {
            output.push_str(&format!("{}[{}] INITIALIZE\n", ind, index));
            output.push_str(&format!(
                "{}      targets: {}\n",
                ind,
                format_expression_list(&initialize.targets)
            ));
            for rep in &initialize.replacing {
                let cat = match rep.category {
                    InitializeCategory::Alphabetic => "ALPHABETIC",
                    InitializeCategory::Alphanumeric => "ALPHANUMERIC",
                    InitializeCategory::Numeric => "NUMERIC",
                    InitializeCategory::AlphanumericEdited => "ALPHANUMERIC-EDITED",
                    InitializeCategory::NumericEdited => "NUMERIC-EDITED",
                };
                output.push_str(&format!(
                    "{}      replacing {cat} by {}\n",
                    ind,
                    format_expression(&rep.value)
                ));
            }
        }
        Statement::Start(start) => {
            output.push_str(&format!("{}[{}] START\n", ind, index));
            output.push_str(&format!("{}      file: {}\n", ind, start.file.0));
            if let Some((op, key)) = &start.key {
                output.push_str(&format!(
                    "{}      key: {} {}\n",
                    ind,
                    format_binary_operator(op),
                    format_expression(key)
                ));
            }
            format_handlers(output, &start.handlers, indent);
        }
        Statement::Call(call) => {
            output.push_str(&format!(
                "{}[{}] CALL {}\n",
                ind,
                index,
                format_expression(&call.program)
            ));
            for argument in &call.using {
                let mode = match argument.mode {
                    CallPassingMode::Reference => "REFERENCE",
                    CallPassingMode::Content => "CONTENT",
                    CallPassingMode::Value => "VALUE",
                };
                output.push_str(&format!(
                    "{}      USING {} {}\n",
                    ind,
                    mode,
                    format_expression(&argument.expression)
                ));
            }
            if let Some(returning) = &call.returning {
                output.push_str(&format!(
                    "{}      RETURNING {}\n",
                    ind,
                    format_expression(returning)
                ));
            }
        }
        Statement::String(string) => {
            output.push_str(&format!("{}[{}] STRING\n", ind, index));
            for source in &string.sources {
                output.push_str(&format!(
                    "{}      {} DELIMITED BY {}\n",
                    ind,
                    format_expression_list(&source.operands),
                    source
                        .delimiter
                        .as_ref()
                        .map_or_else(|| "SIZE".to_string(), format_expression)
                ));
            }
            output.push_str(&format!(
                "{}      INTO {}\n",
                ind,
                format_expression(&string.target)
            ));
            if let Some(pointer) = &string.pointer {
                output.push_str(&format!(
                    "{}      POINTER {}\n",
                    ind,
                    format_expression(pointer)
                ));
            }
            format_overflow_handlers(output, &string.on_overflow, &string.not_on_overflow, indent);
        }
        Statement::Unstring(unstring) => {
            output.push_str(&format!(
                "{}[{}] UNSTRING {}\n",
                ind,
                index,
                format_expression(&unstring.source)
            ));
            format_string_delimiters(output, &unstring.delimiters, indent);
            for target in &unstring.targets {
                output.push_str(&format!(
                    "{}      INTO {}",
                    ind,
                    format_expression(&target.expression)
                ));
                if let Some(delimiter) = &target.delimiter_into {
                    output.push_str(&format!(" DELIMITER IN {}", format_expression(delimiter)));
                }
                if let Some(count) = &target.count_into {
                    output.push_str(&format!(" COUNT IN {}", format_expression(count)));
                }
                output.push('\n');
            }
            if let Some(pointer) = &unstring.pointer {
                output.push_str(&format!(
                    "{}      POINTER {}\n",
                    ind,
                    format_expression(pointer)
                ));
            }
            if let Some(tallying) = &unstring.tallying {
                output.push_str(&format!(
                    "{}      TALLYING IN {}\n",
                    ind,
                    format_expression(tallying)
                ));
            }
            format_overflow_handlers(
                output,
                &unstring.on_overflow,
                &unstring.not_on_overflow,
                indent,
            );
        }
    }

    fn format_varying(output: &mut String, varying: &PerformVarying, indent: &str) {
        output.push_str(&format!(
            "{indent}      varying: {} from {} by {} until {}\n",
            format_expression(&varying.variable),
            format_expression(&varying.from),
            format_expression(&varying.by),
            format_condition(&varying.condition)
        ));
    }

    fn format_string_delimiters(
        output: &mut String,
        delimiters: &[StringDelimiter],
        indent: usize,
    ) {
        for delimiter in delimiters {
            output.push_str(&format!(
                "{}      DELIMITED BY {}{}\n",
                " ".repeat(indent),
                if delimiter.all { "ALL " } else { "" },
                format_expression(&delimiter.expression)
            ));
        }
    }

    fn format_overflow_handlers(
        output: &mut String,
        on: &[Statement],
        not_on: &[Statement],
        indent: usize,
    ) {
        format_block(output, "ON OVERFLOW", on, indent);
        format_block(output, "NOT ON OVERFLOW", not_on, indent);
    }
}

fn format_choice(choice: &EvaluateChoice) -> String {
    match choice {
        EvaluateChoice::Value(expression) => format_expression(expression),
        EvaluateChoice::Range(first, last) => {
            format!(
                "{} thru {}",
                format_expression(first),
                format_expression(last)
            )
        }
        EvaluateChoice::Condition(condition) => format_condition(condition),
        EvaluateChoice::Any => "ANY".to_string(),
    }
}

fn format_block(output: &mut String, label: &str, statements: &[Statement], indent: usize) {
    output.push_str(&format!("{}      {}:\n", " ".repeat(indent), label));
    for (index, statement) in statements.iter().enumerate() {
        format_statement(output, statement, indent + 8, index);
    }
}

fn format_handlers(output: &mut String, handlers: &IoHandlers, indent: usize) {
    for (label, block) in [
        ("at end", &handlers.at_end),
        ("not at end", &handlers.not_at_end),
        ("invalid key", &handlers.invalid_key),
        ("not invalid key", &handlers.not_invalid_key),
    ] {
        if let Some(statements) = block {
            format_block(output, label, statements, indent);
        }
    }
}

fn format_inspect_mode(mode: InspectMode) -> &'static str {
    match mode {
        InspectMode::Characters => "CHARACTERS",
        InspectMode::All => "ALL",
        InspectMode::Leading => "LEADING",
        InspectMode::First => "FIRST",
    }
}

fn format_optional_pattern(pattern: &Option<Expression>) -> String {
    pattern.as_ref().map_or_else(String::new, |pattern| {
        format!(" {}", format_expression(pattern))
    })
}

fn format_region(region: &InspectRegion) -> String {
    let mut text = String::new();
    if let Some(before) = &region.before {
        text.push_str(&format!(" before {}", format_expression(before)));
    }
    if let Some(after) = &region.after {
        text.push_str(&format!(" after {}", format_expression(after)));
    }
    text
}

pub(crate) fn format_size_error_handlers(
    output: &mut String,
    on_size_error: &[Statement],
    not_on_size_error: &[Statement],
    indent: usize,
) {
    if !on_size_error.is_empty() {
        let ind = " ".repeat(indent);
        output.push_str(&format!("{}      ON SIZE ERROR\n", ind));
        for (index, statement) in on_size_error.iter().enumerate() {
            format_statement(output, statement, indent + 6, index);
        }
    }
    if !not_on_size_error.is_empty() {
        let ind = " ".repeat(indent);
        output.push_str(&format!("{}      NOT ON SIZE ERROR\n", ind));
        for (index, statement) in not_on_size_error.iter().enumerate() {
            format_statement(output, statement, indent + 6, index);
        }
    }
}

pub(crate) fn format_expression_list(expressions: &[Expression]) -> String {
    expressions
        .iter()
        .map(format_expression)
        .collect::<Vec<_>>()
        .join(", ")
}

pub(crate) fn format_expression(expr: &Expression) -> String {
    match expr {
        Expression::StringLiteral(s, _) => format!("\"{}\"", s),
        Expression::FunctionCall {
            name, arguments, ..
        } => format!("FUNCTION {}({})", name, format_expression_list(arguments)),
        Expression::NumericLiteral(n, _) => n.clone(),
        Expression::Identifier(id, _) => id.clone(),
        Expression::FigurativeConstant(word, _) => word.clone(),
        Expression::Subscript { name, indices, .. } => {
            format!("{}({})", name, format_expression_list(indices))
        }
        Expression::RefMod {
            name,
            start,
            length,
            ..
        } => match length {
            Some(length) => format!(
                "{}({}:{})",
                match expr {
                    Expression::RefMod { base, .. } => format_expression(base),
                    _ => name.clone(),
                },
                format_expression(start),
                format_expression(length)
            ),
            None => format!(
                "{}({}:)",
                match expr {
                    Expression::RefMod { base, .. } => format_expression(base),
                    _ => name.clone(),
                },
                format_expression(start)
            ),
        },
        Expression::BinaryOp {
            left, op, right, ..
        } => {
            format!(
                "{} {} {}",
                format_expression(left),
                format_binary_operator(op),
                format_expression(right)
            )
        }
        Expression::UnaryOp { op, operand, .. } => {
            format!(
                "{}{}",
                format_unary_operator(op),
                format_expression(operand)
            )
        }
    }
}

pub(crate) fn format_binary_operator(op: &BinaryOperator) -> &'static str {
    match op {
        BinaryOperator::Add => "+",
        BinaryOperator::Subtract => "-",
        BinaryOperator::Multiply => "*",
        BinaryOperator::Divide => "/",
        BinaryOperator::Power => "**",
        BinaryOperator::Equal => "=",
        BinaryOperator::NotEqual => "!=",
        BinaryOperator::LessThan => "<",
        BinaryOperator::GreaterThan => ">",
        BinaryOperator::LessThanOrEqual => "<=",
        BinaryOperator::GreaterThanOrEqual => ">=",
    }
}

pub(crate) fn format_unary_operator(op: &UnaryOperator) -> &'static str {
    match op {
        UnaryOperator::Plus => "+",
        UnaryOperator::Minus => "-",
    }
}

pub(crate) fn format_condition(cond: &Condition) -> String {
    match cond {
        Condition::ConditionName { name, indices, .. } => {
            if indices.is_empty() {
                name.clone()
            } else {
                let indices = indices
                    .iter()
                    .map(format_expression)
                    .collect::<Vec<_>>()
                    .join(", ");
                format!("{name}({indices})")
            }
        }
        Condition::Class {
            operand,
            class,
            negated,
            ..
        } => {
            let kind = match class {
                ClassKind::Numeric => "NUMERIC",
                ClassKind::Alphabetic => "ALPHABETIC",
                ClassKind::AlphabeticLower => "ALPHABETIC-LOWER",
                ClassKind::AlphabeticUpper => "ALPHABETIC-UPPER",
            };
            let not = if *negated { "NOT " } else { "" };
            format!("{} IS {not}{kind}", format_expression(operand))
        }
        Condition::Relation {
            left, op, right, ..
        } => {
            format!(
                "{} {} {}",
                format_expression(left),
                format_binary_operator(op),
                format_expression(right)
            )
        }
        Condition::And { left, right, .. } => {
            format!("{} AND {}", format_condition(left), format_condition(right))
        }
        Condition::Or { left, right, .. } => {
            format!("{} OR {}", format_condition(left), format_condition(right))
        }
        Condition::Not { condition, .. } => {
            format!("NOT {}", format_condition(condition))
        }
    }
}
