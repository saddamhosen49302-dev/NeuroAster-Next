package main

import (
    "context"
    "io"
    "sync"
    "testing"
    "time"

    "google.golang.org/grpc"
    "google.golang.org/grpc/codes"
    "google.golang.org/grpc/metadata"
    "google.golang.org/grpc/status"
)

type fakeClientStream struct {
    mu          sync.Mutex
    sent        []WireFrame
    closeSends  int
    recvQueue   []any
    recvIdx     int
    sendErr     error
    sendBlocked chan struct{}
    ctx         context.Context
}

func (f *fakeClientStream) Header() (metadata.MD, error) { return nil, nil }
func (f *fakeClientStream) Trailer() metadata.MD { return nil }
func (f *fakeClientStream) CloseSend() error {
    f.mu.Lock()
    defer f.mu.Unlock()
    f.closeSends++
    return nil
}
func (f *fakeClientStream) Context() context.Context {
    if f.ctx != nil {
        return f.ctx
    }
    return context.Background()
}
func (f *fakeClientStream) SendMsg(m any) error {
    if f.sendBlocked != nil {
        <-f.sendBlocked
    }
    f.mu.Lock()
    defer f.mu.Unlock()
    if f.sendErr != nil {
        return f.sendErr
    }
    wf, ok := m.(*WireFrame)
    if !ok {
        return status.Error(codes.Internal, "unexpected message type")
    }
    cp := append([]byte(nil), wf.Data...)
    f.sent = append(f.sent, WireFrame{TypeURL: wf.TypeURL, Data: cp})
    return nil
}
func (f *fakeClientStream) RecvMsg(m any) error {
    f.mu.Lock()
    if f.recvIdx >= len(f.recvQueue) {
        f.mu.Unlock()
        return io.EOF
    }
    item := f.recvQueue[f.recvIdx]
    f.recvIdx++
    f.mu.Unlock()

    switch v := item.(type) {
    case error:
        return v
    case WireFrame:
        wf, ok := m.(*WireFrame)
        if !ok {
            return status.Error(codes.Internal, "unexpected recv target")
        }
        wf.TypeURL = v.TypeURL
        wf.Data = append([]byte(nil), v.Data...)
        return nil
    default:
        return status.Error(codes.Internal, "invalid fake recv item")
    }
}

var _ grpc.ClientStream = (*fakeClientStream)(nil)

func newTestRuntime(ctx context.Context, stream grpc.ClientStream) (*grpcStreamRuntime, context.CancelFunc) {
    cctx, cancel := context.WithCancel(ctx)
    rt := &grpcStreamRuntime{
        conn:   nil,
        stream: stream,
        ctx:    cctx,
        cancel: cancel,
        sendCh: make(chan outboundItem, 16),
        recvCh: make(chan inboundItem, 16),
    }
    rt.wg.Add(2)
    go rt.sendLoop()
    go rt.recvLoop()
    return rt, cancel
}

func stopTestRuntime(rt *grpcStreamRuntime) {
    rt.cancel()
    close(rt.sendCh)
    done := make(chan struct{})
    go func() {
        rt.wg.Wait()
        close(done)
    }()
    select {
    case <-done:
    case <-time.After(2 * time.Second):
        panic("grpcStreamRuntime goroutines did not exit")
    }
}

func TestGRPCStreamRuntime_SendAndHalfCloseOnce(t *testing.T) {
    fake := &fakeClientStream{}
    rt, _ := newTestRuntime(context.Background(), fake)
    defer stopTestRuntime(rt)

    rt.sendCh <- outboundItem{
        frame:       WireFrame{TypeURL: "aster.v1.Frame", Data: []byte("ping")},
        endOfStream: false,
    }
    rt.sendCh <- outboundItem{
        frame:       WireFrame{TypeURL: "aster.v1.Frame", Data: []byte("final")},
        endOfStream: true,
    }

    deadline := time.Now().Add(2 * time.Second)
    for time.Now().Before(deadline) {
        fake.mu.Lock()
        n := len(fake.sent)
        eosCount := fake.closeSends
        fake.mu.Unlock()
        if n == 2 && eosCount == 1 {
            break
        }
        time.Sleep(10 * time.Millisecond)
    }

    fake.mu.Lock()
    defer fake.mu.Unlock()
    if len(fake.sent) != 2 {
        t.Fatalf("expected 2 sent frames, got %d", len(fake.sent))
    }
    if string(fake.sent[0].Data) != "ping" || string(fake.sent[1].Data) != "final" {
        t.Fatalf("unexpected sent payloads: %+v", fake.sent)
    }
    if fake.closeSends != 1 {
        t.Fatalf("expected CloseSend once, got %d", fake.closeSends)
    }
}

func TestGRPCStreamRuntime_RecvEOF(t *testing.T) {
    fake := &fakeClientStream{
        recvQueue: []any{
            WireFrame{TypeURL: "aster.v1.Reply", Data: []byte("ok")},
            io.EOF,
        },
    }
    rt, _ := newTestRuntime(context.Background(), fake)
    defer stopTestRuntime(rt)

    first := <-rt.recvCh
    if first.err != nil || first.eos || string(first.frame.Data) != "ok" {
        t.Fatalf("unexpected first inbound frame: %+v", first)
    }

    eofItem := <-rt.recvCh
    if !eofItem.eos || eofItem.code != codes.OK || eofItem.err != nil {
        t.Fatalf("expected clean EOF inbound item, got %+v", eofItem)
    }
}

func TestGRPCStreamRuntime_RecvStatusError(t *testing.T) {
    fake := &fakeClientStream{
        recvQueue: []any{
            status.Error(codes.Unavailable, "backend down"),
        },
    }
    rt, _ := newTestRuntime(context.Background(), fake)
    defer stopTestRuntime(rt)

    item := <-rt.recvCh
    if !item.eos || item.code != codes.Unavailable || item.err == nil {
        t.Fatalf("expected Unavailable EOS item, got %+v", item)
    }
}
