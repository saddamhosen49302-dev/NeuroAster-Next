# Cross-Platform Vision - Android, Windows, Linux, iOS

## Vision

Aster apps should run on:

- Windows (desktop)
- Linux (server/desktop)
- Android (mobile)
- iOS (mobile) - hardware constrained, see below

One Aster source -> native binary on each platform. No runtime, no interpreter, no VM.

## Core Interpretation: "Android libraries" = C source, not binary

IMPORTANT CORRECTION: Android NDK ships .so files (ELF format, ARM64, Bionic libc).
These do NOT work on other platforms:

- Windows needs PE/COFF .dll (not ELF)
- Linux desktop needs glibc ABI (not Bionic)
- iOS needs Mach-O .dylib (not ELF), Apple-signed

What DOES work: the SAME C source code, cross-compiled per platform.
This is exactly how Rust cc crate, Flutter dart:ffi, and Swift PM work.

Play Services, Jetpack, Android SDK APIs = Java/Kotlin only. Not C.
Access via JNI bridge only (Phase 2 below).

## Useful C Libraries (open source, work everywhere)

- Crypto:       OpenSSL, mbedTLS, libsodium
- Database:     SQLite, LevelDB, RocksDB
- Compression:  zlib, lz4, zstd
- Network:      curl, libuv, mongoose
- Image:        libpng, libjpeg-turbo, libwebp
- Media:        FFmpeg, libvpx, opus
- Vision:       OpenCV, stb-image
- Physics:      Bullet3, Box2D
- Fonts:        FreeType, HarfBuzz

These are the libraries that matter for real apps.
They have C APIs, so Aster (via C output) can call them directly.

## Platform Availability Matrix

| Target  | From Windows? | Requirement                          | Effort      |
|---------|---------------|--------------------------------------|-------------|
| Windows | YES (done)    | gcc/msvc (already installed)         | Done        |
| Linux   | YES           | x86_64-linux-gnu-gcc or WSL          | 1-2 hr      |
| Android | YES           | Android NDK (~500 MB download)       | 2-3 hr      |
| iOS     | NO            | Mac + Xcode + $99/yr Apple Dev       | BLOCKED     |
| macOS   | NO            | Mac + Xcode                          | BLOCKED     |

iOS block is HARDWARE. No software workaround.
Alternative: WASM fallback for iOS Safari (performance hit 3-5x).
See Phase 4 for details.

## 4-Phase Roadmap

### Phase 1: Windows + Linux cross-compile (~1 session)

Goal: Aster -> C -> gcc (Windows) + mingw (Linux).

Steps:
1. Install mingw via MSYS2: pacman -S mingw-w64-x86_64-gcc
2. Test Linux cross-compile: asterc --target host | x86_64-linux-gnu-gcc -O2 -> ELF
3. Add --lib flag to asterc (pass -l<name> to gcc)
4. Test 3-4 libraries (sqlite, openssl, zlib)
5. Wrapper script: aster-build.ps1 that does asterc + gcc + link

### Phase 2: Android (~1-2 sessions)

Goal: Aster -> C -> NDK clang -> .so + Kotlin JNI wrapper.

Steps:
1. Download Android NDK 25.2+ from developer.android.com
2. Add --android-ndk flag to asterc
3. Set CC=aarch64-linux-android21-clang
4. Test: trivial Aster -> .so -> log from Kotlin
5. JNI signature generation from Aster fn signatures
6. Sample Android app: Kotlin UI + Aster compute module

### Phase 3: Cross-platform manifest (~1 session)

Goal: One .toml file defines all targets + dependencies.

Example:

[package]
name = "my_app"
targets = ["windows", "linux", "android"]

[dependencies]
openssl = "3.0"
sqlite = "3.42"

[windows.gcc]
path = "C:/msys64/ucrt64/bin/gcc"

[linux.gcc]
path = "x86_64-linux-gnu-gcc"

[android]
ndk = "C:/Users/hp/AppData/Local/Android/Sdk/ndk/25.2.9519653"

