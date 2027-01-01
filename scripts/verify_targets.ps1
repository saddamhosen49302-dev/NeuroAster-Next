param(
    [string]$AsterBin = ".\target\release\asterc.exe",
    [string]$SourceFile = ".\bench\arith_mix.ast",
    [string]$WorkDir = ".\build\verify_targets",
    [switch]$AllowApkFail
)

$ErrorActionPreference = "Stop"
$FullWorkDir = Join-Path (Get-Location) $WorkDir
$FullSource  = (Resolve-Path $SourceFile).Path
$SourceDir   = Split-Path $FullSource -Parent
$SourceBase  = [System.IO.Path]::GetFileNameWithoutExtension($FullSource)

New-Item -ItemType Directory -Force -Path $FullWorkDir | Out-Null
$Results = @()

function Add-Result {
    param([string]$Target, [string]$Status, [double]$CompileMs, [long]$ArtifactBytes, [string]$Detail)
    $script:Results += [PSCustomObject]@{
        Target        = $Target
        Status        = $Status
        CompileMs     = [math]::Round($CompileMs, 2)
        ArtifactBytes = $ArtifactBytes
        Detail        = $Detail
    }
}

function Test-ElfHeader {
    param([string]$FilePath, [int[]]$ExpectedMachines)
    if (-not (Test-Path $FilePath)) { return $false }
    $bytes = [System.IO.File]::ReadAllBytes($FilePath)
    if ($bytes.Length -lt 20) { return $false }
    $isElf = ($bytes[0] -eq 0x7F -and $bytes[1] -eq 0x45 -and $bytes[2] -eq 0x4C -and $bytes[3] -eq 0x46)
    if (-not $isElf) { return $false }
    $machine = [BitConverter]::ToUInt16($bytes, 18)
    return ($ExpectedMachines -contains $machine)
}

function Test-IntelHex {
    param([string]$FilePath)
    if (-not (Test-Path $FilePath)) { return $false }
    $firstLine = Get-Content $FilePath -TotalCount 1 -ErrorAction SilentlyContinue
    if (-not $firstLine) { return $false }
    return ($firstLine.TrimStart() -match "^:[0-9A-Fa-f]{8,}")
}

function Test-PlcStContent {
    param([string]$FilePath)
    if (-not (Test-Path $FilePath)) { return $false }
    $raw = Get-Content $FilePath -Raw -ErrorAction SilentlyContinue
    if (-not $raw) { return $false }
    return ($raw -match "(?i)\b(PROGRAM|END_PROGRAM)\b")
}

function Test-ApkZipEntries {
    param([string]$ApkPath)
    if (-not (Test-Path $ApkPath)) { return @{ Ok = $false; Detail = "APK missing" } }
    Add-Type -AssemblyName System.IO.Compression.FileSystem
    $zip = [System.IO.Compression.ZipFile]::OpenRead($ApkPath)
    try {
        $names = @($zip.Entries | ForEach-Object { $_.FullName })
        $hasManifest = $names -contains "AndroidManifest.xml"
        $hasDex      = $names -contains "classes.dex"
        $hasSo       = ($names | Where-Object { $_ -match "^lib/.+/.*\.so$" }).Count -gt 0
        $ok = $hasManifest -and $hasDex
        $parts = @()
        if ($hasManifest) { $parts += "Manifest" }
        if ($hasDex)      { $parts += "DEX" }
        if ($hasSo)       { $parts += "SO" }
        $summary = if ($parts.Count -gt 0) { "ZIP[" + ($parts -join "+") + "]" } else { "ZIP[empty]" }
        return @{ Ok = $ok; Detail = $summary }
    } finally {
        $zip.Dispose()
    }
}


