import UIKit
import XCTest

@MainActor
final class CellWeftUITests: XCTestCase {
    private func open(_ page: String = "studio", large: Bool = false) -> XCUIApplication {
        let app = XCUIApplication()
        app.launchArguments = ["--memory", "--page", page]
        if large {
            app.launchArguments += ["-UIPreferredContentSizeCategoryName", "UICTContentSizeCategoryAccessibilityXL"]
        }
        app.launch()
        XCUIDevice.shared.orientation = .portrait
        let first = page == "layers" ? "field:review" : page == "flow" ? "field:open" : "save"
        XCTAssertTrue(app.buttons[first].waitForExistence(timeout: 12))
        waitForPortrait(app, target: first)
        return app
    }

    private func waitForPortrait(_ app: XCUIApplication, target: String = "save") {
        let placed = expectation(for: NSPredicate { _, _ in
            let window = app.windows.firstMatch.frame
            return window.height > window.width && app.buttons[target].exists
        }, evaluatedWith: app)
        wait(for: [placed], timeout: 6)
    }

    private func target(_ button: XCUIElement) {
        XCTAssertTrue(button.waitForExistence(timeout: 4))
        XCTAssertGreaterThanOrEqual(button.frame.width, 47.9)
        XCTAssertGreaterThanOrEqual(button.frame.height, 47.9)
    }

    func testOverlayHasOnlyForegroundControlsAndReturnsToForm() {
        let app = open("layers")
        app.buttons["field:dock"].tap()
        XCTAssertFalse(app.buttons["field:review"].exists)
        target(app.buttons["pick:1"])
        app.buttons["pick:1"].tap()
        app.buttons["field:review"].tap()
        target(app.buttons["pick:0"])
        XCTAssertFalse(app.buttons["field:ping"].exists)
        app.buttons["back"].tap()
        app.buttons["field:review"].tap()
        app.buttons["pick:0"].tap()
        target(app.buttons["field:ping"])
        XCTAssertFalse(app.buttons["pick:0"].exists)
        app.buttons["field:ping"].tap()
        XCTAssertTrue(app.buttons["field:review"].isHittable)
    }

    private func pick(_ app: XCUIApplication, _ name: String) {
        app.buttons["find"].tap()
        let query = app.textFields["search"]
        XCTAssertTrue(query.waitForExistence(timeout: 5))
        query.tap()
        query.typeText(name)
        app.buttons["pick:0"].tap()
    }

    private func status(_ app: XCUIApplication, _ text: String) {
        let match = app.staticTexts.matching(NSPredicate(format: "identifier == 'status' AND label CONTAINS %@", text))
        XCTAssertTrue(match.firstMatch.waitForExistence(timeout: 8))
    }

    // Keep the framework-provided audit strict. Emit the element and the
    // screen rectangle too, since SwiftUI may omit an element's identifier.
    private func audit(_ app: XCUIApplication) throws {
        try app.performAccessibilityAudit { issue in
            print("Audit \(issue.element?.label ?? "canvas") \(String(describing: issue.element?.frame)) \(issue.detailedDescription)")
            return false
        }
    }

    func testPageAndDisclosureKeepTheDraftBehindACompactLayout() {
        let app = open("flow", large: true)
        let open = app.buttons["field:open"]
        let more = app.buttons["field:advanced"]
        let hours = app.buttons["field:hours"]
        XCTAssertFalse(more.exists)
        open.tap()
        target(more)
        XCTAssertFalse(hours.exists)
        XCTAssertEqual(more.value as? String, "已收起")
        more.tap()
        XCTAssertEqual(more.value as? String, "已展开")
        let increment = app.buttons["inc:hours"]
        target(increment)
        if !increment.isHittable { app.swipeUp() }
        increment.tap()
        XCTAssertEqual(hours.value as? String, "7 h")
        let back = app.buttons["back"]
        if !back.isHittable { app.swipeDown() }
        target(back)
        back.tap()
        XCTAssertFalse(hours.exists)
        XCTAssertTrue(more.exists)
        back.tap()
        target(open)
        open.tap()
        more.tap()
        XCTAssertEqual(hours.value as? String, "7 h")
    }

