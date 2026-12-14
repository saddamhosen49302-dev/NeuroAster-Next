#ifndef ASTER_QNN_DEQUANTIZE_AFFINE_UINT8_H
#define ASTER_QNN_DEQUANTIZE_AFFINE_UINT8_H

#include <stdint.h>
#include <stddef.h>

#define ASTER_qnn_dequantize_affine_uint8_DTYPE_BITS 8
#define ASTER_qnn_dequantize_affine_uint8_OP_ID      857

typedef struct {
    const void *input;
    void *output;
    size_t num_elements;
    float scale;
    int32_t zero_point;
} aster_qnn_dequantize_affine_uint8_ctx_t;

static inline int aster_qnn_dequantize_affine_uint8_validate(const aster_qnn_dequantize_affine_uint8_ctx_t *ctx) {
    return (ctx && ctx->num_elements > 0) ? 0 : -1;
}

#endif /* ASTER_QNN_DEQUANTIZE_AFFINE_UINT8_H */