# Usage: .\scripts\build-android-apk.ps1 -AstFile .\examples\snn_lif.ast -OutApk .\build_apk\snn_lif.apk
param(
    [string]$AstFile = ".\examples\snn_lif.ast",
    [string]$JavaPackage = "com.example.asterdemo",
    [string]$JavaClass = "NativeBridge",
    [string]$OutApk = ".\build_apk\snn_lif.apk"
)

$ErrorActionPreference = "Stop"

# --- SDK ও Tools অটো-ডিটেকশন ---
$sdk_root = "C:\Users\hp\AppData\Local\Android\Sdk"
$latest_bt = Get-ChildItem "$sdk_root\build-tools" -Directory | Sort-Object Name -Descending | Select-Object -First 1
if (-not $latest_bt) { Write-Error "Android build-tools not found"; exit 1 }
$build_tools = $latest_bt.FullName

$latest_plat = Get-ChildItem "$sdk_root\platforms" -Directory | Sort-Object Name -Descending | Select-Object -First 1
if (-not $latest_plat) { Write-Error "Android platform not found"; exit 1 }
$android_jar = Join-Path $latest_plat.FullName "android.jar"

$aapt2     = "$build_tools\aapt2.exe"
$d8        = "$build_tools\d8.bat"
$zipalign  = "$build_tools\zipalign.exe"
$apksigner = "$build_tools\apksigner.bat"

$kotlinc_cmd = Get-Command kotlinc -ErrorAction SilentlyContinue
if ($kotlinc_cmd) {
    $kotlinc = $kotlinc_cmd.Source
} else {
    $as_kotlinc = "C:\Program Files\Android\Android Studio\plugins\Kotlin\kotlinc\bin\kotlinc.bat"
    if (Test-Path $as_kotlinc) { $kotlinc = $as_kotlinc }
    else { Write-Error "kotlinc not found!"; exit 1 }
}

# --- পূর্ণ পাথ প্রস্তুত ---
$rootDir = (Get-Location).Path
$workFull = Join-Path $rootDir "build_apk\tmp"
# Robust path resolution — handles absolute + relative + mixed separators
if ([string]::IsNullOrWhiteSpace($OutApk)) {
    throw "OutApk is null or empty"
}
if ([string]::IsNullOrWhiteSpace($rootDir)) {
    throw "rootDir is null or empty"
}
$OutApk  = $OutApk.Trim()
$rootDir = $rootDir.Trim()
try {
    if ([System.IO.Path]::IsPathRooted($OutApk)) {
        $outApkFull = [System.IO.Path]::GetFullPath($OutApk)
    } else {
        $outApkFull = [System.IO.Path]::GetFullPath((Join-Path $rootDir $OutApk))
    }
} catch {
    Write-Host "DEBUG: OutApk='$OutApk' rootDir='$rootDir'" -ForegroundColor Yellow
    throw "Path resolution failed: $($_.Exception.Message)"
}
$outApkDir = [IO.Path]::GetDirectoryName($outApkFull)

if (Test-Path $workFull) { Remove-Item $workFull -Recurse -Force }
$null = New-Item -ItemType Directory -Path "$workFull\src", "$workFull\classes", "$workFull\dex", "$workFull\lib\arm64-v8a", "$workFull\unzipped" -Force
$null = New-Item -ItemType Directory -Path $outApkDir -Force

# [1/6] Aster -> JNI .so তৈরি
Write-Host "[1/6] Building Aster JNI .so..." -ForegroundColor Cyan
$astFull = (Resolve-Path -LiteralPath $AstFile).Path
$astDir = [IO.Path]::GetDirectoryName($astFull)
$base = [IO.Path]::GetFileNameWithoutExtension($astFull)
$libCoreName = "${base}_jni"
$soName = "lib${libCoreName}.so"

# JNI build — child এর stderr warning-গুলোকে error হিসেবে ধরব না
$prevEAP = $ErrorActionPreference
$ErrorActionPreference = "Continue"
$jniOutput = & .\scripts\build-android-jni.ps1 -AstFile $astFull -JavaPackage $JavaPackage -JavaClass $JavaClass -OutName $soName 2>&1
$jniExit = $LASTEXITCODE
$ErrorActionPreference = $prevEAP

