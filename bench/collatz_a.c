#include <stdint.h>
#include <stdbool.h>
#include <stdio.h>


int64_t collatz_len(int64_t n);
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

int64_t collatz_len(int64_t n) {
    int64_t x = n;
    int64_t len = 0;
    while ((x != 1)) {
        if (((x % 2) == 0)) {
            x = (x / 2);
        } else {
            x = ((3 * x) + 1);
        }
        len = (len + 1);
    }
    return len;
}

int main(void) {
    int64_t max_len = 0;
    int64_t i = 1;
    while ((i < 10000)) {
        int64_t l = collatz_len(i);
        if ((l > max_len)) {
            max_len = l;
        }
        i = (i + 1);
    }
    return max_len;
}

