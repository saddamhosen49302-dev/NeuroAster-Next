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
    int64_t a0 = 0;
    int64_t a1 = 1;
    int64_t a2 = 2;
    int64_t a3 = 3;
    int64_t a4 = 4;
    int64_t a5 = 5;
    int64_t a6 = 6;
    int64_t a7 = 7;
    int64_t a8 = 8;
    int64_t a9 = 9;
    int64_t sum = 0;
    sum = a0;
    sum = (sum + a1);
    sum = (sum + a2);
    sum = (sum + a3);
    sum = (sum + a4);
    sum = (sum + a5);
    sum = (sum + a6);
    sum = (sum + a7);
    sum = (sum + a8);
    sum = (sum + a9);
    return sum;
}

