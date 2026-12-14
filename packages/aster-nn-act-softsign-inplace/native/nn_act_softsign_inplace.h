#ifndef ASTER_NN_ACT_SOFTSIGN_INPLACE_H
#define ASTER_NN_ACT_SOFTSIGN_INPLACE_H

#include <stdint.h>
#include <stddef.h>

#define ASTER_nn_act_softsign_inplace_DTYPE_BITS 32
#define ASTER_nn_act_softsign_inplace_OP_ID      624

typedef struct {
    const void *input;
    void *output;
    size_t num_elements;
    float scale;
    int32_t zero_point;
} aster_nn_act_softsign_inplace_ctx_t;

static inline int aster_nn_act_softsign_inplace_validate(const aster_nn_act_softsign_inplace_ctx_t *ctx) {
    return (ctx && ctx->num_elements > 0) ? 0 : -1;
}

#endif /* ASTER_NN_ACT_SOFTSIGN_INPLACE_H */