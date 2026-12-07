//! Random and dynamic relative files stored as ordered in-memory records.

use super::Generator;
use super::expr::{Place, name_and_indices};
use crate::parser::{
    BinaryOperator, CloseStatement, Expression, ReadStatement, StartStatement, WriteStatement,
};
use crate::source::Span;

impl Generator<'_> {
    pub(super) fn relative_random(&self, name: &str) -> bool {
        self.file_controls
            .get(&name.to_ascii_uppercase())
            .is_some_and(|control| {
                control
                    .organization
                    .as_deref()
                    .is_some_and(|organization| organization.eq_ignore_ascii_case("RELATIVE"))
                    && control
                        .access_mode
                        .as_deref()
                        .is_some_and(|mode| !mode.eq_ignore_ascii_case("SEQUENTIAL"))
            })
    }

    pub(super) fn open_relative(&mut self, file: &str, span: Span, mode: &str) {
        let Some(number) = self.file_number(file, span) else {
            return;
        };
        let Some(control) = self.file_controls.get(&file.to_ascii_uppercase()) else {
            self.unsupported(span, "relative file without SELECT");
            return;
        };
        let Some(relative_key) = control.relative_key.as_ref() else {
            self.unsupported(span, "relative file without RELATIVE KEY");
            return;
        };
        let Some((key_name, _)) = name_and_indices(relative_key) else {
            self.unsupported(span, "relative key data item");
            return;
        };
        if self.place(key_name).is_none() {
            self.unsupported(span, "relative key data item");
            return;
        }
        let Some(filename) = control.assign_to.as_ref() else {
            self.unsupported(span, "relative file without ASSIGN");
            return;
        };
        let flags = match mode {
            "INPUT" | "I-O" => 0,
            "OUTPUT" => 1,
            _ => {
                self.unsupported(span, &format!("OPEN {mode} relative file"));
                return;
            }
        };
        let size = self.layout.files[number].record_size;
        self.needs_relative = true;
        if !self.gen_text(filename) {
            return;
        }
        let copy = self.new_label("rel_path_copy");
        let trim = self.new_label("rel_path_trim");
        let terminate = self.new_label("rel_path_end");
        let failed = self.new_label("rel_open_failed");
        let not_found = self.new_label("rel_open_not_found");
        let load_failed = self.new_label("rel_load_failed");
        let already = self.new_label("rel_open_already");
        let done = self.new_label("rel_open_done");
        let fd_label = self.file_sym("fd", number);
        let mode_label = self.file_sym("mode", number);
        let path_label = self.file_sym("path", number);
        let rel_head_label = self.file_sym("relative_head", number);
        let rel_max_label = self.file_sym("relative_max", number);
        let rel_cursor_label = self.file_sym("relative_cursor", number);
        self.emit(format!("lw $t0, {fd_label}"));
        self.emit(format!("bgez $t0, {already}"));
        self.emit(format!("la $t0, {path_label}"));
        self.emit("move $t1, $a0");
        self.emit("move $t2, $a1");
        self.emit("li $t3, 0");
        self.label(&copy);
        self.emit(format!("beqz $t2, {trim}"));
        self.emit("lbu $t4, 0($t1)");
        self.emit(format!("beqz $t4, {trim}"));
        self.emit("li $t5, 255");
        self.emit(format!("bge $t3, $t5, {failed}"));
        self.emit("sb $t4, 0($t0)");
        self.emit("addiu $t0, $t0, 1");
        self.emit("addiu $t1, $t1, 1");
        self.emit("addiu $t2, $t2, -1");
        self.emit("addiu $t3, $t3, 1");
        self.emit(format!("j {copy}"));
        self.label(&trim);
        self.emit(format!("beqz $t3, {terminate}"));
        self.emit("lbu $t4, -1($t0)");
        self.emit("li $t5, 32");
        self.emit(format!("bne $t4, $t5, {terminate}"));
        self.emit("addiu $t0, $t0, -1");
        self.emit("addiu $t3, $t3, -1");
        self.emit(format!("j {trim}"));
        self.label(&terminate);
        self.emit("sb $zero, 0($t0)");
        self.emit(format!("sw $zero, {rel_head_label}"));
        self.emit(format!("sw $zero, {rel_max_label}"));
        self.emit("li $t0, 1");
        self.emit(format!("sw $t0, {rel_cursor_label}"));
        self.emit(format!("la $a0, {path_label}"));
        self.emit(format!("li $a1, {flags}"));
        self.emit("li $a2, 0");
        self.emit("li $v0, 13");
        self.emit("syscall");
        self.emit(format!("sw $v0, {fd_label}"));
        self.emit(format!(
            "bltz $v0, {}",
            if flags == 0 { &not_found } else { &failed }
        ));
        if flags == 0 {
            self.emit("move $a0, $v0");
            self.emit(format!("la $a1, {rel_head_label}"));
            self.emit(format!("la $a2, {rel_max_label}"));
            self.emit(format!("li $a3, {size}"));
            self.emit("jal rt_relative_load");
            self.emit(format!("bltz $v0, {load_failed}"));
        }
        if mode == "I-O" {
            self.emit(format!("lw $a0, {fd_label}"));
            self.emit("li $v0, 16");
            self.emit("syscall");
            self.emit(format!("la $a0, {path_label}"));
            self.emit("li $a1, 1");
            self.emit("li $a2, 0");
            self.emit("li $v0, 13");
            self.emit("syscall");
            self.emit(format!("sw $v0, {fd_label}"));
            self.emit(format!("bltz $v0, {failed}"));
        }
        self.emit(format!(
            "li $t0, {}",
            match mode {
                "INPUT" => 1,
                "OUTPUT" => 2,
                _ => 3,
            }
        ));
        self.emit(format!("sw $t0, {mode_label}"));
        self.file_status(file, span, "0");
        self.emit(format!("j {done}"));
        self.label(&load_failed);
        self.emit(format!("lw $a0, {fd_label}"));
        self.emit("li $v0, 16");
        self.emit("syscall");
        self.emit("li $t0, -1");
        self.emit(format!("sw $t0, {fd_label}"));
        self.label(&failed);
        self.release_leaked_descriptors();
        self.file_status(file, span, "30");
        self.emit(format!("j {done}"));
        self.label(&not_found);
        self.release_leaked_descriptors();
        self.file_status(file, span, "35");
        self.emit(format!("j {done}"));
        self.label(&already);
        self.file_status(file, span, "41");
        self.label(&done);
    }

    pub(super) fn read_relative(&mut self, node: &ReadStatement) {
        let file = &node.file.0;
        let Some(number) = self.file_number(file, node.span) else {
            return;
        };
        let Some(control) = self.file_controls.get(&file.to_ascii_uppercase()) else {
            self.unsupported(node.span, "relative file without SELECT");
            return;
        };
        if control.relative_key.is_none() {
            self.unsupported(node.span, "relative file without RELATIVE KEY");
            return;
        }
        let key = node.key.clone();
        let Some(record) = self.layout.files[number].records.first() else {
            self.unsupported(node.span, "relative READ without a record");
            return;
        };
        let record_expr = Expression::Identifier(record.name.clone(), node.span);
        let size = record.element_size;
        self.needs_relative = true;
        let missing = self.new_label("rel_read_missing");
        let bad_mode = self.new_label("rel_read_mode");
        let done = self.new_label("rel_read_done");
        let mode_label = self.file_sym("mode", number);
        let buf_label = self.file_sym("buf", number);
        let rel_head_label = self.file_sym("relative_head", number);
        let rel_cursor_label = self.file_sym("relative_cursor", number);
        self.emit(format!("lw $t0, {mode_label}"));
        self.emit("li $t1, 1");
        self.emit(format!("beq $t0, $t1, {done}_mode_ok"));
        self.emit("li $t1, 3");
        self.emit(format!("bne $t0, $t1, {bad_mode}"));
        self.label(&format!("{done}_mode_ok"));
        let key_word = self.new_word("relative_read_key");
        if let Some(key) = &key {
            let scale = self.gen_num(key);
            self.rescale(scale, 0);
            self.emit(format!("sw $v0, {key_word}"));
        } else {
            self.emit(format!("lw $t0, {rel_cursor_label}"));
            self.emit(format!("sw $t0, {key_word}"));
        }
        self.emit(format!("lw $a0, {rel_head_label}"));
        self.emit(format!("lw $a1, {key_word}"));
        self.emit(format!("la $a2, {buf_label}"));
        self.emit(format!("li $a3, {size}"));
        self.emit("jal rt_relative_get");
        self.emit(format!("beqz $v0, {missing}"));
        self.emit(format!("lw $t0, {key_word}"));
        self.emit("addiu $t0, $t0, 1");
        self.emit(format!("sw $t0, {rel_cursor_label}"));
        if let Some(into) = &node.into {
            self.move_one(&record_expr, into, node.span);
        }
        self.file_status(file, node.span, "0");
        if let Some(body) = &node.handlers.not_invalid_key {
            self.statements(body);
        }
        if let Some(body) = &node.handlers.not_at_end {
            self.statements(body);
        }
        self.emit(format!("j {done}"));
        self.label(&missing);
        self.file_status_handled(file, node.span, "23", node.handlers.invalid_key.is_some());
        if let Some(body) = &node.handlers.invalid_key {
            self.statements(body);
        } else if let Some(body) = &node.handlers.at_end {
            self.statements(body);
        }
        self.emit(format!("j {done}"));
        self.label(&bad_mode);
        self.file_status(file, node.span, "47");
        self.label(&done);
    }

    pub(super) fn write_relative(&mut self, node: &WriteStatement, file: &str) {
        if node.advancing.is_some() {
            self.unsupported(node.span, "relative WRITE with advancing");
            return;
        }
        let Some((name, _)) = name_and_indices(&node.record) else {
            self.unsupported(node.span, "relative WRITE record");
            return;
        };
        let Some(Place::Item(resolved)) = self.place(name) else {
            self.unsupported(node.span, "relative WRITE record");
            return;
        };
        let Some(number) = self.file_number(file, node.span) else {
            return;
        };
        let Some(relative_key) = self
            .file_controls
            .get(&file.to_ascii_uppercase())
            .and_then(|control| control.relative_key.clone())
        else {
            self.unsupported(node.span, "relative file without RELATIVE KEY");
            return;
        };
        let size = resolved.item().element_size;
        self.needs_relative = true;
        if let Some(from) = &node.from {
            self.move_one(from, &node.record, node.span);
        }
        let bad_mode = self.new_label("rel_write_mode");
        let invalid = self.new_label("rel_write_invalid");
        let sequence_error = self.new_label("rel_write_sequence_error");
        let duplicate = self.new_label("rel_write_duplicate");
        let failed = self.new_label("rel_write_failed");
        let done = self.new_label("rel_write_done");
        let mode_label = self.file_sym("mode", number);
        let buf_label = self.file_sym("buf", number);
        let rel_head_label = self.file_sym("relative_head", number);
        let rel_max_label = self.file_sym("relative_max", number);
        self.emit(format!("lw $t0, {mode_label}"));
        self.emit("li $t1, 2");
        self.emit(format!("beq $t0, $t1, {done}_mode_ok"));
        self.emit("li $t1, 3");
        self.emit(format!("bne $t0, $t1, {bad_mode}"));
        self.label(&format!("{done}_mode_ok"));
        let scale = self.gen_num(&relative_key);
        self.rescale(scale, 0);
        let key_word = self.new_word("relative_write_key");
        self.emit(format!("sw $v0, {key_word}"));
        self.emit(format!("blez $v0, {invalid}"));
        self.emit(format!("lw $t0, {rel_max_label}"));
        self.emit("addiu $t0, $t0, 1");
        self.emit(format!("bgt $v0, $t0, {sequence_error}"));
        self.emit(format!("lw $a0, {rel_head_label}"));
        self.emit(format!("lw $a1, {key_word}"));
        self.emit("jal rt_relative_contains");
        self.emit(format!("bnez $v0, {duplicate}"));
        self.emit(format!("la $a0, {rel_head_label}"));
        self.emit(format!("lw $a1, {key_word}"));
        self.emit(format!("la $a2, {buf_label}"));
        self.emit(format!("li $a3, {size}"));
        self.emit("jal rt_relative_set");
        self.emit(format!("bltz $v0, {failed}"));
        self.emit(format!("lw $t0, {key_word}"));
        self.emit(format!("lw $t1, {rel_max_label}"));
        self.emit(format!("ble $t0, $t1, {done}_max_ok"));
        self.emit(format!("sw $t0, {rel_max_label}"));
        self.label(&format!("{done}_max_ok"));
        self.file_status(file, node.span, "0");
        if let Some(body) = &node.handlers.not_invalid_key {
            self.statements(body);
        }
        self.emit(format!("j {done}"));
        self.label(&invalid);
        self.file_status_handled(file, node.span, "21", node.handlers.invalid_key.is_some());
        if let Some(body) = &node.handlers.invalid_key {
            self.statements(body);
        }
        self.emit(format!("j {done}"));
        self.label(&sequence_error);
        self.file_status_handled(file, node.span, "24", node.handlers.invalid_key.is_some());
        if let Some(body) = &node.handlers.invalid_key {
            self.statements(body);
        }
        self.emit(format!("j {done}"));
        self.label(&duplicate);
        self.file_status_handled(file, node.span, "22", node.handlers.invalid_key.is_some());
        if let Some(body) = &node.handlers.invalid_key {
            self.statements(body);
        }
        self.emit(format!("j {done}"));
        self.label(&bad_mode);
        self.file_status(file, node.span, "48");
        self.emit(format!("j {done}"));
        self.label(&failed);
        self.file_status(file, node.span, "30");
        self.label(&done);
    }

    pub(super) fn start_relative(&mut self, node: &StartStatement) {
        let file = &node.file.0;
        let Some(number) = self.file_number(file, node.span) else {
            return;
        };
        let Some((operator, key)) = &node.key else {
            self.unsupported(node.span, "START relative file without a key");
            return;
        };
        let top = self.new_label("rel_start_top");
        let found = self.new_label("rel_start_found");
        let missing = self.new_label("rel_start_missing");
        let bad_mode = self.new_label("rel_start_mode");
        let done = self.new_label("rel_start_done");
        let mode_label = self.file_sym("mode", number);
        let rel_head_label = self.file_sym("relative_head", number);
        let rel_max_label = self.file_sym("relative_max", number);
        let rel_cursor_label = self.file_sym("relative_cursor", number);
        self.emit(format!("lw $t0, {mode_label}"));
        self.emit("li $t1, 1");
        self.emit(format!("beq $t0, $t1, {done}_mode_ok"));
        self.emit("li $t1, 3");
        self.emit(format!("bne $t0, $t1, {bad_mode}"));
        self.label(&format!("{done}_mode_ok"));
        let scale = self.gen_num(key);
        self.rescale(scale, 0);
        let candidate = self.new_word("relative_start_candidate");
        self.emit(format!("sw $v0, {candidate}"));
        match operator {
            BinaryOperator::Equal => {}
            BinaryOperator::GreaterThan => {
                self.emit(format!("lw $t0, {candidate}"));
                self.emit("addiu $t0, $t0, 1");
                self.emit(format!("sw $t0, {candidate}"));
            }
            BinaryOperator::GreaterThanOrEqual => {}
            BinaryOperator::LessThan => {
                self.emit(format!("lw $t0, {candidate}"));
                self.emit("addiu $t0, $t0, -1");
                self.emit(format!("sw $t0, {candidate}"));
            }
            BinaryOperator::LessThanOrEqual => {}
            _ => {
                self.unsupported(node.span, "START relative key relation");
                return;
            }
        }
        let descending = matches!(
            operator,
            BinaryOperator::LessThan | BinaryOperator::LessThanOrEqual
        );
        if descending {
            self.emit(format!("lw $t0, {candidate}"));
            self.emit(format!("lw $t1, {rel_max_label}"));
            self.emit(format!("ble $t0, $t1, {done}_candidate_ok"));
            self.emit(format!("sw $t1, {candidate}"));
            self.label(&format!("{done}_candidate_ok"));
        }
        self.label(&top);
        self.emit(format!("lw $t0, {candidate}"));
        if descending {
            self.emit(format!("bltz $t0, {missing}"));
            self.emit(format!("beqz $t0, {missing}"));
        } else {
            self.emit(format!("lw $t1, {rel_max_label}"));
            self.emit(format!("bgt $t0, $t1, {missing}"));
        }
        self.emit(format!("lw $a0, {rel_head_label}"));
        self.emit(format!("lw $a1, {candidate}"));
        self.emit("jal rt_relative_contains");
        self.emit(format!("bnez $v0, {found}"));
        if *operator == BinaryOperator::Equal {
            self.emit(format!("j {missing}"));
        }
        self.emit(format!("lw $t0, {candidate}"));
        self.emit(if descending {
            "addiu $t0, $t0, -1"
        } else {
            "addiu $t0, $t0, 1"
        });
        self.emit(format!("sw $t0, {candidate}"));
        self.emit(format!("j {top}"));
        self.label(&found);
        self.emit(format!("lw $t0, {candidate}"));
        self.emit(format!("sw $t0, {rel_cursor_label}"));
        self.file_status(file, node.span, "0");
        if let Some(body) = &node.handlers.not_invalid_key {
            self.statements(body);
        }
        self.emit(format!("j {done}"));
        self.label(&missing);
        self.file_status_handled(file, node.span, "23", node.handlers.invalid_key.is_some());
        if let Some(body) = &node.handlers.invalid_key {
            self.statements(body);
        }
        self.emit(format!("j {done}"));
        self.label(&bad_mode);
        self.file_status(file, node.span, "47");
        self.label(&done);
    }

    pub(super) fn close_relative(&mut self, node: &CloseStatement, file: &str, number: usize) {
        self.needs_relative = true;
        let failed = self.new_label("rel_close_failed");
        let done = self.new_label("rel_close_done");
        let read_only = self.new_label("rel_close_read_only");
        let close_fd = self.new_label("rel_close_fd");
        let save_file = self.new_label("rel_close_save");
        let bad_close = self.new_label("rel_close_bad");
        let fd_label = self.file_sym("fd", number);
        let mode_label = self.file_sym("mode", number);
        let buf_label = self.file_sym("buf", number);
        let rel_head_label = self.file_sym("relative_head", number);
        let rel_max_label = self.file_sym("relative_max", number);
        self.emit(format!("lw $t0, {mode_label}"));
        self.emit("li $t1, 1");
        self.emit(format!("beq $t0, $t1, {read_only}"));
        self.emit("li $t1, 2");
        self.emit(format!("beq $t0, $t1, {save_file}"));
        self.emit("li $t1, 3");
        self.emit(format!("bne $t0, $t1, {bad_close}"));
        self.label(&save_file);
        self.emit(format!("lw $a0, {fd_label}"));
        self.emit(format!("lw $a1, {rel_head_label}"));
        self.emit(format!("lw $a2, {rel_max_label}"));
        self.emit(format!("li $a3, {}", self.layout.files[number].record_size));
        self.emit("addiu $sp, $sp, -4");
        self.emit(format!("la $t0, {buf_label}"));
        self.emit("sw $t0, 0($sp)");
        self.emit("jal rt_relative_save");
        self.emit("addiu $sp, $sp, 4");
        self.emit(format!("bltz $v0, {failed}"));
        self.file_status(file, node.span, "0");
        self.emit(format!("j {close_fd}"));
        self.label(&failed);
        self.file_status(file, node.span, "30");
        self.emit(format!("j {close_fd}"));
        self.label(&read_only);
        self.file_status(file, node.span, "0");
        self.emit(format!("j {close_fd}"));
        self.label(&bad_close);
        self.file_status(file, node.span, "42");
        self.emit(format!("j {done}"));
        self.label(&close_fd);
        self.emit(format!("lw $a0, {fd_label}"));
        self.emit("li $v0, 16");
        self.emit("syscall");
        self.emit("li $t0, -1");
        self.emit(format!("sw $t0, {fd_label}"));
        self.emit(format!("sw $zero, {mode_label}"));
        self.emit(format!("j {done}"));
        self.label(&done);
    }
}

