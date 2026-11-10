#include <stdint.h>
#include <stdlib.h>

typedef struct {
    int64_t *data;
    int64_t len;
    int64_t cap;
} Vec_int;

Vec_int* vec_int_new(void) {
    Vec_int *v = malloc(sizeof(Vec_int));
    v->data = NULL;
    v->len = 0;
    v->cap = 0;
    return v;
}

void vec_int_push(Vec_int *v, int64_t x) {
    if (v->len >= v->cap) {
        int64_t new_cap = v->cap == 0 ? 4 : v->cap * 2;
        int64_t *nd = realloc(v->data, new_cap * sizeof(int64_t));
        if (!nd) return;
        v->data = nd;
        v->cap = new_cap;
    }
    v->data[v->len++] = x;
}

int64_t vec_int_get(Vec_int *v, int64_t i) {
    return v->data[i];
}

void vec_int_set(Vec_int *v, int64_t i, int64_t x) {
    v->data[i] = x;
}

int64_t vec_int_pop(Vec_int *v) {
    if (v->len == 0) return 0;
    return v->data[--v->len];
}

int64_t vec_int_len(Vec_int *v) {
    return v->len;
}

void vec_int_free(Vec_int *v) {
    free(v->data);
    free(v);
}
