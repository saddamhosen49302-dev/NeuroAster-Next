param(
[string]$RepoRoot = "C:\Users\hp\NeuroAster-Next",
[string[]]$Backends = @("host", "wasm", "avr", "plc-st", "verilog", "llvm"),
[int]$Iterations = 5,
[int]$SlowThresholdMs = 200,
[int]$AvrSlowThresholdMs = 5000,
[string]$OutCsv = "docs\bench_param_latest.csv",
[string]$OutReport = "docs\BENCHMARK_PARAM_REPORT.md"
)

$ErrorActionPreference = "Continue"

Push-Location $RepoRoot
try {
$asterc = Join-Path $RepoRoot "target\release\asterc.exe"
if (-not (Test-Path $asterc)) {
    Write-Host "[BUILD] asterc.exe not found, building release..." -ForegroundColor Yellow
    cargo build --release -p asterc
}

$results = New-Object System.Collections.Generic.List[object]
$problems = New-Object System.Collections.Generic.List[string]

$sampleFiles = Get-ChildItem -Path (Join-Path $RepoRoot "bench") -Filter "*.ast" |
    Where-Object { $_.Name -match "^(arith_mix|fib35|snn_lif_sim|nn_mlp_onnx|cnn_conv2d_f32|cnn_conv2d_int8)\.ast$" }

if (@($sampleFiles).Count -eq 0) {
    $sampleFiles = Get-ChildItem -Path (Join-Path $RepoRoot "bench") -Filter "*.ast" | Select-Object -First 5
}

$tmpDir = Join-Path $RepoRoot "bench\_param_run"
New-Item -ItemType Directory -Force -Path $tmpDir | Out-Null

foreach ($file in $sampleFiles) {
    foreach ($backend in $Backends) {
        $timesMs = New-Object System.Collections.Generic.List[double]
        $status = "PASS"
        $lastErr = ""
        $baseOut = Join-Path $tmpDir ($file.BaseName + "_" + $backend)
        $outFile = $baseOut + ".out"

        # 1 warmup run (not included in measured iterations)
        $null = & $asterc $file.FullName --target $backend -o $outFile 2>&1

        for ($i = 1; $i -le $Iterations; $i++) {
            $sw = [System.Diagnostics.Stopwatch]::StartNew()
            $procOutput = & $asterc $file.FullName --target $backend -o $outFile 2>&1
            $exitCode = $LASTEXITCODE
            $sw.Stop()

            $timesMs.Add([math]::Round($sw.Elapsed.TotalMilliseconds, 2))

            if ($exitCode -ne 0) {
                $status = "FAIL"
                $lastErr = ($procOutput | Out-String).Trim()
                break
            }

            $produced = @(Get-ChildItem -Path ($baseOut + "*") -File -ErrorAction SilentlyContinue | Where-Object { $_.Length -gt 0 })
            if (@($produced).Count -eq 0) {
                $status = "EMPTY_OUT"
                $lastErr = "No non-empty output artifacts found matching $baseOut*"
                break
            }
        }

        $sorted = @($timesMs | Sort-Object)
        $cnt = $sorted.Count
        $medianMs = if ($cnt -gt 0) { $sorted[[math]::Floor($cnt / 2)] } else { -1 }
        $maxMs = if ($cnt -gt 0) { $sorted[$cnt - 1] } else { -1 }

        $cleanErr = ($lastErr -replace "`r?`n", " ") -replace "\s+", " "
        if ($status -ne "PASS") {
            $problems.Add("[$status] $($file.Name) | backend=$backend | $cleanErr")
        $effThreshold = if ($backend -eq 'avr') { $AvrSlowThresholdMs } else { $SlowThresholdMs }
        } elseif ($medianMs -gt $effThreshold) {
            $problems.Add("[SLOW > ${effThreshold}ms] $($file.Name) | backend=$backend | median=${medianMs}ms max=${maxMs}ms")
        }

        $results.Add([PSCustomObject]@{
            File       = $file.Name
            Backend    = $backend
            Iterations = $Iterations
            MedianMs   = $medianMs
            MaxMs      = $maxMs
            Status     = $status
            Detail     = $cleanErr
        })
    }
}

$csvFullPath = Join-Path $RepoRoot $OutCsv
$results | Export-Csv -Path $csvFullPath -NoTypeInformation -Encoding UTF8

$md = New-Object System.Collections.Generic.List[string]
$md.Add("# Parameterized Benchmark & Issue Diagnostic Report")
$md.Add("")
$md.Add("- **Timestamp:** $(Get-Date -Format 'yyyy-MM-dd HH:mm:ss')")
$md.Add("- **Backends Tested:** $($Backends -join ', ')")
$md.Add("- **Iterations / Sample:** $Iterations (after 1 warmup)")
$md.Add("- **Slow Threshold:** ${SlowThresholdMs} ms")
$md.Add("")
$md.Add("## 1. Detected Issues & Root Causes")
if ($problems.Count -eq 0) {
    $md.Add("- No failures or slow spots detected above ${SlowThresholdMs} ms.")
} else {
    foreach ($p in $problems) {
        $md.Add("- $p")
    }
}
$md.Add("")
$md.Add("## 2. Results Matrix")
$md.Add("| File | Backend | Median (ms) | Max (ms) | Status | Detail |")
$md.Add("| :--- | :--- | :---: | :---: | :--- | :--- |")
foreach ($r in $results) {
    $note = if ($r.Detail.Length -gt 90) { $r.Detail.Substring(0, 90) + "..." } else { $r.Detail }
    $md.Add("| $($r.File) | $($r.Backend) | $($r.MedianMs) | $($r.MaxMs) | **$($r.Status)** | $note |")
}

$reportFullPath = Join-Path $RepoRoot $OutReport
$md | Set-Content -Path $reportFullPath -Encoding UTF8

Write-Host "`n=== DETECTED ISSUES ===" -ForegroundColor Cyan
if ($problems.Count -eq 0) {
    Write-Host "None! All tested parameter combinations passed within threshold." -ForegroundColor Green
} else {
    $problems | ForEach-Object { Write-Host $_ -ForegroundColor Red }
}

Write-Host "`nCSV saved:    $csvFullPath"
Write-Host "Report saved: $reportFullPath"
}
finally {
Pop-Location
}

