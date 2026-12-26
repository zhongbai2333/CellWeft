package dev.cellweft.ui

import androidx.compose.foundation.BorderStroke
import androidx.compose.foundation.ExperimentalFoundationApi
import androidx.compose.foundation.background
import androidx.compose.foundation.layout.*
import androidx.compose.foundation.relocation.BringIntoViewRequester
import androidx.compose.foundation.relocation.bringIntoViewRequester
import androidx.compose.foundation.selection.selectable
import androidx.compose.foundation.selection.selectableGroup
import androidx.compose.foundation.shape.RoundedCornerShape
import androidx.compose.material3.*
import androidx.compose.runtime.*
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.draw.alpha
import androidx.compose.ui.draw.clip
import androidx.compose.ui.platform.LocalDensity
import androidx.compose.ui.semantics.*
import androidx.compose.ui.text.font.FontFamily
import androidx.compose.ui.text.font.FontWeight
import androidx.compose.ui.unit.dp
import androidx.compose.ui.unit.sp
import org.json.JSONObject
import kotlin.math.roundToInt

private val gap = 14.dp

@Composable
internal fun Form(page: Page, model: Session) {
    val layout = page.layout
    if (layout == null) {
        Group("设置") {
            page.fields.forEachIndexed { index, field ->
                if (index > 0) HorizontalDivider()
                FieldRow(field, page, model)
            }
        }
    } else {
        Block(layout, page, model)
    }
}

@Composable
private fun Block(node: JSONObject, page: Page, model: Session) {
    val children = node.items("children")
    when (node.getString("kind")) {
        "field" -> FieldRow(page.fields[node.getInt("index")], page, model)
        "stack" -> Column(verticalArrangement = Arrangement.spacedBy(gap)) {
            children.forEach { Block(it, page, model) }
        }
        "section" -> Group(node.getString("title")) {
            children.forEachIndexed { index, child ->
                if (index > 0) HorizontalDivider()
                Block(child, page, model)
            }
        }
        "grid" -> BoxWithConstraints(Modifier.fillMaxWidth()) {
            val min = node.getInt("min_width") * 10.dp.value * LocalDensity.current.fontScale.coerceAtLeast(1f)
            val tracks = ((maxWidth.value + gap.value) / (min + gap.value)).toInt()
                .coerceIn(1, node.getInt("columns"))
            Column(verticalArrangement = Arrangement.spacedBy(gap)) {
                for (row in children.chunked(tracks)) {
                    Row(horizontalArrangement = Arrangement.spacedBy(gap)) {
                        for (child in row) {
                            Box(Modifier.weight(1f)) { Block(child, page, model) }
                        }
                        repeat(tracks - row.size) { Spacer(Modifier.weight(1f)) }
                    }
                }
            }
        }
    }
}

@Composable
private fun Group(title: String, content: @Composable ColumnScope.() -> Unit) {
    val c = MaterialTheme.colorScheme
    Surface(Modifier.fillMaxWidth(), shape = RoundedCornerShape(14.dp),
        border = BorderStroke(1.dp, c.outlineVariant)) {
        Column(Modifier.padding(horizontal = 16.dp, vertical = 6.dp)) {
            Row(Modifier.padding(top = 10.dp, bottom = 3.dp), verticalAlignment = Alignment.CenterVertically) {
                Text("//", fontFamily = FontFamily.Monospace, color = c.primary, fontWeight = FontWeight.Bold,
                    modifier = Modifier.clearAndSetSemantics { })
                Text(title, Modifier.padding(start = 9.dp).semantics { heading() }, color = c.primary,
                    fontSize = 16.sp, fontWeight = FontWeight.Bold)
            }
            content()
        }
    }
}

