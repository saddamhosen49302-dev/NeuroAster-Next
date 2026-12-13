#include <stdint.h>
#include <stdlib.h>
#include <string.h>

static char* dup_empty(void) {
    char* s = (char*)malloc(1);
    if (s) s[0] = '\0';
    return s;
}

static const char* find_key_value_start(const char* json, const char* key) {
    if (!json || !key) return NULL;
    size_t klen = strlen(key);
    const char* p = json;
    while ((p = strstr(p, key)) != NULL) {
        if (p > json && *(p - 1) == '"' && *(p + klen) == '"') {
            const char* q = p + klen + 1;
            while (*q == ' ' || *q == '\t' || *q == '\r' || *q == '\n') q++;
            if (*q == ':') {
                q++;
                while (*q == ' ' || *q == '\t' || *q == '\r' || *q == '\n') q++;
                return q;
            }
        }
        p += klen;
    }
    return NULL;
}

int64_t aster_json_parse_int_field(const char* json_str, const char* key, int64_t default_val) {
    const char* v = find_key_value_start(json_str, key);
    if (!v) return default_val;
    int neg = 0;
    if (*v == '-') { neg = 1; v++; }
    if (*v < '0' || *v > '9') return default_val;
    int64_t acc = 0;
    while (*v >= '0' && *v <= '9') {
        acc = acc * 10 + (*v - '0');
        v++;
    }
    return neg ? -acc : acc;
}

char* aster_json_parse_str_field(const char* json_str, const char* key) {
    const char* v = find_key_value_start(json_str, key);
    if (!v || *v != '"') return dup_empty();
    v++;
    const char* end = v;
    while (*end && *end != '"') {
        if (*end == '\\' && *(end + 1)) end += 2;
        else end++;
    }
    size_t len = (size_t)(end - v);
    char* out = (char*)malloc(len + 1);
    if (!out) return dup_empty();
    memcpy(out, v, len);
    out[len] = '\0';
    return out;
}

char* aster_json_escape_string(const char* raw) {
    if (!raw) return dup_empty();
    size_t len = strlen(raw);
    char* out = (char*)malloc(len * 2 + 1);
    if (!out) return dup_empty();
    size_t j = 0;
    for (size_t i = 0; i < len; i++) {
        char c = raw[i];
        if (c == '"' || c == '\\') { out[j++] = '\\'; out[j++] = c; }
        else if (c == '\n') { out[j++] = '\\'; out[j++] = 'n'; }
        else if (c == '\r') { out[j++] = '\\'; out[j++] = 'r'; }
        else if (c == '\t') { out[j++] = '\\'; out[j++] = 't'; }
        else { out[j++] = c; }
    }
    out[j] = '\0';
    return out;
}