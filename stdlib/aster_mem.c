#include <stdint.h>
#include <stdlib.h>
#include <stdio.h>
#include <string.h>
#include <math.h>

// i64 array helpers
int64_t* i64_alloc(int64_t n) { return (int64_t*)calloc(n ? n : 1, sizeof(int64_t)); }
int64_t* i64_realloc(int64_t *p, int64_t n) { return (int64_t*)realloc(p, (n ? n : 1) * sizeof(int64_t)); }
void i64_free(int64_t *p) { free(p); }

// char** array helpers (for Vec_str)
char** str_alloc(int64_t n) { return (char**)calloc(n ? n : 1, sizeof(char*)); }
char** str_realloc(char **p, int64_t n) { return (char**)realloc(p, (n ? n : 1) * sizeof(char*)); }
void str_free(char **p) { free(p); }
char* strdup_c(const char *s) {
    if (!s) return NULL;
    size_t n = strlen(s) + 1;
    char *r = malloc(n);
    if (r) memcpy(r, s, n);
    return r;
}

// char buffer helpers (for String)
char* char_alloc(int64_t n) { return (char*)calloc(n ? n : 1, 1); }
char* char_realloc(char *p, int64_t n) { return (char*)realloc(p, n ? n : 1); }
void char_free(char *p) { free(p); }
void char_put(char *p, int64_t i, int64_t c) { p[i] = (char)c; }
int64_t char_get(char *p, int64_t i) { return (int64_t)p[i]; }
int64_t strlen_c(const char *s) { return (int64_t)strlen(s); }

// f64 array helpers
double* f64_alloc(int64_t n) { return (double*)calloc(n ? n : 1, sizeof(double)); }
double* f64_realloc(double *p, int64_t n) { return (double*)realloc(p, (n ? n : 1) * sizeof(double)); }
void f64_free(double *p) { free(p); }
double f64_get(double *p, int64_t i) { return p[i]; }
void f64_put(double *p, int64_t i, double v) { p[i] = v; }
int64_t f64_len_helper(double *p, int64_t cap) { return cap; }
double f64_sqrt(double x) { return sqrt(x); }
double f64_abs_f(double x) { return fabs(x); }

// Formatting helpers
char* fmt_int(int64_t v) {
    char *b = malloc(32);
    snprintf(b, 32, "%lld", (long long)v);
    return b;
}
char* fmt_float(double v) {
    char *b = malloc(64);
    snprintf(b, 64, "%.10g", v);
    return b;
}


double  sqrt_f(double x)      { return sqrt(x); }

// Generic vector byte-buffer helpers (supports any element size)
void* aster_vec_alloc(int64_t cap, int64_t elem_size) {
    size_t n = (cap > 0 ? (size_t)cap : 1) * (elem_size > 0 ? (size_t)elem_size : 1);
    return calloc(1, n);
}
void* aster_vec_realloc(void* ptr, int64_t cap, int64_t elem_size) {
    size_t n = (cap > 0 ? (size_t)cap : 1) * (elem_size > 0 ? (size_t)elem_size : 1);
    return realloc(ptr, n);
}
void aster_vec_free(void* ptr) {
    free(ptr);
}
double* aster_vec_alloc_f64(int64_t cap, int64_t elem_size) {
    size_t n = (cap > 0 ? (size_t)cap : 1) * (elem_size > 0 ? (size_t)elem_size : 1);
    return (double*)calloc(1, n);
}