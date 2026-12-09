$ErrorActionPreference = "Stop"
$Asterc = ".\target\release\asterc.exe"
$Source = "blink.ast"
if (-not (Test-Path $Asterc)) { throw "asterc.exe not found at $Asterc" }
if (-not (Test-Path $Source)) { throw "Source file not found: $Source" }
$Targets = @(
    @{ Name = "Classic AVR"; Mcu = "atmega328p"; Prefix = "test_classic" },
    @{ Name = "Modern AVR";  Mcu = "avr128da48"; Prefix = "test_modern" }
)
$Elfs = @()
foreach ($t in $Targets) {
    Write-Host "`n=== Testing $($t.Name) ($($t.Mcu)) ===" -ForegroundColor Cyan
    $hex = "$($t.Prefix).hex"
    $elf = "$($t.Prefix).elf"
    $cfile = "$($t.Prefix).avr.c"
    Remove-Item -Force $hex, $elf, $cfile -ErrorAction SilentlyContinue
    & $Asterc $Source --target avr --mcu $t.Mcu -o $hex
    if ($LASTEXITCODE -ne 0 -or -not (Test-Path $hex) -or -not (Test-Path $elf)) {
        throw "Compilation failed for $($t.Mcu)"
    }
    $Elfs += $elf
}
Write-Host "`n=== AVR Binary Size Summary ===" -ForegroundColor Green
& avr-size $Elfs
foreach ($t in $Targets) {
    Remove-Item -Force "$($t.Prefix).hex", "$($t.Prefix).elf", "$($t.Prefix).avr.c" -ErrorAction SilentlyContinue
}
Write-Host "`n[PASS] All AVR HAL & RTOS targets compiled cleanly!" -ForegroundColor Green
