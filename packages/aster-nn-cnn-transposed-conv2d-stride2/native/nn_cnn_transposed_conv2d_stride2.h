#ifndef ASTER_NN_CNN_TRANSPOSED_CONV2D_STRIDE2_H
#define ASTER_NN_CNN_TRANSPOSED_CONV2D_STRIDE2_H

#include <stdint.h>
#include <stddef.h>

#define ASTER_nn_cnn_transposed_conv2d_stride2_DTYPE_BITS 32
#define ASTER_nn_cnn_transposed_conv2d_stride2_OP_ID      40

typedef struct {
    const void *input;
    void *output;
    size_t num_elements;
    float scale;
    int32_t zero_point;
} aster_nn_cnn_transposed_conv2d_stride2_ctx_t;

static inline int aster_nn_cnn_transposed_conv2d_stride2_validate(const aster_nn_cnn_transposed_conv2d_stride2_ctx_t *ctx) {
    return (ctx && ctx->num_elements > 0) ? 0 : -1;
}

#endif /* ASTER_NN_CNN_TRANSPOSED_CONV2D_STRIDE2_H */