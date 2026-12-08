//! MIPS runtime routines appended to every generated program.
//!
//! Calling convention: arguments in `$a0`-`$a3`, result in `$v0`, any routine
//! may clobber `$t0`-`$t9`, `$v0`-`$v1` and `$a0`-`$a3`. Routines are called
//! with `jal`; only `rt_accept_str` calls another routine (it saves `$ra`).

pub const RUNTIME: &str = r#"
# ---- runtime -------------------------------------------------------------
# rt_print: $a0 = address, $a1 = length. Prints the bytes.
rt_print:
    move $t0, $a0
    addu $t1, $a0, $a1
rt_print_l:
    beq $t0, $t1, rt_print_d
    lbu $a0, 0($t0)
    li $v0, 11
    syscall
    addiu $t0, $t0, 1
    j rt_print_l
rt_print_d:
    jr $ra

# rt_print_num: $a0 = address, $a1 = size, $a2 = scale, $a3 = signed.
# Prints a DISPLAY numeric field: optional sign, digits, decimal point.
rt_print_num:
    move $t0, $a0
    addu $t1, $a0, $a1
    beqz $a3, rt_print_num_digits
    lbu $t2, -1($t1)
    li $a0, 43
    sltiu $t3, $t2, 0x70
    bnez $t3, rt_print_num_sign
    li $a0, 45
rt_print_num_sign:
    li $v0, 11
    syscall
rt_print_num_digits:
    subu $t4, $a1, $a2
    li $t5, 0
rt_print_num_l:
    beq $t5, $a1, rt_print_num_d
    beqz $a2, rt_print_num_nopt
    bne $t5, $t4, rt_print_num_nopt
    li $a0, 46
    li $v0, 11
    syscall
rt_print_num_nopt:
    addu $t6, $t0, $t5
    lbu $a0, 0($t6)
    sltiu $t7, $a0, 0x70
    bnez $t7, rt_print_num_ch
    addiu $a0, $a0, -0x40
rt_print_num_ch:
    li $v0, 11
    syscall
    addiu $t5, $t5, 1
    j rt_print_num_l
rt_print_num_d:
    jr $ra

# rt_print_val: $a0 = scaled integer value, $a1 = scale. Prints it with a decimal point.
rt_print_val:
    move $t0, $a0
    bgez $t0, rt_print_val_abs
    li $a0, 45
    li $v0, 11
    syscall
    negu $t0, $t0
rt_print_val_abs:
    li $t1, 1
    li $t2, 0
    li $t3, 10
rt_print_val_p:
    beq $t2, $a1, rt_print_val_i
    mul $t1, $t1, $t3
    addiu $t2, $t2, 1
    j rt_print_val_p
rt_print_val_i:
    div $t0, $t1
    mflo $a0
    mfhi $t0
    li $v0, 1
    syscall
    beqz $a1, rt_print_val_d
    li $a0, 46
    li $v0, 11
    syscall
rt_print_val_f:
    beqz $a1, rt_print_val_d
    div $t1, $t3
    mflo $t1
    div $t0, $t1
    mflo $a0
    mfhi $t0
    addiu $a0, $a0, 48
    li $v0, 11
    syscall
    addiu $a1, $a1, -1
    j rt_print_val_f
rt_print_val_d:
    jr $ra

# rt_num_load: $a0 = address, $a1 = size. Returns the signed integer in $v0.
rt_num_load:
    li $v0, 0
    li $t2, 0
    li $t4, 10
    addu $t1, $a0, $a1
rt_num_load_l:
    beq $a0, $t1, rt_num_load_d
    lbu $t0, 0($a0)
    sltiu $t3, $t0, 0x70
    bnez $t3, rt_num_load_c
    addiu $t0, $t0, -0x40
    li $t2, 1
rt_num_load_c:
    addiu $t0, $t0, -48
    sltiu $t3, $t0, 10
    bnez $t3, rt_num_load_ok
    li $t0, 0
rt_num_load_ok:
    mul $v0, $v0, $t4
    addu $v0, $v0, $t0
    addiu $a0, $a0, 1
    j rt_num_load_l