# শুধু error থাকলে exit — warning ignore
$errLines = @($jniOutput | Where-Object { "$_" -match 'error:|undefined reference' })
if ($jniExit -ne 0 -or $errLines.Count -gt 0) {
    Write-Host "JNI build failed:" -ForegroundColor Red
    $errLines | ForEach-Object { Write-Host "  $_" -ForegroundColor DarkRed }
    exit 1
}

# .so file সত্যিই তৈরি হয়েছে?
if (-not (Test-Path (Join-Path $astDir $soName))) {
    Write-Host "JNI .so not created: $(Join-Path $astDir $soName)" -ForegroundColor Red
    exit 1
}

$soPath = Join-Path $astDir $soName
Copy-Item -LiteralPath $soPath -Destination "$workFull\lib\arm64-v8a\$soName" -Force

# [2/6] জেনারেট হওয়া JNI Wrapper থেকে স্বয়ংক্রিয়ভাবে NativeBridge.kt ও MainActivity.kt তৈরি
Write-Host "[2/6] Auto-generating Kotlin NativeBridge & MainActivity..." -ForegroundColor Cyan
$jniWrapperPath = Join-Path $astDir "${base}_jni_wrapper.c"
$jniSrc = Get-Content -LiteralPath $jniWrapperPath -Raw

$jniPkgPrefix = "Java_" + $JavaPackage.Replace('.', '_') + "_${JavaClass}_"
$jniFnRegex = "JNIEXPORT\s+(\w+)\s+JNICALL\s+$([regex]::Escape($jniPkgPrefix))(\w+)\s*\(([^)]*)\)"
$jniMatches = [regex]::Matches($jniSrc, $jniFnRegex)

$ktExternals = @()
$firstCallExpr = '"No JNI functions found"'

foreach ($m in $jniMatches) {
    $jRet = $m.Groups[1].Value
    $fnName = $m.Groups[2].Value
    $rawParams = $m.Groups[3].Value -split ','

    $ktParams = @()
    $sampleArgs = @()
    $pIdx = 0

    foreach ($rp in $rawParams) {
        $trimP = $rp.Trim()
        if ($trimP -match '^JNIEnv\s*\*' -or $trimP -match '^jclass\s+') { continue }
        if ($trimP -eq '') { continue }

        $parts = $trimP -split '\s+'
        $jType = $parts[0]
        $pName = if ($parts.Count -ge 2) { $parts[1] } else { "p$pIdx" }

        switch ($jType) {
            'jlong'    { $ktParams += "${pName}: Long";    $sampleArgs += "10L" }
            'jint'     { $ktParams += "${pName}: Int";     $sampleArgs += "10" }
            'jdouble'  { $ktParams += "${pName}: Double";  $sampleArgs += "1.0" }
            'jfloat'   { $ktParams += "${pName}: Float";   $sampleArgs += "1.0f" }
            'jboolean' { $ktParams += "${pName}: Boolean"; $sampleArgs += "true" }
            default    { $ktParams += "${pName}: Long";    $sampleArgs += "1L" }
        }
        $pIdx++
    }

    $ktRet = switch ($jRet) {
        'jlong'    { ': Long' }
        'jint'     { ': Int' }
        'jdouble'  { ': Double' }
        'jfloat'   { ': Float' }
        'jboolean' { ': Boolean' }
        'void'     { '' }
        default    { ': Long' }
    }

    $ktExternals += "    @JvmStatic external fun $fnName($($ktParams -join ', '))$ktRet"

    if ($firstCallExpr -eq '"No JNI functions found"') {
        $argStr = $sampleArgs -join ', '
        if ($jRet -eq 'void') {
            $firstCallExpr = "run { NativeBridge.$fnName($argStr); `"Executed $fnName($argStr)`" }"
        } else {
            $firstCallExpr = "`"$fnName($argStr) = `" + NativeBridge.$fnName($argStr)"
        }
    }
}

@"
package $JavaPackage

object $JavaClass {
    init {
        System.loadLibrary("$libCoreName")
    }
$($ktExternals -join "`n")
}
"@ | Set-Content -LiteralPath "$workFull\src\NativeBridge.kt" -Encoding UTF8

@"
package $JavaPackage

import android.app.Activity
import android.os.Bundle
import android.widget.TextView
import android.view.Gravity

