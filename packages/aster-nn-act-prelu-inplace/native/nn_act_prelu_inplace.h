#ifndef ASTER_NN_ACT_PRELU_INPLACE_H
#define ASTER_NN_ACT_PRELU_INPLACE_H

#include <stdint.h>
#include <stddef.h>

#define ASTER_nn_act_prelu_inplace_DTYPE_BITS 32
#define ASTER_nn_act_prelu_inplace_OP_ID      569

typedef struct {
    const void *input;
    void *output;
    size_t num_elements;
    float scale;
    int32_t zero_point;
} aster_nn_act_prelu_inplace_ctx_t;

static inline int aster_nn_act_prelu_inplace_validate(const aster_nn_act_prelu_inplace_ctx_t *ctx) {
    return (ctx && ctx->num_elements > 0) ? 0 : -1;
}

#endif /* ASTER_NN_ACT_PRELU_INPLACE_H */