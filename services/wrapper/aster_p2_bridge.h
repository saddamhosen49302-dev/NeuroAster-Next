#ifndef ASTER_P2_BRIDGE_H
#define ASTER_P2_BRIDGE_H

#include <stddef.h>
#include <stdint.h>

#include "aster_grpc_bridge.h"

#ifdef __cplusplus
extern "C" {
#endif

/* ABI version: major in bits [31:16], minor in bits [15:0]. */
#define ASTER_P2_ABI_VERSION 0x00020000u

typedef uint64_t aster_stream_handle_t;
typedef uint64_t aster_policy_handle_t;

typedef enum aster_p2_status {
    ASTER_P2_OK = 0,
    ASTER_P2_ERR_INVALID_ARG = 1,
    ASTER_P2_ERR_INVALID_HANDLE = 2,
    ASTER_P2_ERR_EOF = 3,
    ASTER_P2_ERR_CANCELLED = 4,
    ASTER_P2_ERR_DEADLINE_EXCEEDED = 5,
    ASTER_P2_ERR_BACKPRESSURE = 6,
    ASTER_P2_ERR_CIRCUIT_OPEN = 7,
    ASTER_P2_ERR_BULKHEAD_FULL = 8,
    ASTER_P2_ERR_INTERNAL = 9
} aster_p2_status_t;

typedef enum aster_stream_kind {
    ASTER_STREAM_SERVER = 0,
    ASTER_STREAM_CLIENT = 1,
    ASTER_STREAM_BIDI = 2
} aster_stream_kind_t;

typedef enum aster_backoff_kind {
    ASTER_BACKOFF_CONSTANT = 0,
    ASTER_BACKOFF_LINEAR = 1,
    ASTER_BACKOFF_EXPONENTIAL_JITTER = 2
} aster_backoff_kind_t;

typedef enum aster_circuit_state {
    ASTER_CIRCUIT_CLOSED = 0,
    ASTER_CIRCUIT_OPEN = 1,
    ASTER_CIRCUIT_HALF_OPEN = 2
} aster_circuit_state_t;

typedef struct aster_byte_slice {
    const uint8_t* data;
    size_t len;
} aster_byte_slice_t;

typedef struct aster_kv_view {
    const char* key;
    size_t key_len;
    const char* value;
    size_t value_len;
} aster_kv_view_t;

typedef struct aster_stream_options {
    uint64_t timeout_ms;
    uint32_t max_inflight_frames;
    uint64_t send_buffer_bytes;
    uint64_t recv_buffer_bytes;
    const aster_kv_view_t* metadata;
    size_t metadata_len;
} aster_stream_options_t;

typedef struct aster_stream_frame {
    uint64_t sequence;
    const char* type_url;
    aster_byte_slice_t payload;
    const aster_kv_view_t* metadata;
    size_t metadata_len;
    uint8_t end_of_stream;
} aster_stream_frame_t;

typedef struct aster_stream_status {
    uint16_t grpc_code;
    uint8_t cancelled;
    uint8_t deadline_exceeded;
    const char* message;
} aster_stream_status_t;

typedef struct aster_resilience_config {
    uint64_t call_timeout_ms;
    uint32_t max_attempts;
    uint64_t base_delay_ms;
    uint64_t max_delay_ms;
    aster_backoff_kind_t backoff_kind;
    uint8_t respect_idempotency_key;
    uint32_t cb_failure_threshold;
    uint32_t cb_success_threshold_half_open;
    uint64_t cb_open_cooldown_ms;
    uint32_t bulkhead_max_concurrent;
    uint32_t bulkhead_max_queue;
    uint64_t bulkhead_acquire_timeout_ms;
} aster_resilience_config_t;

typedef struct aster_policy_telemetry {
    aster_circuit_state_t circuit_state;
    uint32_t attempts_used;
    uint32_t inflight_calls;
    uint16_t last_grpc_code;
} aster_policy_telemetry_t;

uint32_t aster_p2_abi_version(void);
void aster_p2_string_free(char* ptr);
void aster_p2_bytes_free(uint8_t* ptr, size_t len);

int32_t aster_grpc_stream_open(
    uint64_t channel_handle,
    const char* service,
    const char* method,
    aster_stream_kind_t kind,
    const aster_stream_options_t* opts,
    aster_stream_handle_t* out_stream_handle,
    char** out_error
);

int32_t aster_grpc_stream_send(
    aster_stream_handle_t stream_handle,
    const aster_stream_frame_t* frame,
    char** out_error
);

int32_t aster_grpc_stream_recv(
    aster_stream_handle_t stream_handle,
    uint64_t timeout_ms,
    aster_stream_frame_t* out_frame,
    aster_stream_status_t* out_status,
    char** out_error
);

int32_t aster_grpc_stream_close_send(aster_stream_handle_t stream_handle, char** out_error);
int32_t aster_grpc_stream_cancel(aster_stream_handle_t stream_handle, const char* reason);
void aster_grpc_stream_close(aster_stream_handle_t stream_handle);

int32_t aster_p2_policy_create(
    const char* name,
    const aster_resilience_config_t* config,
    aster_policy_handle_t* out_policy_handle,
    char** out_error
);

int32_t aster_p2_policy_record_outcome(
    aster_policy_handle_t policy_handle,
    uint16_t grpc_code,
    uint8_t idempotent,
    uint64_t* out_retry_delay_ms,
    uint8_t* out_should_retry
);

int32_t aster_p2_policy_snapshot(
    aster_policy_handle_t policy_handle,
    aster_policy_telemetry_t* out_telemetry
);

void aster_p2_policy_destroy(aster_policy_handle_t policy_handle);

#ifdef __cplusplus
} /* extern "C" */
#endif

#endif /* ASTER_P2_BRIDGE_H */
