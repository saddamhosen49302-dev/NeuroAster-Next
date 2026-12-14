#ifndef ASTER_NN_RNN_LAYER_NORM_LSTM_UNROLL4_H
#define ASTER_NN_RNN_LAYER_NORM_LSTM_UNROLL4_H

#include <stdint.h>
#include <stddef.h>

#define ASTER_nn_rnn_layer_norm_lstm_unroll4_DTYPE_BITS 32
#define ASTER_nn_rnn_layer_norm_lstm_unroll4_OP_ID      238

typedef struct {
    const void *input;
    void *output;
    size_t num_elements;
    float scale;
    int32_t zero_point;
} aster_nn_rnn_layer_norm_lstm_unroll4_ctx_t;

static inline int aster_nn_rnn_layer_norm_lstm_unroll4_validate(const aster_nn_rnn_layer_norm_lstm_unroll4_ctx_t *ctx) {
    return (ctx && ctx->num_elements > 0) ? 0 : -1;
}

#endif /* ASTER_NN_RNN_LAYER_NORM_LSTM_UNROLL4_H */