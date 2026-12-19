package main

/*
#include "aster_go_bridge.h"
#include <stdlib.h>
*/
import "C"

import (
    "encoding/json"
    "fmt"
    "os"
    "strconv"
    "strings"
    "sync"
    "sync/atomic"
    "time"
    "unsafe"
)

var (
    startTime   = time.Now()
    nextHandle  atomic.Uint64
    regMu       sync.RWMutex
    registries  = make(map[uint64]*promRegistry)
    spanMu      sync.RWMutex
    activeSpans = make(map[uint64]*spanRecord)
)

type promRegistry struct {
    mu         sync.Mutex
    counters   map[string]uint64
    histograms map[string][]float64
}

type spanRecord struct {
    name     string
    parent   string
    startMs  float64
    sampled  bool
}

func goString(s C.aster_str_t) string {
    if s.ptr == nil || s.len == 0 {
        return ""
    }
    return C.GoStringN(s.ptr, C.int(s.len))
}

func cString(s string) C.aster_str_t {
    if len(s) == 0 {
        return C.aster_str_t{ptr: nil, len: 0}
    }
    cs := C.CString(s)
    return C.aster_str_t{
        ptr: cs,
        len: C.size_t(len(s)),
    }
}

//export aster_go_free_str
func aster_go_free_str(s C.aster_str_t) {
    if s.ptr != nil {
        C.free(unsafe.Pointer(s.ptr))
    }
}

/* ---------- 1. Zap Structured Logging (aster.obs.log) ---------- */

func levelString(level C.aster_log_level_t) string {
    switch level {
    case C.ASTER_LOG_DEBUG:
        return "debug"
    case C.ASTER_LOG_INFO:
        return "info"
    case C.ASTER_LOG_WARN:
        return "warn"
    case C.ASTER_LOG_ERROR:
        return "error"
    default:
        return "info"
    }
}

func appendFields(dst map[string]any, ptr *C.aster_log_field_t, n C.size_t) {
    if ptr == nil || n == 0 {
        return
    }
    slice := unsafe.Slice(ptr, int(n))
    for _, f := range slice {
        key := goString(f.key)
        val := goString(f.value)
        kind := goString(f.kind)

        switch kind {
        case "u16":
            if v, err := strconv.ParseUint(val, 10, 16); err == nil {
                dst[key] = v
                continue
            }
        case "f64":
            if v, err := strconv.ParseFloat(val, 64); err == nil {
                dst[key] = v
                continue
            }
        }
        dst[key] = val
    }
}

//export aster_zap_log_json
func aster_zap_log_json(
    level C.aster_log_level_t,
    message C.aster_str_t,
    baseFields *C.aster_log_field_t,
    baseFieldsLen C.size_t,
    fields *C.aster_log_field_t,
    fieldsLen C.size_t,
) {
    entry := map[string]any{
        "ts":    time.Now().UTC().Format(time.RFC3339Nano),
        "level": levelString(level),
        "msg":   goString(message),
    }
    appendFields(entry, baseFields, baseFieldsLen)
    appendFields(entry, fields, fieldsLen)

    if b, err := json.Marshal(entry); err == nil {
        fmt.Fprintln(os.Stdout, string(b))
    }
}

/* ---------- 2. Prometheus Metrics (aster.obs.metrics) ---------- */

//export aster_prom_registry_new
func aster_prom_registry_new() C.uint64_t {
    id := nextHandle.Add(1)
    regMu.Lock()
    registries[id] = &promRegistry{
        counters:   make(map[string]uint64),
        histograms: make(map[string][]float64),
    }
    regMu.Unlock()
    return C.uint64_t(id)
}

//export aster_clock_monotonic_ms
func aster_clock_monotonic_ms() C.double {
    return C.double(float64(time.Since(startTime).Microseconds()) / 1000.0)
}

func metricKey(name string, labelValues *C.aster_str_t, n C.size_t) string {
    if labelValues == nil || n == 0 {
        return name
    }
    slice := unsafe.Slice(labelValues, int(n))
    parts := make([]string, 0, len(slice))
    for _, lv := range slice {
        parts = append(parts, goString(lv))
    }
    return fmt.Sprintf("%s{%s}", name, strings.Join(parts, ","))
}

//export aster_prom_counter_inc
func aster_prom_counter_inc(
    registryHandle C.uint64_t,
    name C.aster_str_t,
    labelValues *C.aster_str_t,
    labelValuesLen C.size_t,
) {
    regMu.RLock()
    reg, ok := registries[uint64(registryHandle)]
    regMu.RUnlock()
    if !ok {
        return
    }
    key := metricKey(goString(name), labelValues, labelValuesLen)
    reg.mu.Lock()
    reg.counters[key]++
    reg.mu.Unlock()
}

//export aster_prom_histogram_observe
func aster_prom_histogram_observe(
    registryHandle C.uint64_t,
    name C.aster_str_t,
    valueMs C.double,
    labelValues *C.aster_str_t,
    labelValuesLen C.size_t,
) {
    regMu.RLock()
    reg, ok := registries[uint64(registryHandle)]
    regMu.RUnlock()
    if !ok {
        return
    }
    key := metricKey(goString(name), labelValues, labelValuesLen)
    reg.mu.Lock()
    reg.histograms[key] = append(reg.histograms[key], float64(valueMs))
    reg.mu.Unlock()
}

//export aster_prom_gather_text
func aster_prom_gather_text(registryHandle C.uint64_t) C.aster_str_t {
    regMu.RLock()
    reg, ok := registries[uint64(registryHandle)]
    regMu.RUnlock()
    if !ok {
        return cString("")
    }

    var b strings.Builder
    reg.mu.Lock()
    for k, v := range reg.counters {
        fmt.Fprintf(&b, "%s %d\n", k, v)
    }
    for k, vals := range reg.histograms {
        var sum float64
        for _, v := range vals {
            sum += v
        }
        fmt.Fprintf(&b, "%s_count %d\n", k, len(vals))
        fmt.Fprintf(&b, "%s_sum %.3f\n", k, sum)
    }
    reg.mu.Unlock()

    return cString(b.String())
}

/* ---------- 3. OpenTelemetry Tracing (aster.obs.trace) ---------- */

//export aster_otel_span_start
func aster_otel_span_start(
    name C.aster_str_t,
    parent C.aster_span_context_t,
    nowMs C.double,
) C.uint64_t {
    id := nextHandle.Add(1)
    spanMu.Lock()
    activeSpans[id] = &spanRecord{
        name:    goString(name),
        parent:  goString(parent.trace_id),
        startMs: float64(nowMs),
        sampled: parent.sampled != 0,
    }
    spanMu.Unlock()
    return C.uint64_t(id)
}

//export aster_otel_span_end
func aster_otel_span_end(
    spanHandle C.uint64_t,
    statusCode C.uint16_t,
) {
    spanMu.Lock()
    rec, ok := activeSpans[uint64(spanHandle)]
    if ok {
        delete(activeSpans, uint64(spanHandle))
    }
    spanMu.Unlock()

    if ok && rec.sampled {
        dur := float64(aster_clock_monotonic_ms()) - rec.startMs
        if dur < 0 {
            dur = 0
        }
        entry := map[string]any{
            "ts":          time.Now().UTC().Format(time.RFC3339Nano),
            "kind":        "otel_span",
            "name":        rec.name,
            "trace_id":    rec.parent,
            "status_code": uint16(statusCode),
            "duration_ms": dur,
        }
        if b, err := json.Marshal(entry); err == nil {
            fmt.Fprintln(os.Stdout, string(b))
        }
    }
}

func main() {}
