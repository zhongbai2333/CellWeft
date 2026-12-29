package dev.cellweft.ui

import android.graphics.Paint
import android.os.SystemClock
import android.view.ViewTreeObserver
import androidx.activity.compose.BackHandler
import androidx.compose.foundation.Canvas
import androidx.compose.foundation.background
import androidx.compose.foundation.layout.*
import androidx.compose.foundation.rememberScrollState
import androidx.compose.foundation.text.BasicText
import androidx.compose.foundation.verticalScroll
import androidx.compose.runtime.*
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.MotionDurationScale
import androidx.compose.ui.draw.drawWithContent
import androidx.compose.ui.graphics.ClipOp
import androidx.compose.ui.graphics.Color
import androidx.compose.ui.graphics.drawscope.clipRect
import androidx.compose.ui.graphics.graphicsLayer
import androidx.compose.ui.input.pointer.pointerInput
import androidx.compose.ui.graphics.drawscope.drawIntoCanvas
import androidx.compose.ui.graphics.luminance
import androidx.compose.ui.graphics.nativeCanvas
import androidx.compose.ui.input.key.*
import androidx.compose.ui.layout.onGloballyPositioned
import androidx.compose.ui.layout.positionInWindow
import androidx.compose.ui.platform.LocalConfiguration
import androidx.compose.ui.platform.LocalContext
import androidx.compose.ui.platform.LocalDensity
import androidx.compose.ui.platform.LocalView
import androidx.compose.ui.platform.testTag
import androidx.compose.ui.semantics.*
import androidx.compose.ui.text.TextStyle
import androidx.compose.ui.text.font.FontFamily
import androidx.compose.ui.unit.*
import androidx.lifecycle.viewmodel.compose.viewModel
import java.io.File
import kotlin.math.ceil
import kotlin.math.roundToInt
import kotlinx.coroutines.delay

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
    val scene = model.snapshot
    val background = scene?.theme?.color("background") ?: Color.Black
    val light = background.luminance() > .5f
    val currentBars by rememberUpdatedState(onBackgroundChanged)
    LaunchedEffect(light) { currentBars(light) }
    LaunchedEffect(model, model.exiting) {
        if (model.exiting) {
            model.exitHandled()
            onExit()
        }
    }
    BackHandler {
        if (model.failure != null) onExit() else model.back()
    }
    model.failure?.let {
        BasicText(it, modifier.background(Color.Black).safeDrawingPadding().padding(12.dp)
            .semantics { liveRegion = LiveRegionMode.Assertive },
            style = TextStyle(fontFamily = FontFamily.Monospace, color = Color.White))
        return
    }
    val ticket = scene?.ticket
    LaunchedEffect(model, ticket) {
        if (ticket != null) while (model.snapshot?.ticket == ticket) {
            delay(95)
            model.tick(ticket)
        }
    }
    val view = LocalView.current
    var active by remember(view) { mutableStateOf(view.hasWindowFocus()) }
    DisposableEffect(view) {
        val observer = view.viewTreeObserver
        val listener = ViewTreeObserver.OnWindowFocusChangeListener { active = it }
        observer.addOnWindowFocusChangeListener(listener)
        active = view.hasWindowFocus()
        onDispose { if (observer.isAlive) observer.removeOnWindowFocusChangeListener(listener) }
    }
    LaunchedEffect(model) {
        val scale = coroutineContext[MotionDurationScale]
        snapshotFlow { scale?.scaleFactor == 0f }.collect { model.motion(it) }
    }
    LaunchedEffect(model, scene, active) {
        if (scene == null || !active) return@LaunchedEffect
        while (model.snapshot === scene && model.failure == null) {
            val due = scene.nextDelay ?: break
            delay(due.coerceAtLeast(17))
            model.animate(scene)
        }
    }
    // Insets describe the whole window. When embedded in a small pane,
    // subtract the space outside this pane before applying the IME and bars.
    // Consuming WindowInsets uses the union with any parent's consumption.
    var outside by remember(view) { mutableStateOf(WindowInsets(0, 0, 0, 0)) }
    BoxWithConstraints(modifier.fillMaxSize().background(background)
        .onGloballyPositioned { bounds ->
            val origin = bounds.positionInWindow()
            val root = view.rootView
            val x = origin.x.roundToInt()
            val y = origin.y.roundToInt()
            outside = WindowInsets(x.coerceAtLeast(0), y.coerceAtLeast(0),
                (root.width - x - bounds.size.width).coerceAtLeast(0),
                (root.height - y - bounds.size.height).coerceAtLeast(0))
        }
        .consumeWindowInsets(outside)
        .safeDrawingPadding().imePadding()
        .onPreviewKeyEvent { handleShortcut(it, model) }, contentAlignment = Alignment.TopCenter) {
        val density = LocalDensity.current
        val width = constraints.maxWidth
        val height = constraints.maxHeight
        if (width == 0 || height == 0) return@BoxWithConstraints
        val size = with(density) { 16.sp.toPx() * model.textScale }
        val locales = LocalConfiguration.current.locales
        val type = remember(size, locales) { GridFont(size, locales) }
        val unit = GridUnit(width, height, type, with(density) { 48.dp.toPx() })
        LaunchedEffect(model, unit.metrics) { model.resize(unit.metrics) }
        if (scene != null && scene.cols == unit.metrics.cols) {
            key(model, scene.route, scene.scope) { Document(model, scene, unit) }
            if (active) scene.fade?.let { TransitionInk(it, unit, background) }
            scene.flash?.let { flash ->
                key(model, flash.serial) { NoticeBar(scene, flash, unit) }
            }
        }
    }
}

