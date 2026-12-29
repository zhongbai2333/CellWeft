package dev.cellweft.ui

import androidx.compose.foundation.border
import androidx.compose.foundation.clickable
import androidx.compose.foundation.gestures.awaitEachGesture
import androidx.compose.foundation.gestures.awaitFirstDown
import androidx.compose.foundation.hoverable
import androidx.compose.foundation.gestures.detectTapGestures
import androidx.compose.foundation.interaction.MutableInteractionSource
import androidx.compose.foundation.interaction.collectIsFocusedAsState
import androidx.compose.foundation.interaction.collectIsPressedAsState
import androidx.compose.foundation.interaction.collectIsHoveredAsState
import androidx.compose.foundation.layout.Box
import androidx.compose.foundation.layout.fillMaxWidth
import androidx.compose.foundation.layout.padding
import androidx.compose.foundation.text.BasicTextField
import androidx.compose.foundation.text.KeyboardActions
import androidx.compose.foundation.text.KeyboardOptions
import androidx.compose.runtime.*
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.draw.drawWithContent
import androidx.compose.ui.geometry.Offset
import androidx.compose.ui.graphics.drawscope.Stroke
import androidx.compose.ui.focus.FocusRequester
import androidx.compose.ui.focus.focusRequester
import androidx.compose.ui.graphics.SolidColor
import androidx.compose.ui.input.pointer.PointerEventPass
import androidx.compose.ui.input.pointer.pointerInput
import androidx.compose.ui.semantics.*
import androidx.compose.ui.state.ToggleableState
import androidx.compose.ui.text.TextStyle
import androidx.compose.ui.text.font.FontFamily
import androidx.compose.ui.text.input.ImeAction
import androidx.compose.ui.text.input.KeyboardType
import androidx.compose.ui.unit.dp
import androidx.compose.ui.platform.LocalDensity
import kotlin.math.roundToInt

// Keep feedback in the same bounds as the semantic node. It never creates
// another tap handler, focus stop or frame request in the Rust application.
private fun Modifier.feedback(
    page: Page, focus: Boolean, hover: Boolean, pressed: Boolean, position: Float? = null
) = if (!focus && !hover && !pressed) this else drawWithContent {
    drawContent()
    fun outline(color: androidx.compose.ui.graphics.Color, weight: Float) {
        val inset = Offset(weight / 2, weight / 2)
        drawRect(color, inset, androidx.compose.ui.geometry.Size(size.width - weight, size.height - weight),
            style = Stroke(weight))
    }
    if (focus) outline(page.theme.color("foreground"), 1.5.dp.toPx())
    if (hover || pressed) {
        val tint = if (pressed) page.pressed else page.hover
        val line = 2.dp.toPx()
        drawRect(tint.copy(alpha = if (pressed) .17f else .10f))
        val bottom = size.height - if (pressed) line else line / 2
        drawLine(tint, Offset(0f, bottom), Offset(size.width, bottom), if (pressed) line * 2 else line)
        if (pressed) {
            outline(tint, line)
            if (position != null) {
                val x = position.coerceIn(line / 2, size.width - line / 2)
                drawLine(tint, Offset(x, 0f), Offset(x, size.height), line)
            }
        }
    }
}

