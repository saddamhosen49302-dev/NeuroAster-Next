$ErrorActionPreference = "SilentlyContinue"
Set-Location "C:\Users\hp\NeuroAster-Next"

Write-Host ""
Write-Host "╔══════════════════════════════════════════════════════════╗" -ForegroundColor Cyan
Write-Host "║     ASTER BENCH v2 — 5-RUN MIN (noise-filtered)        ║" -ForegroundColor Cyan
Write-Host "╚══════════════════════════════════════════════════════════╝" -ForegroundColor Cyan
Write-Host ""

# Build
Write-Host "Building asterc..." -ForegroundColor DarkGray
cargo build --release -p asterc 2>&1 | Out-Null
if (-not (Test-Path .\target\release\asterc.exe)) {
    Write-Host "asterc build FAILED" -ForegroundColor Red; return
}
Write-Host "asterc ready" -ForegroundColor Green

# Proper measurement: 5 runs, drop first, min of remaining 4
function Measure-Min($exe) {
    if (-not (Test-Path $exe)) { return -1 }
    $times = @()
    for ($i = 0; $i -lt 5; $i++) {
        $sw = [Diagnostics.Stopwatch]::StartNew()
        & $exe 2>&1 | Out-Null
        $sw.Stop()
        $times += $sw.Elapsed.TotalMilliseconds
    }
    # Drop first (cold), min of last 4
    return ($times[1..4] | Measure-Object -Minimum).Minimum
}

# Get all bench files
$allBenches = @(Get-ChildItem .\bench -Filter "*.ast" | ForEach-Object { $_.BaseName } | Sort-Object)
Write-Host "Found $($allBenches.Count) benchmarks" -ForegroundColor DarkGray
Write-Host ""

$results = @()
$failList = @()
$i = 0

foreach ($b in $allBenches) {
    $i++
    if ($i % 10 -eq 0) { Write-Host "  [$i/$($allBenches.Count)] $b..." -ForegroundColor DarkGray }
    
    $astFile = ".\bench\$b.ast"
    $aC = ".\bench\${b}_a.c"
    $aE = ".\bench\${b}_a.exe"
    $cE = ".\bench\${b}_c.exe"
    $rE = ".\bench\${b}_r.exe"
    
    # Compile Aster
    if (-not (Test-Path $aE)) {
        & .\target\release\asterc.exe $astFile -o $aC 2>$null | Out-Null
        if ($LASTEXITCODE -ne 0) { $failList += $b; continue }
        cmd /c "gcc `"$aC`" -o `"$aE`" -O2 2>NUL"
        if ($LASTEXITCODE -ne 0) { $failList += $b; continue }
    }
    
    # Compile C reference
    if (-not (Test-Path $cE) -and (Test-Path ".\bench\${b}_c.c")) {
        cmd /c "gcc .\bench\${b}_c.c -o `"$cE`" -O2 2>NUL"
    }
    
    # Compile Rust reference
    if (-not (Test-Path $rE) -and (Test-Path ".\bench\${b}_r.rs")) {
        cmd /c "rustc -C opt-level=3 .\bench\${b}_r.rs -o `"$rE`" 2>NUL"
    }
    
    $ta = Measure-Min $aE
    $tc = Measure-Min $cE
    $tr = Measure-Min $rE
    
    if ($ta -lt 0 -or $tc -lt 0) { $failList += $b; continue }
    
    $ratio = if ($tc -gt 0) { $ta / $tc } else { 0 }
    $ratioR = if ($tr -gt 0) { $ta / $tr } else { 0 }
    
    $results += [PSCustomObject]@{
        Name = $b
        AsterMs = [math]::Round($ta, 3)
        CMs = [math]::Round($tc, 3)
        RustMs = [math]::Round($tr, 3)
        AoC = [math]::Round($ratio, 3)
        AoR = [math]::Round($ratioR, 3)
    }
}

Write-Host ""
Write-Host "Measured: $($results.Count) / $($allBenches.Count)" -ForegroundColor Cyan
if ($failList.Count -gt 0) {
    Write-Host "Skipped: $($failList -join ', ')" -ForegroundColor Yellow
}
Write-Host ""

# Aggregate
$totA = ($results | Measure-Object AsterMs -Sum).Sum
$totC = ($results | Measure-Object CMs -Sum).Sum
$totR = ($results | Measure-Object RustMs -Sum).Sum

$faster = @($results | Where-Object { $_.AoC -lt 0.95 }).Count
$parity = @($results | Where-Object { $_.AoC -ge 0.95 -and $_.AoC -lt 1.10 }).Count
$slower = @($results | Where-Object { $_.AoC -ge 1.10 }).Count

# Summary
Write-Host "╔══════════════════════════════════════════════════════════╗" -ForegroundColor Magenta
Write-Host "║              EXECUTIVE SUMMARY                          ║" -ForegroundColor Magenta
Write-Host "╚══════════════════════════════════════════════════════════╝" -ForegroundColor Magenta
Write-Host ""
Write-Host ("  Benchmarks            : {0}" -f $results.Count)
Write-Host ("  Total Aster           : {0,10:N1} ms" -f $totA)
Write-Host ("  Total C               : {0,10:N1} ms" -f $totC)
Write-Host ("  Total Rust            : {0,10:N1} ms" -f $totR)
Write-Host ""

$aggAC = if ($totC -gt 0) { $totA / $totC } else { 0 }
$aggAR = if ($totR -gt 0) { $totA / $totR } else { 0 }

$colorAC = if ($aggAC -lt 0.95) { "Green" } elseif ($aggAC -lt 1.10) { "Yellow" } else { "Red" }
Write-Host ("  Aggregate Aster/C     : {0:N3}x" -f $aggAC) -ForegroundColor $colorAC
Write-Host ("  Aggregate Aster/Rust  : {0:N3}x" -f $aggAR)
Write-Host ""

Write-Host ("  Faster than C  (<0.95x)    : {0}" -f $faster) -ForegroundColor Green
Write-Host ("  Parity with C  (0.95-1.10x): {0}" -f $parity) -ForegroundColor Yellow
Write-Host ("  Slower than C  (>1.10x)    : {0}" -f $slower) -ForegroundColor Red
Write-Host ""

# Top 10 best and worst
Write-Host "=== TOP 10 FASTEST (Aster/C lowest) ===" -ForegroundColor Green
$results | Sort-Object AoC | Select-Object -First 10 |
    Format-Table Name, AsterMs, CMs, AoC -AutoSize
Write-Host ""

Write-Host "=== TOP 10 SLOWEST (Aster/C highest) ===" -ForegroundColor Red
$results | Sort-Object AoC -Descending | Select-Object -First 10 |
    Format-Table Name, AsterMs, CMs, AoC -AutoSize
Write-Host ""

# Save CSV
$csvPath = ".\bench-results-v2.csv"
$results | Export-Csv -Path $csvPath -NoTypeInformation
Write-Host "CSV saved: $csvPath" -ForegroundColor Green

# Cleanup
Get-ChildItem .\bench -Filter "*.exe" -EA SilentlyContinue | Remove-Item -Force
Get-ChildItem .\bench -Filter "*_a.c" -EA SilentlyContinue | Remove-Item -Force
