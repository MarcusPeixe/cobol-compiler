//! Statements.

use super::data::figurative_byte;
use super::expr::{Class, Kind, Place, class_of, name_and_indices};
use super::{Generator, expression_span};
use crate::parser::{
    AcceptFrom, AcceptStatement, AddStatement, BinaryOperator, CallPassingMode, CallStatement,
    Condition, DisplayItem, DisplayStatement, DivideStatement, EvaluateChoice, EvaluateStatement,
    Expression, IfStatement, MoveStatement, MultiplyStatement, PerformStatement, PerformVarying,
    SearchStatement, SetKind, SetStatement, Statement, SubtractStatement,
};
use crate::source::Span;

/// Statement lists directly nested inside a statement.
pub(super) fn nested_statements(statement: &Statement) -> Vec<&[Statement]> {
    match statement {
        Statement::If(node) => {
            let mut lists = vec![node.then_statements.as_slice()];
            lists.extend(node.else_statements.as_deref());
            lists
        }
        Statement::Perform(PerformStatement::Inline(inline)) => vec![inline.body.as_slice()],
        Statement::Perform(PerformStatement::Varying(varying)) => vec![varying.body.as_slice()],
        Statement::Evaluate(node) => node
            .whens
            .iter()
            .map(|when| when.statements.as_slice())
            .collect(),
        Statement::Add(node) => vec![
            node.on_size_error.as_slice(),
            node.not_on_size_error.as_slice(),
        ],
        Statement::Subtract(node) => {
            vec![
                node.on_size_error.as_slice(),
                node.not_on_size_error.as_slice(),
            ]
        }
        Statement::Multiply(node) => {
            vec![
                node.on_size_error.as_slice(),
                node.not_on_size_error.as_slice(),
            ]
        }
        Statement::Divide(node) => {
            vec![
                node.on_size_error.as_slice(),
                node.not_on_size_error.as_slice(),
            ]
        }
        Statement::Compute(node) => {
            vec![
                node.on_size_error.as_slice(),
                node.not_on_size_error.as_slice(),
            ]
        }
        Statement::Search(node) => {
            let mut lists: Vec<&[Statement]> = node
                .whens
                .iter()
                .map(|when| when.statements.as_slice())
                .collect();
            lists.extend(node.at_end.as_deref());
            lists
        }
        Statement::Read(node) => {
            let mut lists = Vec::new();
            lists.extend(node.handlers.at_end.as_deref());
            lists.extend(node.handlers.not_at_end.as_deref());
            lists.extend(node.handlers.invalid_key.as_deref());
            lists.extend(node.handlers.not_invalid_key.as_deref());
            lists
        }
        Statement::Write(node) => {
            let mut lists = Vec::new();
            lists.extend(node.handlers.invalid_key.as_deref());
            lists.extend(node.handlers.not_invalid_key.as_deref());
            lists
        }
        Statement::Start(node) => {
            let mut lists = Vec::new();
            lists.extend(node.handlers.invalid_key.as_deref());
            lists.extend(node.handlers.not_invalid_key.as_deref());
            lists
        }
        Statement::String(node) => {
            vec![node.on_overflow.as_slice(), node.not_on_overflow.as_slice()]
        }
        Statement::Unstring(node) => {
            vec![node.on_overflow.as_slice(), node.not_on_overflow.as_slice()]
        }
        _ => Vec::new(),
    }
}

fn binary(left: Expression, op: BinaryOperator, right: Expression) -> Expression {
    let span = expression_span(&left);
    Expression::BinaryOp {
        left: Box::new(left),
        op,
        right: Box::new(right),
        span,
    }
}

/// `a + b + c` for a non-empty list.
fn sum(operands: &[Expression]) -> Expression {
    let mut total = operands[0].clone();
    for operand in &operands[1..] {
        total = binary(total, BinaryOperator::Add, operand.clone());
    }
    total
}

fn relation(left: &Expression, op: BinaryOperator, right: &Expression) -> Condition {
    Condition::Relation {
        left: left.clone(),
        op,
        right: right.clone(),
        span: expression_span(left),
    }
}

