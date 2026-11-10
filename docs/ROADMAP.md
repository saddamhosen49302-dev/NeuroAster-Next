# NeuroAster Roadmap — Library Coverage

Status: what "done" means per library = proven working end-to-end on
at least one non-C backend (real runtime output, not just compile),
with a committed smoke test.

## Proven working (runtime, committed)

**10-library target: 9 of 10 proven + 1 bonus (libmagic)** — zlib, SQLite, cJSON, expat, zstd,
libmagic, libsodium (#1, #2, #8-#12). Remaining: OpenSSL, libcurl,
libpng/libjpeg (#13-#16).

Items #3-#7 (libc: strlen, printf, atexit, signal; Arduino core) are
supporting FFI capabilities, not part of the 10-library target count.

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

### 8. cJSON
- `cJSON_Parse` + `cJSON_GetObjectItem` + `cJSON_Delete`
- Commit: 98_ffi_cjson.ast
- Test: parse `{"name":"alice","x":42}`, extract "name" field -> non-NULL
- Backends: C (native -lcjson)
- MSYS2: mingw-w64-ucrt-x86_64-cjson, header `<cjson/cJSON.h>`

### 9. expat (XML)
- `XML_ParserCreate` + `XML_SetElementHandler` + `XML_Parse` + `XML_ParserFree`
- Commit: 99_ffi_expat.ast
- Test: parse `<root><child/></root>` -> start/end callbacks fire in order
- Fn-pointer callbacks with different arg shapes (start 3 params, end 2)
- Backends: C (native -lexpat)
- MSYS2: mingw-w64-ucrt-x86_64-expat 2.9.0-1

### 10. zstd (compression)
- `ZSTD_compress` + `ZSTD_decompress` + `ZSTD_compressBound` + `ZSTD_isError`
- Commit: 100_ffi_zstd.ast
- Test: compress "hello hello hello world" (23B) -> decompress -> memcmp=0
- Round-trip byte-identical, malloc/free via FFI
- Backends: C (native -lzstd)
- MSYS2: mingw-w64-ucrt-x86_64-zstd 1.5.7-2

### 11. libmagic (file type detection)
- `magic_open` + `magic_load` + `magic_buffer` + `magic_close`
- Commit: 101_ffi_libmagic.ast
- Test: detect type of "hello world" -> "ASCII text, with no line terminators"
- Opaque handle, no callbacks
- Backends: C (native -lmagic)
- MSYS2: mingw-w64-ucrt-x86_64-file 5.48-1

### 12. libsodium (crypto)
- `sodium_init` + `crypto_hash_sha256` + `sodium_bin2hex`
- Commit: 102_ffi_libsodium.ast
- Test: SHA-256("hello") = 2cf24dba5fb0a30e26e83b2ac5b9e29e...
  (verified against known reference value)
- Buffer output (32B hash via malloc), binary-to-hex conversion
- Backends: C (native -lsodium)
- MSYS2: mingw-w64-ucrt-x86_64-libsodium 1.0.22


### 13. libpng
- `png_create_write_struct` + `png_create_info_struct` + `png_init_io` +
  `png_set_IHDR` + `png_write_info` + `png_write_row` + `png_write_end` +
  `png_destroy_write_struct`
- Commit: 103_ffi_libpng.ast
- Test: write 1x1 grayscale PNG -> "PNG image data, 1 x 1, 8-bit
  grayscale, non-interlaced" (67 bytes, verified by `file`)
- Two nested opaque handles, **char out-params, 9-arg function
- Backends: C (native -lpng)
- MSYS2: mingw-w64-ucrt-x86_64-libpng 1.6.59-1
- Needs -Wno-incompatible-pointer-types flag (fopen returns FILE*)


## NOT started — 3 remaining of the 10-library target

### 14. OpenSSL (libssl, libcrypto)
- Goal: `SSL_CTX_new`, TLS handshake sanity check
- Harder: crypto structs, callbacks
- Likely needs: struct-by-value FFI, more fn-pointer patterns
- Effort: 4-8 hrs (needs C backend struct FFI)

### 15. libcurl
- Goal: `curl_easy_init` + `curl_easy_setopt(URL)` + `curl_easy_perform`
- Needs: variadic setopt (CURLOPT enum), callback for body
- Effort: 3-5 hrs

### 16. libpng (write path done, read path pending)
- Goal: write a 1x1 PNG to disk
- Needs: struct passing (png_structp, png_infop), callback for write
- Effort: 3-5 hrs

### 17. libjpeg
- Goal: same as libpng - encode simple image
- Needs: struct passing, error callbacks
- Effort: 3-5 hrs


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








