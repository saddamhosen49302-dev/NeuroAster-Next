#include <stdint.h>
#include <stdlib.h>
#include <string.h>

typedef struct {
    char *data;
    int64_t len;
    int64_t cap;
} AsterString;

static void s_reserve(AsterString *s, int64_t need) {
    if (s->cap >= need) return;
    int64_t new_cap = s->cap == 0 ? 16 : s->cap;
    while (new_cap < need) new_cap *= 2;
    char *nd = realloc(s->data, new_cap);
    if (!nd) return;
    s->data = nd;
    s->cap = new_cap;
}

AsterString* s_new(void) {
    AsterString *s = malloc(sizeof(AsterString));
    s->data = NULL;
    s->len = 0;
    s->cap = 0;
    return s;
}

AsterString* s_from_cstr(const char *c) {
    AsterString *s = s_new();
    if (!c) return s;
    int64_t n = (int64_t)strlen(c);
    s_reserve(s, n + 1);
    if (s->data) memcpy(s->data, c, n + 1);
    s->len = n;
    return s;
}

void s_push_str(AsterString *s, const char *add) {
    if (!add) return;
    int64_t n = (int64_t)strlen(add);
    s_reserve(s, s->len + n + 1);
    if (!s->data) return;
    memcpy(s->data + s->len, add, n + 1);
    s->len += n;
}

void s_push_char(AsterString *s, int64_t c) {
    s_reserve(s, s->len + 2);
    if (!s->data) return;
    s->data[s->len++] = (char)c;
    s->data[s->len] = '\0';
}

int64_t s_len(AsterString *s) { return s->len; }

const char* s_cstr(AsterString *s) {
    return s->data ? s->data : "";
}

int64_t s_cmp(AsterString *a, AsterString *b) {
    const char *sa = s_cstr(a);
    const char *sb = s_cstr(b);
    int c = strcmp(sa, sb);
    if (c < 0) return -1;
    if (c > 0) return 1;
    return 0;
}

void s_clear(AsterString *s) {
    s->len = 0;
    if (s->data) s->data[0] = '\0';
}

void s_free(AsterString *s) {
    if (!s) return;
    free(s->data);
    free(s);
}