pub(super) const RUNTIME: &str = r#"
# Relative records use sorted nodes: next, one-based record number, fixed bytes.
rt_relative_contains:
    move $t0, $a0
    move $t1, $a1
    move $t2, $t0
rt_relative_contains_loop:
    beqz $t2, rt_relative_contains_missing
    lw $t3, 4($t2)
    beq $t3, $t1, rt_relative_contains_found
    bgt $t3, $t1, rt_relative_contains_missing
    lw $t2, 0($t2)
    j rt_relative_contains_loop
rt_relative_contains_found:
    li $v0, 1
    jr $ra
rt_relative_contains_missing:
    move $v0, $zero
    jr $ra

# $a0=&head, $a1=record number, $a2=source, $a3=size. Returns -1 on allocation failure.
rt_relative_set:
    addiu $sp, $sp, -32
    sw $s0, 0($sp)
    sw $s1, 4($sp)
    sw $s2, 8($sp)
    sw $s3, 12($sp)
    sw $s4, 16($sp)
    sw $s5, 20($sp)
    sw $s6, 24($sp)
    sw $ra, 28($sp)
    move $s0, $a0
    move $s1, $a1
    move $s2, $a2
    move $s3, $a3
    move $s4, $zero
    lw $s5, 0($s0)
rt_relative_set_seek:
    beqz $s5, rt_relative_set_insert
    lw $t0, 4($s5)
    beq $t0, $s1, rt_relative_set_copy
    bgt $t0, $s1, rt_relative_set_insert
    move $s4, $s5
    lw $s5, 0($s5)
    j rt_relative_set_seek
