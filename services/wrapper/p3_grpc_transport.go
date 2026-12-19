package main

/*
#include <stdint.h>
#include <stdlib.h>
#include "p3_abi.h"

typedef struct aster_p3_recv_frame {
    char* type_url;
    uint8_t* data;
    size_t data_len;
    uint8_t end_of_stream;
    int32_t grpc_code;
} aster_p3_recv_frame_t;
*/
import "C"

import (
    "context"
    "io"
    "sync"
    "unsafe"

    "google.golang.org/grpc"
    "google.golang.org/grpc/codes"
    "google.golang.org/grpc/metadata"
    "google.golang.org/grpc/status"
)

type WireFrame struct {
    TypeURL string
    Data    []byte
}

type outboundItem struct {
    frame       WireFrame
    endOfStream bool
}

type inboundItem struct {
    frame WireFrame
    eos   bool
    code  codes.Code
    err   error
}

type grpcStreamRuntime struct {
    conn          *grpc.ClientConn
    stream        grpc.ClientStream
    ctx           context.Context
    cancel        context.CancelFunc
    sendCh        chan outboundItem
    recvCh        chan inboundItem
    closeSendOnce sync.Once
    wg            sync.WaitGroup
}

func newGRPCStreamRuntime(
    parent context.Context,
    target string,
    fullMethod string,
    md map[string]string,
    dialOpts []grpc.DialOption,
) (*grpcStreamRuntime, error) {
    ctx, cancel := context.WithCancel(parent)
    if len(md) > 0 {
        ctx = metadata.NewOutgoingContext(ctx, metadata.New(md))
    }

    conn, err := grpc.NewClient(target, dialOpts...)
    if err != nil {
        cancel()
        return nil, err
    }

    desc := &grpc.StreamDesc{
        StreamName:    fullMethod,
        ServerStreams: true,
        ClientStreams: true,
    }
    stream, err := conn.NewStream(ctx, desc, fullMethod)
    if err != nil {
        _ = conn.Close()
        cancel()
        return nil, err
    }

    rt := &grpcStreamRuntime{
        conn:   conn,
        stream: stream,
        ctx:    ctx,
        cancel: cancel,
        sendCh: make(chan outboundItem, 32),
        recvCh: make(chan inboundItem, 32),
    }

    rt.wg.Add(2)
    go rt.sendLoop()
    go rt.recvLoop()
    return rt, nil
}

func (rt *grpcStreamRuntime) sendLoop() {
    defer rt.wg.Done()
    for {
        select {
        case <-rt.ctx.Done():
            return
        case item, ok := <-rt.sendCh:
            if !ok {
                return
            }
            msg := &WireFrame{
                TypeURL: item.frame.TypeURL,
                Data:    item.frame.Data,
            }
            if err := rt.stream.SendMsg(msg); err != nil {
                rt.pushRecvError(err)
                rt.cancel()
                return
            }
            if item.endOfStream {
                rt.closeSendOnce.Do(func() {
                    _ = rt.stream.CloseSend()
                })
            }
        }
    }
}

func (rt *grpcStreamRuntime) recvLoop() {
    defer rt.wg.Done()
    for {
        msg := &WireFrame{}
        err := rt.stream.RecvMsg(msg)
        if err == io.EOF {
            select {
            case rt.recvCh <- inboundItem{eos: true, code: codes.OK}:
            case <-rt.ctx.Done():
            }
            return
        }
        if err != nil {
            rt.pushRecvError(err)
            return
        }
        select {
        case rt.recvCh <- inboundItem{frame: *msg, code: codes.OK}:
        case <-rt.ctx.Done():
            return
        }
    }
}

func (rt *grpcStreamRuntime) pushRecvError(err error) {
    st, _ := status.FromError(err)
    item := inboundItem{
        eos:  true,
        code: st.Code(),
        err:  err,
    }
    select {
    case rt.recvCh <- item:
    default:
    }
}

func (rt *grpcStreamRuntime) close() {
    rt.cancel()
    close(rt.sendCh)
    rt.wg.Wait()
    if rt.conn != nil {
    	_ = rt.conn.Close()
    }
}

//export aster_p3_stream_recv
func aster_p3_stream_recv(
    streamHandle C.aster_stream_handle_t,
    outFrame *C.aster_p3_recv_frame_t,
    outError **C.char,
) C.int32_t {
    if outFrame == nil {
        setCError(outError, "null outFrame")
        return C.ASTER_P3_ERR_INVALID_ARG
    }

    runtimeState.mu.RLock()
    entry := runtimeState.streams[uint64(streamHandle)]
    runtimeState.mu.RUnlock()
    if entry == nil || entry.grpcRT == nil {
        setCError(outError, "grpc stream not active")
        return C.ASTER_P3_ERR_NOT_FOUND
    }

    select {
    case <-entry.ctx.Done():
        setCError(outError, "stream closed")
        return C.ASTER_P3_ERR_INTERNAL
    case item := <-entry.grpcRT.recvCh:
        outFrame.grpc_code = C.int32_t(item.code)
        if item.eos {
            outFrame.end_of_stream = 1
        }
        if item.err != nil {
            setCError(outError, item.err.Error())
            return C.ASTER_P3_ERR_INTERNAL
        }
        if len(item.frame.TypeURL) > 0 {
            outFrame.type_url = C.CString(item.frame.TypeURL)
        }
        if n := len(item.frame.Data); n > 0 {
            cBuf := (*C.uint8_t)(C.malloc(C.size_t(n)))
            dst := unsafe.Slice((*byte)(unsafe.Pointer(cBuf)), n)
            copy(dst, item.frame.Data)
            outFrame.data = cBuf
            outFrame.data_len = C.size_t(n)
        }
        return C.ASTER_P3_OK
    }
}
