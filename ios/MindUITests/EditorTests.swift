//! What: This file is responsible for the tests of the editor: typing, styles, undo, and the blocks.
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
    }

    func testSlashMenu() {
        makeNote("Trips")
        type("\n/quo")
        let quote = app.buttons["Quote"]
        XCTAssert(quote.waitForExistence(timeout: 5))
        quote.tap()
        type("Hello")
        expect([("Quote", "Hello")])
        XCTAssertFalse(quote.exists)
    }

    /// A long press opens the menu of a block.
    func testBlockMenu() {
        makeNote("Trips")
        type("\nOne\nTwo")
        app.buttons["Hide the keyboard"].tap()
        pick("Turn into", "To-do list", from: block("One"))
        expect([("To-do", "One"), ("Text", "Two")])
        app.buttons["Check"].tap()
        expect([("To-do, done", "One"), ("Text", "Two")])
        pick("Duplicate", from: block("Two"))
        expect([("To-do, done", "One"), ("Text", "Two"), ("Text", "Two")])
        pick("Delete", from: block("One"))
        expect([("Text", "Two"), ("Text", "Two")])
    }

    /// The bar of the selection changes all the selected blocks in one step.
    func testSelectBlocks() {
        makeNote("Trips")
        type("\nOne\nTwo\nThree")
        app.buttons["Hide the keyboard"].tap()
        pick("Select", from: block("One"))
        block("Two").tap()
        app.buttons["Move down"].tap()
        expect([("Text", "Three"), ("Text", "One"), ("Text", "Two")])
        app.buttons["Delete"].tap()
        expect([("Text", "Three")])
    }

    func testDragABlock() {
        makeNote("Trips")
        type("\nOne\nTwo\nThree")
        app.buttons["Hide the keyboard"].tap()
        let start = block("One").coordinate(withNormalizedOffset: CGVector(dx: 0.02, dy: 0.5))
        let end = block("Three").coordinate(withNormalizedOffset: CGVector(dx: 0.02, dy: 0.9))
        start.press(
            forDuration: 0.55, thenDragTo: end, withVelocity: .slow, thenHoldForDuration: 0.5)
        expect([("Text", "Two"), ("Text", "Three"), ("Text", "One")])
    }

    /// The Next cell button goes through a table, and makes a row at its end.
    func testTable() {
        makeNote("Trips")
        type("\n/table")
        app.buttons["Table"].firstMatch.tap()
        for text in ["Item", "Price", "Hut", "85"] {
            type(text)
            app.buttons["Next cell"].tap()
        }
        type("Train")
        expect([
            ("Column 1", "Item"), ("Column 2", "Price"), ("Column 1", "Hut"), ("Column 2", "85"),
            ("Column 1", "Train"), ("Column 2", ""),
        ])
        app.buttons["Hide the keyboard"].tap()
        pick("Delete row", from: block("Hut"))
        expect([
            ("Column 1", "Item"), ("Column 2", "Price"), ("Column 1", "Train"), ("Column 2", ""),
        ])
    }

    /// Each tab has its own blocks.
    func testTabs() {
        makeNote("Trips")
        type("\n/tabs")
        app.buttons["Tabs"].firstMatch.tap()
        type("First")
        app.buttons["New tab"].tap()
        XCTAssert(block("First").waitForNonExistence(timeout: 5))
        app.buttons["Tab 1"].tap()
        XCTAssert(block("First").waitForExistence(timeout: 5))
    }

    /// The page of an artifact runs, and the button shows its HTML again.
    func testArtifact() {
        makeNote("Trips")
        type("\n/artifact")
        app.buttons["HTML artifact"].firstMatch.tap()
        type("<button onclick=\"this.textContent='Found'\">Find</button>")
        app.buttons["Hide the keyboard"].tap()
        app.buttons["Page"].tap()
        let find = app.webViews.buttons["Find"]
        XCTAssert(find.waitForExistence(timeout: 20))
        find.tap()
        XCTAssert(app.webViews.buttons["Found"].waitForExistence(timeout: 5))
    }
}
