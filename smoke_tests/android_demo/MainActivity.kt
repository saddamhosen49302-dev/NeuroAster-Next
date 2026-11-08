// Sample Android app — calls Aster-compiled native code via JNI
package com.example.asterdemo

import android.os.Bundle
import android.widget.TextView
import androidx.appcompat.app.AppCompatActivity

class MainActivity : AppCompatActivity() {
    override fun onCreate(savedInstanceState: Bundle?) {
        super.onCreate(savedInstanceState)
        val result = NativeBridge.add(2, 3) * NativeBridge.mul(4, 5)
        setContentView(TextView(this).apply {
            text = "Aster compute: $result\n(add(2,3) * mul(4,5) = 110)"
        })
    }
}
