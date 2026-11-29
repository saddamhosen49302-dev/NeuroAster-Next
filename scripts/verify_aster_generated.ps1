param(
    [string]$InputPath = (Join-Path $env:TEMP "aster_dataset_clean.jsonl"),
    [string]$CompilerPath = "",
    [int]$TimeoutSec = 15,
    [switch]$UseLink
)

if ([string]::IsNullOrWhiteSpace($CompilerPath)) {
    $candidates = @(
        "C:\Users\hp\NeuroAster-Next\target\release\asterc.exe",
        "C:\Users\hp\NeuroAster-Next\target\debug\asterc.exe",
        "C:\Users\hp\NeuroAster-Next\asterc.exe"
    )
    foreach ($c in $candidates) {
        if (Test-Path $c) { $CompilerPath = $c; break }
    }
    if ([string]::IsNullOrWhiteSpace($CompilerPath)) {
        $cmd = Get-Command asterc -ErrorAction SilentlyContinue
        if ($cmd) { $CompilerPath = $cmd.Source }
    }
}

if ([string]::IsNullOrWhiteSpace($CompilerPath) -or -not (Test-Path $CompilerPath)) {
    Write-Host "asterc.exe not found." -ForegroundColor Yellow
    return
}

if (-not (Test-Path $InputPath)) {
    Write-Host "InputPath not found: $InputPath" -ForegroundColor Yellow
    return
}

$WorkDir = Join-Path $env:TEMP "aster_compile_verify"
if (Test-Path $WorkDir) { Remove-Item $WorkDir -Recurse -Force }
New-Item -ItemType Directory -Force -Path $WorkDir | Out-Null

$samples = @()
$item = Get-Item $InputPath
if ($item.PSIsContainer) {
    foreach ($f in (Get-ChildItem -Path $InputPath -Filter "*.ast" -Recurse -File)) {
        $rawCode = Get-Content -Path $f.FullName -Raw -Encoding UTF8
        if (-not [string]::IsNullOrWhiteSpace($rawCode)) {
            $samples += [pscustomobject]@{ Name = $f.BaseName; Code = $rawCode }
        }
    }
} elseif ($item.Extension -ieq ".jsonl") {
    $idx = 0
    foreach ($line in (Get-Content -Path $InputPath -Encoding UTF8)) {
        if ([string]::IsNullOrWhiteSpace($line)) { continue }
        $idx++
        $obj = $line | ConvertFrom-Json
        $codeText = if ($obj.completion) { [string]$obj.completion } elseif ($obj.code) { [string]$obj.code } else { "" }
        $codeText = ($codeText -replace "(?s)^```[a-zA-Z]*\s*", "" -replace "(?s)\s*```$", "").Trim()
        if (-not [string]::IsNullOrWhiteSpace($codeText)) {
            $srcHint = if ($obj.source) { [System.IO.Path]::GetFileNameWithoutExtension([string]$obj.source) } else { "sample_$idx" }
            $samples += [pscustomobject]@{ Name = "${idx}_${srcHint}"; Code = $codeText }
        }
    }
} else {
    $samples += [pscustomobject]@{ Name = $item.BaseName; Code = (Get-Content -Path $InputPath -Raw -Encoding UTF8) }
}

if ($samples.Count -eq 0) {
    Write-Host "No samples found." -ForegroundColor Yellow
    return
}

$passed = 0; $failed = 0; $results = @()
$linkFlag = if ($UseLink) { " --link" } else { "" }

Write-Host "Compiler: $CompilerPath | Samples: $($samples.Count) | UseLink: $UseLink" -ForegroundColor Cyan

foreach ($s in $samples) {
    $safeName = ($s.Name -replace "[^a-zA-Z0-9_-]", "_")
    $srcFile  = Join-Path $WorkDir "$safeName.ast"
    $outFile  = if ($UseLink) { Join-Path $WorkDir "$safeName.exe" } else { Join-Path $WorkDir "$safeName.c" }
    Set-Content -Path $srcFile -Value $s.Code -Encoding UTF8

    $psi = New-Object System.Diagnostics.ProcessStartInfo
    $psi.FileName = $CompilerPath
    $psi.Arguments = """$srcFile"" -o ""$outFile""$linkFlag"
    $psi.RedirectStandardOutput = $true
    $psi.RedirectStandardError  = $true
    $psi.UseShellExecute = $false
    $psi.CreateNoWindow = $true

    $proc = [System.Diagnostics.Process]::Start($psi)
    if (-not $proc.WaitForExit($TimeoutSec * 1000)) {
        try { $proc.Kill() } catch {}
        $failed++
        $results += [pscustomobject]@{ Name = $safeName; Status = "TIMEOUT"; Error = "Timed out" }
        continue
    }

    $errOut = ($proc.StandardError.ReadToEnd() + "`n" + $proc.StandardOutput.ReadToEnd()).Trim()
    if ($proc.ExitCode -eq 0) {
        $passed++
        $results += [pscustomobject]@{ Name = $safeName; Status = "PASS"; Error = "" }
    } else {
        $failed++
        $shortErr = ($errOut -split "`r?`n" | Where-Object { $_ -ne "" } | Select-Object -First 2) -join " | "
        $results += [pscustomobject]@{ Name = $safeName; Status = "FAIL"; Error = $shortErr }
    }
}

$total = $passed + $failed
$passRate = if ($total -gt 0) { [math]::Round(($passed / $total) * 100, 2) } else { 0 }
$ReportPath = Join-Path $WorkDir "verify_report.json"
$results | ConvertTo-Json -Depth 3 | Set-Content -Path $ReportPath -Encoding UTF8

Write-Host "`n=== Summary ===" -ForegroundColor Yellow
Write-Host "Total: $total | Passed: $passed | Failed: $failed | Pass Rate: $passRate%" -ForegroundColor Cyan

$topErrs = $results | Where-Object { $_.Status -ne "PASS" } |
    Group-Object Error | Sort-Object Count -Descending | Select-Object -First 5
if ($topErrs) {
    Write-Host "`nTop Errors:" -ForegroundColor Red
    $topErrs | Select-Object Count, Name | Format-Table -AutoSize
}
