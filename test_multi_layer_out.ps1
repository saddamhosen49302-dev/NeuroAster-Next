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

$BuildDir     = Join-Path $env:TEMP "neuroaster_multi_test"
$MultiAst     = Join-Path $BuildDir "multi_app.ast"
$GeneratedC   = Join-Path $BuildDir "multi_app.c"
$TargetExe    = Join-Path $BuildDir "multi_app.exe"
$ModelPath    = Join-Path $env:TEMP "multi_io_model.onnx"
$GenScriptPy  = Join-Path $env:TEMP "build_multi_io_model.py"
$PythonExe    = "C:\msys64\ucrt64\bin\python.exe"

New-Item -ItemType Directory -Path $BuildDir -Force | Out-Null

Write-Host "=== [1/4] Building Multi-Layer + Multi-Output ONNX Model ===" -ForegroundColor Cyan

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
  'def node(op, ins, outs, attrs=b""):',
  '    out = b""',
  '    for x in ins: out += f_bytes(1, x)',
  '    for y in outs: out += f_bytes(2, y)',
  '    out += f_bytes(4, op)',
  '    if attrs: out += attrs',
  '    return out',
  'def attr_ints(name, vals):',
  '    # AttributeProto: name(1)=string, ints(7)=repeated int64, type(20)=INTS(7)',
  '    payload = f_bytes(1, name)',
  '    for v in vals: payload += f_varint(7, v)',
  '    payload += f_varint(20, 7)',
  '    return f_bytes(5, payload)',
  'def attr_int(name, val):',
  '    # AttributeProto: name(1)=string, i(3)=int64, type(20)=INT(2)',
  '    payload = f_bytes(1, name) + f_varint(3, val) + f_varint(20, 2)',
  '    return f_bytes(5, payload)',
  'W1 = [1.0, -2.0, 0.5, 0.5, 1.0, -1.0]',
  'b1 = [0.0, 0.5, 1.0]',
  'W2 = [1.0, 0.0, 0.0, 2.0, 1.0, -1.0]',
  'b2 = [0.5, -0.5]',
  'n1 = node("MatMul", ["input", "W1"], ["mm1"])',
  'n2 = node("Add", ["mm1", "b1"], ["h_pre"])',
  'n3 = node("Relu", ["h_pre"], ["h"])',
  'n4 = node("MatMul", ["h", "W2"], ["mm2"])',
  'n5 = node("Add", ["mm2", "b2"], ["y1"])',
  'n6 = node("ReduceMean", ["h"], ["y2"], attr_ints("axes", [1]) + attr_int("keepdims", 1))',
  'g = (f_bytes(1, n1) + f_bytes(1, n2) + f_bytes(1, n3) + f_bytes(1, n4) + f_bytes(1, n5) + f_bytes(1, n6)',
  '     + f_bytes(2, "multi_layer_multi_out")',
  '     + f_bytes(5, t_float("W1", [2, 3], W1))',
  '     + f_bytes(5, t_float("b1", [3], b1))',
  '     + f_bytes(5, t_float("W2", [3, 2], W2))',
  '     + f_bytes(5, t_float("b2", [2], b2))',
  '     + f_bytes(11, val_info("input", [1, 2]))',
  '     + f_bytes(12, val_info("y1", [1, 2]))',
  '     + f_bytes(12, val_info("y2", [1, 1])))',
  'm = f_varint(1, 7) + f_bytes(2, "NeuroAsterMultiIO") + f_bytes(7, g) + f_bytes(8, f_varint(2, 13))',
  'with open(sys.argv[1], "wb") as f:',
  '    f.write(m)',
  'print("WROTE_MULTI_MODEL", len(m))'
) | Set-Content -Path $GenScriptPy -Encoding UTF8

& "$PythonExe" "$GenScriptPy" "$ModelPath"
if ($LASTEXITCODE -ne 0) { throw "Multi-IO ONNX model generation failed" }

Write-Host "=== [2/4] Generating Aster Program for Multi-Output Inference ===" -ForegroundColor Cyan

$rawAst = Get-Content -Path $AstSource -Raw
$mainIndex = $rawAst.IndexOf("fn main()")
$libPart = $rawAst.Substring(0, $mainIndex)

$multiMain = @"
extern "C" {
    fn aster_ort_run_multi_f32(
        handle: int,
        input_name: *char,
        input_data: *float,
        input_shape: *int,
        input_ndim: int,
        input_elem_count: int,
        out_name_0: *char,
        out_data_0: *float,
        out_count_0: int,
        out_name_1: *char,
        out_data_1: *float,
        out_count_1: int
    ) -> int;
}

fn main() -> int {
    let mut sess = onnx_load_model("C:\\Users\\hp\\AppData\\Local\\Temp\\multi_io_model.onnx", 1);
    if sess.is_valid() {
        let mut shape: [int; 2] = [1, 2];
        let mut inp: [float; 2] = [1.0, 2.0];
        let mut y1_buf: *float = aster_vec_alloc_f64(2, 8);
        let mut y2_buf: *float = aster_vec_alloc_f64(1, 8);

        let status = aster_ort_run_multi_f32(
            sess.handle,
            "input",
            &mut inp[0],
            &shape[0],
            2,
            2,
            "y1",
            y1_buf,
            2,
            "y2",
            y2_buf,
            1
        );

        print_int(status);
        if status == 0 {
            print_float(y1_buf[0]);
            print_float(y1_buf[1]);
            print_float(y2_buf[0]);
        }

        aster_vec_free_f64(y1_buf);
        aster_vec_free_f64(y2_buf);
        sess.close();
        return status;
    } else {
        print_int(-999);
        return -999;
    }
}
"@

($libPart + $multiMain) | Out-File -FilePath $MultiAst -Encoding UTF8

Write-Host "=== [3/4] Compiling AST -> C -> Native Binary ===" -ForegroundColor Cyan
& "$AstCompiler" "$MultiAst" -o "$GeneratedC"
if ($LASTEXITCODE -ne 0) { throw "asterc failed" }

$Cc = if (Get-Command clang -ErrorAction SilentlyContinue) { "clang" } else { "C:\msys64\ucrt64\bin\gcc.exe" }
$LinkLibs = if (Test-Path $OrtImportLib) { @("$OrtBridgeA", "$OrtImportLib") } else { @("$OrtBridgeA", "$OrtDll") }
Copy-Item "$OrtDll" (Join-Path $BuildDir "onnxruntime.dll") -Force

& $Cc -O2 -I"$OrtIncDir" "$GeneratedC" @LinkLibs -lm -o "$TargetExe"
if ($LASTEXITCODE -ne 0) { throw "C compilation failed" }

Write-Host "=== [4/4] Running Multi-Layer + Multi-Output Inference ===" -ForegroundColor Cyan
$env:PATH = "$BuildDir;C:\msys64\ucrt64\bin;$env:PATH"
& "$TargetExe"
$ExitCode = $LASTEXITCODE

if ($ExitCode -eq 0) {
    Write-Host "SUCCESS: Multi-layer & multi-output ONNX inference verified!" -ForegroundColor Green
} else {
    Write-Host "FAILED with exit code: $ExitCode" -ForegroundColor Red
}
