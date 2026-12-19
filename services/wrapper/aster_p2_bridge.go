package main

/*
#cgo CFLAGS: -I.
#include <stdlib.h>
#include <string.h>
#include "aster_p2_bridge.h"
*/
import "C"

import (
    "context"
    "errors"
    "math"
    "math/rand"
    "sync"
    "sync/atomic"
    "time"
    "unsafe"
)

type streamEntry struct {
    id         uint64
    channelID  uint64
    service    string
    method     string
    kind       uint32
    closedSend atomic.Bool
    cancelled  atomic.Bool
    closed     atomic.Bool
    cancelFn   context.CancelFunc
    recvCh     chan streamFrameData
    sendCap    uint64
    sendUsed   atomic.Uint64
    lastErr    string
}

type streamFrameData struct {
    seq        uint64
    typeURL    string
    payload    []byte
    endOfStory bool
}

type policyEntry struct {
    id         uint64
    name       string
    config     C.aster_resilience_config_t
    state      C.aster_circuit_state_t
    failures   uint32
    halfOpenOK uint32
    attempts   uint32
    inflight   uint32
    lastCode   uint16
    openedAt   time.Time
    rng        *rand.Rand
}

var (
    p2Mu         sync.RWMutex
    nextHandleID atomic.Uint64
    streams      = make(map[uint64]*streamEntry)
    policies     = make(map[uint64]*policyEntry)
)

func allocHandle() uint64 {
    return nextHandleID.Add(1)
}

func setCError(out **C.char, msg string) {
    if out == nil {
        return
    }
    if msg == "" {
        *out = nil
        return
    }
    *out = C.CString(msg)
}

//export aster_p2_abi_version
func aster_p2_abi_version() C.uint32_t {
    return C.ASTER_P2_ABI_VERSION
}

//export aster_p2_string_free
func aster_p2_string_free(ptr *C.char) {
    if ptr != nil {
        C.free(unsafe.Pointer(ptr))
    }
}

//export aster_p2_bytes_free
func aster_p2_bytes_free(ptr *C.uint8_t, _ C.size_t) {
    if ptr != nil {
        C.free(unsafe.Pointer(ptr))
    }
}

//export aster_grpc_stream_open
func aster_grpc_stream_open(
    channelHandle C.uint64_t,
    service *C.char,
    method *C.char,
    kind C.aster_stream_kind_t,
    opts *C.aster_stream_options_t,
    outStreamHandle *C.aster_stream_handle_t,
    outError **C.char,
) C.int32_t {
    if outStreamHandle == nil || service == nil || method == nil {
        setCError(outError, "invalid null argument in aster_grpc_stream_open")
        return C.ASTER_P2_ERR_INVALID_ARG
    }
    var timeout time.Duration
    var bufSize uint64 = 1 << 20
    var queueDepth = 64
    if opts != nil {
        if opts.timeout_ms > 0 {
            timeout = time.Duration(opts.timeout_ms) * time.Millisecond
        }
        if opts.send_buffer_bytes > 0 {
            bufSize = uint64(opts.send_buffer_bytes)
        }
        if opts.max_inflight_frames > 0 && opts.max_inflight_frames <= 4096 {
            queueDepth = int(opts.max_inflight_frames)
        }
    }
    ctx := context.Background()
    var cancel context.CancelFunc = func() {}
    if timeout > 0 {
        ctx, cancel = context.WithTimeout(ctx, timeout)
    } else {
        ctx, cancel = context.WithCancel(ctx)
    }
    _ = ctx
    id := allocHandle()
    entry := &streamEntry{
        id:        id,
        channelID: uint64(channelHandle),
        service:   C.GoString(service),
        method:    C.GoString(method),
        kind:      uint32(kind),
        cancelFn:  cancel,
        recvCh:    make(chan streamFrameData, queueDepth),
        sendCap:   bufSize,
    }
    p2Mu.Lock()
    streams[id] = entry
    p2Mu.Unlock()
    *outStreamHandle = C.aster_stream_handle_t(id)
    setCError(outError, "")
    return C.ASTER_P2_OK
}