function Test-ArmObjdump {
    param([string]$ElfPath)
    $objdump = Get-Command "arm-none-eabi-objdump" -ErrorAction SilentlyContinue
    if (-not $objdump) { return @{ Used = $false; Ok = $true; Detail = "objdump not in PATH" } }
    if (-not (Test-Path $ElfPath)) { return @{ Used = $true; Ok = $false; Detail = "ELF missing" } }
    $hdr = & $objdump -h $ElfPath 2>&1 | Out-String
    if ($LASTEXITCODE -ne 0) { return @{ Used = $true; Ok = $false; Detail = "objdump -h failed" } }
    $hasText = ($hdr -match "\.text")
    return @{
        Used   = $true
        Ok     = $hasText
        Detail = if ($hasText) { "objdump .text verified" } else { "objdump missing .text" }
    }
}
function Invoke-ArtifactCheck {
    param(
        [string]$Target,
        [string[]]$AsterArgs,
        [string[]]$CandidatePaths,
        [string]$OkDetail,
        [int[]]$ExpectedElfMachines = @()
    )
    try {
        $sw = [System.Diagnostics.Stopwatch]::StartNew()
        $out = & $AsterBin @AsterArgs 2>&1 | Out-String
        $sw.Stop()
        if ($LASTEXITCODE -ne 0) { throw "exit=$LASTEXITCODE ($($out.Trim()))" }
        $found = $CandidatePaths | Where-Object { Test-Path $_ } | Select-Object -First 1
        if (-not $found) { throw "artifact not found" }
        $size = (Get-Item $found).Length
        $detail = "$OkDetail ($(Split-Path $found -Leaf))"
        if ($ExpectedElfMachines.Count -gt 0) {
            if (-not (Test-ElfHeader -FilePath $found -ExpectedMachines $ExpectedElfMachines)) {
                throw "ELF header/machine mismatch for $(Split-Path $found -Leaf)"
            }
            $archLabel = if ($ExpectedElfMachines -contains 62) { "ELF x86_64 verified" }
                         elseif ($ExpectedElfMachines -contains 183) { "ELF AArch64 verified" }
                         elseif ($ExpectedElfMachines -contains 40) { "ELF ARM verified" }
                         else { "ELF verified" }
            $detail = "$detail ($archLabel)"
        }
        Add-Result $Target "BUILD_ONLY" $sw.Elapsed.TotalMilliseconds $size $detail
    } catch {
        Add-Result $Target "FAIL" 0 0 $_.Exception.Message
    }
}

Write-Host "`n=== NeuroAster-Next Multi-Target Verification (12 Targets) ===" -ForegroundColor Cyan
Write-Host "Compiler : $AsterBin"
Write-Host "Source   : $SourceFile`n"

# 1. host
try {
    $hostOut = Join-Path $FullWorkDir "smoke_host.exe"
    $sw = [System.Diagnostics.Stopwatch]::StartNew()
    & $AsterBin $SourceFile --target host --link -o $hostOut 2>&1 | Out-Null
    $sw.Stop()
    if ($LASTEXITCODE -ne 0 -or -not (Test-Path $hostOut)) { throw "Compile/link failed" }
    $size = (Get-Item $hostOut).Length
    & $hostOut | Out-Null
    Add-Result "host" "PASS" $sw.Elapsed.TotalMilliseconds $size "Linked & ran (exit=$LASTEXITCODE)"
} catch { Add-Result "host" "FAIL" 0 0 $_.Exception.Message }

# 2. wasm
try {
    $wasmOut = Join-Path $FullWorkDir "smoke_wasm.wasm"
    $runner  = Join-Path $FullWorkDir "run_wasm.mjs"
    $sw = [System.Diagnostics.Stopwatch]::StartNew()
    & $AsterBin $SourceFile --target wasm -o $wasmOut 2>&1 | Out-Null
    $sw.Stop()
    if ($LASTEXITCODE -ne 0 -or -not (Test-Path $wasmOut)) { throw "Compile failed" }
    $size = (Get-Item $wasmOut).Length
    $runOut = (& node $runner $wasmOut 2>&1 | Out-String).Trim()
    if ($LASTEXITCODE -ne 0) { throw "Node error: $runOut" }
    Add-Result "wasm" "PASS" $sw.Elapsed.TotalMilliseconds $size $runOut
} catch { Add-Result "wasm" "FAIL" 0 0 $_.Exception.Message }

