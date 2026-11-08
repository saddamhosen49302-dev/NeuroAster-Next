#include <stdint.h>
#include <stdbool.h>
#include <stdio.h>


int64_t gcd2(int64_t a, int64_t b);
int64_t lcm(int64_t a, int64_t b);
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

int64_t gcd2(int64_t a, int64_t b) {
    int64_t x = a;
    int64_t y = b;
    while ((y != 0)) {
        int64_t t = y;
        y = (x % y);
        x = t;
    }
    return x;
}

int64_t lcm(int64_t a, int64_t b) {
    if (((a == 0) || (b == 0))) {
        return 0;
    }
    return (((a / gcd2(a, b))) * b);
}

int main(void) {
    int64_t sum = 0;
    int64_t i = 1;
    while ((i < 1000000)) {
        sum = (sum + lcm((i % 100), ((i % 50) + 1)));
        i = (i + 1);
    }
    return (sum % 10000);
}