//export aster_grpc_stream_send
func aster_grpc_stream_send(
    streamHandle C.aster_stream_handle_t,
    frame *C.aster_stream_frame_t,
    outError **C.char,
) C.int32_t {
    if frame == nil {
        setCError(outError, "nil frame in aster_grpc_stream_send")
        return C.ASTER_P2_ERR_INVALID_ARG
    }
    p2Mu.RLock()
    st, ok := streams[uint64(streamHandle)]
    p2Mu.RUnlock()
    if !ok {
        setCError(outError, "unknown stream handle")
        return C.ASTER_P2_ERR_INVALID_HANDLE
    }
    if st.closed.Load() || st.cancelled.Load() {
        setCError(outError, "stream is closed or cancelled")
        return C.ASTER_P2_ERR_CANCELLED
    }
    if st.closedSend.Load() {
        setCError(outError, "stream send side already half-closed")
        return C.ASTER_P2_ERR_EOF
    }
    payloadLen := uint64(frame.payload.len)
    if st.sendUsed.Load()+payloadLen > st.sendCap {
        setCError(outError, "send buffer backpressure limit exceeded")
        return C.ASTER_P2_ERR_BACKPRESSURE
    }
    var copyBytes []byte
    if frame.payload.data != nil && frame.payload.len > 0 {
        copyBytes = C.GoBytes(unsafe.Pointer(frame.payload.data), C.int(frame.payload.len))
    }
    var typeURL string
    if frame.type_url != nil {
        typeURL = C.GoString(frame.type_url)
    }
    st.sendUsed.Add(payloadLen)
    data := streamFrameData{
        seq:        uint64(frame.sequence),
        typeURL:    typeURL,
        payload:    copyBytes,
        endOfStory: frame.end_of_stream != 0,
    }
    select {
    case st.recvCh <- data:
        if frame.end_of_stream != 0 {
            st.closedSend.Store(true)
        }
        setCError(outError, "")
        return C.ASTER_P2_OK
    default:
        st.sendUsed.Add(^uint64(payloadLen - 1))
        setCError(outError, "stream queue full")
        return C.ASTER_P2_ERR_BACKPRESSURE
    }
}

//export aster_grpc_stream_recv
func aster_grpc_stream_recv(
    streamHandle C.aster_stream_handle_t,
    timeoutMs C.uint64_t,
    outFrame *C.aster_stream_frame_t,
    outStatus *C.aster_stream_status_t,
    outError **C.char,
) C.int32_t {
    p2Mu.RLock()
    st, ok := streams[uint64(streamHandle)]
    p2Mu.RUnlock()
    if !ok {
        setCError(outError, "unknown stream handle")
        return C.ASTER_P2_ERR_INVALID_HANDLE
    }
    if st.cancelled.Load() {
        if outStatus != nil {
            outStatus.grpc_code = 1
            outStatus.cancelled = 1
            outStatus.message = C.CString(st.lastErr)
        }
        return C.ASTER_P2_ERR_CANCELLED
    }
    var timer *time.Timer
    var timeoutCh <-chan time.Time
    if timeoutMs > 0 {
        timer = time.NewTimer(time.Duration(timeoutMs) * time.Millisecond)
        timeoutCh = timer.C
        defer timer.Stop()
    }
    select {
    case item, open := <-st.recvCh:
        if !open {
            if outStatus != nil {
                outStatus.grpc_code = 0
            }
            return C.ASTER_P2_ERR_EOF
        }
        st.sendUsed.Store(0)
        if outFrame != nil {
            outFrame.sequence = C.uint64_t(item.seq)
            if item.typeURL != "" {
                outFrame.type_url = C.CString(item.typeURL)
            }
            if len(item.payload) > 0 {
                buf := (*C.uint8_t)(C.malloc(C.size_t(len(item.payload))))
                C.memcpy(unsafe.Pointer(buf), unsafe.Pointer(&item.payload[0]), C.size_t(len(item.payload)))
                outFrame.payload.data = buf
                outFrame.payload.len = C.size_t(len(item.payload))
            }
            if item.endOfStory {
                outFrame.end_of_stream = 1
            }
        }
        setCError(outError, "")
        return C.ASTER_P2_OK
    case <-timeoutCh:
        if outStatus != nil {
            outStatus.grpc_code = 4
            outStatus.deadline_exceeded = 1
            outStatus.message = C.CString("stream recv timed out")
        }
        return C.ASTER_P2_ERR_DEADLINE_EXCEEDED
    }
}