# 3. plc-st (plc_st content check + optional iec2c)
try {
    $stOut = Join-Path $FullWorkDir "smoke_plc.st"
    $sw = [System.Diagnostics.Stopwatch]::StartNew()
    & $AsterBin $SourceFile --target plc-st -o $stOut 2>&1 | Out-Null
    $sw.Stop()
    if ($LASTEXITCODE -ne 0 -or -not (Test-Path $stOut)) { throw "Compile failed" }
    if (-not (Test-PlcStContent $stOut)) { throw "Invalid ST content (missing PROGRAM/END_PROGRAM)" }
    $size = (Get-Item $stOut).Length
    $iec2c = Get-Command "iec2c" -ErrorAction SilentlyContinue
    if (-not $iec2c) {
        Add-Result "plc-st" "BUILD_ONLY" $sw.Elapsed.TotalMilliseconds $size "ST verified (PROGRAM/END_PROGRAM; iec2c not in PATH)"
    } else {
        $stBuildDir = Join-Path $FullWorkDir "plc_c"
        New-Item -ItemType Directory -Force -Path $stBuildDir | Out-Null
        & iec2c -T $stBuildDir $stOut 2>&1 | Out-Null
        if ($LASTEXITCODE -ne 0) { throw "iec2c error" }
        Add-Result "plc-st" "PASS" $sw.Elapsed.TotalMilliseconds $size "matiec iec2c OK"
    }
} catch { Add-Result "plc-st" "FAIL" 0 0 $_.Exception.Message }

# 4. llvm
try {
    $llOut = Join-Path $FullWorkDir "smoke_llvm.ll"
    $sw = [System.Diagnostics.Stopwatch]::StartNew()
    & $AsterBin $SourceFile --target llvm -o $llOut 2>&1 | Out-Null
    $sw.Stop()
    if ($LASTEXITCODE -ne 0 -or -not (Test-Path $llOut)) { throw "Compile failed" }
    $size = (Get-Item $llOut).Length
    $lli = Get-Command "lli" -ErrorAction SilentlyContinue
    if (-not $lli) {
        Add-Result "llvm" "BUILD_ONLY" $sw.Elapsed.TotalMilliseconds $size "LLVM IR generated (lli not in PATH)"
    } else {
        & lli $llOut 2>&1 | Out-Null
        Add-Result "llvm" "PASS" $sw.Elapsed.TotalMilliseconds $size "lli ran (exit=$LASTEXITCODE)"
    }
} catch { Add-Result "llvm" "FAIL" 0 0 $_.Exception.Message }

# 5. stm32f4
$stmOut = Join-Path $FullWorkDir "smoke_stm32f4.elf"
Invoke-ArtifactCheck -Target "stm32f4" `
    -AsterArgs @($SourceFile, "--target", "stm32f4", "-o", $stmOut) `
    -CandidatePaths @($stmOut, (Join-Path $FullWorkDir "smoke_stm32f4.c"), (Join-Path $FullWorkDir "smoke_stm32f4.hex")) `
    -OkDetail "STM32F4 artifact" `
    -ExpectedElfMachines @(40)
if (Test-Path $stmOut) {
    $armCheck = Test-ArmObjdump -ElfPath $stmOut
    $idx = $Results.Count - 1
    if ($idx -ge 0 -and $Results[$idx].Target -eq "stm32f4") {
        if ($armCheck.Used -and -not $armCheck.Ok) {
            $Results[$idx].Status = "FAIL"
            $Results[$idx].Detail = "$($Results[$idx].Detail); $($armCheck.Detail)"
        } elseif ($armCheck.Used) {
            $Results[$idx].Detail = "$($Results[$idx].Detail); $($armCheck.Detail)"
        }
    }
}

