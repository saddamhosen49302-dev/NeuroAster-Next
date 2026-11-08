#include <stdint.h>
typedef enum { Color_Red, Color_Green } Color;
int main(void) {
    int64_t sum = 0; int64_t i = 0;
    while (i < 10000000) {
        Color c = (i % 2 == 0) ? Color_Red : Color_Green;
        switch (c) { case Color_Red: sum = sum + 1; break; case Color_Green: sum = sum + 2; break; }
        i = i + 1;
    }
    return sum;
}