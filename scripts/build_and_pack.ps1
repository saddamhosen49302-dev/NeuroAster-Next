param(
    [string]$ProjectName = "neuroaster_demo",
    [string]$SourceFile = "",
    [string]$OutDir = ".\target\aster_web_artifacts",
    [string]$ZipOutPath = "",
    [string[]]$FilterProfiles = @() # ওয়েব বোর্ড থেকে নির্দিষ্ট প্রোফাইল পাঠালে ফিল্টার করবে, খালি থাকলে সব ৫৩টি চলবে
)

$ErrorActionPreference = "Stop"
$AstercBin = ".\target\release\asterc.exe"

# ১. সোর্স ফাইল অটো-ডিটেক্ট করা
if ([string]::IsNullOrWhiteSpace($SourceFile) -or -not (Test-Path $SourceFile)) {
    $FoundAst = Get-ChildItem -Path "." -Filter "*.ast" -Recurse |
        Where-Object { $_.FullName -notmatch "\\target\\" -and $_.Name -ne "smoke.ast" } |
        Select-Object -First 1
    if (-not $FoundAst) {
        $FoundAst = Get-ChildItem -Path "." -Filter "*.ast" -Recurse | Where-Object { $_.FullName -notmatch "\\target\\" } | Select-Object -First 1
    }
    if ($FoundAst) {
        $SourceFile = $FoundAst.FullName
        Write-Host "Using source file: $SourceFile" -ForegroundColor DarkCyan
    } else {
        throw "No .ast source file found!"
    }
}

# ২. টাইমস্ট্যাম্পড ZIP পাথ (যাতে কখনো ফাইল লক এরর না হয়)
if ([string]::IsNullOrWhiteSpace($ZipOutPath)) {
    $Stamp = Get-Date -Format "yyyyMMdd_HHmmss"
    $ZipOutPath = ".\target\${ProjectName}_53targets_${Stamp}.zip"
}