    func testInspectAndCancelTaskAfterReturningHome() {
        let app = open("flow")
        app.buttons["field:open"].tap()
        app.buttons["field:export"].tap()
        app.buttons["back"].tap()
        XCTAssertTrue(app.buttons["field:open"].exists)
        let tasks = app.buttons["tasks"]
        target(tasks)
        tasks.tap()
        app.buttons["pick:0"].tap()
        XCTAssertTrue(app.buttons["pick:1"].label.contains("取消运行"))
        app.buttons["back"].tap()
        app.buttons["back"].tap()
        app.buttons["stop"].tap()
        let recent = app.buttons["field:recent"]
        target(recent)
        recent.tap()
        XCTAssertTrue(app.staticTexts["title"].label.contains("最近任务记录"))
        app.buttons["back"].tap()
        XCTAssertTrue(app.buttons["field:open"].exists)
    }

    func testMixedScriptInkTracksTheCapitalsAndDigits() throws {
        let app = open("monitor")
        // Sample the two named rows using their cell ranges. The target's
        // screen origin varies with safe areas, device scale and scroll.
        func compare(_ row: XCUIElement, _ left: Range<Int>, _ right: Range<Int>) throws {
            XCTAssertTrue(row.waitForExistence(timeout: 5))
            let image = try XCTUnwrap(row.screenshot().image.cgImage)
            let w = image.width, h = image.height
            let scale = (CGFloat(w) / row.frame.width).rounded()
            let cell = Int(ceil(16 * 0.56 * scale))
            let alpha = CGImageAlphaInfo.premultipliedLast.rawValue
            let bitmap = try XCTUnwrap(CGContext(data: nil, width: w, height: h, bitsPerComponent: 8,
                bytesPerRow: 4 * w, space: CGColorSpaceCreateDeviceRGB(),
                bitmapInfo: CGBitmapInfo.byteOrder32Big.rawValue | alpha))
            bitmap.draw(image, in: CGRect(x: 0, y: 0, width: w, height: h))
            func center(_ columns: Range<Int>) throws -> CGFloat {
                let pixels = try XCTUnwrap(bitmap.data).assumingMemoryBound(to: UInt8.self)
                var top = h, bottom = -1
                for x in 0..<w where columns.contains(x / cell) {
                    for y in 0..<h where pixels[4 * (y * w + x) + 1] >= 95 {
                        top = min(top, y)
                        bottom = max(bottom, y)
                    }
                }
                XCTAssertGreaterThanOrEqual(bottom, top, "Missing ink in \(columns)")
                return CGFloat(top + bottom) / 2
            }
            let delta = try withExtendedLifetime(bitmap) { try center(right) - center(left) }
            XCTAssertLessThanOrEqual(abs(delta), scale, "\(left) / \(right) differ by \(delta) px")
        }
        try compare(app.descendants(matching: .any)["title"], 3..<11, 16..<24)
        let radius = app.staticTexts.matching(NSPredicate(format: "label == %@", "照明半径 1064 m"))
        try compare(radius.firstMatch, 0..<8, 9..<13)
    }

    func testReadingHierarchyAndDirectAdjustment() throws {
        let app = open("monitor")
        let detail = app.descendants(matching: .any)["section:1"]
        XCTAssertTrue(detail.waitForExistence(timeout: 6))
        XCTAssertEqual(detail.label, "信号设置")
        let reading = app.staticTexts["component:1"]
        XCTAssertTrue(reading.label.contains("76%"))
        let plus = app.buttons["inc:power"]
        target(plus)
        if !plus.isHittable { app.swipeUp() }
        plus.tap()
        XCTAssertTrue(reading.label.contains("77%"))
        XCTAssertEqual(plus.label, "增加光束强度")
        try audit(app)
    }