rt_relative_set_insert:
    addiu $a0, $s3, 11
    li $t0, -4
    and $a0, $a0, $t0
    li $v0, 9
    syscall
    bltz $v0, rt_relative_set_failed
    move $s6, $v0
    sw $s5, 0($s6)
    sw $s1, 4($s6)
    beqz $s4, rt_relative_set_head
    sw $s6, 0($s4)
    j rt_relative_set_copy
rt_relative_set_head:
    sw $s6, 0($s0)
rt_relative_set_copy:
    addiu $t0, $s5, 8
    beqz $s4, rt_relative_set_source
    lw $t1, 4($s4)
    beq $t1, $s1, rt_relative_set_existing
rt_relative_set_source:
    move $t0, $s6
    addiu $t0, $t0, 8
    move $t1, $s2
    move $t2, $zero
rt_relative_set_copy_loop:
    beq $t2, $s3, rt_relative_set_new
    addu $t3, $t1, $t2
    lbu $t4, 0($t3)
    addu $t3, $t0, $t2
    sb $t4, 0($t3)
    addiu $t2, $t2, 1
    j rt_relative_set_copy_loop
rt_relative_set_existing:
    move $t0, $s5
    addiu $t0, $t0, 8
    move $t1, $s2
    move $t2, $zero
rt_relative_set_existing_loop:
    beq $t2, $s3, rt_relative_set_existing_done
    addu $t3, $t1, $t2
    lbu $t4, 0($t3)
    addu $t3, $t0, $t2
    sb $t4, 0($t3)
    addiu $t2, $t2, 1
    j rt_relative_set_existing_loop
