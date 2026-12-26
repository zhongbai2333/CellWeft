import XCTest

final class CellWeftUITests: XCTestCase {
    @MainActor
    private func open(_ page: String = "studio") -> XCUIApplication {
        continueAfterFailure = false
        let app = XCUIApplication()
        app.launchArguments = ["--memory", "--page", page]
        app.launch()
        XCUIDevice.shared.orientation = .portrait
        XCTAssertTrue(app.buttons["cw-save"].waitForExistence(timeout: 12))
        waitForPortrait(app)
        return app
    }

    @MainActor
    private func waitForPortrait(_ app: XCUIApplication) {
        let save = app.buttons["cw-save"]
        let portrait = expectation(for: NSPredicate { _, _ in
            let window = app.windows.firstMatch.frame
            return window.height > window.width && window.contains(save.frame) && save.isHittable
        }, evaluatedWith: app)
        wait(for: [portrait], timeout: 6)
    }

    @MainActor
    func testStepperAndHistoryAcrossRotation() {
        let app = open()
        let value = app.buttons["cw-indent"]
        XCTAssertEqual(value.value as? String, "2 em")
        app.buttons["cw-indent-increase"].tap()
        XCTAssertEqual(value.value as? String, "3 em")
        app.buttons["cw-undo"].tap()
        XCTAssertEqual(value.value as? String, "2 em")
        app.buttons["cw-redo"].tap()
        defer { XCUIDevice.shared.orientation = .portrait }
        XCUIDevice.shared.orientation = .landscapeLeft
        // Rotation notifications arrive before SwiftUI finishes placing the new row.
        let title = app.buttons["cw-title_size"]
        let placed = expectation(for: NSPredicate { _, _ in
            app.windows.firstMatch.frame.width > app.windows.firstMatch.frame.height &&
                title.frame.midX - value.frame.midX > 250
        }, evaluatedWith: app)
        wait(for: [placed], timeout: 6)
        XCTAssertEqual(value.value as? String, "3 em")
        XCTAssertGreaterThan(title.frame.midX, value.frame.midX)
        XCUIDevice.shared.orientation = .portrait
        waitForPortrait(app)
        app.buttons["cw-save"].tap()
        XCTAssertTrue(app.staticTexts["已保存到会话，退出后不保留"].waitForExistence(timeout: 3))
    }

    @MainActor
    func testChoicePreviewAndDiscard() {
        let app = open()
        app.buttons["cw-font"].tap()
        app.buttons["cw-pick-1"].tap()
        XCTAssertEqual(app.buttons["cw-font"].value as? String, "黑体")
        app.buttons["cw-panel"].tap()
        XCTAssertTrue(app.staticTexts["cw-body"].label.contains("黑体"))
        app.buttons["cw-back"].tap()
        let discard = app.buttons["cw-discard"]
        XCTAssertGreaterThanOrEqual(discard.frame.height, 44)
        XCTAssertGreaterThanOrEqual(discard.frame.width, 44)
        app.buttons["cw-discard"].tap()
        app.buttons["cw-pick-0"].tap()
        XCTAssertEqual(app.buttons["cw-font"].value as? String, "黑体")
        app.buttons["cw-discard"].tap()
        app.buttons["cw-pick-1"].tap()
        XCTAssertEqual(app.buttons["cw-font"].value as? String, "宋体")
    }

    @MainActor
    func testSliderAndValidation() {
        let app = open()
        let slider = app.sliders["cw-size-slider"]
        slider.adjust(toNormalizedSliderPosition: 0.98)
        app.buttons["cw-save"].tap()
        XCTAssertTrue(app.staticTexts["标题字号不能小于正文字号"].waitForExistence(timeout: 5))
        app.buttons["cw-undo"].tap()
        XCTAssertEqual(app.buttons["cw-size"].value as? String, "18 px")
        app.buttons["cw-size"].tap()
        let editor = app.textFields["cw-editor"]
        XCTAssertTrue(editor.waitForExistence(timeout: 4))
        editor.typeText("999")
        app.buttons["cw-apply"].tap()
        XCTAssertTrue(app.staticTexts["cw-editor-error"].waitForExistence(timeout: 4))
        app.buttons["cw-back"].tap()
        XCTAssertEqual(app.buttons["cw-size"].value as? String, "18 px")
    }

    @MainActor
    func testLocalDocumentSurvivesRelaunch() throws {
        #if targetEnvironment(simulator)
        let app = XCUIApplication()
        app.launchEnvironment["CELLWEFT_TEST_WORKSPACE"] = UUID().uuidString
        app.launch()
        XCUIDevice.shared.orientation = .portrait
        XCTAssertTrue(app.buttons["cw-indent-increase"].waitForExistence(timeout: 10))
        app.buttons["cw-indent-increase"].tap()
        app.buttons["cw-save"].tap()
        XCTAssertTrue(app.staticTexts["已保存"].waitForExistence(timeout: 3))
        app.terminate()
        app.launch()
        XCTAssertTrue(app.buttons["cw-indent"].waitForExistence(timeout: 10))
        XCTAssertEqual(app.buttons["cw-indent"].value as? String, "3 em")
        #else
        throw XCTSkip("This check uses a fresh simulator-only storage directory.")
        #endif
    }

    @MainActor
    func testLegacyProfileAndEditor() {
        let app = open("profile")
        app.buttons["cw-name"].tap()
        let editor = app.textFields["cw-editor"]
        XCTAssertTrue(editor.waitForExistence(timeout: 5))
        editor.typeText("Mica")
        app.buttons["cw-apply"].tap()
        XCTAssertEqual(app.buttons["cw-name"].value as? String, "Mica")
        XCTAssertFalse(app.buttons["cw-source"].isEnabled)
        XCTAssertFalse(app.buttons["cw-sync"].isEnabled)
    }

    @MainActor
    func testSearchSegmentsAndTask() {
        let app = open()
        app.buttons["cw-palette"].tap()
        let query = app.textFields["cw-search"]
        XCTAssertTrue(query.waitForExistence(timeout: 4))
        query.tap()
        query.typeText("align")
        app.buttons["cw-pick-0"].tap()
        let left = app.buttons["cw-align-left"]
        XCTAssertTrue(left.waitForExistence(timeout: 5))
        left.tap()
        XCTAssertTrue(left.isSelected)
        app.buttons["cw-undo"].tap()
        XCTAssertTrue(app.buttons["cw-align-center"].isSelected)
        let check = app.buttons["cw-check"]
        let footer = app.buttons["cw-discard"]
        if !check.isHittable || check.frame.maxY > footer.frame.minY { app.swipeUp() }
        XCTAssertLessThanOrEqual(check.frame.maxY, footer.frame.minY)
        XCTAssertTrue(check.isHittable)
        check.tap()
        let done = app.staticTexts.containing(NSPredicate(format: "label CONTAINS %@", "检查通过"))
        XCTAssertTrue(done.firstMatch.waitForExistence(timeout: 8))
    }
}
