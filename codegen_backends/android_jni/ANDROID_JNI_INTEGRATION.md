# Android Integration Guide for libaster.so
1. Copy jniLibs/arm64-v8a/libaster.so -> app/src/main/jniLibs/arm64-v8a/libaster.so
2. Copy AsterBridge.kt -> app/src/main/java/com/neuroaster/AsterBridge.kt
3. In build.gradle.kts: defaultConfig { ndk { abiFilters += listOf("arm64-v8a") } }
4. Call AsterBridge.runSafe() in MainActivity.kt (maps to Java_com_neuroaster_AsterBridge_nativeRun)
