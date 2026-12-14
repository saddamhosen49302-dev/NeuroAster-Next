#ifndef ASTER_NN_RNN_SEQ2SEQ_DEC_F32_H
#define ASTER_NN_RNN_SEQ2SEQ_DEC_F32_H

#include <stdint.h>
#include <stddef.h>

#define ASTER_nn_rnn_seq2seq_dec_f32_DTYPE_BITS 32
#define ASTER_nn_rnn_seq2seq_dec_f32_OP_ID      286

typedef struct {
    const void *input;
    void *output;
    size_t num_elements;
    float scale;
    int32_t zero_point;
} aster_nn_rnn_seq2seq_dec_f32_ctx_t;

static inline int aster_nn_rnn_seq2seq_dec_f32_validate(const aster_nn_rnn_seq2seq_dec_f32_ctx_t *ctx) {
    return (ctx && ctx->num_elements > 0) ? 0 : -1;
}

#endif /* ASTER_NN_RNN_SEQ2SEQ_DEC_F32_H */