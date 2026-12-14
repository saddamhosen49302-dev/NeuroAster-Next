#ifndef ASTER_NN_RNN_SEQ2SEQ_DEC_STATEFUL_H
#define ASTER_NN_RNN_SEQ2SEQ_DEC_STATEFUL_H

#include <stdint.h>
#include <stddef.h>

#define ASTER_nn_rnn_seq2seq_dec_stateful_DTYPE_BITS 32
#define ASTER_nn_rnn_seq2seq_dec_stateful_OP_ID      290

typedef struct {
    const void *input;
    void *output;
    size_t num_elements;
    float scale;
    int32_t zero_point;
} aster_nn_rnn_seq2seq_dec_stateful_ctx_t;

static inline int aster_nn_rnn_seq2seq_dec_stateful_validate(const aster_nn_rnn_seq2seq_dec_stateful_ctx_t *ctx) {
    return (ctx && ctx->num_elements > 0) ? 0 : -1;
}

#endif /* ASTER_NN_RNN_SEQ2SEQ_DEC_STATEFUL_H */