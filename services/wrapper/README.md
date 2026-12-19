# services/wrapper

NeuroAster-Next bridge contracts, C-ABI headers, and cgo stubs for transport, streaming, schema validation, resilience policies, and observability correlation.

## Scope and Layers

- P0 (Foundation and Observability): Base bridge contracts and correlation helpers (obs_correlation.ast) for traceparent, x-request-id, and idempotency-key propagation.
- P1 (RPC and Codec Baseline): Core aster.net.rpc and aster.net.codec types plus aster_grpc_bridge.h / aster_go_bridge.go handle entrypoints.
- P2 (Streaming, Schema and Resilience):
  - grpc_stream.ast: server, client, and bidi stream states, frames, and flow-control options.
  - resilience_policy.ast: retry backoff, circuit breaker, bulkhead bounds, and telemetry structs.
  - codec_registry.ast: strict/permissive wire validation and payload/nesting limits.
  - aster_p2_bridge.h and aster_p2_bridge.go: P2 C-ABI exports and cgo stub implementation.
  - p2_stream_resilience_smoke.spec.ast: ABI, bidi roundtrip, and idempotency-gated retry checks.

## Build and Verification

Run cgo vetting and library builds from services/wrapper:

```powershell
$wrapper = "C:\Users\hp\NeuroAster-Next\services\wrapper"
Push-Location $wrapper
go vet ./...
go build -buildmode=c-shared -o aster_p2_bridge.dll aster_p2_bridge.go
Pop-Location
```

- Keep *.ast files UTF-8 without BOM and match ASTER_P2_ABI_VERSION in aster_p2_bridge.h when changing struct layouts.
- Avoid exporting duplicate //export C symbols from multiple cgo files linked into the same shared library.

## Memory-Ownership Rules

- Caller-owned inputs: Input pointers (service, method, opts, frame, config, reason) are borrowed for the duration of the call; the bridge copies needed bytes/strings before returning.
- Bridge-allocated outputs: C.malloc / C.CString buffers returned in out_error, out_frame.type_url, out_frame.payload.data, or out_status.message must be released via aster_p2_string_free or aster_p2_bytes_free.
- Handle lifetimes: Every *_open / *_create handle is tracked in a thread-safe table and must be paired with aster_grpc_stream_close or aster_p2_policy_destroy (idempotent teardown; never reuse after close).
- Backpressure and half-close: Respect ASTER_P2_ERR_BACKPRESSURE without mutating caller buffers; aster_grpc_stream_close_send stops outbound sends while allowing final recv drain.