    func testEditingWithLargeText() {
        let app = open("adjust", large: true)
        let plus = app.buttons["inc:power"]
        target(plus)
        if !plus.isHittable { app.swipeUp() }
        plus.tap()
        let result = app.staticTexts.matching(NSPredicate(format: "label CONTAINS '1078 m'"))
        XCTAssertTrue(result.firstMatch.waitForExistence(timeout: 6))
        XCTAssertEqual(app.buttons["field:power"].value as? String, "77 %")
    }

    func testAccessibilityAcrossScopes() throws {
        let app = open()
        try audit(app)
        app.buttons["field:font"].tap()
        target(app.buttons["pick:1"])
        XCTAssertFalse(app.buttons["save"].exists)
        try audit(app)
        app.buttons["pick:1"].tap()
        app.buttons["field:size"].tap()
        target(app.buttons["commit"])
        XCTAssertTrue(app.textFields["edit"].waitForExistence(timeout: 5))
        try audit(app)
    }

    func testStepperAndHistoryAcrossRotation() {
        let app = open()
        let value = app.buttons["field:indent"]
        XCTAssertEqual(value.value as? String, "2 em")
        target(app.buttons["inc:indent"])
        app.buttons["inc:indent"].tap()
        XCTAssertEqual(value.value as? String, "3 em")
        app.buttons["undo"].tap()
        XCTAssertEqual(value.value as? String, "2 em")
        pick(app, "redo")
        XCTAssertEqual(value.value as? String, "3 em")
        defer { XCUIDevice.shared.orientation = .portrait }
        XCUIDevice.shared.orientation = .landscapeLeft
        let title = app.buttons["field:title_size"]
        let placed = expectation(for: NSPredicate { _, _ in
            app.windows.firstMatch.frame.width > app.windows.firstMatch.frame.height &&
                title.frame.midX - value.frame.midX > 250
        }, evaluatedWith: app)
        wait(for: [placed], timeout: 8)
        XCTAssertEqual(value.value as? String, "3 em")
        XCUIDevice.shared.orientation = .portrait
        waitForPortrait(app)
        app.buttons["save"].tap()
        status(app, "已保存到会话")
    }

    func testChoicePreviewAndDiscard() {
        let app = open()
        app.buttons["field:font"].tap()
        XCTAssertFalse(app.buttons["field:size"].exists)
        target(app.buttons["pick:1"])
        app.buttons["pick:1"].tap()
        XCTAssertEqual(app.buttons["field:font"].value as? String, "黑体")
        app.buttons["preview"].tap()
        XCTAssertTrue(app.staticTexts["description"].label.contains("黑体"))
        app.buttons["back"].tap()
        target(app.buttons["discard"])
        app.buttons["discard"].tap()
        app.buttons["pick:0"].tap()
        XCTAssertEqual(app.buttons["field:font"].value as? String, "黑体")
        app.buttons["discard"].tap()
        app.buttons["pick:1"].tap()
        XCTAssertEqual(app.buttons["field:font"].value as? String, "宋体")
    }

    func testNumberAndValidation() {
        let app = open()
        let value = app.buttons["field:size"]
        value.tap()
        let editor = app.textFields["edit"]
        XCTAssertTrue(editor.waitForExistence(timeout: 4))
        editor.typeText("999")
        app.buttons["commit"].tap()
        XCTAssertTrue(app.staticTexts["error"].waitForExistence(timeout: 4))
        app.buttons["cancel"].tap()
        XCTAssertEqual(value.value as? String, "18 px")
        value.tap()
        editor.typeText("30")
        app.buttons["commit"].tap()
        XCTAssertEqual(value.value as? String, "30 px")
        app.buttons["save"].tap()
        status(app, "标题字号不能小于正文字号")
        app.buttons["undo"].tap()
        XCTAssertEqual(value.value as? String, "18 px")
    }

