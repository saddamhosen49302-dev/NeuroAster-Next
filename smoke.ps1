# Aster smoke test runner (assumes .ast files exist in smoke_tests\)
$root = "C:\Users\hp\NeuroAster-Next"
Set-Location $root
$asterc = "$root\target\release\asterc.exe"
$smokeDir = "$root\smoke_tests"

$pass = 0
$fail = 0
$failNames = @()

function Test-Program($file, $extraArgs, $outExt) {
    $out = Join-Path $smokeDir ($file.BaseName + $outExt)
    $runLog = "$root\smoke-run.log"
    if ($extraArgs) {
        cmd /c "`"$asterc`" `"$($file.FullName)`" $extraArgs -o `"$out`" 2>&1 > `"$runLog`""
    } else {
        cmd /c "`"$asterc`" `"$($file.FullName)`" -o `"$out`" 2>&1 > `"$runLog`""
    }
    if ($LASTEXITCODE -eq 0) {
        Write-Host ("  PASS  {0}" -f $file.BaseName) -ForegroundColor Green
        return $true
    } else {
        Write-Host ("  FAIL  {0}" -f $file.BaseName) -ForegroundColor Red
        Get-Content $runLog -Tail 3 | ForEach-Object { Write-Host "        $_" -ForegroundColor Yellow }
        return $false
    }
}

Write-Host ""
Write-Host "=== C Backend (01-14) ===" -ForegroundColor Cyan
foreach ($n in 1..14) {
    $f = Get-ChildItem $smokeDir -Filter ("{0:D2}_*.ast" -f $n) | Select-Object -First 1
    if (-not $f) { Write-Host ("  SKIP  {0:D2}_*" -f $n) -ForegroundColor Gray; continue }
    if (Test-Program $f "" ".c") { $pass++ } else { $fail++; $failNames += $f.BaseName }
}

Write-Host ""
Write-Host "=== WASM ===" -ForegroundColor Cyan
$f = Get-ChildItem $smokeDir -Filter "20_*.ast" | Select-Object -First 1
if (Test-Program $f "--target wasm" ".wat") { $pass++ } else { $fail++; $failNames += "20_wasm" }

Write-Host ""
Write-Host "=== AVR ===" -ForegroundColor Cyan
$f = Get-ChildItem $smokeDir -Filter "21_*.ast" | Select-Object -First 1
if (Test-Program $f "--target avr" ".ino") { $pass++ } else { $fail++; $failNames += "21_avr" }

Write-Host ""
Write-Host "=== PLC ===" -ForegroundColor Cyan
$f = Get-ChildItem $smokeDir -Filter "22_*.ast" | Select-Object -First 1
if (Test-Program $f "--target plc-st" ".st") { $pass++ } else { $fail++; $failNames += "22_plc" }

Write-Host ""
Write-Host "=== Verilog ===" -ForegroundColor Cyan
$f = Get-ChildItem $smokeDir -Filter "23_*.ast" | Select-Object -First 1
if (Test-Program $f "--target verilog" ".v") { $pass++ } else { $fail++; $failNames += "23_verilog" }

Write-Host ""
Write-Host "============================================================" -ForegroundColor Cyan
Write-Host ("  SUMMARY: {0} passed, {1} failed" -f $pass, $fail) -ForegroundColor $(if ($fail -eq 0) { "Green" } else { "Yellow" })
if ($failNames.Count -gt 0) { Write-Host ("  Failed: {0}" -f ($failNames -join ', ')) -ForegroundColor Red }
Write-Host "============================================================" -ForegroundColor Cyan

