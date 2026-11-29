#ifndef ASTER_RT_H
#define ASTER_RT_H

#include <stdio.h>
#include <stdint.h>
#include <stdlib.h>
#include <string.h>
#include <ctype.h>

#if defined(_WIN32) || defined(_WIN64)
  #define ASTER_EXPORT __declspec(dllexport)
#else
  #define ASTER_EXPORT __attribute__((visibility("default")))
#endif

static int g_aster_argc = 0;
static char** g_aster_argv = NULL;

static inline void aster_init_args(int argc, char** argv) {
    g_aster_argc = argc;
    g_aster_argv = argv;
}

static inline int32_t aster_argc(void) {
    return (int32_t)g_aster_argc;
}

static inline const char* aster_argv(int32_t idx) {
    if (idx >= 0 && idx < g_aster_argc && g_aster_argv) {
        return g_aster_argv[idx];
    }
    return "";
}

static inline const char* aster_platform_name(void) {
#if defined(__ANDROID__)
    return "Android (ARM64/Linux)";
#elif defined(_WIN32) || defined(_WIN64)
    return "Windows";
#elif defined(__linux__)
    return "Linux";
#else
    return "Unknown";
#endif
}

static inline int32_t print_int(int32_t v) {
    printf("%d\n", (int)v);
    return v;
}

static inline int32_t print_str(const char* s) {
    if (s) {
        printf("%s\n", s);
        return (int32_t)strlen(s);
    }
    return 0;
}

static inline int32_t str_eq(const char* a, const char* b) {
    if (!a || !b) return 0;
    return strcmp(a, b) == 0 ? 1 : 0;
}

static inline char* int_to_str(int32_t val) {
    char* buf = (char*)malloc(24);
    if (!buf) return "";
    snprintf(buf, 24, "%d", (int)val);
    return buf;
}

static inline char* str_concat(const char* a, const char* b) {
    const char* s1 = a ? a : "";
    const char* s2 = b ? b : "";
    size_t l1 = strlen(s1);
    size_t l2 = strlen(s2);
    char* out = (char*)malloc(l1 + l2 + 1);
    if (!out) return "";
    memcpy(out, s1, l1);
    memcpy(out + l1, s2, l2);
    out[l1 + l2] = '\0';
    return out;
}

static inline int32_t file_exists(const char* path) {
    if (!path || !*path) return 0;
    FILE* f = fopen(path, "rb");
    if (!f) return 0;
    fclose(f);
    return 1;
}

static inline int32_t write_text_file(const char* path, const char* content) {
    if (!path) return -1;
    FILE* f = fopen(path, "wb");
    if (!f) return -1;
    size_t len = content ? strlen(content) : 0;
    size_t written = fwrite(content, 1, len, f);
    fclose(f);
    return (written == len) ? 0 : -2;
}

static inline char* read_text_file(const char* path) {
    if (!path) return "";
    FILE* f = fopen(path, "rb");
    if (!f) return "";
    if (fseek(f, 0, SEEK_END) != 0) {
        fclose(f);
        return "";
    }
    long sz = ftell(f);
    if (sz < 0) {
        fclose(f);
        return "";
    }
    rewind(f);
    char* buf = (char*)malloc((size_t)sz + 1);
    if (!buf) {
        fclose(f);
        return "";
    }
    size_t n = fread(buf, 1, (size_t)sz, f);
    buf[n] = '\0';
    fclose(f);
    return buf;
}