    func testLocalDocumentSurvivesRelaunch() throws {
        #if targetEnvironment(simulator)
        let app = XCUIApplication()
        app.launchArguments = ["--page", "studio"]
        app.launchEnvironment["CELLWEFT_TEST_WORKSPACE"] = UUID().uuidString
        app.launch()
        XCUIDevice.shared.orientation = .portrait
        XCTAssertTrue(app.buttons["inc:indent"].waitForExistence(timeout: 10))
        app.buttons["inc:indent"].tap()
        app.buttons["save"].tap()
        status(app, "已保存")
        app.terminate()
        app.launch()
        XCTAssertTrue(app.buttons["field:indent"].waitForExistence(timeout: 10))
        XCTAssertEqual(app.buttons["field:indent"].value as? String, "3 em")
        #else
        throw XCTSkip("This check uses a fresh simulator-only storage directory.")
        #endif
    }

    func testFramedProfileAndEditor() {
        let app = open("profile")
        app.buttons["field:name"].tap()
        let editor = app.textFields["edit"]
        XCTAssertTrue(editor.waitForExistence(timeout: 5))
        editor.typeText("Mica")
        app.buttons["commit"].tap()
        XCTAssertEqual(app.buttons["field:name"].value as? String, "Mica")
        XCTAssertTrue(app.staticTexts["field:source"].value.debugDescription.contains("只读"))
        XCTAssertFalse(app.staticTexts["field:sync"].isEnabled)
    }

    func testSearchSegmentsAndTask() {
        let app = open()
        pick(app, "align")
        let left = app.buttons["option:align:0"]
        XCTAssertTrue(left.waitForExistence(timeout: 5))
        left.tap()
        XCTAssertTrue(left.isSelected)
        app.buttons["undo"].tap()
        XCTAssertTrue(app.buttons["option:align:1"].isSelected)
        let check = app.buttons["field:check"]
        if !check.isHittable { app.swipeUp() }
        XCTAssertTrue(check.isHittable)
        check.tap()
        status(app, "检查通过")
    }

    func testLargeTextAndSwitch() {
        let app = open(large: true)
        for id in ["find", "save", "field:size", "inc:size", "dec:size"] {
            target(app.buttons[id])
        }
        XCTAssertGreaterThan(app.buttons["inc:size"].frame.minY, app.buttons["save"].frame.minY)
        pick(app, "bold")
        let toggle = app.switches["field:bold"]
        XCTAssertTrue(toggle.waitForExistence(timeout: 4))
        XCTAssertTrue(toggle.isHittable)
        let prior = toggle.value as? String
        toggle.tap()
        XCTAssertNotEqual(toggle.value as? String, prior)
    }

