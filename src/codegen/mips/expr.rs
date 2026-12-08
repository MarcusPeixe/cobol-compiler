//! Expressions, addresses and conditions.

use super::data::figurative_byte;
use super::{ConditionNameDef, Generator, expression_span};
use crate::parser::{BinaryOperator, ClassKind, Condition, Expression, Literal, UnaryOperator};
use crate::semantic::{DataType, ItemLayout, Resolved};
use crate::source::Span;

/// What an operand is, for choosing numeric or text semantics.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(super) enum Kind {
    Num,
    Text,
    /// Figurative constants take the type of the other operand.
    Neutral,
}

pub(super) enum Place<'a> {
    Item(Resolved<'a>),
    Index(String),
    ReturnCode,
}

/// How an elementary item is stored.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(super) enum Class {
    Plain,
    Edited,
    Text,
}

pub(super) fn class_of(item: &ItemLayout) -> Class {
    match &item.picture {
        Some(info) if info.data_type == DataType::Numeric && item.children.is_empty() => {
            if info.edited {
                Class::Edited
            } else {
                Class::Plain
            }
        }
        _ => Class::Text,
    }
}

pub(super) fn pow10(exponent: u32) -> i64 {
    10_i64.pow(exponent.min(18))
}

pub(super) fn name_and_indices(expression: &Expression) -> Option<(&str, &[Expression])> {
    match expression {
        Expression::Identifier(name, _) => Some((name, &[])),
        Expression::Subscript { name, indices, .. } => Some((name, indices)),
        _ => None,
    }
}

fn is_function(name: &str, wanted: &str) -> bool {
    name.eq_ignore_ascii_case(wanted)
}

