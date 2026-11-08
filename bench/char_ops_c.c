#include <stdint.h>
int main(void) {
    int64_t count = 0, i = 0;
    while (i < 10000000) {
        char c = 'a';
        if (c == 'a') count++;
        if (c != 'z') count++;
        i++;
    }
    return (int)count;
}