    func testLivePreviewAndCompactFallback() throws {
        let app = open()
        if app.windows.firstMatch.frame.width < 720 {
            XCTAssertFalse(app.buttons["preview:open"].exists)
            target(app.buttons["preview"])
            app.buttons["preview"].tap()
            XCTAssertTrue(app.staticTexts["description"].label.contains("第一章"))
            app.buttons["back"].tap()
            XCTAssertEqual(app.buttons["field:size"].value as? String, "18 px")
            return
        }
        defer { XCUIDevice.shared.orientation = .portrait }
        XCUIDevice.shared.orientation = .landscapeLeft
        let placed = expectation(for: NSPredicate { _, _ in
            let window = app.windows.firstMatch.frame
            return window.width > window.height
        }, evaluatedWith: app)
        wait(for: [placed], timeout: 6)
        let width = app.windows.firstMatch.frame.width
        guard width >= 1120 else { throw XCTSkip("This window cannot hold both panes.") }
        let preview = app.staticTexts["preview:body"]
        XCTAssertTrue(preview.waitForExistence(timeout: 5))
        XCTAssertGreaterThan(preview.frame.minX, app.buttons["field:title_size"].frame.maxX)
        let window = app.windows.firstMatch.frame
        let expand = app.buttons["preview:open"]
        target(expand)
        XCTAssertTrue(expand.isHittable)
        XCTAssertLessThanOrEqual(expand.frame.maxX, window.maxX + 0.5)
        XCTAssertLessThanOrEqual(preview.frame.maxX, window.maxX + 0.5)
        let shot = XCTAttachment(screenshot: XCUIScreen.main.screenshot())
        shot.name = "Workspace landscape"
        shot.lifetime = .keepAlways
        add(shot)
        if width >= 1360 {
            let nav = app.buttons["nav:name"]
            target(nav)
            nav.tap()
            XCTAssertEqual(nav.value as? String, "当前分组")
        }
        app.buttons["inc:size"].tap()
        XCTAssertTrue(preview.label.contains("19 px"))
        target(app.buttons["preview:open"])
        try audit(app)
        app.buttons["preview:open"].tap()
        XCTAssertTrue(app.staticTexts["description"].label.contains("19 px"))
        app.buttons["back"].tap()
        XCTAssertEqual(app.buttons["field:size"].value as? String, "19 px")
    }

    func testChoiceMarkersAndDisabledStepHaveMatchingSemantics() {
        let app = open()
        let decrease = app.buttons["dec:indent"]
        target(decrease)
        decrease.tap()
        decrease.tap()
        XCTAssertFalse(decrease.isEnabled)
        XCTAssertEqual(app.buttons["field:indent"].value as? String, "0 em")
        XCTAssertTrue(app.buttons["inc:indent"].isEnabled)
        app.buttons["field:font"].tap()
        let first = app.buttons["pick:0"]
        let second = app.buttons["pick:1"]
        target(first)
        target(second)
        XCTAssertEqual(first.label, "宋体")
        XCTAssertTrue(first.isSelected)
        XCTAssertFalse(second.isSelected)
        second.tap()
        app.buttons["field:font"].tap()
        XCTAssertFalse(first.isSelected)
        XCTAssertTrue(second.isSelected)
        app.buttons["back"].tap()
        XCTAssertEqual(app.buttons["field:font"].value as? String, "黑体")
    }

    func testTabletTrackOrCompactStepper() {
        let app = open()
        let number = app.buttons["field:size"]
        target(number)
        if app.windows.firstMatch.frame.width < 720 {
            app.buttons["inc:size"].tap()
            XCTAssertEqual(number.value as? String, "19 px")
            return
        }
        defer { XCUIDevice.shared.orientation = .portrait }
        XCUIDevice.shared.orientation = .landscapeLeft
        let track = app.descendants(matching: .any)["range:size"].firstMatch
        target(track)
        XCTAssertTrue(track.isHittable)
        track.coordinate(withNormalizedOffset: CGVector(dx: 0.85, dy: 0.5)).tap()
        XCTAssertNotEqual(number.value as? String, "18 px")
        app.buttons["undo"].tap()
        XCTAssertEqual(number.value as? String, "18 px")

        let high = track.coordinate(withNormalizedOffset: CGVector(dx: 0.90, dy: 0.50))
        let low = track.coordinate(withNormalizedOffset: CGVector(dx: 0.10, dy: 0.50))
        low.press(forDuration: 0.18, thenDragTo: high)
        XCTAssertNotEqual(number.value as? String, "18 px")
        app.buttons["undo"].tap()
        XCTAssertEqual(number.value as? String, "18 px")
        // A drag that leaves the hit area must not commit an adjustment.
        high.press(forDuration: 0.18, thenDragTo: high.withOffset(CGVector(dx: 0, dy: 76)))
        XCTAssertEqual(number.value as? String, "18 px")
    }