@Composable
internal fun Target(model: Session, scene: Page, node: Region, index: Int, grid: GridUnit, modifier: Modifier) {
    if (node.role == "input" || node.role == "number" || node.role == "textarea") {
        Editor(model, scene, node, grid, modifier)
        return
    }
    val version = scene.version
    val active = node.role !in setOf("heading", "status", "read")
    val range = node.range
    val area = modifier.semantics {
        if (node.role != "label") {
            traversalIndex = index.toFloat()
            contentDescription = node.label
            if (node.value.isNotEmpty() && node.role != "switch") stateDescription = node.value
            node.expanded?.let { stateDescription = if (it) "已展开" else "已收起" }
            if (node.disabled) disabled()
            if (node.invalid) error(node.help)
            when (node.role) {
                "heading" -> heading()
                "status" -> if (node.id != "progress") {
                    liveRegion = if (scene.statusError) LiveRegionMode.Assertive else LiveRegionMode.Polite
                }
                "switch" -> toggleableState = ToggleableState(node.checked == true)
                "option" -> selected = node.checked == true
            }
        }
    }
    if (!active) {
        Box(area)
        return
    }
    if (node.role == "label") {
        Box(modifier.pointerInput(version) { detectTapGestures { model.send(node.id, version) } })
        return
    }
    val interaction = remember { MutableInteractionSource() }
    val focused by interaction.collectIsFocusedAsState()
    val hovered by interaction.collectIsHoveredAsState()
    if (range != null) {
        var contact by remember(version, grid.cell) { mutableStateOf<Float?>(null) }
        val (lo, now, hi) = range
        fun set(value: Int) = model.send(node.id, version, value.coerceIn(lo, hi))
        fun position(x: Float) {
            val fraction = ((x / grid.cell - .5f) / (node.width - 1).coerceAtLeast(1)).coerceIn(0f, 1f)
            set((lo + fraction * (hi.toDouble() - lo)).roundToInt())
        }
        Box(area.semantics {
            progressBarRangeInfo = ProgressBarRangeInfo(now.toFloat(), lo.toFloat()..hi.toFloat(),
                (hi.toLong() - lo - 1).coerceIn(0, Int.MAX_VALUE.toLong()).toInt())
            setProgress { value ->
                if (node.disabled || !value.isFinite()) false else {
                    set(value.roundToInt())
                    true
                }
            }
        }.hoverable(interaction, enabled = !node.disabled)
            .feedback(scene, focused, hovered, contact != null, contact)
            .pointerInput(version, grid.cell, node.disabled) {
                if (node.disabled) return@pointerInput
                // Do not consume the down event. Only a horizontal drag wins
                // over the scroll view; cancellation is sticky until release.
                awaitEachGesture {
                    val down = awaitFirstDown(requireUnconsumed = false)
                    val slop = viewConfiguration.touchSlop
                    var horizontal = false
                    contact = down.position.x
                    try {
                        while (true) {
                            val event = awaitPointerEvent()
                            val change = event.changes.singleOrNull() ?: break
                            if (change.id != down.id || change.isConsumed || model.snapshot?.version != version) break
                            val delta = change.position - down.position
                            val dx = kotlin.math.abs(delta.x)
                            val dy = kotlin.math.abs(delta.y)
                            if (dy > slop && dy > dx) break
                            if (dx > slop && dx >= dy) horizontal = true
                            val (x, y) = change.position
                            if (!change.pressed) {
                                if (x >= 0 && x < size.width && y >= 0 && y < size.height) {
                                    change.consume()
                                    position(x)
                                }
                                break
                            }
                            if (horizontal) change.consume()
                            contact = x
                        }
                    } finally {
                        contact = null
                    }
                }
            })
        return
    }
    val pressed by interaction.collectIsPressedAsState()
    val role = when (node.role) {
        "switch" -> Role.Switch
        "option" -> Role.RadioButton
        else -> Role.Button
    }
    // In a vertical scroller Compose can defer the click indication until
    // tap slop is resolved. Show contact immediately without claiming it.
    var held by remember { mutableStateOf<Long?>(null) }
    val outline = if (node.disabled) Modifier else Modifier.feedback(
        scene, focused, hovered, pressed || held == version
    )
    // clickable updates its lambda during recomposition. Capture the original
    // version on down so a press cannot migrate to a target after a reflow.
    val requester = remember { FocusRequester() }
    val jump = model.jump
    if (jump?.id == node.id && !node.disabled) {
        LaunchedEffect(jump) { requester.requestFocus() }
    }
    val guarded = area.focusRequester(requester).pointerInput(model, node.id) {
        awaitEachGesture {
            val first = awaitFirstDown(requireUnconsumed = false, pass = PointerEventPass.Initial)
            val initial = model.snapshot?.version
            var cancelled = false
            held = initial
            try {
                do {
                    val current = awaitPointerEvent(PointerEventPass.Initial)
                    cancelled = cancelled || initial != model.snapshot?.version || current.changes.size > 1
                    val contact = current.changes.firstOrNull { it.id == first.id } ?: break
                    val outside = contact.position.x !in 0f..size.width.toFloat() ||
                        contact.position.y !in 0f..size.height.toFloat()
                    if (outside || (contact.position - first.position).getDistance() > viewConfiguration.touchSlop) {
                        held = null
                    }
                    if (cancelled) {
                        held = null
                        contact.consume()
                    }
                } while (contact.pressed)
            } finally {
                held = null
            }
        }
    }
    Box(guarded.then(outline).clickable(
        interactionSource = interaction, indication = null,
        enabled = !node.disabled, role = role,
        onClickLabel = listOfNotNull(when (node.role) {
            "spinbutton", "textbox" -> "编辑"
            "combobox" -> "选择"
            "switch" -> "切换"
            else -> null
        }, node.help.takeIf { it.isNotBlank() && !node.invalid }).joinToString("。").ifEmpty { null }
    ) { model.send(node.id, version) })
}

@Composable
private fun Editor(model: Session, scene: Page, node: Region, grid: GridUnit, modifier: Modifier) {
    val request = remember { FocusRequester() }
    val numeric = node.role == "number"
    val multiline = node.role == "textarea"
    val accent = scene.theme.color(if (node.invalid) "error" else "accent")
    val label = node.label
    BasicTextField(
        value = model.draft,
        onValueChange = model::update,
        singleLine = !multiline,
        modifier = modifier.focusRequester(request).border(1.dp, accent).semantics {
            contentDescription = label
            if (node.invalid) error(scene.notice.getString("text"))
        },
        keyboardOptions = KeyboardOptions(
            keyboardType = if (numeric) KeyboardType.Number else KeyboardType.Text,
            imeAction = if (multiline) ImeAction.Default else if (node.id == "search") ImeAction.Search else ImeAction.Done
        ),
        keyboardActions = KeyboardActions(
            onDone = { model.send("key:enter") },
            onSearch = { model.send("key:enter") }
        ),
        textStyle = TextStyle(color = scene.theme.color("foreground"), fontFamily = FontFamily.Monospace,
            fontSize = with(LocalDensity.current) { grid.font.toSp() }),
        cursorBrush = SolidColor(accent),
        decorationBox = { inner ->
            Box(Modifier.fillMaxWidth().padding(horizontal = 6.dp), contentAlignment = if (multiline) Alignment.TopStart else Alignment.CenterStart) {
                inner()
            }
        }
    )
    LaunchedEffect(request) { request.requestFocus() }
}
