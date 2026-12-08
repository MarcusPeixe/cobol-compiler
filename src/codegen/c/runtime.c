void cob_fail(const char *message) {
    fprintf(stderr, "COBOL runtime: %s\n", message);
    exit(EXIT_FAILURE);
}

CobBig cob_big_zero(void) {
    CobBig value = {0};
    value.len = 1;
    return value;
}

CobBig cob_big_one(void) {
    CobBig value = cob_big_zero();
    value.digit[0] = 1;
    return value;
}

void cob_big_trim(CobBig *value) {
    while (value->len > 1 && value->digit[value->len - 1] == 0) {
        --value->len;
    }
}

int cob_big_is_zero(const CobBig *value) {
    return value->len == 1 && value->digit[0] == 0;
}

int cob_big_compare(const CobBig *left, const CobBig *right) {
    if (left->len != right->len) {
        return left->len < right->len ? -1 : 1;
    }
    for (size_t i = left->len; i-- > 0;) {
        if (left->digit[i] != right->digit[i]) {
            return left->digit[i] < right->digit[i] ? -1 : 1;
        }
    }
    return 0;
}

int cob_big_add_try(const CobBig *left, const CobBig *right,
                                  CobBig *result) {
    CobBig value = cob_big_zero();
    size_t length = left->len > right->len ? left->len : right->len;
    unsigned carry = 0;
    for (size_t i = 0; i < length; ++i) {
        unsigned sum = carry;
        if (i < left->len) sum += left->digit[i];
        if (i < right->len) sum += right->digit[i];
        value.digit[i] = (unsigned char)(sum % 10);
        carry = sum / 10;
    }
    value.len = length;
    if (carry != 0) {
        if (length == COB_BIG_CAP) return 0;
        value.digit[value.len++] = (unsigned char)carry;
    }
    *result = value;
    return 1;
}

CobBig cob_big_add(CobBig left, CobBig right) {
    CobBig result;
    if (!cob_big_add_try(&left, &right, &result)) {
        cob_fail("decimal precision exceeded");
    }
    return result;
}

CobBig cob_big_subtract(CobBig left, CobBig right) {
    CobBig result = left;
    int borrow = 0;
    if (cob_big_compare(&left, &right) < 0) {
        cob_fail("invalid decimal subtraction");
    }
    for (size_t i = 0; i < left.len; ++i) {
        int digit = (int)left.digit[i] - borrow;
        if (i < right.len) digit -= right.digit[i];
        if (digit < 0) {
            digit += 10;
            borrow = 1;
        } else {
            borrow = 0;
        }
        result.digit[i] = (unsigned char)digit;
    }
    cob_big_trim(&result);
    return result;
}

int cob_big_multiply_try(const CobBig *left,
                                       const CobBig *right, CobBig *result) {
    CobBig value = cob_big_zero();
    if (cob_big_is_zero(left) || cob_big_is_zero(right)) {
        *result = value;
        return 1;
    }
    if (left->len + right->len - 1 > COB_BIG_CAP) return 0;
    value.len = left->len + right->len;
    if (value.len > COB_BIG_CAP) value.len = COB_BIG_CAP;
    for (size_t i = 0; i < left->len; ++i) {
        unsigned carry = 0;
        for (size_t j = 0; j < right->len; ++j) {
            size_t position = i + j;
            if (position >= COB_BIG_CAP) return 0;
            unsigned product = value.digit[position]
                + left->digit[i] * right->digit[j] + carry;
            value.digit[position] = (unsigned char)(product % 10);
            carry = product / 10;
        }
        size_t position = i + right->len;
        while (carry != 0) {
            if (position >= COB_BIG_CAP) return 0;
            unsigned sum = value.digit[position] + carry;
            value.digit[position++] = (unsigned char)(sum % 10);
            carry = sum / 10;
        }
    }
    cob_big_trim(&value);
    *result = value;
    return 1;
}

CobBig cob_big_multiply(CobBig left, CobBig right) {
    CobBig result;
    if (!cob_big_multiply_try(&left, &right, &result)) {
        cob_fail("decimal precision exceeded");
    }
    return result;
}

void cob_big_shift(CobBig *value, size_t places) {
    if (cob_big_is_zero(value) || places == 0) return;
    if (places > COB_BIG_CAP - value->len) {
        cob_fail("decimal precision exceeded");
    }
    memmove(value->digit + places, value->digit, value->len);
    memset(value->digit, 0, places);
    value->len += places;
}

void cob_big_push(CobBig *value, unsigned digit) {
    if (cob_big_is_zero(value)) {
        value->digit[0] = (unsigned char)digit;
    } else {
        cob_big_shift(value, 1);
        value->digit[0] = (unsigned char)digit;
    }
}

void cob_big_divmod(const CobBig *dividend,
                                  const CobBig *divisor,
                                  CobBig *quotient, CobBig *remainder) {
    if (cob_big_is_zero(divisor)) cob_fail("division by zero");
    CobBig q = cob_big_zero();
    CobBig r = cob_big_zero();
    q.len = dividend->len;
    for (size_t i = dividend->len; i-- > 0;) {
        cob_big_push(&r, dividend->digit[i]);
        while (cob_big_compare(&r, divisor) >= 0) {
            r = cob_big_subtract(r, *divisor);
            ++q.digit[i];
        }
    }
    cob_big_trim(&q);
    cob_big_trim(&r);
    *quotient = q;
    *remainder = r;
}

CobBig cob_big_half(CobBig value) {
    unsigned carry = 0;
    for (size_t i = value.len; i-- > 0;) {
        unsigned digit = carry * 10 + value.digit[i];
        value.digit[i] = (unsigned char)(digit / 2);
        carry = digit % 2;
    }
    cob_big_trim(&value);
    return value;
}

int cob_big_power_try(CobBig base, unsigned long long exponent,
                                   CobBig *result) {
    CobBig value = cob_big_one();
    while (exponent != 0) {
        if ((exponent & 1U) != 0 &&
            !cob_big_multiply_try(&value, &base, &value)) return 0;
        exponent >>= 1;
        if (exponent != 0 &&
            !cob_big_multiply_try(&base, &base, &base)) return 0;
    }
    *result = value;
    return 1;
}

unsigned long long cob_big_to_unsigned(const CobBig *value) {
    unsigned long long result = 0;
    for (size_t i = value->len; i-- > 0;) {
        if (result > (ULLONG_MAX - value->digit[i]) / 10) {
            cob_fail("numeric value exceeds runtime limits");
        }
        result = result * 10 + value->digit[i];
    }
    return result;
}

CobNum cob_num_make(int sign, CobBig numerator,
                                 CobBig denominator) {
    if (cob_big_is_zero(&denominator)) cob_fail("division by zero");
    if (cob_big_is_zero(&numerator)) {
        CobNum zero = {0, cob_big_zero(), cob_big_one()};
        return zero;
    }
    CobBig a = numerator;
    CobBig b = denominator;
    while (!cob_big_is_zero(&b)) {
        CobBig quotient, remainder;
        cob_big_divmod(&a, &b, &quotient, &remainder);
        a = b;
        b = remainder;
    }
    CobBig quotient, remainder;
    cob_big_divmod(&numerator, &a, &quotient, &remainder);
    numerator = quotient;
    cob_big_divmod(&denominator, &a, &quotient, &remainder);
    CobNum result = {sign < 0 ? -1 : 1, numerator, quotient};
    return result;
}

CobNum cob_num_parse(const char *text, size_t length) {
    size_t first = 0;
    size_t last = length;
    while (first < last && isspace((unsigned char)text[first])) ++first;
    while (last > first && isspace((unsigned char)text[last - 1])) --last;
    int sign = 1;
    if (first < last && (text[first] == '+' || text[first] == '-')) {
        if (text[first] == '-') sign = -1;
        ++first;
    }
    CobBig numerator = cob_big_zero();
    CobBig denominator = cob_big_one();
    size_t scale = 0;
    int after_point = 0;
    int saw_digit = 0;
    for (size_t i = first; i < last; ++i) {
        unsigned char ch = (unsigned char)text[i];
        if (ch == '.' && !after_point) {
            after_point = 1;
        } else if (ch >= '0' && ch <= '9') {
            cob_big_push(&numerator, ch - '0');
            if (after_point) ++scale;
            saw_digit = 1;
        } else {
            cob_fail("invalid numeric input");
        }
    }
    if (!saw_digit) cob_fail("invalid numeric input");
    cob_big_shift(&denominator, scale);
    return cob_num_make(sign, numerator, denominator);
}

