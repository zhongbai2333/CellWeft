package dev.cellweft.ui

import androidx.activity.compose.BackHandler
import androidx.compose.foundation.Canvas
import androidx.compose.foundation.background
import androidx.compose.foundation.layout.*
import androidx.compose.foundation.horizontalScroll
import androidx.compose.foundation.rememberScrollState
import androidx.compose.foundation.verticalScroll
import androidx.compose.material3.*
import androidx.compose.runtime.*
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.geometry.Offset
import androidx.compose.ui.geometry.Size
import androidx.compose.ui.graphics.Color
import androidx.compose.ui.graphics.luminance
import androidx.compose.ui.platform.LocalContext
import androidx.compose.ui.platform.LocalDensity
import androidx.compose.ui.semantics.*
import androidx.compose.ui.text.font.FontFamily
import androidx.compose.ui.text.font.FontWeight
import androidx.compose.ui.unit.dp
import androidx.compose.ui.unit.sp
import androidx.lifecycle.viewmodel.compose.viewModel
import kotlinx.coroutines.delay
import org.json.JSONObject
import java.io.File

internal fun JSONObject.color(key: String) = Color(getInt(key) or 0xff000000.toInt())

@Composable
private fun colors(theme: JSONObject): ColorScheme {
    val bg = theme.color("background")
    val fg = theme.color("foreground")
    val accent = theme.color("accent")
    val surface = theme.color("surface")
    val palette = if (bg.luminance() > .5f) lightColorScheme() else darkColorScheme()
    return palette.copy(
        primary = accent, onPrimary = bg, secondary = accent, onSecondary = bg,
        primaryContainer = accent.copy(alpha = .15f), onPrimaryContainer = accent,
        secondaryContainer = accent, onSecondaryContainer = bg,
        background = bg, onBackground = fg, surface = surface, onSurface = fg,
        surfaceVariant = bg, onSurfaceVariant = theme.color("muted"),
        surfaceContainer = surface, surfaceContainerHigh = surface,
        surfaceContainerHighest = bg, outline = theme.color("line"),
        outlineVariant = theme.color("line").copy(alpha = .5f), error = theme.color("error")
    )
}

/**
 * Mount a registered Rust page under the current ViewModelStoreOwner.
 * Give independently mounted copies different instance keys. Persistent pages
 * share an application-private document per page and detect concurrent saves.
 * For separate workspaces, pass distinct application-private storage directories.
 * When persistent is false, storageDirectory is ignored.
 */
@Composable
fun CellWeftScreen(
    page: String,
    onExit: () -> Unit,
    modifier: Modifier = Modifier,
    persistent: Boolean = true,
    instance: String = page,
    storageDirectory: File? = null,
    onBackgroundChanged: (light: Boolean) -> Unit = {}
) {
    val folder = storageDirectory ?: File(LocalContext.current.filesDir, "cellweft")
    val directory = if (persistent) folder.absoluteFile else null
    val model = viewModel<Session>(key = "cellweft:$page:${instance.length}:$instance:$directory") {
        Session(page, directory)
    }
    if (model.failure != null) {
        Text(model.failure.orEmpty(), modifier.safeDrawingPadding().padding(24.dp))
        return
    }
    val p = model.snapshot ?: return
    val ticket = p.task?.getLong("ticket")
    LaunchedEffect(ticket) {
        if (ticket != null) {
            while (model.failure == null && model.snapshot?.task?.optLong("ticket") == ticket) {
                delay(90)
                model.tick(ticket)
            }
        }
    }
    LaunchedEffect(model.exiting) {
        if (model.exiting) {
            model.exitHandled()
            onExit()
        }
    }
    val light = p.theme.color("background").luminance() > .5f
    LaunchedEffect(light) { onBackgroundChanged(light) }
    BackHandler { model.back() }
    MaterialTheme(colorScheme = colors(p.theme)) {
        val c = MaterialTheme.colorScheme
        Surface(modifier.fillMaxSize(), color = c.background) {
            Column(Modifier.safeDrawingPadding(), horizontalAlignment = Alignment.CenterHorizontally) {
                val width = Modifier.widthIn(max = 1100.dp).fillMaxWidth()
                Column(width.weight(1f).verticalScroll(rememberScrollState()).padding(horizontal = 18.dp)) {
                    Masthead(p, model)
                    Form(p, model)
                    Spacer(Modifier.height(24.dp))
                }
                HorizontalDivider()
                Footer(p, model, width)
            }
            p.dialog?.let { Sheet(it, model) }
            model.editor?.let { EditDialog(it, model) }
        }
    }
}

