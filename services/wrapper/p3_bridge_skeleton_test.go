package main

/*
#include <stdint.h>
#include <stdlib.h>
*/
import "C"

import (
    "sync"
    "testing"
    "time"
    "unsafe"
)

func TestCodecValidatorStrictAndDescriptors(t *testing.T) {
    v := newCodecValidator(true)
    if err := v.validate("", 16, 0); err == nil {
        t.Fatal("expected error for empty type_url")
    }
    if err := v.validate("type.googleapis.com/aster.Unknown", 16, 0); err == nil {
        t.Fatal("expected error for unknown type_url in strict mode")
    }

    v.register(codecDescriptor{
        TypeURL:    "type.googleapis.com/aster.Frame",
        MaxBytes:   1024,
        MaxNesting: 4,
    })
    if err := v.validate("type.googleapis.com/aster.Frame", 512, 2); err != nil {
        t.Fatalf("expected valid frame, got %v", err)
    }
    if err := v.validate("type.googleapis.com/aster.Frame", 2048, 2); err == nil {
        t.Fatal("expected error when payload exceeds max_bytes")
    }
    if err := v.validate("type.googleapis.com/aster.Frame", 64, 5); err == nil {
        t.Fatal("expected error when nesting exceeds max_nesting")
    }
}

func TestBreakerPolicyTransitionsAndBulkhead(t *testing.T) {
    cfg := C.aster_p3_policy_cfg_t{
        failure_threshold:             2,
        half_open_max_calls:           1,
        open_timeout_ms:               50,
        max_concurrent:                1,
        max_message_bytes:             4096,
        require_idempotency_for_retry: 1,
    }
    b := newBreakerPolicy(cfg)
    t0 := time.Unix(1_700_000_000, 0)

    rel1, status := b.allow(t0)
    if status != C.ASTER_P3_OK {
        t.Fatalf("expected OK, got %v", status)
    }
    if _, status := b.allow(t0); status != C.ASTER_P3_ERR_BACKPRESSURE {
        t.Fatalf("expected BACKPRESSURE, got %v", status)
    }
    rel1(false)

    rel2, status := b.allow(t0.Add(10 * time.Millisecond))
    if status != C.ASTER_P3_OK {
        t.Fatalf("expected OK on second call, got %v", status)
    }
    rel2(false)

    if _, status := b.allow(t0.Add(20 * time.Millisecond)); status != C.ASTER_P3_ERR_CIRCUIT_OPEN {
        t.Fatalf("expected CIRCUIT_OPEN, got %v", status)
    }

    rel3, status := b.allow(t0.Add(80 * time.Millisecond))
    if status != C.ASTER_P3_OK {
        t.Fatalf("expected OK for half-open probe, got %v", status)
    }
    rel3(true)

    rel4, status := b.allow(t0.Add(100 * time.Millisecond))
    if status != C.ASTER_P3_OK {
        t.Fatalf("expected OK after recovery, got %v", status)
    }
    rel4(true)
}