//export aster_grpc_stream_close_send
func aster_grpc_stream_close_send(streamHandle C.aster_stream_handle_t, outError **C.char) C.int32_t {
    p2Mu.RLock()
    st, ok := streams[uint64(streamHandle)]
    p2Mu.RUnlock()
    if !ok {
        setCError(outError, "unknown stream handle")
        return C.ASTER_P2_ERR_INVALID_HANDLE
    }
    st.closedSend.Store(true)
    setCError(outError, "")
    return C.ASTER_P2_OK
}

//export aster_grpc_stream_cancel
func aster_grpc_stream_cancel(streamHandle C.aster_stream_handle_t, reason *C.char) C.int32_t {
    p2Mu.RLock()
    st, ok := streams[uint64(streamHandle)]
    p2Mu.RUnlock()
    if !ok {
        return C.ASTER_P2_ERR_INVALID_HANDLE
    }
    if reason != nil {
        st.lastErr = C.GoString(reason)
    } else {
        st.lastErr = "cancelled"
    }
    st.cancelled.Store(true)
    st.cancelFn()
    return C.ASTER_P2_OK
}

//export aster_grpc_stream_close
func aster_grpc_stream_close(streamHandle C.aster_stream_handle_t) {
    p2Mu.Lock()
    st, ok := streams[uint64(streamHandle)]
    if ok {
        delete(streams, uint64(streamHandle))
    }
    p2Mu.Unlock()
    if !ok {
        return
    }
    if st.closed.CompareAndSwap(false, true) {
        st.cancelFn()
        close(st.recvCh)
    }
}

//export aster_p2_policy_create
func aster_p2_policy_create(
    name *C.char,
    config *C.aster_resilience_config_t,
    outPolicyHandle *C.aster_policy_handle_t,
    outError **C.char,
) C.int32_t {
    if config == nil || outPolicyHandle == nil {
        setCError(outError, "invalid null argument in aster_p2_policy_create")
        return C.ASTER_P2_ERR_INVALID_ARG
    }
    var policyName string
    if name != nil {
        policyName = C.GoString(name)
    }
    id := allocHandle()
    entry := &policyEntry{
        id:     id,
        name:   policyName,
        config: *config,
        state:  C.ASTER_CIRCUIT_CLOSED,
        rng:    rand.New(rand.NewSource(time.Now().UnixNano() ^ int64(id))),
    }
    p2Mu.Lock()
    policies[id] = entry
    p2Mu.Unlock()
    *outPolicyHandle = C.aster_policy_handle_t(id)
    setCError(outError, "")
    return C.ASTER_P2_OK
}

func isRetryableGRPC(code uint16) bool {
    switch code {
    case 1, 4, 8, 10, 14:
        return true
    default:
        return false
    }
}

func computeBackoffMs(cfg C.aster_resilience_config_t, attempt uint32, rng *rand.Rand) uint64 {
    base := uint64(cfg.base_delay_ms)
    if base == 0 {
        base = 25
    }
    maxDelay := uint64(cfg.max_delay_ms)
    if maxDelay < base {
        maxDelay = base
    }
    var delay uint64
    switch cfg.backoff_kind {
    case C.ASTER_BACKOFF_CONSTANT:
        delay = base
    case C.ASTER_BACKOFF_LINEAR:
        delay = base * uint64(attempt+1)
    default:
        factor := math.Pow(2, float64(attempt))
        delay = uint64(float64(base) * factor)
    }
    if delay > maxDelay {
        delay = maxDelay
    }
    if cfg.backoff_kind == C.ASTER_BACKOFF_EXPONENTIAL_JITTER && delay > 0 {
        jitter := rng.Float64()*0.5 + 0.5
        delay = uint64(float64(delay) * jitter)
    }
    return delay
}