# ৩. asterc.exe-এর আসল ফ্ল্যাগ অনুযায়ী ৫৩টি বোর্ড ও টার্গেট প্রোফাইল
$All53Profiles = @(
    # --- Desktop / Host (8) ---
    @{ name="host-exe-o0";          args=@("--target","host","--emit","exe","-O0"); ext="exe" },
    @{ name="host-exe-o2";          args=@("--target","host","--emit","exe","-O2"); ext="exe" },
    @{ name="host-exe-o3";          args=@("--target","host","--emit","exe","-O3"); ext="exe" },
    @{ name="host-exe-portable";    args=@("--target","host","--emit","exe","--portable","-O2"); ext="exe" },
    @{ name="host-c-o2";            args=@("--target","host","--emit","c","-O2"); ext="c" },
    @{ name="host-c-portable";      args=@("--target","host","--emit","c","--portable"); ext="c" },
    @{ name="host-obj-o2";          args=@("--target","host","--emit","obj","-O2"); ext="obj" },
    @{ name="host-obj-o3";          args=@("--target","host","--emit","obj","-O3"); ext="obj" },

    # --- LLVM Backend (5) ---
    @{ name="llvm-ir-o0";           args=@("--target","llvm","-O0"); ext="ll" },
    @{ name="llvm-ir-o2";           args=@("--target","llvm","-O2"); ext="ll" },
    @{ name="llvm-ir-o3";           args=@("--target","llvm","-O3"); ext="ll" },
    @{ name="llvm-portable";        args=@("--target","llvm","--portable","-O2"); ext="ll" },
    @{ name="llvm-obj";             args=@("--target","llvm","--emit","obj","-O2"); ext="obj" },

    # --- WebAssembly (4) ---
    @{ name="wasm-default-o2";      args=@("--target","wasm","-O2"); ext="wasm" },
    @{ name="wasm-default-o3";      args=@("--target","wasm","-O3"); ext="wasm" },
    @{ name="wasm-portable";        args=@("--target","wasm","--portable","-O2"); ext="wasm" },
    @{ name="wasm-c-bridge";        args=@("--target","wasm","--emit","c","-O2"); ext="c" },

    # --- Mobile: Android & APK (6) ---
    @{ name="android-native-o2";    args=@("--target","android","-O2"); ext="so" },
    @{ name="android-native-o3";    args=@("--target","android","-O3"); ext="so" },
    @{ name="android-c-bridge";     args=@("--target","android","--emit","c","-O2"); ext="c" },
    @{ name="android-obj";          args=@("--target","android","--emit","obj","-O2"); ext="obj" },
    @{ name="android-apk-o2";       args=@("--target","android-apk","-O2"); ext="apk" },
    @{ name="android-apk-portable"; args=@("--target","android-apk","--portable","-O2"); ext="apk" },

    # --- FPGA / Hardware RTL Verilog (5) ---
    @{ name="verilog-rtl-o0";       args=@("--target","verilog","-O0"); ext="v" },
    @{ name="verilog-rtl-o2";       args=@("--target","verilog","-O2"); ext="v" },
    @{ name="verilog-rtl-o3";       args=@("--target","verilog","-O3"); ext="v" },
    @{ name="verilog-portable";     args=@("--target","verilog","--portable"); ext="v" },
    @{ name="verilog-formatted";    args=@("--target","verilog","--format","-O2"); ext="v" },

    # --- Industrial PLC Structured Text (4) ---
    @{ name="plc-st-o0";            args=@("--target","plc-st","-O0"); ext="st" },
    @{ name="plc-st-o2";            args=@("--target","plc-st","-O2"); ext="st" },
    @{ name="plc-st-portable";      args=@("--target","plc-st","--portable"); ext="st" },
    @{ name="plc-st-formatted";     args=@("--target","plc-st","--format"); ext="st" },

    # --- STM32F4 ARM Cortex-M4 (5) ---
    @{ name="stm32f4-hex-o2";       args=@("--target","stm32f4","--emit","hex","-O2"); ext="hex" },
    @{ name="stm32f4-hex-o3";       args=@("--target","stm32f4","--emit","hex","-O3"); ext="hex" },
    @{ name="stm32f4-c-hal";        args=@("--target","stm32f4","--emit","c","-O2"); ext="c" },
    @{ name="stm32f4-obj";          args=@("--target","stm32f4","--emit","obj","-O2"); ext="obj" },
    @{ name="stm32f4-portable";     args=@("--target","stm32f4","--portable","-O2"); ext="hex" },

    # --- Bare-Metal Embedded (4) ---
    @{ name="bare-metal-c-o2";      args=@("--target","bare","--emit","c","-O2"); ext="c" },
    @{ name="bare-metal-obj-o2";    args=@("--target","bare","--emit","obj","-O2"); ext="obj" },
    @{ name="bare-metal-hex-o2";    args=@("--target","bare","--emit","hex","-O2"); ext="hex" },
    @{ name="bare-metal-portable";  args=@("--target","bare","--portable","-O2"); ext="c" },

    # --- AVR & Arduino Boards: atmega328p, avr128da48, uno, nano, mega, leonardo (12) ---
    @{ name="avr-atmega328p-hex";   args=@("--target","avr","--mcu","atmega328p","--emit","hex","-O2"); ext="hex" },
    @{ name="avr-atmega328p-c";     args=@("--target","avr","--mcu","atmega328p","--emit","c","-O2"); ext="c" },
    @{ name="avr-avr128da48-hex";   args=@("--target","avr","--mcu","avr128da48","--emit","hex","-O2"); ext="hex" },
    @{ name="avr-avr128da48-c";     args=@("--target","avr","--mcu","avr128da48","--emit","c","-O2"); ext="c" },
    @{ name="arduino-uno-hex";      args=@("--target","avr","--mcu","uno","--emit","hex","-O2"); ext="hex" },
    @{ name="arduino-uno-c";        args=@("--target","avr","--mcu","uno","--emit","c","-O2"); ext="c" },
    @{ name="arduino-nano-hex";     args=@("--target","avr","--mcu","nano","--emit","hex","-O2"); ext="hex" },
    @{ name="arduino-nano-c";       args=@("--target","avr","--mcu","nano","--emit","c","-O2"); ext="c" },
    @{ name="arduino-mega-hex";     args=@("--target","avr","--mcu","mega","--emit","hex","-O2"); ext="hex" },
    @{ name="arduino-mega-c";       args=@("--target","avr","--mcu","mega","--emit","c","-O2"); ext="c" },
    @{ name="arduino-leonardo-hex"; args=@("--target","avr","--mcu","leonardo","--emit","hex","-O2"); ext="hex" },
    @{ name="arduino-leonardo-c";   args=@("--target","avr","--mcu","leonardo","--emit","c","-O2"); ext="c" }
)