CobNum cob_num_integer(long long number) {
    int sign = number < 0 ? -1 : 1;
    unsigned long long magnitude = number < 0
        ? (unsigned long long)(-(number + 1)) + 1
        : (unsigned long long)number;
    CobBig numerator = cob_big_zero();
    numerator.len = 0;
    do {
        numerator.digit[numerator.len++] = (unsigned char)(magnitude % 10);
        magnitude /= 10;
    } while (magnitude != 0);
    return cob_num_make(sign, numerator, cob_big_one());
}

CobNum cob_num_negate(CobNum number) {
    number.sign = -number.sign;
    return number;
}

CobNum cob_num_add(CobNum left, CobNum right) {
    if (left.sign == 0) return right;
    if (right.sign == 0) return left;
    CobBig a = cob_big_multiply(left.numerator, right.denominator);
    CobBig b = cob_big_multiply(right.numerator, left.denominator);
    CobBig denominator = cob_big_multiply(left.denominator, right.denominator);
    if (left.sign == right.sign) {
        return cob_num_make(left.sign, cob_big_add(a, b), denominator);
    }
    if (cob_big_compare(&a, &b) >= 0) {
        return cob_num_make(left.sign, cob_big_subtract(a, b), denominator);
    }
    return cob_num_make(right.sign, cob_big_subtract(b, a), denominator);
}

CobNum cob_num_subtract(CobNum left, CobNum right) {
    return cob_num_add(left, cob_num_negate(right));
}

CobNum cob_num_multiply(CobNum left, CobNum right) {
    return cob_num_make(left.sign * right.sign,
        cob_big_multiply(left.numerator, right.numerator),
        cob_big_multiply(left.denominator, right.denominator));
}

CobNum cob_num_divide(CobNum left, CobNum right) {
    if (right.sign == 0) cob_fail("division by zero");
    return cob_num_make(left.sign * right.sign,
        cob_big_multiply(left.numerator, right.denominator),
        cob_big_multiply(left.denominator, right.numerator));
}

CobNum cob_num_divide_checked(CobNum left, CobNum right, int *size_error) {
    if (right.sign == 0) {
        if (size_error != NULL) *size_error = 1;
        return cob_num_integer(0);
    }
    return cob_num_divide(left, right);
}

int cob_num_compare(CobNum left, CobNum right) {
    if (left.sign != right.sign) return left.sign < right.sign ? -1 : 1;
    if (left.sign == 0) return 0;
    CobBig a = cob_big_multiply(left.numerator, right.denominator);
    CobBig b = cob_big_multiply(right.numerator, left.denominator);
    return left.sign * cob_big_compare(&a, &b);
}

long long cob_num_to_integer(CobNum value) {
    CobBig one = cob_big_one();
    if (cob_big_compare(&value.denominator, &one) != 0) {
        cob_fail("index must be an integer");
    }
    unsigned long long magnitude = cob_big_to_unsigned(&value.numerator);
    if (magnitude > (unsigned long long)LLONG_MAX) {
        cob_fail("index exceeds runtime limits");
    }
    return value.sign < 0 ? -(long long)magnitude : (long long)magnitude;
}

size_t cob_index(CobNum value, size_t count) {
    long long index = cob_num_to_integer(value);
    if (index < 1 || (unsigned long long)index > count) {
        cob_fail("table subscript out of bounds");
    }
    return (size_t)(index - 1);
}

long long cob_index_add(long long left, long long right) {
    if ((right > 0 && left > LLONG_MAX - right) ||
        (right < 0 && left < LLONG_MIN - right)) {
        cob_fail("index arithmetic overflow");
    }
    return left + right;
}

long long cob_index_subtract(long long left, long long right) {
    if ((right > 0 && left < LLONG_MIN + right) ||
        (right < 0 && left > LLONG_MAX + right)) {
        cob_fail("index arithmetic overflow");
    }
    return left - right;
}

int cob_power_compare(const CobBig *candidate,
                                    unsigned long long root,
                                    const CobBig *denominator,
                                    const CobBig *limit) {
    CobBig power, product;
    if (!cob_big_power_try(*candidate, root, &power) ||
        !cob_big_multiply_try(&power, denominator, &product)) return 1;
    return cob_big_compare(&product, limit);
}

CobNum cob_num_power(CobNum base, CobNum exponent,
                                  size_t target_scale) {
    unsigned long long power = cob_big_to_unsigned(&exponent.numerator);
    unsigned long long root = cob_big_to_unsigned(&exponent.denominator);
    if (power == 0) return cob_num_integer(1);
    if (base.sign == 0) {
        if (exponent.sign < 0) cob_fail("zero to a negative power");
        return cob_num_integer(0);
    }
    if (root != 1 && base.sign < 0) {
        cob_fail("fractional power of a negative value");
    }
    CobBig numerator, denominator;
    if (!cob_big_power_try(base.numerator, power, &numerator) ||
        !cob_big_power_try(base.denominator, power, &denominator)) {
        cob_fail("power precision exceeded");
    }
    if (exponent.sign < 0) {
        CobBig temporary = numerator;
        numerator = denominator;
        denominator = temporary;
    }
    if (root == 1) {
        int sign = base.sign < 0 && (power & 1U) != 0 ? -1 : 1;
        return cob_num_make(sign, numerator, denominator);
    }
    if (target_scale != 0 && root > COB_BIG_CAP / target_scale) {
        cob_fail("power precision exceeded");
    }
    cob_big_shift(&numerator, target_scale * (size_t)root);
    CobBig low = cob_big_zero();
    CobBig high = cob_big_one();
    while (cob_power_compare(&high, root, &denominator, &numerator) <= 0) {
        low = high;
        CobBig doubled;
        if (!cob_big_add_try(&high, &high, &doubled)) {
            cob_fail("power precision exceeded");
        }
        high = doubled;
    }
    CobBig one = cob_big_one();
    while (1) {
        CobBig distance = cob_big_subtract(high, low);
        if (cob_big_compare(&distance, &one) <= 0) break;
        CobBig middle = cob_big_half(cob_big_add(low, high));
        if (cob_power_compare(&middle, root, &denominator, &numerator) <= 0) {
            low = middle;
        } else {
            high = middle;
        }
    }
    CobBig scale = cob_big_one();
    cob_big_shift(&scale, target_scale);
    return cob_num_make(1, low, scale);
}

CobNum cob_num_power_checked(CobNum base, CobNum exponent,
                             size_t target_scale, int *size_error) {
    unsigned long long root = cob_big_to_unsigned(&exponent.denominator);
    if ((base.sign == 0 && exponent.sign < 0) ||
        (root != 1 && base.sign < 0)) {
        if (size_error != NULL) *size_error = 1;
        return cob_num_integer(0);
    }
    return cob_num_power(base, exponent, target_scale);
}

CobField cob_field(unsigned char *data, size_t length,
                                 size_t digits, size_t scale, int kind,
                                 int is_signed, const char *picture) {
    CobField field = {data, length, digits, scale, kind, is_signed, picture};
    return field;
}

CobText cob_text(const void *data, size_t length) {
    CobText text = {(const unsigned char *)data, length};
    return text;
}

CobText cob_field_text(CobField field) {
    return cob_text(field.data, field.length);
}

