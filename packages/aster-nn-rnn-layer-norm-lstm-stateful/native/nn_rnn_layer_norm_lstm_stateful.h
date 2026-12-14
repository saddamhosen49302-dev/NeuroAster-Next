#ifndef ASTER_NN_RNN_LAYER_NORM_LSTM_STATEFUL_H
#define ASTER_NN_RNN_LAYER_NORM_LSTM_STATEFUL_H

#include <stdint.h>
#include <stddef.h>

#define ASTER_nn_rnn_layer_norm_lstm_stateful_DTYPE_BITS 32
#define ASTER_nn_rnn_layer_norm_lstm_stateful_OP_ID      240

typedef struct {
    const void *input;
    void *output;
    size_t num_elements;
    float scale;
    int32_t zero_point;
} aster_nn_rnn_layer_norm_lstm_stateful_ctx_t;

static inline int aster_nn_rnn_layer_norm_lstm_stateful_validate(const aster_nn_rnn_layer_norm_lstm_stateful_ctx_t *ctx) {
    return (ctx && ctx->num_elements > 0) ? 0 : -1;
}

#endif /* ASTER_NN_RNN_LAYER_NORM_LSTM_STATEFUL_H */