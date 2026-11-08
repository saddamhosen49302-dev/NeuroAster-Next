#include <stdlib.h>
#include <string.h>
#include <stdint.h>
int main(void) {
    char* s = strdup("start");
    int64_t i = 0;
    while (i < 10000) {
        size_t n = strlen(s) + 1 + 1;
        char* t = (char*)realloc(s, n);
        if (t) { s = t; strcat(s, "x"); }
        i++;
    }
    free(s);
    return 0;
}