rt_num_load_d:
    beqz $t2, rt_num_load_r
    negu $v0, $v0
rt_num_load_r:
    jr $ra

# rt_num_store: $a0 = address, $a1 = size, $a2 = signed, $a3 = value.
# Stores the low-order digits of |value|; a negative value in a signed field
# gets an overpunched last digit ('p'-'y').
rt_num_store:
    slt $t2, $a3, $zero
    bgez $a3, rt_num_store_abs
    negu $a3, $a3
rt_num_store_abs:
    addu $t0, $a0, $a1
    li $t4, 10
rt_num_store_l:
    beq $t0, $a0, rt_num_store_sign
    addiu $t0, $t0, -1
    div $a3, $t4
    mflo $a3
    mfhi $t3
    addiu $t3, $t3, 48
    sb $t3, 0($t0)
    j rt_num_store_l
rt_num_store_sign:
    beqz $a2, rt_num_store_d
    beqz $t2, rt_num_store_d
    addu $t0, $a0, $a1
    lbu $t3, -1($t0)
    addiu $t3, $t3, 0x40
    sb $t3, -1($t0)
rt_num_store_d:
    jr $ra

# rt_fits: $a1 = size, $a3 = value. $v0 = 1 when |value| < 10^size.
rt_fits:
    li $v0, 1
    slti $t0, $a1, 10
    beqz $t0, rt_fits_d
    move $t0, $a3
    bgez $t0, rt_fits_p
    negu $t0, $t0
rt_fits_p:
    li $t1, 1
    li $t2, 0
    li $t4, 10
rt_fits_l:
    beq $t2, $a1, rt_fits_c
    mul $t1, $t1, $t4
    addiu $t2, $t2, 1
    j rt_fits_l
rt_fits_c:
    slt $v0, $t0, $t1
rt_fits_d:
    jr $ra

# rt_copy_pad: $a0 = source, $a1 = source length, $a2 = destination, $a3 = destination length.
# Copies, truncating on the right or padding with spaces.
rt_copy_pad:
    li $t4, 32
rt_copy_pad_l:
    beqz $a3, rt_copy_pad_d
    beqz $a1, rt_copy_pad_p
    lbu $t0, 0($a0)
    sb $t0, 0($a2)
    addiu $a0, $a0, 1
    addiu $a1, $a1, -1
    addiu $a2, $a2, 1
    addiu $a3, $a3, -1
    j rt_copy_pad_l
rt_copy_pad_p:
    beqz $a3, rt_copy_pad_d
    sb $t4, 0($a2)
    addiu $a2, $a2, 1
    addiu $a3, $a3, -1
    j rt_copy_pad_p
rt_copy_pad_d:
    jr $ra

# rt_fill: $a0 = destination, $a1 = length, $a2 = byte.
rt_fill:
    beqz $a1, rt_fill_d
    sb $a2, 0($a0)
    addiu $a0, $a0, 1
    addiu $a1, $a1, -1
    j rt_fill
rt_fill_d:
    jr $ra

# rt_cmp: ($a0, $a1) and ($a2, $a3) are (address, length) pairs.
# Returns -1, 0 or 1 in $v0, padding the shorter operand with spaces.
rt_cmp:
    li $t4, 32
rt_cmp_l:
    or $t0, $a1, $a3
    beqz $t0, rt_cmp_eq
    move $t1, $t4
    beqz $a1, rt_cmp_a
    lbu $t1, 0($a0)
    addiu $a0, $a0, 1
    addiu $a1, $a1, -1
rt_cmp_a:
    move $t2, $t4
    beqz $a3, rt_cmp_b
    lbu $t2, 0($a2)
    addiu $a2, $a2, 1
    addiu $a3, $a3, -1
rt_cmp_b:
    beq $t1, $t2, rt_cmp_l
    sltu $t3, $t1, $t2
    li $v0, -1
    bnez $t3, rt_cmp_r
    li $v0, 1
rt_cmp_r:
    jr $ra
rt_cmp_eq:
    li $v0, 0
    jr $ra

