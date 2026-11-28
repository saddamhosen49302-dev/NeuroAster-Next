#include <stdint.h>
#include <stdbool.h>
#include <stdint.h>
#include <stdbool.h>
#include <stdio.h>
#include <stddef.h>
#include <string.h>


int64_t forward(int64_t seed);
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

int64_t forward(int64_t seed) {
    char X_q[192] = {((char)(127)), ((char)(127)), ((char)(127)), ((char)(127)), ((char)(127)), ((char)(127)), ((char)(127)), ((char)(127)), ((char)(127)), ((char)(127)), ((char)(127)), ((char)(127)), ((char)(127)), ((char)(127)), ((char)(127)), ((char)(127)), ((char)(127)), ((char)(127)), ((char)(127)), ((char)(127)), ((char)(127)), ((char)(127)), ((char)(127)), ((char)(127)), ((char)(127)), ((char)(127)), ((char)(127)), ((char)(127)), ((char)(127)), ((char)(127)), ((char)(127)), ((char)(127)), ((char)(127)), ((char)(127)), ((char)(127)), ((char)(127)), ((char)(127)), ((char)(127)), ((char)(127)), ((char)(127)), ((char)(127)), ((char)(127)), ((char)(127)), ((char)(127)), ((char)(127)), ((char)(127)), ((char)(127)), ((char)(127)), ((char)(127)), ((char)(127)), ((char)(127)), ((char)(127)), ((char)(127)), ((char)(127)), ((char)(127)), ((char)(127)), ((char)(127)), ((char)(127)), ((char)(127)), ((char)(127)), ((char)(127)), ((char)(127)), ((char)(127)), ((char)(127)), ((char)(127)), ((char)(127)), ((char)(127)), ((char)(127)), ((char)(127)), ((char)(127)), ((char)(127)), ((char)(127)), ((char)(127)), ((char)(127)), ((char)(127)), ((char)(127)), ((char)(127)), ((char)(127)), ((char)(127)), ((char)(127)), ((char)(127)), ((char)(127)), ((char)(127)), ((char)(127)), ((char)(127)), ((char)(127)), ((char)(127)), ((char)(127)), ((char)(127)), ((char)(127)), ((char)(127)), ((char)(127)), ((char)(127)), ((char)(127)), ((char)(127)), ((char)(127)), ((char)(127)), ((char)(127)), ((char)(127)), ((char)(127)), ((char)(127)), ((char)(127)), ((char)(127)), ((char)(127)), ((char)(127)), ((char)(127)), ((char)(127)), ((char)(127)), ((char)(127)), ((char)(127)), ((char)(127)), ((char)(127)), ((char)(127)), ((char)(127)), ((char)(127)), ((char)(127)), ((char)(127)), ((char)(127)), ((char)(127)), ((char)(127)), ((char)(127)), ((char)(127)), ((char)(127)), ((char)(127)), ((char)(127)), ((char)(127)), ((char)(127)), ((char)(127)), ((char)(127)), ((char)(127)), ((char)(127)), ((char)(127)), ((char)(127)), ((char)(127)), ((char)(127)), ((char)(127)), ((char)(127)), ((char)(127)), ((char)(127)), ((char)(127)), ((char)(127)), ((char)(127)), ((char)(127)), ((char)(127)), ((char)(127)), ((char)(127)), ((char)(127)), ((char)(127)), ((char)(127)), ((char)(127)), ((char)(127)), ((char)(127)), ((char)(127)), ((char)(127)), ((char)(127)), ((char)(127)), ((char)(127)), ((char)(127)), ((char)(127)), ((char)(127)), ((char)(127)), ((char)(127)), ((char)(127)), ((char)(127)), ((char)(127)), ((char)(127)), ((char)(127)), ((char)(127)), ((char)(127)), ((char)(127)), ((char)(127)), ((char)(127)), ((char)(127)), ((char)(127)), ((char)(127)), ((char)(127)), ((char)(127)), ((char)(127)), ((char)(127)), ((char)(127)), ((char)(127)), ((char)(127)), ((char)(127)), ((char)(127)), ((char)(127)), ((char)(127)), ((char)(127)), ((char)(127)), ((char)(127)), ((char)(127)), ((char)(127)), ((char)(127))};
    char W_q[108] = {((char)(24)), ((char)(((0 - 7)))), ((char)(31)), ((char)(74)), ((char)(((0 - 11)))), ((char)(((0 - 11)))), ((char)(77)), ((char)(37)), ((char)(((0 - 23)))), ((char)(26)), ((char)(((0 - 22)))), ((char)(((0 - 23)))), ((char)(12)), ((char)(((0 - 93)))), ((char)(((0 - 84)))), ((char)(((0 - 27)))), ((char)(((0 - 49)))), ((char)(15)), ((char)(((0 - 44)))), ((char)(((0 - 68)))), ((char)(71)), ((char)(((0 - 11)))), ((char)(3)), ((char)(((0 - 69)))), ((char)(((0 - 26)))), ((char)(5)), ((char)(((0 - 56)))), ((char)(18)), ((char)(((0 - 29)))), ((char)(((0 - 14)))), ((char)(((0 - 29)))), ((char)(90)), ((char)(((0 - 1)))), ((char)(((0 - 51)))), ((char)(40)), ((char)(((0 - 59)))), ((char)(10)), ((char)(((0 - 95)))), ((char)(((0 - 64)))), ((char)(10)), ((char)(36)), ((char)(8)), ((char)(((0 - 6)))), ((char)(((0 - 15)))), ((char)(((0 - 72)))), ((char)(((0 - 35)))), ((char)(((0 - 22)))), ((char)(51)), ((char)(17)), ((char)(((0 - 85)))), ((char)(16)), ((char)(((0 - 19)))), ((char)(((0 - 33)))), ((char)(30)), ((char)(50)), ((char)(45)), ((char)(((0 - 41)))), ((char)(((0 - 15)))), ((char)(16)), ((char)(47)), ((char)(((0 - 23)))), ((char)(((0 - 9)))), ((char)(((0 - 54)))), ((char)(((0 - 58)))), ((char)(39)), ((char)(66)), ((char)(((0 - 3)))), ((char)(49)), ((char)(18)), ((char)(((0 - 31)))), ((char)(18)), ((char)(75)), ((char)(((0 - 2)))), ((char)(76)), ((char)(((0 - 127)))), ((char)(40)), ((char)(4)), ((char)(((0 - 14)))), ((char)(4)), ((char)(((0 - 96)))), ((char)(((0 - 11)))), ((char)(17)), ((char)(72)), ((char)(((0 - 25)))), ((char)(((0 - 39)))), ((char)(((0 - 24)))), ((char)(44)), ((char)(16)), ((char)(((0 - 26)))), ((char)(25)), ((char)(5)), ((char)(47)), ((char)(((0 - 34)))), ((char)(((0 - 16)))), ((char)(((0 - 19)))), ((char)(((0 - 71)))), ((char)(14)), ((char)(13)), ((char)(0)), ((char)(((0 - 11)))), ((char)(((0 - 69)))), ((char)(((0 - 20)))), ((char)(((0 - 17)))), ((char)(((0 - 39)))), ((char)(((0 - 8)))), ((char)(20)), ((char)(91)), ((char)(8))};
    X_q[seed % 192] = (char)((seed * 31) % 127);
    int64_t B_q[4] = {0};
    int64_t conv_out[144] = {0};
    int64_t _oc = 0;
    while ((_oc < 4)) {
        int64_t _i = 0;
        while ((_i < 6)) {
            int64_t _j = 0;
            while ((_j < 6)) {
                int64_t _sum = 0;
                int64_t _ic = 0;
                while ((_ic < 3)) {
                    int64_t _ki = 0;
                    while ((_ki < 3)) {
                        int64_t _kj = 0;
                        while ((_kj < 3)) {
                            _sum = (_sum + ((((int64_t)(X_q[(((_ic * 64) + (((_i + _ki)) * 8)) + ((_j + _kj)))]))) * (((int64_t)(W_q[((((_oc * 27) + (_ic * 9)) + (_ki * 3)) + _kj)])))));
                            _kj = (_kj + 1);
                        }
                        _ki = (_ki + 1);
                    }
                    _ic = (_ic + 1);
                }
                _sum = (_sum + B_q[_oc]);
                if ((_sum < 0)) {
                    _sum = 0;
                }
                conv_out[(((_oc * 36) + (_i * 6)) + _j)] = _sum;
                _j = (_j + 1);
            }
            _i = (_i + 1);
        }
        _oc = (_oc + 1);
    }
    int64_t pool_out[36] = {0};
    int64_t _mp_c = 0;
    while ((_mp_c < 4)) {
        int64_t _mp_i = 0;
        while ((_mp_i < 3)) {
            int64_t _mp_j = 0;
            while ((_mp_j < 3)) {
                int64_t _mp_max = conv_out[(((_mp_c * 36) + (((_mp_i * 2)) * 6)) + (_mp_j * 2))];
                int64_t _mp_ki = 0;
                while ((_mp_ki < 2)) {
                    int64_t _mp_kj = 0;
                    while ((_mp_kj < 2)) {
                        int64_t _mp_v = conv_out[(((_mp_c * 36) + ((((_mp_i * 2) + _mp_ki)) * 6)) + (((_mp_j * 2) + _mp_kj)))];
                        if ((_mp_v > _mp_max)) {
                            _mp_max = _mp_v;
                        }
                        _mp_kj = (_mp_kj + 1);
                    }
                    _mp_ki = (_mp_ki + 1);
                }
                pool_out[(((_mp_c * 9) + (_mp_i * 3)) + _mp_j)] = _mp_max;
                _mp_j = (_mp_j + 1);
            }
            _mp_i = (_mp_i + 1);
        }
        _mp_c = (_mp_c + 1);
    }
    char W_fc_q[144] = {((char)(8)), ((char)(((0 - 2)))), ((char)(((0 - 63)))), ((char)(((0 - 1)))), ((char)(2)), ((char)(81)), ((char)(((0 - 6)))), ((char)(10)), ((char)(((0 - 1)))), ((char)(((0 - 39)))), ((char)(38)), ((char)(25)), ((char)(26)), ((char)(((0 - 30)))), ((char)(46)), ((char)(((0 - 46)))), ((char)(19)), ((char)(72)), ((char)(((0 - 33)))), ((char)(((0 - 19)))), ((char)(3)), ((char)(((0 - 17)))), ((char)(((0 - 51)))), ((char)(2)), ((char)(((0 - 35)))), ((char)(16)), ((char)(((0 - 30)))), ((char)(51)), ((char)(((0 - 26)))), ((char)(((0 - 11)))), ((char)(27)), ((char)(((0 - 41)))), ((char)(7)), ((char)(43)), ((char)(((0 - 53)))), ((char)(6)), ((char)(9)), ((char)(26)), ((char)(((0 - 41)))), ((char)(((0 - 44)))), ((char)(17)), ((char)(10)), ((char)(8)), ((char)(11)), ((char)(((0 - 22)))), ((char)(8)), ((char)(10)), ((char)(((0 - 24)))), ((char)(62)), ((char)(16)), ((char)(((0 - 39)))), ((char)(22)), ((char)(((0 - 32)))), ((char)(26)), ((char)(38)), ((char)(((0 - 27)))), ((char)(32)), ((char)(14)), ((char)(27)), ((char)(63)), ((char)(((0 - 8)))), ((char)(((0 - 25)))), ((char)(((0 - 29)))), ((char)(((0 - 27)))), ((char)(((0 - 3)))), ((char)(11)), ((char)(9)), ((char)(27)), ((char)(0)), ((char)(48)), ((char)(((0 - 9)))), ((char)(90)), ((char)(21)), ((char)(((0 - 28)))), ((char)(((0 - 35)))), ((char)(16)), ((char)(((0 - 7)))), ((char)(24)), ((char)(16)), ((char)(((0 - 2)))), ((char)(((0 - 28)))), ((char)(((0 - 50)))), ((char)(((0 - 15)))), ((char)(28)), ((char)(7)), ((char)(((0 - 41)))), ((char)(6)), ((char)(13)), ((char)(((0 - 29)))), ((char)(5)), ((char)(2)), ((char)(((0 - 38)))), ((char)(12)), ((char)(18)), ((char)(36)), ((char)(35)), ((char)(((0 - 45)))), ((char)(((0 - 31)))), ((char)(17)), ((char)(17)), ((char)(17)), ((char)(127)), ((char)(19)), ((char)(37)), ((char)(31)), ((char)(21)), ((char)(((0 - 10)))), ((char)(25)), ((char)(((0 - 25)))), ((char)(((0 - 8)))), ((char)(((0 - 16)))), ((char)(3)), ((char)(76)), ((char)(((0 - 62)))), ((char)(23)), ((char)(((0 - 53)))), ((char)(((0 - 16)))), ((char)(36)), ((char)(2)), ((char)(((0 - 36)))), ((char)(((0 - 24)))), ((char)(22)), ((char)(((0 - 24)))), ((char)(7)), ((char)(2)), ((char)(((0 - 21)))), ((char)(71)), ((char)(21)), ((char)(((0 - 67)))), ((char)(6)), ((char)(((0 - 22)))), ((char)(28)), ((char)(((0 - 26)))), ((char)(((0 - 4)))), ((char)(17)), ((char)(29)), ((char)(((0 - 40)))), ((char)(((0 - 11)))), ((char)(((0 - 16)))), ((char)(((0 - 22)))), ((char)(58)), ((char)(13)), ((char)(((0 - 42)))), ((char)(30))};
    int64_t B_fc_q[4] = {0};
    int64_t logits[4] = {0};
    int64_t _fc_oc = 0;
    while ((_fc_oc < 4)) {
        int64_t _fc_sum = 0;
        int64_t _fc_k = 0;
        while ((_fc_k < 36)) {
            _fc_sum = (_fc_sum + ((((int64_t)(pool_out[_fc_k]))) * (((int64_t)(W_fc_q[((_fc_k * 4) + _fc_oc)])))));
            _fc_k = (_fc_k + 1);
        }
        _fc_sum = (_fc_sum + B_fc_q[_fc_oc]);
        logits[_fc_oc] = _fc_sum;
        _fc_oc = (_fc_oc + 1);
    }
    int64_t ret = 0;
    int64_t _best = logits[0];
    int64_t _idx = 1;
    while ((_idx < 4)) {
        if ((logits[_idx] > _best)) {
            _best = logits[_idx];
            ret = _idx;
        }
        _idx = (_idx + 1);
    }
    return ret;
}

int main(void) {
    int64_t acc = 0;
    int64_t iter = 0;
    while ((iter < 100000)) {
        acc = (acc + forward(iter));
        iter = (iter + 1);
    }
    return (acc % 10000);
}

