#ifndef ASTER_NN_CNN_DEFORMABLE_CONV2D_F32_H
#define ASTER_NN_CNN_DEFORMABLE_CONV2D_F32_H

#include <stdint.h>
#include <stddef.h>

#define ASTER_nn_cnn_deformable_conv2d_f32_DTYPE_BITS 32
#define ASTER_nn_cnn_deformable_conv2d_f32_OP_ID      46

typedef struct {
    const void *input;
    void *output;
    size_t num_elements;
    float scale;
    int32_t zero_point;
} aster_nn_cnn_deformable_conv2d_f32_ctx_t;

static inline int aster_nn_cnn_deformable_conv2d_f32_validate(const aster_nn_cnn_deformable_conv2d_f32_ctx_t *ctx) {
    return (ctx && ctx->num_elements > 0) ? 0 : -1;
}

#endif /* ASTER_NN_CNN_DEFORMABLE_CONV2D_F32_H */