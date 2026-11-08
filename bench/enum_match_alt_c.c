#include <stdint.h>
typedef enum { B_On, B_Off } B;
int main(void) {
    int64_t sum = 0; int64_t i = 0;
    while (i < 10000000) {
        B b = (i % 2 == 0) ? B_On : B_Off;
        switch (b) { case B_On: sum = sum + 10; break; case B_Off: sum = sum + 1; break; }
        i = i + 1;
    }
    return sum;
}