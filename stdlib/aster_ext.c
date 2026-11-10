#include <stdint.h>
#include <stdlib.h>
#include <string.h>
#include <stdio.h>
#include <math.h>
#include <ctype.h>

// === Math ===
double ext_sqrt(double x) { return sqrt(x); }
double ext_pow(double x, double y) { return pow(x, y); }
double ext_abs_f(double x) { return fabs(x); }
double ext_sin(double x) { return sin(x); }
double ext_cos(double x) { return cos(x); }
double ext_floor(double x) { return floor(x); }
double ext_ceil(double x) { return ceil(x); }
int64_t ext_abs_i(int64_t x) { return x < 0 ? -x : x; }
int64_t ext_min_i(int64_t a, int64_t b) { return a < b ? a : b; }
int64_t ext_max_i(int64_t a, int64_t b) { return a > b ? a : b; }

// === String ===
int64_t ext_str_find(const char *s, const char *needle) {
    const char *p = strstr(s, needle);
    return p ? (int64_t)(p - s) : -1;
}
int64_t ext_str_contains(const char *s, const char *sub) {
    return strstr(s, sub) ? 1 : 0;
}
int64_t ext_str_starts_with(const char *s, const char *prefix) {
    return strncmp(s, prefix, strlen(prefix)) == 0 ? 1 : 0;
}
int64_t ext_str_ends_with(const char *s, const char *suffix) {
    size_t sl = strlen(s), fl = strlen(suffix);
    if (fl > sl) return 0;
    return strcmp(s + sl - fl, suffix) == 0 ? 1 : 0;
}
int64_t ext_str_to_int(const char *s) { return (int64_t)atoll(s); }
char *ext_str_trim(const char *s) {
    while (*s && isspace((unsigned char)*s)) s++;
    const char *end = s + strlen(s);
    while (end > s && isspace((unsigned char)end[-1])) end--;
    size_t n = end - s;
    char *r = malloc(n + 1);
    memcpy(r, s, n); r[n] = 0; return r;
}
char *ext_str_upper(const char *s) {
    size_t n = strlen(s); char *r = malloc(n + 1);
    for (size_t i = 0; i < n; i++) r[i] = (char)toupper((unsigned char)s[i]);
    r[n] = 0; return r;
}
char *ext_str_lower(const char *s) {
    size_t n = strlen(s); char *r = malloc(n + 1);
    for (size_t i = 0; i < n; i++) r[i] = (char)tolower((unsigned char)s[i]);
    r[n] = 0; return r;
}
int64_t ext_str_split_count(const char *s, int64_t sep) {
    int64_t count = 1;
    for (const char *p = s; *p; p++) if (*p == (char)sep) count++;
    return count;
}
char *ext_str_split_at(const char *s, int64_t sep, int64_t nth) {
    int64_t idx = 0; const char *start = s;
    for (const char *p = s; ; p++) {
        if (*p == (char)sep || *p == 0) {
            if (idx == nth) {
                size_t n = p - start;
                char *r = malloc(n + 1);
                memcpy(r, start, n); r[n] = 0; return r;
            }
            idx++; start = p + 1;
            if (*p == 0) break;
        }
    }
    return NULL;
}
void ext_char_free(char *p) { free(p); }

// === File I/O ===
char *ext_file_read_all(const char *path, int64_t *out_size) {
    FILE *f = fopen(path, "rb");
    if (!f) { if (out_size) *out_size = 0; return NULL; }
    fseek(f, 0, SEEK_END); long sz = ftell(f); fseek(f, 0, SEEK_SET);
    char *buf = malloc(sz + 1);
    if (!buf) { fclose(f); return NULL; }
    fread(buf, 1, sz, f); buf[sz] = 0;
    if (out_size) *out_size = (int64_t)sz;
    fclose(f); return buf;
}
int64_t ext_file_write_all(const char *path, const char *data) {
    FILE *f = fopen(path, "wb"); if (!f) return -1;
    size_t n = strlen(data); fwrite(data, 1, n, f); fclose(f);
    return (int64_t)n;
}
int64_t ext_file_exists(const char *path) {
    FILE *f = fopen(path, "rb"); if (f) { fclose(f); return 1; } return 0;
}

// === Sorting ===
static int cmp_i64(const void *a, const void *b) {
    int64_t x = *(int64_t*)a, y = *(int64_t*)b;
    return (x > y) - (x < y);
}
void ext_sort_i64(int64_t *arr, int64_t n) {
    qsort(arr, n, sizeof(int64_t), cmp_i64);
}

// === Panic / abort ===
// exit(1) is a normal exit; abort() is SIGABRT (for `unreachable!`).
void ext_panic(const char *msg) {
    fprintf(stderr, "panic: %s\n", msg);
    fflush(stderr);
    exit(1);
}
void ext_abort(void) {
    fflush(stderr);
    abort();
}
// === stdin / raw output (for CLI tools) ===
// Read all of stdin into a NUL-terminated heap buffer. Caller frees.
char* ext_read_stdin(void) {
    size_t cap = 4096, len = 0;
    char *buf = malloc(cap);
    if (!buf) return NULL;
    int c;
    while ((c = fgetc(stdin)) != EOF) {
        if (len + 1 >= cap) { cap *= 2; buf = realloc(buf, cap); }
        buf[len++] = (char)c;
    }
    buf[len] = 0;
    return buf;
}

// Print string without trailing newline (for tab-separated output).
void ext_print_raw(const char *s) { fputs(s, stdout); }
void ext_print_nl(void) { fputc('\n', stdout); }
// === Timing (for benchmarks) ===
#include <time.h>
int64_t ext_now_ms(void) {
    return (int64_t)clock() * 1000 / CLOCKS_PER_SEC;
}
// Microsecond wall-clock for cross-language benchmark (C11).
int64_t ext_now_us(void) {
    struct timespec ts;
    timespec_get(&ts, TIME_UTC);
    return (int64_t)ts.tv_sec * 1000000 + (int64_t)ts.tv_nsec / 1000;
}