// key=value কনফিগারেশন পার্সার
static inline char* config_get_str(const char* cfg_text, const char* key, const char* default_val) {
    const char* fallback = default_val ? default_val : "";
    if (!cfg_text || !key || !*key) {
        char* copy = (char*)malloc(strlen(fallback) + 1);
        if (copy) strcpy(copy, fallback);
        return copy ? copy : "";
    }
    size_t key_len = strlen(key);
    const char* line = cfg_text;
    while (*line) {
        const char* next = strchr(line, '\n');
        size_t line_len = next ? (size_t)(next - line) : strlen(line);
        while (line_len > 0 && (line[line_len - 1] == '\r' || isspace((unsigned char)line[line_len - 1]))) {
            line_len--;
        }
        const char* p = line;
        while (line_len > 0 && isspace((unsigned char)*p)) {
            p++;
            line_len--;
        }
        if (line_len > 0 && *p != '#') {
            const char* eq = (const char*)memchr(p, '=', line_len);
            if (eq) {
                size_t klen = (size_t)(eq - p);
                while (klen > 0 && isspace((unsigned char)p[klen - 1])) klen--;
                if (klen == key_len && strncmp(p, key, key_len) == 0) {
                    const char* v = eq + 1;
                    size_t vlen = line_len - (size_t)(v - p);
                    while (vlen > 0 && isspace((unsigned char)*v)) {
                        v++;
                        vlen--;
                    }
                    char* res = (char*)malloc(vlen + 1);
                    if (!res) return "";
                    memcpy(res, v, vlen);
                    res[vlen] = '\0';
                    return res;
                }
            }
        }
        if (!next) break;
        line = next + 1;
    }
    char* copy = (char*)malloc(strlen(fallback) + 1);
    if (copy) strcpy(copy, fallback);
    return copy ? copy : "";
}

static inline int32_t config_get_int(const char* cfg_text, const char* key, int32_t default_val) {
    char* s = config_get_str(cfg_text, key, "");
    if (!s || !*s) return default_val;
    char* endp = NULL;
    long val = strtol(s, &endp, 10);
    if (endp == s) return default_val;
    return (int32_t)val;
}

// key=value কনফিগারেশন আপডেটার (কী থাকলে মান বদলায়, না থাকলে শেষে যোগ করে)
static inline char* config_set_kv(const char* cfg_text, const char* key, const char* value) {
    const char* src = cfg_text ? cfg_text : "";
    const char* k = key ? key : "";
    const char* v = value ? value : "";
    size_t klen_target = strlen(k);
    size_t vlen_target = strlen(v);

    if (klen_target == 0) {
        char* copy = (char*)malloc(strlen(src) + 1);
        if (copy) strcpy(copy, src);
        return copy ? copy : "";
    }

    size_t cap = strlen(src) + klen_target + vlen_target + 32;
    char* out = (char*)malloc(cap);
    if (!out) return "";
    size_t pos = 0;
    int replaced = 0;

    const char* line = src;
    while (*line) {
        const char* next = strchr(line, '\n');
        size_t raw_len = next ? (size_t)(next - line) : strlen(line);
        size_t trim_len = raw_len;
        while (trim_len > 0 && (line[trim_len - 1] == '\r' || isspace((unsigned char)line[trim_len - 1]))) {
            trim_len--;
        }
        const char* p = line;
        size_t lead = 0;
        while (lead < trim_len && isspace((unsigned char)p[lead])) {
            lead++;
        }

        int matched = 0;
        if (!replaced && trim_len > lead && p[lead] != '#') {
            const char* eq = (const char*)memchr(p + lead, '=', trim_len - lead);
            if (eq) {
                size_t klen = (size_t)(eq - (p + lead));
                while (klen > 0 && isspace((unsigned char)(p + lead)[klen - 1])) klen--;
                if (klen == klen_target && strncmp(p + lead, k, klen_target) == 0) {
                    matched = 1;
                    replaced = 1;
                }
            }
        }

        if (matched) {
            memcpy(out + pos, k, klen_target); pos += klen_target;
            memcpy(out + pos, " = ", 3); pos += 3;
            memcpy(out + pos, v, vlen_target); pos += vlen_target;
            out[pos++] = '\n';
        } else {
            size_t copy_len = raw_len;
            while (copy_len > 0 && line[copy_len - 1] == '\r') copy_len--;
            memcpy(out + pos, line, copy_len); pos += copy_len;
            if (next || copy_len > 0) {
                out[pos++] = '\n';
            }
        }

        if (!next) break;
        line = next + 1;
    }

    if (!replaced) {
        memcpy(out + pos, k, klen_target); pos += klen_target;
        memcpy(out + pos, " = ", 3); pos += 3;
        memcpy(out + pos, v, vlen_target); pos += vlen_target;
        out[pos++] = '\n';
    }

    out[pos] = '\0';
    return out;
}