// The backdrop has no semantics. A press begun on the outgoing page is
// consumed here and cannot be delivered to a button exposed underneath it.
@Composable
private fun TransitionInk(fade: WindowFade, unit: GridUnit, background: Color) {
    val frame = fade.frame ?: return
    val panel = fade.panel
    val alpha = when {
        panel != null -> 1f - frame.progress
        frame.outgoing -> 1f
        else -> frame.shade
    }
    val guard = if (frame.outgoing) Modifier.testTag("cw-outgoing").pointerInput(Unit) {
        awaitPointerEventScope {
            while (true) awaitPointerEvent().changes.forEach { it.consume() }
        }
    } else Modifier
    val width = with(LocalDensity.current) { (unit.metrics.cols * unit.cell).toDp() }
    Box(Modifier.width(width).fillMaxHeight().then(guard)
        .graphicsLayer { this.alpha = alpha }
        .drawWithContent {
            if (panel == null) drawContent() else {
                clipRect((panel.x * unit.cell).toFloat(), (panel.y * unit.line).toFloat(),
                    ((panel.x + panel.width) * unit.cell).toFloat(),
                    ((panel.y + panel.height) * unit.line).toFloat(), ClipOp.Difference) {
                    this@drawWithContent.drawContent()
                }
            }
        }.background(background)) {
        if (frame.outgoing || panel != null) {
            Glyphs(unit, 0, 0, unit.metrics.rows, Modifier.matchParentSize()) { fade.ink }
        }
        if (frame.outgoing) Box(Modifier.matchParentSize().background(background.copy(alpha = frame.shade)))
    }
}

@Composable
private fun NoticeBar(scene: Page, flash: Flash, unit: GridUnit) {
    val density = LocalDensity.current
    var visible by remember { mutableStateOf((flash.expiresAt ?: Long.MAX_VALUE) > SystemClock.uptimeMillis()) }
    LaunchedEffect(Unit) {
        val end = flash.expiresAt ?: return@LaunchedEffect
        delay((end - SystemClock.uptimeMillis()).coerceAtLeast(0))
        visible = false
    }
    if (visible) {
        Box(Modifier.width(with(density) { (scene.cols * unit.cell).toDp() })) {
            val bounds = Modifier.absoluteOffset {
                IntOffset(flash.x * unit.cell, flash.y * unit.line)
            }.size(with(density) { (flash.width * unit.cell).toDp() },
                   with(density) { (flash.height * unit.line).toDp() })
                .testTag("cw-flash").semantics {
                    liveRegion = if (scene.notice.getBoolean("error")) LiveRegionMode.Assertive else LiveRegionMode.Polite
                    contentDescription = scene.notice.getString("text")
                }
            Glyphs(unit, 0, 0, flash.height, bounds) { flash.ink }
        }
    }
}