Then: aster build -> compiles for all targets automatically.

### Phase 4: iOS (BLOCKED on hardware)

Requires:
- Mac mini ($600) OR MacBook ($1000+)
- Apple Developer Program ($99/year)
- Xcode 15+

Without these, native iOS is impossible.

Alternative path: WASM fallback for iOS
- Aster -> wasm (backend exists, 100% documented scope)
- WKWebView loads .wasm file
- Performance hit 3-5x vs native
- Works on iOS Safari without Mac or Apple Dev account

## What Aster Already Has (verified this session)

- Aster -> C transpile: 100% verified (18 smoke + 9 e2e)
- C -> native Windows binary: works (gcc)
- C -> native Linux binary: needs mingw, untested for Aster output
- C -> native Android .so: needs NDK, untested
- Library linking: user passes flags to gcc, no abstraction yet
- JNI wrapper: not implemented
- Package manifest: not implemented

## Next Steps (after this session)

Session 1 (recommended first):
- Install mingw via MSYS2
- Test simple Aster -> ELF binary
- Add --lib flag to asterc
- Test 2-3 real libraries (sqlite, zlib)

Session 2-3: Android NDK path
Session 4: Cross-platform manifest
Session 5+: iOS via WASM OR wait for Mac hardware


This is a multi-week project, not one session.
Each phase needs dedicated focus.
iOS = hardware wall, no software workaround.

Recommendation: do Phase 1 first.
Phase 1 = 1 session = Windows + Linux working = 2 platform support.
Then reassess whether Android + iOS are worth the effort.

## File generated

Generated 2026-11-08 18:05:09 during session #177 prep.
---

## UPDATE: JNI wrappers (Phase 2 completion)

Aster -> C -> JNI wrappers -> Android .so (with exported Java_* symbols)

- scripts/build-android-jni.ps1: auto-generates JNI wrapper C file
- Parses int64_t/int32_t/double/float/bool/void signatures from Aster C
- Emits JNIEXPORT JNICALL Java_<pkg>_<Class>_<fn> for each fn
- Type mapping: Aster int -> C int64_t -> JNI jlong
- Verified via nm: exported Java_* symbols present
- smoke_tests/android_demo/: Kotlin bridge + MainActivity reference

NOT YET TESTED:
- Actual Android emulator/device run
- Loading .so from Kotlin (System.loadLibrary)
- Gradle integration
- ABI variants (x86_64 for emulator, armeabi-v7a for older devices)

Phase 2 status: compilation pipeline complete; device test pending.

---

## UPDATE: JNI wrappers (Phase 2 completion)

Aster -> C -> JNI wrappers -> Android .so with exported Java_* symbols

- scripts/build-android-jni.ps1: auto-generates JNI wrapper C file
- Parses Aster C output for typed function signatures
- Emits JNIEXPORT JNICALL Java_<pkg>_<Class>_<fn> for each fn
- Type mapping: Aster int -> C int64_t -> JNI jlong
- Verified via nm: exported Java_* symbols present
- Kotlin reference: smoke_tests/android_demo/NativeBridge.kt

NOT YET TESTED:
- Actual Android emulator/device run
- Gradle integration (copy .so to jniLibs/arm64-v8a/)
- x86_64 ABI variant (emulator default ABI)
- C library linking (Phase 3)

Phase 2 status: compilation pipeline complete; device test pending.

## FFI type-mapping limitations (known)

Aster int -> C int64_t (signed 64-bit). Libc functions returning size_t (unsigned 64-bit)
or int (32-bit) will conflict with system headers when declared via extern C block.

Example: strlen returns size_t; declaring extern int64_t strlen(char*) conflicts with <string.h>.

FFI works correctly for:
- Functions taking/returning 64-bit signed int (int64_t)
- Functions taking/returning double (Aster float)
- Functions taking/returning pointers (*T Aster type)
- Functions with void return

Future work: add c_size_t / c_int / c_char / usize types to Aster for full libc compatibility.