# rt_accept_str: $a0 = destination, $a1 = destination length. Reads a line.
rt_accept_str:
    addiu $sp, $sp, -12
    sw $ra, 0($sp)
    sw $a0, 4($sp)
    sw $a1, 8($sp)
    la $a0, tmp_buf
    li $a1, 255
    li $v0, 8
    syscall
    la $t0, tmp_buf
rt_accept_str_l:
    lbu $t1, 0($t0)
    beqz $t1, rt_accept_str_e
    li $t2, 10
    beq $t1, $t2, rt_accept_str_e
    addiu $t0, $t0, 1
    j rt_accept_str_l
rt_accept_str_e:
    la $a0, tmp_buf
    subu $a1, $t0, $a0
    lw $a2, 4($sp)
    lw $a3, 8($sp)
    jal rt_copy_pad
    lw $ra, 0($sp)
    addiu $sp, $sp, 12
    jr $ra

# rt_accept_num: $a0 = target scale. Reads a line holding a number such as
# -12.5 and returns it scaled to the target scale in $v0 (extra decimals are truncated).
rt_accept_num:
    move $t9, $a0
    la $a0, tmp_buf
    li $a1, 255
    li $v0, 8
    syscall
    la $t0, tmp_buf
    li $v0, 0
    li $t2, 0
    li $t3, 0
    li $t4, 0
    li $t5, 10
rt_accept_num_l:
    lbu $t1, 0($t0)
    beqz $t1, rt_accept_num_adj
    li $t6, 45
    bne $t1, $t6, rt_accept_num_nm
    li $t2, 1
    j rt_accept_num_n
rt_accept_num_nm:
    li $t6, 46
    bne $t1, $t6, rt_accept_num_dg
    li $t4, 1
    j rt_accept_num_n
rt_accept_num_dg:
    addiu $t1, $t1, -48
    sltiu $t6, $t1, 10
    beqz $t6, rt_accept_num_n
    beqz $t4, rt_accept_num_acc
    bge $t3, $t9, rt_accept_num_n
    addiu $t3, $t3, 1
rt_accept_num_acc:
    mul $v0, $v0, $t5
    addu $v0, $v0, $t1
rt_accept_num_n:
    addiu $t0, $t0, 1
    j rt_accept_num_l
rt_accept_num_adj:
    bge $t3, $t9, rt_accept_num_sg
    mul $v0, $v0, $t5
    addiu $t3, $t3, 1
    j rt_accept_num_adj
rt_accept_num_sg:
    beqz $t2, rt_accept_num_r
    negu $v0, $v0
rt_accept_num_r:
    jr $ra

# rt_pow: $a0 = scaled base, $a1 = integer exponent, $a2 = 10^scale.
# Returns base^exponent with the base's scale.
rt_pow:
    move $v0, $a2
rt_pow_l:
    blez $a1, rt_pow_d
    mul $v0, $v0, $a0
    div $v0, $a2
    mflo $v0
    addiu $a1, $a1, -1
    j rt_pow_l
rt_pow_d:
    jr $ra

# rt_case: $a0 = address, $a1 = length, $a2 = 1 for upper case, 0 for lower case. In place.
rt_case:
    addu $t0, $a0, $a1
rt_case_l:
    beq $a0, $t0, rt_case_d
    lbu $t1, 0($a0)
    beqz $a2, rt_case_lo
    li $t2, 97
    li $t3, 122
    blt $t1, $t2, rt_case_n
    bgt $t1, $t3, rt_case_n
    addiu $t1, $t1, -32
    sb $t1, 0($a0)
    j rt_case_n
rt_case_lo:
    li $t2, 65
    li $t3, 90
    blt $t1, $t2, rt_case_n
    bgt $t1, $t3, rt_case_n
    addiu $t1, $t1, 32
    sb $t1, 0($a0)
rt_case_n:
    addiu $a0, $a0, 1
    j rt_case_l
rt_case_d:
    jr $ra

