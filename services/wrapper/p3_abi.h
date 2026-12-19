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

#endif
