package dev.cellweft.demo

import android.os.Bundle
import androidx.activity.ComponentActivity
import androidx.activity.compose.setContent
import androidx.activity.viewModels
import androidx.compose.runtime.Composable
import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.setValue
import androidx.lifecycle.ViewModel

// Instrumentation supplies a fresh fixture per scenario. Mount it in onCreate,
// like MainActivity, even if Android recreates the host during startup or input.
// This class and its manifest entry are limited to the debug variant.
class TestHostActivity : ComponentActivity() {
    class Fixture : ViewModel() {
        var content by mutableStateOf<(@Composable () -> Unit)?>(null)
    }

    private val fixture by viewModels<Fixture>()

    override fun onCreate(savedInstanceState: Bundle?) {
        super.onCreate(savedInstanceState)
        setContent { fixture.content?.invoke() }
    }

    fun mount(content: @Composable () -> Unit) {
        check(fixture.content == null)
        fixture.content = content
    }
}