//export aster_p2_policy_record_outcome
func aster_p2_policy_record_outcome(
    policyHandle C.aster_policy_handle_t,
    grpcCode C.uint16_t,
    idempotent C.uint8_t,
    outRetryDelayMs *C.uint64_t,
    outShouldRetry *C.uint8_t,
) C.int32_t {
    p2Mu.Lock()
    pol, ok := policies[uint64(policyHandle)]
    if !ok {
        p2Mu.Unlock()
        return C.ASTER_P2_ERR_INVALID_HANDLE
    }
    code := uint16(grpcCode)
    pol.lastCode = code
    pol.attempts++
    var shouldRetry bool
    var delayMs uint64
    if code == 0 {
        pol.failures = 0
        if pol.state == C.ASTER_CIRCUIT_HALF_OPEN {
            pol.halfOpenOK++
            thresh := uint32(pol.config.cb_success_threshold_half_open)
            if thresh == 0 {
                thresh = 1
            }
            if pol.halfOpenOK >= thresh {
                pol.state = C.ASTER_CIRCUIT_CLOSED
                pol.halfOpenOK = 0
            }
        }
    } else {
        pol.failures++
        pol.halfOpenOK = 0
        thresh := uint32(pol.config.cb_failure_threshold)
        if thresh == 0 {
            thresh = 5
        }
        if pol.state == C.ASTER_CIRCUIT_HALF_OPEN || pol.failures >= thresh {
            pol.state = C.ASTER_CIRCUIT_OPEN
            pol.openedAt = time.Now()
        }
        allowedByIdempotency := pol.config.respect_idempotency_key == 0 || idempotent != 0
        maxAttempts := uint32(pol.config.max_attempts)
        if allowedByIdempotency && isRetryableGRPC(code) && pol.attempts < maxAttempts && pol.state != C.ASTER_CIRCUIT_OPEN {
            shouldRetry = true
            delayMs = computeBackoffMs(pol.config, pol.attempts-1, pol.rng)
        }
    }
    p2Mu.Unlock()
    if outRetryDelayMs != nil {
        *outRetryDelayMs = C.uint64_t(delayMs)
    }
    if outShouldRetry != nil {
        if shouldRetry {
            *outShouldRetry = 1
        } else {
            *outShouldRetry = 0
        }
    }
    return C.ASTER_P2_OK
}

//export aster_p2_policy_snapshot
func aster_p2_policy_snapshot(
    policyHandle C.aster_policy_handle_t,
    outTelemetry *C.aster_policy_telemetry_t,
) C.int32_t {
    if outTelemetry == nil {
        return C.ASTER_P2_ERR_INVALID_ARG
    }
    p2Mu.RLock()
    pol, ok := policies[uint64(policyHandle)]
    if !ok {
        p2Mu.RUnlock()
        return C.ASTER_P2_ERR_INVALID_HANDLE
    }
    snap := C.aster_policy_telemetry_t{
        circuit_state:  pol.state,
        attempts_used:  C.uint32_t(pol.attempts),
        inflight_calls: C.uint32_t(pol.inflight),
        last_grpc_code: C.uint16_t(pol.lastCode),
    }
    _ = errors.New("")
    p2Mu.RUnlock()
    *outTelemetry = snap
    return C.ASTER_P2_OK
}

//export aster_p2_policy_destroy
func aster_p2_policy_destroy(policyHandle C.aster_policy_handle_t) {
    p2Mu.Lock()
    delete(policies, uint64(policyHandle))
    p2Mu.Unlock()
}
