# Aster smoke test runner — expanded (18 -> ~57 tests)
# Grouped by backend via filename prefix. FFI libs (41-120) skipped
# (require system libs). Negative tests (37, 57) skipped.

$root = "C:\Users\hp\NeuroAster-Next"
Set-Location $root
$asterc = "$root\target\release\asterc.exe"
$smokeDir = "$root\smoke_tests"

$pass = 0
$fail = 0
$skip = 0
$failNames = @()

function Test-One($baseName, $extraArgs, $outExt) {
    $f = Get-ChildItem $smokeDir -Filter "$baseName`_*.ast" -EA SilentlyContinue |
         Where-Object { $_.BaseName -match "^$baseName`_" } | Select-Object -First 1
    if (-not $f) { $script:skip++; Write-Host "  SKIP  $baseName (file missing)" -ForegroundColor Gray; return }
    $out = Join-Path $smokeDir ($f.BaseName + $outExt)
    $runLog = "$root\smoke-run.log"
    if ($extraArgs) {
        cmd /c "`"$asterc`" `"$($f.FullName)`" $extraArgs -o `"$out`" 2>&1 > `"$runLog`""
    } else {
        cmd /c "`"$asterc`" `"$($f.FullName)`" -o `"$out`" 2>&1 > `"$runLog`""
    }
    if ($LASTEXITCODE -eq 0) {
        Write-Host ("  PASS  {0}" -f $f.BaseName) -ForegroundColor Green
        $script:pass++
    } else {
        Write-Host ("  FAIL  {0}" -f $f.BaseName) -ForegroundColor Red
        Get-Content $runLog -Tail 2 | ForEach-Object { Write-Host "        $_" -ForegroundColor Yellow }
        $script:fail++
        $script:failNames += $f.BaseName
    }
}

# ---- C backend (01-14) ----
Write-Host "`n=== C backend (01-14) ===" -ForegroundColor Cyan
foreach ($n in 1..14) { Test-One ("{0:D2}" -f $n) "" ".c" }

# 121+: extended tests
Test-One "121" "" ".c"
Test-One "130" "" ".c"

# ---- WASM ----
Write-Host "`n=== WASM (14 tests) ===" -ForegroundColor Cyan
foreach ($n in @('20','32','33','34','35','36','60','80','81','82','84','85','89','95')) { Test-One $n "--target wasm" ".wat" }

# ---- AVR ----
Write-Host "`n=== AVR (14 tests) ===" -ForegroundColor Cyan
foreach ($n in @('21','28','29','61','62','75','86','87','88','90','91','92','93','97')) { Test-One $n "--target avr" ".ino" }

# ---- PLC ST ----
Write-Host "`n=== PLC ST (5 tests) ===" -ForegroundColor Cyan
foreach ($n in @('22','30','31','76','77')) { Test-One $n "--target plc-st" ".st" }

# ---- Verilog ----
Write-Host "`n=== Verilog (6 tests) ===" -ForegroundColor Cyan
foreach ($n in @('23','24','25','26','27','74')) { Test-One $n "--target verilog" ".v" }

# ---- LLVM ----
Write-Host "`n=== LLVM (2 tests) ===" -ForegroundColor Cyan
foreach ($n in @('78','94')) { Test-One $n "--target llvm" ".ll" }

# ---- Summary ----
Write-Host "`n============================================================" -ForegroundColor Cyan
$tested = $pass + $fail
Write-Host ("  SUMMARY: pass=$pass fail=$fail skip=$skip tested=$tested") -ForegroundColor $(if ($fail -eq 0) { "Green" } else { "Yellow" })
if ($failNames.Count -gt 0) { Write-Host ("  Failed: {0}" -f ($failNames -join ', ')) -ForegroundColor Red }
Write-Host "============================================================" -ForegroundColor Cyan
