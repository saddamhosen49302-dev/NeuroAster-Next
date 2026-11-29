package com.neuroaster
import android.util.Log
object AsterBridge {
    private const val TAG = "NeuroAsterJNI"
    private var isLoaded = false
    init {
        try { System.loadLibrary("aster"); isLoaded = true; Log.i(TAG, "Loaded libaster.so") }
        catch (ex: UnsatisfiedLinkError) { Log.e(TAG, "Load failed: ${ex.message}", ex) }
    }
    external fun nativeRun(): Int
    fun runSafe(): Result<Int> = if (!isLoaded) Result.failure(IllegalStateException("libaster.so not loaded")) else runCatching { nativeRun() }
}
