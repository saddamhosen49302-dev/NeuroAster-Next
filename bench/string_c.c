#include <stdlib.h>
#include <string.h>
int main(void) {
    long i = 0;
    while (i < 100000) {
        char* s = strdup("hello world!");
        free(s);
        i++;
    }
    return (int)i;
}
