$ErrorActionPreference = "Stop"

$RepoRoot     = "C:\Users\hp\NeuroAster-Next"
$AstLibPath   = Join-Path $RepoRoot "stdlib\onnx_runtime.ast"
$BridgeSrc    = Join-Path $RepoRoot "stdlib\ort_bridge.c"
$BridgeA      = Join-Path $RepoRoot "stdlib\libort_bridge.a"
$AstCompiler  = Join-Path $RepoRoot "target\release\asterc.exe"
$OrtIncDir    = "C:\onnxruntime_nuget\build\native\include"
$OrtLibDir    = "C:\onnxruntime_nuget\runtimes\win-x64\native"
$OrtDll       = Join-Path $OrtLibDir "onnxruntime.dll"
$OrtImportLib = Join-Path $OrtLibDir "onnxruntime.lib"
$PythonExe    = "C:\msys64\ucrt64\bin\python.exe"
$Cc           = if (Get-Command clang -ErrorAction SilentlyContinue) { "clang" } else { "C:\msys64\ucrt64\bin\gcc.exe" }
$Ar           = if (Get-Command llvm-ar -ErrorAction SilentlyContinue) { "llvm-ar" } else { "C:\msys64\ucrt64\bin\ar.exe" }

$SuiteDir     = Join-Path $env:TEMP "neuroaster_onnx_suite"
New-Item -ItemType Directory -Path $SuiteDir -Force | Out-Null

# 1. Ensure libort_bridge.a is built from stdlib\ort_bridge.c
$BridgeObj = Join-Path $SuiteDir "ort_bridge.o"
& $Cc -O2 -Wall -Wextra -I"$OrtIncDir" -c "$BridgeSrc" -o "$BridgeObj"
if ($LASTEXITCODE -ne 0) { throw "Failed to compile ort_bridge.c" }
& $Ar rcs "$BridgeA" "$BridgeObj"
if ($LASTEXITCODE -ne 0) { throw "Failed to archive libort_bridge.a" }

# 2. Generate ONNX test models: many_io_model.onnx & llm_token_model.onnx
$GenModelsPy = Join-Path $SuiteDir "gen_suite_models.py"
$ManyModel   = Join-Path $SuiteDir "many_io_model.onnx"
$LlmModel    = Join-Path $SuiteDir "llm_token_model.onnx"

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
  'def type_tensor(elem_type, dims):',
  '    shape = b"".join(f_bytes(1, f_varint(1, d)) for d in dims)',
  '    return f_bytes(1, f_varint(1, elem_type) + f_bytes(2, shape))',
  'def val_info(name, elem_type, dims): return f_bytes(1, name) + f_bytes(2, type_tensor(elem_type, dims))',
  'def attr_int(name, val): return f_bytes(1, name) + f_varint(3, val) + f_varint(20, 2)',
  'def node(op, ins, outs, attrs=b""):',
  '    out = b""',
  '    for x in ins: out += f_bytes(1, x)',
  '    for y in outs: out += f_bytes(2, y)',
  '    out += f_bytes(4, op)',
  '    if attrs: out += f_bytes(5, attrs)',
  '    return out',
  'def write_many_io(path):',
  '    W_a = [2.0, -1.0, 0.5, 3.0]',
  '    b_a = [1.0, 2.0]',
  '    n1 = node("MatMul", ["x_a", "W_a"], ["mm_a"])',
  '    n2 = node("Add", ["mm_a", "b_a"], ["y_a"])',
  '    n3 = node("Add", ["x_b", "x_b"], ["y_b"])',
  '    g = (f_bytes(1, n1) + f_bytes(1, n2) + f_bytes(1, n3)',
  '         + f_bytes(2, "many_io_graph")',
  '         + f_bytes(5, t_float("W_a", [2, 2], W_a))',
  '         + f_bytes(5, t_float("b_a", [2], b_a))',
  '         + f_bytes(11, val_info("x_a", 1, [1, 2]))',
  '         + f_bytes(11, val_info("x_b", 1, [1, 2]))',
  '         + f_bytes(12, val_info("y_a", 1, [1, 2]))',
  '         + f_bytes(12, val_info("y_b", 1, [1, 2])))',
  '    m = f_varint(1, 7) + f_bytes(2, "NeuroAsterManyIO") + f_bytes(7, g) + f_bytes(8, f_varint(2, 13))',
  '    open(path, "wb").write(m)',
  'def write_llm_io(path):',
  '    W_vocab = [1.0, 2.0, 0.5, -1.0, 2.0, 0.5]',
  '    n1 = node("Add", ["input_ids", "attention_mask"], ["token_sum"])',
  '    n2 = node("Cast", ["token_sum"], ["masked_f32"], attr_int("to", 1))',
  '    n3 = node("MatMul", ["masked_f32", "W_vocab"], ["logits"])',
  '    g = (f_bytes(1, n1) + f_bytes(1, n2) + f_bytes(1, n3)',
  '         + f_bytes(2, "llm_token_graph")',
  '         + f_bytes(5, t_float("W_vocab", [3, 2], W_vocab))',
  '         + f_bytes(11, val_info("input_ids", 7, [1, 3]))',
  '         + f_bytes(11, val_info("attention_mask", 7, [1, 3]))',
  '         + f_bytes(12, val_info("logits", 1, [1, 2]))',
  '         + f_bytes(12, val_info("token_sum", 7, [1, 3])))',
  '    m = f_varint(1, 7) + f_bytes(2, "NeuroAsterLLM") + f_bytes(7, g) + f_bytes(8, f_varint(2, 13))',
  '    open(path, "wb").write(m)',
  'write_many_io(sys.argv[1])',
  'write_llm_io(sys.argv[2])',
  'print("MODELS_READY")'
) | Set-Content -Path $GenModelsPy -Encoding UTF8

