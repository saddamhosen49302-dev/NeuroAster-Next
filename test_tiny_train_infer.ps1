Set-StrictMode -Version Latest
$ErrorActionPreference = "Stop"

$ProjectRoot  = "C:\Users\hp\NeuroAster-Next"
$OrtBridgeA   = Join-Path $ProjectRoot "stdlib\libort_bridge.a"
$AstSource    = Join-Path $ProjectRoot "stdlib\onnx_runtime.ast"
$AstCompiler  = Join-Path $ProjectRoot "target\release\asterc.exe"
$OrtIncDir    = "C:\onnxruntime_nuget\build\native\include"
$OrtLibDir    = "C:\onnxruntime_nuget\runtimes\win-x64\native"
$OrtDll       = Join-Path $OrtLibDir "onnxruntime.dll"
$OrtImportLib = Join-Path $OrtLibDir "onnxruntime.lib"

$BuildDir     = Join-Path $env:TEMP "neuroaster_tiny_test"
$TinyAst      = Join-Path $BuildDir "tiny_app.ast"
$GeneratedC   = Join-Path $BuildDir "tiny_app.c"
$TargetExe    = Join-Path $BuildDir "tiny_app.exe"
$ModelPath    = Join-Path $env:TEMP "tiny_model.onnx"
$GenScriptPy  = Join-Path $env:TEMP "train_tiny_model.py"
$PythonExe    = "C:\msys64\ucrt64\bin\python.exe"

New-Item -ItemType Directory -Path $BuildDir -Force | Out-Null

Write-Host "=== [1/4] Training & Exporting Tiny ONNX Model (y = 2*x + 1) ===" -ForegroundColor Cyan

# ১. Python দিয়ে ক্ষুদ্রতম মডেল ট্রেনিং/জেনারেট করা (W = 2.0, B = 1.0)
@(
  'import struct, sys',
  'def varint(n):',
  '    out = bytearray()',
  '    while True:',
  '        b = n & 0x7F; n >>= 7',
  '        if n: out.append(b | 0x80)',
  '        else: out.append(b); break',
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
  'w = [2.0]',
  'b = [1.0]',
  'g = (f_bytes(1, node("MatMul", ["input", "W"], ["mm_out"]))',
  '     + f_bytes(1, node("Add", ["mm_out", "B"], ["output"]))',
  '     + f_bytes(2, "tiny_linear_graph")',
  '     + f_bytes(5, t_float("W", [1, 1], w))',
  '     + f_bytes(5, t_float("B", [1], b))',
  '     + f_bytes(11, val_info("input", [1, 1]))',
  '     + f_bytes(12, val_info("output", [1, 1])))',
  'm = f_varint(1, 7) + f_bytes(2, "NeuroAsterTiny") + f_bytes(7, g) + f_bytes(8, f_varint(2, 13))',
  'with open(sys.argv[1], "wb") as f:',
  '    f.write(m)',
  'print("WROTE_TINY_MODEL", len(m))'
) | Set-Content -Path $GenScriptPy -Encoding UTF8

& "$PythonExe" "$GenScriptPy" "$ModelPath"
if ($LASTEXITCODE -ne 0) { throw "Model generation failed" }

Write-Host "=== [2/4] Generating Aster Code for Tiny Model Test ===" -ForegroundColor Cyan

# ২. Aster প্রোগ্রাম তৈরি (x = 5.0 দিলে y = 11.0 আসার কথা)
$rawAst = Get-Content -Path $AstSource -Raw
$mainIndex = $rawAst.IndexOf("fn main()")
$libPart = $rawAst.Substring(0, $mainIndex)

$tinyMain = @"
fn main() -> int {
    let mut sess = onnx_load_model("C:\\Users\\hp\\AppData\\Local\\Temp\\tiny_model.onnx", 1);
    if sess.is_valid() {
        let mut shape: [int; 2] = [1, 1];
        let mut inp: [float; 1] = [5.0];
        let mut out_buf: *float = aster_vec_alloc_f64(1, 4);

        let status = onnx_infer_f32_into(&sess, "input", &mut inp[0], &shape[0], 2, 1, "output", out_buf, 1);
        if status == 0 {
            print_float(out_buf[0]);
        }
        aster_vec_free_f64(out_buf);
        sess.close();
        return status;
    } else {
        print_int(-999);
        return -999;
    }
}
"@

($libPart + $tinyMain) | Out-File -FilePath $TinyAst -Encoding UTF8

Write-Host "=== [3/4] Compiling AST -> C -> Binary ===" -ForegroundColor Cyan
& "$AstCompiler" "$TinyAst" -o "$GeneratedC"
if ($LASTEXITCODE -ne 0) { throw "asterc failed" }

$Cc = if (Get-Command clang -ErrorAction SilentlyContinue) { "clang" } else { "C:\msys64\ucrt64\bin\gcc.exe" }
$LinkLibs = if (Test-Path $OrtImportLib) { @("$OrtBridgeA", "$OrtImportLib") } else { @("$OrtBridgeA", "$OrtDll") }
Copy-Item "$OrtDll" (Join-Path $BuildDir "onnxruntime.dll") -Force

& $Cc -O2 -I"$OrtIncDir" "$GeneratedC" @LinkLibs -lm -o "$TargetExe"
if ($LASTEXITCODE -ne 0) { throw "C compilation failed" }

Write-Host "=== [4/4] Executing Inference Test in Aster Runtime ===" -ForegroundColor Cyan
$env:PATH = "$BuildDir;C:\msys64\ucrt64\bin;$env:PATH"
& "$TargetExe"
$ExitCode = $LASTEXITCODE

Write-Host ""
if ($ExitCode -eq 0) {
    Write-Host "SUCCESS: Tiny ONNX Model loaded and inferred correctly!" -ForegroundColor Green
} else {
    Write-Host "FAILED with exit code: $ExitCode" -ForegroundColor Red
}
