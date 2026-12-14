#ifndef ASTER_NN_OPT_SMOOTH_L1_WEIGHT_DECAY_H
#define ASTER_NN_OPT_SMOOTH_L1_WEIGHT_DECAY_H

#include <stdint.h>
#include <stddef.h>

#define ASTER_nn_opt_smooth_l1_weight_decay_DTYPE_BITS 32
#define ASTER_nn_opt_smooth_l1_weight_decay_OP_ID      714

typedef struct {
    const void *input;
    void *output;
    size_t num_elements;
    float scale;
    int32_t zero_point;
} aster_nn_opt_smooth_l1_weight_decay_ctx_t;

static inline int aster_nn_opt_smooth_l1_weight_decay_validate(const aster_nn_opt_smooth_l1_weight_decay_ctx_t *ctx) {
    return (ctx && ctx->num_elements > 0) ? 0 : -1;
}

#endif /* ASTER_NN_OPT_SMOOTH_L1_WEIGHT_DECAY_H */