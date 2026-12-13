#include <stdint.h>
#include <stdlib.h>
#include <string.h>

#ifdef _WIN32
#include <direct.h>
#define ASTER_GETCWD _getcwd
#else
#include <unistd.h>
#define ASTER_GETCWD getcwd
#endif

static char* aster_dup_empty(void) {
    char* s = (char*)malloc(1);
    if (s) s[0] = '\0';
    return s;
}

static char* aster_dup_cstr(const char* src) {
    if (!src) return aster_dup_empty();
    size_t len = strlen(src);
    char* dst = (char*)malloc(len + 1);
    if (!dst) return NULL;
    memcpy(dst, src, len + 1);
    return dst;
}

char* aster_env_get(const char* key) {
    if (!key) return aster_dup_empty();
    const char* val = getenv(key);
    return aster_dup_cstr(val);
}

int64_t aster_env_has(const char* key) {
    if (!key) return 0;
    return (getenv(key) != NULL) ? 1 : 0;
}

int64_t aster_env_set(const char* key, const char* val) {
    if (!key || !val) return -1;
#ifdef _WIN32
    return (_putenv_s(key, val) == 0) ? 0 : -1;
#else
    return (setenv(key, val, 1) == 0) ? 0 : -1;
#endif
}

char* aster_env_cwd(void) {
    char buf[4096];
    if (ASTER_GETCWD(buf, sizeof(buf)) != NULL) {
        return aster_dup_cstr(buf);
    }
    return aster_dup_empty();
}

int64_t aster_process_exec(const char* cmd) {
    if (!cmd) return -1;
    return (int64_t)system(cmd);
}