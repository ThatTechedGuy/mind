//! What: This file is responsible for the start of the app in a test, and for the steps that many
//! tests use.
//! Why: each test needs its own notes, and must see the same app as the user does.
//! How: each test has a new folder, and `MIND_FOLDER` tells the app to keep its database there. The
//! app uses the real core. A test types and taps, and opens the database itself only to make
//! many notes or a failure, such as a full disk.

import SQLite3
import XCTest

@MainActor
class MindTest: XCTestCase {
    let app = XCUIApplication()
    private let folder = URL.temporaryDirectory.appending(path: "mind-\(UUID().uuidString)")

    override class func setUp() {
        super.setUp()
        _ = skipsAnimations
    }

    override func setUp() async throws {
        continueAfterFailure = false
        try FileManager.default.createDirectory(at: folder, withIntermediateDirectories: true)
        app.launchEnvironment["MIND_FOLDER"] = folder.path
        // An earlier test can leave another appearance.
        app.launchArguments = ["-appearance", "System"]
        app.launch()
    }

    override func tearDown() async throws {
        app.terminate()
        try? FileManager.default.removeItem(at: folder)
    }

    /// Runs `sql` in the database of the app.
    func run(sql: String) {
        var database: OpaquePointer?
        let path = folder.appending(path: "mind.db").path
        XCTAssertEqual(sqlite3_open(path, &database), SQLITE_OK)
        XCTAssertEqual(sqlite3_exec(database, sql, nil, nil, nil), SQLITE_OK)
        sqlite3_close(database)
    }

    /// Makes each write to `table` fail, as on a full disk.
    func failSaves(of table: String) {
        for event in ["INSERT", "UPDATE"] {
            run(
                sql: """
                    CREATE TRIGGER full_\(event) BEFORE \(event) ON \(table)
                    BEGIN SELECT RAISE(ABORT, 'disk is full'); END;
                    """)
        }
    }

    /// Closes the app and starts it again, as iOS does. The app gets no time to save.
    func restart() {
        app.terminate()
        app.launch()
    }

    // MARK: Notes

    /// Makes a note from the sidebar and gives it a title. The note then shows.
    func makeNote(_ title: String) {
        openSidebar()
        app.buttons["New page"].tap()
        let field = app.textViews["title"]
        XCTAssert(field.waitForExistence(timeout: 5))
        // A new note has the caret in its title.
        XCTAssert(app.keyboards.firstMatch.waitForExistence(timeout: 5))
        type(title)
    }

    func openSidebar() {
        let newPage = app.buttons["New page"]
        if newPage.exists { return }
        app.buttons["Sidebar"].tap()
        XCTAssert(newPage.waitForExistence(timeout: 5))
    }

    func openNote(_ title: String) {
        openSidebar()
        app.buttons[title].firstMatch.tap()
        XCTAssert(app.textViews["title"].waitForExistence(timeout: 5))
    }

    /// Opens the menu of a long press on `element`, and picks `entries` one after the other.
    func pick(_ entries: String..., from element: XCUIElement) {
        element.press(forDuration: 1)
        choose(entries)
    }

    func choose(_ entries: [String]) {
        for entry in entries {
            let button = app.buttons[entry].firstMatch
            XCTAssert(button.waitForExistence(timeout: 5), "no entry \(entry)")
            button.tap()
        }
    }

    // MARK: Text

    /// The text views of the blocks on the screen, from top to bottom.
    var blocks: XCUIElementQuery { app.textViews.matching(identifier: "block") }

    func block(_ text: String) -> XCUIElement {
        blocks.matching(NSPredicate(format: "value == %@", text)).firstMatch
    }

    /// Types `text` where the caret is. A "\n" is the Return key.
    func type(_ text: String) {
        app.typeText(text)
    }

    /// Checks the kind and the text of each block on the screen.
    func expect(
        _ blocks: [(String, String)], file: StaticString = #filePath, line: UInt = #line
    ) {
        let wanted = blocks.map { "\($0.0): \($0.1)" }
        let same = expectation(
            for: NSPredicate { [self] _, _ in shown == wanted }, evaluatedWith: nil)
        let result = XCTWaiter.wait(for: [same], timeout: 5)
        if result != .completed { XCTAssertEqual(shown, wanted, file: file, line: line) }
    }

    private var shown: [String] {
        let blocks = blocks.allElementsBoundByIndex.map { block in
            (place: block.frame.origin, text: "\(block.label): \(block.value as? String ?? "")")
        }
        // XCUITest does not give the cells of a row from left to right.
        return blocks.sorted { ($0.place.y, $0.place.x) < ($1.place.y, $1.place.x) }.map(\.text)
    }
}

/// XCUITest waits for the end of the animations before each step. An open menu of iOS 27 never tells
/// that its animation ended, thus each step then waits 60 seconds. XCUITest has no public switch for
/// this. The wait for the app to be idle stays.
private let skipsAnimations: Bool = {
    typealias Wait = @convention(c) (AnyObject, Selector, Bool, Bool) -> Void
    let name = NSSelectorFromString("waitForQuiescenceIncludingAnimationsIdle:isPreEvent:")
    guard let type = NSClassFromString("XCUIApplicationProcess"),
        let method = class_getInstanceMethod(type, name)
    else { return false }
    let wait = unsafeBitCast(method_getImplementation(method), to: Wait.self)
    let new: @convention(block) (AnyObject, Bool, Bool) -> Void = { process, _, before in
        wait(process, name, false, before)
    }
    method_setImplementation(method, imp_implementationWithBlock(new))
    return true
}()
