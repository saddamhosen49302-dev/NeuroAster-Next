#ifndef ASTER_NN_ATTN_SLIDING_WINDOW_ATTN_HEAD128_H
#define ASTER_NN_ATTN_SLIDING_WINDOW_ATTN_HEAD128_H

#include <stdint.h>
#include <stddef.h>

#define ASTER_nn_attn_sliding_window_attn_head128_DTYPE_BITS 16
#define ASTER_nn_attn_sliding_window_attn_head128_OP_ID      390

typedef struct {
    const void *input;
    void *output;
    size_t num_elements;
    float scale;
    int32_t zero_point;
} aster_nn_attn_sliding_window_attn_head128_ctx_t;

static inline int aster_nn_attn_sliding_window_attn_head128_validate(const aster_nn_attn_sliding_window_attn_head128_ctx_t *ctx) {
    return (ctx && ctx->num_elements > 0) ? 0 : -1;
}

#endif /* ASTER_NN_ATTN_SLIDING_WINDOW_ATTN_HEAD128_H */