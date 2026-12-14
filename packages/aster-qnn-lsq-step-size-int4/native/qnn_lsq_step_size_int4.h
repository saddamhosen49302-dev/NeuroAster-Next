#ifndef ASTER_QNN_LSQ_STEP_SIZE_INT4_H
#define ASTER_QNN_LSQ_STEP_SIZE_INT4_H

#include <stdint.h>
#include <stddef.h>

#define ASTER_qnn_lsq_step_size_int4_DTYPE_BITS 8
#define ASTER_qnn_lsq_step_size_int4_OP_ID      963

typedef struct {
    const void *input;
    void *output;
    size_t num_elements;
    float scale;
    int32_t zero_point;
} aster_qnn_lsq_step_size_int4_ctx_t;

static inline int aster_qnn_lsq_step_size_int4_validate(const aster_qnn_lsq_step_size_int4_ctx_t *ctx) {
    return (ctx && ctx->num_elements > 0) ? 0 : -1;
}

#endif /* ASTER_QNN_LSQ_STEP_SIZE_INT4_H */