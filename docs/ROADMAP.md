# NeuroAster Roadmap — Library Coverage

Status: what "done" means per library = proven working end-to-end on
at least one non-C backend (real runtime output, not just compile),
with a committed smoke test.

## Proven working (runtime, committed)

### 1. zlib
- `zlibCompileFlags() -> c_ulong` -> prints real bitmask (C, WASM)
- Commit: 55_ffi_zlib_version.ast
- Backends: C (native -lz), WASM (host stub)
- Proven: C parses real libz, WASM host returns stub value

### 2. SQLite
- `sqlite3_open/exec/prepare_v2/step/column_int/column_text/finalize/close`
- Commit: 63/64/67/69/70 sqlite3 tests
- Real DB created (8192 bytes), rows written, read back via callback
- `db` out-param (**T), callback with values[0] data extraction
- Backends: C only (WASM needs **T heap-promotion — Bug 1-4 pending)

### 3. libc - strlen
- `strlen(s: *char) -> usize` -> returns 5
- Commit: 54_ffi_strlen.ast
- Backends: C (native), WASM (host stub)

### 4. libc - printf (variadic)
- `printf(fmt, val)` -> prints value=42
- Commit: 71_variadic_printf.ast
- Backends: C (native, via fixed-arity declaration)

### 5. libc - atexit (fn-pointer callback)
- `atexit(bye)` -> bye() runs at exit -> prints 42
- Commit: 66_fnptr_atexit.ast
- Backends: C (native)

### 6. libc - signal (fn-pointer with arg)
- `signal(2, handler); raise(2)` -> handler(2) runs -> prints 2
- Commit: 68_fnptr_signal.ast
- Backends: C (native)

### 7. Arduino core (AVR-specific)
- `pin_mode`, `digital_write/read`, `analog_read/write`,
  `millis`, `micros`, `delay`, `delayMicroseconds`,
  `attach_interrupt`, `Serial.print/read/available`
- Commit: 75/86/87/88/90/91/92/93 AVR tests
- Real flashable .hex produced (multiple: blink, interrupt, analog, serial)
- Backends: AVR only

## In progress / partial

### 8. libc - qsort (fn-pointer with callback)
- Attempted but not committed as working
- Blocker: array indexing `int[5]` not yet in WASM/AVR
- Not blocking: rare in embedded/WebAssembly code

## NOT started (the 8 remaining)

For each: prove `open` + one real operation + read-back + `close`
on at least one backend. Add smoke test + commit.

### 9. OpenSSL (libssl, libcrypto)
- Goal: `SSL_CTX_new`, TLS handshake sanity check
- Harder: crypto structs, callbacks
- Likely needs: struct-by-value FFI, more fn-pointer patterns
- Effort: 4-8 hrs (needs C backend struct FFI)

### 10. libcurl
- Goal: `curl_easy_init` + `curl_easy_setopt(URL)` + `curl_easy_perform`
- Needs: variadic setopt (CURLOPT enum), callback for body
- Effort: 3-5 hrs

### 11. libpng
- Goal: write a 1x1 PNG to disk
- Needs: struct passing (png_structp, png_infop), callback for write
- Effort: 3-5 hrs

### 12. libjpeg
- Goal: same as libpng - encode simple image
- Needs: struct passing, error callbacks
- Effort: 3-5 hrs

### 13. expat (XML parser)
- Goal: parse tiny XML, extract a field
- Needs: fn-pointer callbacks (start/end element)
- Effort: 2-3 hrs

### 14. libsodium
- Goal: `sodium_init`, hash a string
- Needs: byte arrays, output buffers
- Effort: 3-4 hrs

### 15. zstd (compression)
- Goal: compress + decompress round-trip
- Needs: buffer passing
- Effort: 2-3 hrs

### 16. cJSON (or similar JSON lib)
- Goal: parse JSON, read a field
- Needs: nested structs
- Effort: 2-3 hrs

## What "proven" requires

1. `.ast` test in smoke_tests/ - committed
2. Real `.exe` / `.wasm` / `.hex` produced and runs
3. Output verified (printed value, file on disk, DB query result)
4. At least 1 backend beyond C if the library pattern is target-independent
5. Session log entry (commit message)

## Backend capability matrix (for planning)

| Feature | C | WASM | AVR | Verilog | PLC | LLVM |
|---------|---|------|-----|---------|-----|------|
| Scalar FFI | Y | Y | Y | N/A | N/A | Y |
| *T pointer FFI | Y | Y | Y | N/A | N/A | Y |
| **T double ptr | Y | ** | N | N/A | N/A | ? |
| &var address-of | Y | partial | N | N/A | N/A | ? |
| Fn-ptr callbacks | Y | Y | Y | N/A | N/A | Y |
| Variadic | Y | N/A | N/A | N/A | N/A | N |
| Struct-by-value | N | N | N | N/A | N/A | N |
| Arrays | ? | N | N | N/A | N/A | ? |

Y = proven, partial = works for some cases, ** = next session (Bugs 1-4),
N = not implemented, N/A = pattern not applicable to this target

## Next 3 sessions (recommended order)

1. **WASM **T out-params** (Bugs 1-4) — 1.5-2.5 hrs
   - Completes WASM FFI parity with C for SQLite-style patterns
   - Unlocks `sqlite3_open(db)` in WASM end-to-end

2. **cJSON library end-to-end (C backend)** — 2-3 hrs
   - Real library, struct-heavy (nested JSON)
   - Validates C backend struct FFI
   - Adds library #3 to proven list

3. **expat XML parser (C backend)** — 2-3 hrs
   - Fn-pointer callbacks (start/end element)
   - Smaller than OpenSSL/libcurl
   - Adds library #4 to proven list

After those 3: **5 of 10 libraries proven** (zlib, SQLite, cJSON, expat, + one libc family)
