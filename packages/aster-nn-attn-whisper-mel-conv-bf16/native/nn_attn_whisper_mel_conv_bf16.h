#ifndef ASTER_NN_ATTN_WHISPER_MEL_CONV_BF16_H
#define ASTER_NN_ATTN_WHISPER_MEL_CONV_BF16_H

#include <stdint.h>
#include <stddef.h>

#define ASTER_nn_attn_whisper_mel_conv_bf16_DTYPE_BITS 16
#define ASTER_nn_attn_whisper_mel_conv_bf16_OP_ID      528

typedef struct {
    const void *input;
    void *output;
    size_t num_elements;
    float scale;
    int32_t zero_point;
} aster_nn_attn_whisper_mel_conv_bf16_ctx_t;

static inline int aster_nn_attn_whisper_mel_conv_bf16_validate(const aster_nn_attn_whisper_mel_conv_bf16_ctx_t *ctx) {
    return (ctx && ctx->num_elements > 0) ? 0 : -1;
}

#endif /* ASTER_NN_ATTN_WHISPER_MEL_CONV_BF16_H */