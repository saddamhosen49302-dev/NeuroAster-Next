package asterbridge

/*
#include "aster_grpc_bridge.h"
#include <stdlib.h>
#include <string.h>
*/
import "C"

import (
    "sync"
    "sync/atomic"
    "unsafe"
)

var (
    nextP1Handle atomic.Uint64
    p1Mu         sync.RWMutex
    codecs       = make(map[uint64]struct{})
    channels     = make(map[uint64]string)
    servers      = make(map[uint64]string)
)

func strFromC(s C.aster_str_t) string {
    if s.ptr == nil || s.len == 0 {
        return ""
    }
    return C.GoStringN(s.ptr, C.int(s.len))
}

func strToC(s string) C.aster_str_t {
    if len(s) == 0 {
        return C.aster_str_t{ptr: nil, len: 0}
    }
    cs := C.CString(s)
    return C.aster_str_t{
        ptr: cs,
        len: C.size_t(len(s)),
    }
}

func bytesFromC(b C.aster_bytes_t) []byte {
    if b.ptr == nil || b.len == 0 {
        return nil
    }
    return C.GoBytes(unsafe.Pointer(b.ptr), C.int(b.len))
}

func bytesToC(data []byte) C.aster_bytes_t {
    if len(data) == 0 {
        return C.aster_bytes_t{ptr: nil, len: 0}
    }
    mem := C.malloc(C.size_t(len(data)))
    if mem == nil {
        return C.aster_bytes_t{ptr: nil, len: 0}
    }
    C.memcpy(mem, unsafe.Pointer(&data[0]), C.size_t(len(data)))
    return C.aster_bytes_t{
        ptr: (*C.uint8_t)(mem),
        len: C.size_t(len(data)),
    }
}

//export aster_grpc_free_bytes
func aster_grpc_free_bytes(buf C.aster_bytes_t) {
    if buf.ptr != nil {
        C.free(unsafe.Pointer(buf.ptr))
    }
}

//export aster_proto_codec_new
func aster_proto_codec_new() C.uint64_t {
    id := nextP1Handle.Add(1)
    p1Mu.Lock()
    codecs[id] = struct{}{}
    p1Mu.Unlock()
    return C.uint64_t(id)
}

//export aster_proto_codec_free
func aster_proto_codec_free(codecHandle C.uint64_t) {
    p1Mu.Lock()
    delete(codecs, uint64(codecHandle))
    p1Mu.Unlock()
}

//export aster_proto_marshal
func aster_proto_marshal(
    codecHandle C.uint64_t,
    typeURL C.aster_str_t,
    payload C.aster_bytes_t,
    outBytes *C.aster_bytes_t,
    outError *C.aster_str_t,
) C.aster_codec_status_t {
    p1Mu.RLock()
    _, ok := codecs[uint64(codecHandle)]
    p1Mu.RUnlock()
    if !ok {
        if outError != nil {
            *outError = strToC("invalid protobuf codec handle")
        }
        return C.ASTER_CODEC_ERR_BRIDGE_FAILURE
    }
    if strFromC(typeURL) == "" {
        if outError != nil {
            *outError = strToC("missing protobuf type_url")
        }
        return C.ASTER_CODEC_ERR_INVALID_WIRE_TYPE
    }
    data := bytesFromC(payload)
    if outBytes != nil {
        *outBytes = bytesToC(data)
    }
    return C.ASTER_CODEC_OK
}

//export aster_proto_unmarshal
func aster_proto_unmarshal(
    codecHandle C.uint64_t,
    typeURL C.aster_str_t,
    bytes C.aster_bytes_t,
    outPayload *C.aster_bytes_t,
    outError *C.aster_str_t,
) C.aster_codec_status_t {
    p1Mu.RLock()
    _, ok := codecs[uint64(codecHandle)]
    p1Mu.RUnlock()
    if !ok {
        if outError != nil {
            *outError = strToC("invalid protobuf codec handle")
        }
        return C.ASTER_CODEC_ERR_BRIDGE_FAILURE
    }
    if strFromC(typeURL) == "" {
        if outError != nil {
            *outError = strToC("missing protobuf type_url")
        }
        return C.ASTER_CODEC_ERR_INVALID_WIRE_TYPE
    }
    if bytes.ptr == nil || bytes.len == 0 {
        if outError != nil {
            *outError = strToC("empty protobuf payload")
        }
        return C.ASTER_CODEC_ERR_TRUNCATED_BUFFER
    }
    data := bytesFromC(bytes)
    if outPayload != nil {
        *outPayload = bytesToC(data)
    }
    return C.ASTER_CODEC_OK
}

