package dev.cellweft.appshelfcheck

import androidx.compose.ui.test.*
import androidx.compose.ui.test.junit4.createAndroidComposeRule
import androidx.compose.ui.unit.dp
import androidx.test.ext.junit.runners.AndroidJUnit4
import org.junit.Rule
import org.junit.Test
import org.junit.runner.RunWith

@RunWith(AndroidJUnit4::class)
class ShelfCheckTest {
    @get:Rule val ui = createAndroidComposeRule<MainActivity>()

    private fun node(id: String) = ui.onNodeWithTag(id)

    private fun tap(id: String) {
        val button = node(id)
        if (!button.isDisplayed()) button.performScrollTo()
        button.assertWidthIsAtLeast(48.dp).assertHeightIsAtLeast(48.dp).performClick()
    }

    private fun search(term: String) = type("query", term)

    private fun type(id: String, term: String) {
        tap("field:$id")
        val edit = hasTestTag("edit") and hasSetTextAction() and isFocused()
        ui.waitUntil(5000) { ui.onAllNodes(edit, useUnmergedTree = true).fetchSemanticsNodes().size == 1 }
        ui.onNode(edit, useUnmergedTree = true).performTextReplacement(term)
        tap("commit")
    }

    @Test fun searchAdjustAndCancelFromHome() {
        node("field:start-71003").assertDoesNotExist()
        search("71003")
        node("stop").assertDoesNotExist()
        node("field:from-71003").assertDoesNotExist()
        tap("field:more-71003")
        tap("inc:from-71003")
        node("field:start-71003").assert(hasContentDescription("第 2–64 章", substring = true))
        tap("field:start-71003")
        tap("field:again-71003")
        node("field:query").assert(hasStateDescription("71003"))
        tap("stop")
        tap("field:history-home")
        ui.onNode(hasContentDescription("已取消", substring = true)).assertExists()
    }

    @Test fun invalidRangeReopensItsGroupAndCanBeCorrected() {
        search("71003")
        tap("field:more-71003")
        fun target(id: String) = node(id).fetchSemanticsNode().boundsInRoot
        fun chapterGap() = target("inc:to-71003").top - target("inc:from-71003").top
        val initialGap = chapterGap()
        require(initialGap > 0f)
        val button = target("field:start-71003")
        val disclosure = target("field:more-71003")
        org.junit.Assert.assertEquals(button.left, disclosure.left, 1f)
        org.junit.Assert.assertEquals(button.right, disclosure.right, 1f)
        tap("inc:from-71003")
        type("to-71003", "1")
        tap("field:more-71003")
        node("field:from-71003").assertDoesNotExist()
        tap("field:start-71003")
        node("field:from-71003").assertIsDisplayed()
        org.junit.Assert.assertEquals(initialGap, chapterGap(), 1f)
        node("stop").assertDoesNotExist()
        tap("inc:to-71003")
        node("field:start-71003").assert(hasContentDescription("第 2 章", substring = true))
        tap("back")
        tap("back")
        node("field:query").assert(hasStateDescription("71003"))
    }

    @Test fun noFirstMatchIsSubmittedAndReturnKeepsQuery() {
        search("海")
        node("field:pick-71001").assertExists()
        node("field:start-71003").assertDoesNotExist()
        tap("field:pick-71003")
        tap("field:more-71003")
        tap("inc:from-71003")
        ui.activityRule.scenario.recreate()
        node("field:from-71003").assert(hasStateDescription("2"))
        tap("back")
        node("field:from-71003").assertDoesNotExist()
        tap("back")
        node("field:pick-71003").assertExists()
        tap("back")
        node("field:query").assert(hasStateDescription("海"))
        node("progress").assertDoesNotExist()
    }
}
