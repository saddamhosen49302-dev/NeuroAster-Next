param(
    [string]$AstFile = "C:\Users\hp\NeuroAster-Next\codegen_backends\app_config_demo.ast",
    [string]$OutDir  = "C:\Users\hp\NeuroAster-Next\codegen_backends\cross_release"
)

$ErrorActionPreference = "Stop"
$CodegenDir = "C:\Users\hp\NeuroAster-Next\codegen_backends"
$PythonExe  = "C:\Users\hp\NeuroAster-Next\.venv-rag\Scripts\python.exe"
$CompilerPy = Join-Path $CodegenDir "compile_ast_all.py"

if (-not (Test-Path $AstFile)) {
    throw "AST ফাইল পাওয়া যায়নি: $AstFile"
}

New-Item -ItemType Directory -Path $OutDir -Force | Out-Null
$Stem = [System.IO.Path]::GetFileNameWithoutExtension($AstFile)

Write-Host "=== [Step 1] Compiling .ast to Portable C + Multi-Backend ===" -ForegroundColor Cyan
& $PythonExe $CompilerPy $AstFile $OutDir
$CFile = Join-Path $OutDir "$Stem.c"

Write-Host "`n=== [Step 2] Detecting Cross-Compilation Toolchains ===" -ForegroundColor Cyan
$ZigCmd   = Get-Command zig -ErrorAction SilentlyContinue
$ClangCmd = Get-Command clang -ErrorAction SilentlyContinue
$GccCmd   = Get-Command gcc -ErrorAction SilentlyContinue

$NdkClang = $null
$NdkCandidates = @()
if ($env:ANDROID_NDK_HOME) { $NdkCandidates += $env:ANDROID_NDK_HOME }
if ($env:ANDROID_NDK_ROOT) { $NdkCandidates += $env:ANDROID_NDK_ROOT }
if ($env:ANDROID_HOME -and (Test-Path "$env:ANDROID_HOME\ndk")) {
    $NdkCandidates += (Get-ChildItem "$env:ANDROID_HOME\ndk" -Directory | Sort-Object Name -Descending | Select-Object -ExpandProperty FullName)
}
$DefaultAndroidSdkNdk = "$env:LOCALAPPDATA\Android\Sdk\ndk"
if (Test-Path $DefaultAndroidSdkNdk) {
    $NdkCandidates += (Get-ChildItem $DefaultAndroidSdkNdk -Directory | Sort-Object Name -Descending | Select-Object -ExpandProperty FullName)
}
if (Test-Path "C:\android-ndk-r25c\android-ndk-r25c") {
    $NdkCandidates += "C:\android-ndk-r25c\android-ndk-r25c"
}

foreach ($ndkDir in $NdkCandidates) {
    $found = Get-ChildItem -Path "$ndkDir\toolchains\llvm\prebuilt\windows-x86_64\bin" -Filter "aarch64-linux-android*-clang.cmd" -ErrorAction SilentlyContinue |
             Sort-Object Name -Descending | Select-Object -First 1
    if ($found) {
        $NdkClang = $found.FullName
        break
    }
}

Write-Host ("  - Zig      : " + ($(if ($ZigCmd) { $ZigCmd.Source } else { "Not found" })))
Write-Host ("  - Clang    : " + ($(if ($ClangCmd) { $ClangCmd.Source } else { "Not found" })))
Write-Host ("  - GCC      : " + ($(if ($GccCmd) { $GccCmd.Source } else { "Not found" })))
Write-Host ("  - NDK Clang: " + ($(if ($NdkClang) { $NdkClang } else { "Not found" })))

Write-Host "`n=== [Step 3] Building Windows, Linux & Android (CLI + libaster.so) ===" -ForegroundColor Cyan

# (A) Windows (x86_64-windows-gnu)
$WinOut = Join-Path $OutDir "${Stem}_windows_x64.exe"
if ($ZigCmd) {
    & $ZigCmd.Source cc -target x86_64-windows-gnu $CFile -I"$CodegenDir" -O2 -o $WinOut
} elseif ($ClangCmd) {
    & $ClangCmd.Source $CFile -I"$CodegenDir" -O2 -o $WinOut
} elseif ($GccCmd) {
    & $GccCmd.Source $CFile -I"$CodegenDir" -O2 -o $WinOut
}
if (Test-Path $WinOut) {
    Write-Host "[OK] Windows Binary   : $WinOut" -ForegroundColor Green
}

