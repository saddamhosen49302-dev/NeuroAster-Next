# Build Aster -> Android .so with JNI wrappers
# Usage: .\build-android-jni.ps1 -AstFile <path> -JavaPackage <com.example.x> -JavaClass <NativeBridge>
param(
    [Parameter(Mandatory=$true)] [string]$AstFile,
    [Parameter(Mandatory=$true)] [string]$JavaPackage,
    [Parameter(Mandatory=$true)] [string]$JavaClass,
    [string]$OutName = $null
)
$ErrorActionPreference = "Stop"
$AstFile = (Resolve-Path -LiteralPath $AstFile -EA Stop).Path
$ndk_root = 'C:\Users\hp\AppData\Local\Android\android-ndk-r25c'
$clang = "$ndk_root\toolchains\llvm\prebuilt\windows-x86_64\bin\aarch64-linux-android21-clang.cmd"
$astrc = "$PSScriptRoot\..\target\release\asterc.exe"

if (-not (Test-Path $clang)) { Write-Error "NDK clang missing: $clang"; exit 1 }

$base = [IO.Path]::GetFileNameWithoutExtension($AstFile)
if (-not $OutName) { $OutName = "lib${base}_jni.so" }

$c_file = [IO.Path]::ChangeExtension($AstFile, '.c')
$jni_c = Join-Path ([IO.Path]::GetDirectoryName($AstFile)) "${base}_jni_wrapper.c"
$so_file = Join-Path ([IO.Path]::GetDirectoryName($AstFile)) $OutName

# [1/4] Aster -> C
Write-Host "[1/4] Aster -> C: $AstFile"
& $astrc $AstFile --target host -o $c_file
if ($LASTEXITCODE -ne 0) { Write-Error "asterc failed"; exit 1 }

# [2/4] Parse generated C for function signatures (skip main & standard math builtins)
Write-Host "[2/4] Parsing function signatures from $c_file"
$c_src = Get-Content $c_file -Raw
$fn_pattern = '(int64_t|int32_t|double|float|bool|void)\s+(\w+)\s*\(([^)]*)\)\s*;'
$matches = [regex]::Matches($c_src, $fn_pattern)

$skip_fns = @('main', 'exp', 'expf', 'log', 'logf', 'sqrt', 'sqrtf', 'tanh', 'tanhf', 'sin', 'cos', 'pow', 'fabs', 'floor', 'ceil')
$valid_fns = @($matches | Where-Object { $skip_fns -notcontains $_.Groups[2].Value })

$wrapped = 0
$wrapper_src = @"
/* Auto-generated JNI wrapper for Aster source: $AstFile */
#include <jni.h>
#include <stdint.h>
#include <stdbool.h>
#include <string.h>
#include <math.h>

// Forward declare Aster functions
$($valid_fns | ForEach-Object { "$($_.Groups[1].Value) $($_.Groups[2].Value)($($_.Groups[3].Value));" } | Out-String)

"@

$jni_pkg = $JavaPackage.Replace('.', '_')

foreach ($m in $valid_fns) {
    $ret = $m.Groups[1].Value
    $name = $m.Groups[2].Value
    $params_str = $m.Groups[3].Value.Trim()

    if ($params_str -eq '' -or $params_str -eq 'void') {
        $jni_params = ''
        $call_args = ''
    } else {
        $raw_params = $params_str -split ','
        $jni_params_list = @()
        $call_args_list = @()
        $idx = 0

        foreach ($rp in $raw_params) {
            $tokens = ($rp.Trim() -split '\s+') | Where-Object { $_ -ne '' }
            if ($tokens.Count -eq 0) { continue }

            if ($tokens.Count -ge 2) {
                $pty = $tokens[$tokens.Count - 2]
                $pname = $tokens[$tokens.Count - 1] -replace '[^\w]', ''
            } else {
                $pty = $tokens[0]
                $pname = "arg$idx"
            }
            if ([string]::IsNullOrWhiteSpace($pname)) { $pname = "arg$idx" }

            $jni_ty = switch ($pty) {
                'int64_t' { 'jlong' }
                'int32_t' { 'jint' }
                'double'  { 'jdouble' }
                'float'   { 'jfloat' }
                'bool'    { 'jboolean' }
                default   { Write-Warning "Unknown param type: $pty -> defaulting to jlong"; 'jlong' }
            }
            $jni_params_list += "$jni_ty $pname"
            $call_args_list += "($pty)$pname"
            $idx++
        }

        if ($jni_params_list.Count -gt 0) {
            $jni_params = ', ' + ($jni_params_list -join ', ')
            $call_args = $call_args_list -join ', '
        } else {
            $jni_params = ''
            $call_args = ''
        }
    }

    $jni_ret = switch ($ret) {
        'int64_t' { 'jlong' }
        'int32_t' { 'jint' }
        'double'  { 'jdouble' }
        'float'   { 'jfloat' }
        'bool'    { 'jboolean' }
        'void'    { 'void' }
        default   { Write-Warning "Unknown return type: $ret"; 'jlong' }
    }

    $wrapper_src += @"

JNIEXPORT $jni_ret JNICALL Java_${jni_pkg}_${JavaClass}_${name}
    (JNIEnv* env, jclass clazz$jni_params)
{
    (void)env; (void)clazz;
    $(if ($jni_ret -eq 'void') { "$name($call_args);" } else { "return ($jni_ret)$name($call_args);" })
}

"@
    $wrapped++
}

Set-Content -LiteralPath $jni_c -Value $wrapper_src -Encoding utf8
Write-Host "  Wrapped $wrapped function(s) -> $jni_c"

# [3/4] Compile: Aster C + JNI wrapper -> one .so
Write-Host "[3/4] C + JNI -> Android ARM64 .so: $so_file"
& $clang -shared -fPIC -O2 -w -I"$ndk_root\toolchains\llvm\prebuilt\windows-x86_64\sysroot\usr\include" $c_file $jni_c -lm -o $so_file
if ($LASTEXITCODE -ne 0) { Write-Error "clang failed"; exit 1 }

# [4/4] Verify
Write-Host "[4/4] Verify"
$size = (Get-Item $so_file).Length
$header = [IO.File]::ReadAllBytes($so_file)[0..19]
$format = [Text.Encoding]::ASCII.GetString($header[1..3])
$machine = "{0:X2}{1:X2}" -f $header[18], $header[19]

Write-Host ""
Write-Host "SUCCESS: $so_file" -ForegroundColor Green
Write-Host "  Size:    $size bytes"
Write-Host "  Format:  $format  (expect ELF)"
Write-Host "  Machine: $machine (expect B7 = ARM64)"
Write-Host ""
Write-Host "Expected JNI entry points:" -ForegroundColor Cyan
foreach ($m in $valid_fns) {
    Write-Host "  Java_${jni_pkg}_${JavaClass}_$($m.Groups[2].Value)"
}