impl<'a> Generator<'a> {
    pub(super) fn place(&self, name: &str) -> Option<Place<'a>> {
        if let Some(resolved) = self.layout.resolve(name) {
            return Some(Place::Item(resolved));
        }
        let upper = name.to_ascii_uppercase();
        if self.indexes.contains(&upper) {
            return Some(Place::Index(upper));
        }
        if upper == "RETURN-CODE" {
            return Some(Place::ReturnCode);
        }
        None
    }

    pub(super) fn kind(&self, expression: &Expression) -> Kind {
        match expression {
            Expression::NumericLiteral(..)
            | Expression::BinaryOp { .. }
            | Expression::UnaryOp { .. } => Kind::Num,
            Expression::StringLiteral(..) | Expression::RefMod { .. } => Kind::Text,
            Expression::FigurativeConstant(..) => Kind::Neutral,
            Expression::FunctionCall { name, .. } => {
                if is_function(name, "LENGTH")
                    || is_function(name, "ORD")
                    || is_function(name, "MOD")
                    || is_function(name, "INTEGER-OF-DATE")
                {
                    Kind::Num
                } else {
                    Kind::Text
                }
            }
            Expression::Identifier(name, _) | Expression::Subscript { name, .. } => {
                match self.place(name) {
                    Some(Place::Item(resolved)) if class_of(resolved.item()) == Class::Plain => {
                        Kind::Num
                    }
                    Some(Place::Index(_) | Place::ReturnCode) => Kind::Num,
                    _ => Kind::Text,
                }
            }
        }
    }

    /// Emits code leaving the address of a data item in `$a0`.
    pub(super) fn gen_addr(
        &mut self,
        name: &str,
        indices: &[Expression],
        span: Span,
    ) -> Option<&'a ItemLayout> {
        let Some(Place::Item(resolved)) = self.place(name) else {
            self.unsupported(span, &format!("data reference {name}"));
            return None;
        };
        let base = if resolved.linkage.is_some() {
            None
        } else if let Some(file) = resolved.file {
            let Some(number) = self.layout.files.iter().position(|item| item.name == file) else {
                self.unsupported(span, &format!("missing layout for file {file}"));
                return None;
            };
            Some(self.file_sym("buf", number))
        } else {
            Some(self.sym("ws"))
        };
        let item = resolved.item();
        let mut offset = item.offset as i64;
        let mut dynamic = 0;
        for (position, table) in resolved.tables().into_iter().enumerate() {
            let stride = table.element_size as i64;
            match indices.get(position) {
                None => {}
                Some(Expression::NumericLiteral(text, _)) if text.parse::<i64>().is_ok() => {
                    offset += (text.parse::<i64>().unwrap_or(1) - 1) * stride;
                }
                Some(index) => {
                    self.gen_num(index);
                    self.emit("addiu $v0, $v0, -1");
                    self.emit(format!("li $t0, {stride}"));
                    self.emit("mul $v0, $v0, $t0");
                    self.push_v0();
                    dynamic += 1;
                }
            }
        }
        match (resolved.linkage, base) {
            (Some(linkage_index), _) => {
                self.emit(format!("lw $a0, {}", self.lnk_label(linkage_index)));
                if offset != 0 {
                    if (i64::from(i16::MIN)..=i64::from(i16::MAX)).contains(&offset) {
                        self.emit(format!("addiu $a0, $a0, {offset}"));
                    } else {
                        self.emit(format!("li $t0, {offset}"));
                        self.emit("addu $a0, $a0, $t0");
                    }
                }
            }
            (None, Some(base)) => {
                if offset == 0 {
                    self.emit(format!("la $a0, {base}"));
                } else {
                    self.emit(format!("la $a0, {base}+{offset}"));
                }
            }
            (None, None) => unreachable!("resolved item without linkage must have static base"),
        }
        for _ in 0..dynamic {
            self.pop("$t0");
            self.emit("addu $a0, $a0, $t0");
        }
        Some(item)
    }

    pub(super) fn rescale(&mut self, from: u32, to: u32) {
        if to > from {
            self.emit(format!("li $t0, {}", pow10(to - from)));
            self.emit("mul $v0, $v0, $t0");
        } else if to < from {
            let divisor = pow10(from - to);
            if self.rounded && divisor >= 2 {
                let half = divisor / 2;
                let neg = self.new_label("rnd_neg");
                let done = self.new_label("rnd_done");
                self.emit(format!("bltz $v0, {neg}"));
                self.emit(format!("li $t0, {half}"));
                self.emit("addu $v0, $v0, $t0");
                self.emit(format!("j {done}"));
                self.label(&neg);
                self.emit(format!("li $t0, {half}"));
                self.emit("subu $v0, $v0, $t0");
                self.label(&done);
            }
            self.emit(format!("li $t0, {divisor}"));
            self.emit("div $v0, $t0");
            self.emit("mflo $v0");
        }
    }

    /// Emits code leaving a scaled integer in `$v0`; returns its scale.
    pub(super) fn gen_num(&mut self, expression: &Expression) -> u32 {
        match expression {
            Expression::NumericLiteral(text, span) => {
                let (int_part, frac_part) = text.split_once('.').unwrap_or((text, ""));
                let digits = format!("{int_part}{frac_part}");
                match digits.parse::<i32>() {
                    Ok(value) => self.emit(format!("li $v0, {value}")),
                    Err(_) => {
                        self.unsupported(*span, &format!("numeric literal {text} (over 9 digits)"));
                    }
                }
                frac_part.len() as u32
            }
            Expression::FigurativeConstant(word, span) => {
                if matches!(word.as_str(), "ZERO" | "ZEROS" | "ZEROES") {
                    self.emit("li $v0, 0");
                } else {
                    self.unsupported(*span, &format!("{word} in a numeric context"));
                }
                0
            }
            Expression::Identifier(name, span) | Expression::Subscript { name, span, .. } => {
                let indices = name_and_indices(expression).map_or(&[][..], |(_, i)| i);
                match self.place(name) {
                    Some(Place::Index(index)) => {
                        self.emit(format!("lw $v0, {}", self.index_label(&index)));
                        return 0;
                    }
                    Some(Place::ReturnCode) => {
                        self.needs_return_code = true;
                        self.emit("lw $v0, return_code");
                        return 0;
                    }
                    _ => {}
                }
                let Some(item) = self.gen_addr(name, indices, *span) else {
                    return 0;
                };
                if class_of(item) != Class::Plain {
                    self.unsupported(*span, &format!("non-numeric item {name} in arithmetic"));
                    return 0;
                }
                if item.picture.as_ref().is_some_and(|info| info.digits > 9) {
                    self.unsupported(*span, &format!("wide numeric item {name} in arithmetic"));
                    return 0;
                }
                let info = item.picture.as_ref().map_or(0, |info| info.scale);
                self.emit(format!("li $a1, {}", item.element_size));
                self.emit("jal rt_num_load");
                info as u32
            }
            Expression::UnaryOp { op, operand, .. } => {
                let scale = self.gen_num(operand);
                if *op == UnaryOperator::Minus {
                    self.emit("negu $v0, $v0");
                }
                scale
            }
            Expression::BinaryOp {
                left,
                op,
                right,
                span,
            } => self.gen_binary(left, *op, right, *span),
            Expression::FunctionCall {
                name,
                arguments,
                span,
            } if is_function(name, "LENGTH") && arguments.len() == 1 => {
                if let Some((target, _)) = name_and_indices(&arguments[0])
                    && let Some(Place::Item(resolved)) = self.place(target)
                {
                    self.emit(format!("li $v0, {}", resolved.item().element_size));
                    return 0;
                }
                self.unsupported(*span, "FUNCTION LENGTH of this argument");
                0
            }
            Expression::FunctionCall {
                name,
                arguments,
                span,
            } if is_function(name, "ORD") && arguments.len() == 1 => {
                if self.gen_text(&arguments[0]) {
                    self.emit("lbu $v0, 0($a0)");
                    self.emit("addiu $v0, $v0, 1");
                } else {
                    self.unsupported(*span, "FUNCTION ORD of this argument");
                }
                0
            }
            Expression::FunctionCall {
                name,
                arguments,
                span,
            } if is_function(name, "MOD") && arguments.len() == 2 => {
                let left_scale = self.gen_num(&arguments[0]);
                self.rescale(left_scale, 0);
                self.push_v0();
                let right_scale = self.gen_num(&arguments[1]);
                self.rescale(right_scale, 0);
                self.pop("$t0");
                let ok = self.new_label("mod_ok");
                let done = self.new_label("mod_done");
                self.emit(format!("bnez $v0, {ok}"));
                self.emit("li $t1, 1");
                self.emit("sw $t1, size_err");
                self.emit("li $v0, 0");
                self.emit(format!("j {done}"));
                self.label(&ok);
                self.emit("div $t0, $v0");
                self.emit("mfhi $t1");
                self.emit(format!("beqz $t1, {done}_set"));
                self.emit("xor $t2, $t1, $v0");
                self.emit(format!("bgez $t2, {done}_set"));
                self.emit("addu $t1, $t1, $v0");
                self.label(&format!("{done}_set"));
                self.emit("move $v0, $t1");
                self.label(&done);
                let _ = span;
                0
            }
            Expression::FunctionCall {
                name,
                arguments,
                span,
            } if is_function(name, "INTEGER-OF-DATE") && arguments.len() == 1 => {
                self.needs_int_of_date = true;
                let scale = self.gen_num(&arguments[0]);
                self.rescale(scale, 0);
                self.emit("move $a0, $v0");
                self.emit("jal rt_int_of_date");
                let _ = span;
                0
            }
            other => {
                self.unsupported(expression_span(other), "this expression in arithmetic");
                0
            }
        }
    }

    fn gen_binary(
        &mut self,
        left: &Expression,
        op: BinaryOperator,
        right: &Expression,
        span: Span,
    ) -> u32 {
        if !matches!(
            op,
            BinaryOperator::Add
                | BinaryOperator::Subtract
                | BinaryOperator::Multiply
                | BinaryOperator::Divide
                | BinaryOperator::Power
        ) {
            self.unsupported(span, "a comparison used as a number");
            return 0;
        }
        let left_scale = self.gen_num(left);
        self.push_v0();
        let right_scale = self.gen_num(right);
        match op {
            BinaryOperator::Add | BinaryOperator::Subtract => {
                self.pop("$t0");
                let scale = left_scale.max(right_scale);
                if left_scale < scale {
                    self.emit(format!("li $t1, {}", pow10(scale - left_scale)));
                    self.emit("mul $t0, $t0, $t1");
                }
                if right_scale < scale {
                    self.emit(format!("li $t1, {}", pow10(scale - right_scale)));
                    self.emit("mul $v0, $v0, $t1");
                }
                let mnemonic = if op == BinaryOperator::Add {
                    "addu"
                } else {
                    "subu"
                };
                self.emit(format!("{mnemonic} $v0, $t0, $v0"));
                scale
            }
            BinaryOperator::Multiply => {
                self.pop("$t0");
                self.emit("mul $v0, $t0, $v0");
                left_scale + right_scale
            }
            BinaryOperator::Divide => {
                let scale = left_scale.max(self.div_scale);
                let shift = scale - left_scale + right_scale;
                let done = self.new_label("div_done");
                let ok = self.new_label("div_ok");
                self.emit("move $t1, $v0");
                self.pop("$t0");
                self.emit(format!("bnez $t1, {ok}"));
                self.emit("li $t2, 1");
                self.emit("sw $t2, size_err");
                self.emit("li $v0, 0");
                self.emit(format!("j {done}"));
                self.label(&ok);
                if shift > 0 {
                    self.emit(format!("li $t2, {}", pow10(shift)));
                    self.emit("mul $t0, $t0, $t2");
                }
                self.emit("div $t0, $t1");
                self.emit("mflo $v0");
                self.label(&done);
                scale
            }
            _ => {
                // The exponent is truncated to an integer.
                self.rescale(right_scale, 0);
                self.emit("move $a1, $v0");
                self.pop("$a0");
                self.emit(format!("li $a2, {}", pow10(left_scale)));
                self.emit("jal rt_pow");
                left_scale
            }
        }
    }

    /// Emits code leaving the address in `$a0` and the length in `$a1`.
    /// Returns `false` after reporting an unsupported operand.
    pub(super) fn gen_text(&mut self, expression: &Expression) -> bool {
        match expression {
            Expression::StringLiteral(text, _) | Expression::NumericLiteral(text, _) => {
                let label = self.literal(text.as_bytes());
                self.emit(format!("la $a0, {label}"));
                self.emit(format!("li $a1, {}", text.len()));
                true
            }
            Expression::FigurativeConstant(word, _) => {
                let label = self.literal(&[figurative_byte(word)]);
                self.emit(format!("la $a0, {label}"));
                self.emit("li $a1, 1");
                true
            }
            Expression::Identifier(name, span) | Expression::Subscript { name, span, .. } => {
                let indices = name_and_indices(expression).map_or(&[][..], |(_, i)| i);
                let Some(item) = self.gen_addr(name, indices, *span) else {
                    return false;
                };
                self.emit(format!("li $a1, {}", item.element_size));
                true
            }
            Expression::RefMod {
                name,
                start,
                length,
                span,
                ..
            } => self.gen_refmod(name, start, length.as_deref(), *span),
            Expression::FunctionCall {
                name,
                arguments,
                span,
            } => self.gen_text_function(name, arguments, *span),
            other => {
                self.unsupported(expression_span(other), "this expression as text");
                false
            }
        }
    }

    fn gen_refmod(
        &mut self,
        name: &str,
        start: &Expression,
        length: Option<&Expression>,
        span: Span,
    ) -> bool {
        let Some(item) = self.gen_addr(name, &[], span) else {
            return false;
        };
        let size = item.element_size;
        self.emit("addiu $sp, $sp, -4");
        self.emit("sw $a0, 0($sp)");
        self.gen_num(start);
        self.emit("addiu $v0, $v0, -1");
        self.push_v0();
        match length {
            Some(length) => {
                self.gen_num(length);
                self.emit("move $a1, $v0");
                self.pop("$t1");
            }
            None => {
                self.pop("$t1");
                self.emit(format!("li $a1, {size}"));
                self.emit("subu $a1, $a1, $t1");
            }
        }
        self.pop("$t0");
        self.emit("addu $a0, $t0, $t1");
        true
    }

    fn gen_text_function(&mut self, name: &str, arguments: &[Expression], span: Span) -> bool {
        if is_function(name, "REVERSE") && arguments.len() == 1 {
            if !self.gen_text(&arguments[0]) {
                return false;
            }
            let top = self.new_label("rev_l");
            let done = self.new_label("rev_d");
            self.emit("move $t0, $a0");
            self.emit("la $t1, fn_buf");
            self.emit("move $t2, $a1");
            self.emit("addu $t0, $t0, $a1");
            self.label(&top);
            self.emit(format!("beqz $t2, {done}"));
            self.emit("addiu $t0, $t0, -1");
            self.emit("lbu $t3, 0($t0)");
            self.emit("sb $t3, 0($t1)");
            self.emit("addiu $t1, $t1, 1");
            self.emit("addiu $t2, $t2, -1");
            self.emit(format!("j {top}"));
            self.label(&done);
            self.emit("la $a0, fn_buf");
            return true;
        }
        let upper = is_function(name, "UPPER-CASE");
        if !(upper || is_function(name, "LOWER-CASE")) || arguments.len() != 1 {
            self.unsupported(span, &format!("FUNCTION {name}"));
            return false;
        }
        if !self.gen_text(&arguments[0]) {
            return false;
        }
        self.emit("addiu $sp, $sp, -4");
        self.emit("sw $a1, 0($sp)");
        self.emit("move $a3, $a1");
        self.emit("la $a2, fn_buf");
        self.emit("jal rt_copy_pad");
        self.pop("$a1");
        self.emit("la $a0, fn_buf");
        self.emit(format!("li $a2, {}", u8::from(upper)));
        self.emit("jal rt_case");
        self.emit("la $a0, fn_buf");
        true
    }

    /// Stores the scaled integer in `$v0` (of scale `scale`) into `target`.
    pub(super) fn store_num(&mut self, target: &Expression, scale: u32) {
        let Some((name, indices)) = name_and_indices(target) else {
            self.unsupported(expression_span(target), "this assignment target");
            return;
        };
        let span = expression_span(target);
        match self.place(name) {
            Some(Place::Index(index)) => {
                self.rescale(scale, 0);
                self.emit(format!("sw $v0, {}", self.index_label(&index)));
                return;
            }
            Some(Place::ReturnCode) => {
                self.needs_return_code = true;
                self.rescale(scale, 0);
                self.emit("sw $v0, return_code");
                return;
            }
            _ => {}
        }
        let Some(Place::Item(resolved)) = self.place(name) else {
            self.unsupported(span, &format!("data reference {name}"));
            return;
        };
        let item = resolved.item();
        let class = class_of(item);
        let Some(info) = item.picture.clone().filter(|_| class != Class::Text) else {
            self.unsupported(span, &format!("numeric store into non-numeric item {name}"));
            return;
        };
        self.rescale(scale, info.scale as u32);
        self.push_v0();
        if self.gen_addr(name, indices, span).is_none() {
            self.pop("$t0");
            return;
        }
        let skip = self.new_label("skip");
        if class == Class::Edited {
            let (pattern_text, digit_count) = super::wide::edit_shape(&info);
            self.edit_digits_size = self.edit_digits_size.max(digit_count);
            self.pop("$a2");
            let pattern = self.literal(pattern_text.as_bytes());
            self.emit(format!("la $a1, {pattern}"));
            self.emit("jal rt_edit");
            return;
        }
        self.pop("$a3");
        self.emit(format!("li $a1, {}", item.element_size));
        self.emit(format!("li $a2, {}", u8::from(info.signed)));
        if self.guard {
            self.emit("lw $t0, size_err");
            self.emit(format!("bnez $t0, {skip}"));
        }
        if self.size_check {
            let fits = self.new_label("fits");
            self.emit("jal rt_fits");
            self.emit(format!("bnez $v0, {fits}"));
            self.emit("li $t0, 1");
            self.emit("sw $t0, size_err");
            self.emit(format!("j {skip}"));
            self.label(&fits);
        }
        self.emit("jal rt_num_store");
        self.label(&skip);
    }

    /// Jumps to `label` when `condition` evaluates to `jump_if`; falls through otherwise.
    pub(super) fn gen_cond(&mut self, condition: &Condition, label: &str, jump_if: bool) {
        match condition {
            Condition::Not { condition, .. } => self.gen_cond(condition, label, !jump_if),
            Condition::And { left, right, .. } | Condition::Or { left, right, .. } => {
                let is_and = matches!(condition, Condition::And { .. });
                if is_and != jump_if {
                    // AND jumping on false, OR jumping on true: either side decides.
                    self.gen_cond(left, label, jump_if);
                    self.gen_cond(right, label, jump_if);
                } else {
                    let skip = self.new_label("cond");
                    self.gen_cond(left, &skip, !jump_if);
                    self.gen_cond(right, label, jump_if);
                    self.label(&skip);
                }
            }
            Condition::Relation {
                left,
                op,
                right,
                span,
            } => self.gen_relation(left, *op, right, label, jump_if, *span),
            Condition::ConditionName {
                name,
                indices,
                span,
            } => match self.expand_condition_name(name, indices, *span) {
                Some(expanded) => self.gen_cond(&expanded, label, jump_if),
                None => self.unsupported(*span, &format!("condition-name {name}")),
            },
            Condition::Class {
                operand,
                class,
                negated,
                ..
            } => self.gen_class(operand, *class, *negated, label, jump_if),
        }
    }

    pub(super) fn resolve_condition_name_def(&self, name: &str) -> Option<&ConditionNameDef<'a>> {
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

    /// Rewrites a level-88 condition-name as relations on its conditional variable.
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

    fn gen_relation(
        &mut self,
        left: &Expression,
        op: BinaryOperator,
        right: &Expression,
        label: &str,
        jump_if: bool,
        span: Span,
    ) {
        if self.kind(left) != Kind::Text
            && self.kind(right) != Kind::Text
            && self.wide_relation(left, op, right, label, jump_if, span)
        {
            return;
        }
        let op = if jump_if { op } else { negate(op) };
        let text = self.kind(left) == Kind::Text || self.kind(right) == Kind::Text;
        if text {
            if !self.gen_text(left) {
                return;
            }
            self.emit("addiu $sp, $sp, -8");
            self.emit("sw $a0, 0($sp)");
            self.emit("sw $a1, 4($sp)");
            if !self.gen_text(right) {
                return;
            }
            self.emit("move $a2, $a0");
            self.emit("move $a3, $a1");
            self.emit("lw $a0, 0($sp)");
            self.emit("lw $a1, 4($sp)");
            self.emit("addiu $sp, $sp, 8");
            self.emit("jal rt_cmp");
            let branch = match op {
                BinaryOperator::Equal => "beqz",
                BinaryOperator::NotEqual => "bnez",
                BinaryOperator::LessThan => "bltz",
                BinaryOperator::LessThanOrEqual => "blez",
                BinaryOperator::GreaterThan => "bgtz",
                BinaryOperator::GreaterThanOrEqual => "bgez",
                _ => {
                    self.unsupported(span, "this operator in a condition");
                    return;
                }
            };
            self.emit(format!("{branch} $v0, {label}"));
            return;
        }
        let left_scale = self.gen_num(left);
        self.push_v0();
        let right_scale = self.gen_num(right);
        self.pop("$t0");
        let scale = left_scale.max(right_scale);
        if left_scale < scale {
            self.emit(format!("li $t1, {}", pow10(scale - left_scale)));
            self.emit("mul $t0, $t0, $t1");
        }
        if right_scale < scale {
            self.emit(format!("li $t1, {}", pow10(scale - right_scale)));
            self.emit("mul $v0, $v0, $t1");
        }
        let branch = match op {
            BinaryOperator::Equal => "beq",
            BinaryOperator::NotEqual => "bne",
            BinaryOperator::LessThan => "blt",
            BinaryOperator::LessThanOrEqual => "ble",
            BinaryOperator::GreaterThan => "bgt",
            BinaryOperator::GreaterThanOrEqual => "bge",
            _ => {
                self.unsupported(span, "this operator in a condition");
                return;
            }
        };
        self.emit(format!("{branch} $t0, $v0, {label}"));
    }

    fn gen_class(
        &mut self,
        operand: &Expression,
        class: ClassKind,
        negated: bool,
        label: &str,
        jump_if: bool,
    ) {
        let want_true = if negated { !jump_if } else { jump_if };
        if !self.gen_text(operand) {
            return;
        }
        let allow_overpunch = class == ClassKind::Numeric
            && name_and_indices(operand)
                .and_then(|(name, _)| self.place(name))
                .is_some_and(|place| {
                    matches!(
                        place,
                        Place::Item(resolved)
                            if resolved.item().picture.as_ref().is_some_and(|pic| {
                                pic.signed && !pic.edited && pic.data_type == DataType::Numeric
                            })
                    )
                });
        let loop_top = self.new_label("cls_l");
        let loop_next = self.new_label("cls_n");
        let done = self.new_label("cls_d");
        let fail_target = if want_true { done.as_str() } else { label };
        let pass_target = if want_true { label } else { done.as_str() };
        self.emit(format!("beqz $a1, {fail_target}"));
        self.emit("move $t0, $a0");
        self.emit("addu $t1, $a0, $a1");
        self.label(&loop_top);
        self.emit(format!("beq $t0, $t1, {pass_target}"));
        self.emit("lbu $t2, 0($t0)");
        match class {
            ClassKind::Numeric => {
                if allow_overpunch {
                    let overpunch = self.new_label("cls_op");
                    self.emit("li $t3, 48");
                    self.emit(format!("blt $t2, $t3, {fail_target}"));
                    self.emit("li $t3, 57");
                    self.emit(format!("ble $t2, $t3, {loop_next}"));
                    self.label(&overpunch);
                    self.emit("addiu $t4, $t1, -1");
                    self.emit(format!("bne $t0, $t4, {fail_target}"));
                    self.emit("li $t3, 0x70");
                    self.emit(format!("blt $t2, $t3, {fail_target}"));
                    self.emit("li $t3, 0x79");
                    self.emit(format!("bgt $t2, $t3, {fail_target}"));
                } else {
                    self.emit("li $t3, 48");
                    self.emit(format!("blt $t2, $t3, {fail_target}"));
                    self.emit("li $t3, 57");
                    self.emit(format!("bgt $t2, $t3, {fail_target}"));
                }
            }
            ClassKind::Alphabetic => {
                self.emit("li $t3, 32");
                self.emit(format!("beq $t2, $t3, {loop_next}"));
                self.emit("li $t3, 65");
                self.emit(format!("blt $t2, $t3, {fail_target}"));
                self.emit("li $t3, 90");
                self.emit(format!("ble $t2, $t3, {loop_next}"));
                self.emit("li $t3, 97");
                self.emit(format!("blt $t2, $t3, {fail_target}"));
                self.emit("li $t3, 122");
                self.emit(format!("bgt $t2, $t3, {fail_target}"));
            }
            ClassKind::AlphabeticUpper => {
                self.emit("li $t3, 32");
                self.emit(format!("beq $t2, $t3, {loop_next}"));
                self.emit("li $t3, 65");
                self.emit(format!("blt $t2, $t3, {fail_target}"));
                self.emit("li $t3, 90");
                self.emit(format!("bgt $t2, $t3, {fail_target}"));
            }
            ClassKind::AlphabeticLower => {
                self.emit("li $t3, 32");
                self.emit(format!("beq $t2, $t3, {loop_next}"));
                self.emit("li $t3, 97");
                self.emit(format!("blt $t2, $t3, {fail_target}"));
                self.emit("li $t3, 122");
                self.emit(format!("bgt $t2, $t3, {fail_target}"));
            }
        }
        self.label(&loop_next);
        self.emit("addiu $t0, $t0, 1");
        self.emit(format!("j {loop_top}"));
        self.label(&done);
    }
}

pub(super) fn literal_expression(literal: &Literal) -> Expression {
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

fn negate(op: BinaryOperator) -> BinaryOperator {
    match op {
        BinaryOperator::Equal => BinaryOperator::NotEqual,
        BinaryOperator::NotEqual => BinaryOperator::Equal,
        BinaryOperator::LessThan => BinaryOperator::GreaterThanOrEqual,
        BinaryOperator::LessThanOrEqual => BinaryOperator::GreaterThan,
        BinaryOperator::GreaterThan => BinaryOperator::LessThanOrEqual,
        BinaryOperator::GreaterThanOrEqual => BinaryOperator::LessThan,
        other => other,
    }
}
