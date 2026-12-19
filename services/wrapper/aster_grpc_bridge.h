#ifndef ASTER_GRPC_BRIDGE_H
#define ASTER_GRPC_BRIDGE_H

#include <stdint.h>
#include <stddef.h>
#include "aster_go_bridge.h"

#ifdef __cplusplus
extern "C" {
#endif

/* ---------- Common Byte Buffer ---------- */

typedef struct {
    uint8_t *ptr;
    size_t len;
} aster_bytes_t;

void aster_grpc_free_bytes(aster_bytes_t buf);

/* ---------- 1. Protobuf Codec Hooks (aster.net.codec) ---------- */

typedef enum {
    ASTER_CODEC_OK = 0,
    ASTER_CODEC_ERR_INVALID_WIRE_TYPE = 1,
    ASTER_CODEC_ERR_TRUNCATED_BUFFER = 2,
    ASTER_CODEC_ERR_UNKNOWN_FIELD = 3,
    ASTER_CODEC_ERR_BRIDGE_FAILURE = 4
} aster_codec_status_t;

uint64_t aster_proto_codec_new(void);
void aster_proto_codec_free(uint64_t codec_handle);

aster_codec_status_t aster_proto_marshal(
    uint64_t codec_handle,
    aster_str_t type_url,
    aster_bytes_t payload,
    aster_bytes_t *out_bytes,
    aster_str_t *out_error
);

aster_codec_status_t aster_proto_unmarshal(
    uint64_t codec_handle,
    aster_str_t type_url,
    aster_bytes_t bytes,
    aster_bytes_t *out_payload,
    aster_str_t *out_error
);

/* ---------- 2. gRPC Client & Server Hooks (aster.net.rpc) ---------- */

typedef struct {
    aster_str_t key;
    aster_str_t value;
} aster_grpc_kv_t;

typedef struct {
    aster_str_t authority;
    uint64_t timeout_ms;
    aster_grpc_kv_t *metadata;
    size_t metadata_len;
} aster_grpc_call_opts_t;

typedef struct {
    uint16_t status_code;
    aster_bytes_t body;
    aster_grpc_kv_t *headers;
    size_t headers_len;
    aster_str_t error_message;
} aster_grpc_response_t;

uint64_t aster_grpc_dial(
    aster_str_t target,
    uint8_t tls_enabled,
    aster_str_t *out_error
);

int32_t aster_grpc_unary(
    uint64_t channel_handle,
    aster_str_t service,
    aster_str_t method,
    aster_str_t type_url,
    aster_bytes_t request_bytes,
    aster_grpc_call_opts_t opts,
    aster_grpc_response_t *out_resp
);

void aster_grpc_response_free(aster_grpc_response_t *resp);
void aster_grpc_channel_close(uint64_t channel_handle);

uint64_t aster_grpc_server_bind(
    aster_str_t listen_addr,
    aster_str_t *out_error
);

int32_t aster_grpc_server_serve(uint64_t server_handle);
void aster_grpc_server_shutdown(uint64_t server_handle);

#ifdef __cplusplus
}
#endif

#endif /* ASTER_GRPC_BRIDGE_H */