CobNum cob_load(CobField field) {
    CobBig number = cob_big_zero();
    CobBig denominator = cob_big_one();
    int sign = 1;
    if (field.kind == 1) {
        for (size_t i = 0; i < field.length; ++i) {
            unsigned char ch = field.data[i];
            if (field.is_signed && i + 1 == field.length) {
                const char *overpunch = "pqrstuvwxy";
                const char *negative = ch == 0 ? NULL : strchr(overpunch, ch);
                if (negative != NULL) {
                    sign = -1;
                    ch = (unsigned char)('0' + (negative - overpunch));
                }
            }
            if (ch < '0' || ch > '9') cob_fail("invalid numeric field");
            cob_big_push(&number, ch - '0');
        }
    } else if (field.kind == 2) {
        size_t dollar_count = 0;
        size_t plus_count = 0;
        size_t minus_count = 0;
        for (const char *p = field.picture; *p != '\0'; ++p) {
            if (*p == '$') ++dollar_count;
            else if (*p == '+') ++plus_count;
            else if (*p == '-') ++minus_count;
        }
        size_t seen_dollar = 0;
        size_t seen_plus = 0;
        size_t seen_minus = 0;
        size_t position = 0;
        for (const char *pic = field.picture; *pic != '\0'; ++pic) {
            if (*pic == 'S' || *pic == 'V' || *pic == 'P') continue;
            if (position >= field.length) cob_fail("invalid edited field");
            unsigned char ch = field.data[position++];
            if (*pic == '9' || *pic == 'Z' || *pic == '*') {
                if (ch >= '0' && ch <= '9') cob_big_push(&number, ch - '0');
                else if (ch == ' ' || ch == '*') cob_big_push(&number, 0);
                else cob_fail("invalid edited numeric field");
            } else if (*pic == '$' || *pic == '+' || *pic == '-') {
                if ((*pic == '+' || *pic == '-') && ch == '-') {
                    sign = -1;
                }
                size_t count = *pic == '$' ? dollar_count
                    : (*pic == '+' ? plus_count : minus_count);
                size_t *seen = *pic == '$' ? &seen_dollar
                    : (*pic == '+' ? &seen_plus : &seen_minus);
                if (count > 1 && (*seen)++ > 0) {
                    if (ch >= '0' && ch <= '9') cob_big_push(&number, ch - '0');
                    else if (ch == ' ' || ch == '$' || ch == '+' || ch == '-') {
                        cob_big_push(&number, 0);
                    } else cob_fail("invalid edited numeric field");
                }
            }
        }
    } else {
        cob_fail("non-numeric field used as a number");
    }
    cob_big_shift(&denominator, field.scale);
    return cob_num_make(sign, number, denominator);
}

int cob_store_rounded(CobField field, CobNum number, int keep_on_size,
                      int rounded) {
    if ((field.kind != 1 && field.kind != 2) || field.digits == 0 ||
        field.digits > COB_BIG_CAP) cob_fail("invalid numeric destination");
    CobBig scaled = number.numerator;
    cob_big_shift(&scaled, field.scale);
    CobBig integer, remainder;
    cob_big_divmod(&scaled, &number.denominator, &integer, &remainder);
    if (rounded && !cob_big_is_zero(&remainder)) {
        CobBig twice;
        if (!cob_big_add_try(&remainder, &remainder, &twice) ||
            cob_big_compare(&twice, &number.denominator) >= 0) {
            CobBig one = cob_big_one();
            CobBig bumped;
            if (!cob_big_add_try(&integer, &one, &bumped)) {
                if (keep_on_size) return 1;
                cob_fail("decimal precision exceeded");
            }
            integer = bumped;
        }
    }
    int overflow = integer.len > field.digits;
    if (overflow && keep_on_size) return 1;
    if (field.kind == 1) {
        if (field.length != field.digits) cob_fail("invalid numeric picture");
        memset(field.data, '0', field.length);
        for (size_t i = 0; i < field.digits && i < integer.len; ++i) {
            field.data[field.length - 1 - i] = (unsigned char)('0' + integer.digit[i]);
        }
        if (field.is_signed && number.sign < 0) {
            unsigned digit = field.data[field.length - 1] - '0';
            field.data[field.length - 1] = (unsigned char)"pqrstuvwxy"[digit];
        }
    } else {
        unsigned char digits[COB_BIG_CAP];
        memset(digits, '0', field.digits);
        for (size_t i = 0; i < field.digits && i < integer.len; ++i) {
            digits[field.digits - 1 - i] = (unsigned char)('0' + integer.digit[i]);
        }
        size_t dollar_count = 0;
        size_t plus_count = 0;
        size_t minus_count = 0;
        for (const char *p = field.picture; *p != '\0'; ++p) {
            if (*p == '$') ++dollar_count;
            else if (*p == '+') ++plus_count;
            else if (*p == '-') ++minus_count;
        }
        size_t seen_dollar = 0;
        size_t seen_plus = 0;
        size_t seen_minus = 0;
        int has_float = 0;
        int float_placed = 0;
        size_t last_float_pos = 0;
        unsigned char float_char = ' ';
        int star_suppress = 0;
        size_t position = 0;
        size_t digit = 0;
        int significant = 0;
        for (const char *pic = field.picture; *pic != '\0'; ++pic) {
            if (*pic == 'S' || *pic == 'V' || *pic == 'P') continue;
            if (position >= field.length) cob_fail("invalid edited picture");
            if (*pic == '9') {
                if (digit >= field.digits) cob_fail("invalid edited picture");
                unsigned char ch = digits[digit++];
                if (has_float && !float_placed) {
                    field.data[last_float_pos] = float_char;
                    float_placed = 1;
                }
                significant = 1;
                field.data[position++] = ch;
            } else if (*pic == 'Z' || *pic == '*') {
                if (*pic == '*') star_suppress = 1;
                if (digit >= field.digits) cob_fail("invalid edited picture");
                unsigned char ch = digits[digit++];
                if (ch != '0') significant = 1;
                field.data[position++] = significant ? ch : (*pic == '*' ? '*' : ' ');
            } else if (*pic == '.') {
                if (has_float && !float_placed) {
                    field.data[last_float_pos] = float_char;
                    float_placed = 1;
                }
                significant = 1;
                field.data[position++] = '.';
            } else if (*pic == ',') {
                field.data[position] = significant ? ',' : (star_suppress ? '*' : ' ');
                if (!significant && has_float && !float_placed) {
                    last_float_pos = position;
                }
                ++position;
            } else if (*pic == 'B') {
                field.data[position++] = ' ';
            } else if (*pic == '0' || *pic == '/') {
                field.data[position++] = (unsigned char)*pic;
            } else if (*pic == '$' || *pic == '+' || *pic == '-') {
                size_t count = *pic == '$' ? dollar_count
                    : (*pic == '+' ? plus_count : minus_count);
                size_t *seen = *pic == '$' ? &seen_dollar
                    : (*pic == '+' ? &seen_plus : &seen_minus);
                unsigned char sym = *pic == '$'
                    ? '$'
                    : (*pic == '+'
                        ? (unsigned char)(number.sign < 0 ? '-' : '+')
                        : (unsigned char)(number.sign < 0 ? '-' : ' '));
                if (count == 1) {
                    field.data[position++] = sym;
                } else if ((*seen)++ == 0) {
                    has_float = 1;
                    float_char = sym;
                    last_float_pos = position;
                    field.data[position++] = ' ';
                } else {
                    if (digit >= field.digits) cob_fail("invalid edited picture");
                    unsigned char ch = digits[digit++];
                    if (!significant && ch == '0') {
                        last_float_pos = position;
                        field.data[position++] = ' ';
                    } else {
                        if (!float_placed) {
                            field.data[last_float_pos] = float_char;
                            float_placed = 1;
                        }
                        significant = 1;
                        field.data[position++] = ch;
                    }
                }
            } else {
                field.data[position++] = (unsigned char)*pic;
            }
        }
    }
    return overflow;
}

int cob_store(CobField field, CobNum number, int keep_on_size) {
    return cob_store_rounded(field, number, keep_on_size, 0);
}

void cob_move_text(CobField destination, CobText source) {
    size_t length = destination.length < source.length
        ? destination.length : source.length;
    memmove(destination.data, source.data, length);
    memset(destination.data + length, ' ', destination.length - length);
}

void cob_fill(CobField destination, int byte) {
    memset(destination.data, byte, destination.length);
}

void cob_fill_all(CobField destination, CobText pattern) {
    if (pattern.length == 0) {
        memset(destination.data, ' ', destination.length);
        return;
    }
    for (size_t i = 0; i < destination.length; ++i) {
        destination.data[i] = pattern.data[i % pattern.length];
    }
}

void cob_move_num_to_text(CobField destination, CobNum value) {
    memset(destination.data, ' ', destination.length);
    size_t pos = 0;
    if (value.sign < 0 && pos < destination.length) {
        destination.data[pos++] = '-';
    }
    CobBig quotient, remainder;
    cob_big_divmod(&value.numerator, &value.denominator, &quotient, &remainder);
    for (size_t i = quotient.len; i-- > 0 && pos < destination.length;) {
        destination.data[pos++] = (unsigned char)('0' + quotient.digit[i]);
    }
    if (!cob_big_is_zero(&remainder) && pos < destination.length) {
        destination.data[pos++] = '.';
        while (!cob_big_is_zero(&remainder) && pos < destination.length &&
               remainder.len < COB_BIG_CAP) {
            cob_big_shift(&remainder, 1);
            CobBig digit, next_rem;
            cob_big_divmod(&remainder, &value.denominator, &digit, &next_rem);
            unsigned d = digit.len > 0 ? digit.digit[0] : 0U;
            destination.data[pos++] = (unsigned char)('0' + d);
            remainder = next_rem;
        }
    }
}

