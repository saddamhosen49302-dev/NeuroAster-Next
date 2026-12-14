#ifndef ASTER_NN_CNN_PIXEL_UNSHUFFLE_K3X3_H
#define ASTER_NN_CNN_PIXEL_UNSHUFFLE_K3X3_H

#include <stdint.h>
#include <stddef.h>

#define ASTER_nn_cnn_pixel_unshuffle_k3x3_DTYPE_BITS 32
#define ASTER_nn_cnn_pixel_unshuffle_k3x3_OP_ID      133

typedef struct {
    const void *input;
    void *output;
    size_t num_elements;
    float scale;
    int32_t zero_point;
} aster_nn_cnn_pixel_unshuffle_k3x3_ctx_t;

static inline int aster_nn_cnn_pixel_unshuffle_k3x3_validate(const aster_nn_cnn_pixel_unshuffle_k3x3_ctx_t *ctx) {
    return (ctx && ctx->num_elements > 0) ? 0 : -1;
}

#endif /* ASTER_NN_CNN_PIXEL_UNSHUFFLE_K3X3_H */