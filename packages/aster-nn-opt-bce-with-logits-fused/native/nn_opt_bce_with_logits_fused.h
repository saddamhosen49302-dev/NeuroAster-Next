#ifndef ASTER_NN_OPT_BCE_WITH_LOGITS_FUSED_H
#define ASTER_NN_OPT_BCE_WITH_LOGITS_FUSED_H

#include <stdint.h>
#include <stddef.h>

#define ASTER_nn_opt_bce_with_logits_fused_DTYPE_BITS 32
#define ASTER_nn_opt_bce_with_logits_fused_OP_ID      730

typedef struct {
    const void *input;
    void *output;
    size_t num_elements;
    float scale;
    int32_t zero_point;
} aster_nn_opt_bce_with_logits_fused_ctx_t;

static inline int aster_nn_opt_bce_with_logits_fused_validate(const aster_nn_opt_bce_with_logits_fused_ctx_t *ctx) {
    return (ctx && ctx->num_elements > 0) ? 0 : -1;
}

#endif /* ASTER_NN_OPT_BCE_WITH_LOGITS_FUSED_H */