unsigned char *cob_copy_text(CobText source) {
    unsigned char *copy = malloc(source.length == 0 ? 1 : source.length);
    if (copy == NULL) cob_fail("out of memory");
    memcpy(copy, source.data, source.length);
    return copy;
}

void cob_move_upper(CobField destination, CobText source) {
    size_t length = destination.length < source.length
        ? destination.length : source.length;
    memmove(destination.data, source.data, length);
    for (size_t i = 0; i < length; ++i) {
        destination.data[i] = (unsigned char)toupper(destination.data[i]);
    }
    memset(destination.data + length, ' ', destination.length - length);
}

int cob_text_compare(CobText left, CobText right) {
    size_t length = left.length > right.length ? left.length : right.length;
    for (size_t i = 0; i < length; ++i) {
        unsigned char a = i < left.length ? left.data[i] : ' ';
        unsigned char b = i < right.length ? right.data[i] : ' ';
        if (a != b) return a < b ? -1 : 1;
    }
    return 0;
}

int cob_text_compare_fill(CobText text, int fill_byte) {
    unsigned char target = (unsigned char)fill_byte;
    for (size_t i = 0; i < text.length; ++i) {
        if (text.data[i] != target) {
            return text.data[i] < target ? -1 : 1;
        }
    }
    return 0;
}

CobField cob_refmod(CobField base, CobNum start, int has_length, CobNum length) {
    long long start_pos = cob_num_to_integer(start);
    if (start_pos < 1 || (unsigned long long)start_pos > base.length) {
        cob_fail("reference modification out of bounds");
    }
    size_t offset = (size_t)(start_pos - 1);
    size_t slice_len = base.length - offset;
    if (has_length) {
        long long req = cob_num_to_integer(length);
        if (req < 1 || (unsigned long long)req > base.length - offset) {
            cob_fail("reference modification out of bounds");
        }
        slice_len = (size_t)req;
    }
    return cob_field(base.data + offset, slice_len, 0, 0, 0, 0, "");
}

static unsigned char *cob_scratch_slot(size_t length) {
    static unsigned char *slots[8] = {NULL};
    static size_t caps[8] = {0};
    static size_t next = 0;
    size_t idx = next;
    next = (next + 1) & 7U;
    size_t need = length == 0 ? 1 : length;
    if (need > caps[idx]) {
        unsigned char *resized = realloc(slots[idx], need);
        if (resized == NULL) cob_fail("out of memory");
        slots[idx] = resized;
        caps[idx] = need;
    }
    return slots[idx];
}

CobText cob_func_upper(CobText source) {
    unsigned char *buf = cob_scratch_slot(source.length);
    for (size_t i = 0; i < source.length; ++i) {
        buf[i] = (unsigned char)toupper(source.data[i]);
    }
    return cob_text(buf, source.length);
}

CobText cob_func_lower(CobText source) {
    unsigned char *buf = cob_scratch_slot(source.length);
    for (size_t i = 0; i < source.length; ++i) {
        buf[i] = (unsigned char)tolower(source.data[i]);
    }
    return cob_text(buf, source.length);
}

CobText cob_func_reverse(CobText source) {
    unsigned char *buf = cob_scratch_slot(source.length);
    for (size_t i = 0; i < source.length; ++i) {
        buf[i] = source.data[source.length - 1 - i];
    }
    return cob_text(buf, source.length);
}

CobNum cob_func_ord(CobText text) {
    if (text.length == 0) cob_fail("empty FUNCTION ORD argument");
    return cob_num_integer((long long)text.data[0] + 1);
}

CobNum cob_func_mod(CobNum left, CobNum right, int *size_error) {
    if (right.sign == 0) {
        if (size_error != NULL) {
            *size_error = 1;
            return cob_num_integer(0);
        }
        cob_fail("division by zero");
    }
    CobNum q = cob_num_divide(left, right);
    CobBig int_mag, rem;
    cob_big_divmod(&q.numerator, &q.denominator, &int_mag, &rem);
    if (q.sign < 0 && !cob_big_is_zero(&rem)) {
        CobBig one = cob_big_one();
        int_mag = cob_big_add(int_mag, one);
    }
    CobNum floored = cob_big_is_zero(&int_mag)
        ? cob_num_integer(0)
        : cob_num_make(q.sign < 0 ? -1 : 1, int_mag, cob_big_one());
    return cob_num_subtract(left, cob_num_multiply(right, floored));
}

CobNum cob_func_integer_of_date(CobNum value) {
    long long ymd = cob_num_to_integer(value);
    if (ymd < 16010101 || ymd > 99991231) {
        cob_fail("invalid date for INTEGER-OF-DATE");
    }
    long long y = ymd / 10000;
    long long m = (ymd % 10000) / 100;
    long long d = ymd % 100;
    if (m < 1 || m > 12 || d < 1 || d > 31) {
        cob_fail("invalid date for INTEGER-OF-DATE");
    }
    y -= (m <= 2) ? 1 : 0;
    long long era = y / 400;
    long long yoe = y - era * 400;
    long long doy = (153 * (m + (m > 2 ? -3 : 9)) + 2) / 5 + d - 1;
    long long doe = yoe * 365 + yoe / 4 - yoe / 100 + doy;
    long long civil_days = era * 146097 + doe;
    return cob_num_integer(civil_days - 584693);
}

int cob_check_class(CobText text, int class_kind, int allow_overpunch) {
    if (text.length == 0) return 0;
    for (size_t i = 0; i < text.length; ++i) {
        unsigned char ch = text.data[i];
        switch (class_kind) {
            case COB_CLASS_NUMERIC:
                if (ch >= '0' && ch <= '9') break;
                if (allow_overpunch && i + 1 == text.length && ch >= 'p' && ch <= 'y') break;
                return 0;
            case COB_CLASS_ALPHABETIC:
                if (ch == ' ' || (ch >= 'A' && ch <= 'Z') || (ch >= 'a' && ch <= 'z')) break;
                return 0;
            case COB_CLASS_ALPHABETIC_UPPER:
                if (ch == ' ' || (ch >= 'A' && ch <= 'Z')) break;
                return 0;
            case COB_CLASS_ALPHABETIC_LOWER:
                if (ch == ' ' || (ch >= 'a' && ch <= 'z')) break;
                return 0;
            default:
                return 0;
        }
    }
    return 1;
}

void cob_display(const char *text, size_t length) {
    if (fwrite(text, 1, length, stdout) != length) {
        cob_fail("cannot write to stdout");
    }
}

void cob_display_field(CobField field) {
    if (field.kind == 1 && field.is_signed && field.length != 0) {
        unsigned char last = field.data[field.length - 1];
        const char *overpunch = "pqrstuvwxy";
        const char *negative = last == 0 ? NULL : strchr(overpunch, last);
        char sign = negative == NULL ? '+' : '-';
        cob_display(&sign, 1);
        cob_display((const char *)field.data, field.length - 1);
        char digit = negative == NULL ? (char)last
            : (char)('0' + (negative - overpunch));
        cob_display(&digit, 1);
    } else {
        cob_display((const char *)field.data, field.length);
    }
}

void cob_display_index(long long value) {
    char buffer[128];
    int length = snprintf(buffer, sizeof(buffer), "%lld", value);
    if (length < 0 || (size_t)length >= sizeof(buffer)) {
        cob_fail("cannot format index");
    }
    cob_display(buffer, (size_t)length);
}

void cob_display_num(CobNum value) {
    if (value.sign < 0) cob_display("-", 1);
    CobBig q, r;
    cob_big_divmod(&value.numerator, &value.denominator, &q, &r);
    char buf[COB_BIG_CAP];
    size_t len = 0;
    for (size_t i = q.len; i-- > 0;) {
        buf[len++] = (char)('0' + q.digit[i]);
    }
    cob_display(buf, len);
    if (!cob_big_is_zero(&r)) {
        cob_display(".", 1);
        char fbuf[32];
        size_t flen = 0;
        while (!cob_big_is_zero(&r) && flen < 18 && r.len < COB_BIG_CAP) {
            cob_big_shift(&r, 1);
            CobBig d, next_r;
            cob_big_divmod(&r, &value.denominator, &d, &next_r);
            unsigned dig = d.len > 0 ? d.digit[0] : 0U;
            fbuf[flen++] = (char)('0' + dig);
            r = next_r;
        }
        cob_display(fbuf, flen);
    }
}

