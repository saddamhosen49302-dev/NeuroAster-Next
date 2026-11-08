#include <stdint.h>
int main(void) {
    int64_t count = 0, i = 0;
    while (i < 5000000) {
        if (i >= 0) {
            if (i >= 10) {
                if (i >= 100) {
                    if (i >= 1000) {
                        if (i >= 10000) count += 1;
                        else count += 2;
                    } else count += 3;
                } else count += 4;
            } else count += 5;
        }
        i++;
    }
    return (int)count;
}