# rt_edit: $a0 = destination, $a1 = picture (NUL-terminated), $a2 = scaled value.
# Numeric editing with 9 Z * . , B 0 / $ and a single leading or trailing + or -.
rt_edit:
    slt $t9, $a2, $zero
    bgez $a2, rt_edit_abs
    negu $a2, $a2
rt_edit_abs:
    move $t0, $a1
    li $t1, 0
rt_edit_count:
    lbu $t2, 0($t0)
    beqz $t2, rt_edit_digits
    li $t3, 57
    beq $t2, $t3, rt_edit_cn
    li $t3, 90
    beq $t2, $t3, rt_edit_cn
    li $t3, 42
    beq $t2, $t3, rt_edit_cn
    j rt_edit_cs
rt_edit_cn:
    addiu $t1, $t1, 1
rt_edit_cs:
    addiu $t0, $t0, 1
    j rt_edit_count
rt_edit_digits:
    la $t4, ed_digits
    addu $t5, $t4, $t1
    li $t6, 10
rt_edit_dl:
    beq $t5, $t4, rt_edit_walk
    addiu $t5, $t5, -1
    div $a2, $t6
    mflo $a2
    mfhi $t7
    sb $t7, 0($t5)
    j rt_edit_dl
rt_edit_walk:
    move $t0, $a1
    move $t1, $a0
    li $t8, 1
rt_edit_w:
    lbu $t2, 0($t0)
    beqz $t2, rt_edit_end
    li $t3, 57
    beq $t2, $t3, rt_edit_9
    li $t3, 90
    beq $t2, $t3, rt_edit_z
    li $t3, 42
    beq $t2, $t3, rt_edit_star
    li $t3, 46
    beq $t2, $t3, rt_edit_pt
    li $t3, 44
    beq $t2, $t3, rt_edit_cm
    li $t3, 66
    beq $t2, $t3, rt_edit_b
    li $t3, 45
    beq $t2, $t3, rt_edit_minus
    li $t3, 43
    beq $t2, $t3, rt_edit_plus
    move $t7, $t2
    j rt_edit_out
rt_edit_9:
    lbu $t7, 0($t4)
    addiu $t4, $t4, 1
    addiu $t7, $t7, 48
    li $t8, 0
    j rt_edit_out
rt_edit_z:
    lbu $t7, 0($t4)
    addiu $t4, $t4, 1
    bnez $t7, rt_edit_znz
    beqz $t8, rt_edit_znz
    li $t7, 32
    j rt_edit_out
rt_edit_znz:
    addiu $t7, $t7, 48
    li $t8, 0
    j rt_edit_out
rt_edit_star:
    lbu $t7, 0($t4)
    addiu $t4, $t4, 1
    bnez $t7, rt_edit_snz
    beqz $t8, rt_edit_snz
    li $t7, 42
    j rt_edit_out
rt_edit_snz:
    addiu $t7, $t7, 48
    li $t8, 0
    j rt_edit_out
rt_edit_pt:
    li $t7, 46
    li $t8, 0
    j rt_edit_out
rt_edit_cm:
    li $t7, 44
    beqz $t8, rt_edit_out
    li $t7, 32
    j rt_edit_out
rt_edit_b:
    li $t7, 32
    j rt_edit_out
rt_edit_minus:
    li $t7, 32
    beqz $t9, rt_edit_out
    li $t7, 45
    j rt_edit_out
rt_edit_plus:
    li $t7, 43
    beqz $t9, rt_edit_out
    li $t7, 45
rt_edit_out:
    sb $t7, 0($t1)
    addiu $t1, $t1, 1
    addiu $t0, $t0, 1
    j rt_edit_w
rt_edit_end:
    jr $ra
"#;

pub const DATETIME_RUNTIME: &str = r#"
# rt_datetime: $a0 = mode (0=DATE YYMMDD, 1=DATE YYYYMMDD, 2=DAY YYDDD,
# 3=DAY YYYYDDD, 4=DAY-OF-WEEK 1..7, 5=TIME HHMMSSCC).
# Writes ASCII digits into fn_buf and returns length in $v0.
rt_datetime:
    move $t9, $a0
    li $v0, 30
    syscall
    move $t1, $a1
    move $t2, $a0
    li $t3, 32
    li $t5, 86400000
