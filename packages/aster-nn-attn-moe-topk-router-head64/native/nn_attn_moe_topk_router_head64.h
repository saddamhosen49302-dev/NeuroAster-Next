#ifndef ASTER_NN_ATTN_MOE_TOPK_ROUTER_HEAD64_H
#define ASTER_NN_ATTN_MOE_TOPK_ROUTER_HEAD64_H

#include <stdint.h>
#include <stddef.h>

#define ASTER_nn_attn_moe_topk_router_head64_DTYPE_BITS 16
#define ASTER_nn_attn_moe_topk_router_head64_OP_ID      454

typedef struct {
    const void *input;
    void *output;
    size_t num_elements;
    float scale;
    int32_t zero_point;
} aster_nn_attn_moe_topk_router_head64_ctx_t;

static inline int aster_nn_attn_moe_topk_router_head64_validate(const aster_nn_attn_moe_topk_router_head64_ctx_t *ctx) {
    return (ctx && ctx->num_elements > 0) ? 0 : -1;
}

#endif /* ASTER_NN_ATTN_MOE_TOPK_ROUTER_HEAD64_H */