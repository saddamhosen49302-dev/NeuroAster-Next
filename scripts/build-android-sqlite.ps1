# Build + deploy SQLite test to Android ARMv7 phone
param(
    [string]$AstFile = '.\smoke_tests\53_ffi_sqlite_android.ast',
    [string]$DbName = 'aster_ffi_write.db'
)
$ErrorActionPreference = 'Stop'
$AstFile = (Resolve-Path -LiteralPath $AstFile).Path

$ndk = 'C:\Users\hp\AppData\Local\Android\android-ndk-r25c'
$clang = "$ndk\toolchains\llvm\prebuilt\windows-x86_64\bin\armv7a-linux-androideabi21-clang.cmd"
$astrc = '.\target\release\asterc.exe'
$adb = "$env:LOCALAPPDATA\Android\Sdk\platform-tools\adb.exe"

# 1. Aster -> C
$cFile = [IO.Path]::ChangeExtension($AstFile, '.c')
$binFile = [IO.Path]::ChangeExtension($AstFile, '.android_armv7')
Write-Host "[1/4] Aster -> C: $AstFile"
& $astrc $AstFile --target host -o $cFile
if ($LASTEXITCODE -ne 0) { throw "asterc failed" }

# 2. Pull libsqlite.so from device (once, cache)
$libCache = "$env:TEMP\libsqlite_android.so"
if (-not (Test-Path $libCache)) {
    Write-Host "[2/4] Pulling libsqlite.so from device (first time)"
    & $adb pull /system/lib/libsqlite.so $libCache
    if ($LASTEXITCODE -ne 0) { throw "adb pull failed" }
} else {
    Write-Host "[2/4] libsqlite.so cached at $libCache"
}

# 3. C -> ARMv7 ELF
Write-Host "[3/4] C -> ARMv7 ELF: $binFile"
& $clang $cFile $libCache -o $binFile
if ($LASTEXITCODE -ne 0) { throw "clang failed" }

# 4. Push + run
$binName = Split-Path $binFile -Leaf
Write-Host "[4/4] Push to phone + run"
& $adb push $binFile "/data/local/tmp/$binName"
& $adb shell "chmod 755 /data/local/tmp/$binName"
& $adb shell "rm -f /data/local/tmp/$DbName"
Write-Host "--- output ---"
& $adb shell "cd /data/local/tmp && ./$binName"
Write-Host "--- DB file ---"
& $adb shell "ls -la /data/local/tmp/$DbName"
& $adb shell "od -c /data/local/tmp/$DbName 2>/dev/null | head -1"