rt_relative_set_existing_done:
    li $v0, 1
    j rt_relative_set_return
rt_relative_set_new:
    move $v0, $zero
    j rt_relative_set_return
rt_relative_set_failed:
    li $v0, -1
rt_relative_set_return:
    lw $s0, 0($sp)
    lw $s1, 4($sp)
    lw $s2, 8($sp)
    lw $s3, 12($sp)
    lw $s4, 16($sp)
    lw $s5, 20($sp)
    lw $s6, 24($sp)
    lw $ra, 28($sp)
    addiu $sp, $sp, 32
    jr $ra

# $a0=head, $a1=record number, $a2=destination, $a3=size.
rt_relative_get:
    move $t0, $a0
    move $t1, $a1
    move $t2, $a2
    move $t3, $a3
    move $t4, $t0
rt_relative_get_loop:
    beqz $t4, rt_relative_get_missing
    lw $t5, 4($t4)
    beq $t5, $t1, rt_relative_get_copy_start
    bgt $t5, $t1, rt_relative_get_missing
    lw $t4, 0($t4)
    j rt_relative_get_loop
rt_relative_get_copy_start:
    addiu $t5, $t4, 8
    move $t6, $zero
rt_relative_get_copy:
    beq $t6, $t3, rt_relative_get_found
    addu $t7, $t5, $t6
    lbu $t8, 0($t7)
    addu $t7, $t2, $t6
    sb $t8, 0($t7)
    addiu $t6, $t6, 1
    j rt_relative_get_copy
