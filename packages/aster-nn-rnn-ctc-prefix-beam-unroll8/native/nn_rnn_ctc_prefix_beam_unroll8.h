#ifndef ASTER_NN_RNN_CTC_PREFIX_BEAM_UNROLL8_H
#define ASTER_NN_RNN_CTC_PREFIX_BEAM_UNROLL8_H

#include <stdint.h>
#include <stddef.h>

#define ASTER_nn_rnn_ctc_prefix_beam_unroll8_DTYPE_BITS 32
#define ASTER_nn_rnn_ctc_prefix_beam_unroll8_OP_ID      324

typedef struct {
    const void *input;
    void *output;
    size_t num_elements;
    float scale;
    int32_t zero_point;
} aster_nn_rnn_ctc_prefix_beam_unroll8_ctx_t;

static inline int aster_nn_rnn_ctc_prefix_beam_unroll8_validate(const aster_nn_rnn_ctc_prefix_beam_unroll8_ctx_t *ctx) {
    return (ctx && ctx->num_elements > 0) ? 0 : -1;
}

#endif /* ASTER_NN_RNN_CTC_PREFIX_BEAM_UNROLL8_H */