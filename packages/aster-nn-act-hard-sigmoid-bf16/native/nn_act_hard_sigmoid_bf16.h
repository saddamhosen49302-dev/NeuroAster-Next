#ifndef ASTER_NN_ACT_HARD_SIGMOID_BF16_H
#define ASTER_NN_ACT_HARD_SIGMOID_BF16_H

#include <stdint.h>
#include <stddef.h>

#define ASTER_nn_act_hard_sigmoid_bf16_DTYPE_BITS 32
#define ASTER_nn_act_hard_sigmoid_bf16_OP_ID      643

typedef struct {
    const void *input;
    void *output;
    size_t num_elements;
    float scale;
    int32_t zero_point;
} aster_nn_act_hard_sigmoid_bf16_ctx_t;

static inline int aster_nn_act_hard_sigmoid_bf16_validate(const aster_nn_act_hard_sigmoid_bf16_ctx_t *ctx) {
    return (ctx && ctx->num_elements > 0) ? 0 : -1;
}

#endif /* ASTER_NN_ACT_HARD_SIGMOID_BF16_H */