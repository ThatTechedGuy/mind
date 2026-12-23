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

    /// A camera saves an upright photo as a wide one with a turn. The picture shows upright, and not
    /// squashed.
    func testPicture() throws {
        UIPasteboard.general.setData(try turnedPhoto(), forPasteboardType: "public.jpeg")
        makeNote("Trips")
        type("\nHut")
        block("Hut").doubleTap()
        let paste = app.menuItems["Paste"]
        XCTAssert(paste.waitForExistence(timeout: 5))
        paste.tap()
        let picture = app.images["Image"]
        XCTAssert(picture.waitForExistence(timeout: 10))
        XCTAssertEqual(picture.frame.height / picture.frame.width, 2, accuracy: 0.05)
        Thread.sleep(forTimeInterval: 1)
        let shown = try XCTUnwrap(picture.screenshot().image.cgImage)
        XCTAssertGreaterThan(try red(of: shown, at: 0.25), 200)
        XCTAssertLessThan(try red(of: shown, at: 0.75), 50)
    }

    /// The red of the pixel in the middle of `image`, at the part `part` of its height. From 0 to 255.
    private func red(of image: CGImage, at part: CGFloat) throws -> UInt8 {
        let place = CGRect(
            x: image.width / 2, y: Int(CGFloat(image.height) * part), width: 1, height: 1)
        let pixel = try XCTUnwrap(image.cropping(to: place))
        var bytes: [UInt8] = [0, 0, 0, 0]
        let context = CGContext(
            data: &bytes, width: 1, height: 1, bitsPerComponent: 8, bytesPerRow: 4,
            space: CGColorSpaceCreateDeviceRGB(),
            bitmapInfo: CGImageAlphaInfo.premultipliedLast.rawValue)
        try XCTUnwrap(context).draw(pixel, in: CGRect(x: 0, y: 0, width: 1, height: 1))
        return bytes[0]
    }

    /// 200 × 100 pixels, with the turn that makes them 100 × 200. The top is then red, and the bottom
    /// blue.
    private func turnedPhoto() throws -> Data {
        let format = UIGraphicsImageRendererFormat()
        format.scale = 1
        let size = CGSize(width: 200, height: 100)
        let wide = UIGraphicsImageRenderer(size: size, format: format).image { context in
            UIColor.red.setFill()
            context.fill(CGRect(x: 0, y: 0, width: 100, height: 100))
            UIColor.blue.setFill()
            context.fill(CGRect(x: 100, y: 0, width: 100, height: 100))
        }
        let photo = UIImage(cgImage: try XCTUnwrap(wide.cgImage), scale: 1, orientation: .right)
        return try XCTUnwrap(photo.jpegData(compressionQuality: 0.9))
    }

    func testSlashMenu() {
        makeNote("Trips")
        type("\nHello")
        // The menu also opens before other text.
        block("Hello").coordinate(withNormalizedOffset: .zero)
            .withOffset(CGVector(dx: 1, dy: 12)).tap()
        type("/quo")
        let quote = app.buttons["Quote"]
        XCTAssert(quote.waitForExistence(timeout: 5))
        quote.tap()
        type("Oh ")
        expect([("Quote", "Oh Hello")])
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

    /// The Next cell button scrolls a wide table to the cell.
    func testWideTable() {
        makeNote("Trips")
        type("\n/table")
        app.buttons["Table"].firstMatch.tap()
        type("Item")
        app.buttons["Hide the keyboard"].tap()
        pick("Column width", "Very wide", from: block("Item"))
        block("Item").tap()
        app.buttons["Next cell"].tap()
        type("Price")
        XCTAssert(block("Price").waitForExistence(timeout: 5))
        XCTAssertLessThanOrEqual(block("Price").frame.maxX, app.frame.maxX)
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
