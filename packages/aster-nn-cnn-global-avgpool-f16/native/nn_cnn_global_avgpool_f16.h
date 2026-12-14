#ifndef ASTER_NN_CNN_GLOBAL_AVGPOOL_F16_H
#define ASTER_NN_CNN_GLOBAL_AVGPOOL_F16_H

#include <stdint.h>
#include <stddef.h>

#define ASTER_nn_cnn_global_avgpool_f16_DTYPE_BITS 32
#define ASTER_nn_cnn_global_avgpool_f16_OP_ID      102

typedef struct {
    const void *input;
    void *output;
    size_t num_elements;
    float scale;
    int32_t zero_point;
} aster_nn_cnn_global_avgpool_f16_ctx_t;

static inline int aster_nn_cnn_global_avgpool_f16_validate(const aster_nn_cnn_global_avgpool_f16_ctx_t *ctx) {
    return (ctx && ctx->num_elements > 0) ? 0 : -1;
}

#endif /* ASTER_NN_CNN_GLOBAL_AVGPOOL_F16_H */