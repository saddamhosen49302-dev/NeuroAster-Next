#ifndef ASTER_P3_ABI_H
#define ASTER_P3_ABI_H

#include <stdint.h>
#include <stddef.h>

typedef uint64_t aster_stream_handle_t;

typedef enum aster_p3_status {
    ASTER_P3_OK = 0,
    ASTER_P3_ERR_INVALID_ARG = 1,
    ASTER_P3_ERR_NOT_FOUND = 2,
    ASTER_P3_ERR_BACKPRESSURE = 3,
    ASTER_P3_ERR_CIRCUIT_OPEN = 4,
    ASTER_P3_ERR_CODEC_REJECTED = 5,
    ASTER_P3_ERR_INTERNAL = 6
} aster_p3_status_t;


typedef uint64_t aster_policy_handle_t;
typedef struct aster_p3_policy_cfg aster_p3_policy_cfg_t;
typedef struct aster_p3_frame aster_p3_frame_t;
typedef struct aster_p3_recv_frame aster_p3_recv_frame_t;

#ifdef __cplusplus
extern "C" {
#endif

int32_t aster_p3_policy_create(
    aster_p3_policy_cfg_t* cfg,
    aster_policy_handle_t* out_handle,
    char** out_error
);

int32_t aster_p3_stream_open(
    aster_policy_handle_t policy_handle,
    char* service,
    char* method,
    aster_stream_handle_t* out_stream,
    char** out_error
);

int32_t aster_p3_stream_send(
    aster_stream_handle_t stream_handle,
    aster_p3_frame_t* frame,
    char** out_error
);

int32_t aster_p3_stream_recv(
    aster_stream_handle_t stream_handle,
    aster_p3_recv_frame_t* out_frame,
    char** out_error
);

int32_t aster_p3_stream_close(aster_stream_handle_t stream_handle);

void aster_p3_string_free(char* ptr);

#ifdef __cplusplus
}
#endif

#endif