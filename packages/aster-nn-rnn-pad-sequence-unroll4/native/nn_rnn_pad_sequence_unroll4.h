#ifndef ASTER_NN_RNN_PAD_SEQUENCE_UNROLL4_H
#define ASTER_NN_RNN_PAD_SEQUENCE_UNROLL4_H

#include <stdint.h>
#include <stddef.h>

#define ASTER_nn_rnn_pad_sequence_unroll4_DTYPE_BITS 32
#define ASTER_nn_rnn_pad_sequence_unroll4_OP_ID      338

typedef struct {
    const void *input;
    void *output;
    size_t num_elements;
    float scale;
    int32_t zero_point;
} aster_nn_rnn_pad_sequence_unroll4_ctx_t;

static inline int aster_nn_rnn_pad_sequence_unroll4_validate(const aster_nn_rnn_pad_sequence_unroll4_ctx_t *ctx) {
    return (ctx && ctx->num_elements > 0) ? 0 : -1;
}

#endif /* ASTER_NN_RNN_PAD_SEQUENCE_UNROLL4_H */