impl Generator<'_> {
    pub(super) fn statements(&mut self, statements: &[Statement]) {
        for statement in statements {
            self.statement(statement);
        }
    }

    fn statement(&mut self, statement: &Statement) {
        match statement {
            Statement::Display(node) => self.display(node),
            Statement::Move(node) => self.gen_move(node),
            Statement::StopRun(_) => {
                self.emit("li $v0, 10");
                self.emit("syscall");
            }
            Statement::Goback(_) => {
                if self.is_subprogram {
                    self.emit(format!("j {}return", self.prefix));
                } else {
                    self.emit("li $v0, 10");
                    self.emit("syscall");
                }
            }
            Statement::ExitProgram(_) => {
                if self.is_subprogram {
                    self.emit(format!("j {}return", self.prefix));
                }
            }
            Statement::ExitParagraph(span) => match &self.current_unit_end {
                Some(label) => {
                    let target = label.clone();
                    self.emit(format!("j {target}"));
                }
                None => self.unsupported(*span, "EXIT PARAGRAPH outside a paragraph"),
            },
            Statement::Continue(_) | Statement::Exit(_) => {}
            Statement::ExitPerform { cycle, span } => match self.loop_stack.last() {
                Some((top, end)) => {
                    let target = if *cycle { top } else { end }.clone();
                    self.emit(format!("j {target}"));
                }
                None => self.unsupported(*span, "EXIT PERFORM outside a loop"),
            },
            Statement::Accept(node) => self.accept(node),
            Statement::Compute(node) => {
                self.arithmetic(&node.on_size_error, &node.not_on_size_error, |this| {
                    this.rounded = node.rounded;
                    this.assign(&node.target, &node.expression);
                    this.rounded = false;
                });
            }
            Statement::Add(node) => self.add(node),
            Statement::Subtract(node) => self.subtract(node),
            Statement::Multiply(node) => self.multiply(node),
            Statement::Divide(node) => self.divide(node),
            Statement::If(node) => self.if_statement(node),
            Statement::Perform(node) => self.perform_statement(node),
            Statement::GoTo(node) => {
                let name = node.target.to_ascii_uppercase();
                match self.procedure_range(&name) {
                    Some((number, _)) => {
                        let label = self.unit_labels[number].clone();
                        self.emit(format!("j {label}"));
                    }
                    None => self.unsupported(node.span, &format!("GO TO unknown paragraph {name}")),
                }
            }
            Statement::Evaluate(node) => self.evaluate(node),
            Statement::Set(node) => self.set(node),
            Statement::Paragraph(..) => {}
            Statement::Search(node) => self.search(node),
            Statement::Inspect(node) => self.inspect(node),
            Statement::Open(node) => self.open(node),
            Statement::Close(node) => self.close(node),
            Statement::Read(node) => self.read(node),
            Statement::Write(node) => self.write(node),
            Statement::Start(node) => self.start_indexed(node),
            Statement::Initialize(node) => self.initialize(node),
            Statement::Call(node) => self.call(node),
            Statement::String(node) => self.string(node),
            Statement::Unstring(node) => self.unstring(node),
        }
    }

    fn print_literal(&mut self, bytes: &[u8]) {
        if bytes.is_empty() {
            return;
        }
        let label = self.literal(bytes);
        self.emit(format!("la $a0, {label}"));
        self.emit("li $v0, 4");
        self.emit("syscall");
    }

    fn display(&mut self, node: &DisplayStatement) {
        for item in &node.items {
            match item {
                DisplayItem::String(text, _) => self.print_literal(text.as_bytes()),
                DisplayItem::Expression(expression) => self.display_expression(expression),
            }
        }
        if !node.no_advancing {
            self.emit("li $a0, 10");
            self.emit("li $v0, 11");
            self.emit("syscall");
        }
    }

    fn display_expression(&mut self, expression: &Expression) {
        match expression {
            Expression::StringLiteral(text, _) | Expression::NumericLiteral(text, _) => {
                self.print_literal(text.as_bytes());
            }
            Expression::FigurativeConstant(word, _) => {
                self.print_literal(&[figurative_byte(word)]);
            }
            _ if self.kind(expression) == Kind::Text => {
                if self.gen_text(expression) {
                    self.emit("jal rt_print");
                }
            }
            Expression::Identifier(name, span) | Expression::Subscript { name, span, .. } => {
                match self.place(name) {
                    Some(Place::Index(index)) => {
                        self.emit(format!("lw $a0, {}", self.index_label(&index)));
                        self.emit("li $v0, 1");
                        self.emit("syscall");
                        return;
                    }
                    Some(Place::ReturnCode) => {
                        self.needs_return_code = true;
                        self.emit("lw $a0, return_code");
                        self.emit("li $v0, 1");
                        self.emit("syscall");
                        return;
                    }
                    _ => {}
                }
                let indices = name_and_indices(expression).map_or(&[][..], |(_, i)| i);
                if let Some(item) = self.gen_addr(name, indices, *span) {
                    let info = item.picture.as_ref();
                    self.emit(format!("li $a1, {}", item.element_size));
                    self.emit(format!("li $a2, {}", info.map_or(0, |info| info.scale)));
                    self.emit(format!(
                        "li $a3, {}",
                        u8::from(info.is_some_and(|info| info.signed))
                    ));
                    self.emit("jal rt_print_num");
                }
            }
            other => {
                let scale = self.gen_num(other);
                self.emit("move $a0, $v0");
                self.emit(format!("li $a1, {scale}"));
                self.emit("jal rt_print_val");
            }
        }
    }

    /// The storage class of an assignment target: `Some(None)` for an index
    /// name, `None` when the target cannot be resolved.
    pub(super) fn target_class(&self, target: &Expression) -> Option<Option<Class>> {
        if matches!(target, Expression::RefMod { .. }) {
            return Some(Some(Class::Text));
        }
        let (name, _) = name_and_indices(target)?;
        match self.place(name)? {
            Place::Index(_) | Place::ReturnCode => Some(None),
            Place::Item(resolved) => Some(Some(class_of(resolved.item()))),
        }
    }

    fn gen_move(&mut self, node: &MoveStatement) {
        if node.corresponding {
            for target in &node.targets {
                self.move_corresponding(&node.source, target, node.span);
            }
            return;
        }
        for target in &node.targets {
            self.move_one(&node.source, target, node.span);
        }
    }

    fn move_corresponding(&mut self, source: &Expression, target: &Expression, span: Span) {
        let Some((src_name, src_indices)) = name_and_indices(source) else {
            self.unsupported(span, "MOVE CORRESPONDING source");
            return;
        };
        let Some((dst_name, dst_indices)) = name_and_indices(target) else {
            self.unsupported(span, "MOVE CORRESPONDING target");
            return;
        };
        let (Some(Place::Item(src_res)), Some(Place::Item(dst_res))) =
            (self.place(src_name), self.place(dst_name))
        else {
            self.unsupported(span, "MOVE CORRESPONDING operand");
            return;
        };
        let src_item = src_res.item();
        let dst_item = dst_res.item();
        let src_quals: Vec<String> = src_res.path.iter().rev().map(|i| i.name.clone()).collect();
        let dst_quals: Vec<String> = dst_res.path.iter().rev().map(|i| i.name.clone()).collect();
        self.move_corr_items(
            src_item,
            src_indices,
            &src_quals,
            dst_item,
            dst_indices,
            &dst_quals,
            span,
        );
    }

    #[allow(clippy::too_many_arguments)]
    fn move_corr_items(
        &mut self,
        src_group: &crate::semantic::ItemLayout,
        src_indices: &[Expression],
        src_quals: &[String],
        dst_group: &crate::semantic::ItemLayout,
        dst_indices: &[Expression],
        dst_quals: &[String],
        span: Span,
    ) {
        for src_child in &src_group.children {
            if src_child.name.eq_ignore_ascii_case("FILLER") || src_child.occurs.is_some() {
                continue;
            }
            let Some(dst_child) = dst_group.children.iter().find(|c| {
                !c.name.eq_ignore_ascii_case("FILLER")
                    && c.occurs.is_none()
                    && c.name.eq_ignore_ascii_case(&src_child.name)
            }) else {
                continue;
            };
            let mut next_src_quals = vec![src_child.name.clone()];
            next_src_quals.extend_from_slice(src_quals);
            let mut next_dst_quals = vec![dst_child.name.clone()];
            next_dst_quals.extend_from_slice(dst_quals);
            if src_child.is_group() && dst_child.is_group() {
                self.move_corr_items(
                    src_child,
                    src_indices,
                    &next_src_quals,
                    dst_child,
                    dst_indices,
                    &next_dst_quals,
                    span,
                );
            } else if !src_child.is_group() && !dst_child.is_group() {
                let make_ref = |quals: &[String], indices: &[Expression]| {
                    let full_name = quals.join(" OF ");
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
                self.move_one(
                    &make_ref(&next_src_quals, src_indices),
                    &make_ref(&next_dst_quals, dst_indices),
                    span,
                );
            }
        }
    }

    pub(super) fn move_one(&mut self, source: &Expression, target: &Expression, span: Span) {
        let Some(class) = self.target_class(target) else {
            self.unsupported(span, "this MOVE target");
            return;
        };
        if class != Some(Class::Text) {
            if self.move_text_to_numeric(source, target) {
                return;
            }
            if self.move_wide_edited(source, target) {
                return;
            }
            if self.move_wide(source, target) {
                return;
            }
            if self.kind(source) == Kind::Text {
                self.unsupported(span, "MOVE of text to a numeric item");
            } else {
                self.assign(target, source);
            }
            return;
        }
        if let Expression::FigurativeConstant(word, _) = source {
            if self.gen_text(target) {
                self.emit(format!("li $a2, {}", figurative_byte(word)));
                self.emit("jal rt_fill");
            }
            return;
        }
        let computed = matches!(
            source,
            Expression::BinaryOp { .. } | Expression::UnaryOp { .. }
        ) || matches!(source, Expression::FunctionCall { .. })
            && self.kind(source) == Kind::Num;
        if computed {
            let scale = self.gen_num(source);
            self.needs_wide = true;
            self.emit("move $a0, $v0");
            self.emit(format!("li $a1, {scale}"));
            self.emit("jal rt_wide_format");
        } else if !self.gen_text(source) {
            return;
        }
        self.emit("addiu $sp, $sp, -8");
        self.emit("sw $a0, 0($sp)");
        self.emit("sw $a1, 4($sp)");
        if !self.gen_text(target) {
            return;
        }
        self.emit("move $a2, $a0");
        self.emit("move $a3, $a1");
        self.emit("lw $a0, 0($sp)");
        self.emit("lw $a1, 4($sp)");
        self.emit("addiu $sp, $sp, 8");
        self.emit("jal rt_copy_pad");
    }

    fn target_scale(&self, target: &Expression) -> u32 {
        name_and_indices(target)
            .and_then(|(name, _)| match self.place(name) {
                Some(Place::Item(resolved)) => resolved
                    .item()
                    .picture
                    .as_ref()
                    .map(|info| info.scale as u32),
                _ => None,
            })
            .unwrap_or(0)
    }

    /// `target = expression`.
    pub(super) fn assign(&mut self, target: &Expression, expression: &Expression) {
        if self.assign_wide_sum(target, expression)
            || self.assign_wide_product(target, expression)
            || self.assign_wide_quotient(target, expression, None, None)
            || self.assign_wide_expression(target, expression)
        {
            return;
        }
        self.div_scale = (self.target_scale(target) + u32::from(self.rounded)).max(4);
        let scale = self.gen_num(expression);
        self.store_num(target, scale);
    }

    fn call(&mut self, node: &CallStatement) {
        let Expression::StringLiteral(name, _) = &node.program else {
            self.unsupported(node.span, "CALL");
            return;
        };
        let Some(target) = self.subprograms.get(&name.to_ascii_uppercase()).cloned() else {
            self.unsupported(node.span, "CALL");
            return;
        };
        for (arg, (ptr_label, param_size)) in node.using.iter().zip(target.param_ptrs.iter()) {
            if arg.mode == CallPassingMode::Reference
                && let Some((arg_name, indices)) = name_and_indices(&arg.expression)
                && matches!(self.place(arg_name), Some(Place::Item(_)))
            {
                let span = expression_span(&arg.expression);
                if self.gen_addr(arg_name, indices, span).is_some() {
                    self.emit(format!("sw $a0, {ptr_label}"));
                }
            } else {
                let copy_size = match name_and_indices(&arg.expression)
                    .and_then(|(arg_name, _)| self.place(arg_name))
                {
                    Some(Place::Item(resolved)) => resolved.item().element_size.max(1),
                    _ => (*param_size).max(1),
                };
                if let Some((arg_name, indices)) = name_and_indices(&arg.expression)
                    && matches!(self.place(arg_name), Some(Place::Item(_)))
                {
                    self.emit(format!("li $a0, {copy_size}"));
                    self.emit("li $v0, 9");
                    self.emit("syscall");
                    self.emit(format!("sw $v0, {ptr_label}"));
                    let span = expression_span(&arg.expression);
                    if self.gen_addr(arg_name, indices, span).is_some() {
                        self.emit(format!("li $a1, {copy_size}"));
                        self.emit(format!("lw $a2, {ptr_label}"));
                        self.emit(format!("li $a3, {copy_size}"));
                        self.emit("jal rt_copy_pad");
                    }
                } else if self.kind(&arg.expression) == Kind::Text {
                    if self.gen_text(&arg.expression) {
                        self.emit("addiu $sp, $sp, -8");
                        self.emit("sw $a0, 0($sp)");
                        self.emit("sw $a1, 4($sp)");
                        self.emit(format!("li $a0, {copy_size}"));
                        self.emit("li $v0, 9");
                        self.emit("syscall");
                        self.emit(format!("sw $v0, {ptr_label}"));
                        self.emit("move $a2, $v0");
                        self.emit(format!("li $a3, {copy_size}"));
                        self.emit("lw $a0, 0($sp)");
                        self.emit("lw $a1, 4($sp)");
                        self.emit("addiu $sp, $sp, 8");
                        self.emit("jal rt_copy_pad");
                    }
                } else {
                    let scale = self.gen_num(&arg.expression);
                    self.rescale(scale, 0);
                    self.push_v0();
                    self.emit(format!("li $a0, {copy_size}"));
                    self.emit("li $v0, 9");
                    self.emit("syscall");
                    self.emit(format!("sw $v0, {ptr_label}"));
                    self.emit("move $a0, $v0");
                    self.emit(format!("li $a1, {copy_size}"));
                    self.emit("li $a2, 0");
                    self.pop("$a3");
                    self.emit("jal rt_num_store");
                }
            }
        }
        self.emit(format!("jal {}", target.entry_label));
        if let Some(returning) = &node.returning {
            self.needs_return_code = true;
            self.emit("lw $v0, return_code");
            self.store_num(returning, 0);
        }
    }

    fn accept(&mut self, node: &AcceptStatement) {
        if let Some(from) = node.from {
            self.needs_datetime = true;
            let mode = match from {
                AcceptFrom::Date => 0,
                AcceptFrom::DateYyyyMmDd => 1,
                AcceptFrom::Day => 2,
                AcceptFrom::DayYyyyDdd => 3,
                AcceptFrom::DayOfWeek => 4,
                AcceptFrom::Time => 5,
            };
            self.emit(format!("li $a0, {mode}"));
            self.emit("jal rt_datetime");
            match self.target_class(&node.target) {
                Some(Some(Class::Text)) => {
                    self.push_v0();
                    if self.gen_text(&node.target) {
                        self.emit("move $a2, $a0");
                        self.emit("move $a3, $a1");
                        self.emit("la $a0, fn_buf");
                        self.pop("$a1");
                        self.emit("jal rt_copy_pad");
                    } else {
                        self.pop("$t0");
                    }
                }
                Some(_) => {
                    self.emit("la $a0, fn_buf");
                    self.emit("move $a1, $v0");
                    self.emit("jal rt_num_load");
                    self.store_num(&node.target, 0);
                }
                None => self.unsupported(node.span, "this ACCEPT target"),
            }
            return;
        }
        if self.accept_wide(&node.target) {
            return;
        }
        match self.target_class(&node.target) {
            Some(Some(Class::Text)) => {
                if self.gen_text(&node.target) {
                    self.emit("jal rt_accept_str");
                }
            }
            Some(_) => {
                let scale = self.target_scale(&node.target);
                self.emit(format!("li $a0, {scale}"));
                self.emit("jal rt_accept_num");
                self.store_num(&node.target, scale);
            }
            None => self.unsupported(node.span, "this ACCEPT target"),
        }
    }

    /// Runs `body` as an arithmetic statement: stores are skipped after a
    /// division by zero, `on_error` runs when a size error occurred, and
    /// `not_on_error` runs otherwise.
    fn arithmetic(
        &mut self,
        on_error: &[Statement],
        not_on_error: &[Statement],
        body: impl FnOnce(&mut Self),
    ) {
        self.guard = true;
        self.size_check = !on_error.is_empty() || !not_on_error.is_empty();
        self.emit("sw $zero, size_err");
        body(self);
        self.guard = false;
        self.size_check = false;
        match (on_error.is_empty(), not_on_error.is_empty()) {
            (true, true) => {}
            (false, true) => {
                let done = self.new_label("size_ok");
                self.emit("lw $t0, size_err");
                self.emit(format!("beqz $t0, {done}"));
                self.statements(on_error);
                self.label(&done);
            }
            (true, false) => {
                let done = self.new_label("size_end");
                self.emit("lw $t0, size_err");
                self.emit(format!("bnez $t0, {done}"));
                self.statements(not_on_error);
                self.label(&done);
            }
            (false, false) => {
                let not_err = self.new_label("size_ok");
                let done = self.new_label("size_end");
                self.emit("lw $t0, size_err");
                self.emit(format!("beqz $t0, {not_err}"));
                self.statements(on_error);
                self.emit(format!("j {done}"));
                self.label(&not_err);
                self.statements(not_on_error);
                self.label(&done);
            }
        }
    }

    fn add(&mut self, node: &AddStatement) {
        self.arithmetic(&node.on_size_error, &node.not_on_size_error, |this| {
            let total = sum(&node.operands);
            if node.giving {
                for target in &node.targets {
                    this.assign(target, &total);
                }
            } else if !node.giving_targets.is_empty() {
                let with_first = binary(total, BinaryOperator::Add, node.targets[0].clone());
                for target in &node.giving_targets {
                    this.assign(target, &with_first);
                }
            } else {
                for target in &node.targets {
                    if this.increment_wide(target, &total) {
                        continue;
                    }
                    let value = binary(target.clone(), BinaryOperator::Add, total.clone());
                    this.assign(target, &value);
                }
            }
        });
    }

    fn subtract(&mut self, node: &SubtractStatement) {
        self.arithmetic(&node.on_size_error, &node.not_on_size_error, |this| {
            let total = sum(&node.operands);
            if node.giving.is_empty() {
                for target in &node.from {
                    let value = binary(target.clone(), BinaryOperator::Subtract, total.clone());
                    this.assign(target, &value);
                }
            } else {
                let value = binary(node.from[0].clone(), BinaryOperator::Subtract, total);
                for target in &node.giving {
                    this.assign(target, &value);
                }
            }
        });
    }

    fn multiply(&mut self, node: &MultiplyStatement) {
        self.arithmetic(&node.on_size_error, &node.not_on_size_error, |this| {
            if node.giving.is_empty() {
                for target in &node.by {
                    let value = binary(
                        target.clone(),
                        BinaryOperator::Multiply,
                        node.factor.clone(),
                    );
                    this.assign(target, &value);
                }
            } else {
                let value = binary(
                    node.factor.clone(),
                    BinaryOperator::Multiply,
                    node.by[0].clone(),
                );
                for target in &node.giving {
                    this.assign(target, &value);
                }
            }
        });
    }

    fn divide(&mut self, node: &DivideStatement) {
        if node.giving.is_empty() && node.into_targets.is_empty() {
            self.unsupported(node.span, "DIVIDE without GIVING");
            return;
        }
        if !node.into_targets.is_empty() {
            if node.remainder.is_some() {
                self.unsupported(node.span, "DIVIDE INTO with REMAINDER but no GIVING");
                return;
            }
            if self.is_wide_number(&node.divisor)
                || node
                    .into_targets
                    .iter()
                    .any(|target| self.is_wide_number(target))
            {
                self.arithmetic(&node.on_size_error, &node.not_on_size_error, |this| {
                    let Some((divisor, allocation)) = this.save_wide_operand(&node.divisor) else {
                        this.unsupported(node.span, "wide DIVIDE INTO divisor");
                        return;
                    };
                    for target in &node.into_targets {
                        let quotient =
                            binary(target.clone(), BinaryOperator::Divide, node.divisor.clone());
                        if !this.assign_wide_quotient(target, &quotient, None, Some(&divisor)) {
                            this.unsupported(node.span, "wide DIVIDE INTO target");
                        }
                    }
                    this.emit(format!("li $t0, {allocation}"));
                    this.emit("addu $sp, $sp, $t0");
                });
                return;
            }
            self.arithmetic(&node.on_size_error, &node.not_on_size_error, |this| {
                let divisor = this.new_word("divide_divisor");
                let divisor_scale = this.gen_num(&node.divisor);
                this.emit(format!("sw $v0, {divisor}"));
                for target in &node.into_targets {
                    let dividend_scale = this.gen_num(target);
                    let result_scale = dividend_scale.max(this.target_scale(target).max(4));
                    let shift = result_scale - dividend_scale + divisor_scale;
                    let nonzero = this.new_label("divide_nonzero");
                    let done = this.new_label("divide_done");
                    this.emit(format!("lw $t1, {divisor}"));
                    this.emit(format!("bnez $t1, {nonzero}"));
                    this.emit("li $t0, 1");
                    this.emit("sw $t0, size_err");
                    this.emit("li $v0, 0");
                    this.emit(format!("j {done}"));
                    this.label(&nonzero);
                    if shift > 0 {
                        this.emit(format!("li $t0, {}", super::expr::pow10(shift)));
                        this.emit("mul $v0, $v0, $t0");
                    }
                    this.emit("div $v0, $t1");
                    this.emit("mflo $v0");
                    this.label(&done);
                    this.store_num(target, result_scale);
                }
            });
            return;
        }
        self.arithmetic(&node.on_size_error, &node.not_on_size_error, |this| {
            let quotient = binary(
                node.dividend.clone(),
                BinaryOperator::Divide,
                node.divisor.clone(),
            );
            if let Some(remainder) = &node.remainder
                && this.assign_wide_quotient(&node.giving[0], &quotient, Some(remainder), None)
            {
                for target in &node.giving[1..] {
                    this.assign(target, &quotient);
                }
                return;
            }
            for target in &node.giving {
                this.assign(target, &quotient);
            }
            if let Some(remainder) = &node.remainder {
                let quotient_scale = this.gen_stored_quotient(&node.giving[0]);
                this.push_v0();
                let divisor_scale = this.gen_num(&node.divisor);
                this.pop("$t0");
                this.emit("mul $v0, $t0, $v0");
                let product_scale = quotient_scale + divisor_scale;
                this.push_v0();
                let dividend_scale = this.gen_num(&node.dividend);
                this.pop("$t0");
                let scale = dividend_scale.max(product_scale);
                if dividend_scale < scale {
                    this.emit(format!(
                        "li $t1, {}",
                        super::expr::pow10(scale - dividend_scale)
                    ));
                    this.emit("mul $v0, $v0, $t1");
                }
                if product_scale < scale {
                    this.emit(format!(
                        "li $t1, {}",
                        super::expr::pow10(scale - product_scale)
                    ));
                    this.emit("mul $t0, $t0, $t1");
                }
                this.emit("subu $v0, $v0, $t0");
                this.store_num(remainder, scale);
            }
        });
    }

    fn set(&mut self, node: &SetStatement) {
        if node.kind == SetKind::To
            && matches!(
                &node.value,
                Expression::FigurativeConstant(word, _) if word == "TRUE"
            )
        {
            for target in &node.targets {
                let Some((name, indices)) = name_and_indices(target) else {
                    self.unsupported(node.span, "SET target TO TRUE");
                    continue;
                };
                let Some(definition) = self.resolve_condition_name_def(name) else {
                    self.unsupported(node.span, &format!("SET unknown condition-name {name}"));
                    continue;
                };
                let Some(first_val) = definition.values.first() else {
                    self.unsupported(
                        node.span,
                        &format!("SET condition-name {name} without VALUE"),
                    );
                    continue;
                };
                let parent_name = definition.qualifiers.join(" OF ");
                let parent_expr = if indices.is_empty() {
                    Expression::Identifier(parent_name, node.span)
                } else {
                    Expression::Subscript {
                        name: parent_name,
                        indices: indices.to_vec(),
                        span: node.span,
                    }
                };
                let value_expr = super::expr::literal_expression(&first_val.first);
                self.move_one(&value_expr, &parent_expr, node.span);
            }
            return;
        }
        for target in &node.targets {
            let value = match node.kind {
                SetKind::To => node.value.clone(),
                SetKind::UpBy => binary(target.clone(), BinaryOperator::Add, node.value.clone()),
                SetKind::DownBy => {
                    binary(target.clone(), BinaryOperator::Subtract, node.value.clone())
                }
            };
            self.assign(target, &value);
        }
    }

    fn search(&mut self, node: &SearchStatement) {
        if node.all && node.varying.is_some() {
            self.unsupported(node.span, "SEARCH ALL with VARYING");
            return;
        }
        let Some((name, _)) = name_and_indices(&node.table) else {
            self.unsupported(node.span, "SEARCH table");
            return;
        };
        let Some(Place::Item(resolved)) = self.place(name) else {
            self.unsupported(node.span, "SEARCH table");
            return;
        };
        let path: Vec<String> = resolved.path.iter().map(|item| item.name.clone()).collect();
        let Some(index) = self
            .table_indexes
            .get(&path)
            .and_then(|names| names.first())
            .cloned()
        else {
            self.unsupported(node.span, "SEARCH table without an index");
            return;
        };
        let Some(count) = resolved.item().occurs else {
            self.unsupported(node.span, "SEARCH of a non-table item");
            return;
        };
        let index_expr = Expression::Identifier(index.clone(), node.span);
        if node.all {
            self.search_all(node, &path, &index, count);
            return;
        }
        let top = self.new_label("search_top");
        let at_end = self.new_label("search_at_end");
        let end = self.new_label("search_end");
        self.label(&top);
        self.emit(format!("lw $t0, {}", self.index_label(&index)));
        self.emit(format!("li $t1, {count}"));
        self.emit(format!("bgt $t0, $t1, {at_end}"));
        for when in &node.whens {
            let next = self.new_label("search_next");
            self.gen_cond(&when.condition, &next, false);
            self.statements(&when.statements);
            self.emit(format!("j {end}"));
            self.label(&next);
        }
        let one = Expression::NumericLiteral("1".to_string(), node.span);
        if let Some(varying) = &node.varying
            && !matches!(varying, Expression::Identifier(name, _) if name.eq_ignore_ascii_case(&index))
        {
            self.assign(
                varying,
                &binary(varying.clone(), BinaryOperator::Add, one.clone()),
            );
        }
        self.assign(
            &index_expr,
            &binary(index_expr.clone(), BinaryOperator::Add, one),
        );
        self.emit(format!("j {top}"));
        self.label(&at_end);
        if let Some(statements) = &node.at_end {
            self.statements(statements);
        }
        self.label(&end);
    }

    fn search_all(
        &mut self,
        node: &SearchStatement,
        table_path: &[String],
        index: &str,
        count: usize,
    ) {
        let [when] = node.whens.as_slice() else {
            self.unsupported(node.span, "SEARCH ALL requires exactly one WHEN condition");
            return;
        };
        let Condition::Relation {
            left,
            op: BinaryOperator::Equal,
            right,
            ..
        } = &when.condition
        else {
            self.unsupported(node.span, "SEARCH ALL requires an equality condition");
            return;
        };
        let left_is_key = self.search_key_in_table(left, table_path);
        let right_is_key = self.search_key_in_table(right, table_path);
        let (key, search_value) = match (left_is_key, right_is_key) {
            (true, false) => (left, right),
            (false, true) => (right, left),
            _ => {
                self.unsupported(node.span, "SEARCH ALL equality must compare a table item");
                return;
            }
        };

        let low = self.new_word("search_all_low");
        let high = self.new_word("search_all_high");
        self.emit("li $t0, 1");
        self.emit(format!("sw $t0, {low}"));
        self.emit(format!("li $t0, {count}"));
        self.emit(format!("sw $t0, {high}"));
        let top = self.new_label("search_all_top");
        let at_end = self.new_label("search_all_at_end");
        let less = self.new_label("search_all_less");
        let found = self.new_label("search_all_found");
        let end = self.new_label("search_all_end");
        self.label(&top);
        self.emit(format!("lw $t0, {low}"));
        self.emit(format!("lw $t1, {high}"));
        self.emit(format!("bgt $t0, $t1, {at_end}"));
        self.emit("addu $t2, $t0, $t1");
        self.emit("srl $t2, $t2, 1");
        self.emit(format!("sw $t2, {}", self.index_label(index)));
        self.gen_cond(&when.condition, &found, true);
        self.gen_cond(
            &relation(key, BinaryOperator::LessThan, search_value),
            &less,
            true,
        );
        self.emit(format!("lw $t0, {}", self.index_label(index)));
        self.emit("addiu $t0, $t0, -1");
        self.emit(format!("sw $t0, {high}"));
        self.emit(format!("j {top}"));
        self.label(&less);
        self.emit(format!("lw $t0, {}", self.index_label(index)));
        self.emit("addiu $t0, $t0, 1");
        self.emit(format!("sw $t0, {low}"));
        self.emit(format!("j {top}"));
        self.label(&found);
        self.statements(&when.statements);
        self.emit(format!("j {end}"));
        self.label(&at_end);
        if let Some(statements) = &node.at_end {
            self.statements(statements);
        }
        self.label(&end);
    }

    fn search_key_in_table(&self, expression: &Expression, table_path: &[String]) -> bool {
        let Some((name, _)) = name_and_indices(expression) else {
            return false;
        };
        let Some(resolved) = self.layout.resolve(name) else {
            return false;
        };
        resolved.path.len() > table_path.len()
            && resolved
                .path
                .iter()
                .zip(table_path)
                .all(|(item, table)| item.name.eq_ignore_ascii_case(table))
    }

    fn if_statement(&mut self, node: &IfStatement) {
        let otherwise = self.new_label("else");
        self.gen_cond(&node.condition, &otherwise, false);
        self.statements(&node.then_statements);
        match &node.else_statements {
            Some(else_statements) => {
                let end = self.new_label("endif");
                self.emit(format!("j {end}"));
                self.label(&otherwise);
                self.statements(else_statements);
                self.label(&end);
            }
            None => self.label(&otherwise),
        }
    }

    fn perform_statement(&mut self, node: &PerformStatement) {
        match node {
            PerformStatement::ProcedureName(name, span) => self.perform(name, name, *span),
            PerformStatement::Thru {
                first, last, span, ..
            } => self.perform(first, last, *span),
            PerformStatement::Times {
                times,
                paragraph,
                span,
            } => self.perform_times(times, |this| this.perform(paragraph, paragraph, *span)),
            PerformStatement::Until {
                condition,
                paragraph,
                span,
            } => self.perform_until(condition, |this| this.perform(paragraph, paragraph, *span)),
            PerformStatement::Varying(varying) => self.perform_varying(varying),
            PerformStatement::Inline(inline) => {
                if let Some(times) = &inline.times {
                    self.perform_times(times, |this| this.statements(&inline.body));
                } else if let Some(condition) = &inline.condition {
                    self.perform_until(condition, |this| this.statements(&inline.body));
                } else {
                    self.statements(&inline.body);
                }
            }
        }
    }

    fn perform_times(&mut self, times: &Expression, body: impl FnOnce(&mut Self)) {
        let counter = self.new_word("times");
        let top = self.new_label("times_top");
        let end = self.new_label("times_end");
        let scale = self.gen_num(times);
        self.rescale(scale, 0);
        self.emit(format!("sw $v0, {counter}"));
        self.label(&top);
        self.emit(format!("lw $t0, {counter}"));
        self.emit(format!("blez $t0, {end}"));
        self.emit("addiu $t0, $t0, -1");
        self.emit(format!("sw $t0, {counter}"));
        self.loop_stack.push((top.clone(), end.clone()));
        body(self);
        self.loop_stack.pop();
        self.emit(format!("j {top}"));
        self.label(&end);
    }

    fn perform_until(&mut self, condition: &Condition, body: impl FnOnce(&mut Self)) {
        let top = self.new_label("until_top");
        let end = self.new_label("until_end");
        self.label(&top);
        self.gen_cond(condition, &end, true);
        self.loop_stack.push((top.clone(), end.clone()));
        body(self);
        self.loop_stack.pop();
        self.emit(format!("j {top}"));
        self.label(&end);
    }

    fn perform_varying(&mut self, node: &PerformVarying) {
        self.assign(&node.variable, &node.from);
        self.perform_until(&node.condition, |this| {
            match &node.paragraph {
                Some(paragraph) => this.perform(paragraph, paragraph, node.span),
                None if has_exit_perform_cycle(&node.body) => {
                    let end = this
                        .loop_stack
                        .last()
                        .expect("perform_until pushed loop")
                        .1
                        .clone();
                    let step = this.new_label("varying_step");
                    this.loop_stack.push((step.clone(), end));
                    this.statements(&node.body);
                    this.loop_stack.pop();
                    this.label(&step);
                }
                None => this.statements(&node.body),
            }
            let next = binary(node.variable.clone(), BinaryOperator::Add, node.by.clone());
            this.assign(&node.variable, &next);
        });
    }

    fn evaluate(&mut self, node: &EvaluateStatement) {
        let end = self.new_label("eval_end");
        let subjects: Vec<&Expression> = std::iter::once(&node.subject)
            .chain(&node.also_subjects)
            .collect();
        for when in &node.whens {
            let body = self.new_label("when");
            let next = self.new_label("when_next");
            for (row, choice) in when.choices.iter().enumerate() {
                let columns =
                    std::iter::once(choice).chain(when.also_choices.get(row).into_iter().flatten());
                let row_failed = self.new_label("when_row_failed");
                for (subject, choice) in subjects.iter().zip(columns) {
                    self.evaluate_column(subject, choice, &row_failed, node.span);
                }
                self.emit(format!("j {body}"));
                self.label(&row_failed);
            }
            if !when.other {
                self.emit(format!("j {next}"));
            }
            self.label(&body);
            self.statements(&when.statements);
            self.emit(format!("j {end}"));
            self.label(&next);
        }
        self.label(&end);
    }

    /// Jumps to `failed` unless `choice` matches `subject`.
    fn evaluate_column(
        &mut self,
        subject: &Expression,
        choice: &EvaluateChoice,
        failed: &str,
        span: Span,
    ) {
        let subject_false = matches!(
            subject,
            Expression::FigurativeConstant(word, _) if word == "FALSE"
        );
        match choice {
            EvaluateChoice::Any => {}
            EvaluateChoice::Condition(condition) => {
                self.gen_cond(condition, failed, subject_false);
            }
            EvaluateChoice::Value(value) => {
                let condition = relation(subject, BinaryOperator::Equal, value);
                self.gen_cond(&condition, failed, false);
            }
            EvaluateChoice::Range(low, high) => {
                let condition = Condition::And {
                    left: Box::new(relation(subject, BinaryOperator::GreaterThanOrEqual, low)),
                    right: Box::new(relation(subject, BinaryOperator::LessThanOrEqual, high)),
                    span,
                };
                self.gen_cond(&condition, failed, false);
            }
        }
    }
}

fn has_exit_perform_cycle(statements: &[Statement]) -> bool {
    statements.iter().any(|statement| match statement {
        Statement::ExitPerform { cycle: true, .. } => true,
        Statement::Perform(PerformStatement::Inline(_))
        | Statement::Perform(PerformStatement::Varying(_)) => false,
        other => nested_statements(other)
            .into_iter()
            .any(has_exit_perform_cycle),
    })
}
