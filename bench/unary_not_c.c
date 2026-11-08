#include <stdbool.h>
#include <stdint.h>
int main(void) {
    bool b = true; int64_t count = 0, i = 0;
    while (i < 5000000) { b = !b; if (b) count++; i++; }
    return (int)count;
}
