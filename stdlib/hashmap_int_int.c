#include <stdint.h>
#include <stdlib.h>
#include <string.h>

typedef struct {
    int64_t *keys;
    int64_t *vals;
    uint8_t *occupied;  // 0 = empty, 1 = occupied, 2 = deleted
    int64_t cap;
    int64_t len;
} HashMap_int_int;

static uint64_t hash_i64(int64_t k) {
    uint64_t x = (uint64_t)k;
    x = (x ^ (x >> 30)) * 0xbf58476d1ce4e5b9ULL;
    x = (x ^ (x >> 27)) * 0x94d049bb133111ebULL;
    x = x ^ (x >> 31);
    return x;
}

HashMap_int_int* hm_new(void) {
    HashMap_int_int *h = malloc(sizeof(HashMap_int_int));
    h->cap = 16;
    h->len = 0;
    h->keys = calloc(h->cap, sizeof(int64_t));
    h->vals = calloc(h->cap, sizeof(int64_t));
    h->occupied = calloc(h->cap, sizeof(uint8_t));
    return h;
}

static void hm_grow(HashMap_int_int *h) {
    int64_t old_cap = h->cap;
    int64_t *ok = h->keys, *ov = h->vals;
    uint8_t *oo = h->occupied;
    h->cap = old_cap * 2;
    h->len = 0;
    h->keys = calloc(h->cap, sizeof(int64_t));
    h->vals = calloc(h->cap, sizeof(int64_t));
    h->occupied = calloc(h->cap, sizeof(uint8_t));
    for (int64_t i = 0; i < old_cap; i++) {
        if (oo[i] == 1) {
            // reinsert
            uint64_t idx = hash_i64(ok[i]) % (uint64_t)h->cap;
            while (h->occupied[idx] == 1) idx = (idx + 1) % (uint64_t)h->cap;
            h->keys[idx] = ok[i]; h->vals[idx] = ov[i]; h->occupied[idx] = 1;
            h->len++;
        }
    }
    free(ok); free(ov); free(oo);
}

void hm_insert(HashMap_int_int *h, int64_t k, int64_t v) {
    if (h->len * 4 >= h->cap * 3) hm_grow(h);
    uint64_t idx = hash_i64(k) % (uint64_t)h->cap;
    while (h->occupied[idx] == 1 && h->keys[idx] != k)
        idx = (idx + 1) % (uint64_t)h->cap;
    if (h->occupied[idx] != 1) { h->len++; h->occupied[idx] = 1; }
    h->keys[idx] = k;
    h->vals[idx] = v;
}

int64_t hm_get(HashMap_int_int *h, int64_t k, int64_t default_val) {
    uint64_t idx = hash_i64(k) % (uint64_t)h->cap;
    int64_t start = (int64_t)idx;
    while (h->occupied[idx] != 0) {
        if (h->occupied[idx] == 1 && h->keys[idx] == k) return h->vals[idx];
        idx = (idx + 1) % (uint64_t)h->cap;
        if ((int64_t)idx == start) break;
    }
    return default_val;
}

int64_t hm_len(HashMap_int_int *h) { return h->len; }

void hm_free(HashMap_int_int *h) {
    free(h->keys); free(h->vals); free(h->occupied); free(h);
}