if ($FilterProfiles.Count -gt 0) {
    $ActiveProfiles = $All53Profiles | Where-Object { $FilterProfiles -contains $_.name }
} else {
    $ActiveProfiles = $All53Profiles
}

if (Test-Path $OutDir) { Remove-Item -Recurse -Force $OutDir }
New-Item -ItemType Directory -Path $OutDir -Force | Out-Null

$ManifestArtifacts = @()
$FailedTargets = @()

Write-Host "Starting $($ActiveProfiles.Count)-Target Matrix Build via PowerShell..." -ForegroundColor Cyan

foreach ($Prof in $ActiveProfiles) {
    $ProfName = $Prof.name
    $ProfFolder = Join-Path $OutDir $ProfName
    New-Item -ItemType Directory -Path $ProfFolder -Force | Out-Null
    $OutFile = Join-Path $ProfFolder "output.$($Prof.ext)"

    try {
        $FullArgs = @($SourceFile) + $Prof.args + @("-o", $OutFile)
        $CmdOutput = & $AstercBin @FullArgs 2>&1

        if ($LASTEXITCODE -ne 0) {
            throw ($CmdOutput | Out-String).Trim()
        }

        $Files = Get-ChildItem -Path $ProfFolder -File -Recurse
        foreach ($File in $Files) {
            $Hash = (Get-FileHash -Path $File.FullName -Algorithm SHA256).Hash.ToLower()
            $RelPath = $File.FullName.Substring((Resolve-Path $OutDir).Path.Length + 1).Replace('\', '/')

            $ManifestArtifacts += [PSCustomObject]@{
                profile     = $ProfName
                flags       = ($Prof.args -join " ")
                path_in_zip = $RelPath
                size_bytes  = $File.Length
                sha256      = $Hash
            }
        }
        Write-Host "[OK] $ProfName" -ForegroundColor Green
    }
    catch {
        Write-Warning "[FAILED] $ProfName : $_"
        $FailedTargets += "$ProfName : $_"
    }
}

if ($FailedTargets.Count -gt 0) {
    $FailedTargets | Out-File -FilePath (Join-Path $OutDir "failed_targets_error.log") -Encoding UTF8
}

$Manifest = [PSCustomObject]@{
    project_name         = $ProjectName
    source_file          = $SourceFile
    timestamp            = (Get-Date).ToString("o")
    total_targets_built  = $ActiveProfiles.Count - $FailedTargets.Count
    total_targets_failed = $FailedTargets.Count
    artifacts            = $ManifestArtifacts
}
$Manifest | ConvertTo-Json -Depth 5 | Out-File -FilePath (Join-Path $OutDir "build_manifest.json") -Encoding UTF8

Compress-Archive -Path "$OutDir\*" -DestinationPath $ZipOutPath -CompressionLevel Optimal -Force
Write-Host "`nBundle ready: $ZipOutPath" -ForegroundColor Yellow