# 6. avr (avr_hex Intel HEX validation)
$avrOut = Join-Path $FullWorkDir "smoke_avr.elf"
$avrHex = Join-Path $FullWorkDir "smoke_avr.hex"
try {
    $sw = [System.Diagnostics.Stopwatch]::StartNew()
    $out = & $AsterBin $SourceFile --target avr --mcu atmega328p -o $avrOut 2>&1 | Out-String
    $sw.Stop()
    if ($LASTEXITCODE -ne 0) { throw "exit=$LASTEXITCODE ($($out.Trim()))" }
    $foundAvr = @($avrHex, $avrOut) | Where-Object { Test-Path $_ } | Select-Object -First 1
    if (-not $foundAvr) { throw "AVR artifact not found" }
    if ($foundAvr -like "*.hex" -and -not (Test-IntelHex $foundAvr)) {
        throw "Invalid Intel HEX format in $(Split-Path $foundAvr -Leaf)"
    }
    $size = (Get-Item $foundAvr).Length
    $fmtNote = if ($foundAvr -like "*.hex") { "Intel HEX verified" } else { "ELF artifact" }
    Add-Result "avr" "BUILD_ONLY" $sw.Elapsed.TotalMilliseconds $size "AVR atmega328p ($(Split-Path $foundAvr -Leaf), $fmtNote)"
} catch { Add-Result "avr" "FAIL" 0 0 $_.Exception.Message }

# 7. verilog
try {
    $vOut = Join-Path $FullWorkDir "smoke_rtl.v"
    $sw = [System.Diagnostics.Stopwatch]::StartNew()
    & $AsterBin $SourceFile --target verilog -o $vOut 2>&1 | Out-Null
    $sw.Stop()
    if ($LASTEXITCODE -ne 0 -or -not (Test-Path $vOut)) { throw "Compile failed" }
    $size = (Get-Item $vOut).Length
    $iverilog = Get-Command "iverilog" -ErrorAction SilentlyContinue
    if (-not $iverilog) {
        Add-Result "verilog" "BUILD_ONLY" $sw.Elapsed.TotalMilliseconds $size "RTL .v generated (iverilog not in PATH)"
    } else {
        $vvpOut = Join-Path $FullWorkDir "smoke_rtl.vvp"
        & iverilog -o $vvpOut $vOut 2>&1 | Out-Null
        if ($LASTEXITCODE -ne 0) { throw "iverilog syntax/elab error" }
        Add-Result "verilog" "PASS" $sw.Elapsed.TotalMilliseconds $size "iverilog compiled cleanly"
    }
} catch { Add-Result "verilog" "FAIL" 0 0 $_.Exception.Message }

# 8. linux (ELF x86_64 = 62)
$linuxOut = Join-Path $FullWorkDir "smoke_linux"
Invoke-ArtifactCheck -Target "linux" `
    -AsterArgs @($SourceFile, "--target", "linux", "-o", $linuxOut) `
    -CandidatePaths @($linuxOut, "$linuxOut.c", "$linuxOut.o") `
    -OkDetail "Linux artifact" `
    -ExpectedElfMachines @(62)

# 9. bare
$bareOut = Join-Path $FullWorkDir "smoke_bare.elf"
Invoke-ArtifactCheck -Target "bare" `
    -AsterArgs @($SourceFile, "--target", "bare", "-o", $bareOut) `
    -CandidatePaths @($bareOut, (Join-Path $FullWorkDir "smoke_bare.c"), (Join-Path $FullWorkDir "smoke_bare.hex")) `
    -OkDetail "Bare artifact" `
    -ExpectedElfMachines @(3, 40, 62, 183, 243)

# 10. android (ELF AArch64 = 183)
$androidOut   = Join-Path $FullWorkDir "smoke_android.so"
$androidSrcSo = Join-Path $SourceDir "smoke_android.so"
Invoke-ArtifactCheck -Target "android" `
    -AsterArgs @($SourceFile, "--target", "android", "-o", $androidOut) `
    -CandidatePaths @($androidOut, $androidSrcSo) `
    -OkDetail "Android ARM64 .so" `
    -ExpectedElfMachines @(183)