internal class GridUnit(width: Int, val viewport: Int, val type: GridFont, target: Float) {
    val font = type.size
    val cell = ceil(maxOf(font * .56f, target / 6)).toInt().coerceAtMost(width / 12).coerceAtLeast(1)
    // A 42dp line should grow to one 48dp target, not two 42dp rows.
    private val natural = maxOf(font * 1.5f, target / 2)
    val line = ceil(if (natural >= target * 5 / 6) maxOf(natural, target) else natural).toInt()
    val metrics = Metrics((width / cell).coerceIn(12, 0xffff), (viewport / line).coerceIn(6, 0xffff),
        ceil(target / cell).toInt().coerceIn(1, 6), ceil(target / line).toInt().coerceIn(1, 4))
}

private fun handleShortcut(event: KeyEvent, model: Session): Boolean {
    if (event.type != KeyEventType.KeyDown) return false
    val scene = model.snapshot ?: return false
    if (event.key == Key.Escape) {
        model.back()
        return true
    }
    if (!event.isCtrlPressed && !event.isMetaPressed) return false
    if (scene.scope == "edit" && event.key == Key.Enter) {
        model.send("commit")
        return true
    }
    val id = when {
        event.key == Key.S && scene.scope in listOf("main", "edit") -> "save"
        scene.scope != "main" -> return false
        event.key == Key.K -> "find"
        event.key == Key.Z -> if (event.isShiftPressed) "redo" else "undo"
        event.key == Key.Y -> "redo"
        else -> return false
    }
    model.send("key:$id")
    return true
}

@Composable
private fun Document(model: Session, scene: Page, unit: GridUnit) {
    val initial = if (scene.scope == "main") model.scrollRows[scene.route] ?: 0f else 0f
    val scroll = rememberScrollState((initial * unit.line).roundToInt())
    val line by rememberUpdatedState(unit.line)
    LaunchedEffect(model, scene.route, scene.scope, scroll) {
        if (scene.scope == "main") {
            snapshotFlow { scroll.value / line.toFloat() }.collect { model.scrollRows[scene.route] = it }
        }
    }
    DisposableEffect(model, scene.route, scene.scope, scroll) {
        onDispose {
            if (scene.scope == "main" && line > 0) model.scrollRows[scene.route] = scroll.value / line.toFloat()
        }
    }
    val jump = model.jump
    val body = scene.rows - scene.footer
    val visible = unit.viewport - scene.footer * unit.line
    LaunchedEffect(jump, unit.metrics, scroll.maxValue) {
        if (jump == null || scroll.maxValue == Int.MAX_VALUE) return@LaunchedEffect
        scene.nodes.firstOrNull { it.id == jump.id }?.let {
            val top = it.y * unit.line
            val end = top + it.height * unit.line
            if (top < scroll.value || end > scroll.value + visible) {
                scroll.scrollTo((top - visible / 3).coerceAtLeast(0))
            }
        }
        model.arrived(jump)
    }
    Column(Modifier.semantics { isTraversalGroup = true; paneTitle = scene.title }) {
        Band(model, scene, unit, 0, body, Modifier.testTag("document")
            .weight(1f, fill = false).verticalScroll(scroll))
        if (scene.footer > 0) Band(model, scene, unit, body, scene.rows)
    }
}

@Composable
private fun Band(model: Session, scene: Page, unit: GridUnit, first: Int, end: Int,
                 modifier: Modifier = Modifier) {
    val density = LocalDensity.current
    Box(modifier
        .size(with(density) { (scene.cols * unit.cell).toDp() },
              with(density) { ((end - first) * unit.line).toDp() })) {
        Glyphs(unit, 0, first, end, Modifier.matchParentSize()) { scene.ink }
        for (layer in scene.layers) {
            if (layer.y !in first until end) continue
            key(layer.id) {
                val bounds = Modifier.absoluteOffset {
                    IntOffset(layer.x * unit.cell, (layer.y - first) * unit.line)
                }.size(with(density) { (layer.width * unit.cell).toDp() },
                       with(density) { (layer.height * unit.line).toDp() })
                // State is read only by the draw pass, not the semantic tree.
                Glyphs(unit, layer.x, layer.y, layer.y + layer.height, bounds) { layer.ink }
            }
        }
        scene.nodes.forEachIndexed { index, node ->
            if (node.y !in first until end) return@forEachIndexed
            key(node.id) {
                val bounds = Modifier.absoluteOffset { IntOffset(node.x * unit.cell, (node.y - first) * unit.line) }
                    .size(with(density) { (node.width * unit.cell).toDp() },
                          with(density) { (node.height * unit.line).toDp() })
                    .testTag(node.id)
                Target(model, scene, node, index, unit, bounds)
            }
        }
    }
}

