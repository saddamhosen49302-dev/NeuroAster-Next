package main

/*
#include <stdint.h>
#include <stdlib.h>

typedef uint64_t aster_stream_handle_t;
typedef uint64_t aster_policy_handle_t;

typedef enum aster_p3_status {
    ASTER_P3_OK = 0,
    ASTER_P3_ERR_INVALID_ARG = 1,
    ASTER_P3_ERR_NOT_FOUND = 2,
    ASTER_P3_ERR_BACKPRESSURE = 3,
    ASTER_P3_ERR_CIRCUIT_OPEN = 4,
    ASTER_P3_ERR_CODEC_REJECTED = 5,
    ASTER_P3_ERR_INTERNAL = 6
} aster_p3_status_t;

typedef struct aster_p3_frame {
    char* type_url;
    uint8_t* data;
    size_t data_len;
    uint32_t nesting_depth;
    uint8_t end_of_stream;
} aster_p3_frame_t;

typedef struct aster_p3_policy_cfg {
    uint32_t failure_threshold;
    uint32_t half_open_max_calls;
    uint64_t open_timeout_ms;
    uint32_t max_concurrent;
    uint64_t max_message_bytes;
    uint8_t require_idempotency_for_retry;
} aster_p3_policy_cfg_t;
*/
import "C"

import (
    "context"
    "errors"
    "sync"
    "sync/atomic"
    "time"
    "unsafe"
)

type circuitState int

const (
    circuitClosed circuitState = iota
    circuitOpen
    circuitHalfOpen
)

type codecDescriptor struct {
    TypeURL      string
    MaxBytes     uint64
    MaxNesting   uint32
    AllowUnknown bool
}

type codecValidator struct {
    mu          sync.RWMutex
    strict      bool
    descriptors map[string]codecDescriptor
}

func newCodecValidator(strict bool) *codecValidator {
    return &codecValidator{
        strict:      strict,
        descriptors: make(map[string]codecDescriptor),
    }
}

func (v *codecValidator) register(d codecDescriptor) {
    v.mu.Lock()
    defer v.mu.Unlock()
    v.descriptors[d.TypeURL] = d
}

func (v *codecValidator) validate(typeURL string, size uint64, depth uint32) error {
    if typeURL == "" {
        return errors.New("empty type_url")
    }
    v.mu.RLock()
    desc, ok := v.descriptors[typeURL]
    v.mu.RUnlock()

    if !ok {
        if v.strict {
            return errors.New("unknown type_url in strict mode")
        }
        return nil
    }
    if desc.MaxBytes > 0 && size > desc.MaxBytes {
        return errors.New("payload exceeds descriptor max_bytes")
    }
    if desc.MaxNesting > 0 && depth > desc.MaxNesting {
        return errors.New("nesting depth exceeds descriptor max_nesting")
    }
    return nil
}

type breakerPolicy struct {
    mu               sync.Mutex
    cfg              C.aster_p3_policy_cfg_t
    state            circuitState
    failures         uint32
    halfOpenInFlight uint32
    openedAt         time.Time
    bulkhead         chan struct{}
}

func newBreakerPolicy(cfg C.aster_p3_policy_cfg_t) *breakerPolicy {
    maxConc := int(cfg.max_concurrent)
    if maxConc <= 0 {
        maxConc = 64
    }
    thresh := cfg.failure_threshold
    if thresh == 0 {
        thresh = 5
    }
    cfg.failure_threshold = thresh
    return &breakerPolicy{
        cfg:      cfg,
        state:    circuitClosed,
        bulkhead: make(chan struct{}, maxConc),
    }
}

