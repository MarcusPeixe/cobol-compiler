#include <ctype.h>
#include <errno.h>
#include <limits.h>
#include <stdio.h>
#include <stdlib.h>
#include <string.h>

#define COB_BIG_CAP 2048

typedef struct {
    size_t len;
    unsigned char digit[COB_BIG_CAP];
} CobBig;

typedef struct {
    int sign;
    CobBig numerator;
    CobBig denominator;
} CobNum;

typedef struct {
    unsigned char *data;
    size_t length;
    size_t digits;
    size_t scale;
    int kind;
    int is_signed;
    const char *picture;
} CobField;

typedef struct {
    const unsigned char *data;
    size_t length;
} CobText;

enum {
    COB_INSPECT_CHARACTERS,
    COB_INSPECT_ALL,
    COB_INSPECT_LEADING,
    COB_INSPECT_FIRST
};

typedef struct {
    size_t start;
    size_t end;
} CobRegion;

enum {
    COB_FILE_INPUT = 1,
    COB_FILE_OUTPUT,
    COB_FILE_IO,
    COB_FILE_EXTEND
};

typedef struct {
    size_t offset;
    size_t length;
    size_t digits;
    size_t scale;
    int kind;
    int is_signed;
} CobKey;

typedef struct {
    FILE *handle;
    int mode;
    int indexed;
    unsigned char *record;
    size_t record_size;
    CobField status;
    int has_status;
    const CobKey *keys;
    size_t key_count;
} CobFile;

void cob_fail(const char *message);
CobBig cob_big_zero(void);
CobBig cob_big_one(void);
void cob_big_trim(CobBig *value);
int cob_big_is_zero(const CobBig *value);
int cob_big_compare(const CobBig *left, const CobBig *right);
int cob_big_add_try(const CobBig *left, const CobBig *right, CobBig *result);
CobBig cob_big_add(CobBig left, CobBig right);
CobBig cob_big_subtract(CobBig left, CobBig right);
int cob_big_multiply_try(const CobBig *left, const CobBig *right, CobBig *result);
CobBig cob_big_multiply(CobBig left, CobBig right);
void cob_big_shift(CobBig *value, size_t places);
void cob_big_push(CobBig *value, unsigned digit);
void cob_big_divmod(const CobBig *dividend, const CobBig *divisor,
                    CobBig *quotient, CobBig *remainder);
CobBig cob_big_half(CobBig value);
int cob_big_power_try(CobBig base, unsigned long long exponent, CobBig *result);
unsigned long long cob_big_to_unsigned(const CobBig *value);
CobNum cob_num_make(int sign, CobBig numerator, CobBig denominator);
CobNum cob_num_parse(const char *text, size_t length);
CobNum cob_num_integer(long long number);
CobNum cob_num_negate(CobNum number);
CobNum cob_num_add(CobNum left, CobNum right);
CobNum cob_num_subtract(CobNum left, CobNum right);
CobNum cob_num_multiply(CobNum left, CobNum right);
CobNum cob_num_divide(CobNum left, CobNum right);
int cob_num_compare(CobNum left, CobNum right);
long long cob_num_to_integer(CobNum value);
size_t cob_index(CobNum value, size_t count);
long long cob_index_add(long long left, long long right);
long long cob_index_subtract(long long left, long long right);
int cob_power_compare(const CobBig *candidate, unsigned long long root,
                      const CobBig *denominator, const CobBig *limit);
CobNum cob_num_power(CobNum base, CobNum exponent, size_t target_scale);
CobField cob_field(unsigned char *data, size_t length, size_t digits,
                   size_t scale, int kind, int is_signed, const char *picture);
CobText cob_text(const void *data, size_t length);
CobText cob_field_text(CobField field);
CobNum cob_load(CobField field);
int cob_store(CobField field, CobNum number, int keep_on_size);
void cob_move_text(CobField destination, CobText source);
void cob_fill(CobField destination, int byte);
unsigned char *cob_copy_text(CobText source);
void cob_move_upper(CobField destination, CobText source);
int cob_text_compare(CobText left, CobText right);
void cob_display(const char *text, size_t length);
void cob_display_field(CobField field);
void cob_display_index(long long value);
void cob_accept(CobField field);
int cob_find(CobText text, CobText pattern, size_t start, size_t end,
             size_t *position);
CobRegion cob_inspect_region(CobField target, int has_after, CobText after,
                             int has_before, CobText before);
void cob_inspect_tally(CobField target, CobField counter, int mode,
                       CobText pattern, int has_after, CobText after,
                       int has_before, CobText before);
void cob_inspect_replace(CobField target, int mode, CobText pattern,
                         CobText by, int has_after, CobText after,
                         int has_before, CobText before);
void cob_inspect_convert(CobField target, CobText from, CobText to,
                         int has_after, CobText after, int has_before,
                         CobText before);
int cob_file_status(CobFile *file, int status);
void cob_file_check(CobFile *file, int status, int handled);
char *cob_file_name(CobText assignment);
int cob_file_open(CobFile *file, CobText assignment, int mode);
int cob_file_close(CobFile *file);
int cob_key_equal(const CobKey *key, const unsigned char *left,
                  const unsigned char *right);
int cob_file_write(CobFile *file);
int cob_file_find(CobFile *file, size_t key_index, int position_only);
int cob_file_read(CobFile *file, int key_index);
int cob_file_start(CobFile *file, size_t key_index);
