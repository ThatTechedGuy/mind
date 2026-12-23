//! What: This file is responsible for the tests of the sidebar, the Library, the search, and the
//! settings.
//! Why: these screens find, move, and remove the notes, and a mistake there loses a note.
//! How: each test is one flow of the user. The names of the buttons are the names that VoiceOver
//! reads.

import XCTest

final class NotesTests: MindTest {
    /// A new note goes into the tree with its title, and a note inside it shows under it.
    func testTree() {
        XCTAssert(app.staticTexts["No pages yet"].firstMatch.waitForExistence(timeout: 5))
        makeNote("Trips")
        openSidebar()
        let trips = app.buttons["Trips"]
        XCTAssert(trips.waitForExistence(timeout: 5))
        pick("Add a page inside", from: trips)
        XCTAssert(app.keyboards.firstMatch.waitForExistence(timeout: 5))
        type("Alps")
        XCTAssert(app.buttons["Pages above this page"].exists)
        openSidebar()
        XCTAssert(app.buttons["Alps"].waitForExistence(timeout: 5))
        app.buttons["Close Trips"].tap()
        XCTAssert(app.buttons["Alps"].waitForNonExistence(timeout: 5))
        // The tree is the same after a restart.
        restart()
        app.buttons["Open Trips"].tap()
        pick("Rename", from: app.buttons["Alps"])
        app.alerts.textFields.firstMatch.typeText(" 2027")
        app.alerts.buttons["Save"].tap()
        XCTAssert(app.buttons["Alps 2027"].waitForExistence(timeout: 5))
    }

    /// A long press and a move takes a note into another one, and Undo takes it back.
    func testDragInTheTree() {
        makeNote("Trips")
        makeNote("Alps")
        openSidebar()
        XCTAssert(app.buttons["Alps"].waitForExistence(timeout: 5))
        app.buttons["Alps"].press(
            forDuration: 0.55, thenDragTo: app.buttons["Trips"], withVelocity: .slow,
            thenHoldForDuration: 0.5)
        XCTAssert(app.staticTexts["Moved"].waitForExistence(timeout: 5))
        // The note above it opens, thus the moved note still shows.
        let close = app.buttons["Close Trips"]
        XCTAssert(close.waitForExistence(timeout: 5))
        XCTAssert(app.buttons["Alps"].exists)
        app.buttons["undo-step"].tap()
        XCTAssert(close.waitForNonExistence(timeout: 5))
    }

    /// A drop below the last row takes a note to the end of the tree, out of the note above it.
    func testDragBelowTheTree() {
        makeNote("Trips")
        app.buttons["Page menu"].tap()
        app.buttons["Add a page inside"].tap()
        // Only the new page has a page above it.
        XCTAssert(app.buttons["Pages above this page"].waitForExistence(timeout: 5))
        XCTAssert(app.keyboards.firstMatch.waitForExistence(timeout: 5))
        type("Alps")
        makeNote("Work")
        openSidebar()
        let (alps, trips, work) = (app.buttons["Alps"], app.buttons["Trips"], app.buttons["Work"])
        XCTAssert(alps.waitForExistence(timeout: 5))
        alps.coordinate(withNormalizedOffset: CGVector(dx: 0.3, dy: 0.5)).press(
            forDuration: 0.55,
            thenDragTo: app.coordinate(withNormalizedOffset: CGVector(dx: 0.3, dy: 0.8)),
            withVelocity: .slow, thenHoldForDuration: 0.5)
        XCTAssert(app.staticTexts["Moved"].waitForExistence(timeout: 5))
        XCTAssert(app.buttons["Close Trips"].waitForNonExistence(timeout: 5))
        XCTAssertGreaterThan(alps.frame.minY, max(trips.frame.minY, work.frame.minY))
    }

