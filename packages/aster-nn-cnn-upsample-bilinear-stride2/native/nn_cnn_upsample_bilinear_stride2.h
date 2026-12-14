#ifndef ASTER_NN_CNN_UPSAMPLE_BILINEAR_STRIDE2_H
#define ASTER_NN_CNN_UPSAMPLE_BILINEAR_STRIDE2_H

#include <stdint.h>
#include <stddef.h>

#define ASTER_nn_cnn_upsample_bilinear_stride2_DTYPE_BITS 32
#define ASTER_nn_cnn_upsample_bilinear_stride2_OP_ID      145

typedef struct {
    const void *input;
    void *output;
    size_t num_elements;
    float scale;
    int32_t zero_point;
} aster_nn_cnn_upsample_bilinear_stride2_ctx_t;

static inline int aster_nn_cnn_upsample_bilinear_stride2_validate(const aster_nn_cnn_upsample_bilinear_stride2_ctx_t *ctx) {
    return (ctx && ctx->num_elements > 0) ? 0 : -1;
}

#endif /* ASTER_NN_CNN_UPSAMPLE_BILINEAR_STRIDE2_H */