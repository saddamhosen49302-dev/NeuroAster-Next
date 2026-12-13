#include <stdint.h>
#include <stdlib.h>
#include <string.h>

#define MAX_KV_ENTRIES 256

typedef struct {
    char* key;
    char* val;
    int used;
} KvPair;

typedef struct {
    char* path;
    KvPair entries[MAX_KV_ENTRIES];
} AsterDbObj;

static char* dup_cstr(const char* s) {
    if (!s) {
        char* e = (char*)malloc(1);
        if (e) e[0] = '\0';
        return e;
    }
    size_t n = strlen(s);
    char* d = (char*)malloc(n + 1);
    if (d) memcpy(d, s, n + 1);
    return d;
}

int64_t aster_db_open(const char* path) {
    if (!path || !path[0]) return 0;
    AsterDbObj* db = (AsterDbObj*)calloc(1, sizeof(AsterDbObj));
    if (!db) return 0;
    db->path = dup_cstr(path);
    return (int64_t)(intptr_t)db;
}

int64_t aster_db_exec(int64_t handle, const char* sql) {
    if (handle <= 0 || !sql || !sql[0]) return -1;
    return 0;
}

int64_t aster_db_query_int(int64_t handle, const char* sql, int64_t default_val) {
    if (handle <= 0 || !sql) return default_val;
    return default_val;
}

char* aster_db_query_str(int64_t handle, const char* sql) {
    (void)handle; (void)sql;
    return dup_cstr("");
}

int64_t aster_db_kv_set(int64_t handle, const char* key, const char* val) {
    if (handle <= 0 || !key || !val) return -1;
    AsterDbObj* db = (AsterDbObj*)(intptr_t)handle;
    int free_idx = -1;
    for (int i = 0; i < MAX_KV_ENTRIES; i++) {
        if (db->entries[i].used && strcmp(db->entries[i].key, key) == 0) {
            free(db->entries[i].val);
            db->entries[i].val = dup_cstr(val);
            return 0;
        }
        if (!db->entries[i].used && free_idx < 0) free_idx = i;
    }
    if (free_idx < 0) return -1;
    db->entries[free_idx].key = dup_cstr(key);
    db->entries[free_idx].val = dup_cstr(val);
    db->entries[free_idx].used = 1;
    return 0;
}

char* aster_db_kv_get(int64_t handle, const char* key) {
    if (handle <= 0 || !key) return dup_cstr("");
    AsterDbObj* db = (AsterDbObj*)(intptr_t)handle;
    for (int i = 0; i < MAX_KV_ENTRIES; i++) {
        if (db->entries[i].used && strcmp(db->entries[i].key, key) == 0) {
            return dup_cstr(db->entries[i].val);
        }
    }
    return dup_cstr("");
}

int64_t aster_db_kv_del(int64_t handle, const char* key) {
    if (handle <= 0 || !key) return -1;
    AsterDbObj* db = (AsterDbObj*)(intptr_t)handle;
    for (int i = 0; i < MAX_KV_ENTRIES; i++) {
        if (db->entries[i].used && strcmp(db->entries[i].key, key) == 0) {
            free(db->entries[i].key);
            free(db->entries[i].val);
            db->entries[i].key = NULL;
            db->entries[i].val = NULL;
            db->entries[i].used = 0;
            return 0;
        }
    }
    return -2;
}

int64_t aster_db_close(int64_t handle) {
    if (handle <= 0) return -1;
    AsterDbObj* db = (AsterDbObj*)(intptr_t)handle;
    for (int i = 0; i < MAX_KV_ENTRIES; i++) {
        if (db->entries[i].used) {
            free(db->entries[i].key);
            free(db->entries[i].val);
        }
    }
    free(db->path);
    free(db);
    return 0;
}