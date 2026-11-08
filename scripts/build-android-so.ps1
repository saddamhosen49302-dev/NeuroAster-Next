# Cross-compile Aster -> Android ARM64 .so
# Requires: Android NDK extracted at C:\Users\hp\AppData\Local\Android\android-ndk-r25c
param(
    [Parameter(Mandatory=$true)]
    [string]$AstFile,
    [string]$OutName = $null
)
# Resolve to absolute path (fixes .NET method CWD mismatch)
$AstFile = (Resolve-Path -LiteralPath $AstFile -EA Stop).Path

$ndk_root = 'C:\Users\hp\AppData\Local\Android\android-ndk-r25c'
$clang = "$ndk_root\toolchains\llvm\prebuilt\windows-x86_64\bin\aarch64-linux-android21-clang.cmd"
$astrc = '.\target\release\asterc.exe'

if (-not (Test-Path $clang)) { Write-Error "NDK clang not found: $clang"; exit 1 }
if (-not (Test-Path $astrc)) { Write-Error "astrc not found: $astrc"; exit 1 }
if (-not (Test-Path $AstFile)) { Write-Error "Ast file not found: $AstFile"; exit 1 }

$base = [IO.Path]::GetFileNameWithoutExtension($AstFile)
if (-not $OutName) { $OutName = "lib$base.so" }

$c_file = [IO.Path]::ChangeExtension($AstFile, '.c')
$so_file = Join-Path ([IO.Path]::GetDirectoryName($AstFile)) $OutName

Write-Host "[1/2] Aster -> C: $AstFile -> $c_file"
& $astrc $AstFile --target host -o $c_file
if ($LASTEXITCODE -ne 0) { Write-Error "asterc failed"; exit 1 }

Write-Host "[2/2] C -> Android .so (ARM64): $c_file -> $so_file"
& $clang -shared -fPIC -O2 $c_file -o $so_file
if ($LASTEXITCODE -ne 0) { Write-Error "clang failed"; exit 1 }

$size = (Get-Item $so_file).Length
$header = [IO.File]::ReadAllBytes($so_file)[0..19]
$format = [Text.Encoding]::ASCII.GetString($header[1..3])
$machine = "{0:X2}{1:X2}" -f $header[18], $header[19]
Write-Host ""
Write-Host "SUCCESS: $so_file ($size bytes)" -ForegroundColor Green
Write-Host "  Format:  $format  (expect ELF)"
Write-Host "  Machine: $machine (expect B7 = ARM64)"
