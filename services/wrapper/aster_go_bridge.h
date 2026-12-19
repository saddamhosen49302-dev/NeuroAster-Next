#ifndef ASTER_GO_BRIDGE_H
#define ASTER_GO_BRIDGE_H

#include <stdint.h>
#include <stddef.h>

#ifdef __cplusplus
extern "C" {
#endif

/* ---------- Common FFI Types ---------- */

typedef struct {
    const char *ptr;
    size_t len;
} aster_str_t;

typedef struct {
    uint64_t handle_id;
} aster_handle_t;

/* Memory free helper for Go-allocated strings returned to Aster/Rust */
void aster_go_free_str(aster_str_t s);

/* ---------- 1. Zap Structured Logging (aster.obs.log) ---------- */

typedef enum {
    ASTER_LOG_DEBUG = 0,
    ASTER_LOG_INFO  = 1,
    ASTER_LOG_WARN  = 2,
    ASTER_LOG_ERROR = 3
} aster_log_level_t;

typedef struct {
    aster_str_t key;
    aster_str_t value;
    aster_str_t kind; /* "str", "u16", "f64" */
} aster_log_field_t;

void aster_zap_log_json(
    aster_log_level_t level,
    aster_str_t message,
    const aster_log_field_t *base_fields,
    size_t base_fields_len,
    const aster_log_field_t *fields,
    size_t fields_len
);

/* ---------- 2. Prometheus Metrics (aster.obs.metrics) ---------- */

uint64_t aster_prom_registry_new(void);
double aster_clock_monotonic_ms(void);

void aster_prom_counter_inc(
    uint64_t registry_handle,
    aster_str_t name,
    const aster_str_t *label_values,
    size_t label_values_len
);

void aster_prom_histogram_observe(
    uint64_t registry_handle,
    aster_str_t name,
    double value_ms,
    const aster_str_t *label_values,
    size_t label_values_len
);

/* Caller must release returned buffer with aster_go_free_str() */
aster_str_t aster_prom_gather_text(uint64_t registry_handle);

/* ---------- 3. OpenTelemetry Tracing (aster.obs.trace) ---------- */

typedef struct {
    aster_str_t trace_id;    /* 32-char hex */
    aster_str_t span_id;     /* 16-char hex */
    aster_str_t trace_flags; /* 2-char hex  */
    uint8_t sampled;         /* 0 or 1      */
} aster_span_context_t;

uint64_t aster_otel_span_start(
    aster_str_t name,
    aster_span_context_t parent,
    double now_ms
);

void aster_otel_span_end(
    uint64_t span_handle,
    uint16_t status_code
);

#ifdef __cplusplus
}
#endif

#endif /* ASTER_GO_BRIDGE_H */
