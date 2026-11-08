#include <stdint.h>
#include <stdbool.h>
#include <stdio.h>

typedef struct { int64_t tag; int64_t payload; } State;


State step(State s);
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

State step(State s) {
    return (s.tag == 0 ? ((State){ .tag = 1, .payload = (int64_t)(0) }) : s.tag == 1 ? ((State){ .tag = 1, .payload = (int64_t)((s.payload + 1)) }) : s.tag == 2 ? ((State){ .tag = 2, .payload = 0 }) : ((State){ .tag = 1, .payload = (int64_t)(0) }));
}

int main(void) {
    State s = ((State){ .tag = 0, .payload = 0 });
    int64_t i = 0;
    while ((i < 1000000)) {
        s = step(s);
        i = (i + 1);
    }
    return 0;
}

