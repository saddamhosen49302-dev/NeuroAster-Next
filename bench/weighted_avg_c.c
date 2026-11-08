#include <stdint.h>
int main(void) {
    int64_t weighted = 0, total = 0, i = 0;
    while (i < 5000000) { weighted += i * 3; total += 3; i++; }
    return (int)(weighted / total);
}