func (b *breakerPolicy) allow(now time.Time) (release func(success bool), errStatus C.aster_p3_status_t) {
    b.mu.Lock()
    switch b.state {
    case circuitOpen:
        timeout := time.Duration(b.cfg.open_timeout_ms) * time.Millisecond
        if timeout <= 0 {
            timeout = 10 * time.Second
        }
        if now.Sub(b.openedAt) < timeout {
            b.mu.Unlock()
            return nil, C.ASTER_P3_ERR_CIRCUIT_OPEN
        }
        b.state = circuitHalfOpen
        b.halfOpenInFlight = 0
        fallthrough
    case circuitHalfOpen:
        limit := uint32(b.cfg.half_open_max_calls)
        if limit == 0 {
            limit = 1
        }
        if b.halfOpenInFlight >= limit {
            b.mu.Unlock()
            return nil, C.ASTER_P3_ERR_CIRCUIT_OPEN
        }
        b.halfOpenInFlight++
    case circuitClosed:
    }
    b.mu.Unlock()

    select {
    case b.bulkhead <- struct{}{}:
    default:
        return nil, C.ASTER_P3_ERR_BACKPRESSURE
    }

    var once sync.Once
    return func(success bool) {
        once.Do(func() {
            <-b.bulkhead
            b.recordOutcome(success, time.Now())
        })
    }, C.ASTER_P3_OK
}

func (b *breakerPolicy) recordOutcome(success bool, now time.Time) {
    b.mu.Lock()
    defer b.mu.Unlock()

    if success {
        b.failures = 0
        b.halfOpenInFlight = 0
        b.state = circuitClosed
        return
    }

    b.failures++
    if b.state == circuitHalfOpen || b.failures >= uint32(b.cfg.failure_threshold) {
        b.state = circuitOpen
        b.openedAt = now
        b.halfOpenInFlight = 0
    }
}

type streamEntry struct {
    id         uint64
    service    string
    method     string
    ctx        context.Context
    cancel     context.CancelFunc
    sendClosed atomic.Bool
    closed     atomic.Bool
    sendQueue  chan []byte
    grpcRT     *grpcStreamRuntime
}

type bridgeRuntime struct {
    nextHandle atomic.Uint64
    mu         sync.RWMutex
    streams    map[uint64]*streamEntry
    policies   map[uint64]*breakerPolicy
    codec      *codecValidator
}

var runtimeState = &bridgeRuntime{
    streams:  make(map[uint64]*streamEntry),
    policies: make(map[uint64]*breakerPolicy),
    codec:    newCodecValidator(true),
}

func setCError(outError **C.char, msg string) {
    if outError == nil {
        return
    }
    *outError = C.CString(msg)
}

//export aster_p3_policy_create
func aster_p3_policy_create(
    cfg *C.aster_p3_policy_cfg_t,
    outHandle *C.aster_policy_handle_t,
    outError **C.char,
) C.int32_t {
    if cfg == nil || outHandle == nil {
        setCError(outError, "null policy cfg or outHandle")
        return C.ASTER_P3_ERR_INVALID_ARG
    }
    h := runtimeState.nextHandle.Add(1)
    p := newBreakerPolicy(*cfg)

    runtimeState.mu.Lock()
    runtimeState.policies[h] = p
    runtimeState.mu.Unlock()

    *outHandle = C.aster_policy_handle_t(h)
    return C.ASTER_P3_OK
}

//export aster_p3_stream_open
func aster_p3_stream_open(
    policyHandle C.aster_policy_handle_t,
    service *C.char,
    method *C.char,
    outStream *C.aster_stream_handle_t,
    outError **C.char,
) C.int32_t {
    if service == nil || method == nil || outStream == nil {
        setCError(outError, "null stream arguments")
        return C.ASTER_P3_ERR_INVALID_ARG
    }

    runtimeState.mu.RLock()
    pol := runtimeState.policies[uint64(policyHandle)]
    runtimeState.mu.RUnlock()

    var release func(bool)
    if pol != nil {
        var status C.aster_p3_status_t
        release, status = pol.allow(time.Now())
        if status != C.ASTER_P3_OK {
            setCError(outError, "policy rejected stream open")
            return C.int32_t(status)
        }
        defer func() {
            if release != nil {
                release(false)
            }
        }()
    }

    ctx, cancel := context.WithCancel(context.Background())
    id := runtimeState.nextHandle.Add(1)
    entry := &streamEntry{
        id:        id,
        service:   C.GoString(service),
        method:    C.GoString(method),
        ctx:       ctx,
        cancel:    cancel,
        sendQueue: make(chan []byte, 32),
    }

    runtimeState.mu.Lock()
    runtimeState.streams[id] = entry
    runtimeState.mu.Unlock()

    if release != nil {
        release(true)
        release = nil
    }

    *outStream = C.aster_stream_handle_t(id)
    return C.ASTER_P3_OK
}

