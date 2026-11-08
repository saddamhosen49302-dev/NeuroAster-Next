#include <stdint.h>
typedef enum { C_A, C_B, C_D } C;
int main(void) {
    int64_t sum = 0; int64_t i = 0;
    while (i < 10000000) {
        C c = (i % 3 == 0) ? C_A : ((i % 3 == 1) ? C_B : C_D);
        switch (c) { case C_A: sum = sum + 1; break; case C_B: sum = sum + 2; break; case C_D: sum = sum + 3; break; }
        i = i + 1;
    }
    return sum;
}