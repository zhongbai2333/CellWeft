package dev.cellweft.demo

import androidx.compose.ui.semantics.SemanticsActions
import androidx.compose.ui.test.*
import androidx.compose.ui.test.junit4.createComposeRule
import androidx.compose.runtime.mutableStateOf
import androidx.test.ext.junit.runners.AndroidJUnit4
import androidx.test.platform.app.InstrumentationRegistry
import dev.cellweft.ui.CellWeftScreen
import java.io.File
import java.util.UUID
import org.junit.Rule
import org.junit.Test
import org.junit.runner.RunWith

@RunWith(AndroidJUnit4::class)
class CellWeftTest {
    @get:Rule val ui = createComposeRule()

    private fun open(name: String = "studio") {
        ui.setContent { CellWeftScreen(name, persistent = false, onExit = {}) }
    }

    private fun tap(text: String) = ui.onNodeWithText(text).performClick()
    private fun field(label: String) = ui.onNodeWithContentDescription(label)
    private fun edit() = ui.onNode(hasSetTextAction())

    @Test fun controlsHistoryAndDiscard() {
        open()
        field("增加首行缩进").performClick()
        ui.onNodeWithText("3 em").assertExists()
        tap("撤销")
        ui.onNodeWithText("2 em").assertExists()
        tap("重做")
        ui.onNodeWithText("3 em").assertExists()
        field("正文字体").performClick()
        tap("黑体")
        ui.onNodeWithText("黑体", substring = true).assertExists()
        tap("放弃修改")
        tap("继续编辑")
        ui.onNodeWithText("3 em").assertExists()
        tap("放弃修改")
        ui.onAllNodesWithText("放弃修改").onLast().performClick()
        ui.onNodeWithText("2 em").assertExists()
        ui.onNodeWithText("宋体", substring = true).assertExists()
    }

    @Test fun numbersValidationAndSave() {
        open()
        field("输入正文字号").performClick()
        edit().performTextReplacement("999")
        tap("应用")
        edit().assertExists()
        edit().performTextReplacement("30")
        tap("应用")
        tap("保存 •")
        ui.onNodeWithText("标题字号不能小于正文字号").assertExists()
        field("正文字号").performSemanticsAction(SemanticsActions.SetProgress) { it(21f) }
        ui.onNodeWithText("21 px").assertExists()
        tap("保存 •")
        ui.onNodeWithText("已保存到会话，退出后不保留").assertExists()
    }

    @Test fun unicodeAndPalette() {
        open()
        tap("查找")
        edit().performTextReplacement("name")
        ui.onNode(hasText("方案名称") and hasClickAction()).performClick()
        field("方案名称").performScrollTo().performClick()
        edit().performTextReplacement("潮汐 🌊 e\u0301")
        tap("应用")
        tap("样式预览")
        ui.onNodeWithText("潮汐 🌊 e\u0301 ·", substring = true).assertExists()
        tap("返回")
        ui.onNodeWithText("居左").performScrollTo().performClick().assertIsSelected()
        field("标题加粗").performScrollTo().assertIsOn().performClick().assertIsOff()
    }

    @Test fun taskAndTheme() {
        open()
        field("切换主题").performClick()
        ui.onNodeWithText("深海").assertExists()
        field("检查版式").performScrollTo().performClick()
        tap("取消任务")
        ui.onNodeWithText("任务已取消").assertExists()
        field("检查版式").performClick()
        ui.waitUntil(8000) {
            ui.onAllNodesWithText("检查通过", substring = true).fetchSemanticsNodes().isNotEmpty()
        }
    }

    @Test fun legacyPageHonorsReadOnlyAndDisabledFields() {
        open("profile")
        field("存储范围").assertIsNotEnabled()
        field("云端同步").assertIsNotEnabled()
        field("显示名称").performClick()
        edit().performTextReplacement("墨水")
        tap("取消")
        ui.onAllNodesWithText("墨水", substring = true).assertCountEquals(0)
    }

    @Test fun independentEditorsDetectStorageConflicts() {
        val app = InstrumentationRegistry.getInstrumentation().targetContext
        val dir = File(app.cacheDir, UUID.randomUUID().toString())
        val instance = mutableStateOf("first")
        try {
            ui.setContent {
                CellWeftScreen("studio", onExit = {}, instance = instance.value, storageDirectory = dir)
            }
            field("增加首行缩进").performClick()
            ui.runOnIdle { instance.value = "second" }
            ui.onNodeWithText("2 em").assertExists()
            field("减少首行缩进").performClick()
            tap("保存 •")
            ui.onNodeWithText("已保存").assertExists()
            ui.runOnIdle { instance.value = "first" }
            ui.onNodeWithText("3 em").assertExists()
            tap("保存 •")
            ui.onNodeWithText("文件已被其他程序修改", substring = true).assertExists()
            ui.runOnIdle { instance.value = "reload" }
            ui.onNodeWithText("1 em").assertExists()
        } finally {
            dir.deleteRecursively()
        }
    }
}
