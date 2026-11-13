# Verify Aster source against installed reference tools
param(
    [Parameter(Mandatory=$true)]
    [string]$InputFile,
    [ValidateSet('all','plc-st','verilog','avr','host')]
    [string]$Target = 'all'
)

$ErrorActionPreference = "Continue"

if (-not (Test-Path $InputFile)) {
    Write-Host "ERROR: file not found: $InputFile" -ForegroundColor Red
    exit 1
}

$asterc = Join-Path $PSScriptRoot "..\target\release\asterc.exe"
if (-not (Test-Path $asterc)) {
    Write-Host "ERROR: asterc not built - run cargo build --release" -ForegroundColor Red
    exit 1
}

$bash = Join-Path $env:USERPROFILE "msys64-portable\msys64\usr\bin\bash.exe"
$env:MSYSTEM = "UCRT64"
$baseName = [System.IO.Path]::GetFileNameWithoutExtension($InputFile)
$results = @()

# Pre-scan source to detect capability
$srcContent = Get-Content $InputFile -Raw
$hasFn = $srcContent -match '\bfn\s+\w+'
$hasModule = $srcContent -match '\bmodule\s+\w+'

function Test-Tool {
    param([string]$name)
    $cmd = Get-Command $name -ErrorAction SilentlyContinue
    return $null -ne $cmd
}

function Check-Plc {
    if (-not (Test-Path $bash)) {
        Write-Host "  [plc-st] SKIP: MSYS2 portable missing" -ForegroundColor DarkGray
        return "SKIP"
    }
    $stPath = Join-Path $env:TEMP "verify_$baseName.st"
    & $asterc $InputFile --target plc-st -o $stPath 2>&1 | Out-Null
    if ($LASTEXITCODE -ne 0) {
        Write-Host "  [plc-st] FAIL: asterc" -ForegroundColor Red
        return "ASTERC-FAIL"
    }
    & $bash -lc 'cd /tmp/matiec; rm -f POUS.c POUS.h LOCATED_VARIABLES.h GLOBALS.h cand.st' 2>&1 | Out-Null
    $candDst = Join-Path $env:USERPROFILE "msys64-portable\msys64\tmp\matiec\cand.st"
    Copy-Item $stPath $candDst -Force
    $r = & $bash -lc 'cd /tmp/matiec; ./iec2c.exe -l cand.st 2>&1; echo RC:$?' 2>&1
    $pousPath = Join-Path $env:USERPROFILE "msys64-portable\msys64\tmp\matiec\POUS.c"
    if (Test-Path $pousPath) {
        Write-Host "  [plc-st] PASS: MATIEC -l RC:0" -ForegroundColor Green
        return "PASS"
    } else {
        Write-Host "  [plc-st] FAIL: MATIEC" -ForegroundColor Red
        ($r -split "`n" | Where-Object { $_ -match 'error' } | Select-Object -First 3) |
            ForEach-Object { Write-Host "    $_" -ForegroundColor DarkYellow }
        return "MATIEC-FAIL"
    }
}

function Check-Verilog {
    if (-not (Test-Tool "iverilog")) {
        Write-Host "  [verilog] SKIP: iverilog missing" -ForegroundColor DarkGray
        return "SKIP"
    }
    $vPath = Join-Path $env:TEMP "verify_$baseName.v"
    & $asterc $InputFile --target verilog -o $vPath 2>&1 | Out-Null
    if ($LASTEXITCODE -ne 0) {
        Write-Host "  [verilog] FAIL: asterc" -ForegroundColor Red
        return "ASTERC-FAIL"
    }
    $outPath = Join-Path $env:TEMP "verify_$baseName.vvp"
    $vContent = Get-Content $vPath -Raw -ErrorAction SilentlyContinue
    if (-not $vContent -or $vContent -notmatch '\bmodule\b') {
        Write-Host "  [verilog] N/A: no module (fn-only file, HDL not applicable)" -ForegroundColor DarkGray
        return "N/A"
    }

    $ivOut = iverilog -g2012 -o $outPath $vPath 2>&1 | Out-String
    if ($LASTEXITCODE -eq 0) {
        Write-Host "  [verilog] PASS: iverilog RC:0" -ForegroundColor Green
        return "PASS"
    } else {
        Write-Host "  [verilog] FAIL: iverilog" -ForegroundColor Red
        ($ivOut -split "`n" | Select-Object -First 3) |
            ForEach-Object { Write-Host "    $_" -ForegroundColor DarkYellow }
        return "IVERILOG-FAIL"
    }
}

