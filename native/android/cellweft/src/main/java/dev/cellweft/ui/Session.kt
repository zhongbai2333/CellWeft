package dev.cellweft.ui

import android.os.Looper
import android.os.SystemClock
import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.setValue
import androidx.compose.ui.graphics.Color
import androidx.compose.ui.text.TextRange
import androidx.compose.ui.text.input.TextFieldValue
import androidx.lifecycle.ViewModel
import org.json.JSONObject
import java.io.File
import kotlin.math.roundToInt

internal object NativeBridge {
    init { System.loadLibrary("cellweft_mobile") }
    external fun exchange(request: String): String
}

private fun json(vararg fields: Pair<String, Any?>) = JSONObject().apply {
    fields.forEach { (key, value) -> put(key, value) }
}

private fun <T> JSONObject.items(key: String, convert: (JSONObject) -> T): List<T> {
    val array = getJSONArray(key)
    return List(array.length()) { convert(array.getJSONObject(it)) }
}

internal fun JSONObject.color(key: String) = Color(getInt(key) or 0xff000000.toInt())

internal data class Metrics(val cols: Int, val rows: Int, val minW: Int, val minH: Int) {
    fun encode() = json("cols" to cols, "rows" to rows, "min_w" to minW, "min_h" to minH)
}

internal open class Cells(source: JSONObject) {
    val x = source.getInt("x")
    val y = source.getInt("y")
    val width = source.getInt("w")
    val height = source.getInt("h")
}

internal class Ink(source: JSONObject) : Cells(source) {
    val color = source.getInt("color") or 0xff000000.toInt()
    val text = source.getString("text")
    val bold = source.getBoolean("bold")
    val strokes = source.optJSONArray("strokes")?.let { lines ->
        Array(lines.length()) { i ->
            val line = lines.getJSONArray(i)
            FloatArray(4) { line.getInt(it) / 12f }
        }
    }
}

internal class Region(source: JSONObject) : Cells(source) {
    val id = source.getString("id")
    val role = source.getString("role")
    val label = source.getString("label")
    val value = source.getString("value")
    val help = source.getString("help")
    val checked = if (source.isNull("checked")) null else source.getBoolean("checked")
    val expanded = if (source.isNull("expanded")) null else source.getBoolean("expanded")
    val disabled = source.getBoolean("disabled")
    val invalid = source.getBoolean("invalid")
    val range = source.optJSONArray("range")?.let { list -> List(3) { list.getInt(it) } }
}

internal class PaintLayer(source: JSONObject) : Cells(source) {
    val id = source.getInt("id")
    var ink by mutableStateOf(source.items("ink", ::Ink))
}

internal class Flash(source: JSONObject) : Cells(source) {
    val serial = source.getLong("serial")
    val expiresAt = source.getLong("remaining_ms").takeIf { it > 0 }?.plus(SystemClock.uptimeMillis())
    val ink = source.items("ink", ::Ink)
}

private fun JSONObject.nextDelay() = optLong("next_ms", -1).takeIf { it > 0 }

internal class FadeFrame(source: JSONObject) {
    val outgoing = source.getBoolean("outgoing")
    val shade = source.getDouble("shade").toFloat()
    val progress = source.getDouble("progress").toFloat()
}

// One bounded paint-only buffer. A tick never replaces semantic nodes.
internal class WindowFade(source: JSONObject) {
    val panel = source.optJSONObject("panel")?.let(::Cells)
    var ink = source.items("ink", ::Ink)
        private set
    var frame by mutableStateOf<FadeFrame?>(FadeFrame(source.getJSONObject("frame")))
        private set
    fun advance(next: FadeFrame?) {
        if (next == null || (panel == null && !next.outgoing)) ink = emptyList()
        frame = next
    }
}

internal class Page(source: JSONObject, val fade: WindowFade? = null) {
    val version = source.getLong("version")
    val scope = source.getString("scope")
    val route = source.optString("page", "")
    val canBack = source.optBoolean("can_back", false)
    val title = source.getString("title")
    val cols = source.getInt("cols")
    val rows = source.getInt("rows")
    val footer = source.getInt("footer")
    val theme = source.getJSONObject("theme")
    private val feedback = source.optJSONArray("feedback")
    val hover = Color((feedback?.optInt(0) ?: theme.getInt("accent")) or 0xff000000.toInt())
    val pressed = Color((feedback?.optInt(1) ?: theme.getInt("warning")) or 0xff000000.toInt())
    val notice = source.getJSONObject("notice")
    val statusError = source.optBoolean("status_error")
    val flash = source.optJSONObject("flash")?.let(::Flash)
    val focus = source.getString("focus")
    val ticket = source.optJSONObject("task")?.getLong("ticket")
    val layers = if (source.has("layers")) source.items("layers", ::PaintLayer) else emptyList()
    var nextDelay = source.nextDelay()
    val ink = source.items("ink", ::Ink)
    val nodes = source.items("nodes", ::Region)
}

internal data class Jump(val id: String, val serial: Long)

