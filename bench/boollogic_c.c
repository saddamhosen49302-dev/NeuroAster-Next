#include <stdbool.h>
#include <stdint.h>
int main(void) {
    bool x = true, y = false;
    int64_t i = 0;
    while (i < 10000000) {
        x = !y && x;
        y = y || !x;
        i++;
    }
    if (x) return 1;
    return 0;
}
