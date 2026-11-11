$root = Resolve-Path "$PSScriptRoot\..\.."
$asterc = "$root\target\release\asterc.exe"
$mcu = "$root\tools\mcu-stm32f4"
$src = "$PSScriptRoot\blink.ast"
$c_out = "$PSScriptRoot\blink.c"
$elf_out = "$PSScriptRoot\blink.elf"

Write-Host "[1/3] asterc --target bare" -ForegroundColor Cyan
& $asterc $src --target bare -o $c_out
if ($LASTEXITCODE -ne 0) { throw "asterc failed" }

Write-Host "[2/3] arm-none-eabi-gcc" -ForegroundColor Cyan
& arm-none-eabi-gcc -mcpu=cortex-m4 -mthumb -O2 -ffreestanding -nostdlib -nostartfiles -T "$mcu\stm32f4.ld" -I "$mcu" "$mcu\startup_stm32f4.s" "$mcu\gpio_hal.c" $c_out -o $elf_out
if ($LASTEXITCODE -ne 0) { throw "gcc failed" }

Write-Host "[3/3] size" -ForegroundColor Cyan
& arm-none-eabi-size $elf_out
Write-Host "OK: $elf_out" -ForegroundColor Green