# (B) Linux (x86_64-linux-musl ELF)
$LinuxOut = Join-Path $OutDir "${Stem}_linux_x64"
if ($ZigCmd) {
    & $ZigCmd.Source cc -target x86_64-linux-musl $CFile -I"$CodegenDir" -O2 -o $LinuxOut
    if ($LASTEXITCODE -eq 0 -and (Test-Path $LinuxOut)) {
        Write-Host "[OK] Linux ELF        : $LinuxOut" -ForegroundColor Green
    }
}

# (C) Android Executable + Android App Shared Library (libaster.so)
$AndroidBinOut = Join-Path $OutDir "${Stem}_android_arm64"
$AndroidLibDir = Join-Path $OutDir "jniLibs\arm64-v8a"
New-Item -ItemType Directory -Path $AndroidLibDir -Force | Out-Null
$AndroidSoOut  = Join-Path $AndroidLibDir "libaster.so"

if ($NdkClang) {
    & $NdkClang $CFile -I"$CodegenDir" -O2 -o $AndroidBinOut
    if ($LASTEXITCODE -eq 0 -and (Test-Path $AndroidBinOut)) {
        Write-Host "[OK] Android CLI      : $AndroidBinOut" -ForegroundColor Green
    }
    & $NdkClang -shared -fPIC $CFile -I"$CodegenDir" -O2 -o $AndroidSoOut
    if ($LASTEXITCODE -eq 0 -and (Test-Path $AndroidSoOut)) {
        Write-Host "[OK] Android JNI .so  : $AndroidSoOut (Ready for Android Studio jniLibs/arm64-v8a)" -ForegroundColor Green
    }
} elseif ($ZigCmd) {
    & $ZigCmd.Source cc -target aarch64-linux-musl $CFile -I"$CodegenDir" -O2 -o $AndroidBinOut
    & $ZigCmd.Source cc -target aarch64-linux-musl -shared -fPIC $CFile -I"$CodegenDir" -O2 -o $AndroidSoOut
}

Write-Host "`n=== [Step 4] Verifying Generated Artifacts ===" -ForegroundColor Cyan
$Artifacts = @(Get-ChildItem $OutDir -File | Where-Object { $_.Name -like "${Stem}_*" -and $_.Extension -ne ".pdb" })
if (Test-Path $AndroidSoOut) { $Artifacts += (Get-Item $AndroidSoOut) }

$Artifacts | ForEach-Object {
    $bytes = [System.IO.File]::ReadAllBytes($_.FullName)
    $magic = if ($bytes.Length -ge 4 -and $bytes[0] -eq 0x4D -and $bytes[1] -eq 0x5A) {
        "Windows PE (MZ)"
    } elseif ($bytes.Length -ge 4 -and $bytes[0] -eq 0x7F -and $bytes[1] -eq 0x45 -and $bytes[2] -eq 0x4C -and $bytes[3] -eq 0x46) {
        $type = if ($bytes.Length -ge 18) { [BitConverter]::ToUInt16($bytes, 16) } else { 0 }
        $arch = if ($bytes.Length -ge 20) { [BitConverter]::ToUInt16($bytes, 18) } else { 0 }
        $kindStr = if ($type -eq 3) { "Shared Object / PIE" } else { "Executable" }
        if ($arch -eq 0x3E) { "Linux ELF x86_64 ($kindStr)" } elseif ($arch -eq 0xB7) { "Android ELF ARM64 ($kindStr)" } else { "ELF" }
    } else {
        "Other"
    }
    [PSCustomObject]@{
        Artifact = $_.Name
        Size     = $_.Length
        Format   = $magic
    }
} | Format-Table -AutoSize

if (Test-Path $WinOut) {
    Write-Host "=== Running Windows Release Binary ===" -ForegroundColor Green
    & $WinOut --config-mode
}
