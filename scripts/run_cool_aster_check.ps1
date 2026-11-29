param(
    [string]$InputJsonl = (Join-Path $env:TEMP "aster_dataset_valid.jsonl"),
    [string]$CompilerPath = "C:\Users\hp\NeuroAster-Next\target\release\asterc.exe",
    [int]$MaxThreads = 2,
    [int]$BatchPauseEvery = 25,
    [int]$PauseSeconds = 2,
    [int]$Limit = 0
)

# Set thread environment variables to keep CPU usage and heat controlled
$env:OMP_NUM_THREADS = "$MaxThreads"
$env:MKL_NUM_THREADS = "$MaxThreads"
$env:RAYON_NUM_THREADS = "$MaxThreads"
$env:ORT_NUM_THREADS = "$MaxThreads"

# Set current process priority to BelowNormal so UI and cooling stay responsive
try {
    [System.Diagnostics.Process]::GetCurrentProcess().PriorityClass = [System.Diagnostics.ProcessPriorityClass]::BelowNormal
} catch {}

if (-not (Test-Path $CompilerPath)) {
    Write-Host "asterc.exe not found at: $CompilerPath" -ForegroundColor Red
    return
}

if (-not (Test-Path $InputJsonl)) {
    Write-Host "Input JSONL not found: $InputJsonl" -ForegroundColor Red
    return
}

$WorkDir = Join-Path $env:TEMP "aster_cool_verify"
if (Test-Path $WorkDir) { Remove-Item $WorkDir -Recurse -Force }
New-Item -ItemType Directory -Force -Path $WorkDir | Out-Null

$lines = Get-Content -Path $InputJsonl -Encoding UTF8 | Where-Object { -not [string]::IsNullOrWhiteSpace($_) }
if ($Limit -gt 0 -and $lines.Count -gt $Limit) {
    $lines = $lines | Select-Object -First $Limit
}

$total = $lines.Count
$passed = 0
$failed = 0
$i = 0

$prevEA = $ErrorActionPreference
$ErrorActionPreference = "Continue"

Write-Host "Cool-Safe Mode -> Threads: $MaxThreads | Priority: BelowNormal | Items: $total" -ForegroundColor Cyan

foreach ($line in $lines) {
    $i++
    $obj = $line | ConvertFrom-Json
    $code = ([string]$obj.completion -replace "(?s)^```[a-zA-Z]*\s*", "" -replace "(?s)\s*```$", "").Trim()

    $astFile = Join-Path $WorkDir "c_$i.ast"
    $outC    = Join-Path $WorkDir "c_$i.c"
    Set-Content -Path $astFile -Value $code -Encoding UTF8

    & $CompilerPath "$astFile" --emit c -o "$outC" 2>&1 | Out-Null
    if ($LASTEXITCODE -eq 0) {
        $passed++
    } else {
        $failed++
    }

    if ($BatchPauseEvery -gt 0 -and ($i % $BatchPauseEvery) -eq 0 -and $i -lt $total) {
        Write-Host "[$i/$total] Passed: $passed | Failed: $failed (cooling pause ${PauseSeconds}s...)" -ForegroundColor DarkCyan
        Start-Sleep -Seconds $PauseSeconds
    }
}

$ErrorActionPreference = $prevEA
$rate = if ($total -gt 0) { [math]::Round(($passed / $total) * 100, 2) } else { 0 }
Write-Host "`nDone -> Total: $total | Passed: $passed | Failed: $failed | Pass Rate: $rate%" -ForegroundColor Green