//export aster_p3_stream_send
func aster_p3_stream_send(
    streamHandle C.aster_stream_handle_t,
    frame *C.aster_p3_frame_t,
    outError **C.char,
) C.int32_t {
    if frame == nil {
        setCError(outError, "null frame")
        return C.ASTER_P3_ERR_INVALID_ARG
    }

    typeURL := C.GoString(frame.type_url)
    n := int(frame.data_len)
    var payload []byte
    if n > 0 {
        if frame.data == nil {
            setCError(outError, "null frame data")
            return C.ASTER_P3_ERR_INVALID_ARG
        }
        src := unsafe.Slice((*byte)(unsafe.Pointer(frame.data)), n)
        payload = make([]byte, n)
        copy(payload, src)
    }

    runtimeState.mu.RLock()
    entry := runtimeState.streams[uint64(streamHandle)]
    runtimeState.mu.RUnlock()
    if entry == nil {
        setCError(outError, "stream not found")
        return C.ASTER_P3_ERR_NOT_FOUND
    }

    entry.mu.Lock()
    if entry.sendClosed {
        entry.mu.Unlock()
        setCError(outError, "stream half-closed")
        return C.ASTER_P3_ERR_INTERNAL
    }
    eos := frame.end_of_stream != 0
    if eos {
        entry.sendClosed = true
    }
    grpcRT := entry.grpcRT
    sendQueue := entry.sendQueue
    ctx := entry.ctx
    entry.mu.Unlock()

    if err := runtimeState.codec.validate(typeURL, n, int(frame.nesting_depth)); err != nil {
        setCError(outError, err.Error())
        return C.ASTER_P3_ERR_CODEC_REJECTED
    }

    if grpcRT != nil {
        item := outboundItem{
            frame: WireFrame{
                TypeURL: typeURL,
                Data:    payload,
            },
            endOfStream: eos,
        }
        select {
        case <-ctx.Done():
            setCError(outError, "stream closed")
            return C.ASTER_P3_ERR_INTERNAL
        case grpcRT.sendCh <- item:
            return C.ASTER_P3_OK
        default:
            setCError(outError, "grpc send queue full")
            return C.ASTER_P3_ERR_BACKPRESSURE
        }
    }

    if sendQueue != nil {
        select {
        case <-ctx.Done():
            setCError(outError, "stream closed")
            return C.ASTER_P3_ERR_INTERNAL
        case sendQueue <- payload:
            return C.ASTER_P3_OK
        default:
            setCError(outError, "send queue full")
            return C.ASTER_P3_ERR_BACKPRESSURE
        }
    }

    return C.ASTER_P3_OK
}
//export aster_p3_stream_close
func aster_p3_stream_close(streamHandle C.aster_stream_handle_t) C.int32_t {
    runtimeState.mu.Lock()
    entry, ok := runtimeState.streams[uint64(streamHandle)]
    if ok {
        delete(runtimeState.streams, uint64(streamHandle))
    }
    runtimeState.mu.Unlock()

    if !ok {
        return C.ASTER_P3_ERR_NOT_FOUND
    }
    if entry.closed.CompareAndSwap(false, true) {
        entry.sendClosed.Store(true)
        entry.cancel()
        if entry.grpcRT != nil { entry.grpcRT.close() }
        close(entry.sendQueue)
    }
    return C.ASTER_P3_OK
}

//export aster_p3_string_free
func aster_p3_string_free(ptr *C.char) {
    if ptr != nil {
        C.free(unsafe.Pointer(ptr))
    }
}

func main() {}