func TestStreamHandleLifecycleAndSendValidation(t *testing.T) {
    const testType = "type.googleapis.com/aster.p3.TestMsg"
    runtimeState.codec.register(codecDescriptor{
        TypeURL:    testType,
        MaxBytes:   256,
        MaxNesting: 3,
    })

    cfg := C.aster_p3_policy_cfg_t{
        failure_threshold:   3,
        half_open_max_calls: 1,
        open_timeout_ms:     1000,
        max_concurrent:      8,
    }
    var polHandle C.aster_policy_handle_t
    var errPtr *C.char
    if rc := aster_p3_policy_create(&cfg, &polHandle, &errPtr); rc != C.ASTER_P3_OK {
        defer aster_p3_string_free(errPtr)
        t.Fatalf("policy create failed: rc=%d", rc)
    }

    svc := C.CString("aster.p3.Service")
    defer C.free(unsafe.Pointer(svc))
    method := C.CString("Stream")
    defer C.free(unsafe.Pointer(method))

    var streamHandle C.aster_stream_handle_t
    if rc := aster_p3_stream_open(polHandle, svc, method, &streamHandle, &errPtr); rc != C.ASTER_P3_OK {
        defer aster_p3_string_free(errPtr)
        t.Fatalf("stream open failed: rc=%d", rc)
    }

    typeURL := C.CString(testType)
    defer C.free(unsafe.Pointer(typeURL))
    payload := []byte("hello-p3")
    frame := C.aster_p3_frame_t{
        type_url:      typeURL,
        data:          (*C.uint8_t)(unsafe.Pointer(&payload[0])),
        data_len:      C.size_t(len(payload)),
        nesting_depth: 1,
        end_of_stream: 1,
    }

    if rc := aster_p3_stream_send(streamHandle, &frame, &errPtr); rc != C.ASTER_P3_OK {
        defer aster_p3_string_free(errPtr)
        t.Fatalf("stream send failed: rc=%d", rc)
    }

    if rc := aster_p3_stream_send(streamHandle, &frame, &errPtr); rc == C.ASTER_P3_OK {
        t.Fatal("expected error sending after end_of_stream")
    }
    if errPtr != nil {
        aster_p3_string_free(errPtr)
        errPtr = nil
    }

    if rc := aster_p3_stream_close(streamHandle); rc != C.ASTER_P3_OK {
        t.Fatalf("first close failed: rc=%d", rc)
    }
    if rc := aster_p3_stream_close(streamHandle); rc != C.ASTER_P3_ERR_NOT_FOUND {
        t.Fatalf("expected NOT_FOUND on double close, got %d", rc)
    }
}

func TestBridgeConcurrentRace(t *testing.T) {
    const testType = "type.googleapis.com/aster.p3.RaceMsg"
    runtimeState.codec.register(codecDescriptor{
        TypeURL:    testType,
        MaxBytes:   1024,
        MaxNesting: 8,
    })

    cfg := C.aster_p3_policy_cfg_t{
        failure_threshold:   5,
        half_open_max_calls: 2,
        open_timeout_ms:     200,
        max_concurrent:      32,
    }
    var polHandle C.aster_policy_handle_t
    var polErr *C.char
    if rc := aster_p3_policy_create(&cfg, &polHandle, &polErr); rc != C.ASTER_P3_OK {
        defer aster_p3_string_free(polErr)
        t.Fatalf("policy create failed: rc=%d", rc)
    }

    svc := C.CString("aster.p3.Race")
    defer C.free(unsafe.Pointer(svc))
    method := C.CString("Invoke")
    defer C.free(unsafe.Pointer(method))
    typeURL := C.CString(testType)
    defer C.free(unsafe.Pointer(typeURL))
    payload := []byte("race-frame")

    const workers = 16
    var wg sync.WaitGroup
    wg.Add(workers)
    for i := 0; i < workers; i++ {
        go func() {
            defer wg.Done()
            var sh C.aster_stream_handle_t
            var errPtr *C.char
            if rc := aster_p3_stream_open(polHandle, svc, method, &sh, &errPtr); rc != C.ASTER_P3_OK {
                if errPtr != nil {
                    aster_p3_string_free(errPtr)
                }
                return
            }
            frame := C.aster_p3_frame_t{
                type_url:      typeURL,
                data:          (*C.uint8_t)(unsafe.Pointer(&payload[0])),
                data_len:      C.size_t(len(payload)),
                nesting_depth: 1,
                end_of_stream: 0,
            }
            var sendErr *C.char
            if rc := aster_p3_stream_send(sh, &frame, &sendErr); rc != C.ASTER_P3_OK && sendErr != nil {
                aster_p3_string_free(sendErr)
            }
            _ = aster_p3_stream_close(sh)
            _ = aster_p3_stream_close(sh)
        }()
    }
    wg.Wait()
}