#if defined(__ANDROID__)
#include <jni.h>
int main(int argc, char** argv);
ASTER_EXPORT jint JNICALL
Java_com_neuroaster_AsterBridge_nativeRun(JNIEnv* env, jobject thiz) {
    (void)env;
    (void)thiz;
    char* argv_dummy[] = { (char*)"libaster.so", NULL };
    return (jint)main(1, argv_dummy);
}
#endif


static inline const char* str_trim(const char* s) {
    if (!s) return "";
    while (*s == ' ' || *s == '\t' || *s == '\r' || *s == '\n') s++;
    size_t len = strlen(s);
    while (len > 0 && (s[len-1] == ' ' || s[len-1] == '\t' || s[len-1] == '\r' || s[len-1] == '\n')) len--;
    char* out = (char*)malloc(len + 1);
    if (!out) return "";
    memcpy(out, s, len);
    out[len] = '\0';
    return out;
}
static inline int str_contains(const char* h, const char* n) {
    if (!h || !n) return 0;
    return strstr(h, n) != NULL ? 1 : 0;
}


#define SQLITE_OMIT_LOAD_EXTENSION 1
#include "sqlite/sqlite3.c"

static sqlite3* _aster_dbs[32] = {0};

static inline int db_open(const char* path) {
    if (!path) return -1;
    for (int i = 1; i < 32; i++) {
        if (_aster_dbs[i] == NULL) {
            if (sqlite3_open(path, &_aster_dbs[i]) == SQLITE_OK) return i;
            if (_aster_dbs[i]) { sqlite3_close(_aster_dbs[i]); _aster_dbs[i] = NULL; }
            return -1;
        }
    }
    return -1;
}

static inline int db_exec(int handle, const char* sql) {
    if (handle <= 0 || handle >= 32 || !_aster_dbs[handle] || !sql) return -1;
    char* err = NULL;
    int rc = sqlite3_exec(_aster_dbs[handle], sql, NULL, NULL, &err);
    if (err) sqlite3_free(err);
    return rc == SQLITE_OK ? 0 : rc;
}

static inline const char* db_query_str(int handle, const char* sql) {
    if (handle <= 0 || handle >= 32 || !_aster_dbs[handle] || !sql) return "";
    sqlite3_stmt* stmt = NULL;
    if (sqlite3_prepare_v2(_aster_dbs[handle], sql, -1, &stmt, NULL) != SQLITE_OK) return "";
    char* res = strdup("");
    if (sqlite3_step(stmt) == SQLITE_ROW) {
        const unsigned char* txt = sqlite3_column_text(stmt, 0);
        if (txt) { free(res); res = strdup((const char*)txt); }
    }
    sqlite3_finalize(stmt);
    return res ? res : "";
}


static inline const char* str_part(const char* s, const char* delim, int32_t index) {
    if (!s || !delim || index < 0) return "";
    size_t dlen = strlen(delim);
    if (dlen == 0) return (index == 0) ? s : "";
    const char* cur = s;
    int32_t cur_idx = 0;
    while (cur_idx < index) {
        const char* found = strstr(cur, delim);
        if (!found) return "";
        cur = found + dlen;
        cur_idx++;
    }
    const char* end = strstr(cur, delim);
    size_t len = end ? (size_t)(end - cur) : strlen(cur);
    char* out = (char*)malloc(len + 1);
    if (!out) return "";
    memcpy(out, cur, len);
    out[len] = '\0';
    return out;
}

static inline int32_t str_to_int(const char* s) {
    if (!s) return 0;
    return (int32_t)strtol(s, NULL, 10);
}

#endif
