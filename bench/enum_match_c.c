#include <stdint.h>
typedef struct { int64_t tag; int64_t payload; } State;
State step(State s) {
    if (s.tag == 0) return (State){ .tag = 1, .payload = 0 };
    if (s.tag == 1) return (State){ .tag = 1, .payload = s.payload + 1 };
    return (State){ .tag = 2, .payload = 0 };
}
int main(void) {
    State s = { .tag = 0, .payload = 0 };
    int64_t i = 0;
    while (i < 1000000) { s = step(s); i++; }
    return 0;
}
