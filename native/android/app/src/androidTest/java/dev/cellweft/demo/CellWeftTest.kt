package dev.cellweft.demo

import androidx.compose.foundation.layout.Box
import androidx.compose.foundation.layout.size
import androidx.compose.runtime.Composable
import androidx.compose.runtime.CompositionLocalProvider
import androidx.compose.runtime.SideEffect
import androidx.compose.runtime.mutableStateOf
import androidx.compose.ui.Modifier
import androidx.compose.ui.graphics.asAndroidBitmap
import androidx.compose.ui.node.RootForTest
import androidx.compose.ui.platform.LocalDensity
import androidx.compose.ui.platform.LocalView
import androidx.compose.ui.semantics.SemanticsActions
import androidx.compose.ui.semantics.SemanticsProperties
import androidx.compose.ui.semantics.getAllSemanticsNodes
import androidx.compose.ui.test.*
import androidx.compose.ui.test.junit4.createAndroidComposeRule
import androidx.compose.ui.text.AnnotatedString
import androidx.compose.ui.unit.Density
import androidx.compose.ui.unit.dp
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
    @get:Rule val ui = createAndroidComposeRule<TestHostActivity>()
    private lateinit var root: RootForTest

    private fun mount(content: @Composable () -> Unit) {
        ui.activityRule.scenario.onActivity { host ->
            host.mount {
                val view = LocalView.current
                SideEffect { root = view as RootForTest }
                content()
            }
        }
        ui.waitForIdle()
    }

    private fun open(name: String = "studio") {
        mount { CellWeftScreen(name, persistent = false, onExit = {}) }
    }

    private fun node(id: String) = ui.onNodeWithTag(id)
    private fun tap(id: String): SemanticsNodeInteraction {
        // performClick injects a physical touch. The new semantics are available
        // immediately, but the old page still owns the glass until the midpoint.
        ui.waitUntil(3000) { ui.onAllNodesWithTag("cw-outgoing").fetchSemanticsNodes().isEmpty() }
        val target = node(id)
        if (!target.isDisplayed()) target.performScrollTo()
        return target.performClick()
    }
    private fun read(id: String, value: String) = node(id).assert(hasStateDescription(value))
    private fun status(text: String) = node("status").assert(hasContentDescription(text, substring = true))
    private fun enter(value: String, id: String = "edit") {
        // IME insets can still change between idle checks. Resolve the focused
        // editor and run its public SetText action in the same UI-thread turn
        // so that layout and the test never observe Compose state concurrently.
        val editor = hasTestTag(id) and hasSetTextAction() and isFocused()
        ui.waitUntil(5000) {
            ui.runOnUiThread {
                val input = root.semanticsOwner.getAllSemanticsNodes(mergingEnabled = false)
                    .singleOrNull(editor::matches) ?: return@runOnUiThread false
                check(input.config[SemanticsActions.SetText].action?.invoke(AnnotatedString(value)) == true)
                true
            }
        }
        ui.waitForIdle()
    }
    private fun command(name: String) {
        node("find").performScrollTo().performSemanticsAction(SemanticsActions.OnClick)
        enter(name, "search")
        ui.onNode(hasContentDescription(name) and hasClickAction()).performScrollTo().performClick()
    }

    @Test fun modalOwnsTargetsAndBannerNeverBecomesAButton() {
        open("layers")
        ui.waitUntil(8000) { ui.onAllNodesWithTag("field:review").fetchSemanticsNodes().isNotEmpty() }
        tap("field:dock")
        node("field:review").assertDoesNotExist()
        tap("pick:1")
        tap("field:review")
        node("field:ping").assertDoesNotExist()
        node("pick:0").assertHeightIsAtLeast(48.dp).assertHasClickAction()
        tap("back")
        tap("field:review")
        tap("pick:0")
        node("cw-flash").assertContentDescriptionEquals("交接单已确认").assertHasNoClickAction()
        node("field:ping").assertHasClickAction()
        ui.waitUntil(6000) { ui.onAllNodesWithTag("cw-flash").fetchSemanticsNodes().isEmpty() }
    }

    @Test fun navigationExposesOnlyTheNewAccessibilityActionsImmediately() {
        open("flow")
        node("field:open").performSemanticsAction(SemanticsActions.OnClick)
        node("field:open").assertDoesNotExist()
        node("field:advanced").performSemanticsAction(SemanticsActions.OnClick)
        read("field:advanced", "已展开")
        node("cw-outgoing").assertDoesNotExist()
    }

    @Test fun pageAndDisclosureSurviveRecreationAndBackRestoresTheParent() {
        open("flow")
        node("field:advanced").assertDoesNotExist()
        tap("field:open")
        node("field:open").assertDoesNotExist()
        read("field:advanced", "已收起")
        node("field:hours").assertDoesNotExist()
        tap("field:advanced")
        read("field:advanced", "已展开")
        tap("inc:hours")
        ui.activityRule.scenario.recreate()
        read("field:hours", "7 h")
        ui.activityRule.scenario.onActivity { it.onBackPressedDispatcher.onBackPressed() }
        read("field:advanced", "已收起")
        node("field:hours").assertDoesNotExist()
        tap("back")
        tap("field:open")
        tap("field:advanced")
        read("field:hours", "7 h")
        for (id in listOf("field:advanced","back","field:export")) {
            node(id).performScrollTo().assertWidthIsAtLeast(48.dp).assertHeightIsAtLeast(48.dp)
        }
    }

    @Test fun taskInspectionIsSeparateFromCancelAndFollowsTheUser() {
        open("flow")
        tap("field:open")
        tap("field:export")
        tap("back")
        node("field:open").assertExists()
        tap("tasks")
        tap("pick:0")
        node("pick:1").assert(hasContentDescription("取消运行", substring = true))
        tap("back")
        tap("back")
        node("progress").assertExists()
        tap("stop")
        node("progress").assertDoesNotExist()
        tap("field:recent")
        node("title").assert(hasContentDescription("最近任务记录", substring = true))
        tap("back")
        node("field:open").assertIsDisplayed()
    }

    @Test fun mixedScriptInkTracksTheCapitalsAndDigits() {
        // Fix the density of the test surface only. The positions are grid
        // columns in the monitor fixture and survive device pixel changes.
        val density = 1.5f
        val cell = kotlin.math.ceil(16f * density * .56f).toInt()
        mount {
            CompositionLocalProvider(LocalDensity provides Density(density, 1f)) {
                CellWeftScreen("monitor", persistent = false, onExit = {})
            }
        }
        fun compare(row: SemanticsNodeInteraction, left: IntRange, right: IntRange) {
            val image = row.captureToImage().asAndroidBitmap()
            fun center(cols: IntRange): Float {
                var top = image.height
                var bottom = -1
                for (x in cols.first * cell until (cols.last + 1) * cell) {
                    for (y in 0 until image.height) {
                        if (android.graphics.Color.green(image.getPixel(x, y)) >= 95) {
                            top = minOf(top, y)
                            bottom = maxOf(bottom, y)
                        }
                    }
                }
                check(bottom >= top) { "Missing text in $cols" }
                return (top + bottom) / 2f
            }
            val dy = center(right) - center(left)
            check(kotlin.math.abs(dy) <= density) { "$left / $right differ by $dy px" }
        }
        compare(node("title"), 3..10, 16..23) // TIDELINE / 值守概览
        compare(ui.onNode(hasContentDescription("照明半径 1064 m")), 0..7, 9..12)
    }

    @Test fun monitoringKeepsNestedHeadingsAndOneAccessibleReading() {
        open("monitor")
        val heading = SemanticsMatcher.keyIsDefined(SemanticsProperties.Heading)
        val order = listOf("title", "section:0", "section:1", "section:2").map {
            node(it).assert(heading).assertHasNoClickAction()
                .fetchSemanticsNode().config[SemanticsProperties.TraversalIndex]
        }
        check(order.zipWithNext().all { (first, second) -> first < second })
        node("section:1").assertContentDescriptionEquals("信号设置")
        val reading = node("component:1").assertHasNoClickAction()
        reading.assert(hasContentDescription("76%", substring = true))
        check(reading.fetchSemanticsNode().config[SemanticsProperties.TraversalIndex] <
            node("inc:power").fetchSemanticsNode().config[SemanticsProperties.TraversalIndex])
        node("inc:power").assertWidthIsAtLeast(48.dp).assertHeightIsAtLeast(48.dp)
        tap("inc:power")
        reading.assert(hasContentDescription("77%", substring = true))
        read("field:power", "77 %")
        node("section:1").assert(heading)
    }

    @Test fun editingPutsTheControlBeforeItsReadings() {
        open("adjust")
        val control = node("inc:power").fetchSemanticsNode().config[SemanticsProperties.TraversalIndex]
        val reading = ui.onNode(hasContentDescription("1064 m", substring = true))
        check(control < reading.fetchSemanticsNode().config[SemanticsProperties.TraversalIndex])
        tap("inc:power")
        ui.onNode(hasContentDescription("1078 m", substring = true)).assertExists()
    }

    @Test fun controlsHistoryAndDiscard() {
        open()
        tap("inc:indent")
        read("field:indent", "3 em")
        command("撤销")
        read("field:indent", "2 em")
        command("重做")
        read("field:indent", "3 em")
        tap("field:font")
        node("field:indent").assertDoesNotExist()
        tap("pick:1")
        read("field:font", "黑体")
        command("放弃修改")
        tap("pick:0")
        read("field:indent", "3 em")
        command("放弃修改")
        tap("pick:1")
        read("field:indent", "2 em")
        read("field:font", "宋体")
    }

    @Test fun numbersValidationAndSave() {
        open()
        tap("field:size")
        enter("999")
        tap("commit")
        node("edit").assert(SemanticsMatcher.keyIsDefined(SemanticsProperties.Error))
        node("error").assertExists()
        enter("30")
        tap("commit")
        tap("save")
        status("标题字号不能小于正文字号")
        tap("field:size")
        enter("21")
        node("edit").performImeAction()
        read("field:size", "21 px")
        tap("save")
        status("已保存到会话")
    }

    @Test fun recreatingActivityKeepsDraftAndCanStillSave() {
        open()
        tap("field:size")
        enter("21")
        ui.activityRule.scenario.recreate()
        node("edit").assertTextEquals("21")
        tap("commit")
        read("field:size", "21 px")
        tap("save")
        status("已保存到会话")
    }

    @Test fun unicodeAndPalette() {
        open()
        tap("find")
        enter("name", "search")
        tap("pick:0")
        tap("field:name")
        val text = "潮汐 🌊 e\u0301"
        enter(text)
        tap("commit")
        read("field:name", text)
        command("样式预览")
        node("description").assert(hasContentDescription(text, substring = true))
        tap("back")
        if (ui.onAllNodesWithTag("option:align:0").fetchSemanticsNodes().isNotEmpty()) {
            tap("option:align:0").assertIsSelected()
        } else {
            tap("field:align")
            tap("pick:0")
            read("field:align", "居左")
        }
        node("field:bold").performScrollTo().assertIsOn().performClick().assertIsOff()
    }

    @Test fun shortViewportKeepsSearchAndBackInReach() {
        mount {
            Box(Modifier.size(296.dp, 156.dp)) {
                CellWeftScreen("studio", persistent = false, onExit = {})
            }
        }
        tap("find")
        enter("name", "search")
        node("search").assertIsDisplayed().assertWidthIsAtLeast(48.dp)
        node("back").assertIsDisplayed().assertHeightIsAtLeast(48.dp)
            .assertWidthIsAtLeast(48.dp).performTouchInput { click() }
        node("search").assertDoesNotExist()
        node("find").assertIsDisplayed()
    }

    @Test fun taskAndTheme() {
        open()
        command("切换主题")
        status("深海")
        tap("field:check")
        tap("stop")
        status("任务已取消")
        tap("field:check")
        ui.waitUntil(8000) {
            ui.onAllNodesWithContentDescription("检查通过", substring = true).fetchSemanticsNodes().isNotEmpty()
        }
    }

    @Test fun profileHonorsReadOnlyAndDisabledFields() {
        open("profile")
        node("field:source").assertHasNoClickAction()
        node("field:sync").assertIsNotEnabled()
        tap("field:name")
        enter("墨水")
        tap("cancel")
        node("edit").assertDoesNotExist()
        node("field:name").assert(!hasStateDescription("墨水"))
    }

    @Test fun largeProfileCanScrollToAndUseLanguagePicker() {
        mount {
            CompositionLocalProvider(LocalDensity provides Density(LocalDensity.current.density, 2f)) {
                CellWeftScreen("profile", persistent = false, onExit = {})
            }
        }
        node("field:locale").performScrollTo().assertIsDisplayed()
            .assertWidthIsAtLeast(48.dp).assertHeightIsAtLeast(48.dp)
            .performTouchInput { click() }
        tap("pick:1")
        read("field:locale", "繁體中文")
        node("field:name").performScrollTo().assertIsDisplayed()
    }

    @Test fun touchAndLargeTextKeepDraftAndTargets() {
        val scale = mutableStateOf(1f)
        mount {
            CompositionLocalProvider(LocalDensity provides Density(LocalDensity.current.density, scale.value)) {
                CellWeftScreen("studio", persistent = false, onExit = {})
            }
        }
        node("inc:indent").performScrollTo().performTouchInput { click() }
        read("field:indent", "3 em")
        ui.runOnIdle { scale.value = 1.8f }
        for (id in listOf("find", "save", "field:size", "inc:indent", "dec:indent", "field:bold")) {
            node(id).performScrollTo().assertWidthIsAtLeast(48.dp).assertHeightIsAtLeast(48.dp)
        }
        node("field:bold").assertIsOn().performTouchInput { swipeUp() }.assertIsOn()
        tap("field:name")
        enter("尚未确认的草稿")
        ui.runOnIdle { scale.value = 1f }
        node("edit").assertTextEquals("尚未确认的草稿")
        tap("commit")
        read("field:name", "尚未确认的草稿")
    }

    @Test fun independentEditorsDetectStorageConflicts() {
        val app = InstrumentationRegistry.getInstrumentation().targetContext
        val dir = File(app.cacheDir, UUID.randomUUID().toString())
        val instance = mutableStateOf("first")
        try {
            mount {
                CellWeftScreen("studio", onExit = {}, instance = instance.value, storageDirectory = dir)
            }
            tap("inc:indent")
            ui.runOnIdle { instance.value = "second" }
            read("field:indent", "2 em")
            tap("dec:indent")
            tap("save")
            status("已保存")
            ui.runOnIdle { instance.value = "first" }
            read("field:indent", "3 em")
            tap("save")
            status("文件已被其他程序修改")
            ui.runOnIdle { instance.value = "reload" }
            read("field:indent", "1 em")
        } finally {
            dir.deleteRecursively()
        }
    }

    @Test fun responsiveWorkspaceKeepsDraftAndPreview() {
        // Exercise a tablet and a compact embedded window on the same AVD.
        val compact = mutableStateOf(false)
        mount {
            CompositionLocalProvider(LocalDensity provides Density(.5f)) {
                Box(Modifier.size(if (compact.value) 360.dp else 1600.dp, 1000.dp)) {
                    CellWeftScreen("studio", persistent = false, onExit = {})
                }
            }
        }
        node("nav:name").assertWidthIsAtLeast(48.dp).assertHeightIsAtLeast(48.dp)
        tap("nav:name")
        read("nav:name", "当前分组")
        tap("inc:size")
        node("preview:body").assert(hasContentDescription("19 px", substring = true))
        tap("preview:open")
        node("description").assert(hasContentDescription("19 px", substring = true))
        ui.runOnIdle { compact.value = true }
        tap("back")
        node("nav:name").assertDoesNotExist()
        node("preview:open").assertDoesNotExist()
        node("preview").assertHeightIsAtLeast(48.dp)
        read("field:size", "19 px")
        tap("field:name")
        enter("新方案")
        ui.runOnIdle { compact.value = false }
        tap("commit")
        read("field:name", "新方案")
        node("preview:body").assert(hasContentDescription("新方案", substring = true))
    }

    @Test fun pressedInkCancelsAndSelectionSurvivesReopen() {
        open()
        val minus = node("dec:indent").performScrollTo()
        val idle = minus.captureToImage().asAndroidBitmap()
        minus.performTouchInput { down(center) }
        ui.waitForIdle()
        val pressed = minus.captureToImage().asAndroidBitmap()
        minus.performTouchInput { cancel() }
        ui.waitForIdle()
        check(!idle.sameAs(pressed)) { "No press feedback" }
        check(idle.sameAs(minus.captureToImage().asAndroidBitmap())) { "Stuck press" }
        read("field:indent", "2 em")
        repeat(2) { tap("dec:indent") }
        node("dec:indent").assertIsNotEnabled()
        node("inc:indent").assertIsEnabled()
        read("field:indent", "0 em")
        tap("field:font")
        node("pick:0").assertIsSelected().assert(hasContentDescription("宋体"))
        node("pick:1").assertIsNotSelected()
        tap("pick:1")
        tap("field:font")
        node("pick:0").assertIsNotSelected()
        node("pick:1").assertIsSelected()
        tap("back")
        read("field:font", "黑体")
    }

    @Test fun wideTrackSupportsAccessibilityAndFingerDrag() {
        mount {
            CompositionLocalProvider(LocalDensity provides Density(1f)) {
                CellWeftScreen("studio", persistent = false, onExit = {})
            }
        }
        val track = node("range:size").performScrollTo()
        track.assertWidthIsAtLeast(48.dp).assertHeightIsAtLeast(48.dp)
        track.performSemanticsAction(SemanticsActions.SetProgress) { it(21f) }
        read("field:size", "21 px")
        track.performTouchInput { swipeRight() }
        node("field:size").assert(!hasStateDescription("21 px"))
        tap("undo")
        read("field:size", "21 px")
    }

    @Test fun galleryTreeAndVirtualRowsAreUsableByTouch() {
        open("gallery")
        node("widget:view:home").assertIsSelected()
        for (key in listOf("home","stations","log","lab")) {
            node("widget:view:$key").assertWidthIsAtLeast(48.dp).assertHeightIsAtLeast(48.dp)
        }
        node("field:sweep").assertIsOn().performTouchInput { click() }
        node("field:sweep").assertIsOff()
        tap("undo")
        node("field:sweep").assertIsOn()
        tap("widget:view:stations")
        tap("widget:coast:row-near")
        node("widget:coast:row-cape").assertDoesNotExist()
        tap("widget:coast:row-near")
        node("widget:coast:row-cape").assertExists()
        tap("widget:record:next")
        node("widget:record:row7").assertIsSelected()
        tap("widget:record:row7")
        enter("1000000")
        tap("commit")
        node("widget:record:row999999").assertIsSelected()
        node("widget:record:next").assertIsNotEnabled()
    }

    @Test fun galleryDrawsAndPausesActualPixelsWithoutRebuildingTargets() {
        org.junit.Assume.assumeTrue(android.animation.ValueAnimator.areAnimatorsEnabled())
        open("gallery")
        val beacon = node("field:sweep").performScrollTo().assertIsOn()
        val bounds = beacon.getUnclippedBoundsInRoot()
        org.junit.Assume.assumeTrue(bounds.bottom - bounds.top > 96.dp)
        fun pixels() = beacon.captureToImage().asAndroidBitmap()
        val before = pixels()
        ui.waitUntil(timeoutMillis = 6_000) { !before.sameAs(pixels()) }
        beacon.performClick().assertIsOff()
        // Let the native touch feedback settle before taking the reference.
        android.os.SystemClock.sleep(500)
        val paused = pixels()
        android.os.SystemClock.sleep(450)
        check(paused.sameAs(pixels())) { "Paused artwork is still moving" }
    }

    @Test fun galleryMultilineSurvivesFontChangesAndPanelNavigation() {
        val scale = mutableStateOf(1f)
        mount {
            CompositionLocalProvider(LocalDensity provides Density(LocalDensity.current.density, scale.value)) {
                CellWeftScreen("gallery", persistent = false, onExit = {})
            }
        }
        tap("widget:view:log")
        tap("field:notes")
        val text = "远航 🌊\n\n  晚风"
        enter(text)
        ui.runOnIdle { scale.value = 1.6f }
        node("edit").assertTextEquals(text)
        tap("commit")
        ui.runOnIdle { scale.value = 1f }
        tap("widget:view:lab")
        tap("widget:page:next")
        node("widget:page:page").assert(hasContentDescription("第 2 页", substring = true))
        tap("field:show")
        node("field:show").assertIsOn()
        tap("undo")
        node("widget:view:log").assertIsSelected()
        command("重做")
        tap("field:notes")
        node("edit").assertTextEquals(text)
    }
}
