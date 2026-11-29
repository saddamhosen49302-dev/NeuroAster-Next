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
$GeneratedC   = Join-Path $BuildDir "bench_app.c"
$TargetExe    = Join-Path $BuildDir "bench_app.exe"
$ModelPath    = Join-Path $env:TEMP "linear_model.onnx"
$Iterations   = 20

New-Item -ItemType Directory -Path $BuildDir -Force | Out-Null

# নিশ্চিত করা যে linear_model.onnx প্রস্তুত আছে
if (-not (Test-Path $ModelPath)) {
    powershell -ExecutionPolicy Bypass -File (Join-Path $ProjectRoot "run_onnx_pipeline.ps1") | Out-Null
}

$Cc = if (Get-Command clang -ErrorAction SilentlyContinue) { "clang" } else { "C:\msys64\ucrt64\bin\gcc.exe" }
$Ar = if (Get-Command llvm-ar -ErrorAction SilentlyContinue) { "llvm-ar" } else { "C:\msys64\ucrt64\bin\ar.exe" }
$LinkLibs = if (Test-Path $OrtImportLib) { @("$OrtBridgeA", "$OrtImportLib") } else { @("$OrtBridgeA", "$OrtDll") }
Copy-Item "$OrtDll" (Join-Path $BuildDir "onnxruntime.dll") -Force

Write-Host "=== NeuroAster ONNX Runtime Benchmark ===" -ForegroundColor Cyan

# ১. C Bridge কম্পাইলেশন বেঞ্চমার্ক
$swBridge = [System.Diagnostics.Stopwatch]::StartNew()
$BridgeObj = Join-Path $BuildDir "ort_bridge.o"
& $Cc -O2 -I"$OrtIncDir" -c "$OrtBridgeC" -o "$BridgeObj"
& $Ar rcs "$OrtBridgeA" "$BridgeObj"
$swBridge.Stop()

# ২. asterc (AST -> C) কম্পাইলেশন বেঞ্চমার্ক
$swAstc = [System.Diagnostics.Stopwatch]::StartNew()
& "$AstCompiler" "$AstSource" -o "$GeneratedC"
$swAstc.Stop()

# ৩. Native C Link বেঞ্চমার্ক
$swLink = [System.Diagnostics.Stopwatch]::StartNew()
& $Cc -O2 -I"$OrtIncDir" "$GeneratedC" @LinkLibs -lm -o "$TargetExe"
$swLink.Stop()

# ৪. End-to-End ONNX Inference রানটাইম বেঞ্চমার্ক (Warmup + N Iterations)
$env:PATH = "$BuildDir;C:\msys64\ucrt64\bin;$env:PATH"
& "$TargetExe" | Out-Null # Warmup run

$latencies = @()
for ($i = 1; $i -le $Iterations; $i++) {
    $swRun = [System.Diagnostics.Stopwatch]::StartNew()
    & "$TargetExe" | Out-Null
    $swRun.Stop()
    if ($LASTEXITCODE -ne 0) { throw "Inference failed on iteration $i" }
    $latencies += $swRun.Elapsed.TotalMilliseconds
}

$avgMs = ($latencies | Measure-Object -Average).Average
$minMs = ($latencies | Measure-Object -Minimum).Minimum
$maxMs = ($latencies | Measure-Object -Maximum).Maximum
$throughput = [Math]::Round(1000.0 / $avgMs, 2)

Write-Host ""
Write-Host "--- Compilation & Build Timings ---" -ForegroundColor Yellow
Write-Host ("1. ort_bridge.c -> .a   : {0:N2} ms" -f $swBridge.Elapsed.TotalMilliseconds)
Write-Host ("2. asterc (AST -> C)    : {0:N2} ms" -f $swAstc.Elapsed.TotalMilliseconds)
Write-Host ("3. Native Link (.exe)   : {0:N2} ms" -f $swLink.Elapsed.TotalMilliseconds)

Write-Host ""
Write-Host "--- Runtime Inference ($Iterations runs, Session Init + Inference + Cleanup) ---" -ForegroundColor Green
Write-Host ("Min Latency             : {0:N2} ms" -f $minMs)
Write-Host ("Avg Latency             : {0:N2} ms" -f $avgMs)
Write-Host ("Max Latency             : {0:N2} ms" -f $maxMs)
Write-Host ("Process Throughput      : {0:N2} runs/sec" -f $throughput)
