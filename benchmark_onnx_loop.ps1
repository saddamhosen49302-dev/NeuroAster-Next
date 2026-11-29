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

$BuildDir     = Join-Path $env:TEMP "neuroaster_onnx_bench"
$BenchAst     = Join-Path $BuildDir "bench_loop.ast"
$GeneratedC   = Join-Path $BuildDir "bench_loop.c"
$TargetExe    = Join-Path $BuildDir "bench_loop.exe"
$ModelPath    = Join-Path $env:TEMP "linear_model.onnx"
$LoopCount    = 10000

New-Item -ItemType Directory -Path $BuildDir -Force | Out-Null

# নিশ্চিত করা যে linear_model.onnx ও libort_bridge.a প্রস্তুত আছে
if (-not (Test-Path $ModelPath) -or -not (Test-Path $OrtBridgeA)) {
    powershell -ExecutionPolicy Bypass -File (Join-Path $ProjectRoot "run_onnx_pipeline.ps1") | Out-Null
}

# মূল onnx_runtime.ast থেকে মূল main() বাদ দিয়ে ১০,০০০ লুপের main() যুক্ত করা
$rawAst = Get-Content -Path $AstSource -Raw
$mainIndex = $rawAst.IndexOf("fn main()")
if ($mainIndex -lt 0) {
    throw "Could not find 'fn main()' in $AstSource"
}
$libPart = $rawAst.Substring(0, $mainIndex)

$benchMain = @"
fn main() -> int {
    let mut sess = onnx_load_model("C:\\Users\\hp\\AppData\\Local\\Temp\\linear_model.onnx", 1);
    if sess.is_valid() {
        let mut shape: [int; 2] = [1, 4];
        let mut inp: [float; 4] = [1.0, 2.0, 3.0, 4.0];

        // Warmup: 100 iterations
        let mut w: int = 0;
        while w < 100 {
            let wp = onnx_infer_f32(&sess, "input", &mut inp[0], &shape[0], 2, 4, "output", 2);
            aster_vec_free_f64(wp);
            w = w + 1;
        }

        // Measured: $LoopCount iterations
        let mut i: int = 0;
        let mut checksum: float = 0.0;
        while i < $LoopCount {
            let out_ptr = onnx_infer_f32(&sess, "input", &mut inp[0], &shape[0], 2, 4, "output", 2);
            checksum = checksum + out_ptr[0] + out_ptr[1];
            aster_vec_free_f64(out_ptr);
            i = i + 1;
        }

        print_float(checksum);
        sess.close();
        return 0;
    } else {
        print_int(-999);
        return -999;
    }
}
"@

($libPart + $benchMain) | Out-File -FilePath $BenchAst -Encoding UTF8

$Cc = if (Get-Command clang -ErrorAction SilentlyContinue) { "clang" } else { "C:\msys64\ucrt64\bin\gcc.exe" }
$LinkLibs = if (Test-Path $OrtImportLib) { @("$OrtBridgeA", "$OrtImportLib") } else { @("$OrtBridgeA", "$OrtDll") }
Copy-Item "$OrtDll" (Join-Path $BuildDir "onnxruntime.dll") -Force

Write-Host "=== Compiling 10,000-Iteration Micro-Benchmark ===" -ForegroundColor Cyan
& "$AstCompiler" "$BenchAst" -o "$GeneratedC"
if ($LASTEXITCODE -ne 0) { throw "asterc failed with exit code $LASTEXITCODE" }

& $Cc -O2 -I"$OrtIncDir" "$GeneratedC" @LinkLibs -lm -o "$TargetExe"
if ($LASTEXITCODE -ne 0) { throw "C link failed with exit code $LASTEXITCODE" }

Write-Host "=== Running Persistent Session + $LoopCount Inferences ===" -ForegroundColor Cyan
$env:PATH = "$BuildDir;C:\msys64\ucrt64\bin;$env:PATH"

$swTotal = [System.Diagnostics.Stopwatch]::StartNew()
$output = & "$TargetExe"
$swTotal.Stop()

if ($LASTEXITCODE -ne 0) { throw "Benchmark binary failed with exit code $LASTEXITCODE" }

$totalMs = $swTotal.Elapsed.TotalMilliseconds
$avgUs   = ($totalMs * 1000.0) / $LoopCount
$ips     = [Math]::Round($LoopCount / ($totalMs / 1000.0), 2)

Write-Host ""
Write-Host "--- Pure Inference Loop Results ($LoopCount iterations) ---" -ForegroundColor Green
Write-Host ("Checksum Output         : {0}" -f ($output -join ", "))
Write-Host ("Total Wall Time         : {0:N2} ms (includes 1x session load + 100 warmup)" -f $totalMs)
Write-Host ("Effective Avg Latency   : {0:N2} us / inference ({1:N4} ms)" -f $avgUs, ($avgUs / 1000.0))
Write-Host ("Inference Throughput    : {0:N2} inferences/sec" -f $ips)
