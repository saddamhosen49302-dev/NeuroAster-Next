Set-StrictMode -Version Latest
$ErrorActionPreference = "Stop"

$ProjectRoot  = "C:\Users\hp\NeuroAster-Next"
$OrtBridgeC   = Join-Path $ProjectRoot "stdlib\ort_bridge.c"
$OrtBridgeA   = Join-Path $ProjectRoot "stdlib\libort_bridge.a"
$AstSource    = Join-Path $ProjectRoot "stdlib\onnx_runtime.ast"
$AstCompiler  = Join-Path $ProjectRoot "target\release\asterc.exe"
$OrtIncDir    = "C:\onnxruntime_nuget\build\native\include"
$OrtLibDir    = "C:\onnxruntime_nuget\runtimes\win-x64\native"
$OrtDll       = Join-Path $OrtLibDir "onnxruntime.dll"
$OrtImportLib = Join-Path $OrtLibDir "onnxruntime.lib"

$BuildDir     = Join-Path $env:TEMP "neuroaster_onnx_build"
$GeneratedC   = Join-Path $BuildDir "app.c"
$TargetExe    = Join-Path $BuildDir "app.exe"
$ModelPath    = Join-Path $env:TEMP "linear_model.onnx"
$ModelGenPy   = Join-Path $env:TEMP "gen_linear_ok.py"
$PythonExe    = "C:\msys64\ucrt64\bin\python.exe"

Write-Host "=== [1/5] Preparing build workspace ===" -ForegroundColor Cyan
New-Item -ItemType Directory -Path $BuildDir -Force | Out-Null

if (-not (Test-Path $OrtBridgeC)) { throw "Missing: $OrtBridgeC" }
if (-not (Test-Path $AstSource))  { throw "Missing: $AstSource" }
if (-not (Test-Path $OrtDll))     { throw "Missing: $OrtDll" }
if (-not (Test-Path $PythonExe))  { throw "Missing Python runtime: $PythonExe" }

if (-not (Test-Path $AstCompiler)) {
    $DebugAstc = Join-Path $ProjectRoot "target\debug\asterc.exe"
    if (Test-Path $DebugAstc) {
        $AstCompiler = $DebugAstc
    } else {
        Write-Host "Building asterc in release mode..." -ForegroundColor Yellow
        Push-Location $ProjectRoot
        try {
            cargo build --release -p aster_compiler --bin asterc
            if ($LASTEXITCODE -ne 0) { throw "cargo build failed with exit code $LASTEXITCODE" }
        } finally {
            Pop-Location
        }
    }
}

Write-Host "=== [2/5] Compiling ort_bridge.c -> libort_bridge.a ===" -ForegroundColor Cyan
$Cc = if (Get-Command clang -ErrorAction SilentlyContinue) { "clang" }
      elseif (Test-Path "C:\msys64\ucrt64\bin\gcc.exe") { "C:\msys64\ucrt64\bin\gcc.exe" }
      else { throw "No C compiler (clang or gcc) found in PATH or MSYS2 UCRT64." }

$Ar = if (Get-Command llvm-ar -ErrorAction SilentlyContinue) { "llvm-ar" }
      elseif (Test-Path "C:\msys64\ucrt64\bin\ar.exe") { "C:\msys64\ucrt64\bin\ar.exe" }
      else { throw "No archiver (llvm-ar or ar) found." }

$BridgeObj = Join-Path $BuildDir "ort_bridge.o"
& $Cc -O2 -Wall -Wextra -I"$OrtIncDir" -c "$OrtBridgeC" -o "$BridgeObj"
if ($LASTEXITCODE -ne 0) { throw "Compiling ort_bridge.c failed with exit code $LASTEXITCODE" }

& $Ar rcs "$OrtBridgeA" "$BridgeObj"
if ($LASTEXITCODE -ne 0) { throw "Archiving libort_bridge.a failed with exit code $LASTEXITCODE" }
Write-Host "Built archive: $OrtBridgeA" -ForegroundColor Green

Write-Host "=== [3/5] Compiling AST with asterc & linking native binary ===" -ForegroundColor Cyan
& "$AstCompiler" "$AstSource" -o "$GeneratedC"
if ($LASTEXITCODE -ne 0) { throw "asterc failed with exit code $LASTEXITCODE" }
if (-not (Test-Path $GeneratedC)) {
    throw "asterc did not produce expected C output: $GeneratedC"
}