@OptIn(ExperimentalFoundationApi::class)
@Composable
private fun FieldRow(f: Field, p: Page, model: Session) {
    val c = MaterialTheme.colorScheme
    val error = p.errors.optString(f.id)
    val target = remember(f.id) { BringIntoViewRequester() }
    val jump = model.jump
    LaunchedEffect(jump, f.id) {
        if (jump?.id == f.id) {
            target.bringIntoView()
            model.arrived(jump)
        }
    }
    BoxWithConstraints(Modifier.fillMaxWidth().bringIntoViewRequester(target)
        .alpha(if (f.enabled) 1f else .64f).padding(vertical = 10.dp)) {
        val scale = LocalDensity.current.fontScale
        // Every integer must remain exactly representable by Compose's Float slider.
        val slider = f.presentation == "slider" && f.min < f.max && f.max.toLong() - f.min <= 10000 &&
            f.min >= -16_777_216 && f.max <= 16_777_216
        val segments = f.presentation == "segments" && f.options.size in 2..4 &&
            maxWidth.value >= f.options.size * 70 * scale
        val stacked = !slider && !segments && (f.kind == "text" || maxWidth.value < 255 * scale)
        val caption: @Composable () -> Unit = {
            Text(f.label + if (p.modified.contains(f.id)) " •" else "",
                fontWeight = FontWeight.Medium,
                color = if (p.modified.contains(f.id)) c.primary else c.onSurface)
        }
        Column {
            when {
                slider -> NumberSlider(f, model, caption)
                segments -> {
                    caption()
                    Spacer(Modifier.height(9.dp))
                    Segments(f, model)
                }
                stacked -> {
                    caption()
                    Input(f, model, p.task != null)
                }
                else -> Row(Modifier.fillMaxWidth(), verticalAlignment = Alignment.CenterVertically) {
                    Box(Modifier.weight(1f)) { caption() }
                    Box(Modifier.widthIn(max = this@BoxWithConstraints.maxWidth * .65f)) { Input(f, model, p.task != null) }
                }
            }
            if (error.isNotBlank() || f.help.isNotBlank() || !f.enabled) {
                Text(error.ifBlank { if (f.enabled) f.help else "不可编辑  " + f.help },
                    Modifier.padding(bottom = 3.dp).semantics { if (error.isNotBlank()) error(error) },
                    color = if (error.isBlank()) c.onSurfaceVariant else c.error,
                    style = MaterialTheme.typography.bodySmall)
            }
        }
    }
}

@Composable
private fun NumberSlider(f: Field, model: Session, caption: @Composable () -> Unit) {
    var preview by remember(f.id, f.raw) { mutableIntStateOf(f.raw.toInt()) }
    Row(verticalAlignment = Alignment.CenterVertically) {
        Box(Modifier.weight(1f)) { caption() }
        TextButton({ model.field(f) }, enabled = f.enabled,
            modifier = Modifier.semantics { contentDescription = "输入" + f.label }) {
            Text("$preview ${f.unit}", fontFamily = FontFamily.Monospace)
        }
    }
    Slider(value = preview.toFloat(), onValueChange = { preview = it.roundToInt() },
        enabled = f.enabled, steps = f.max - f.min - 1,
        valueRange = f.min.toFloat()..f.max.toFloat(),
        onValueChangeFinished = { model.field(f, "set", preview) },
        modifier = Modifier.semantics {
            contentDescription = f.label
            stateDescription = "$preview ${f.unit}"
        })
}

@Composable
private fun Segments(f: Field, model: Session) {
    val c = MaterialTheme.colorScheme
    Row(Modifier.fillMaxWidth().selectableGroup().clip(RoundedCornerShape(10.dp))
        .background(c.background).padding(3.dp)) {
        f.options.forEach { item ->
            val key = item.getString("key")
            val selected = f.raw == key
            Box(Modifier.weight(1f).heightIn(min = 48.dp).clip(RoundedCornerShape(8.dp))
                .background(if (selected) c.primary else c.background)
                .selectable(selected, enabled = f.enabled, role = Role.RadioButton) {
                    model.field(f, "set", key)
                }, contentAlignment = Alignment.Center) {
                Text(item.getString("label"), color = if (selected) c.onPrimary else c.onBackground,
                    fontWeight = if (selected) FontWeight.Bold else FontWeight.Normal)
            }
        }
    }
}

@Composable
private fun Input(f: Field, model: Session, busy: Boolean) {
    val label = Modifier.semantics { contentDescription = f.label }
    when (f.kind) {
        "stepper" -> Row(verticalAlignment = Alignment.CenterVertically) {
            val value = f.raw.toInt()
            IconButton({ model.field(f, "decrease") }, enabled = f.enabled && value > f.min,
                modifier = Modifier.semantics { contentDescription = "减少" + f.label }) {
                Text("−", fontSize = 22.sp)
            }
            TextButton({ model.field(f) }, label, enabled = f.enabled,
                contentPadding = PaddingValues(3.dp)) {
                Text(f.display, fontFamily = FontFamily.Monospace)
            }
            IconButton({ model.field(f, "increase") }, enabled = f.enabled && value < f.max,
                modifier = Modifier.semantics { contentDescription = "增加" + f.label }) {
                Text("+", fontSize = 22.sp)
            }
        }
        "switch" -> Switch(f.raw.toBoolean(), { model.field(f, "toggle") }, label, enabled = f.enabled)
        "button" -> OutlinedButton({ model.field(f) }, label.heightIn(min = 48.dp),
            enabled = f.enabled && !busy) { Text(f.display) }
        else -> TextButton({ model.field(f) }, label.heightIn(min = 48.dp), enabled = f.enabled) {
            Text(f.display.ifEmpty { "编辑" } + if (f.kind == "choice") "  ▾" else "  ›")
        }
    }
}