void cob_accept(CobField field) {
    if (fflush(stdout) != 0) cob_fail("cannot flush stdout");
    size_t capacity = 128;
    size_t length = 0;
    char *line = malloc(capacity);
    if (line == NULL) cob_fail("out of memory");
    int ch;
    while ((ch = getchar()) != EOF && ch != '\n') {
        if (length == capacity) {
            if (capacity > (size_t)-1 / 2) cob_fail("input is too long");
            capacity *= 2;
            char *larger = realloc(line, capacity);
            if (larger == NULL) cob_fail("out of memory");
            line = larger;
        }
        line[length++] = (char)ch;
    }
    if (ch == EOF && length == 0) {
        free(line);
        cob_fail("end of input during ACCEPT");
    }
    if (length != 0 && line[length - 1] == '\r') --length;
    if (field.kind == 1 || field.kind == 2) {
        CobNum value = cob_num_parse(line, length);
        (void)cob_store(field, value, 0);
    } else {
        cob_move_text(field, cob_text(line, length));
    }
    free(line);
}

void cob_accept_from(CobField target, int mode) {
    struct timespec ts;
    if (timespec_get(&ts, TIME_UTC) == 0) cob_fail("cannot read system clock");
    struct tm *tm = localtime(&ts.tv_sec);
    if (tm == NULL) cob_fail("cannot convert local time");
    int year = tm->tm_year + 1900;
    int month = tm->tm_mon + 1;
    int day = tm->tm_mday;
    int yday = tm->tm_yday + 1;
    int dow = tm->tm_wday == 0 ? 7 : tm->tm_wday;
    int hour = tm->tm_hour;
    int min = tm->tm_min;
    int sec = tm->tm_sec > 59 ? 59 : tm->tm_sec;
    int csec = (int)(ts.tv_nsec / 10000000L);
    char buf[32];
    int written = 0;
    switch (mode) {
        case 0:
            written = snprintf(buf, sizeof(buf), "%02d%02d%02d", year % 100, month, day);
            break;
        case 1:
            written = snprintf(buf, sizeof(buf), "%04d%02d%02d", year, month, day);
            break;
        case 2:
            written = snprintf(buf, sizeof(buf), "%02d%03d", year % 100, yday);
            break;
        case 3:
            written = snprintf(buf, sizeof(buf), "%04d%03d", year, yday);
            break;
        case 4:
            written = snprintf(buf, sizeof(buf), "%d", dow);
            break;
        case 5:
            written = snprintf(buf, sizeof(buf), "%02d%02d%02d%02d", hour, min, sec, csec);
            break;
        default:
            cob_fail("invalid ACCEPT FROM mode");
            return;
    }
    if (written <= 0 || (size_t)written >= sizeof(buf)) {
        cob_fail("cannot format date/time");
    }
    if (target.kind == 1 || target.kind == 2) {
        (void)cob_store(target, cob_num_parse(buf, (size_t)written), 0);
    } else {
        cob_move_text(target, cob_text(buf, (size_t)written));
    }
}

int cob_find(CobText text, CobText pattern, size_t start, size_t end,
             size_t *position) {
    if (pattern.length == 0) cob_fail("empty INSPECT pattern");
    if (pattern.length > end - start) return 0;
    for (size_t i = start; i <= end - pattern.length; ++i) {
        if (memcmp(text.data + i, pattern.data, pattern.length) == 0) {
            *position = i;
            return 1;
        }
    }
    return 0;
}

CobRegion cob_inspect_region(CobField target, int has_after, CobText after,
                             int has_before, CobText before) {
    CobText text = cob_field_text(target);
    CobRegion region = {0, target.length};
    size_t position;
    if (has_after) {
        if (!cob_find(text, after, 0, target.length, &position)) {
            region.start = region.end;
            return region;
        }
        region.start = position + after.length;
    }
    if (has_before && cob_find(text, before, region.start, region.end, &position)) {
        region.end = position;
    }
    return region;
}

void cob_inspect_tally(CobField target, CobField counter, int mode,
                       CobText pattern, int has_after, CobText after,
                       int has_before, CobText before) {
    CobRegion region = cob_inspect_region(target, has_after, after, has_before, before);
    size_t count = 0;
    if (mode == COB_INSPECT_CHARACTERS) {
        count = region.end - region.start;
    } else {
        if (pattern.length == 0) cob_fail("empty INSPECT pattern");
        size_t position = region.start;
        while (position < region.end && pattern.length <= region.end - position) {
            if (memcmp(target.data + position, pattern.data, pattern.length) == 0) {
                ++count;
                position += pattern.length;
                if (mode == COB_INSPECT_FIRST) break;
            } else {
                if (mode == COB_INSPECT_LEADING) break;
                ++position;
            }
        }
    }
    if (count > (size_t)LLONG_MAX) cob_fail("INSPECT count exceeds runtime limits");
    CobNum result = cob_num_add(cob_load(counter), cob_num_integer((long long)count));
    (void)cob_store(counter, result, 0);
}

void cob_inspect_replace(CobField target, int mode, CobText pattern, CobText by,
                         int has_after, CobText after, int has_before,
                         CobText before) {
    CobRegion region = cob_inspect_region(target, has_after, after, has_before, before);
    if (mode == COB_INSPECT_CHARACTERS) {
        if (by.length != 1) cob_fail("INSPECT CHARACTERS replacement must have length 1");
        memset(target.data + region.start, by.data[0], region.end - region.start);
        return;
    }
    if (pattern.length == 0 || pattern.length != by.length) {
        cob_fail("INSPECT replacement lengths must be equal and nonzero");
    }
    unsigned char *pattern_copy = cob_copy_text(pattern);
    unsigned char *by_copy = cob_copy_text(by);
    size_t position = region.start;
    while (position < region.end && pattern.length <= region.end - position) {
        if (memcmp(target.data + position, pattern_copy, pattern.length) == 0) {
            memcpy(target.data + position, by_copy, by.length);
            position += pattern.length;
            if (mode == COB_INSPECT_FIRST) break;
        } else {
            if (mode == COB_INSPECT_LEADING) break;
            ++position;
        }
    }
    free(by_copy);
    free(pattern_copy);
}

void cob_inspect_convert(CobField target, CobText from, CobText to,
                         int has_after, CobText after, int has_before,
                         CobText before) {
    CobRegion region = cob_inspect_region(target, has_after, after, has_before, before);
    if (from.length != to.length) cob_fail("INSPECT conversion lengths must match");
    unsigned char *from_copy = cob_copy_text(from);
    unsigned char *to_copy = cob_copy_text(to);
    for (size_t i = region.start; i < region.end; ++i) {
        for (size_t j = 0; j < from.length; ++j) {
            if (target.data[i] == from_copy[j]) {
                target.data[i] = to_copy[j];
                break;
            }
        }
    }
    free(to_copy);
    free(from_copy);
}

void cob_inspect_replace_multi(CobField target, const CobInspectRule *rules,
                               size_t rule_count) {
    if (rule_count == 0) return;
    CobRegion *regions = malloc(rule_count * sizeof(CobRegion));
    unsigned char **pat_copies = calloc(rule_count, sizeof(unsigned char *));
    unsigned char **by_copies = calloc(rule_count, sizeof(unsigned char *));
    int *first_done = calloc(rule_count, sizeof(int));
    int *leading_stopped = calloc(rule_count, sizeof(int));
    size_t *leading_pos = calloc(rule_count, sizeof(size_t));
    if (!regions || !pat_copies || !by_copies || !first_done ||
        !leading_stopped || !leading_pos) {
        cob_fail("out of memory");
    }
    for (size_t r = 0; r < rule_count; ++r) {
        if (rules[r].mode == COB_INSPECT_CHARACTERS) {
            if (rules[r].by.length != 1) {
                cob_fail("INSPECT CHARACTERS replacement must have length 1");
            }
        } else if (rules[r].pattern.length == 0 ||
                   rules[r].pattern.length != rules[r].by.length) {
            cob_fail("INSPECT replacement lengths must be equal and nonzero");
        }
        regions[r] = cob_inspect_region(target, rules[r].has_after, rules[r].after,
                                        rules[r].has_before, rules[r].before);
        if (rules[r].mode != COB_INSPECT_CHARACTERS) {
            pat_copies[r] = cob_copy_text(rules[r].pattern);
        }
        by_copies[r] = cob_copy_text(rules[r].by);
        leading_pos[r] = regions[r].start;
    }
    unsigned char *orig = cob_copy_text(cob_field_text(target));
    size_t pos = 0;
    while (pos < target.length) {
        int matched = 0;
        for (size_t r = 0; r < rule_count; ++r) {
            if (pos < regions[r].start || pos >= regions[r].end) continue;
            if (rules[r].mode == COB_INSPECT_CHARACTERS) {
                target.data[pos] = by_copies[r][0];
                ++pos;
                matched = 1;
                break;
            }
            if (rules[r].mode == COB_INSPECT_FIRST && first_done[r]) continue;
            if (rules[r].mode == COB_INSPECT_LEADING) {
                if (leading_stopped[r] || pos != leading_pos[r]) continue;
            }
            size_t plen = rules[r].pattern.length;
            if (plen <= regions[r].end - pos &&
                memcmp(orig + pos, pat_copies[r], plen) == 0) {
                memcpy(target.data + pos, by_copies[r], plen);
                if (rules[r].mode == COB_INSPECT_FIRST) first_done[r] = 1;
                if (rules[r].mode == COB_INSPECT_LEADING) leading_pos[r] = pos + plen;
                pos += plen;
                matched = 1;
                break;
            }
            if (rules[r].mode == COB_INSPECT_LEADING) leading_stopped[r] = 1;
        }
        if (!matched) ++pos;
    }
    free(orig);
    for (size_t r = 0; r < rule_count; ++r) {
        free(pat_copies[r]);
        free(by_copies[r]);
    }
    free(leading_pos);
    free(leading_stopped);
    free(first_done);
    free(by_copies);
    free(pat_copies);
    free(regions);
}