    /// A long tree scrolls while a dragged note is near its bottom.
    func testDragPastTheScreen() {
        makeNote("Trips")
        Thread.sleep(forTimeInterval: 1)
        run(
            sql: """
                WITH RECURSIVE number (n) AS (SELECT 10 UNION ALL SELECT n + 1 FROM number WHERE n < 60)
                INSERT INTO page (id, title, tree_key, edited_at)
                SELECT randomblob(16), 'Note ' || n, printf('%08d', n), page.edited_at
                FROM number, page WHERE page.title = 'Trips';
                """)
        restart()
        let trips = app.buttons["Trips"]
        XCTAssert(trips.waitForExistence(timeout: 5))
        trips.coordinate(withNormalizedOffset: CGVector(dx: 0.3, dy: 0.5)).press(
            forDuration: 0.55,
            thenDragTo: app.coordinate(withNormalizedOffset: CGVector(dx: 0.3, dy: 0.95)),
            withVelocity: .slow, thenHoldForDuration: 3)
        XCTAssert(app.staticTexts["Moved"].waitForExistence(timeout: 5))
        XCTAssertFalse(app.buttons["Note 10"].isHittable)
    }

    func testFavourites() {
        makeNote("Trips")
        openSidebar()
        pick("Add to favourites", from: app.buttons["Trips"])
        XCTAssert(app.staticTexts["Favourites"].waitForExistence(timeout: 5))
        XCTAssertEqual(app.buttons.matching(identifier: "Trips").count, 2)
        makeNote("Alps")
        openSidebar()
        pick("Add to favourites", from: app.buttons["Alps"])
        let (alps, trips) = (app.buttons["Alps"].firstMatch, app.buttons["Trips"].firstMatch)
        XCTAssertGreaterThan(alps.frame.minY, trips.frame.minY)
        alps.coordinate(withNormalizedOffset: CGVector(dx: 0.3, dy: 0.5)).press(
            forDuration: 0.55,
            thenDragTo: trips.coordinate(withNormalizedOffset: CGVector(dx: 0.5, dy: 0.1)),
            withVelocity: .slow, thenHoldForDuration: 0.5)
        XCTAssert(app.staticTexts["Moved"].waitForExistence(timeout: 5))
        XCTAssertLessThan(alps.frame.minY, trips.frame.minY)
        pick("Remove from favourites", from: alps)
        pick("Remove from favourites", from: app.buttons["Trips"].firstMatch)
        XCTAssert(app.staticTexts["Favourites"].waitForNonExistence(timeout: 5))
    }

    /// The Trash takes the open note away, and Undo gives it back with its last text.
    func testTrashAndUndo() {
        makeNote("Trips")
        type("\nTickets")
        app.buttons["Page menu"].tap()
        choose(["Move to Trash"])
        XCTAssert(app.staticTexts["Moved to Trash"].waitForExistence(timeout: 5))
        app.buttons["undo-step"].tap()
        openNote("Trips")
        expect([("Text", "Tickets")])
    }

    /// A note in the Trash is not a place that Back goes to.
    func testBackAfterTrash() {
        makeNote("Trips")
        makeNote("Recipes")
        app.buttons["Page menu"].tap()
        choose(["Move to Trash"])
        XCTAssert(app.staticTexts["Moved to Trash"].waitForExistence(timeout: 5))
        app.buttons["Back"].tap()
        let title = app.textViews["title"]
        XCTAssert(title.waitForExistence(timeout: 5))
        XCTAssertEqual(title.value as? String, "Trips")
    }