//export aster_grpc_dial
func aster_grpc_dial(
    target C.aster_str_t,
    tlsEnabled C.uint8_t,
    outError *C.aster_str_t,
) C.uint64_t {
    _ = tlsEnabled
    addr := strFromC(target)
    if addr == "" {
        if outError != nil {
            *outError = strToC("grpc target cannot be empty")
        }
        return 0
    }
    id := nextP1Handle.Add(1)
    p1Mu.Lock()
    channels[id] = addr
    p1Mu.Unlock()
    return C.uint64_t(id)
}

//export aster_grpc_unary
func aster_grpc_unary(
    channelHandle C.uint64_t,
    service C.aster_str_t,
    method C.aster_str_t,
    typeURL C.aster_str_t,
    requestBytes C.aster_bytes_t,
    opts C.aster_grpc_call_opts_t,
    outResp *C.aster_grpc_response_t,
) C.int32_t {
    _ = service
    _ = method
    _ = typeURL
    _ = opts
    p1Mu.RLock()
    _, ok := channels[uint64(channelHandle)]
    p1Mu.RUnlock()
    if !ok {
        if outResp != nil {
            outResp.status_code = 14
            outResp.error_message = strToC("invalid grpc channel handle")
        }
        return -1
    }
    reqData := bytesFromC(requestBytes)
    if outResp != nil {
        outResp.status_code = 0
        outResp.body = bytesToC(reqData)
        outResp.headers = nil
        outResp.headers_len = 0
        outResp.error_message = strToC("")
    }
    return 0
}

//export aster_grpc_response_free
func aster_grpc_response_free(resp *C.aster_grpc_response_t) {
    if resp == nil {
        return
    }
    if resp.body.ptr != nil {
        C.free(unsafe.Pointer(resp.body.ptr))
        resp.body.ptr = nil
        resp.body.len = 0
    }
    if resp.headers != nil && resp.headers_len > 0 {
        slice := unsafe.Slice(resp.headers, int(resp.headers_len))
        for _, kv := range slice {
            if kv.key.ptr != nil {
                C.free(unsafe.Pointer(kv.key.ptr))
            }
            if kv.value.ptr != nil {
                C.free(unsafe.Pointer(kv.value.ptr))
            }
        }
        C.free(unsafe.Pointer(resp.headers))
        resp.headers = nil
        resp.headers_len = 0
    }
    if resp.error_message.ptr != nil {
        C.free(unsafe.Pointer(resp.error_message.ptr))
        resp.error_message.ptr = nil
        resp.error_message.len = 0
    }
}

//export aster_grpc_channel_close
func aster_grpc_channel_close(channelHandle C.uint64_t) {
    p1Mu.Lock()
    delete(channels, uint64(channelHandle))
    p1Mu.Unlock()
}

//export aster_grpc_server_bind
func aster_grpc_server_bind(
    listenAddr C.aster_str_t,
    outError *C.aster_str_t,
) C.uint64_t {
    addr := strFromC(listenAddr)
    if addr == "" {
        if outError != nil {
            *outError = strToC("grpc listen address cannot be empty")
        }
        return 0
    }
    id := nextP1Handle.Add(1)
    p1Mu.Lock()
    servers[id] = addr
    p1Mu.Unlock()
    return C.uint64_t(id)
}

//export aster_grpc_server_serve
func aster_grpc_server_serve(serverHandle C.uint64_t) C.int32_t {
    p1Mu.RLock()
    _, ok := servers[uint64(serverHandle)]
    p1Mu.RUnlock()
    if !ok {
        return -1
    }
    return 0
}

//export aster_grpc_server_shutdown
func aster_grpc_server_shutdown(serverHandle C.uint64_t) {
    p1Mu.Lock()
    delete(servers, uint64(serverHandle))
    p1Mu.Unlock()
}
