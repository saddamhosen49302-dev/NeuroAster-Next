// Kotlin bridge for Aster-compiled .so
// Load via System.loadLibrary("38_android_so_jni") — matches lib38_android_so_jni.so
// Copy lib38_android_so_jni.so to app/src/main/jniLibs/arm64-v8a/

package com.example.asterdemo

object NativeBridge {
    init {
        System.loadLibrary("38_android_so_jni")
    }
    @JvmStatic external fun add(a: Long, b: Long): Long
    @JvmStatic external fun mul(a: Long, b: Long): Long
}
