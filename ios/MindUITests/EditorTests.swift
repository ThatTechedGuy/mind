//! What: This file is responsible for the tests of the text of a note: typing, styles, links, undo, and
//! the caret.
//! Why: iOS changes the text of a view, and the core has the rules. The two must stay the same.
//! How: each test types and taps in a new note, and then reads the kind and the text of each block as
//! VoiceOver does. The rules of the edits have their tests in the core.

import XCTest

final class EditorTests: MindTest {
    /// Return and Backspace split and join blocks, and the keyboard follows the caret.
    func testTyping() {
        makeNote("Trips")
        type("\nOne\nTwo")
        expect([("Text", "One"), ("Text", "Two")])
        type("\n")
        expect([("Text", "One"), ("Text", "Two"), ("Text", "")])
        type(XCUIKeyboardKey.delete.rawValue + "!")
        expect([("Text", "One"), ("Text", "Two!")])
        // A tap puts the caret in another block.
        block("One").coordinate(withNormalizedOffset: CGVector(dx: 0.9, dy: 0.5)).tap()
        type(" more")
        expect([("Text", "One more"), ("Text", "Two!")])
    }

    /// A shortcut of Markdown makes a block, and Return goes on with a list.
    func testShortcutsAndUndo() {
        makeNote("Trips")
        type("\n## Plan\n- Tent\nMap")
        expect([("Heading 2", "Plan"), ("Bulleted list", "Tent"), ("Bulleted list", "Map")])
        app.buttons["Move right"].tap()
        app.buttons["Undo"].tap()
        app.buttons["Undo"].tap()
        expect([("Heading 2", "Plan"), ("Bulleted list", "Tent"), ("Bulleted list", "")])
        app.buttons["Redo"].tap()
        expect([("Heading 2", "Plan"), ("Bulleted list", "Tent"), ("Bulleted list", "Map")])
    }

    /// A style button with no selection changes the next letters, and shows that it is on.
    func testStyles() {
        makeNote("Trips")
        type("\nPlain ")
        app.buttons["Bold"].tap()
        XCTAssert(app.buttons["Bold"].isSelected)
        type("bold")
        XCTAssert(app.buttons["Bold"].isSelected)
        app.buttons["Bold"].tap()
        type(" end")
        XCTAssertFalse(app.buttons["Bold"].isSelected)
        expect([("Text", "Plain bold end")])
        // The database keeps the style, and the button shows it at the caret.
        Thread.sleep(forTimeInterval: 1)
        restart()
        openNote("Trips")
        let start = block("Plain bold end").coordinate(withNormalizedOffset: .zero)
        start.withOffset(CGVector(dx: 60, dy: 12)).tap()
        XCTAssert(app.buttons["Bold"].isSelected)
        start.withOffset(CGVector(dx: 12, dy: 12)).tap()
        XCTAssertFalse(app.buttons["Bold"].isSelected)
    }

    func testLink() {
        makeNote("Trips")
        type("\nTickets")
        block("Tickets").doubleTap()
        app.buttons["Link"].tap()
        XCTAssert(app.alerts["Link"].waitForExistence(timeout: 5))
        type("https://example.com")
        app.alerts["Link"].buttons["Save"].tap()
        XCTAssert(app.alerts["Link"].waitForNonExistence(timeout: 5))
        app.buttons["Hide the keyboard"].tap()
        XCTAssert(app.keyboards.firstMatch.waitForNonExistence(timeout: 5))
        block("Tickets").coordinate(withNormalizedOffset: .zero)
            .withOffset(CGVector(dx: 20, dy: 12)).tap()
        let safari = XCUIApplication(bundleIdentifier: "com.apple.mobilesafari")
        XCTAssert(safari.wait(for: .runningForeground, timeout: 20))
    }