int cob_string_append(CobField target, CobText piece, int has_delim,
                      CobText delim, long long *pointer) {
    if (*pointer < 1 || (unsigned long long)*pointer > target.length) return 1;
    size_t copy_len = piece.length;
    if (has_delim && delim.length > 0) {
        size_t pos = 0;
        if (cob_find(piece, delim, 0, piece.length, &pos)) copy_len = pos;
    }
    for (size_t i = 0; i < copy_len; ++i) {
        if (*pointer < 1 || (unsigned long long)*pointer > target.length) return 1;
        target.data[*pointer - 1] = piece.data[i];
        ++(*pointer);
    }
    return 0;
}

int cob_unstring_next(CobText source, const CobDelimiter *delims,
                      size_t delim_count, long long *pointer,
                      CobText *out_field, CobText *out_delim) {
    if (*pointer < 1 || (unsigned long long)*pointer > source.length) return 0;
    size_t start = (size_t)(*pointer - 1);
    size_t rest_len = source.length - start;
    size_t best_len = rest_len;
    size_t skip_len = 0;
    *out_delim = cob_text("", 0);
    for (size_t i = 0; i < delim_count; ++i) {
        CobText pat = delims[i].pattern;
        if (pat.length == 0) continue;
        size_t pos = 0;
        if (cob_find(source, pat, start, source.length, &pos)) {
            size_t rel = pos - start;
            if (rel < best_len) {
                best_len = rel;
                *out_delim = pat;
                if (delims[i].all) {
                    size_t run = 0;
                    while (best_len + run + pat.length <= rest_len &&
                           memcmp(source.data + start + best_len + run,
                                  pat.data, pat.length) == 0) {
                        run += pat.length;
                    }
                    skip_len = run;
                } else {
                    skip_len = pat.length;
                }
            }
        }
    }
    *out_field = cob_text(source.data + start, best_len);
    *pointer += (long long)(best_len + skip_len);
    return 1;
}

void cob_unstring_store(CobField target, CobText piece) {
    if (target.kind == 1 || target.kind == 2) {
        size_t first = 0;
        size_t last = piece.length;
        while (first < last && isspace((unsigned char)piece.data[first])) ++first;
        while (last > first && isspace((unsigned char)piece.data[last - 1])) --last;
        if (first == last) {
            (void)cob_store(target, cob_num_integer(0), 0);
        } else {
            CobNum value = cob_num_parse((const char *)(piece.data + first),
                                         last - first);
            (void)cob_store(target, value, 0);
        }
    } else {
        cob_move_text(target, piece);
    }
}

int cob_file_status(CobFile *file, int status) {
    if (file->has_status) {
        if (file->status.kind == 0) {
            char text[3];
            if (snprintf(text, sizeof(text), "%02d", status) != 2) {
                cob_fail("invalid file status");
            }
            cob_move_text(file->status, cob_text(text, 2));
        } else {
            (void)cob_store(file->status, cob_num_integer(status), 0);
        }
    }
    return status;
}

void cob_file_check(CobFile *file, int status, int handled) {
    if (status != 0 && status != 2 && !handled && !file->has_status) {
        fprintf(stderr, "COBOL runtime: unhandled file status %02d\n", status);
        exit(EXIT_FAILURE);
    }
}

char *cob_file_name(CobText assignment) {
    size_t length = assignment.length;
    while (length != 0 && assignment.data[length - 1] == ' ') --length;
    if (length == 0 || memchr(assignment.data, 0, length) != NULL) {
        cob_fail("invalid file assignment");
    }
    char *name = malloc(length + 1);
    if (name == NULL) cob_fail("out of memory");
    memcpy(name, assignment.data, length);
    name[length] = '\0';
    return name;
}

static int cob_file_is_indexed(const CobFile *file) {
    return file->indexed || file->organization == COB_ORG_INDEXED;
}

static int cob_file_is_relative_random(const CobFile *file) {
    return file->organization == COB_ORG_RELATIVE &&
        file->access_mode != COB_ACCESS_SEQUENTIAL;
}

static long long cob_num_to_integer_trunc(CobNum value) {
    CobBig quotient, remainder;
    cob_big_divmod(&value.numerator, &value.denominator, &quotient, &remainder);
    unsigned long long magnitude = cob_big_to_unsigned(&quotient);
    if (value.sign < 0) {
        if (magnitude > (unsigned long long)LLONG_MAX + 1ULL) {
            cob_fail("numeric value exceeds runtime limits");
        }
        if (magnitude == (unsigned long long)LLONG_MAX + 1ULL) {
            return LLONG_MIN;
        }
        return -(long long)magnitude;
    }
    if (magnitude > (unsigned long long)LLONG_MAX) {
        cob_fail("numeric value exceeds runtime limits");
    }
    return (long long)magnitude;
}

static void cob_file_free_indexed(CobFile *file) {
    for (size_t i = 0; i < file->idx_count; ++i) {
        free(file->idx_records[i]);
    }
    free(file->idx_records);
    file->idx_records = NULL;
    file->idx_count = 0;
    file->idx_cap = 0;
    file->idx_has_cursor = 0;
    file->idx_cursor = 0;
    file->idx_cursor_pending = 0;
    file->idx_cursor_key = 0;
}

static void cob_file_free_relative(CobFile *file) {
    for (size_t i = 0; i < file->rel_max; ++i) {
        free(file->rel_slots[i]);
    }
    free(file->rel_slots);
    file->rel_slots = NULL;
    file->rel_max = 0;
    file->rel_cap = 0;
    file->rel_cursor = 1;
}

static void cob_idx_append(CobFile *file, const unsigned char *record) {
    if (file->idx_count == file->idx_cap) {
        size_t next_cap = file->idx_cap == 0 ? 8 : file->idx_cap * 2;
        unsigned char **next = realloc(file->idx_records,
                                       next_cap * sizeof(*next));
        if (next == NULL) cob_fail("out of memory");
        file->idx_records = next;
        file->idx_cap = next_cap;
    }
    unsigned char *copy = malloc(file->record_size);
    if (copy == NULL) cob_fail("out of memory");
    memcpy(copy, record, file->record_size);
    file->idx_records[file->idx_count++] = copy;
}

static void cob_rel_ensure(CobFile *file, size_t count) {
    if (count <= file->rel_cap) return;
    size_t next_cap = file->rel_cap == 0 ? 8 : file->rel_cap;
    while (next_cap < count) next_cap *= 2;
    unsigned char **next = realloc(file->rel_slots,
                                   next_cap * sizeof(*next));
    if (next == NULL) cob_fail("out of memory");
    for (size_t i = file->rel_cap; i < next_cap; ++i) {
        next[i] = NULL;
    }
    file->rel_slots = next;
    file->rel_cap = next_cap;
}