@Composable
private fun Mark() {
    val accent = MaterialTheme.colorScheme.primary
    Canvas(Modifier.size(23.dp)) {
        val u = size.width / 16f
        fun ribbon(x: Int, y: Int, w: Int, h: Int) =
            drawRect(accent, Offset(u * x, u * y), Size(u * w, u * h))
        ribbon(0, 0, 10, 6)
        ribbon(11, 0, 5, 9)
        ribbon(0, 7, 5, 9)
        ribbon(6, 10, 10, 6)
    }
}

@Composable
private fun Masthead(p: Page, model: Session) {
    val c = MaterialTheme.colorScheme
    Row(Modifier.fillMaxWidth().padding(vertical = 5.dp), verticalAlignment = Alignment.CenterVertically) {
        Mark()
        BoxWithConstraints(Modifier.padding(start = 8.dp).weight(1f)) {
            if (maxWidth.value >= 80 * LocalDensity.current.fontScale) {
                Text(p.brand, fontFamily = FontFamily.Monospace,
                    fontWeight = FontWeight.Bold, fontSize = 16.sp, maxLines = 1)
            }
        }
        TextButton({ model.send("cycle_theme") }, Modifier.semantics { contentDescription = "切换主题" }) {
            Text(p.theme.getString("name"))
        }
        TextButton({ model.send("palette") }) { Text("查找") }
        TextButton({ model.send("help") }) { Text("帮助") }
    }
    HorizontalDivider()
    BoxWithConstraints(Modifier.padding(top = 18.dp, bottom = 16.dp)) {
        val wide = maxWidth > 550.dp
        Row(Modifier.fillMaxWidth(), verticalAlignment = Alignment.CenterVertically) {
            Column(Modifier.weight(1f)) {
                Text(p.title, Modifier.semantics { heading() }, fontSize = 27.sp, fontWeight = FontWeight.Bold)
                if (p.subtitle.isNotBlank()) {
                    Text(p.subtitle, Modifier.padding(top = 5.dp), color = c.onSurfaceVariant,
                        style = MaterialTheme.typography.bodyMedium)
                }
            }
            if (wide && p.art.isNotEmpty()) Text(p.art, Modifier.clearAndSetSemantics { },
                fontFamily = FontFamily.Monospace, color = c.primary, fontSize = 12.sp, lineHeight = 14.sp)
        }
    }
}

@Composable
private fun Footer(p: Page, model: Session, modifier: Modifier) {
    val c = MaterialTheme.colorScheme
    val error = p.notice.getBoolean("error")
    val status = when {
        p.task != null -> p.task.getString("name") + "  " + p.task.getInt("percent") + "%"
        p.dirty && !error && p.notice.getString("text") == "就绪" -> "有修改待保存"
        else -> p.notice.getString("text")
    }
    BoxWithConstraints(modifier.padding(horizontal = 14.dp, vertical = 6.dp)) {
        val scale = LocalDensity.current.fontScale
        val wide = maxWidth.value >= 630 * scale
        val compact = maxWidth.value < 318 * scale
        val message: @Composable (Modifier) -> Unit = { row ->
            Row(row, verticalAlignment = Alignment.CenterVertically) {
                Text(status, Modifier.weight(1f).padding(start = 4.dp).semantics {
                    if (p.task == null) liveRegion = LiveRegionMode.Polite
                }, style = MaterialTheme.typography.bodySmall,
                    color = if (error) c.error else if (p.dirty) p.theme.color("warning") else p.theme.color("positive"))
                when {
                    p.task != null -> TextButton({ model.send("cancel_task") }) { Text("取消任务") }
                    p.retry -> TextButton({ model.send("retry") }) { Text("重试") }
                    else -> TextButton({ model.send("discard") }, enabled = p.dirty) { Text("放弃修改") }
                }
            }
        }
        Column {
            if (p.task != null) {
                LinearProgressIndicator(progress = { p.task.getInt("percent") / 100f }, Modifier.fillMaxWidth())
            }
            if (!wide) message(Modifier.fillMaxWidth())
            Row(Modifier.fillMaxWidth(), verticalAlignment = Alignment.CenterVertically,
                horizontalArrangement = Arrangement.spacedBy(3.dp)) {
                if (wide) message(Modifier.weight(1f))
                val actionWidth = if (wide) Modifier else Modifier.weight(1f)
                Row(actionWidth.horizontalScroll(rememberScrollState())) {
                    TextButton({ model.send("undo") }, enabled = p.undo) { Text("撤销") }
                    TextButton({ model.send("redo") }, enabled = p.redo) { Text("重做") }
                }
                if (p.panel.isNotEmpty()) TextButton({ model.send("panel") },
                    modifier = Modifier.semantics { contentDescription = p.panel }) {
                    Text(if (compact) "查看" else p.panel, maxLines = 1)
                }
                Button({ model.send("save") }, contentPadding = PaddingValues(horizontal = if (compact) 10.dp else 18.dp),
                    modifier = Modifier.heightIn(min = 48.dp)) { Text(if (p.dirty) "保存 •" else "保存") }
            }
        }
    }
}