// The ViewModel keeps the same Rust handle and IME text across Activity rotation.
// All coordinates, field decisions, navigation and validation come from Rust.
internal class Session(page: String, directory: File?) : ViewModel() {
    private var handle: Long? = null
    private var metrics: Metrics? = null
    private var reduced = false
    private var serial = 0L
    // Logical rows are local to this retained host, independent of density.
    val scrollRows = mutableMapOf<String, Float>()
    var snapshot by mutableStateOf<Page?>(null)
        private set
    var failure by mutableStateOf<String?>(null)
        private set
    var draft by mutableStateOf(TextFieldValue())
        private set
    var jump by mutableStateOf<Jump?>(null)
        private set
    var exiting by mutableStateOf(false)
        private set

    val textScale = (request("open", "app" to page, "directory" to directory?.absolutePath)
        ?.optJSONObject("screen")?.optJSONObject("style")?.optInt("text_scale", 100) ?: 100) / 100f

    private fun request(op: String, vararg data: Pair<String, Any?>): JSONObject? {
        check(Looper.myLooper() == Looper.getMainLooper())
        return try {
            val req = json("api" to 1, "op" to op, "handle" to handle, *data)
            val reply = JSONObject(NativeBridge.exchange(req.toString()))
            check(reply.getInt("api") == 1) { "运行库版本不匹配" }
            check(!reply.has("error")) { reply.optString("error") }
            handle = if (op == "close") null else reply.getLong("handle")
            reply
        } catch (e: Exception) {
            failure = e.message ?: "无法读取字符界面"
            null
        } catch (e: LinkageError) {
            failure = "无法加载此设备的 CellWeft 运行库"
            null
        }
    }

    fun resize(size: Metrics) {
        if (size == metrics) return
        metrics = size
        render()
    }

    fun update(text: TextFieldValue) {
        val changed = draft.text != text.text || draft.composition != null
        draft = text
        if (changed && text.composition == null && snapshot?.scope == "palette") send("search")
    }

    fun send(id: String, version: Long? = snapshot?.version, number: Int? = null) {
        if (version == null || version != snapshot?.version) return
        if (draft.composition != null && id in listOf("commit", "key:enter", "key:save")) return
        val text = if (id == "search" || snapshot?.scope == "edit") draft.text else null
        render(json("version" to version, "id" to id, "number" to number, "text" to text))
    }

    private fun render(event: JSONObject? = null, ticket: Long? = null) {
        val size = metrics ?: return
        val old = snapshot
        val result = request("frame", "metrics" to size.encode(),
            "now_ms" to SystemClock.uptimeMillis(), "reduced" to reduced,
            "scroll_row" to old?.takeIf { it.scope == "main" }?.let { scrollRows[it.route]?.roundToInt() },
            "event" to event, "ticket" to ticket) ?: return
        val next = Page(result.getJSONObject("scene"), result.optJSONObject("fade")?.let(::WindowFade))
        snapshot = next
        val effect = result.getString("effect")
        if (effect == "exit") exiting = true
        if (old?.scope != next.scope) {
            val value = next.nodes.firstOrNull { it.id == "edit" || it.id == "search" }?.value.orEmpty()
            draft = TextFieldValue(value, TextRange(0, value.length))
        }
        val op = event?.optString("id")
        val returning = next.scope == "main" && old != null &&
            (old.scope != next.scope || old.route != next.route || op == "key:back" || op == "back")
        val invalidField = op != null && next.flash == null && next.statusError &&
            old?.notice?.optLong("serial") != next.notice.optLong("serial") &&
            next.nodes.any { it.id == next.focus && it.invalid }
        val opening = old?.scope != next.scope && next.scope in listOf("popup", "choose", "splash")
        if (returning || opening || invalidField || op?.startsWith("nav:") == true ||
            op in listOf("undo", "redo", "key:up", "key:down", "key:undo", "key:redo") ||
            op in listOf("save","key:save") && next.statusError ||
            next.scope == "edit" && effect == "rejected") {
            jump = Jump(next.focus, ++serial)
        }
    }

    fun arrived(target: Jump) { if (jump == target) jump = null }
    fun exitHandled() { exiting = false }
    fun back() = send(if (snapshot?.scope == "main" && snapshot?.canBack != true) "key:quit" else "key:back")
    fun tick(ticket: Long) { if (snapshot?.ticket == ticket) render(ticket = ticket) }
    fun motion(reduce: Boolean) {
        if (reduced == reduce) return
        reduced = reduce
        render()
    }

    fun animate(page: Page) {
        val size = metrics ?: return
        if (snapshot !== page || reduced) return
        val result = request("animate", "metrics" to size.encode(),
            "version" to page.version, "now_ms" to SystemClock.uptimeMillis()) ?: return
        val damage = result.optJSONObject("damage") ?: return render()
        if (damage.getLong("version") != page.version) return render()
        val changes = damage.getJSONArray("layers")
        for (index in 0 until changes.length()) {
            val change = changes.getJSONObject(index)
            val layer = page.layers.getOrNull(change.getInt("id")) ?: return render()
            layer.ink = change.items("ink", ::Ink)
        }
        page.fade?.advance(damage.optJSONObject("fade")?.let(::FadeFrame))
        page.nextDelay = damage.nextDelay()
    }

    override fun onCleared() {
        if (handle != null) request("close")
    }
}