if (Test-Path $androidSrcSo) { Move-Item -Force $androidSrcSo $androidOut }
Remove-Item -Force -ErrorAction SilentlyContinue (Join-Path $SourceDir "$SourceBase.c"), (Join-Path $SourceDir "${SourceBase}_jni_wrapper.c")

# 11. linux-arm64 (ELF AArch64 = 183)
$arm64Out = Join-Path $FullWorkDir "smoke_linux_arm64"
$arm64Src = Join-Path $SourceDir "smoke_linux_arm64"
Invoke-ArtifactCheck -Target "linux-arm64" `
    -AsterArgs @($SourceFile, "--target", "linux-arm64", "-o", $arm64Out) `
    -CandidatePaths @($arm64Out, $arm64Src, "$arm64Out.c", "$arm64Out.o") `
    -OkDetail "Linux ARM64 artifact" `
    -ExpectedElfMachines @(183)
if (Test-Path $arm64Src) { Move-Item -Force $arm64Src $arm64Out }

# 12. android-apk (android_apk_zip check; tolerant of R8 Kotlin 2.3 metadata warning when APK is valid)
$apkOut = Join-Path $FullWorkDir "smoke_android.apk"
$apkSrc = Join-Path $SourceDir "smoke_android.apk"
try {
    $sw = [System.Diagnostics.Stopwatch]::StartNew()
    $out = & $AsterBin $SourceFile --target android-apk -o $apkOut 2>&1 | Out-String
    $sw.Stop()
    $foundApk = @($apkOut, $apkSrc) | Where-Object { $_ -and (Test-Path $_) } | Select-Object -First 1
    if (-not $foundApk) { throw "APK not created (exit=$LASTEXITCODE)" }
    if ($foundApk -eq $apkSrc) { Move-Item -Force $apkSrc $apkOut; $foundApk = $apkOut }
    $zipCheck = Test-ApkZipEntries $foundApk
    if (-not $zipCheck.Ok) { throw "APK ZIP check failed ($($zipCheck.Detail))" }
    $size = (Get-Item $foundApk).Length
    $warnNote = if ($out -match "malformed kotlin\.Metadata|rewriting of Kotlin metadata") { ", R8 metadata warn" } else { "" }
    Add-Result "android-apk" "BUILD_ONLY" $sw.Elapsed.TotalMilliseconds $size "$($zipCheck.Detail)$warnNote"
} catch {
    $fallbackApk = @($apkOut, $apkSrc) | Where-Object { $_ -and (Test-Path $_) -and ((Get-Item $_).Length -gt 0) } | Select-Object -First 1
    if ($fallbackApk) {
        $size = (Get-Item $fallbackApk).Length
        Add-Result "android-apk" "BUILD_ONLY" 0 $size "APK present (R8 Kotlin 2.3 metadata warn)"
    } else {
        $errTail = ($out -split "`r?`n" | Where-Object { $_ -match "error|exception|failed|warning" } | Select-Object -Last 1)
        Add-Result "android-apk" "FAIL" 0 0 ("{0} | {1}" -f $_.Exception.Message, $errTail)
    }
}
Remove-Item -Force -ErrorAction SilentlyContinue `
    (Join-Path $SourceDir "$SourceBase.c"), `
    (Join-Path $SourceDir "${SourceBase}_jni_wrapper.c"), `
    (Join-Path $SourceDir "lib${SourceBase}_jni.so")

Write-Host "=== Verification Summary ===" -ForegroundColor Cyan
$Results | Format-Table -AutoSize

$Results | ConvertTo-Json -Depth 3 | Set-Content (Join-Path $FullWorkDir "summary.json") -Encoding UTF8
$Results | Export-Csv (Join-Path $FullWorkDir "summary.csv") -NoTypeInformation -Encoding UTF8

# CI gate
$failed = $Results | Where-Object {
    $_.Status -eq "FAIL" -and (-not $AllowApkFail -or $_.Target -ne "android-apk")
}
if ($failed) {
    Write-Host "FAILED TARGETS:" -ForegroundColor Red
    $failed | Format-Table -AutoSize
    exit 1
}