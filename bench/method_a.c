#include <stdint.h>
#include <stdbool.h>
#include <stdio.h>

typedef struct {
    int64_t n;
} Counter;


int main(void);
int64_t Counter_inc(Counter* self);
int64_t Counter_get(Counter* self);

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
    Counter c = (Counter){ .n = 0 };
    int64_t i = 0;
    while ((i < 1000000)) {
        Counter_inc(&c);
        i = (i + 1);
    }
    return Counter_get(&c);
}

int64_t Counter_inc(Counter* self) {
    (*self).n = ((*self).n + 1);
    return (*self).n;
}

int64_t Counter_get(Counter* self) {
    return (*self).n;
}

