# Cross-compile Aster -> Linux x86-64 ELF using Zig (no WSL/virtualization needed)
param(
    [Parameter(Mandatory=$true)] [string]$AstFile,
    [string]$OutName = $null
)
$AstFile = (Resolve-Path -LiteralPath $AstFile -EA Stop).Path
$astrc = '.\target\release\asterc.exe'
$zig = (Get-ChildItem 'C:\Users\hp\zig' -Recurse -Filter 'zig.exe' -EA SilentlyContinue | Select-Object -First 1).FullName

if (-not (Test-Path $astrc)) { Write-Error "astrc not found: $astrc"; exit 1 }
if (-not $zig) { Write-Error "zig.exe not found under C:\Users\hp\zig"; exit 1 }

$base = [IO.Path]::GetFileNameWithoutExtension($AstFile)
if (-not $OutName) { $OutName = "${base}_linux" }

$c_file = [IO.Path]::ChangeExtension($AstFile, '.c')
$out_file = Join-Path ([IO.Path]::GetDirectoryName($AstFile)) $OutName

Write-Host "[1/3] Aster -> C: $AstFile"
& $astrc $AstFile --target host -o $c_file
if ($LASTEXITCODE -ne 0) { Write-Error "asterc failed"; exit 1 }

Write-Host "[2/3] C -> Linux x86-64 ELF (zig cc)"
& $zig cc -target x86_64-linux-gnu -O2 $c_file -o $out_file
if ($LASTEXITCODE -ne 0) { Write-Error "zig cc failed"; exit 1 }

Write-Host "[3/3] Verify"
$size = (Get-Item $out_file).Length
$header = [IO.File]::ReadAllBytes($out_file)[0..19]
$magic = [Text.Encoding]::ASCII.GetString($header[1..3])
$class = $header[4]
$machine = "{0:X2}{1:X2}" -f $header[18], $header[19]

Write-Host ""
$ok = ($magic -eq 'ELF') -and ($class -eq 2) -and ($machine -eq '3E00' -or $machine -eq '3E')
if ($ok) {
    Write-Host "SUCCESS: Linux ELF binary" -ForegroundColor Green
    Write-Host "  File:    $out_file"
    Write-Host "  Size:    $size bytes"
    Write-Host "  Magic:   $magic  (ELF)"
    Write-Host "  Class:   $class  (2 = 64-bit)"
    Write-Host "  Machine: $machine (3E = x86-64)"
} else {
    Write-Host "PARTIAL: check header" -ForegroundColor Yellow
    Write-Host "  Magic=$magic Class=$class Machine=$machine"
    Write-Host "  File: $out_file"
}