    /// A database shows its rows and no text to edit. A copy keeps the rows, and
    /// the list follows the Trash and Undo.
    func testDatabase() {
        makeNote("Trips")
        app.buttons["Page menu"].tap()
        app.buttons["Add a page inside"].tap()
        XCTAssert(app.buttons["Pages above this page"].waitForExistence(timeout: 5))
        XCTAssert(app.keyboards.firstMatch.waitForExistence(timeout: 5))
        type("Alps")
        Thread.sleep(forTimeInterval: 1)
        // Each database has a field for the titles, with the kind 0.
        run(
            sql: """
                UPDATE page SET is_database = 1 WHERE title = 'Trips';
                INSERT INTO database_field (id, database_id, name, kind, order_key)
                SELECT randomblob(16), id, 'Title', 0, '1' FROM page WHERE title = 'Trips';
                """)
        restart()
        XCTAssert(app.buttons["Trips"].waitForExistence(timeout: 5))
        XCTAssertFalse(app.buttons["Alps"].exists)
        app.buttons["Trips"].tap()
        let row = app.collectionViews.buttons["Alps"]
        XCTAssert(row.waitForExistence(timeout: 5))
        XCTAssertFalse(app.textViews["title"].exists)
        // The database is now the last opened page, thus Return in the empty search opens it.
        openSidebar()
        app.buttons["Search"].tap()
        XCTAssert(app.textFields["Search pages"].waitForExistence(timeout: 5))
        type("\n")
        XCTAssert(app.textFields["Search pages"].waitForNonExistence(timeout: 5))
        XCTAssertFalse(app.textViews["title"].waitForExistence(timeout: 2))
        XCTAssert(row.waitForExistence(timeout: 5))
        app.buttons["Page menu"].tap()
        app.buttons["Duplicate"].tap()
        XCTAssert(app.staticTexts["Trips (1)"].firstMatch.waitForExistence(timeout: 5))
        XCTAssert(row.waitForExistence(timeout: 5))
        pick("Move to Trash", from: row)
        XCTAssert(row.waitForNonExistence(timeout: 5))
        app.buttons["undo-step"].tap()
        XCTAssert(row.waitForExistence(timeout: 5))
        row.tap()
        XCTAssert(app.textViews["title"].waitForExistence(timeout: 5))
        XCTAssertEqual(app.textViews["title"].value as? String, "Alps")
    }

    func testSearch() {
        makeNote("Trips")
        makeNote("Recipes")
        openSidebar()
        app.buttons["Search"].tap()
        XCTAssert(app.textFields["Search pages"].waitForExistence(timeout: 5))
        type("xyz")
        XCTAssert(app.staticTexts["No pages match “xyz”"].waitForExistence(timeout: 5))
        type(String(repeating: XCUIKeyboardKey.delete.rawValue, count: 3) + "tri\n")
        XCTAssert(app.textViews["title"].waitForExistence(timeout: 5))
        XCTAssertEqual(app.textViews["title"].value as? String, "Trips")
        // Back goes to the note before.
        app.buttons["Back"].tap()
        let recipes = app.textViews.matching(NSPredicate(format: "value == 'Recipes'"))
        XCTAssert(recipes.firstMatch.waitForExistence(timeout: 5))
    }

    /// The Library sorts the notes, and changes many of them in one step.
    func testLibrary() {
        for title in ["Alps", "Trips", "Recipes"] { makeNote(title) }
        openSidebar()
        app.buttons["Library"].tap()
        app.buttons["Order and filters"].tap()
        choose(["Title A → Z"])
        let rows = app.collectionViews.descendants(matching: .any)
        let alps = rows.matching(NSPredicate(format: "label BEGINSWITH 'Alps'")).firstMatch
        let trips = rows.matching(NSPredicate(format: "label BEGINSWITH 'Trips'")).firstMatch
        XCTAssert(alps.waitForExistence(timeout: 5))
        XCTAssertLessThan(alps.frame.minY, trips.frame.minY)
        app.buttons["Select"].tap()
        alps.tap()
        trips.tap()
        app.buttons["Move to Trash"].tap()
        XCTAssert(app.staticTexts["Moved 2 notes to Trash"].waitForExistence(timeout: 5))
        XCTAssert(alps.waitForNonExistence(timeout: 5))
        app.buttons["undo-step"].tap()
        XCTAssert(alps.waitForExistence(timeout: 5))
    }

    func testSettings() {
        app.buttons["Settings"].tap()
        let name = app.textFields["Your name"]
        XCTAssert(name.waitForExistence(timeout: 5))
        name.tap()
        name.typeText("Sam Lee")
        app.buttons["Dark"].tap()
        XCTAssert(app.buttons["Dark"].isSelected)
        app.buttons["Done"].tap()
        XCTAssert(app.buttons["Sam Lee"].waitForExistence(timeout: 5))
        restart()
        XCTAssert(app.buttons["Sam Lee"].waitForExistence(timeout: 5))
        // The save starts while the sheet closes, and its failure still shows.
        failSaves(of: "person")
        app.buttons["Settings"].tap()
        XCTAssert(name.waitForExistence(timeout: 5))
        name.tap()
        name.typeText("!")
        app.buttons["Done"].tap()
        XCTAssert(app.alerts["Mind could not save your name"].waitForExistence(timeout: 5))
    }
}
