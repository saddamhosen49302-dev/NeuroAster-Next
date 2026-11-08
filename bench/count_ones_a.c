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
    int64_t total = 0;
    int64_t i = 1;
    while ((i < 1000000)) {
        int64_t x = i;
        int64_t count = 0;
        if ((((x & 1)) == 1)) {
            count = (count + 1);
        }
        if ((((x & 2)) == 2)) {
            count = (count + 1);
        }
        if ((((x & 4)) == 4)) {
            count = (count + 1);
        }
        if ((((x & 8)) == 8)) {
            count = (count + 1);
        }
        if ((((x & 16)) == 16)) {
            count = (count + 1);
        }
        if ((((x & 32)) == 32)) {
            count = (count + 1);
        }
        if ((((x & 64)) == 64)) {
            count = (count + 1);
        }
        if ((((x & 128)) == 128)) {
            count = (count + 1);
        }
        total = (total + count);
        i = (i + 1);
    }
    return total;
}

