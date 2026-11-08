#include <stdint.h>
#include <stdbool.h>
#include <stdio.h>


int main(void);

#include <stdlib.h>
#include <string.h>

__attribute__((unused)) static char* aster_strdup(const char* s) {
    size_t n = strlen(s) + 1;
    char* p = (char*)malloc(n);
    if (p) memcpy(p, s, n);
    return p;
}

__attribute__((unused)) static char* aster_strcat(const char* a, const char* b) {
    size_t al = strlen(a);
    size_t bl = strlen(b);
    char* r = (char*)malloc(al + bl + 1);
    if (r) { memcpy(r, a, al); memcpy(r + al, b, bl + 1); }
    return r;
}

__attribute__((unused)) static char* aster_strcat_inplace(char* a, const char* b) {
    size_t al = a ? strlen(a) : 0;
    size_t bl = strlen(b);
    char* r = (char*)realloc(a, al + bl + 1);
    if (!r) return a;
    memcpy(r + al, b, bl + 1);
    return r;
}

__attribute__((unused)) static char* aster_enum_str(int64_t v) {
    return (char*)(intptr_t)v;
}

__attribute__((unused)) static int64_t aster_await_int(int64_t v) { return v; }
__attribute__((unused)) static double aster_await_float(double v) { return v; }
__attribute__((unused)) static bool aster_await_bool(bool v) { return v; }
__attribute__((unused)) static char aster_await_char(char v) { return v; }
__attribute__((unused)) static char* aster_await_string(char* v) { return v; }
__attribute__((unused)) static void aster_await_unit(void) { }

int main(void) {
    int64_t a = 0;
    int64_t b = 0;
    int64_t c = 0;
    int64_t d = 0;
    int64_t e = 0;
    int64_t f = 0;
    int64_t g = 0;
    int64_t h = 0;
    int64_t i1 = 0;
    int64_t j = 0;
    int64_t k = 0;
    int64_t l = 0;
    int64_t m = 0;
    int64_t n = 0;
    int64_t o = 0;
    int64_t p = 0;
    int64_t q = 0;
    int64_t r = 0;
    int64_t s = 0;
    int64_t t = 0;
    int64_t idx = 0;
    while ((idx < 5000000)) {
        a = (a + 1);
        b = (b + 2);
        c = (c + 3);
        d = (d + 4);
        e = (e + 5);
        f = (f + 6);
        g = (g + 7);
        h = (h + 8);
        i1 = (i1 + 9);
        j = (j + 10);
        k = (k + 11);
        l = (l + 12);
        m = (m + 13);
        n = (n + 14);
        o = (o + 15);
        p = (p + 16);
        q = (q + 17);
        r = (r + 18);
        s = (s + 19);
        t = (t + 20);
        idx = (idx + 1);
    }
    return (((((((((((((((((((a + b) + c) + d) + e) + f) + g) + h) + i1) + j) + k) + l) + m) + n) + o) + p) + q) + r) + s) + t);
}