class MainActivity : Activity() {
    override fun onCreate(savedInstanceState: Bundle?) {
        super.onCreate(savedInstanceState)
        val output = try {
            $firstCallExpr
        } catch (t: Throwable) {
            "JNI Error: `${t.message}"
        }
        setContentView(TextView(this).apply {
            text = "NeuroAster [$base]\n\n`$output"
            textSize = 20f
            gravity = Gravity.CENTER
            setPadding(32, 32, 32, 32)
        })
    }
}
"@ | Set-Content -LiteralPath "$workFull\src\MainActivity.kt" -Encoding UTF8

# [3/6] AndroidManifest.xml এবং Base APK লিঙ্ক
Write-Host "[3/6] Linking AndroidManifest.xml with aapt2..." -ForegroundColor Cyan
@"
<?xml version="1.0" encoding="utf-8"?>
<manifest xmlns:android="http://schemas.android.com/apk/res/android"
    package="$JavaPackage"
    android:versionCode="1"
    android:versionName="1.0">
    <uses-sdk android:minSdkVersion="21" android:targetSdkVersion="34" />
    <application android:label="Aster $base">
        <activity android:name=".MainActivity" android:exported="true">
            <intent-filter>
                <action android:name="android.intent.action.MAIN" />
                <category android:name="android.intent.category.LAUNCHER" />
            </intent-filter>
        </activity>
    </application>
</manifest>
"@ | Set-Content -LiteralPath "$workFull\AndroidManifest.xml" -Encoding UTF8

$baseApk = "$workFull\base.apk"
& $aapt2 link -o $baseApk -I $android_jar --manifest "$workFull\AndroidManifest.xml" --auto-add-overlay
if ($LASTEXITCODE -ne 0) { Write-Error "aapt2 link failed"; exit 1 }

# [4/6] Kotlin কম্পাইল -> classes.dex
Write-Host "[4/6] Compiling Kotlin & building DEX..." -ForegroundColor Cyan
& $kotlinc "$workFull\src\NativeBridge.kt" "$workFull\src\MainActivity.kt" -cp $android_jar -d "$workFull\classes"
if ($LASTEXITCODE -ne 0) { Write-Error "kotlinc failed"; exit 1 }

$classFiles = @(Get-ChildItem "$workFull\classes" -Recurse -Filter "*.class" | ForEach-Object { $_.FullName })
& $d8 --lib $android_jar --output "$workFull\dex" $classFiles
if ($LASTEXITCODE -ne 0) { Write-Error "d8 failed"; exit 1 }

# [5/6] APK প্যাকেজিং
Write-Host "[5/6] Packaging DEX & .so into APK..." -ForegroundColor Cyan
$unzipDir = "$workFull\unzipped"
Copy-Item -LiteralPath $baseApk -Destination "$workFull\base.zip" -Force
Expand-Archive -LiteralPath "$workFull\base.zip" -DestinationPath $unzipDir -Force
Copy-Item -LiteralPath "$workFull\dex\classes.dex" -Destination "$unzipDir\classes.dex" -Force
Copy-Item -LiteralPath "$workFull\lib" -Destination "$unzipDir\lib" -Recurse -Force

Add-Type -AssemblyName System.IO.Compression.FileSystem
$packedApk = "$workFull\packed.apk"
if (Test-Path $packedApk) { Remove-Item $packedApk -Force }
[System.IO.Compression.ZipFile]::CreateFromDirectory($unzipDir, $packedApk)

# [6/6] Zipalign & Debug Keystore দিয়ে সাইন করা
Write-Host "[6/6] Aligning & signing APK..." -ForegroundColor Cyan
$keystore = Join-Path $env:USERPROFILE ".android\debug.keystore"
if (-not (Test-Path $keystore)) {
    $null = New-Item -ItemType Directory -Path (Split-Path $keystore) -Force
    keytool -genkey -v -keystore $keystore -storepass android -alias androiddebugkey -keypass android -keyalg RSA -keysize 2048 -validity 10000 -dname "CN=Android Debug,O=Android,C=US"
}

$alignedApk = "$workFull\aligned.apk"
& $zipalign -f -p 4 $packedApk $alignedApk
if ($LASTEXITCODE -ne 0) { Write-Error "zipalign failed"; exit 1 }

& $apksigner sign --ks $keystore --ks-pass pass:android --key-pass pass:android --out $outApkFull $alignedApk
if ($LASTEXITCODE -ne 0) { Write-Error "apksigner failed"; exit 1 }

Write-Host "`nSUCCESS! Installable APK created at: $outApkFull" -ForegroundColor Green
