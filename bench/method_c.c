#include <stdint.h>
typedef struct { int64_t n; } Counter;
int64_t Counter_inc(Counter* self) { self->n += 1; return self->n; }
int64_t Counter_get(Counter* self) { return self->n; }
int main(void) {
    Counter c = { 0 };
    int64_t i = 0;
    while (i < 1000000) { Counter_inc(&c); i++; }
    return (int)Counter_get(&c);
}