static int cob_idx_select(const CobFile *file, size_t key_index,
                          const unsigned char *target_record, int relation,
                          size_t cursor_idx, size_t *out_idx) {
    if (key_index >= file->key_count) return 0;
    const CobKey *key = &file->keys[key_index];
    int has_best = 0;
    size_t best = 0;
    for (size_t i = 0; i < file->idx_count; ++i) {
        const unsigned char *rec = file->idx_records[i];
        int match = 0;
        if (relation == 5) {
            match = 1;
        } else if (relation == 6) {
            int cmp = cob_key_compare(key, rec, file->idx_records[cursor_idx]);
            match = (cmp > 0) || (cmp == 0 && i > cursor_idx);
        } else {
            int cmp = cob_key_compare(key, rec, target_record);
            switch (relation) {
                case COB_START_EQ: match = (cmp == 0); break;
                case COB_START_GT: match = (cmp > 0); break;
                case COB_START_GE: match = (cmp >= 0); break;
                case COB_START_LT: match = (cmp < 0); break;
                case COB_START_LE: match = (cmp <= 0); break;
                default: match = 0; break;
            }
        }
        if (!match) continue;
        if (!has_best) {
            best = i;
            has_best = 1;
        } else {
            int c = cob_key_compare(key, rec, file->idx_records[best]);
            if (c == 0) {
                if (i < best) best = i;
            } else if (relation == COB_START_LT || relation == COB_START_LE) {
                if (c > 0) best = i;
            } else {
                if (c < 0) best = i;
            }
        }
    }
    if (has_best) *out_idx = best;
    return has_best;
}

static int cob_idx_read_status(CobFile *file) {
    if (file->key_duplicates != NULL &&
        file->key_duplicates[file->idx_cursor_key]) {
        size_t next_idx = 0;
        if (cob_idx_select(file, file->idx_cursor_key, NULL, 6,
                           file->idx_cursor, &next_idx) &&
            cob_key_compare(&file->keys[file->idx_cursor_key],
                            file->idx_records[next_idx],
                            file->idx_records[file->idx_cursor]) == 0) {
            return cob_file_status(file, 2);
        }
    }
    return cob_file_status(file, 0);
}

static int cob_write_repeat(FILE *handle, unsigned char byte,
                            long long count) {
    for (long long i = 0; i < count; ++i) {
        if (fputc(byte, handle) == EOF) return 0;
    }
    return 1;
}

int cob_file_open(CobFile *file, CobText assignment, int mode) {
    if (file->handle != NULL) return cob_file_status(file, 41);
    char *name = cob_file_name(assignment);
    int is_indexed = cob_file_is_indexed(file);
    int is_rel_rand = cob_file_is_relative_random(file);
    const char *open_mode;
    switch (mode) {
        case COB_FILE_INPUT: open_mode = "rb"; break;
        case COB_FILE_OUTPUT:
            open_mode = (is_indexed || is_rel_rand) ? "w+b" : "wb";
            break;
        case COB_FILE_IO: open_mode = "r+b"; break;
        case COB_FILE_EXTEND:
            open_mode = is_indexed ? "a+b" : "ab";
            break;
        default:
            free(name);
            cob_fail("invalid OPEN mode");
            return cob_file_status(file, 30);
    }
    errno = 0;
    FILE *handle = fopen(name, open_mode);
    int saved_errno = errno;
    free(name);
    if (handle == NULL) {
        int status = 30;
#ifdef ENOENT
        if ((mode == COB_FILE_INPUT || mode == COB_FILE_IO) &&
            saved_errno == ENOENT) {
            status = 35;
        }
#else
        (void)saved_errno;
#endif
        return cob_file_status(file, status);
    }
    if (is_indexed) {
        cob_file_free_indexed(file);
        if (mode == COB_FILE_INPUT || mode == COB_FILE_IO) {
            unsigned char *buf = malloc(file->record_size);
            if (buf == NULL) cob_fail("out of memory");
            size_t len;
            while ((len = fread(buf, 1, file->record_size, handle)) ==
                   file->record_size) {
                cob_idx_append(file, buf);
            }
            int io_err = (len != 0 || ferror(handle));
            free(buf);
            if (io_err) {
                fclose(handle);
                cob_file_free_indexed(file);
                return cob_file_status(file, 30);
            }
        }
    } else if (is_rel_rand) {
        cob_file_free_relative(file);
        file->rel_cursor = 1;
        if (mode == COB_FILE_INPUT || mode == COB_FILE_IO) {
            unsigned char *buf = malloc(file->record_size);
            if (buf == NULL) cob_fail("out of memory");
            size_t len;
            while ((len = fread(buf, 1, file->record_size, handle)) ==
                   file->record_size) {
                cob_rel_ensure(file, file->rel_max + 1);
                unsigned char *slot = malloc(file->record_size);
                if (slot == NULL) cob_fail("out of memory");
                memcpy(slot, buf, file->record_size);
                file->rel_slots[file->rel_max++] = slot;
            }
            int io_err = (len != 0 || ferror(handle));
            free(buf);
            if (io_err) {
                fclose(handle);
                cob_file_free_relative(file);
                return cob_file_status(file, 30);
            }
        }
    }
    file->handle = handle;
    file->mode = mode;
    return cob_file_status(file, 0);
}

int cob_file_close(CobFile *file) {
    if (file->handle == NULL) return cob_file_status(file, 42);
    int write_err = 0;
    if (cob_file_is_relative_random(file)) {
        if (file->mode == COB_FILE_OUTPUT || file->mode == COB_FILE_IO) {
            if (fseek(file->handle, 0, SEEK_SET) != 0) {
                write_err = 1;
            } else if (file->rel_max > 0) {
                unsigned char *spaces = malloc(file->record_size);
                if (spaces == NULL) cob_fail("out of memory");
                memset(spaces, ' ', file->record_size);
                for (size_t i = 0; i < file->rel_max; ++i) {
                    const unsigned char *src =
                        file->rel_slots[i] != NULL ? file->rel_slots[i] : spaces;
                    if (fwrite(src, 1, file->record_size, file->handle) !=
                        file->record_size) {
                        write_err = 1;
                        break;
                    }
                }
                free(spaces);
            }
            if (!write_err && fflush(file->handle) != 0) write_err = 1;
        }
        cob_file_free_relative(file);
    } else if (cob_file_is_indexed(file)) {
        cob_file_free_indexed(file);
    }
    int result = fclose(file->handle);
    file->handle = NULL;
    file->mode = 0;
    return cob_file_status(file, (!write_err && result == 0) ? 0 : 30);
}

int cob_key_compare(const CobKey *key, const unsigned char *left,
                    const unsigned char *right) {
    if (key->kind == 1) {
        CobField a = cob_field((unsigned char *)(left + key->offset), key->length,
                               key->digits, key->scale, 1, key->is_signed, "");
        CobField b = cob_field((unsigned char *)(right + key->offset), key->length,
                               key->digits, key->scale, 1, key->is_signed, "");
        return cob_num_compare(cob_load(a), cob_load(b));
    }
    return memcmp(left + key->offset, right + key->offset, key->length);
}

int cob_key_equal(const CobKey *key, const unsigned char *left,
                  const unsigned char *right) {
    return cob_key_compare(key, left, right) == 0;
}

static int cob_file_write_core(CobFile *file, int has_advancing, int before,
                               int is_page, CobNum lines) {
    if (file->handle == NULL ||
        (file->mode != COB_FILE_OUTPUT && file->mode != COB_FILE_IO &&
         file->mode != COB_FILE_EXTEND)) {
        return cob_file_status(file, 48);
    }
    unsigned char adv_byte = is_page ? (unsigned char)'\x0c' : (unsigned char)'\n';
    long long adv_count = 1;
    if (has_advancing && !is_page) {
        adv_count = cob_num_to_integer_trunc(lines);
        if (adv_count < 0) return cob_file_status(file, 30);
    }
    if (cob_file_is_indexed(file)) {
        int dup_allowed = 0;
        for (size_t j = 0; j < file->idx_count; ++j) {
            const unsigned char *other = file->idx_records[j];
            for (size_t i = 0; i < file->key_count; ++i) {
                if (cob_key_equal(&file->keys[i], file->record, other)) {
                    if (file->key_duplicates != NULL && file->key_duplicates[i]) {
                        dup_allowed = 1;
                    } else {
                        return cob_file_status(file, 22);
                    }
                }
            }
        }
        if (fseek(file->handle, 0, SEEK_END) != 0) return cob_file_status(file, 30);
        if (has_advancing && !before &&
            !cob_write_repeat(file->handle, adv_byte, adv_count)) {
            return cob_file_status(file, 30);
        }
        if (fwrite(file->record, 1, file->record_size, file->handle) !=
            file->record_size) {
            return cob_file_status(file, 30);
        }
        cob_idx_append(file, file->record);
        if (has_advancing && before &&
            !cob_write_repeat(file->handle, adv_byte, adv_count)) {
            return cob_file_status(file, 30);
        }
        if (fflush(file->handle) != 0) return cob_file_status(file, 30);
        return cob_file_status(file, dup_allowed ? 2 : 0);
    }
    if (file->mode == COB_FILE_IO && fseek(file->handle, 0, SEEK_CUR) != 0) {
        return cob_file_status(file, 30);
    }
    if (has_advancing && !before &&
        !cob_write_repeat(file->handle, adv_byte, adv_count)) {
        return cob_file_status(file, 30);
    }
    if (fwrite(file->record, 1, file->record_size, file->handle) !=
        file->record_size) {
        return cob_file_status(file, 30);
    }
    if (!has_advancing && file->organization == COB_ORG_LINE_SEQUENTIAL) {
        if (fputc('\n', file->handle) == EOF) return cob_file_status(file, 30);
    }
    if (has_advancing && before &&
        !cob_write_repeat(file->handle, adv_byte, adv_count)) {
        return cob_file_status(file, 30);
    }
    if (fflush(file->handle) != 0) return cob_file_status(file, 30);
    return cob_file_status(file, 0);
}