    /// A tap on a link to a page puts the caret in its text, and an edit keeps the link.
    func testPageLink() {
        makeNote("Trips")
        type("\nTickets")
        block("Tickets").doubleTap()
        let address = "mind://page/\(UUID().uuidString.lowercased())"
        let alert = app.alerts["Link"]
        app.buttons["Link"].tap()
        XCTAssert(alert.waitForExistence(timeout: 5))
        type(address)
        alert.buttons["Save"].tap()
        XCTAssert(alert.waitForNonExistence(timeout: 5))
        app.buttons["Hide the keyboard"].tap()
        XCTAssert(app.keyboards.firstMatch.waitForNonExistence(timeout: 5))
        block("Tickets").coordinate(withNormalizedOffset: .zero)
            .withOffset(CGVector(dx: 20, dy: 12)).tap()
        XCTAssert(app.keyboards.firstMatch.waitForExistence(timeout: 5))
        // Typed text does not get the link, thus the letter goes again.
        type("x")
        let typed = blocks.matching(NSPredicate(format: "value CONTAINS 'x'")).firstMatch
        XCTAssert(typed.waitForExistence(timeout: 5))
        type(XCUIKeyboardKey.delete.rawValue)
        expect([("Text", "Tickets")])
        Thread.sleep(forTimeInterval: 1)
        restart()
        openNote("Trips")
        block("Tickets").tap()
        XCTAssert(app.keyboards.firstMatch.waitForExistence(timeout: 5))
        block("Tickets").coordinate(withNormalizedOffset: .zero)
            .withOffset(CGVector(dx: 20, dy: 12)).doubleTap()
        app.buttons["Link"].tap()
        XCTAssert(alert.waitForExistence(timeout: 5))
        XCTAssertEqual(alert.textFields.firstMatch.value as? String, address)
    }

    /// The rows stay in their order and do not cover each other when the text gets longer than the
    /// screen. All the letters come, also with fast typing.
    func testLongNote() {
        makeNote("Trips")
        for number in 1...18 { type("\n\(number)") }
        type("\n" + (19...30).map(String.init).joined(separator: "\n"))
        XCTAssert(block("30").waitForExistence(timeout: 5))
        let rows = blocks.allElementsBoundByIndex.filter(\.isHittable)
            .map { (Int($0.value as? String ?? ""), $0.frame) }
            .sorted { $0.1.minY < $1.1.minY }
        for (above, below) in zip(rows, rows.dropFirst()) {
            XCTAssertEqual(below.0, above.0.map { $0 + 1 })
            XCTAssertGreaterThanOrEqual(below.1.minY, above.1.maxY)
        }
        XCTAssertGreaterThan(rows.count, 5)
        XCTAssertEqual(rows.last?.0, 30)
    }

    /// The menu of the page counts the words that the note has when the menu opens.
    func testWordCount() {
        makeNote("Trips")
        type("\nOne two")
        let count = { (text: String) in
            self.app.descendants(matching: .any).matching(
                NSPredicate(format: "label == %@", text)).firstMatch
        }
        app.buttons["Page menu"].tap()
        XCTAssert(count("2 words, 7 characters").waitForExistence(timeout: 5))
        app.coordinate(withNormalizedOffset: CGVector(dx: 0.1, dy: 0.5)).tap()
        block("One two").coordinate(withNormalizedOffset: CGVector(dx: 0.9, dy: 0.5)).tap()
        type(" six")
        app.buttons["Page menu"].tap()
        XCTAssert(count("3 words, 11 characters").waitForExistence(timeout: 5))
    }

    /// A key goes to the row of the caret, also when the user scrolled it away.
    func testTypeInARowOffTheScreen() {
        makeNote("Trips")
        type("\nFirst\n" + (1...40).map(String.init).joined(separator: "\n"))
        let middle = app.coordinate(withNormalizedOffset: CGVector(dx: 0.5, dy: 0.2))
        let below = app.coordinate(withNormalizedOffset: CGVector(dx: 0.5, dy: 0.5))
        for _ in 0..<8 { middle.press(forDuration: 0, thenDragTo: below) }
        block("First").coordinate(withNormalizedOffset: CGVector(dx: 0.9, dy: 0.5)).tap()
        type("!")
        for _ in 0..<4 { below.press(forDuration: 0, thenDragTo: middle) }
        // The list keeps the row of the caret, but it is not on the screen.
        XCTAssertFalse(block("First!").isHittable)
        type("?")
        XCTAssert(block("First!?").waitForExistence(timeout: 5))
        type("!")
        XCTAssert(block("First!?!").waitForExistence(timeout: 5))
    }

    /// The keyboard and the caret stay when the user turns the iPhone.
    func testTurnWhileTyping() {
        makeNote("Trips")
        type("\nOne\nTwo")
        block("One").coordinate(withNormalizedOffset: CGVector(dx: 0.9, dy: 0.5)).tap()
        XCUIDevice.shared.orientation = .landscapeLeft
        addTeardownBlock { @MainActor in XCUIDevice.shared.orientation = .portrait }
        Thread.sleep(forTimeInterval: 1)
        type(" more")
        expect([("Text", "One more"), ("Text", "Two")])
    }
}
