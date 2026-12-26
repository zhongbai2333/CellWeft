package dev.cellweft.ui

import androidx.compose.foundation.layout.*
import androidx.compose.foundation.rememberScrollState
import androidx.compose.foundation.text.KeyboardActions
import androidx.compose.foundation.text.KeyboardOptions
import androidx.compose.foundation.verticalScroll
import androidx.compose.material3.*
import androidx.compose.runtime.*
import androidx.compose.ui.Modifier
import androidx.compose.ui.focus.FocusRequester
import androidx.compose.ui.focus.focusRequester
import androidx.compose.ui.semantics.selected
import androidx.compose.ui.semantics.semantics
import androidx.compose.ui.text.TextRange
import androidx.compose.ui.text.input.ImeAction
import androidx.compose.ui.text.input.KeyboardType
import androidx.compose.ui.text.input.TextFieldValue
import androidx.compose.ui.unit.dp
import org.json.JSONObject

@Composable
internal fun EditDialog(edit: Editor, model: Session) {
    val f = edit.field
    val numeric = f.kind == "stepper"
    val hint = if (numeric) "${f.min} – ${f.max} ${f.unit}" else "最多 ${f.limit} 个字符"
    val focus = remember { FocusRequester() }
    var text by remember(f.id) {
        mutableStateOf(TextFieldValue(edit.draft, selection = TextRange(0, edit.draft.length)))
    }
    AlertDialog(onDismissRequest = model::cancel,
        title = { Text(f.label) },
        text = {
            Column(Modifier.verticalScroll(rememberScrollState())) {
                OutlinedTextField(
                    value = text, onValueChange = { text = it; model.draft(it.text) },
                    modifier = Modifier.focusRequester(focus).fillMaxWidth(), singleLine = true,
                    label = { Text(f.label) },
                    isError = edit.error.isNotBlank(), supportingText = { Text(edit.error.ifBlank { hint }) },
                    keyboardOptions = KeyboardOptions(
                        keyboardType = if (numeric && f.min >= 0) KeyboardType.Number else KeyboardType.Text,
                        imeAction = ImeAction.Done
                    ),
                    keyboardActions = KeyboardActions(onDone = { model.commit() })
                )
                LaunchedEffect(f.id) { focus.requestFocus() }
            }
        },
        confirmButton = { TextButton(model::commit) { Text("应用") } },
        dismissButton = { TextButton(model::cancel) { Text("取消") } }
    )
}

@Composable
internal fun Sheet(dialog: JSONObject, model: Session) {
    val kind = dialog.getString("kind")
    val confirm = kind == "quit" || kind == "discard"
    val palette = kind == "palette"
    val items = dialog.items("items")
    val body = if (kind == "help") {
        "轻触数值或文字进行编辑。滑块松手时应用一次修改。查找可定位设置、切换主题和运行命令。\n\n保存前可以撤销、重做或放弃修改。检查运行时可取消，失败后可重试。返回键先关闭弹窗。"
    } else dialog.getString("body")
    AlertDialog(onDismissRequest = model::back,
        title = { Text(dialog.getString("title")) },
        text = {
            Column {
                if (palette) {
                    OutlinedTextField(dialog.getString("query"), { model.send("filter", "query" to it) },
                        singleLine = true, label = { Text("搜索字段或命令") },
                        modifier = Modifier.fillMaxWidth())
                }
                Column(Modifier.verticalScroll(rememberScrollState())) {
                    if (body.isNotEmpty()) Text(body)
                    if (palette && items.isEmpty()) Text("无匹配结果", Modifier.padding(top = 12.dp))
                    if (palette || kind == "choose") {
                        items.forEachIndexed { i, item ->
                            val active = kind == "choose" && i == dialog.getInt("index")
                            TextButton({ model.send("pick", "index" to i) },
                                Modifier.fillMaxWidth().heightIn(min = 48.dp).semantics { selected = active }) {
                                Row(Modifier.fillMaxWidth()) {
                                    Text(item.getString("label"), Modifier.weight(1f))
                                    if (active) Text("✓")
                                    if (palette) Text(item.getString("hint"),
                                        color = MaterialTheme.colorScheme.onSurfaceVariant,
                                        style = MaterialTheme.typography.bodySmall)
                                }
                            }
                        }
                    }
                }
            }
        },
        confirmButton = {
            if (confirm) {
                TextButton({ model.send("pick", "index" to 1) }) {
                    Text(items[1].getString("label"), color = MaterialTheme.colorScheme.error)
                }
            } else TextButton(model::back) { Text("返回") }
        },
        dismissButton = {
            if (confirm) TextButton(model::back) { Text(items[0].getString("label")) }
        }
    )
}
