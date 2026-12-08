//! STRING and UNSTRING code generation.
//!
//! Operands are evaluated into static words up front; the 1-based pointer
//! lives in a word while the statement runs and is stored back at the end.

use super::Generator;
use super::expr::Class;
use crate::parser::{Expression, Statement, StringStatement, UnstringStatement};

impl Generator<'_> {
    /// Leaves the integer value of `expression` in `$v0`.
    fn load_integer(&mut self, expression: &Expression) {
        let scale = self.gen_num(expression);
        self.rescale(scale, 0);
    }

    /// Initializes `pointer` from the POINTER phrase, or to 1.
    fn init_pointer(&mut self, phrase: Option<&Expression>, pointer: &str) {
        match phrase {
            Some(expression) => self.load_integer(expression),
            None => self.emit("li $v0, 1"),
        }
        self.emit(format!("sw $v0, {pointer}"));
    }

    fn store_pointer(&mut self, phrase: Option<&Expression>, pointer: &str) {
        if let Some(expression) = phrase {
            self.emit(format!("lw $v0, {pointer}"));
            self.store_num(expression, 0);
        }
    }

    /// Moves the `len` bytes at `addr` (both data words) to `target`, using
    /// alphanumeric or numeric MOVE rules depending on the target.
    fn store_bytes(&mut self, target: &Expression, addr: &str, len: &str) {
        let load = |this: &mut Self| {
            this.emit(format!("lw $a0, {addr}"));
            this.emit(format!("lw $a1, {len}"));
            true
        };
        if self.target_class(target) == Some(Some(Class::Text)) {
            if self.gen_text(target) {
                self.emit("move $a2, $a0");
                self.emit("move $a3, $a1");
                load(self);
                self.emit("jal rt_copy_pad");
            }
        } else if !self.move_bytes_to_numeric(target, load) {
            self.unsupported(super::expression_span(target), "this UNSTRING target");
        }
    }

    fn overflow_handlers(&mut self, flag: &str, on: &[Statement], not_on: &[Statement]) {
        if on.is_empty() && not_on.is_empty() {
            return;
        }
        let otherwise = self.new_label("overflow_not");
        let end = self.new_label("overflow_end");
        self.emit(format!("lw $t0, {flag}"));
        self.emit(format!("beqz $t0, {otherwise}"));
        self.statements(on);
        self.emit(format!("j {end}"));
        self.label(&otherwise);
        self.statements(not_on);
        self.label(&end);
    }

    pub(super) fn string(&mut self, node: &StringStatement) {
        self.needs_string = true;
        let target_addr = self.new_word("string_target");
        let target_len = self.new_word("string_target_len");
        let pointer = self.new_word("string_pointer");
        let overflow = self.new_word("string_overflow");
        let source_addr = self.new_word("string_source");
        let source_len = self.new_word("string_source_len");
        let overflowed = self.new_label("string_overflow_set");
        let done = self.new_label("string_done");

        if !self.gen_text(&node.target) {
            return;
        }
        self.emit(format!("sw $a0, {target_addr}"));
        self.emit(format!("sw $a1, {target_len}"));
        self.init_pointer(node.pointer.as_ref(), &pointer);
        self.emit(format!("sw $zero, {overflow}"));
        self.emit(format!("lw $t0, {pointer}"));
        self.emit(format!("lw $t1, {target_len}"));
        self.emit(format!("blez $t0, {overflowed}"));
        self.emit(format!("bgt $t0, $t1, {overflowed}"));

        for source in &node.sources {
            for operand in &source.operands {
                if !self.gen_text(operand) {
                    continue;
                }
                self.emit(format!("sw $a0, {source_addr}"));
                self.emit(format!("sw $a1, {source_len}"));
                if let Some(delimiter) = &source.delimiter
                    && self.gen_text(delimiter)
                {
                    self.needs_inspect = true;
                    let missing = self.new_label("string_no_delimiter");
                    self.emit("move $a2, $a0");
                    self.emit("move $a3, $a1");
                    self.emit(format!("lw $a0, {source_addr}"));
                    self.emit(format!("lw $a1, {source_len}"));
                    self.emit("jal rt_inspect_find");
                    self.emit(format!("bltz $v0, {missing}"));
                    self.emit(format!("sw $v0, {source_len}"));
                    self.label(&missing);
                }
                self.emit(format!("lw $a0, {source_addr}"));
                self.emit(format!("lw $a1, {source_len}"));
                self.emit(format!("lw $a2, {target_addr}"));
                self.emit(format!("lw $a3, {target_len}"));
                self.emit(format!("lw $v1, {pointer}"));
                self.emit("jal rt_string_put");
                self.emit(format!("sw $v1, {pointer}"));
                self.emit(format!("bnez $v0, {overflowed}"));
            }
        }
        self.emit(format!("j {done}"));
        self.label(&overflowed);
        self.emit("li $t0, 1");
        self.emit(format!("sw $t0, {overflow}"));
        self.label(&done);
        self.store_pointer(node.pointer.as_ref(), &pointer);
        self.overflow_handlers(&overflow, &node.on_overflow, &node.not_on_overflow);
    }

    pub(super) fn unstring(&mut self, node: &UnstringStatement) {
        self.needs_string = true;
        self.needs_inspect = true;
        let source_addr = self.new_word("unstring_source");
        let source_len = self.new_word("unstring_source_len");
        let pointer = self.new_word("unstring_pointer");
        let overflow = self.new_word("unstring_overflow");
        let count = self.new_word("unstring_count");
        let rest_addr = self.new_word("unstring_rest");
        let rest_len = self.new_word("unstring_rest_len");
        let field_len = self.new_word("unstring_field_len");
        let skip_len = self.new_word("unstring_skip_len");
        let delimiter_addr = self.new_word("unstring_delimiter");
        let delimiter_len = self.new_word("unstring_delimiter_len");
        let targets_done = self.new_label("unstring_targets_done");
        let overflowed = self.new_label("unstring_overflow_set");
        let done = self.new_label("unstring_done");

        if !self.gen_text(&node.source) {
            return;
        }
        self.emit(format!("sw $a0, {source_addr}"));
        self.emit(format!("sw $a1, {source_len}"));
        self.init_pointer(node.pointer.as_ref(), &pointer);
        self.emit(format!("sw $zero, {overflow}"));
        self.emit(format!("sw $zero, {count}"));
        self.emit(format!("lw $t0, {pointer}"));
        self.emit(format!("lw $t1, {source_len}"));
        self.emit(format!("blez $t0, {overflowed}"));
        self.emit(format!("bgt $t0, $t1, {overflowed}"));

        for target in &node.targets {
            self.emit(format!("lw $t0, {pointer}"));
            self.emit(format!("lw $t1, {source_len}"));
            self.emit(format!("bgt $t0, $t1, {targets_done}"));
            self.emit(format!("lw $t2, {source_addr}"));
            self.emit("addu $t2, $t2, $t0");
            self.emit("addiu $t2, $t2, -1");
            self.emit(format!("sw $t2, {rest_addr}"));
            self.emit("subu $t1, $t1, $t0");
            self.emit("addiu $t1, $t1, 1");
            self.emit(format!("sw $t1, {rest_len}"));
            self.emit(format!("sw $t1, {field_len}"));
            self.emit(format!("sw $zero, {skip_len}"));
            self.emit(format!("sw $t2, {delimiter_addr}"));
            self.emit(format!("sw $zero, {delimiter_len}"));

            // The earliest match wins; on a tie the first delimiter listed does.
            for delimiter in &node.delimiters {
                if !self.gen_text(&delimiter.expression) {
                    continue;
                }
                let next = self.new_label("unstring_next_delimiter");
                self.emit("move $a2, $a0");
                self.emit("move $a3, $a1");
                self.emit(format!("lw $a0, {rest_addr}"));
                self.emit(format!("lw $a1, {rest_len}"));
                self.emit("jal rt_inspect_find");
                self.emit(format!("bltz $v0, {next}"));
                self.emit(format!("lw $t0, {field_len}"));
                self.emit(format!("bge $v0, $t0, {next}"));
                self.emit(format!("sw $v0, {field_len}"));
                self.emit(format!("sw $a2, {delimiter_addr}"));
                self.emit(format!("sw $a3, {delimiter_len}"));
                if delimiter.all {
                    self.emit(format!("lw $a0, {rest_addr}"));
                    self.emit("addu $a0, $a0, $v0");
                    self.emit(format!("lw $a1, {rest_len}"));
                    self.emit("subu $a1, $a1, $v0");
                    self.emit("jal rt_delim_run");
                    self.emit(format!("sw $v0, {skip_len}"));
                } else {
                    self.emit(format!("sw $a3, {skip_len}"));
                }
                self.label(&next);
            }

            self.store_bytes(&target.expression, &rest_addr, &field_len);
            if let Some(delimiter_into) = &target.delimiter_into {
                self.store_bytes(delimiter_into, &delimiter_addr, &delimiter_len);
            }
            if let Some(count_into) = &target.count_into {
                self.emit(format!("lw $v0, {field_len}"));
                self.store_num(count_into, 0);
            }
            self.emit(format!("lw $t0, {pointer}"));
            self.emit(format!("lw $t1, {field_len}"));
            self.emit("addu $t0, $t0, $t1");
            self.emit(format!("lw $t1, {skip_len}"));
            self.emit("addu $t0, $t0, $t1");
            self.emit(format!("sw $t0, {pointer}"));
            self.emit(format!("lw $t0, {count}"));
            self.emit("addiu $t0, $t0, 1");
            self.emit(format!("sw $t0, {count}"));
        }

        // Unexamined characters after the last target are an overflow.
        self.label(&targets_done);
        self.emit(format!("lw $t0, {pointer}"));
        self.emit(format!("lw $t1, {source_len}"));
        self.emit(format!("bgt $t0, $t1, {done}"));
        self.label(&overflowed);
        self.emit("li $t0, 1");
        self.emit(format!("sw $t0, {overflow}"));
        self.label(&done);
        self.store_pointer(node.pointer.as_ref(), &pointer);
        if let Some(tallying) = &node.tallying {
            self.emit(format!("lw $v0, {count}"));
            self.push_v0();
            let scale = self.gen_num(tallying);
            self.rescale(scale, 0);
            self.pop("$t0");
            self.emit("addu $v0, $v0, $t0");
            self.store_num(tallying, 0);
        }
        self.overflow_handlers(&overflow, &node.on_overflow, &node.not_on_overflow);
    }
}

