# aster_compiler

Compiler crate for NeuroAster-Next (aster).

## Verified Status (2026-12)
- aster_compiler check: passing
- asterc & asterpkg checks: passing
- aster-lsp: 33 unit tests + stdio_smoke passing
- tools\ffi_smoke standalone workspace ([workspace]): cdylib build, exports (aster_handle_new, aster_handle_add, aster_handle_panic_guard, aster_handle_free), and Python ctypes lifecycle verified
- Combined CI gate: scripts\ci_smoke.ps1 passing
