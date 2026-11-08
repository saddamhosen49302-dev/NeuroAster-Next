#include <stdint.h>
typedef enum { K_Only } K;
int main(void) {
    int64_t sum = 0; int64_t i = 0;
    while (i < 10000000) {
        K k = K_Only;
        switch (k) { case K_Only: sum = sum + 1; break; }
        i = i + 1;
    }
    return sum;
}