rt_relative_get_found:
    li $v0, 1
    jr $ra
rt_relative_get_missing:
    move $v0, $zero
    jr $ra

# Load fixed-width records into the list and assign relative numbers in order.
rt_relative_load:
    addiu $sp, $sp, -36
    sw $s0, 0($sp)
    sw $s1, 4($sp)
    sw $s2, 8($sp)
    sw $s3, 12($sp)
    sw $s4, 16($sp)
    sw $s5, 20($sp)
    sw $s6, 24($sp)
    sw $s7, 28($sp)
    sw $ra, 32($sp)
    move $s0, $a0
    move $s1, $a1
    move $s2, $a2
    move $s3, $a3
    move $s4, $zero
    move $s5, $zero
rt_relative_load_loop:
    addiu $a0, $s3, 11
    li $t0, -4
    and $a0, $a0, $t0
    li $v0, 9
    syscall
    move $s6, $v0
    bltz $s6, rt_relative_load_failed
    move $a0, $s0
    addiu $a1, $s6, 8
    move $a2, $s3
    li $v0, 14
    syscall
    beqz $v0, rt_relative_load_done
    bne $v0, $s3, rt_relative_load_failed
    sw $zero, 0($s6)
    addiu $s4, $s4, 1
    sw $s4, 4($s6)
    beqz $s5, rt_relative_load_head
    sw $s6, 0($s5)
    j rt_relative_load_linked