rt_dt_div_l:
    srl $t4, $t2, 31
    sll $t2, $t2, 1
    sll $t1, $t1, 1
    or $t1, $t1, $t4
    sltu $t6, $t1, $t5
    bnez $t6, rt_dt_div_s
    subu $t1, $t1, $t5
    ori $t2, $t2, 1
rt_dt_div_s:
    addiu $t3, $t3, -1
    bnez $t3, rt_dt_div_l
    li $t0, 5
    beq $t9, $t0, rt_dt_time
    li $t0, 4
    beq $t9, $t0, rt_dt_dow
    li $t0, 719468
    addu $t2, $t2, $t0
    li $t4, 146097
    divu $t2, $t4
    mflo $t3
    mfhi $t4
    li $t5, 1460
    divu $t4, $t5
    mflo $t5
    subu $t0, $t4, $t5
    li $t5, 36524
    divu $t4, $t5
    mflo $t5
    addu $t0, $t0, $t5
    li $t5, 146096
    divu $t4, $t5
    mflo $t5
    subu $t0, $t0, $t5
    li $t5, 365
    divu $t0, $t5
    mflo $t5
    li $t0, 400
    mul $t6, $t3, $t0
    addu $t6, $t6, $t5
    li $t0, 365
    mul $t7, $t5, $t0
    srl $t0, $t5, 2
    addu $t7, $t7, $t0
    li $t0, 100
    divu $t5, $t0
    mflo $t0
    subu $t7, $t7, $t0
    subu $t7, $t4, $t7
    li $t0, 5
    mul $t3, $t7, $t0
    addiu $t3, $t3, 2
    li $t0, 153
    divu $t3, $t0
    mflo $t3
    li $t0, 153
    mul $t4, $t3, $t0
    addiu $t4, $t4, 2
    li $t0, 5
    divu $t4, $t0
    mflo $t4
    subu $t4, $t7, $t4
    addiu $t4, $t4, 1
    sltiu $t0, $t3, 10
    beqz $t0, rt_dt_mp10
    addiu $t5, $t3, 3
    j rt_dt_mok
rt_dt_mp10:
    addiu $t5, $t3, -9
rt_dt_mok:
    li $t0, 2
    bgt $t5, $t0, rt_dt_yok
    addiu $t6, $t6, 1
rt_dt_yok:
    li $t0, 2
    blt $t9, $t0, rt_dt_fmt_y
    bgt $t5, $t0, rt_dt_doy_mar
    addiu $t7, $t7, -305
    j rt_dt_fmt_y
rt_dt_doy_mar:
    addiu $t7, $t7, 60
    andi $t0, $t6, 3
    bnez $t0, rt_dt_fmt_y
    li $t0, 100
    divu $t6, $t0
    mfhi $t1
    bnez $t1, rt_dt_leap
    li $t0, 400
    divu $t6, $t0
    mfhi $t1
    bnez $t1, rt_dt_fmt_y
rt_dt_leap:
    addiu $t7, $t7, 1
rt_dt_fmt_y:
    li $t1, 100
    divu $t6, $t1
    mflo $t2
    mfhi $t3
    la $t0, fn_buf
    li $t8, 10
    andi $t1, $t9, 1
    beqz $t1, rt_dt_yy
    divu $t2, $t8
    mflo $t1
    mfhi $t2
    addiu $t1, $t1, 48
    addiu $t2, $t2, 48
    sb $t1, 0($t0)
    sb $t2, 1($t0)
    addiu $t0, $t0, 2
rt_dt_yy:
    divu $t3, $t8
    mflo $t1
    mfhi $t2
    addiu $t1, $t1, 48
    addiu $t2, $t2, 48
    sb $t1, 0($t0)
    sb $t2, 1($t0)
    addiu $t0, $t0, 2
    li $t1, 2
    bge $t9, $t1, rt_dt_doy_out
    divu $t5, $t8
    mflo $t1
    mfhi $t2
    addiu $t1, $t1, 48
    addiu $t2, $t2, 48
    sb $t1, 0($t0)
    sb $t2, 1($t0)
    divu $t4, $t8
    mflo $t1
    mfhi $t2
    addiu $t1, $t1, 48
    addiu $t2, $t2, 48
    sb $t1, 2($t0)
    sb $t2, 3($t0)
    addiu $t0, $t0, 4
    la $t1, fn_buf
    subu $v0, $t0, $t1
    jr $ra
