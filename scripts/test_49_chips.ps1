param([string]$SmokeAst = ".\target\ci_49_chips\smoke.ast")
New-Item -ItemType Directory -Force -Path (Split-Path $SmokeAst) | Out-Null
if (-not (Test-Path $SmokeAst)) { "fn main() -> int { return 0; }" | Set-Content $SmokeAst -Encoding UTF8 }
$mcus = @("atmega328p","atmega328","avr128da48","uno","nano","mega","leonardo","atmega2560","atmega32u4")
$chips = @("host","linux","linux-x64","linux-x86_64","linux-arm64","pi","raspberrypi","pi-zero","pizero","pi1","armv6","android","android-so","android-apk","apk","stm32","stm32f4","pico","rp2040","pico-w","picow","pico2","rp2350","bare","8085","i8085","mcs85","verilog","llvm","plc-st","plc","wasm","wat","avr","atmega328p","atmega328","avr128da48","uno","nano","mega","leonardo","atmega2560","atmega32u4","pic","pic16","pic18","pic32","esp32","esp32s3","esp32-xtensa","esp32c3","esp32c6","esp32-riscv")
$res = foreach ($c in $chips) {
    $flag = if ($c -in $mcus) { "--mcu" } else { "--target" }
    & .\target\debug\asterc.exe $SmokeAst $flag $c -o ".\target\ci_49_chips\$c.out" 2>&1 | Out-Null
    [PSCustomObject]@{ Chip = $c; Status = if ($LASTEXITCODE -eq 0) { "PASS" } else { "FAIL" } }
}
$passed = @($res | Where-Object Status -eq "PASS")
$failed = @($res | Where-Object Status -eq "FAIL")
Write-Host ("PASS ({0}): {1}" -f $passed.Count, ($passed.Chip -join ", ")) -ForegroundColor Green
Write-Host ("FAIL ({0}): {1}" -f $failed.Count, ($failed.Chip -join ", ")) -ForegroundColor Red
Write-Host ("TOTAL: {0} / {1} PASSED" -f $passed.Count, $res.Count) -ForegroundColor Cyan
if ($failed.Count -gt 0) { exit 1 }