int cob_file_write(CobFile *file) {
    return cob_file_write_core(file, 0, 0, 0, cob_num_integer(0));
}

int cob_file_write_advancing(CobFile *file, int before, int is_page,
                             CobNum lines) {
    return cob_file_write_core(file, 1, before, is_page, lines);
}

int cob_file_find(CobFile *file, size_t key_index, int position_only) {
    if (key_index >= file->key_count) return cob_file_status(file, 23);
    size_t found = 0;
    if (!cob_idx_select(file, key_index, file->record, COB_START_EQ, 0, &found)) {
        if (position_only) {
            file->idx_has_cursor = 0;
            file->idx_cursor_pending = 0;
        }
        return cob_file_status(file, 23);
    }
    if (!position_only) {
        memcpy(file->record, file->idx_records[found], file->record_size);
    }
    file->idx_has_cursor = 1;
    file->idx_cursor = found;
    file->idx_cursor_pending = position_only ? 1 : 0;
    file->idx_cursor_key = key_index;
    return position_only ? cob_file_status(file, 0) : cob_idx_read_status(file);
}

int cob_file_read(CobFile *file, int key_index) {
    if (file->handle == NULL ||
        (file->mode != COB_FILE_INPUT && file->mode != COB_FILE_IO)) {
        return cob_file_status(file, 47);
    }
    if (cob_file_is_indexed(file)) {
        if (key_index >= 0) {
            return cob_file_find(file, (size_t)key_index, 0);
        }
        size_t found = 0;
        if (file->idx_cursor_pending && file->idx_has_cursor) {
            found = file->idx_cursor;
            file->idx_cursor_pending = 0;
        } else {
            int rel = file->idx_has_cursor ? 6 : 5;
            if (!cob_idx_select(file, file->idx_cursor_key, NULL, rel,
                                file->idx_cursor, &found)) {
                return cob_file_status(file, 10);
            }
            file->idx_has_cursor = 1;
            file->idx_cursor = found;
        }
        memcpy(file->record, file->idx_records[found], file->record_size);
        return cob_idx_read_status(file);
    }
    if (key_index >= 0) return cob_file_status(file, 23);
    if (file->organization == COB_ORG_LINE_SEQUENTIAL) {
        if (file->mode == COB_FILE_IO && fseek(file->handle, 0, SEEK_CUR) != 0) {
            return cob_file_status(file, 30);
        }
        size_t pos = 0;
        int saw_any = 0;
        for (;;) {
            int ch = fgetc(file->handle);
            if (ch == EOF) {
                if (ferror(file->handle)) return cob_file_status(file, 30);
                if (!saw_any) return cob_file_status(file, 10);
                break;
            }
            saw_any = 1;
            if (ch == '\n') break;
            if (ch == '\r') continue;
            if (pos < file->record_size) {
                file->record[pos++] = (unsigned char)ch;
            }
        }
        if (pos < file->record_size) {
            memset(file->record + pos, ' ', file->record_size - pos);
        }
        return cob_file_status(file, 0);
    }
    if (fseek(file->handle, 0, SEEK_CUR) != 0) return cob_file_status(file, 30);
    size_t length = fread(file->record, 1, file->record_size, file->handle);
    if (length == file->record_size) return cob_file_status(file, 0);
    if (length == 0 && feof(file->handle)) return cob_file_status(file, 10);
    return cob_file_status(file, 30);
}

int cob_file_start_rel(CobFile *file, size_t key_index, int relation) {
    if (file->handle == NULL ||
        (file->mode != COB_FILE_INPUT && file->mode != COB_FILE_IO)) {
        return cob_file_status(file, 47);
    }
    if (!cob_file_is_indexed(file) || key_index >= file->key_count) {
        return cob_file_status(file, 23);
    }
    size_t found = 0;
    if (!cob_idx_select(file, key_index, file->record, relation, 0, &found)) {
        file->idx_has_cursor = 0;
        file->idx_cursor_pending = 0;
        return cob_file_status(file, 23);
    }
    file->idx_has_cursor = 1;
    file->idx_cursor = found;
    file->idx_cursor_pending = 1;
    file->idx_cursor_key = key_index;
    return cob_file_status(file, 0);
}

int cob_file_start(CobFile *file, size_t key_index) {
    return cob_file_start_rel(file, key_index, COB_START_EQ);
}

int cob_file_write_relative(CobFile *file, CobNum key_num) {
    if (file->handle == NULL ||
        (file->mode != COB_FILE_OUTPUT && file->mode != COB_FILE_IO)) {
        return cob_file_status(file, 48);
    }
    long long key = cob_num_to_integer_trunc(key_num);
    if (key <= 0) return cob_file_status(file, 21);
    if ((unsigned long long)key > (unsigned long long)file->rel_max + 1ULL) {
        return cob_file_status(file, 24);
    }
    size_t slot_index = (size_t)(key - 1);
    if (slot_index < file->rel_max && file->rel_slots[slot_index] != NULL) {
        return cob_file_status(file, 22);
    }
    cob_rel_ensure(file, slot_index + 1);
    unsigned char *copy = malloc(file->record_size);
    if (copy == NULL) cob_fail("out of memory");
    memcpy(copy, file->record, file->record_size);
    file->rel_slots[slot_index] = copy;
    if (slot_index + 1 > file->rel_max) file->rel_max = slot_index + 1;
    return cob_file_status(file, 0);
}

int cob_file_read_relative(CobFile *file, int has_key, CobNum key_num) {
    if (file->handle == NULL ||
        (file->mode != COB_FILE_INPUT && file->mode != COB_FILE_IO)) {
        return cob_file_status(file, 47);
    }
    long long key = has_key ? cob_num_to_integer_trunc(key_num) : file->rel_cursor;
    if (key < 1 || (unsigned long long)key > file->rel_max ||
        file->rel_slots[(size_t)(key - 1)] == NULL) {
        return cob_file_status(file, has_key ? 23 : 10);
    }
    memcpy(file->record, file->rel_slots[(size_t)(key - 1)], file->record_size);
    file->rel_cursor = key + 1;
    return cob_file_status(file, 0);
}

int cob_file_start_relative(CobFile *file, CobNum key_num, int relation) {
    if (file->handle == NULL ||
        (file->mode != COB_FILE_INPUT && file->mode != COB_FILE_IO)) {
        return cob_file_status(file, 47);
    }
    long long candidate = cob_num_to_integer_trunc(key_num);
    int descending = (relation == COB_START_LT || relation == COB_START_LE);
    if (relation == COB_START_GT) ++candidate;
    else if (relation == COB_START_LT) --candidate;
    if (descending && (unsigned long long)candidate > file->rel_max) {
        candidate = (long long)file->rel_max;
    }
    while (descending ? (candidate > 0)
                      : (candidate >= 1 && (unsigned long long)candidate <= file->rel_max)) {
        if (file->rel_slots[(size_t)(candidate - 1)] != NULL) {
            file->rel_cursor = candidate;
            return cob_file_status(file, 0);
        }
        if (relation == COB_START_EQ) break;
        candidate += descending ? -1 : 1;
    }
    return cob_file_status(file, 23);
}
