# tools/fpga/build-ice40.ps1
# Generate iCE40 UP5K bitstream from Verilog or .ast
# NOTE: If your Verilog contains multiple modules (e.g., primitive library + top),
# pass -Top explicitly (e.g., -Top snn_layer). Default -Top "top" may pick the wrong module.
# NOTE: Multi-module Verilog — pass -Top explicitly (e.g., -Top snn_layer).
# Default -Top "top" may pick the wrong module if file has multiple.
param(
    [Parameter(Mandatory=$true)][string]$Input,
    [string]$Top = "top",
    [string]$OutBit = "$env:TEMP\out.bit",
    [string]$Pcf = "$PSScriptRoot\icebreaker.pcf"
)
$env:PATH = "C:\oss-cad-suite\bin;C:\oss-cad-suite\lib;" + $env:PATH
$json = "$env:TEMP\fpga_build.json"
$asc = "$env:TEMP\fpga_build.asc"

Write-Host "[1/4] synth_ice40 ($Input)..."
& yosys -p "read_verilog -sv `"$Input`"; synth_ice40 -top $Top -json `"$json`""
if ($LASTEXITCODE -ne 0) { Write-Host "synth FAIL" -ForegroundColor Red; return }

Write-Host "[2/4] nextpnr-ice40 ($Top)..."
& nextpnr-ice40 --up5k --package sg48 --json $json --pcf $Pcf --asc $asc --freq 12 --timing-allow-fail --pcf-allow-unconstrained
if ($LASTEXITCODE -ne 0) { Write-Host "P&R FAIL" -ForegroundColor Red; return }

Write-Host "[3/4] icepack..."
& icepack $asc $OutBit
if ($LASTEXITCODE -ne 0) { Write-Host "icepack FAIL" -ForegroundColor Red; return }

Write-Host "[4/4] DONE: $OutBit ($([math]::Round((Get-Item $OutBit).Length/1024,1)) KB)" -ForegroundColor Green
Write-Host "Flash: iceprog $OutBit" -ForegroundColor Cyan