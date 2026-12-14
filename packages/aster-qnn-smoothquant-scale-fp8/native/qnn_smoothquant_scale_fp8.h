#ifndef ASTER_QNN_SMOOTHQUANT_SCALE_FP8_H
#define ASTER_QNN_SMOOTHQUANT_SCALE_FP8_H

#include <stdint.h>
#include <stddef.h>

#define ASTER_qnn_smoothquant_scale_fp8_DTYPE_BITS 8
#define ASTER_qnn_smoothquant_scale_fp8_OP_ID      980

typedef struct {
    const void *input;
    void *output;
    size_t num_elements;
    float scale;
    int32_t zero_point;
} aster_qnn_smoothquant_scale_fp8_ctx_t;

static inline int aster_qnn_smoothquant_scale_fp8_validate(const aster_qnn_smoothquant_scale_fp8_ctx_t *ctx) {
    return (ctx && ctx->num_elements > 0) ? 0 : -1;
}

#endif /* ASTER_QNN_SMOOTHQUANT_SCALE_FP8_H */