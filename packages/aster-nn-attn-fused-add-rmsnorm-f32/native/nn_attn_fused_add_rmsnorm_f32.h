#ifndef ASTER_NN_ATTN_FUSED_ADD_RMSNORM_F32_H
#define ASTER_NN_ATTN_FUSED_ADD_RMSNORM_F32_H

#include <stdint.h>
#include <stddef.h>

#define ASTER_nn_attn_fused_add_rmsnorm_f32_DTYPE_BITS 16
#define ASTER_nn_attn_fused_add_rmsnorm_f32_OP_ID      501

typedef struct {
    const void *input;
    void *output;
    size_t num_elements;
    float scale;
    int32_t zero_point;
} aster_nn_attn_fused_add_rmsnorm_f32_ctx_t;

static inline int aster_nn_attn_fused_add_rmsnorm_f32_validate(const aster_nn_attn_fused_add_rmsnorm_f32_ctx_t *ctx) {
    return (ctx && ctx->num_elements > 0) ? 0 : -1;
}

#endif /* ASTER_NN_ATTN_FUSED_ADD_RMSNORM_F32_H */