#ifndef ASTER_QNN_QAVGPOOL2D_INT4_H
#define ASTER_QNN_QAVGPOOL2D_INT4_H

#include <stdint.h>
#include <stddef.h>

#define ASTER_qnn_qavgpool2d_int4_DTYPE_BITS 8
#define ASTER_qnn_qavgpool2d_int4_OP_ID      938

typedef struct {
    const void *input;
    void *output;
    size_t num_elements;
    float scale;
    int32_t zero_point;
} aster_qnn_qavgpool2d_int4_ctx_t;

static inline int aster_qnn_qavgpool2d_int4_validate(const aster_qnn_qavgpool2d_int4_ctx_t *ctx) {
    return (ctx && ctx->num_elements > 0) ? 0 : -1;
}

#endif /* ASTER_QNN_QAVGPOOL2D_INT4_H */