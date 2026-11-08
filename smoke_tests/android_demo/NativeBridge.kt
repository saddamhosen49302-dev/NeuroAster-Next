// Kotlin bridge — corresponds to Java_com_example_asterdemo_NativeBridge_*
// Load the .so with System.loadLibrary("38_android_so_jni") — matches lib<name>.so
// Copy lib38_android_so_jni.so into your Android project's src/main/jniLibs/arm64-v8a/

package com.example.asterdemo

object NativeBridge {
    init {
        System.loadLibrary("38_android_so_jni")
    }

    @JvmStatic external fun add(a: Long, b: Long): Long
    @JvmStatic external fun mul(a: Long, b: Long): Long
}
