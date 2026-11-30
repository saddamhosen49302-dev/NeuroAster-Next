#include <stdint.h>
#include <stdbool.h>
#include <stdint.h>
#include <stdbool.h>
#include <stdio.h>
#include <stddef.h>
#include <string.h>



double input_0(int64_t t);
double input_1(int64_t t);
double input_2(int64_t t);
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

double input_0(int64_t t) {
#line 10 "C:/Users/hp/NeuroAster-Next/examples/snn_lif.ast"
    int64_t m = (t % 10);
#line 11 "C:/Users/hp/NeuroAster-Next/examples/snn_lif.ast"
    if ((m < 5)) {
        return 0.5;
    }
#line 12 "C:/Users/hp/NeuroAster-Next/examples/snn_lif.ast"
    return 0.0;
}

double input_1(int64_t t) {
#line 17 "C:/Users/hp/NeuroAster-Next/examples/snn_lif.ast"
    return 0.15;
}

double input_2(int64_t t) {
#line 22 "C:/Users/hp/NeuroAster-Next/examples/snn_lif.ast"
    int64_t m = (t % 3);
#line 23 "C:/Users/hp/NeuroAster-Next/examples/snn_lif.ast"
    if ((m == 0)) {
        return 0.6;
    }
#line 24 "C:/Users/hp/NeuroAster-Next/examples/snn_lif.ast"
    return 0.0;
}

int main(void) {
#line 30 "C:/Users/hp/NeuroAster-Next/examples/snn_lif.ast"
    double* v = malloc(24);
#line 31 "C:/Users/hp/NeuroAster-Next/examples/snn_lif.ast"
    v[0] = 0.0;
    v[1] = 0.0;
    v[2] = 0.0;
#line 33 "C:/Users/hp/NeuroAster-Next/examples/snn_lif.ast"
    double decay = 0.9;
#line 34 "C:/Users/hp/NeuroAster-Next/examples/snn_lif.ast"
    double thresh = 1.0;
#line 36 "C:/Users/hp/NeuroAster-Next/examples/snn_lif.ast"
    int64_t count_0 = 0;
#line 37 "C:/Users/hp/NeuroAster-Next/examples/snn_lif.ast"
    int64_t count_1 = 0;
#line 38 "C:/Users/hp/NeuroAster-Next/examples/snn_lif.ast"
    int64_t count_2 = 0;
#line 40 "C:/Users/hp/NeuroAster-Next/examples/snn_lif.ast"
    printf("%ld\n", (long)(int64_t)(9000));
#line 42 "C:/Users/hp/NeuroAster-Next/examples/snn_lif.ast"
    int64_t t = 0;
#line 43 "C:/Users/hp/NeuroAster-Next/examples/snn_lif.ast"
    while ((t < 100)) {
#line 45 "C:/Users/hp/NeuroAster-Next/examples/snn_lif.ast"
        v[0] = (((v[0] + input_0(t))) * decay);
#line 46 "C:/Users/hp/NeuroAster-Next/examples/snn_lif.ast"
        v[1] = (((v[1] + input_1(t))) * decay);
#line 47 "C:/Users/hp/NeuroAster-Next/examples/snn_lif.ast"
        v[2] = (((v[2] + input_2(t))) * decay);
#line 51 "C:/Users/hp/NeuroAster-Next/examples/snn_lif.ast"
        int64_t pattern = 0;
#line 53 "C:/Users/hp/NeuroAster-Next/examples/snn_lif.ast"
        if ((v[0] >= thresh)) {
#line 54 "C:/Users/hp/NeuroAster-Next/examples/snn_lif.ast"
            pattern = (pattern + 1);
#line 55 "C:/Users/hp/NeuroAster-Next/examples/snn_lif.ast"
            v[0] = 0.0;
#line 56 "C:/Users/hp/NeuroAster-Next/examples/snn_lif.ast"
            count_0 = (count_0 + 1);
        }
#line 58 "C:/Users/hp/NeuroAster-Next/examples/snn_lif.ast"
        if ((v[1] >= thresh)) {
#line 59 "C:/Users/hp/NeuroAster-Next/examples/snn_lif.ast"
            pattern = (pattern + 2);
#line 60 "C:/Users/hp/NeuroAster-Next/examples/snn_lif.ast"
            v[1] = 0.0;
#line 61 "C:/Users/hp/NeuroAster-Next/examples/snn_lif.ast"
            count_1 = (count_1 + 1);
        }
#line 63 "C:/Users/hp/NeuroAster-Next/examples/snn_lif.ast"
        if ((v[2] >= thresh)) {
#line 64 "C:/Users/hp/NeuroAster-Next/examples/snn_lif.ast"
            pattern = (pattern + 4);
#line 65 "C:/Users/hp/NeuroAster-Next/examples/snn_lif.ast"
            v[2] = 0.0;
#line 66 "C:/Users/hp/NeuroAster-Next/examples/snn_lif.ast"
            count_2 = (count_2 + 1);
        }
#line 69 "C:/Users/hp/NeuroAster-Next/examples/snn_lif.ast"
        printf("%ld\n", (long)(int64_t)(pattern));
#line 70 "C:/Users/hp/NeuroAster-Next/examples/snn_lif.ast"
        t = (t + 1);
    }
#line 73 "C:/Users/hp/NeuroAster-Next/examples/snn_lif.ast"
    printf("%ld\n", (long)(int64_t)(9001));
#line 74 "C:/Users/hp/NeuroAster-Next/examples/snn_lif.ast"
    printf("%ld\n", (long)(int64_t)(count_0));
#line 75 "C:/Users/hp/NeuroAster-Next/examples/snn_lif.ast"
    printf("%ld\n", (long)(int64_t)(count_1));
#line 76 "C:/Users/hp/NeuroAster-Next/examples/snn_lif.ast"
    printf("%ld\n", (long)(int64_t)(count_2));
#line 78 "C:/Users/hp/NeuroAster-Next/examples/snn_lif.ast"
    return 0;
}

