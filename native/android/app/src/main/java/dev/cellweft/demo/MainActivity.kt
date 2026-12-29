package dev.cellweft.demo

import android.os.Bundle
import android.graphics.Color
import androidx.activity.ComponentActivity
import androidx.activity.SystemBarStyle
import androidx.activity.compose.setContent
import androidx.activity.enableEdgeToEdge
import dev.cellweft.ui.CellWeftScreen

class MainActivity : ComponentActivity() {
    override fun onCreate(savedInstanceState: Bundle?) {
        super.onCreate(savedInstanceState)
        val page = intent.getStringExtra("page")?.takeIf { it in setOf("studio", "profile", "settings", "gallery", "monitor", "adjust", "flow", "layers") } ?: "gallery"
        enableEdgeToEdge()
        setContent {
            CellWeftScreen(page, onExit = { finish() }, onBackgroundChanged = { light ->
                val bars = if (light) SystemBarStyle.light(Color.TRANSPARENT, Color.BLACK)
                           else SystemBarStyle.dark(Color.TRANSPARENT)
                enableEdgeToEdge(statusBarStyle = bars, navigationBarStyle = bars)
            })
        }
    }
}
