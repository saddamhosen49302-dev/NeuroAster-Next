#include <stdlib.h>
#include <stdint.h>
int main(void) {
    char* s = (char*)malloc(1000000);
    for (int64_t i = 0; i < 100000; i++) s[i] = 65 + (i % 26);
    int64_t sum = 0;
    for (int64_t i = 0; i < 100000; i++) sum += s[i];
    free(s);
    return (int)(sum % 1000);
}