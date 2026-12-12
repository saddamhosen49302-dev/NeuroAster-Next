$ErrorActionPreference = "Continue"
$RepoRoot = Resolve-Path (Join-Path $PSScriptRoot "..")
Set-Location $RepoRoot

$AstercBin = Join-Path $RepoRoot "target\debug\asterc.exe"
if (-not (Test-Path $AstercBin)) {
    cargo build --bin asterc
}

$SmokeDir = Join-Path $RepoRoot "target\ci_16_targets"
New-Item -ItemType Directory -Force -Path $SmokeDir | Out-Null

$SmokeAst = Join-Path $SmokeDir "matrix_smoke.ast"
Set-Content -Path $SmokeAst -Encoding UTF8 -Value "fn step_v(v: float, x: float) -> float { let n = v * 0.95 + x; if n >= 1.0 { return 0.0; } return n; }`nfn main() -> int { let mut p = 0.25; p = step_v(p, 0.85); if p == 0.0 { return 1; } return 0; }"

$Matrix = @(
    @{ Name = "01. host";        Args = @("--target", "host", "--emit", "c", "-o", "$SmokeDir\t01.c") },
    @{ Name = "02. verilog";     Args = @("--target", "verilog", "-o", "$SmokeDir\t02.v") },
    @{ Name = "03. llvm";        Args = @("--target", "llvm", "-o", "$SmokeDir\t03.ll") },
    @{ Name = "04. plc-st";      Args = @("--target", "plc-st", "-o", "$SmokeDir\t04.st") },
    @{ Name = "05. avr";         Args = @("--target", "avr", "-o", "$SmokeDir\t05.c") },
    @{ Name = "06. wasm";        Args = @("--target", "wasm", "-o", "$SmokeDir\t06.wasm") },
    @{ Name = "07. bare";        Args = @("--target", "bare", "-o", "$SmokeDir\t07.c") },
    @{ Name = "08. android";     Args = @("--target", "android", "-o", "$SmokeDir\t08.so") },
    @{ Name = "09. android-apk"; Args = @("--target", "android-apk", "-o", "$SmokeDir\t09.apk") },
    @{ Name = "10. stm32f4";     Args = @("--target", "stm32f4", "-o", "$SmokeDir\t10.c") },
    @{ Name = "11. atmega328p";  Args = @("--mcu", "atmega328p", "--emit", "c", "-o", "$SmokeDir\t11.c") },
    @{ Name = "12. avr128da48";  Args = @("--mcu", "avr128da48", "--emit", "c", "-o", "$SmokeDir\t12.c") },
    @{ Name = "13. uno";         Args = @("--mcu", "uno", "--emit", "c", "-o", "$SmokeDir\t13.c") },
    @{ Name = "14. nano";        Args = @("--mcu", "nano", "--emit", "c", "-o", "$SmokeDir\t14.c") },
    @{ Name = "15. mega";        Args = @("--mcu", "mega", "--emit", "c", "-o", "$SmokeDir\t15.c") },
    @{ Name = "16. leonardo";    Args = @("--mcu", "leonardo", "--emit", "c", "-o", "$SmokeDir\t16.c") }
); $Passed = 0; $Failed = 0; $Results = @(); foreach ($item in $Matrix) { $sw = [System.Diagnostics.Stopwatch]::StartNew(); $out = & $AstercBin $SmokeAst @($item.Args) 2>&1; $code = $LASTEXITCODE; $sw.Stop(); if ($code -eq 0) { $Passed++ } else { $Failed++ }; $Results += [PSCustomObject]@{ Target = $item.Name; Status = if ($code -eq 0) { "PASS" } else { "FAIL" }; Ms = $sw.ElapsedMilliseconds; Diag = if ($code -ne 0) { ($out | Select-Object -First 1) } else { "OK" } } }; $Results | Format-Table -AutoSize; Write-Host "PASSED: $Passed / $($Matrix.Count)" -ForegroundColor Cyan
