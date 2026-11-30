#include <stdint.h>
#include <stdbool.h>
#include <stdint.h>
#include <stdbool.h>
#include <stdio.h>
#include <stddef.h>
#include <string.h>

extern double exp(double);


double sigmoid(double x);
double forward(double x0, double x1);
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

double sigmoid(double x) {
#line 6 "C:/Users/hp/NeuroAster-Next/examples/xor_from_onnx.ast"
    return (1.0 / ((1.0 + exp((0.0 - x)))));
}

double forward(double x0, double x1) {
#line 12 "C:/Users/hp/NeuroAster-Next/examples/xor_from_onnx.ast"
    double h0_pre = (((3.267552137374878 * x0) + (3.249527931213379 * x1)) - 5.1879262924194336);
#line 13 "C:/Users/hp/NeuroAster-Next/examples/xor_from_onnx.ast"
    double h0 = sigmoid(h0_pre);
#line 14 "C:/Users/hp/NeuroAster-Next/examples/xor_from_onnx.ast"
    double h1_pre = ((((-0.09005314856767654) * x0) + ((-0.16216085851192474) * x1)) + 0.32317245006561279);
#line 15 "C:/Users/hp/NeuroAster-Next/examples/xor_from_onnx.ast"
    double h1 = sigmoid(h1_pre);
#line 16 "C:/Users/hp/NeuroAster-Next/examples/xor_from_onnx.ast"
    double h2_pre = (((3.4925620555877686 * x0) + (3.5287067890167236 * x1)) - 5.555478572845459);
#line 17 "C:/Users/hp/NeuroAster-Next/examples/xor_from_onnx.ast"
    double h2 = sigmoid(h2_pre);
#line 18 "C:/Users/hp/NeuroAster-Next/examples/xor_from_onnx.ast"
    double h3_pre = (((6.859613418579102 * x0) + (6.844845771789551 * x1)) - 3.1268637180328369);
#line 19 "C:/Users/hp/NeuroAster-Next/examples/xor_from_onnx.ast"
    double h3 = sigmoid(h3_pre);
#line 20 "C:/Users/hp/NeuroAster-Next/examples/xor_from_onnx.ast"
    double out_pre = ((((((-6.743321418762207) * h0) + ((-1.2210400104522705) * h1)) + ((-7.189264297485352) * h2)) + (11.259636878967285 * h3)) - 4.0738840103149414);
#line 21 "C:/Users/hp/NeuroAster-Next/examples/xor_from_onnx.ast"
    return sigmoid(out_pre);
}

int main(void) {
#line 25 "C:/Users/hp/NeuroAster-Next/examples/xor_from_onnx.ast"
    printf("%ld\n", (long)(int64_t)(8200));
#line 26 "C:/Users/hp/NeuroAster-Next/examples/xor_from_onnx.ast"
    printf("%f\n", (double)(forward(0.0, 0.0)));
#line 27 "C:/Users/hp/NeuroAster-Next/examples/xor_from_onnx.ast"
    printf("%f\n", (double)(forward(0.0, 1.0)));
#line 28 "C:/Users/hp/NeuroAster-Next/examples/xor_from_onnx.ast"
    printf("%f\n", (double)(forward(1.0, 0.0)));
#line 29 "C:/Users/hp/NeuroAster-Next/examples/xor_from_onnx.ast"
    printf("%f\n", (double)(forward(1.0, 1.0)));
#line 30 "C:/Users/hp/NeuroAster-Next/examples/xor_from_onnx.ast"
    printf("%ld\n", (long)(int64_t)(8201));
#line 31 "C:/Users/hp/NeuroAster-Next/examples/xor_from_onnx.ast"
    return 0;
}

