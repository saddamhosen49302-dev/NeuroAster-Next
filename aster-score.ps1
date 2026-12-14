param(
    [string]$InputPath = ".\benchmark-input.json",
    [string]$BaselinePath = ".\baseline-score.json",
    [string]$OutputPath = ".\score-report.json"
)

Set-StrictMode -Version Latest
$ErrorActionPreference = "Stop"

function Clamp-Score {
    param([double]$Value)
    if ($Value -lt 0) { return 0.0 }
    if ($Value -gt 100) { return 100.0 }
    return [Math]::Round($Value, 2)
}

function Ratio-ScoreLowerIsBetter {
    param(
        [double]$Actual,
        [double]$Target,
        [double]$MaxAllowed
    )
    if ($Actual -le $Target) { return 100.0 }
    if ($Actual -ge $MaxAllowed) { return 0.0 }
    $ratio = ($MaxAllowed - $Actual) / ($MaxAllowed - $Target)
    return Clamp-Score ($ratio * 100.0)
}

if (-not (Test-Path -Path $InputPath)) {
    Write-Error "Input JSON not found at '$InputPath'."
    exit 1
}

$data = Get-Content -Path $InputPath -Raw | ConvertFrom-Json

# 1. Core Compiler & Codegen (Weight: 30%)
$unitPassed = [double]$data.core.unit_tests_passed
$unitTotal  = [double]$data.core.unit_tests_total
$buildOk    = if ($data.core.codegen_build_ok) { 100.0 } else { 0.0 }
$testRate   = if ($unitTotal -gt 0) { ($unitPassed / $unitTotal) * 100.0 } else { 0.0 }
$coreScore  = Clamp-Score (($testRate * 0.75) + ($buildOk * 0.25))

# 2. Microcontroller Targets: RP2040 / ESP32 / Cross-targets (Weight: 20%)
$mcuTargets = @($data.mcu.targets)
if ($mcuTargets.Count -gt 0) {
    $okCount = ($mcuTargets | Where-Object { $_.build_ok -eq $true }).Count
    $mcuBuildScore = ([double]$okCount / [double]$mcuTargets.Count) * 100.0
} else {
    $mcuBuildScore = 0.0
}
$ramFitScore = Ratio-ScoreLowerIsBetter `
    -Actual ([double]$data.mcu.peak_ram_kb) `
    -Target ([double]$data.mcu.target_ram_kb) `
    -MaxAllowed ([double]$data.mcu.max_ram_kb)
$mcuScore = Clamp-Score (($mcuBuildScore * 0.70) + ($ramFitScore * 0.30))

# 3. Footprint & Startup (Weight: 20%)
$binScore       = Ratio-ScoreLowerIsBetter -Actual ([double]$data.footprint.binary_kb)  -Target ([double]$data.footprint.target_binary_kb)  -MaxAllowed ([double]$data.footprint.max_binary_kb)
$startupScore   = Ratio-ScoreLowerIsBetter -Actual ([double]$data.footprint.startup_ms) -Target ([double]$data.footprint.target_startup_ms) -MaxAllowed ([double]$data.footprint.max_startup_ms)
$memScore       = Ratio-ScoreLowerIsBetter -Actual ([double]$data.footprint.peak_ram_mb)-Target ([double]$data.footprint.target_ram_mb) -MaxAllowed ([double]$data.footprint.max_ram_mb)
$footprintScore = Clamp-Score (($binScore * 0.35) + ($startupScore * 0.35) + ($memScore * 0.30))

# 4. Execution & Concurrency (Weight: 15%)
$mnScore      = Ratio-ScoreLowerIsBetter -Actual ([double]$data.execution.mn_concurrency_sec) -Target ([double]$data.execution.target_mn_sec) -MaxAllowed ([double]$data.execution.max_mn_sec)
$computeScore = Ratio-ScoreLowerIsBetter -Actual ([double]$data.execution.compute_ms)         -Target ([double]$data.execution.target_compute_ms) -MaxAllowed ([double]$data.execution.max_compute_ms)
$execScore    = Clamp-Score (($mnScore * 0.50) + ($computeScore * 0.50))

# 5. CNN / ONNX / SNN Runtime & Workflows (Weight: 15%)
$aiPassed   = [double]$data.ai_runtime.tests_passed
$aiTotal    = [double]$data.ai_runtime.tests_total
$noCrash    = if ($data.ai_runtime.no_runtime_crash) { 100.0 } else { 0.0 }
$aiPassRate = if ($aiTotal -gt 0) { ($aiPassed / $aiTotal) * 100.0 } else { 0.0 }
$aiScore    = Clamp-Score (($aiPassRate * 0.70) + ($noCrash * 0.30))

# Composite Weighted Score (0 - 100)
$totalScore = Clamp-Score (
    ($coreScore      * 0.30) +
    ($mcuScore       * 0.20) +
    ($footprintScore * 0.20) +
    ($execScore      * 0.15) +
    ($aiScore        * 0.15)
)

$delta = $null
if (Test-Path -Path $BaselinePath) {
    $base = Get-Content -Path $BaselinePath -Raw | ConvertFrom-Json
    if ($null -ne $base.total_score) {
        $delta = [Math]::Round(($totalScore - [double]$base.total_score), 2)
    }
}

$report = [ordered]@{
    timestamp     = (Get-Date).ToString("yyyy-MM-ddTHH:mm:ssK")
    total_score   = $totalScore
    delta_vs_base = $delta
    breakdown     = [ordered]@{
        core_codegen      = $coreScore
        mcu_targets       = $mcuScore
        footprint_startup = $footprintScore
        execution_mn      = $execScore
        cnn_onnx_snn      = $aiScore
    }
}

$report | ConvertTo-Json -Depth 4 | Set-Content -Path $OutputPath -Encoding UTF8

Write-Host ""
Write-Host "=== ASTER COMPILER EVALUATION REPORT ===" -ForegroundColor Cyan
Write-Host ("Total Score : {0} / 100" -f $totalScore) -ForegroundColor Green
if ($null -ne $delta) {
    $sign  = if ($delta -ge 0) { "+" } else { "" }
    $color = if ($delta -ge 0) { "Green" } else { "Red" }
    Write-Host ("Delta       : {0}{1} vs baseline" -f $sign, $delta) -ForegroundColor $color
}
Write-Host "--------------------------------------"
$report.breakdown.GetEnumerator() | ForEach-Object {
    Write-Host ("{0,-20}: {1}" -f $_.Key, $_.Value)
}
Write-Host ("Saved report -> {0}" -f $OutputPath)
Write-Host ""
