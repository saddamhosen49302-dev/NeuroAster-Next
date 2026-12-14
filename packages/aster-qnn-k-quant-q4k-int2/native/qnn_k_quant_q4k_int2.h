#ifndef ASTER_QNN_K_QUANT_Q4K_INT2_H
#define ASTER_QNN_K_QUANT_Q4K_INT2_H

#include <stdint.h>
#include <stddef.h>

#define ASTER_qnn_k_quant_q4k_int2_DTYPE_BITS 8
#define ASTER_qnn_k_quant_q4k_int2_OP_ID      984

typedef struct {
    const void *input;
    void *output;
    size_t num_elements;
    float scale;
    int32_t zero_point;
} aster_qnn_k_quant_q4k_int2_ctx_t;

static inline int aster_qnn_k_quant_q4k_int2_validate(const aster_qnn_k_quant_q4k_int2_ctx_t *ctx) {
    return (ctx && ctx->num_elements > 0) ? 0 : -1;
}

#endif /* ASTER_QNN_K_QUANT_Q4K_INT2_H */