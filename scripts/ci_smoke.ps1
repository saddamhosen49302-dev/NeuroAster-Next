$ErrorActionPreference = "Stop"

$repo = "C:\Users\hp\NeuroAster-Next"
$compilerManifest = Join-Path $repo "compiler\Cargo.toml"
$astercManifest = Join-Path $repo "tools\asterc\Cargo.toml"
$asterpkgManifest = Join-Path $repo "asterpkg\Cargo.toml"
$lspManifest = Join-Path $repo "tools\aster-lsp\Cargo.toml"
$ffiManifest = Join-Path $repo "tools\ffi_smoke\Cargo.toml"
$ffiDll = Join-Path $repo "tools\ffi_smoke\target\debug\aster_ffi_smoke.dll"

function Invoke-Step {
    param(
        [string]$Label,
        [string[]]$CargoArgs
    )
    Write-Output "==> $Label"
    & cargo @CargoArgs
    if ($LASTEXITCODE -ne 0) {
        throw "FAILED ($LASTEXITCODE): $Label"
    }
}

Invoke-Step "aster_compiler check" @("check", "--manifest-path", $compilerManifest)
Invoke-Step "asterc check" @("check", "--manifest-path", $astercManifest)
Invoke-Step "asterpkg check" @("check", "--manifest-path", $asterpkgManifest)
Invoke-Step "aster-lsp unit tests" @("test", "--lib", "--manifest-path", $lspManifest)
Invoke-Step "aster-lsp stdio_smoke" @("test", "--test", "stdio_smoke", "--manifest-path", $lspManifest, "--", "--nocapture")
Invoke-Step "ffi_smoke tests" @("test", "--manifest-path", $ffiManifest, "--", "--nocapture")
Invoke-Step "ffi_smoke cdylib build" @("build", "--lib", "--manifest-path", $ffiManifest)

if (-not (Test-Path $ffiDll)) {
    throw "MISSING DLL: $ffiDll"
}

$dumpbin = Get-Command dumpbin.exe -ErrorAction SilentlyContinue
if ($dumpbin) {
    $exports = (& $dumpbin.Source /EXPORTS $ffiDll) -join "`n"
} else {
    $bytes = [System.IO.File]::ReadAllBytes($ffiDll)
    $exports = [System.Text.Encoding]::ASCII.GetString($bytes)
}

foreach ($sym in @("aster_handle_new", "aster_handle_add", "aster_handle_panic_guard", "aster_handle_free")) {
    if (-not $exports.Contains($sym)) {
        throw "MISSING EXPORT: $sym"
    }
}

Write-Output "ALL SMOKES PASSED: aster_compiler, asterc, asterpkg, aster-lsp, ffi_smoke"

# Python ctypes FFI lifecycle check
$py = Get-Command python -ErrorAction SilentlyContinue
if (-not $py) { $py = Get-Command python3 -ErrorAction SilentlyContinue }
if (-not $py) { throw "Python not found in PATH" }

$tmpPy = Join-Path $env:TEMP "aster_ffi_smoke_check.py"
$dllEscaped = $ffiDll.Replace("\", "\\")

$pyCode = @"
import ctypes

dll_path = r"$dllEscaped"
lib = ctypes.CDLL(dll_path)

ASTER_OK = 0
ASTER_ERR_NULL = 1
ASTER_ERR_PANIC = 2

class AsterHandle(ctypes.Structure):
    pass

HandlePtr = ctypes.POINTER(AsterHandle)

lib.aster_handle_new.argtypes = [ctypes.c_uint32, ctypes.POINTER(HandlePtr)]
lib.aster_handle_new.restype = ctypes.c_int

lib.aster_handle_add.argtypes = [HandlePtr, ctypes.c_uint32, ctypes.POINTER(ctypes.c_uint32)]
lib.aster_handle_add.restype = ctypes.c_int

lib.aster_handle_panic_guard.argtypes = [HandlePtr]
lib.aster_handle_panic_guard.restype = ctypes.c_int

lib.aster_handle_free.argtypes = [HandlePtr]
lib.aster_handle_free.restype = None

rc = lib.aster_handle_new(10, None)
assert rc == ASTER_ERR_NULL, f"expected ERR_NULL, got {rc}"

handle = HandlePtr()
rc = lib.aster_handle_new(10, ctypes.byref(handle))
assert rc == ASTER_OK, f"expected OK on new, got {rc}"
assert bool(handle), "expected non-null handle"

out_val = ctypes.c_uint32(0)
rc = lib.aster_handle_add(handle, 5, ctypes.byref(out_val))
assert rc == ASTER_OK, f"expected OK on add, got {rc}"
assert out_val.value == 15, f"expected 15, got {out_val.value}"

rc = lib.aster_handle_panic_guard(handle)
assert rc == ASTER_ERR_PANIC, f"expected ERR_PANIC, got {rc}"

lib.aster_handle_free(handle)
lib.aster_handle_free(HandlePtr())
print("OK ctypes lifecycle: new -> add(15) -> panic_guard(2) -> free")
"@

$utf8NoBomPy = New-Object System.Text.UTF8Encoding($false)
[System.IO.File]::WriteAllText($tmpPy, $pyCode, $utf8NoBomPy)

try {
    & $py.Source $tmpPy
    if ($LASTEXITCODE -ne 0) { throw "Python ctypes check failed with exit code $LASTEXITCODE" }
} finally {
    if (Test-Path $tmpPy) { Remove-Item -Force $tmpPy }
}
