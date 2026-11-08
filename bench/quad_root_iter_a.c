#include <stdint.h>
#include <stdbool.h>
#include <stdio.h>


int64_t sqrt_int(int64_t n);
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

int64_t sqrt_int(int64_t n) {
    if ((n == 0)) {
        return 0;
    }
    int64_t x = n;
    int64_t prev = 0;
    int64_t guard = 0;
    while ((x != prev)) {
        prev = x;
        x = (((x + (n / x))) / 2);
        guard = (guard + 1);
        if ((guard > 100)) {
            return x;
        };
    }
    return x;
}

int main(void) {
    int64_t sum = 0;
    int64_t i = 1;
    while ((i < 100000)) {
        sum = (sum + sqrt_int((i * 100)));
        i = (i + 1);
    }
    return sum;
}

