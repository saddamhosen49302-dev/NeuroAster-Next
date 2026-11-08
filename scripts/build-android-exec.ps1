# Build Aster -> Android ARM (executable, runs via adb shell)
# Usage: .\build-android-exec.ps1 -AstFile <path> [-Abi armv7|arm64]
param(
    [Parameter(Mandatory=$true)] [string]$AstFile,
    [ValidateSet('armv7','arm64')] [string]$Abi = 'armv7'
)
$AstFile = (Resolve-Path -LiteralPath $AstFile -EA Stop).Path
$ndk_root = 'C:\Users\hp\AppData\Local\Android\android-ndk-r25c'
$astrc = '.\target\release\asterc.exe'

if (-not (Test-Path $astrc)) { Write-Error "astrc not found"; exit 1 }

$clang_name = if ($Abi -eq 'armv7') { 'armv7a-linux-androideabi21-clang.cmd' } else { 'aarch64-linux-android21-clang.cmd' }
$clang = "$ndk_root\toolchains\llvm\prebuilt\windows-x86_64\bin\$clang_name"
if (-not (Test-Path $clang)) { Write-Error "clang not found: $clang"; exit 1 }

$base = [IO.Path]::GetFileNameWithoutExtension($AstFile)
$c_file = [IO.Path]::ChangeExtension($AstFile, '.c')
$out_file = Join-Path ([IO.Path]::GetDirectoryName($AstFile)) "${base}_android_$Abi"

Write-Host "[1/2] Aster -> C: $AstFile"
& $astrc $AstFile --target host -o $c_file
if ($LASTEXITCODE -ne 0) { Write-Error "asterc failed"; exit 1 }

Write-Host "[2/2] C -> Android $Abi executable"
& $clang -O2 $c_file -o $out_file
if ($LASTEXITCODE -ne 0) { Write-Error "clang failed"; exit 1 }

$size = (Get-Item $out_file).Length
$header = [IO.File]::ReadAllBytes($out_file)[0..19]
$magic = [Text.Encoding]::ASCII.GetString($header[1..3])
$class = $header[4]
$machine = "{0:X2}{1:X2}" -f $header[18], $header[19]

$class_str = if ($class -eq 1) { '32-bit' } else { '64-bit' }
$machine_str = switch ($machine) { '2800' { 'ARMv7' } 'B700' { 'ARM64' } default { "unknown ($machine)" } }

Write-Host ""
Write-Host "SUCCESS: $out_file" -ForegroundColor Green
Write-Host "  Size:    $size bytes"
Write-Host "  Magic:   $magic"
Write-Host "  Class:   $class ($class_str)"
Write-Host "  Machine: $machine ($machine_str)"
Write-Host ""
Write-Host "Deploy: adb push `"$out_file`" /data/local/tmp/"
Write-Host "Run:    adb shell chmod 755 /data/local/tmp/$(Split-Path $out_file -Leaf)"
Write-Host "        adb shell /data/local/tmp/$(Split-Path $out_file -Leaf)"
