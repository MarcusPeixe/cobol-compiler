//! INITIALIZE of DISPLAY data items.

use super::Generator;
use super::data::figurative_byte;
use super::expr::{Class, Place, class_of, name_and_indices};
use crate::parser::{Expression, InitializeCategory, InitializeReplacing, InitializeStatement};
use crate::semantic::{DataType, ItemLayout};
use crate::source::Span;

impl<'a> Generator<'a> {
    pub(super) fn initialize(&mut self, node: &InitializeStatement) {
        for target in &node.targets {
            let Some((name, indices)) = name_and_indices(target) else {
                self.unsupported(node.span, "INITIALIZE target");
                continue;
            };
            let Some(Place::Item(resolved)) = self.place(name) else {
                self.unsupported(node.span, "INITIALIZE target");
                continue;
            };
            let item = resolved.item();
            let repeat_target = item.occurs.is_some() && indices.len() < resolved.tables().len();
            let base = self.new_word("initialize_base");
            if self.gen_addr(name, indices, node.span).is_none() {
                continue;
            }
            self.emit(format!("sw $a0, {base}"));
            self.initialize_item(
                item,
                item.offset,
                &base,
                &mut Vec::new(),
                repeat_target,
                &node.replacing,
                node.span,
            );
        }
    }

    #[allow(clippy::too_many_arguments)]
    fn initialize_item(
        &mut self,
        item: &'a ItemLayout,
        root_offset: usize,
        base: &str,
        loops: &mut Vec<(String, usize)>,
        repeat: bool,
        replacing: &[InitializeReplacing],
        span: Span,
    ) {
        if item.name == "FILLER" {
            return;
        }
        let occurrence_loop = if repeat {
            item.occurs.map(|count| {
                let counter = self.new_word("initialize_count");
                let top = self.new_label("initialize_top");
                self.emit(format!("sw $zero, {counter}"));
                self.label(&top);
                loops.push((counter.clone(), item.element_size));
                (counter, top, count)
            })
        } else {
            None
        };
        if item.children.is_empty() {
            self.emit(format!("lw $a0, {base}"));
            let offset = item.offset - root_offset;
            if offset != 0 {
                self.emit(format!("li $t0, {offset}"));
                self.emit("addu $a0, $a0, $t0");
            }
            for (counter, stride) in loops.iter() {
                self.emit(format!("lw $t0, {counter}"));
                self.emit(format!("li $t1, {stride}"));
                self.emit("mul $t0, $t0, $t1");
                self.emit("addu $a0, $a0, $t0");
            }
            let class = class_of(item);
            let category = match class {
                Class::Plain => InitializeCategory::Numeric,
                Class::Edited => {
                    if item
                        .picture
                        .as_ref()
                        .is_some_and(|info| info.data_type == DataType::Numeric)
                    {
                        InitializeCategory::NumericEdited
                    } else {
                        InitializeCategory::AlphanumericEdited
                    }
                }
                Class::Text => {
                    if item
                        .picture
                        .as_ref()
                        .is_some_and(|info| info.data_type == DataType::Alphabetic)
                    {
                        InitializeCategory::Alphabetic
                    } else {
                        InitializeCategory::Alphanumeric
                    }
                }
            };
            if let Some(rep) = replacing.iter().find(|rep| rep.category == category) {
                match &rep.value {
                    Expression::FigurativeConstant(word, _)
                        if !(class == Class::Edited
                            && matches!(word.as_str(), "ZERO" | "ZEROS" | "ZEROES")) =>
                    {
                        self.emit(format!("li $a1, {}", item.element_size));
                        self.emit(format!("li $a2, {}", figurative_byte(word)));
                        self.emit("jal rt_fill");
                    }
                    _ if class == Class::Plain => {
                        let Some(info) = &item.picture else {
                            self.unsupported(span, "INITIALIZE of an item without a picture");
                            return;
                        };
                        self.emit("addiu $sp, $sp, -4");
                        self.emit("sw $a0, 0($sp)");
                        let scale = self.gen_num(&rep.value);
                        self.rescale(scale, info.scale as u32);
                        self.emit("move $a3, $v0");
                        self.emit("lw $a0, 0($sp)");
                        self.emit("addiu $sp, $sp, 4");
                        self.emit(format!("li $a1, {}", item.element_size));
                        self.emit(format!("li $a2, {}", usize::from(info.signed)));
                        self.emit("jal rt_num_store");
                    }
                    _ if class == Class::Edited => {
                        let Some(info) = &item.picture else {
                            self.unsupported(span, "INITIALIZE of an item without a picture");
                            return;
                        };
                        self.emit("addiu $sp, $sp, -4");
                        self.emit("sw $a0, 0($sp)");
                        let scale = self.gen_num(&rep.value);
                        self.rescale(scale, info.scale as u32);
                        self.emit("move $a2, $v0");
                        self.emit("lw $a0, 0($sp)");
                        self.emit("addiu $sp, $sp, 4");
                        let (pattern_text, digit_count) = super::wide::edit_shape(info);
                        self.edit_digits_size = self.edit_digits_size.max(digit_count);
                        let picture = self.literal(pattern_text.as_bytes());
                        self.emit(format!("la $a1, {picture}"));
                        self.emit("jal rt_edit");
                    }
                    _ => {
                        self.emit("addiu $sp, $sp, -4");
                        self.emit("sw $a0, 0($sp)");
                        if !self.gen_text(&rep.value) {
                            self.emit("addiu $sp, $sp, 4");
                            return;
                        }
                        self.emit("lw $a2, 0($sp)");
                        self.emit("addiu $sp, $sp, 4");
                        self.emit(format!("li $a3, {}", item.element_size));
                        self.emit("jal rt_copy_pad");
                    }
                }
            } else if class == Class::Edited {
                let Some(info) = &item.picture else {
                    self.unsupported(span, "INITIALIZE of an item without a picture");
                    return;
                };
                let (pattern_text, digit_count) = super::wide::edit_shape(info);
                self.edit_digits_size = self.edit_digits_size.max(digit_count);
                let picture = self.literal(pattern_text.as_bytes());
                self.emit(format!("la $a1, {picture}"));
                self.emit("li $a2, 0");
                self.emit("jal rt_edit");
            } else {
                let fill = if class == Class::Plain { b'0' } else { b' ' };
                self.emit(format!("li $a1, {}", item.element_size));
                self.emit(format!("li $a2, {fill}"));
                self.emit("jal rt_fill");
            }
        } else {
            for child in &item.children {
                self.initialize_item(child, root_offset, base, loops, true, replacing, span);
            }
        }
        if let Some((counter, top, count)) = occurrence_loop {
            loops.pop();
            self.emit(format!("lw $t0, {counter}"));
            self.emit("addiu $t0, $t0, 1");
            self.emit(format!("sw $t0, {counter}"));
            self.emit(format!("li $t1, {count}"));
            self.emit(format!("blt $t0, $t1, {top}"));
        }
    }
}
