#include <stdint.h>
#include <stdlib.h>
int64_t* i64_alloc(int64_t n) { return (int64_t*)calloc(n, sizeof(int64_t)); }
int64_t* i64_realloc(int64_t *p, int64_t n) { return (int64_t*)realloc(p, n * sizeof(int64_t)); }
void i64_free(int64_t *p) { free(p); }