$LinkLibs = @("$OrtBridgeA")
if (Test-Path $OrtImportLib) {
    $LinkLibs += $OrtImportLib
} else {
    $LinkLibs += $OrtDll
}

& $Cc -O2 -I"$OrtIncDir" "$GeneratedC" @LinkLibs -lm -o "$TargetExe"
if ($LASTEXITCODE -ne 0) { throw "C compiler/linker failed with exit code $LASTEXITCODE" }
if (-not (Test-Path $TargetExe)) { throw "Target executable missing after link: $TargetExe" }

Copy-Item "$OrtDll" (Join-Path $BuildDir "onnxruntime.dll") -Force
Write-Host "Linked executable: $TargetExe" -ForegroundColor Green

Write-Host "=== [4/5] Generating linear_model.onnx ===" -ForegroundColor Cyan
@(
  'import struct, sys',
  'def varint(n):',
  '    out = bytearray()',
  '    while True:',
  '        b = n & 0x7F',
  '        n >>= 7',
  '        if n:',
  '            out.append(b | 0x80)',
  '        else:',
  '            out.append(b)',
  '            break',
  '    return bytes(out)',
  'def f_varint(num, val): return varint((num << 3) | 0) + varint(val)',
  'def f_bytes(num, data):',
  '    if isinstance(data, str): data = data.encode("utf-8")',
  '    return varint((num << 3) | 2) + varint(len(data)) + data',
  'def t_float(name, dims, vals):',
  '    raw = struct.pack("<" + "f" * len(vals), *vals)',
  '    out = b""',
  '    for d in dims: out += f_varint(1, d)',
  '    out += f_varint(2, 1) + f_bytes(8, name) + f_bytes(9, raw)',
  '    return out',
  'def type_float(dims):',
  '    shape = b"".join(f_bytes(1, f_varint(1, d)) for d in dims)',
  '    return f_bytes(1, f_varint(1, 1) + f_bytes(2, shape))',
  'def val_info(name, dims): return f_bytes(1, name) + f_bytes(2, type_float(dims))',
  'def node(op, ins, outs):',
  '    out = b""',
  '    for x in ins: out += f_bytes(1, x)',
  '    for y in outs: out += f_bytes(2, y)',
  '    out += f_bytes(4, op)',
  '    return out',
  'w = [0.5, 0.2, 0.25, 0.4, 0.1, 0.2, 0.05, 0.1]',
  'b = [1.0, 0.5]',
  'g = (f_bytes(1, node("MatMul", ["input", "W"], ["mm_out"]))',
  '     + f_bytes(1, node("Add", ["mm_out", "B"], ["output"]))',
  '     + f_bytes(2, "linear_graph")',
  '     + f_bytes(5, t_float("W", [4, 2], w))',
  '     + f_bytes(5, t_float("B", [2], b))',
  '     + f_bytes(11, val_info("input", [1, 4]))',
  '     + f_bytes(12, val_info("output", [1, 2])))',
  'm = f_varint(1, 7) + f_bytes(2, "NeuroAster") + f_bytes(7, g) + f_bytes(8, f_varint(2, 13))',
  'out_path = sys.argv[1]',
  'with open(out_path, "wb") as f:',
  '    f.write(m)',
  'print("WROTE_LINEAR_OK", len(m))'
) | Set-Content -Path $ModelGenPy -Encoding UTF8

& "$PythonExe" "$ModelGenPy" "$ModelPath"
if ($LASTEXITCODE -ne 0) { throw "Model generator failed with exit code $LASTEXITCODE" }
if (-not (Test-Path $ModelPath) -or ((Get-Item $ModelPath).Length -le 0)) {
    throw "Generated model is missing or empty: $ModelPath"
}

Write-Host "=== [5/5] Running ONNX Runtime Inference Test ===" -ForegroundColor Cyan
$env:PATH = "$BuildDir;C:\msys64\ucrt64\bin;$env:PATH"
& "$TargetExe"
$ExitCode = $LASTEXITCODE
Write-Host "Inference finished with exit code: $ExitCode" -ForegroundColor Green
if ($ExitCode -ne 0) {
    exit $ExitCode
}