& "$PythonExe" "$GenModelsPy" "$ManyModel" "$LlmModel"
if ($LASTEXITCODE -ne 0) { throw "Model generation failed" }

# 3. Compose combined Aster test program covering many-IO f32, LLM i64->f32, and many-IO i64
$rawAst = Get-Content -Path $AstLibPath -Raw
$mainIdx = $rawAst.IndexOf("fn main()")
if ($mainIdx -ge 0) {
    $libPart = $rawAst.Substring(0, $mainIdx)
} else {
    $libPart = $rawAst
}

$manyEsc = $ManyModel.Replace("\", "\\")
$llmEsc  = $LlmModel.Replace("\", "\\")

$suiteMain = @"
fn main() -> int {
    let mut sess_many = onnx_load_model("$manyEsc", 1);
    if !sess_many.is_valid() {
        print_int(-101);
        return -101;
    }

    let mut inp_a: [float; 2] = [1.0, 2.0];
    let mut inp_b: [float; 2] = [3.0, 4.0];
    let mut in_ptrs_f32: [*float; 2] = [&mut inp_a[0], &mut inp_b[0]];
    let mut in_names_f32: [string; 2] = ["x_a", "x_b"];
    let mut shapes_f32: [int; 4] = [1, 2, 1, 2];
    let mut ndims_f32: [int; 2] = [2, 2];
    let mut counts_f32: [int; 2] = [2, 2];

    let mut out_a: *float = aster_vec_alloc_f64(2, 8);
    let mut out_b: *float = aster_vec_alloc_f64(2, 8);
    let mut out_ptrs_f32: [*float; 2] = [out_a, out_b];
    let mut out_names_f32: [string; 2] = ["y_a", "y_b"];
    let mut out_counts_f32: [int; 2] = [2, 2];

    let st_many = onnx_infer_many_f32_into(
        &sess_many,
        2,
        &mut in_names_f32[0],
        &mut in_ptrs_f32[0],
        &shapes_f32[0],
        &ndims_f32[0],
        &counts_f32[0],
        2,
        &mut out_names_f32[0],
        &mut out_ptrs_f32[0],
        &out_counts_f32[0]
    );

    print_int(st_many);
    print_float(out_a[0]);
    print_float(out_a[1]);
    print_float(out_b[0]);
    print_float(out_b[1]);

    aster_vec_free_f64(out_a);
    aster_vec_free_f64(out_b);
    sess_many.close();

    let mut sess_llm = onnx_load_model("$llmEsc", 1);
    if !sess_llm.is_valid() {
        print_int(-102);
        return -102;
    }

    let mut input_ids: [int; 3] = [10, 20, 30];
    let mut attention_mask: [int; 3] = [1, 1, 0];
    let mut in_ptrs_i64: [*int; 2] = [&mut input_ids[0], &mut attention_mask[0]];
    let mut in_names_i64: [string; 2] = ["input_ids", "attention_mask"];
    let mut shapes_i64: [int; 4] = [1, 3, 1, 3];
    let mut ndims_i64: [int; 2] = [2, 2];
    let mut counts_i64: [int; 2] = [3, 3];

    let mut logits: *float = aster_vec_alloc_f64(2, 8);
    let mut out_ptrs_logits: [*float; 1] = [logits];
    let mut out_names_logits: [string; 1] = ["logits"];
    let mut out_counts_logits: [int; 1] = [2];

    let st_llm = onnx_infer_i64_to_f32_into(
        &sess_llm,
        2,
        &mut in_names_i64[0],
        &mut in_ptrs_i64[0],
        &shapes_i64[0],
        &ndims_i64[0],
        &counts_i64[0],
        1,
        &mut out_names_logits[0],
        &mut out_ptrs_logits[0],
        &out_counts_logits[0]
    );

    let mut token_sum: [int; 3] = [0, 0, 0];
    let mut out_ptrs_i64: [*int; 1] = [&mut token_sum[0]];
    let mut out_names_i64: [string; 1] = ["token_sum"];
    let mut out_counts_i64: [int; 1] = [3];

    let st_i64 = onnx_infer_many_i64_into(
        &sess_llm,
        2,
        &mut in_names_i64[0],
        &mut in_ptrs_i64[0],
        &shapes_i64[0],
        &ndims_i64[0],
        &counts_i64[0],
        1,
        &mut out_names_i64[0],
        &mut out_ptrs_i64[0],
        &out_counts_i64[0]
    );

    print_int(st_llm);
    print_float(logits[0]);
    print_float(logits[1]);
    print_int(st_i64);
    print_int(token_sum[0]);
    print_int(token_sum[1]);
    print_int(token_sum[2]);

    aster_vec_free_f64(logits);
    sess_llm.close();
    return st_many + st_llm + st_i64;
}
"@

$SuiteAst    = Join-Path $SuiteDir "suite_app.ast"
$SuiteC      = Join-Path $SuiteDir "suite_app.c"
$SuiteExe    = Join-Path $SuiteDir "suite_app.exe"

($libPart + $suiteMain) | Out-File -FilePath $SuiteAst -Encoding UTF8
& "$AstCompiler" "$SuiteAst" -o "$SuiteC"
if ($LASTEXITCODE -ne 0) { throw "asterc failed on test suite" }

$LinkLibs = if (Test-Path $OrtImportLib) { @("$BridgeA", "$OrtImportLib") } else { @("$BridgeA", "$OrtDll") }
Copy-Item "$OrtDll" (Join-Path $SuiteDir "onnxruntime.dll") -Force

& $Cc -O2 -Wno-incompatible-pointer-types -I"$OrtIncDir" "$SuiteC" @LinkLibs -lm -o "$SuiteExe"
if ($LASTEXITCODE -ne 0) { throw "C compilation failed on test suite" }

$env:PATH = "$SuiteDir;C:\msys64\ucrt64\bin;$env:PATH"
& "$SuiteExe"
if ($LASTEXITCODE -ne 0) { throw "Suite execution failed with exit code $LASTEXITCODE" }
Write-Host "ALL ONNX SUITE TESTS PASSED" -ForegroundColor Green
