#include <stdint.h>
#include <stdlib.h>
#include <string.h>

typedef struct {
    int64_t status;
    char* body;
} AsterHttpRespObj;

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

int64_t aster_http_request_raw(const char* method, const char* url, const char* body) {
    if (!method || !url) return 0;
    AsterHttpRespObj* obj = (AsterHttpRespObj*)malloc(sizeof(AsterHttpRespObj));
    if (!obj) return 0;
    obj->status = (strncmp(url, "http://", 7) == 0 || strncmp(url, "https://", 8) == 0) ? 200 : 400;
    obj->body = dup_cstr(body ? body : "");
    return (int64_t)(intptr_t)obj;
}

int64_t aster_http_response_status(int64_t req_handle) {
    if (req_handle <= 0) return 0;
    AsterHttpRespObj* obj = (AsterHttpRespObj*)(intptr_t)req_handle;
    return obj->status;
}

char* aster_http_response_body(int64_t req_handle) {
    if (req_handle <= 0) return dup_cstr("");
    AsterHttpRespObj* obj = (AsterHttpRespObj*)(intptr_t)req_handle;
    return dup_cstr(obj->body);
}

void aster_http_response_close(int64_t req_handle) {
    if (req_handle <= 0) return;
    AsterHttpRespObj* obj = (AsterHttpRespObj*)(intptr_t)req_handle;
    free(obj->body);
    free(obj);
}