@Composable
private fun Glyphs(grid: GridUnit, left: Int, first: Int, end: Int, modifier: Modifier,
                   ink: () -> List<Ink>) {
    val paint = remember(grid.type) { grid.type.newPaint() }
    Canvas(modifier) {
        drawIntoCanvas { context ->
            val canvas = context.nativeCanvas
            for (run in ink()) {
                if (run.y !in first until end) continue
                val x = ((run.x - left) * grid.cell).toFloat()
                val y = ((run.y - first) * grid.line).toFloat()
                val width = (run.width * grid.cell).toFloat()
                val height = (run.height * grid.line).toFloat()
                paint.color = run.color
                if (run.text.isEmpty()) {
                    canvas.drawRect(x, y, x + width, y + height, paint)
                } else if (canvas.drawMark(run, x, y + height / 2, grid.cell.toFloat(), height, paint)) {
                    continue
                } else if (run.strokes != null) {
                    paint.strokeWidth = maxOf(1f, grid.font / 16f) * if (run.text.startsWith('━')) 2 else 1
                    for ((a, b, c, d) in run.strokes) {
                        canvas.drawLine(x + width * a, y + height * b,
                            x + width * c, y + height * d, paint)
                    }
                } else {
                    paint.isFakeBoldText = run.bold
                    paint.textScaleX = 1f
                    val advance = paint.measureText(run.text)
                    if (advance > width) paint.textScaleX = width / advance
                    val baseline = grid.type.baseline(run.text, run.bold)
                    canvas.drawText(run.text, x + width / 2, y + height / 2 + baseline, paint)
                }
            }
        }
    }
}

// Preserve one-cell geometry even when the device has no symbol fallback.
private fun android.graphics.Canvas.drawMark(
    run: Ink, left: Float, center: Float, cell: Float, height: Float, paint: Paint
): Boolean {
    val mid = left + cell / 2
    when (val mark = run.text[0]) {
        in '▀'..'▐' -> {
            if (run.text.length != 1) return false
            val top = center - height / 2
            val bottom = center + height / 2
            when (mark) {
                '▀' -> drawRect(left, top, left + cell, center, paint)
                in '▁'..'█' -> drawRect(left, bottom - height * (mark - '▀') / 8, left + cell, bottom, paint)
                '▐' -> drawRect(mid, top, left + cell, bottom, paint)
                else -> drawRect(left, top, left + cell * ('▐' - mark) / 8, bottom, paint)
            }
        }
        '■', '▪' -> {
            val full = run.text[0] == '■'
            val w = cell * if (full) .76f else .42f
            val h = if (full) minOf(height * .55f, cell * 1.4f) else w
            repeat(run.width) {
                val x = mid + it * cell
                drawRect(x - w / 2, center - h / 2, x + w / 2, center + h / 2, paint)
            }
        }
        '◉', '○' -> {
            paint.style = Paint.Style.STROKE
            paint.strokeWidth = maxOf(1f, cell * .12f)
            drawCircle(mid, center, cell * .41f, paint)
            paint.style = Paint.Style.FILL
            if (run.text == "◉") drawCircle(mid, center, cell * .21f, paint)
        }
        '◆' -> {
            val diamond = android.graphics.Path().apply {
                moveTo(mid, center - cell * .7f)
                lineTo(left + cell, center)
                lineTo(mid, center + cell * .7f)
                lineTo(left, center)
                close()
            }
            drawPath(diamond, paint)
        }
        else -> return false
    }
    return true
}
