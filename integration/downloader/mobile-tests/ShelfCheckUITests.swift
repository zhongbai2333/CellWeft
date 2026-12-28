import XCTest

final class CellWeftUITests: XCTestCase {
    @MainActor
    func testInvalidRangeReopensOptionsAndReturnsToTheQuery() {
        let app = XCUIApplication()
        app.launch()
        let query = app.buttons["field:query"]
        XCTAssertTrue(query.waitForExistence(timeout: 12))
        query.tap()
        let edit = app.textFields["edit"]
        XCTAssertTrue(edit.waitForExistence(timeout: 5))
        edit.tap()
        edit.typeText("71003")
        app.buttons["commit"].tap()
        let more = app.buttons["field:more-71003"]
        XCTAssertTrue(more.waitForExistence(timeout: 5))
        more.tap()
        let firstPlus = app.buttons["inc:from-71003"]
        let lastPlus = app.buttons["inc:to-71003"]
        XCTAssertTrue(lastPlus.waitForExistence(timeout: 5))
        let distance = lastPlus.frame.minY - firstPlus.frame.minY
        XCTAssertGreaterThan(distance, 0)
        let button = app.buttons["field:start-71003"].frame
        XCTAssertEqual(more.frame.minX, button.minX, accuracy: 1)
        XCTAssertEqual(more.frame.maxX, button.maxX, accuracy: 1)
        firstPlus.tap()
        app.buttons["field:to-71003"].tap()
        XCTAssertTrue(edit.waitForExistence(timeout: 5))
        edit.typeText("1")
        app.buttons["commit"].tap()
        more.tap()
        let first = app.buttons["field:from-71003"]
        XCTAssertFalse(first.exists)
        let start = app.buttons["field:start-71003"]
        start.tap()
        XCTAssertTrue(first.waitForExistence(timeout: 5))
        XCTAssertTrue(first.isHittable)
        XCTAssertEqual(lastPlus.frame.minY - firstPlus.frame.minY, distance, accuracy: 1)
        XCTAssertFalse(app.buttons["stop"].exists)
        app.buttons["inc:to-71003"].tap()
        XCTAssertTrue(start.label.contains("第 2 章"))
        app.buttons["back"].tap()
        app.buttons["back"].tap()
        XCTAssertEqual(query.value as? String, "71003")
    }

    @MainActor
    func testPage() {
        let app = XCUIApplication()
        app.launch()
        let query = app.buttons["field:query"]
        XCTAssertTrue(query.waitForExistence(timeout: 12))
        XCTAssertFalse(app.buttons["field:start-71003"].exists)
        query.tap()
        let edit = app.textFields["edit"]
        XCTAssertTrue(edit.waitForExistence(timeout: 5))
        edit.tap()
        edit.typeText("71003")
        app.buttons["commit"].tap()
        let start = app.buttons["field:start-71003"]
        XCTAssertTrue(start.waitForExistence(timeout: 5))
        XCTAssertFalse(app.buttons["stop"].exists)
        XCTAssertFalse(app.buttons["field:from-71003"].exists)
        app.buttons["field:more-71003"].tap()
        app.buttons["inc:from-71003"].tap()
        XCTAssertTrue(start.label.contains("第 2–64 章"))
        start.tap()
        app.buttons["field:again-71003"].tap()
        XCTAssertTrue(query.exists)
        app.buttons["stop"].tap()
        app.buttons["field:history-home"].tap()
        let cancelled = app.staticTexts.matching(NSPredicate(format: "label CONTAINS '已取消'"))
        XCTAssertTrue(cancelled.firstMatch.waitForExistence(timeout: 5))
    }
}