rt_relative_load_head:
    sw $s6, 0($s1)
rt_relative_load_linked:
    move $s5, $s6
    j rt_relative_load_loop
rt_relative_load_done:
    sw $s4, 0($s2)
    move $v0, $zero
    j rt_relative_load_return
rt_relative_load_failed:
    li $v0, -1
rt_relative_load_return:
    lw $s0, 0($sp)
    lw $s1, 4($sp)
    lw $s2, 8($sp)
    lw $s3, 12($sp)
    lw $s4, 16($sp)
    lw $s5, 20($sp)
    lw $s6, 24($sp)
    lw $s7, 28($sp)
    lw $ra, 32($sp)
    addiu $sp, $sp, 36
    jr $ra

# Save records in relative-number order, filling missing slots with spaces.
rt_relative_save:
    lw $t0, 0($sp)
    addiu $sp, $sp, -36
    sw $s0, 0($sp)
    sw $s1, 4($sp)
    sw $s2, 8($sp)
    sw $s3, 12($sp)
    sw $s4, 16($sp)
    sw $s5, 20($sp)
    sw $s6, 24($sp)
    sw $s7, 28($sp)
    sw $ra, 32($sp)
    move $s0, $a0
    move $s1, $a1
    move $s2, $a2
    move $s3, $a3
    move $s4, $zero
    move $s5, $t0