function Check-Avr {
    if (-not (Test-Tool "avr-gcc")) {
        Write-Host "  [avr] SKIP: avr-gcc missing" -ForegroundColor DarkGray
        return "SKIP"
    }
    $cPath = Join-Path $env:TEMP "verify_$baseName.c"
    & $asterc $InputFile -o $cPath 2>&1 | Out-Null
    if ($LASTEXITCODE -ne 0) {
        Write-Host "  [avr] FAIL: asterc" -ForegroundColor Red
        return "ASTERC-FAIL"
    }
    $objPath = Join-Path $env:TEMP "verify_$baseName.o"
    $avrOut = avr-gcc -mmcu=atmega328p -DF_CPU=16000000UL -Os -c $cPath -o $objPath 2>&1 | Out-String
    if ($LASTEXITCODE -eq 0) {
        Write-Host "  [avr] PASS: avr-gcc RC:0" -ForegroundColor Green
        return "PASS"
    } else {
        Write-Host "  [avr] FAIL: avr-gcc" -ForegroundColor Red
        ($avrOut -split "`n" | Where-Object { $_ -match 'error' } | Select-Object -First 3) |
            ForEach-Object { Write-Host "    $_" -ForegroundColor DarkYellow }
        return "AVR-FAIL"
    }
}

function Check-Host {
    if (-not (Test-Tool "gcc")) {
        Write-Host "  [host] SKIP: gcc missing" -ForegroundColor DarkGray
        return "SKIP"
    }
    $cPath = Join-Path $env:TEMP "verify_$baseName.c"
    & $asterc $InputFile -o $cPath 2>&1 | Out-Null
    if ($LASTEXITCODE -ne 0) {
        Write-Host "  [host] FAIL: asterc" -ForegroundColor Red
        return "ASTERC-FAIL"
    }
    $exePath = Join-Path $env:TEMP "verify_$baseName.exe"
    $gccOut = gcc -O2 $cPath -o $exePath 2>&1 | Out-String
    if ($LASTEXITCODE -eq 0) {
        Write-Host "  [host] PASS: gcc RC:0" -ForegroundColor Green
        return "PASS"
    } else {
        Write-Host "  [host] FAIL: gcc" -ForegroundColor Red
        ($gccOut -split "`n" | Where-Object { $_ -match 'error' } | Select-Object -First 3) |
            ForEach-Object { Write-Host "    $_" -ForegroundColor DarkYellow }
        return "GCC-FAIL"
    }
}

Write-Host "================================================================" -ForegroundColor Cyan
Write-Host "  Verifying: $baseName" -ForegroundColor Cyan
Write-Host "================================================================" -ForegroundColor Cyan

if (($Target -eq 'all' -or $Target -eq 'plc-st') -and $hasFn)  { $results += "plc-st  : $(Check-Plc)" }
elseif ($Target -eq 'plc-st') { $results += "plc-st  : N/A (no fn)" }

if (($Target -eq 'all' -or $Target -eq 'verilog') -and $hasModule) { $results += "verilog : $(Check-Verilog)" }
elseif ($Target -eq 'verilog') { $results += "verilog : N/A (no module)" }

if (($Target -eq 'all' -or $Target -eq 'avr') -and $hasFn)     { $results += "avr     : $(Check-Avr)" }
elseif ($Target -eq 'avr') { $results += "avr     : N/A (no fn)" }

if (($Target -eq 'all' -or $Target -eq 'host') -and $hasFn)    { $results += "host    : $(Check-Host)" }
elseif ($Target -eq 'host') { $results += "host    : N/A (no fn)" }

Write-Host ""
Write-Host "================================================================" -ForegroundColor Cyan
$results | ForEach-Object { Write-Host "  $_" }
Write-Host "================================================================" -ForegroundColor Cyan
