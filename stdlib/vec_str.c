#include <stdint.h>
#include <stdlib.h>
#include <string.h>

typedef struct {
    char **data;
    int64_t len;
    int64_t cap;
} Vec_str;

Vec_str* vec_str_new(void) {
    Vec_str *v = malloc(sizeof(Vec_str));
    v->data = NULL; v->len = 0; v->cap = 0;
    return v;
}

void vec_str_push(Vec_str *v, const char *s) {
    if (v->len >= v->cap) {
        int64_t new_cap = v->cap == 0 ? 4 : v->cap * 2;
        char **nd = realloc(v->data, new_cap * sizeof(char*));
        if (!nd) return;
        v->data = nd; v->cap = new_cap;
    }
    // strdup-style copy
    size_t n = strlen(s) + 1;
    char *copy = malloc(n);
    if (copy) memcpy(copy, s, n);
    v->data[v->len++] = copy;
}

const char* vec_str_get(Vec_str *v, int64_t i) { return v->data[i]; }
int64_t vec_str_len(Vec_str *v) { return v->len; }

void vec_str_free(Vec_str *v) {
    for (int64_t i = 0; i < v->len; i++) free(v->data[i]);
    free(v->data);
    free(v);
}
