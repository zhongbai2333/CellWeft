package dev.cellweft.ui

import android.os.Looper
import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.setValue
import androidx.lifecycle.ViewModel
import org.json.JSONObject
import java.io.File

internal object NativeBridge {
    init { System.loadLibrary("cellweft_mobile") }
    external fun exchange(request: String): String
}

private fun json(vararg fields: Pair<String, Any?>) = JSONObject().apply {
    fields.forEach { (key, value) -> put(key, value) }
}

internal fun JSONObject.items(key: String): List<JSONObject> {
    val array = optJSONArray(key) ?: return emptyList()
    return List(array.length()) { array.getJSONObject(it) }
}

internal class Field(node: JSONObject) {
    val id = node.getString("id")
    val label = node.getString("label")
    val group = node.getString("group")
    val help = node.getString("help")
    val display = node.getString("display")
    val enabled = !node.getBoolean("disabled") && !node.getBoolean("read_only")
    val presentation = node.optString("presentation")
    private val control = node.getJSONObject("control")
    val kind = control.getString("kind")
    val raw = control.optString("value")
    val options = control.items("options")
    val min = control.optInt("min")
    val max = control.optInt("max")
    val unit = control.optString("unit")
    val limit = control.optInt("limit")
}

internal class Page(snapshot: JSONObject) {
    val brand = snapshot.getString("brand")
    val title = snapshot.getString("title")
    val subtitle = snapshot.getString("subtitle")
    val panel = if (snapshot.isNull("panel_title")) "" else snapshot.getString("panel_title")
    val art = snapshot.getString("art")
    val layout = snapshot.optJSONObject("layout")
    private val form = snapshot.getJSONObject("form")
    val fields = form.items("nodes").map(::Field)
    val focus = form.optString("focus")
    val errors = snapshot.getJSONObject("errors")
    val dirty = snapshot.getBoolean("dirty")
    val modified = snapshot.getJSONArray("modified").let { list ->
        (0 until list.length()).map { list.getString(it) }.toSet()
    }
    val undo = snapshot.getBoolean("can_undo")
    val redo = snapshot.getBoolean("can_redo")
    val retry = snapshot.getBoolean("can_retry")
    val theme = snapshot.getJSONObject("theme")
    val notice = snapshot.getJSONObject("notice")
    val task = snapshot.optJSONObject("task")
    val dialog = snapshot.optJSONObject("dialog")
}

internal data class Editor(val field: Field, val draft: String, val error: String = "")
internal data class Jump(val id: String, val serial: Long)

// A ViewModel retains exactly one Rust handle, including across configuration changes.
// It never holds an Activity. Only the editor's uncommitted text belongs to Compose.
internal class Session(page: String, directory: File?) : ViewModel() {
    private var handle: Long? = null
    var snapshot by mutableStateOf<Page?>(null)
        private set
    var failure by mutableStateOf<String?>(null)
        private set
    var editor by mutableStateOf<Editor?>(null)
        private set
    var jump by mutableStateOf<Jump?>(null)
        private set
    var exiting by mutableStateOf(false)
        private set

    init { request("open", "app" to page, "directory" to directory?.absolutePath) }

    private fun request(op: String, vararg data: Pair<String, Any?>): String {
        check(Looper.myLooper() == Looper.getMainLooper())
        try {
            val req = json("api" to 1, "op" to op, "handle" to handle, *data)
            val reply = JSONObject(NativeBridge.exchange(req.toString()))
            check(reply.getInt("api") == 1) { "运行库版本不匹配" }
            check(!reply.has("error")) { reply.optString("error") }
            val effect = reply.getString("effect")
            if (op == "close") {
                handle = null
                return effect
            }
            handle = reply.getLong("handle")
            val current = Page(reply.getJSONObject("screen"))
            snapshot = current
            if (effect == "edit") {
                val field = current.fields.first { it.id == current.focus }
                editor = Editor(field, field.raw)
            }
            if (effect == "exit") exiting = true
            return effect
        } catch (e: Exception) {
            failure = e.message ?: "无法读取界面"
        } catch (e: LinkageError) {
            failure = "无法加载此设备的 CellWeft 运行库"
        }
        return "rejected"
    }

    fun send(op: String, vararg data: Pair<String, Any?>): String {
        val palette = op == "pick" && snapshot?.dialog?.optString("kind") == "palette"
        val result = request("send", "intent" to json("op" to op, *data))
        val p = snapshot ?: return result
        if (p.dialog == null && (palette || op == "undo" || op == "redo" ||
                op == "save" && p.errors.length() > 0)) {
            jump = Jump(p.focus, (jump?.serial ?: 0) + 1)
        }
        return result
    }

    fun field(f: Field, action: String = "activate", value: Any? = null) =
        send("field", "id" to f.id, "action" to json("type" to action, "value" to value))

    fun tick(ticket: Long) {
        if (snapshot?.task?.getLong("ticket") == ticket) request("tick", "ticket" to ticket)
    }
    fun arrived(target: Jump) { if (jump == target) jump = null }
    fun exitHandled() { exiting = false }
    fun draft(text: String) { editor = editor?.copy(draft = text, error = "") }
    fun cancel() { editor = null }
    fun commit() {
        val edit = editor ?: return
        val value: Any = if (edit.field.kind == "stepper") {
            edit.draft.trim().toIntOrNull() ?: run {
                editor = edit.copy(error = "请输入整数")
                return
            }
        } else edit.draft
        editor = if (field(edit.field, "set", value) == "rejected") {
            edit.copy(error = snapshot?.notice?.getString("text") ?: "输入无效")
        } else null
    }
    fun back() {
        when {
            editor != null -> cancel()
            snapshot?.dialog != null -> send("back")
            else -> send("quit")
        }
    }
    override fun onCleared() {
        if (handle != null) request("close")
    }
}
