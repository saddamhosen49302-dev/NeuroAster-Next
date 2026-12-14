#ifndef ASTER_NN_ATTN_SLIDING_WINDOW_ATTN_BF16_H
#define ASTER_NN_ATTN_SLIDING_WINDOW_ATTN_BF16_H

#include <stdint.h>
#include <stddef.h>

#define ASTER_nn_attn_sliding_window_attn_bf16_DTYPE_BITS 16
#define ASTER_nn_attn_sliding_window_attn_bf16_OP_ID      388

typedef struct {
    const void *input;
    void *output;
    size_t num_elements;
    float scale;
    int32_t zero_point;
} aster_nn_attn_sliding_window_attn_bf16_ctx_t;

static inline int aster_nn_attn_sliding_window_attn_bf16_validate(const aster_nn_attn_sliding_window_attn_bf16_ctx_t *ctx) {
    return (ctx && ctx->num_elements > 0) ? 0 : -1;
}

#endif /* ASTER_NN_ATTN_SLIDING_WINDOW_ATTN_BF16_H */