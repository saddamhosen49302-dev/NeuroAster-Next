#ifndef ASTER_NN_OPT_COSINE_SIM_LOSS_FUSED_H
#define ASTER_NN_OPT_COSINE_SIM_LOSS_FUSED_H

#include <stdint.h>
#include <stddef.h>

#define ASTER_nn_opt_cosine_sim_loss_fused_DTYPE_BITS 32
#define ASTER_nn_opt_cosine_sim_loss_fused_OP_ID      775

typedef struct {
    const void *input;
    void *output;
    size_t num_elements;
    float scale;
    int32_t zero_point;
} aster_nn_opt_cosine_sim_loss_fused_ctx_t;

static inline int aster_nn_opt_cosine_sim_loss_fused_validate(const aster_nn_opt_cosine_sim_loss_fused_ctx_t *ctx) {
    return (ctx && ctx->num_elements > 0) ? 0 : -1;
}

#endif /* ASTER_NN_OPT_COSINE_SIM_LOSS_FUSED_H */