rt_dt_doy_out:
    li $t1, 100
    divu $t7, $t1
    mflo $t2
    mfhi $t3
    addiu $t2, $t2, 48
    sb $t2, 0($t0)
    divu $t3, $t8
    mflo $t1
    mfhi $t2
    addiu $t1, $t1, 48
    addiu $t2, $t2, 48
    sb $t1, 1($t0)
    sb $t2, 2($t0)
    addiu $t0, $t0, 3
    la $t1, fn_buf
    subu $v0, $t0, $t1
    jr $ra
rt_dt_dow:
    addiu $t0, $t2, 3
    li $t4, 7
    divu $t0, $t4
    mfhi $t0
    addiu $t0, $t0, 49
    la $t1, fn_buf
    sb $t0, 0($t1)
    li $v0, 1
    jr $ra
rt_dt_time:
    li $t4, 10
    divu $t1, $t4
    mflo $t1
    li $t4, 100
    divu $t1, $t4
    mflo $t1
    mfhi $t5
    li $t4, 60
    divu $t1, $t4
    mflo $t1
    mfhi $t6
    divu $t1, $t4
    mflo $t7
    mfhi $t8
    la $t0, fn_buf
    li $t4, 10
    divu $t7, $t4
    mflo $t1
    mfhi $t2
    addiu $t1, $t1, 48
    addiu $t2, $t2, 48
    sb $t1, 0($t0)
    sb $t2, 1($t0)
    divu $t8, $t4
    mflo $t1
    mfhi $t2
    addiu $t1, $t1, 48
    addiu $t2, $t2, 48
    sb $t1, 2($t0)
    sb $t2, 3($t0)
    divu $t6, $t4
    mflo $t1
    mfhi $t2
    addiu $t1, $t1, 48
    addiu $t2, $t2, 48
    sb $t1, 4($t0)
    sb $t2, 5($t0)
    divu $t5, $t4
    mflo $t1
    mfhi $t2
    addiu $t1, $t1, 48
    addiu $t2, $t2, 48
    sb $t1, 6($t0)
    sb $t2, 7($t0)
    li $v0, 8
    jr $ra
"#;

pub const INT_OF_DATE_RUNTIME: &str = r#"
# rt_int_of_date: $a0 = YYYYMMDD. Returns days since 1600-12-31 (1601-01-01 = 1) in $v0.
rt_int_of_date:
    li $t8, 10000
    divu $a0, $t8
    mflo $t0
    mfhi $t1
    li $t8, 100
    divu $t1, $t8
    mflo $t1
    mfhi $t2
    li $t8, 2
    bgt $t1, $t8, rt_iod_adj
    addiu $t0, $t0, -1
    addiu $t5, $t1, 9
    j rt_iod_calc
rt_iod_adj:
    addiu $t5, $t1, -3
rt_iod_calc:
    li $t8, 400
    divu $t0, $t8
    mflo $t3
    mfhi $t4
    li $t8, 153
    mul $t6, $t5, $t8
    addiu $t6, $t6, 2
    li $t8, 5
    divu $t6, $t8
    mflo $t6
    addu $t6, $t6, $t2
    addiu $t6, $t6, -1
    li $t8, 365
    mul $t7, $t4, $t8
    srl $t8, $t4, 2
    addu $t7, $t7, $t8
    li $t8, 100
    divu $t4, $t8
    mflo $t8
    subu $t7, $t7, $t8
    addu $t7, $t7, $t6
    li $t8, 146097
    mul $t3, $t3, $t8
    addu $v0, $t3, $t7
    li $t8, 584693
    subu $v0, $v0, $t8
    jr $ra
"#;