pub(super) const RUNTIME: &str = r#"
# rt_string_put: copies $a1 bytes from $a0 into the $a3-byte field at $a2,
# starting at 1-based position $v1. Returns the next position in $v1 and
# $v0 = 1 when the field fills before the source is exhausted.
rt_string_put:
    li $v0, 0
rt_string_put_l:
    beqz $a1, rt_string_put_d
    bgt $v1, $a3, rt_string_put_o
    addu $t0, $a2, $v1
    lbu $t1, 0($a0)
    sb $t1, -1($t0)
    addiu $a0, $a0, 1
    addiu $a1, $a1, -1
    addiu $v1, $v1, 1
    j rt_string_put_l
rt_string_put_o:
    li $v0, 1
rt_string_put_d:
    jr $ra

# rt_delim_run: $a0/$a1 is text starting at a delimiter match and $a2/$a3
# the delimiter. Returns in $v0 the length of its consecutive repetitions.
rt_delim_run:
    li $v0, 0
    beqz $a3, rt_delim_run_d
rt_delim_run_next:
    subu $t0, $a1, $v0
    blt $t0, $a3, rt_delim_run_d
    li $t1, 0
rt_delim_run_cmp:
    beq $t1, $a3, rt_delim_run_hit
    addu $t2, $a0, $v0
    addu $t2, $t2, $t1
    lbu $t3, 0($t2)
    addu $t2, $a2, $t1
    lbu $t4, 0($t2)
    bne $t3, $t4, rt_delim_run_d
    addiu $t1, $t1, 1
    j rt_delim_run_cmp
rt_delim_run_hit:
    addu $v0, $v0, $a3
    j rt_delim_run_next
rt_delim_run_d:
    jr $ra
"#;