rt_relative_save_loop:
    beq $s4, $s2, rt_relative_save_done
    addiu $s4, $s4, 1
    beqz $s1, rt_relative_save_hole
    lw $t0, 4($s1)
    beq $t0, $s4, rt_relative_save_record
rt_relative_save_hole:
    move $a0, $s5
    move $a1, $s3
    li $a2, 32
    jal rt_fill
    move $s6, $s5
    j rt_relative_save_write
rt_relative_save_record:
    addiu $s6, $s1, 8
    lw $s1, 0($s1)
rt_relative_save_write:
    move $a0, $s0
    move $a1, $s6
    move $a2, $s3
    li $v0, 15
    syscall
    bne $v0, $s3, rt_relative_save_failed
    j rt_relative_save_loop
rt_relative_save_done:
    move $v0, $zero
    j rt_relative_save_return
rt_relative_save_failed:
    li $v0, -1
rt_relative_save_return:
    lw $s0, 0($sp)
    lw $s1, 4($sp)
    lw $s2, 8($sp)
    lw $s3, 12($sp)
    lw $s4, 16($sp)
    lw $s5, 20($sp)
    lw $s6, 24($sp)
    lw $s7, 28($sp)
    lw $ra, 32($sp)
    addiu $sp, $sp, 36
    jr $ra
"#;
