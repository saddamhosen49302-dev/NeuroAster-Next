#include <stdio.h>
#include <stdlib.h>
#include <stdint.h>
#include <string.h>

#ifdef _WIN32
#include <io.h>
#define ASTER_ACCESS _access
#define F_OK 0
#else
#include <unistd.h>
#define ASTER_ACCESS access
#endif

int64_t aster_fs_exists(const char* path) {
    if (!path) return 0;
    return (ASTER_ACCESS(path, F_OK) == 0) ? 1 : 0;
}

char* aster_fs_read_to_string(const char* path) {
    if (!path) {
        char* empty = (char*)malloc(1);
        if (empty) empty[0] = '\0';
        return empty;
    }
    FILE* f = fopen(path, "rb");
    if (!f) {
        char* empty = (char*)malloc(1);
        if (empty) empty[0] = '\0';
        return empty;
    }
    if (fseek(f, 0, SEEK_END) != 0) {
        fclose(f);
        char* empty = (char*)malloc(1);
        if (empty) empty[0] = '\0';
        return empty;
    }
    long size = ftell(f);
    if (size < 0) size = 0;
    rewind(f);

    char* buf = (char*)malloc((size_t)size + 1);
    if (!buf) {
        fclose(f);
        return NULL;
    }
    size_t read_len = fread(buf, 1, (size_t)size, f);
    buf[read_len] = '\0';
    fclose(f);
    return buf;
}

int64_t aster_fs_write_string(const char* path, const char* content) {
    if (!path) return -1;
    FILE* f = fopen(path, "wb");
    if (!f) return -1;
    if (content) {
        size_t len = strlen(content);
        if (len > 0 && fwrite(content, 1, len, f) != len) {
            fclose(f);
            return -1;
        }
    }
    fclose(f);
    return 0;
}

int64_t aster_fs_append_string(const char* path, const char* content) {
    if (!path) return -1;
    FILE* f = fopen(path, "ab");
    if (!f) return -1;
    if (content) {
        size_t len = strlen(content);
        if (len > 0 && fwrite(content, 1, len, f) != len) {
            fclose(f);
            return -1;
        }
    }
    fclose(f);
    return 0;
}

int64_t aster_fs_remove(const char* path) {
    if (!path) return -1;
    return (remove(path) == 0) ? 0 : -1;
}