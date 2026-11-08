#include <stdint.h>
typedef struct { int64_t v; } C;
void C_add_to(C* self, int64_t x) { self->v = self->v + x; }
int main(void) {
    C c = (C){ .v = 0 }; int64_t i = 0;
    while (i < 10000000) { C_add_to(&c, i); i = i + 1; }
    return c.v;
}