    func testGalleryPaintsAndStopsTheActualLightBeam() throws {
        let app = open("gallery")
        let beacon = app.switches["field:sweep"]
        target(beacon)
        try XCTSkipIf(UIAccessibility.isReduceMotionEnabled || beacon.frame.height < 96,
                      "Reduced motion and compact text-only layouts do not draw a moving beam.")
        // Inspect only the custom control. A running timer or changing system
        // clock cannot make a missing, misplaced or occluded canvas pass.
        func pixels() throws -> Data {
            let image = try XCTUnwrap(beacon.screenshot().image.cgImage)
            return try XCTUnwrap(image.dataProvider?.data) as Data
        }
        let first = try pixels()
        var moving = false
        for _ in 0..<6 {
            Thread.sleep(forTimeInterval: 0.31)
            if try pixels() != first { moving = true; break }
        }
        XCTAssertTrue(moving, "The light beam never reached the screen")
        beacon.tap()
        Thread.sleep(forTimeInterval: 0.4)
        let paused = try pixels()
        Thread.sleep(forTimeInterval: 0.42)
        XCTAssertTrue(try pixels() == paused, "Paused artwork is still moving")
    }

    func testGalleryMotionAndCollections() throws {
        let app = open("gallery")
        for key in ["home", "stations", "log", "lab"] {
            target(app.buttons["widget:view:\(key)"])
        }
        let beacon = app.switches["field:sweep"]
        target(beacon)
        let prior = beacon.value as? String
        let shot = XCTAttachment(screenshot: XCUIScreen.main.screenshot())
        shot.name = "Tideline"
        shot.lifetime = .keepAlways
        add(shot)
        beacon.tap()
        XCTAssertNotEqual(beacon.value as? String, prior)
        try audit(app)
        app.buttons["widget:view:stations"].tap()
        let group = app.buttons["widget:coast:row-near"]
        target(group)
        group.tap()
        XCTAssertFalse(app.buttons["widget:coast:row-cape"].exists)
        group.tap()
        target(app.buttons["widget:coast:row-cape"])
        let next = app.buttons["widget:record:next"]
        target(next)
        next.tap()
        let selected = app.buttons["widget:record:row7"]
        target(selected)
        XCTAssertTrue(selected.isSelected)
    }

    func testGalleryMultilineAndUndo() {
        let app = open("gallery")
        app.buttons["widget:view:log"].tap()
        app.buttons["field:notes"].tap()
        let editor = app.textViews["edit"]
        XCTAssertTrue(editor.waitForExistence(timeout: 5))
        editor.typeText("Sea\n  Wind")
        let draft = editor.value as? String
        XCTAssertTrue(draft?.contains("Sea\n  Wind") == true)
        defer { XCUIDevice.shared.orientation = .portrait }
        XCUIDevice.shared.orientation = .landscapeLeft
        XCTAssertEqual(editor.value as? String, draft)
        XCUIDevice.shared.orientation = .portrait
        waitForPortraitEditor(app)
        app.buttons["commit"].tap()
        app.buttons["widget:view:lab"].tap()
        target(app.buttons["widget:page:next"])
        app.buttons["widget:page:next"].tap()
        XCTAssertTrue(app.buttons["widget:page:page"].label.contains("第 2 页"))
        pick(app, "undo")
        XCTAssertTrue(app.buttons["widget:view:log"].isSelected)
        pick(app, "redo")
        app.buttons["field:notes"].tap()
        XCTAssertTrue(editor.waitForExistence(timeout: 5))
        XCTAssertEqual(editor.value as? String, draft)
    }

    private func waitForPortraitEditor(_ app: XCUIApplication) {
        let placed = expectation(for: NSPredicate { _, _ in
            let window = app.windows.firstMatch.frame
            return window.height > window.width && app.buttons["commit"].exists
        }, evaluatedWith: app)
        wait(for: [placed], timeout: 6)
    }
}
